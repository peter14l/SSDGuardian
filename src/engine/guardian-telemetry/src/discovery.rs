use crate::nvme::parse_nvme_smart_log;
use chrono::Utc;
use guardian_core::types::{DataProvenance, DriveHealthTelemetry, StorageBusType};
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ACCESS_DENIED, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetLogicalDriveStringsW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::Ioctl::{
    IOCTL_DISK_GET_LENGTH_INFO, IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_QUERY_PROPERTY,
    STORAGE_DEVICE_DESCRIPTOR, STORAGE_DEVICE_NUMBER, STORAGE_PROPERTY_QUERY,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

const MAX_PHYSICAL_DRIVES: u32 = 16;

// Windows storage property constants (from winioctl.h)
const PROPERTY_STANDARD_QUERY: u32 = 0;
const STORAGE_DEVICE_PROPERTY: u32 = 0;
const STORAGE_DEVICE_PROTOCOL_SPECIFIC_PROPERTY: u32 = 49;
const PROTOCOL_TYPE_NVME: u32 = 3;
const NVME_DATA_TYPE_LOG_PAGE: u32 = 2;
const NVME_LOG_PAGE_HEALTH_INFO: u32 = 2;

#[repr(C)]
struct StorageProtocolSpecificData {
    protocol_type: u32,
    data_type: u32,
    protocol_data_request_value: u32,
    protocol_data_request_sub_value: u32,
    protocol_data_offset: u32,
    protocol_data_length: u32,
    fixed_protocol_return_data: u32,
    protocol_data_request_sub_value2: u32,
    protocol_data_request_sub_value3: u32,
    protocol_data_request_sub_value4: u32,
}

#[repr(C)]
struct StorageProtocolPropertyQuery {
    property_id: u32,
    query_type: u32,
    protocol_specific: StorageProtocolSpecificData,
}

#[repr(C)]
struct StorageProtocolDataDescriptor {
    version: u32,
    size: u32,
    protocol_specific: StorageProtocolSpecificData,
}

/// Discovers local physical storage drives and queries available SMART/NVMe telemetry.
/// Never fabricates telemetry: unsupported devices or access-denied drives are marked `Unavailable`.
pub fn discover_drives() -> Vec<DriveHealthTelemetry> {
    let mount_map = map_drive_letters_to_physical_index();
    let mut drives = Vec::new();
    let now_ms = Utc::now().timestamp_millis();

    for idx in 0..MAX_PHYSICAL_DRIVES {
        let path = format!("\\\\.\\PhysicalDrive{}", idx);
        let wide = to_wide_null(&path);

        // First try metadata-only access (0) or GENERIC_READ.
        let (handle, access_err) = open_device(&wide, GENERIC_READ);
        let (handle, used_metadata_only) = if handle != INVALID_HANDLE_VALUE && !handle.is_null() {
            (handle, false)
        } else {
            let (h0, err0) = open_device(&wide, 0);
            if h0 == INVALID_HANDLE_VALUE || h0.is_null() {
                // PhysicalDrive does not exist or cannot be opened at all.
                if access_err == ERROR_ACCESS_DENIED && err0 == ERROR_ACCESS_DENIED {
                    drives.push(DriveHealthTelemetry {
                        drive_id: format!("physical-{}", idx),
                        physical_index: idx,
                        model: format!("PhysicalDrive{}", idx),
                        manufacturer: "Unknown".into(),
                        firmware: "Unavailable".into(),
                        capacity_bytes: 0,
                        bus_type: StorageBusType::Unknown,
                        mount_points: mount_map.get(&idx).cloned().unwrap_or_default(),
                        smart_supported: false,
                        unavailable_reason: Some(
                            "Access denied opening physical drive handle (run elevated for raw SMART access)"
                                .into(),
                        ),
                        percentage_used: None,
                        health_remaining_pct: None,
                        available_spare_pct: None,
                        temperature_celsius: None,
                        critical_warnings: None,
                        data_units_written: None,
                        host_bytes_written: None,
                        nand_bytes_written: None,
                        power_on_hours: None,
                        provenance: DataProvenance::Unavailable,
                        collected_at_ms: now_ms,
                    });
                }
                continue;
            }
            (h0, true)
        };

        let descriptor = query_device_descriptor(handle);
        let capacity_bytes = query_disk_length(handle).unwrap_or(0);
        let mounts = mount_map.get(&idx).cloned().unwrap_or_default();

        let (vendor, model, firmware, bus_type) = match descriptor {
            Some(d) => d,
            None => (
                "Unknown".into(),
                format!("PhysicalDrive{}", idx),
                "Unknown".into(),
                StorageBusType::Unknown,
            ),
        };

        let mut drive = DriveHealthTelemetry {
            drive_id: format!("physical-{}", idx),
            physical_index: idx,
            model,
            manufacturer: vendor,
            firmware,
            capacity_bytes,
            bus_type,
            mount_points: mounts,
            smart_supported: false,
            unavailable_reason: None,
            percentage_used: None,
            health_remaining_pct: None,
            available_spare_pct: None,
            temperature_celsius: None,
            critical_warnings: None,
            data_units_written: None,
            host_bytes_written: None,
            nand_bytes_written: None,
            power_on_hours: None,
            provenance: DataProvenance::Unavailable,
            collected_at_ms: now_ms,
        };

        if bus_type == StorageBusType::Usb {
            drive.unavailable_reason =
                Some("Drive SMART telemetry not supported over USB bridge".into());
        } else if bus_type == StorageBusType::Nvme {
            if used_metadata_only {
                drive.unavailable_reason = Some(
                    "Administrator privileges required for NVMe SMART log query on this system"
                        .into(),
                );
            } else if let Some(smart) = query_nvme_smart_log(handle) {
                drive.smart_supported = true;
                drive.percentage_used = Some(smart.percentage_used);
                drive.health_remaining_pct = Some(100u8.saturating_sub(smart.percentage_used));
                drive.available_spare_pct = Some(smart.available_spare_pct);
                drive.temperature_celsius = Some(smart.temperature_celsius);
                drive.critical_warnings = Some(smart.critical_warning);
                drive.data_units_written = Some(smart.data_units_written);
                drive.host_bytes_written = Some(smart.host_bytes_written);
                drive.power_on_hours = Some(smart.power_on_hours);
                drive.provenance = DataProvenance::DirectlyMeasured;
            } else {
                drive.unavailable_reason = Some(
                    "NVMe SMART/Health log query not supported by controller driver".into(),
                );
            }
        } else {
            drive.unavailable_reason = Some(format!(
                "SMART log query not available for {:?} bus without vendor ATA passthrough",
                bus_type
            ));
        }

        // SAFETY: `handle` was opened by CreateFileW and is valid.
        unsafe {
            CloseHandle(handle);
        }
        drives.push(drive);
    }

    drives
}

fn open_device(wide_path: &[u16], desired_access: u32) -> (HANDLE, u32) {
    // SAFETY: `wide_path` is null-terminated UTF-16. Standard Win32 CreateFileW call.
    let h = unsafe {
        CreateFileW(
            wide_path.as_ptr(),
            desired_access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    let err = if h == INVALID_HANDLE_VALUE || h.is_null() {
        unsafe { GetLastError() }
    } else {
        0
    };
    (h, err)
}

fn query_disk_length(handle: HANDLE) -> Option<u64> {
    let mut len_bytes: i64 = 0;
    let mut returned: u32 = 0;
    // SAFETY: `handle` is valid; `len_bytes` is 8 bytes (GET_LENGTH_INFORMATION is a single i64).
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_DISK_GET_LENGTH_INFO,
            std::ptr::null(),
            0,
            (&mut len_bytes as *mut i64).cast(),
            std::mem::size_of::<i64>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok != 0 && len_bytes >= 0 {
        Some(len_bytes as u64)
    } else {
        None
    }
}

fn query_device_descriptor(handle: HANDLE) -> Option<(String, String, String, StorageBusType)> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: STORAGE_DEVICE_PROPERTY as i32,
        QueryType: PROPERTY_STANDARD_QUERY as i32,
        AdditionalParameters: [0],
    };
    let mut out_buf = [0u8; 1024];
    let mut returned: u32 = 0;

    // SAFETY: `handle` is valid; `query` and `out_buf` are properly sized and aligned.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            (&query as *const STORAGE_PROPERTY_QUERY).cast(),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            out_buf.as_mut_ptr().cast(),
            out_buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || (returned as usize) < std::mem::size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
        return None;
    }

    // SAFETY: `out_buf` contains at least `STORAGE_DEVICE_DESCRIPTOR` bytes written by DeviceIoControl.
    let desc = unsafe { &*(out_buf.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>()) };
    let vendor = read_cstr_at(&out_buf, desc.VendorIdOffset as usize)
        .unwrap_or_else(|| "Unknown".into());
    let product = read_cstr_at(&out_buf, desc.ProductIdOffset as usize)
        .unwrap_or_else(|| "Unknown Drive".into());
    let rev = read_cstr_at(&out_buf, desc.ProductRevisionOffset as usize)
        .unwrap_or_else(|| "Unknown".into());

    let bus = match desc.BusType {
        17 => StorageBusType::Nvme,
        11 | 3 => StorageBusType::Sata,
        7 => StorageBusType::Usb,
        8 => StorageBusType::Raid,
        14 | 15 => StorageBusType::Virtual,
        _ => StorageBusType::Unknown,
    };

    Some((vendor, product, rev, bus))
}

fn query_nvme_smart_log(handle: HANDLE) -> Option<crate::nvme::NvmeSmartLog> {
    let spec_size = std::mem::size_of::<StorageProtocolSpecificData>() as u32;
    let header_size = std::mem::size_of::<StorageProtocolDataDescriptor>() as u32;
    let payload_len = 512u32;
    let total_buf_size = (header_size + payload_len) as usize;

    let mut buffer = vec![0u8; total_buf_size];
    let query_header = StorageProtocolPropertyQuery {
        property_id: STORAGE_DEVICE_PROTOCOL_SPECIFIC_PROPERTY,
        query_type: PROPERTY_STANDARD_QUERY,
        protocol_specific: StorageProtocolSpecificData {
            protocol_type: PROTOCOL_TYPE_NVME,
            data_type: NVME_DATA_TYPE_LOG_PAGE,
            protocol_data_request_value: NVME_LOG_PAGE_HEALTH_INFO,
            protocol_data_request_sub_value: 0,
            protocol_data_offset: spec_size,
            protocol_data_length: payload_len,
            fixed_protocol_return_data: 0,
            protocol_data_request_sub_value2: 0,
            protocol_data_request_sub_value3: 0,
            protocol_data_request_sub_value4: 0,
        },
    };

    let copy_len = std::mem::size_of::<StorageProtocolPropertyQuery>().min(buffer.len());
    // SAFETY: `query_header` is a plain-old-data struct and `buffer` has `total_buf_size >= copy_len`.
    unsafe {
        std::ptr::copy_nonoverlapping(
            (&query_header as *const StorageProtocolPropertyQuery).cast::<u8>(),
            buffer.as_mut_ptr(),
            copy_len,
        );
    }

    let mut returned: u32 = 0;
    // SAFETY: `handle` is valid; `buffer` serves as both input query and output descriptor + 512-byte log.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            buffer.as_ptr().cast(),
            buffer.len() as u32,
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };

    if ok == 0 || (returned as usize) < total_buf_size {
        return None;
    }

    let log_slice = &buffer[header_size as usize..header_size as usize + 512];
    parse_nvme_smart_log(log_slice)
}

fn map_drive_letters_to_physical_index() -> HashMap<u32, Vec<String>> {
    let mut map: HashMap<u32, Vec<String>> = HashMap::new();
    let mut buf = [0u16; 512];
    // SAFETY: `buf` is a valid stack buffer for GetLogicalDriveStringsW.
    let len = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
    if len == 0 || len >= buf.len() {
        return map;
    }

    let mut start = 0;
    while start < len {
        let end = buf[start..len].iter().position(|&c| c == 0).unwrap_or(0);
        if end == 0 {
            break;
        }
        let drive_str = OsString::from_wide(&buf[start..start + end])
            .to_string_lossy()
            .into_owned();
        let letter = drive_str.trim_end_matches('\\');
        let vol_path = to_wide_null(&format!("\\\\.\\{}", letter));
        let (h, _) = open_device(&vol_path, 0);
        if h != INVALID_HANDLE_VALUE && !h.is_null() {
            let mut dev_num: STORAGE_DEVICE_NUMBER = unsafe { std::mem::zeroed() };
            let mut returned: u32 = 0;
            // SAFETY: `h` is valid and `dev_num` is sized to STORAGE_DEVICE_NUMBER.
            let ok = unsafe {
                DeviceIoControl(
                    h,
                    IOCTL_STORAGE_GET_DEVICE_NUMBER,
                    std::ptr::null(),
                    0,
                    (&mut dev_num as *mut STORAGE_DEVICE_NUMBER).cast(),
                    std::mem::size_of::<STORAGE_DEVICE_NUMBER>() as u32,
                    &mut returned,
                    std::ptr::null_mut(),
                )
            };
            unsafe {
                CloseHandle(h);
            }
            if ok != 0 {
                map.entry(dev_num.DeviceNumber)
                    .or_default()
                    .push(letter.to_string());
            }
        }
        start += end + 1;
    }

    map
}

fn read_cstr_at(buf: &[u8], offset: usize) -> Option<String> {
    if offset == 0 || offset >= buf.len() {
        return None;
    }
    let slice = &buf[offset..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let s = String::from_utf8_lossy(&slice[..end]).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

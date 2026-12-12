use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetLogicalDriveStringsW, GetVolumeInformationW,
};
use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeSpaceStatus {
    pub drive_letter: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub free_percent: f64,
    pub low_space_warning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemStorageHealth {
    /// True if NTFS TRIM (`DisableDeleteNotify == 0`) is enabled at the OS level.
    pub trim_enabled: Option<bool>,
    pub trim_status_text: String,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub memory_load_pct: u32,
    pub commit_total_bytes: u64,
    pub commit_limit_bytes: u64,
    pub pagefile_pressure_high: bool,
    pub pagefile_pressure_text: String,
    pub hibernation_enabled: Option<bool>,
    pub fast_startup_enabled: Option<bool>,
    pub hibernation_status_text: String,
    pub dev_drive_detected: bool,
    pub dev_drive_volumes: Vec<String>,
    pub volumes: Vec<VolumeSpaceStatus>,
    pub collected_at_ms: i64,
}

/// Queries OS-level TRIM status, volume free space, and RAM/pagefile commit pressure.
pub fn query_system_storage_health() -> SystemStorageHealth {
    let (trim_enabled, trim_status_text) = query_ntfs_trim_status();
    let (total_ram, avail_ram, mem_load) = query_memory_status();
    let (commit_total, commit_limit) = query_commit_info();

    let commit_ratio = if commit_limit > 0 {
        commit_total as f64 / commit_limit as f64
    } else {
        0.0
    };
    let pagefile_pressure_high = mem_load >= 88 || commit_ratio >= 0.85;
    let pagefile_pressure_text = if pagefile_pressure_high {
        format!(
            "High memory/commit pressure ({}% RAM used, {:.0}% commit limit) — risk of pagefile SSD thrashing",
            mem_load,
            commit_ratio * 100.0
        )
    } else {
        format!(
            "Healthy ({}% RAM used, {:.0}% commit limit)",
            mem_load,
            commit_ratio * 100.0
        )
    };

    let (hibernation_enabled, fast_startup_enabled, hibernation_status_text) =
        query_hibernation_and_fast_startup();
    let volumes = query_volume_free_space();
    let dev_drive_volumes = detect_refs_dev_drives(&volumes);
    let dev_drive_detected = !dev_drive_volumes.is_empty();

    SystemStorageHealth {
        trim_enabled,
        trim_status_text,
        total_ram_bytes: total_ram,
        available_ram_bytes: avail_ram,
        memory_load_pct: mem_load,
        commit_total_bytes: commit_total,
        commit_limit_bytes: commit_limit,
        pagefile_pressure_high,
        pagefile_pressure_text,
        hibernation_enabled,
        fast_startup_enabled,
        hibernation_status_text,
        dev_drive_detected,
        dev_drive_volumes,
        volumes,
        collected_at_ms: Utc::now().timestamp_millis(),
    }
}

pub fn query_hibernation_and_fast_startup() -> (Option<bool>, Option<bool>, String) {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hib: Option<bool> = hklm
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\Power")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("HibernateEnabled").ok())
        .map(|v| v != 0);
    let fast: Option<bool> = hklm
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("HiberbootEnabled").ok())
        .map(|v| v != 0);

    let text = match (hib, fast) {
        (Some(true), Some(true)) => "Hibernation & Fast Startup Enabled (writes RAM image to hiberfil.sys on shutdown)".into(),
        (Some(true), _) => "Hibernation Enabled (Fast Startup disabled)".into(),
        (Some(false), _) => "Hibernation & Fast Startup Disabled (zero hiberfil.sys writes)".into(),
        _ => "Hibernation status unavailable".into(),
    };
    (hib, fast, text)
}

fn detect_refs_dev_drives(volumes: &[VolumeSpaceStatus]) -> Vec<String> {
    let mut refs_drives = Vec::new();
    for v in volumes {
        let root = format!("{}\\", v.drive_letter);
        let wide: Vec<u16> = OsStr::new(&root).encode_wide().chain(std::iter::once(0)).collect();
        let mut fs_name = [0u16; 32];
        // SAFETY: `wide` is null-terminated; `fs_name` is a 32-char UTF-16 stack buffer.
        let ok = unsafe {
            GetVolumeInformationW(
                wide.as_ptr(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                fs_name.as_mut_ptr(),
                fs_name.len() as u32,
            )
        };
        if ok != 0 {
            let len = fs_name.iter().position(|&c| c == 0).unwrap_or(fs_name.len());
            let fs = String::from_utf16_lossy(&fs_name[..len]);
            if fs.eq_ignore_ascii_case("ReFS") {
                refs_drives.push(v.drive_letter.clone());
            }
        }
    }
    refs_drives
}

pub fn query_ntfs_trim_status() -> (Option<bool>, String) {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(fs_key) = hklm.open_subkey("SYSTEM\\CurrentControlSet\\Control\\FileSystem") else {
        return (None, "Unable to read FileSystem registry key".into());
    };
    let val: Result<u32, _> = fs_key.get_value("NtfsDisableDeleteNotify");
    match val {
        Ok(0) => (Some(true), "Enabled (NtfsDisableDeleteNotify = 0)".into()),
        Ok(1) => (
            Some(false),
            "DISABLED (NtfsDisableDeleteNotify = 1) — TRIM is off, increasing SSD write amplification".into(),
        ),
        Ok(other) => (Some(other == 0), format!("NtfsDisableDeleteNotify = {}", other)),
        Err(_) => (Some(true), "Enabled (Windows default)".into()),
    }
}

fn query_memory_status() -> (u64, u64, u32) {
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `mem.dwLength` is initialized to sizeof(MEMORYSTATUSEX).
    if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
        (mem.ullTotalPhys, mem.ullAvailPhys, mem.dwMemoryLoad)
    } else {
        (0, 0, 0)
    }
}

fn query_commit_info() -> (u64, u64) {
    let mut perf: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
    perf.cb = size;
    // SAFETY: `perf.cb` is initialized to sizeof(PERFORMANCE_INFORMATION).
    if unsafe { GetPerformanceInfo(&mut perf, size) } != 0 {
        let page = perf.PageSize as u64;
        (
            (perf.CommitTotal as u64).saturating_mul(page),
            (perf.CommitLimit as u64).saturating_mul(page),
        )
    } else {
        (0, 0)
    }
}

fn query_volume_free_space() -> Vec<VolumeSpaceStatus> {
    let mut out = Vec::new();
    let mut buf = [0u16; 256];
    // SAFETY: `buf` is a valid stack buffer.
    let len = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
    if len == 0 || len >= buf.len() {
        return out;
    }

    let mut start = 0;
    while start < len {
        let end = buf[start..len].iter().position(|&c| c == 0).unwrap_or(0);
        if end == 0 {
            break;
        }
        let root = String::from_utf16_lossy(&buf[start..start + end]);
        let wide: Vec<u16> = OsStr::new(&root).encode_wide().chain(std::iter::once(0)).collect();
        let mut free_avail: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut total_free: u64 = 0;
        // SAFETY: `wide` is null-terminated; output pointers are valid stack u64s.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_avail,
                &mut total_bytes,
                &mut total_free,
            )
        };
        if ok != 0 && total_bytes > 0 {
            let free_pct = (free_avail as f64 / total_bytes as f64) * 100.0;
            out.push(VolumeSpaceStatus {
                drive_letter: root.trim_end_matches('\\').to_string(),
                total_bytes,
                free_bytes: free_avail,
                free_percent: free_pct,
                low_space_warning: free_pct < 10.0,
            });
        }
        start += end + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_storage_health_reads_real_memory_and_volumes() {
        let health = query_system_storage_health();
        assert!(health.total_ram_bytes > 0);
        assert!(!health.volumes.is_empty());
    }
}

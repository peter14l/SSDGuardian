use chrono::Utc;
use guardian_core::types::{DataProvenance, DriveHealthTelemetry, StorageBusType};
use std::process::Command;

#[derive(Debug, Clone, serde::Deserialize)]
struct DiskUtilInfo {
    #[serde(rename = "DeviceIdentifier")]
    device_identifier: Option<String>,
    #[serde(rename = "IORegistryEntryName")]
    io_registry_entry_name: Option<String>,
    #[serde(rename = "VolumeName")]
    volume_name: Option<String>,
    #[serde(rename = "MediaName")]
    media_name: Option<String>,
    #[serde(rename = "Size")]
    size: Option<u64>,
    #[serde(rename = "SolidState")]
    solid_state: Option<bool>,
    #[serde(rename = "Internal")]
    internal: Option<bool>,
    #[serde(rename = "BusProtocol")]
    bus_protocol: Option<String>,
    #[serde(rename = "VirtualOrPhysical")]
    virtual_or_physical: Option<String>,
    #[serde(rename = "WholeDisk")]
    whole_disk: Option<bool>,
    #[serde(rename = "MountPoint")]
    mount_point: Option<String>,
}

pub fn discover_drives() -> Vec<DriveHealthTelemetry> {
    let now_ms = Utc::now().timestamp_millis();
    let mut drives = Vec::new();
    let list = Command::new("/usr/sbin/diskutil").args(["list", "-plist"]).output();
    let Ok(list) = list else { return drives; };
    if !list.status.success() { return drives; }
    // Parse disk identifiers from plist via plutil -> json
    let json = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(&list.stdout); }
            child.wait_with_output()
        });
    let Ok(json) = json else { return drives; };
    if !json.status.success() { return drives; }
    let v: serde_json::Value = match serde_json::from_slice(&json.stdout) { Ok(v) => v, Err(_) => return drives };
    let Some(all) = v.get("AllDisks").and_then(|x| x.as_array()) else { return drives; };

    let mut idx: u32 = 0;
    for d in all {
        let Some(id) = d.as_str() else { continue; };
        // only whole disks
        let info_out = Command::new("/usr/sbin/diskutil").args(["info", "-plist", id]).output();
        let Ok(info_out) = info_out else { continue; };
        if !info_out.status.success() { continue; }
        let info_json = Command::new("/usr/bin/plutil").args(["-convert", "json", "-o", "-", "-"])
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn()
            .and_then(|mut child| { use std::io::Write; if let Some(mut s)=child.stdin.take(){ let _=s.write_all(&info_out.stdout);} child.wait_with_output() });
        let Ok(info_json) = info_json else { continue; };
        if !info_json.status.success() { continue; }
        let info: DiskUtilInfo = match serde_json::from_slice(&info_json.stdout) { Ok(x)=>x, Err(_)=>continue };
        if info.whole_disk != Some(true) { continue; }
        if info.solid_state != Some(true) { continue; } // SSD Guardian: focus on SSDs
        let name = info.media_name.clone().or(info.io_registry_entry_name.clone()).unwrap_or_else(|| id.to_string());
        let mount = info.mount_point.clone().into_iter().collect::<Vec<_>>();
        let bus = match info.bus_protocol.as_deref().unwrap_or("").to_ascii_lowercase().as_str() {
            "nvme" | "apple fabric" | "pci-express" | "pcie" => StorageBusType::Nvme,
            "usb" => StorageBusType::Usb,
            "sata" => StorageBusType::Sata,
            _ => if info.internal == Some(true) { StorageBusType::Nvme } else { StorageBusType::Unknown },
        };
        drives.push(DriveHealthTelemetry {
            drive_id: id.to_string(),
            physical_index: idx,
            model: name,
            manufacturer: if info.internal == Some(true) { "Apple / Internal".into() } else { "External".into() },
            firmware: "Unavailable".into(),
            capacity_bytes: info.size.unwrap_or(0),
            bus_type: bus,
            mount_points: mount,
            smart_supported: false,
            unavailable_reason: Some("macOS SMART/NVMe counters are not exposed by this build; values shown are not fabricated.".into()),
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
        idx += 1;
    }
    drives
}

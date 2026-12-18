use chrono::Utc;
use guardian_core::types::{DataProvenance, DriveHealthTelemetry, StorageBusType};
use std::process::Command;

#[derive(Debug, Clone, serde::Deserialize)]
struct DiskUtilInfo {
    #[serde(rename = "DeviceIdentifier")] device_identifier: Option<String>,
    #[serde(rename = "IORegistryEntryName")] io_registry_entry_name: Option<String>,
    #[serde(rename = "VolumeName")] volume_name: Option<String>,
    #[serde(rename = "MediaName")] media_name: Option<String>,
    #[serde(rename = "Size")] size: Option<u64>,
    #[serde(rename = "SolidState")] solid_state: Option<bool>,
    #[serde(rename = "Internal")] internal: Option<bool>,
    #[serde(rename = "BusProtocol")] bus_protocol: Option<String>,
    #[serde(rename = "VirtualOrPhysical")] virtual_or_physical: Option<String>,
    #[serde(rename = "WholeDisk")] whole_disk: Option<bool>,
    #[serde(rename = "MountPoint")] mount_point: Option<String>,
    #[serde(rename = "AllDisksAndPartitions")] all_disks: Option<serde_json::Value>,
}

pub fn discover_drives() -> Vec<DriveHealthTelemetry> {
    let now_ms = Utc::now().timestamp_millis();
    let mut drives = Vec::new();
    let list = Command::new("/usr/sbin/diskutil").args(["list", "-plist"]).output();
    let Ok(list) = list else { return drives; };
    if !list.status.success() { return drives; }
    let json = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-", "-"])
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn()
        .and_then(|mut child| { use std::io::Write; if let Some(mut stdin) = child.stdin.take() { let _ = stdin.write_all(&list.stdout); } child.wait_with_output() });
    let Ok(json) = json else { return drives; };
    if !json.status.success() { return drives; }
    let v: serde_json::Value = match serde_json::from_slice(&json.stdout) { Ok(v) => v, Err(_) => return drives };
    let Some(all) = v.get("AllDisks").and_then(|x| x.as_array()) else { return drives; };

    let storage_map = storage_profiler_map();
    let smartctl = find_smartctl();
    let mut idx: u32 = 0;
    for d in all {
        let Some(id) = d.as_str() else { continue; };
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
        if info.solid_state != Some(true) { continue; }

        let name = info.media_name.clone().or(info.io_registry_entry_name.clone()).unwrap_or_else(|| id.to_string());
        let bsd = format!("/dev/{}", id);
        let mount = info.mount_point.clone().into_iter().collect::<Vec<_>>();
        let bus = match info.bus_protocol.as_deref().unwrap_or("").to_ascii_lowercase().as_str() {
            "nvme" | "apple fabric" | "pci-express" | "pcie" => StorageBusType::Nvme,
            "usb" => StorageBusType::Usb,
            "sata" => StorageBusType::Sata,
            _ => if info.internal == Some(true) { StorageBusType::Nvme } else { StorageBusType::Unknown },
        };

        let mut drive = DriveHealthTelemetry {
            drive_id: id.to_string(),
            physical_index: idx,
            model: name,
            manufacturer: if info.internal == Some(true) { "Apple / Internal".into() } else { "External".into() },
            firmware: "Unavailable".into(),
            capacity_bytes: info.size.unwrap_or(0),
            bus_type: bus,
            mount_points: mount,
            smart_supported: false,
            unavailable_reason: Some("SMART telemetry unavailable from macOS APIs for this drive.".into()),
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

        // Enrich from system_profiler storage map (SMART status / model / protocol)
        if let Some(sp) = storage_map.iter().find(|s| s.bsd_names.iter().any(|b| b == id || bsd.ends_with(b))) {
            if let Some(m) = &sp.model { if !m.is_empty() { drive.model = m.clone(); } }
            if let Some(proto) = &sp.protocol {
                let p = proto.to_ascii_lowercase();
                if p.contains("nvme") || p.contains("apple fabric") || p.contains("pci") { drive.bus_type = StorageBusType::Nvme; }
                else if p.contains("sata") { drive.bus_type = StorageBusType::Sata; }
            }
            if let Some(st) = &sp.smart_status {
                let stl = st.to_ascii_lowercase();
                if stl.contains("verified") || stl.contains("ok") {
                    drive.smart_supported = true;
                    drive.provenance = DataProvenance::Correlated;
                    drive.unavailable_reason = Some("SMART status verified (reported by macOS). Detailed counters unavailable without smartctl.".into());
                    drive.health_remaining_pct = None; // honest: no numeric counter
                } else if stl.contains("unsupported") || stl.contains("not supported") {
                    drive.smart_supported = false;
                    drive.unavailable_reason = Some(format!("SMART not supported for this drive (macOS reported: {}).", st));
                } else {
                    drive.smart_supported = true;
                    drive.provenance = DataProvenance::Correlated;
                    drive.unavailable_reason = Some(format!("SMART status: {} (detailed counters unavailable without smartctl).", st));
                }
            }
        }

        // Best source: smartctl JSON (real measured counters)
        if let Some(smartctl) = &smartctl {
            if let Some(s) = query_smartctl(smartctl, &bsd, drive.bus_type) {
                apply_smartctl(&mut drive, s);
            }
        }

        drives.push(drive);
        idx += 1;
    }
    drives
}

#[derive(Clone)]
struct StorageEntry {
    bsd_names: Vec<String>,
    model: Option<String>,
    protocol: Option<String>,
    smart_status: Option<String>,
}

fn storage_profiler_map() -> Vec<StorageEntry> {
    let mut res = Vec::new();
    // SPStorageDataType
    if let Ok(out) = Command::new("/usr/sbin/system_profiler").args(["SPStorageDataType", "-json"]).output() {
        if out.status.success() {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                if let Some(items) = v.get("SPStorageDataType").and_then(|x| x.as_array()) {
                    for item in items {
                        let mut bsd_names = Vec::new();
                        if let Some(bsd) = item.get("bsd_name").and_then(|x| x.as_str()) { if !bsd.is_empty() { bsd_names.push(bsd.to_string()); } }
                        if let Some(pd) = item.get("physical_drive") {
                            if let Some(bsd) = pd.get("bsd_name").and_then(|x| x.as_str()) { if !bsd.is_empty() && !bsd_names.iter().any(|x| x==bsd) { bsd_names.push(bsd.to_string()); } }
                            if let Some(name) = pd.get("device_name").and_then(|x| x.as_str()) { if name.starts_with("disk") && !bsd_names.iter().any(|x| x==name) { bsd_names.push(name.to_string()); } }
                        }
                        res.push(StorageEntry {
                            bsd_names,
                            model: item.get("_name").and_then(|x| x.as_str()).map(|s| s.to_string())
                                .or_else(|| item.get("physical_drive").and_then(|p| p.get("device_name")).and_then(|x| x.as_str()).map(|s| s.to_string())),
                            protocol: item.get("physical_drive").and_then(|p| p.get("protocol")).and_then(|x| x.as_str()).map(|s| s.to_string())
                                .or_else(|| item.get("physical_drive").and_then(|p| p.get("medium_type")).and_then(|x| x.as_str()).map(|s| s.to_string())),
                            smart_status: item.get("smart_status").and_then(|x| x.as_str()).map(|s| s.to_string())
                                .or_else(|| item.get("physical_drive").and_then(|p| p.get("smart_status")).and_then(|x| x.as_str()).map(|s| s.to_string()))
                                .or_else(|| item.get("physical_drive").and_then(|p| p.get("is_smart_enabled")).and_then(|x| x.as_str()).map(|s| if s=="Yes" { "Verified".to_string() } else { s.to_string() })),
                        });
                    }
                }
            }
        }
    }
    // SPNVMeDataType (Apple Silicon / NVMe)
    if let Ok(out) = Command::new("/usr/sbin/system_profiler").args(["SPNVMeDataType", "-json"]).output() {
        if out.status.success() {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                if let Some(items) = v.get("SPNVMeDataType").and_then(|x| x.as_array()) {
                    for item in items {
                        // drill into items._items
                        if let Some(nvmes) = item.get("_items").and_then(|x| x.as_array()) {
                            for n in nvmes {
                                let mut bsd_names = Vec::new();
                                if let Some(bsd) = n.get("bsd_name").and_then(|x| x.as_str()) { if !bsd.is_empty() { bsd_names.push(bsd.to_string()); } }
                                if let Some(name) = n.get("device_model").and_then(|x| x.as_str()) {
                                    // no bsd
                                    let _ = name;
                                }
                                let smart = n.get("smart_status").and_then(|x| x.as_str()).map(|s| s.to_string())
                                    .or_else(|| n.get("spnvme_smart_status").and_then(|x| x.as_str()).map(|s| s.to_string()));
                                let model = n.get("device_model").and_then(|x| x.as_str()).map(|s| s.to_string())
                                    .or_else(|| n.get("_name").and_then(|x| x.as_str()).map(|s| s.to_string()));
                                res.push(StorageEntry { bsd_names, model, protocol: Some("NVMe".into()), smart_status: smart });
                            }
                        } else {
                            let mut bsd_names = Vec::new();
                            if let Some(bsd) = item.get("bsd_name").and_then(|x| x.as_str()) { if !bsd.is_empty() { bsd_names.push(bsd.to_string()); } }
                            let smart = item.get("smart_status").and_then(|x| x.as_str()).map(|s| s.to_string());
                            let model = item.get("_name").and_then(|x| x.as_str()).map(|s| s.to_string());
                            res.push(StorageEntry { bsd_names, model, protocol: Some("NVMe".into()), smart_status: smart });
                        }
                    }
                }
            }
        }
    }
    res
}

fn find_smartctl() -> Option<String> {
    for p in ["/opt/homebrew/sbin/smartctl", "/opt/homebrew/bin/smartctl", "/usr/local/sbin/smartctl", "/usr/local/bin/smartctl", "/usr/sbin/smartctl"] {
        if std::path::Path::new(p).exists() { return Some(p.to_string()); }
    }
    // try PATH
    let out = Command::new("/usr/bin/which").arg("smartctl").output().ok()?;
    if out.status.success() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() { return Some(s); }
    }
    None
}

#[derive(Clone)]
struct SmartctlData {
    model: Option<String>,
    firmware: Option<String>,
    serial: Option<String>,
    temperature_c: Option<i32>,
    available_spare_pct: Option<u8>,
    percentage_used: Option<u8>,
    data_units_written: Option<u64>,
    host_bytes_written: Option<u64>,
    power_on_hours: Option<u64>,
    critical_warning: Option<u8>,
    health_passed: Option<bool>,
}

fn query_smartctl(smartctl: &str, bsd: &str, bus: StorageBusType) -> Option<SmartctlData> {
    // Try plain first, then -d nvme for NVMe devices.
    let mut attempts: Vec<Vec<String>> = vec![vec!["-j".into(), "-a".into(), bsd.into()]];
    if bus == StorageBusType::Nvme { attempts.insert(0, vec!["-j".into(), "-a".into(), "-d".into(), "nvme".into(), bsd.into()]); }
    for args in attempts {
        let out = Command::new(smartctl).args(&args).output().ok()?;
        // smartctl may return non-zero for warnings but still have JSON
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
        // verify it looks like smartctl json
        if v.get("json_format_version").is_none() && v.get("device").is_none() { continue; }
        let health_passed = v.get("smart_status").and_then(|s| s.get("passed")).and_then(|x| x.as_bool());
        let model = v.get("model_name").and_then(|x| x.as_str()).map(|s| s.to_string())
            .or_else(|| v.get("scsi_model_name").and_then(|x| x.as_str()).map(|s| s.to_string()));
        let firmware = v.get("firmware_version").and_then(|x| x.as_str()).map(|s| s.to_string());
        let serial = v.get("serial_number").and_then(|x| x.as_str()).map(|s| s.to_string());
        let nvme = v.get("nvme_smart_health_information_log");
        let (temp, avail, used, duw, poh, crit) = if let Some(n) = nvme {
            let temp = n.get("temperature").and_then(|x| x.as_i64()).map(|x| x as i32);
            let avail = n.get("available_spare").and_then(|x| x.as_u64()).map(|x| x.min(100) as u8);
            let used = n.get("percentage_used").and_then(|x| x.as_u64()).map(|x| x.min(100) as u8);
            let duw = n.get("data_units_written").and_then(|x| x.as_u64());
            let poh = n.get("power_on_hours").and_then(|x| x.as_u64());
            let crit = n.get("critical_warning").and_then(|x| x.as_u64()).map(|x| x.min(255) as u8);
            (temp, avail, used, duw, poh, crit)
        } else {
            // ATA
            let temp = v.get("temperature").and_then(|t| t.get("current")).and_then(|x| x.as_i64()).map(|x| x as i32);
            let poh = v.get("power_on_time").and_then(|p| p.get("hours")).and_then(|x| x.as_u64());
            (temp, None, None, None, poh, None)
        };
        let host_bytes_written = duw.map(|v| v.saturating_mul(512000));
        return Some(SmartctlData { model, firmware, serial: serial, temperature_c: temp, available_spare_pct: avail, percentage_used: used, data_units_written: duw, host_bytes_written, power_on_hours: poh, critical_warning: crit, health_passed });
    }
    None
}

fn apply_smartctl(drive: &mut DriveHealthTelemetry, s: SmartctlData) {
    if let Some(m) = s.model { if !m.is_empty() { drive.model = m; } }
    if let Some(fw) = s.firmware { if !fw.is_empty() { drive.firmware = fw; } }
    drive.smart_supported = true;
    drive.provenance = DataProvenance::DirectlyMeasured;
    drive.unavailable_reason = None;
    drive.temperature_celsius = s.temperature_c.map(|v| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16);
    drive.available_spare_pct = s.available_spare_pct;
    drive.percentage_used = s.percentage_used;
    drive.health_remaining_pct = s.percentage_used.map(|u| 100u8.saturating_sub(u));
    drive.data_units_written = s.data_units_written.map(|v| v as u128);
    drive.host_bytes_written = s.host_bytes_written;
    drive.power_on_hours = s.power_on_hours;
    drive.critical_warnings = s.critical_warning;
    // If smartctl says passed but no NVMe counters (ATA without detailed attrs), still show as supported
    if s.health_passed == Some(true) && drive.health_remaining_pct.is_none() && drive.temperature_celsius.is_none() {
        drive.unavailable_reason = Some("SMART health passed (smartctl). Detailed counters not reported for this drive.".into());
        drive.provenance = DataProvenance::DirectlyMeasured;
    }
}

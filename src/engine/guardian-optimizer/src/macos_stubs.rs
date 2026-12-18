#![allow(unused_imports)]
use guardian_core::error::{GuardianError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThrottleResult {
    pub pid: u32,
    pub process_name: String,
    pub throttled: bool,
    pub mode: String,
    pub max_bytes_per_sec: u64,
    pub message: String,
}

struct ActiveThrottle {
    process_name: String,
    previous_policy: i32,
}

pub struct ProcessThrottleRegistry {
    active: HashMap<u32, ActiveThrottle>,
}

impl ProcessThrottleRegistry {
    pub fn new() -> Self { Self { active: HashMap::new() } }
    pub fn active_pids(&self) -> Vec<u32> { self.active.keys().copied().collect() }

    pub fn throttle_process(&mut self, pid: u32, max_bytes_per_sec: u64) -> Result<ThrottleResult> {
        if pid <= 1 {
            return Err(GuardianError::PermissionDenied("Refusing to throttle critical system PID".into()));
        }
        let name = process_name(pid).unwrap_or_else(|| format!("pid-{}", pid));
        if is_protected_system_process(&name) {
            return Err(GuardianError::PermissionDenied(format!("Refusing to throttle protected system process: {}", name)));
        }

        // macOS does not support an exact bytes/sec IO cap like Windows Job Objects.
        // Best-effort: set disk IO policy to THROTTLE for the target process.
        // This requires appropriate permissions (same user or root).
        let prev = unsafe { getiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_PROCESS, pid as i32) };
        if prev == -1 {
            return Err(GuardianError::OptimizationFailed(format!(
                "Could not read IO policy for {} (PID {}). Permission denied or process gone.", name, pid
            )));
        }
        let rc = unsafe { setiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_PROCESS, pid as i32, IOPOL_THROTTLE) };
        if rc != 0 {
            return Err(GuardianError::OptimizationFailed(format!(
                "macOS denied IO throttling for {} (PID {}). Try running SSD Guardian as the same user / with permission.", name, pid
            )));
        }

        self.active.insert(pid, ActiveThrottle { process_name: name.clone(), previous_policy: prev });
        Ok(ThrottleResult {
            pid,
            process_name: name,
            throttled: true,
            mode: "macOS Disk IO Policy (THROTTLE)".into(),
            max_bytes_per_sec,
            message: "Applied macOS background disk I/O policy (best-effort). macOS does not support an exact bytes/sec cap; effect depends on system scheduler.".into(),
        })
    }

    pub fn unthrottle_process(&mut self, pid: u32) -> Result<ThrottleResult> {
        let Some(prev) = self.active.remove(&pid) else {
            return Ok(ThrottleResult { pid, process_name: format!("pid-{}", pid), throttled: false, mode: "None".into(), max_bytes_per_sec: 0, message: "Process was not actively throttled.".into() });
        };
        let restore = if prev.previous_policy >= 0 { prev.previous_policy } else { IOPOL_DEFAULT };
        let rc = unsafe { setiopolicy_np(IOPOL_TYPE_DISK, IOPOL_SCOPE_PROCESS, pid as i32, restore) };
        if rc != 0 {
            return Err(GuardianError::OptimizationFailed(format!("Failed to restore IO policy for PID {}.", pid)));
        }
        Ok(ThrottleResult {
            pid,
            process_name: prev.process_name,
            throttled: false,
            mode: "Restored".into(),
            max_bytes_per_sec: 0,
            message: "Restored previous macOS disk I/O policy.".into(),
        })
    }
}

impl Default for ProcessThrottleRegistry { fn default() -> Self { Self::new() } }

pub fn is_protected_system_process(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    matches!(n.as_str(),
        "kernel_task" | "launchd" | "windowserver" | "loginwindow" | "syslogd" | "opendirectoryd" |
        "diskarbitrationd" | "fseventsd" | "mds" | "mds_stores" | "mdworker" | "mdworker_shared" |
        "trustd" | "securityd" | "sandboxd" | "coreduetd" | "launchservicesd" | "airportd" |
        "configd" | "powerd" | "logd" | "notifyd" | "usermanagerd" | "bluetoothd" | "hidd" |
        "cfprefsd" | "distnoted" | "coreservicesd" | "systemstats" | "ssdguardianmac" | "ssd guardian"
    )
}

fn process_name(pid: u32) -> Option<String> {
    let mut buf = [0u8; 1024];
    let n = unsafe { proc_name(pid as i32, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if n <= 0 { return None; }
    let s = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr().cast()) }.to_string_lossy().into_owned();
    if s.is_empty() { None } else { Some(s) }
}

const IOPOL_TYPE_DISK: i32 = 0;
const IOPOL_SCOPE_PROCESS: i32 = 0;
const IOPOL_DEFAULT: i32 = 0;
// const IOPOL_IMPORTANT: i32 = 1;
// const IOPOL_PASSIVE: i32 = 2;
const IOPOL_THROTTLE: i32 = 3;
// const IOPOL_UTILITY: i32 = 4;

unsafe extern "C" {
    fn getiopolicy_np(iotype: i32, scope: i32, pid: i32) -> i32;
    fn setiopolicy_np(iotype: i32, scope: i32, pid: i32, iopolicy: i32) -> i32;
    fn proc_name(pid: i32, buffer: *mut libc::c_void, buffersize: u32) -> i32;
}

// keep folder guard no-op on macOS for now
pub struct FolderGuardWatcher;
impl FolderGuardWatcher { pub fn start(_max_bytes_per_folder: u64) -> Self { Self } pub fn stop(&mut self) {} }
pub fn enforce_folder_cap(_dir: &std::path::Path, _ext: &str, _max_bytes: u64) -> u64 { 0 }

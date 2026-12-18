use guardian_core::error::{GuardianError, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThrottleResult {
    pub pid: u32,
    pub process_name: String,
    pub throttled: bool,
    pub mode: String,
    pub max_bytes_per_sec: u64,
    pub message: String,
}

pub struct ProcessThrottleRegistry;
impl ProcessThrottleRegistry {
    pub fn new() -> Self { Self }
    pub fn active_pids(&self) -> Vec<u32> { vec![] }
    pub fn throttle_process(&mut self, pid: u32, max_bytes_per_sec: u64) -> Result<ThrottleResult> {
        Ok(ThrottleResult { pid, process_name: String::new(), throttled: false, mode: "Unsupported".into(), max_bytes_per_sec, message: "Process I/O throttling is not supported on macOS in this build.".into() })
    }
    pub fn unthrottle_process(&mut self, pid: u32) -> Result<ThrottleResult> {
        Ok(ThrottleResult { pid, process_name: String::new(), throttled: false, mode: "Unsupported".into(), max_bytes_per_sec: 0, message: "Process I/O throttling is not supported on macOS in this build.".into() })
    }
}

pub fn is_protected_system_process(_name: &str) -> bool { false }

pub struct FolderGuardWatcher;
impl FolderGuardWatcher {
    pub fn start(_max_bytes_per_folder: u64) -> Self { Self }
    pub fn stop(&mut self) {}
}
pub fn enforce_folder_cap(_dir: &std::path::Path, _ext: &str, _max_bytes: u64) -> u64 { 0 }

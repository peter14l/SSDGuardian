use guardian_core::error::{GuardianError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, SetIoRateControlInformationJobObject,
    JOBOBJECT_IO_RATE_CONTROL_INFORMATION,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, SetPriorityClass,
    NORMAL_PRIORITY_CLASS, PROCESS_MODE_BACKGROUND_BEGIN, PROCESS_MODE_BACKGROUND_END,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_TERMINATE,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThrottleResult {
    pub pid: u32,
    pub process_name: String,
    pub throttled: bool,
    pub mode: String,
    pub max_bytes_per_sec: u64,
    pub message: String,
}

struct ActiveJob {
    job_handle: Option<HANDLE>,
    used_background_priority: bool,
    process_name: String,
    max_bytes_per_sec: u64,
}

// SAFETY: Windows HANDLEs are thread-safe kernel handles and only accessed under Mutex.
unsafe impl Send for ActiveJob {}
unsafe impl Sync for ActiveJob {}

impl Drop for ActiveJob {
    fn drop(&mut self) {
        if let Some(h) = self.job_handle {
            if !h.is_null() {
                // SAFETY: `h` was created by CreateJobObjectW.
                unsafe {
                    CloseHandle(h);
                }
            }
        }
    }
}

/// Manages active Windows Job Object I/O rate limits and background I/O priority throttles.
pub struct ProcessThrottleRegistry {
    active: HashMap<u32, ActiveJob>,
}

impl ProcessThrottleRegistry {
    pub fn new() -> Self {
        Self {
            active: HashMap::new(),
        }
    }

    pub fn active_pids(&self) -> Vec<u32> {
        self.active.keys().copied().collect()
    }

    /// Throttles a non-system process's disk I/O using Windows Job Object I/O rate control
    /// (`SetIoRateControlInformationJobObject`) with fallback to `PROCESS_MODE_BACKGROUND_BEGIN`.
    pub fn throttle_process(&mut self, pid: u32, max_bytes_per_sec: u64) -> Result<ThrottleResult> {
        if pid <= 4 || pid == unsafe { GetCurrentProcessId() } {
            return Err(GuardianError::PermissionDenied(
                "Refusing to throttle critical system PID or SSD Guardian itself".into(),
            ));
        }

        let proc_name = query_process_name(pid).unwrap_or_else(|| format!("PID {}", pid));
        if is_protected_system_process(&proc_name) {
            return Err(GuardianError::PermissionDenied(format!(
                "Refusing to throttle protected Windows system process: {}",
                proc_name
            )));
        }

        let clamped_bps = max_bytes_per_sec.clamp(512 * 1024, 500 * 1024 * 1024);

        // Open target process with quota/set-info rights.
        // SAFETY: Standard Win32 OpenProcess call; handle is checked and closed.
        let proc_handle = unsafe {
            OpenProcess(
                PROCESS_SET_QUOTA | PROCESS_SET_INFORMATION | PROCESS_TERMINATE,
                0,
                pid,
            )
        };
        if proc_handle.is_null() {
            return Err(GuardianError::PermissionDenied(format!(
                "Cannot open {} (PID {}) for I/O throttling (may be elevated or protected)",
                proc_name, pid
            )));
        }

        // Try kernel-enforced Job Object I/O rate control first.
        // SAFETY: `CreateJobObjectW` with null security/name creates an anonymous job object.
        let job_handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if !job_handle.is_null() {
            // SAFETY: Both `job_handle` and `proc_handle` are valid handles.
            let assigned = unsafe { AssignProcessToJobObject(job_handle, proc_handle) } != 0;
            if assigned {
                let mut info = JOBOBJECT_IO_RATE_CONTROL_INFORMATION {
                    MaxIops: 0,
                    MaxBandwidth: clamped_bps as i64,
                    ReservationIops: 0,
                    VolumeName: std::ptr::null_mut(),
                    BaseIoSize: 0,
                    ControlFlags: 1, // JOB_OBJECT_IO_RATE_CONTROL_ENABLE
                };
                // SAFETY: `job_handle` is valid and `info` is properly initialized.
                let rate_ok = unsafe {
                    SetIoRateControlInformationJobObject(job_handle, &mut info)
                };
                if rate_ok == 0 {
                    unsafe {
                        CloseHandle(proc_handle);
                    }
                    self.active.insert(
                        pid,
                        ActiveJob {
                            job_handle: Some(job_handle),
                            used_background_priority: false,
                            process_name: proc_name.clone(),
                            max_bytes_per_sec: clamped_bps,
                        },
                    );
                    return Ok(ThrottleResult {
                        pid,
                        process_name: proc_name,
                        throttled: true,
                        mode: "JobObject I/O Rate Control".into(),
                        max_bytes_per_sec: clamped_bps,
                        message: format!(
                            "Capped I/O bandwidth to {:.1} MB/s via Windows Job Object",
                            clamped_bps as f64 / (1024.0 * 1024.0)
                        ),
                    });
                }
            }
            unsafe {
                CloseHandle(job_handle);
            }
        }

        // Fallback: lower I/O & memory priority via SetPriorityClass(PROCESS_MODE_BACKGROUND_BEGIN)
        // SAFETY: `proc_handle` is valid.
        let bg_ok = unsafe { SetPriorityClass(proc_handle, PROCESS_MODE_BACKGROUND_BEGIN) } != 0;
        unsafe {
            CloseHandle(proc_handle);
        }

        if bg_ok {
            self.active.insert(
                pid,
                ActiveJob {
                    job_handle: None,
                    used_background_priority: true,
                    process_name: proc_name.clone(),
                    max_bytes_per_sec: clamped_bps,
                },
            );
            Ok(ThrottleResult {
                pid,
                process_name: proc_name,
                throttled: true,
                mode: "Background I/O Priority".into(),
                max_bytes_per_sec: clamped_bps,
                message: "Lowered process to Windows Background I/O Priority".into(),
            })
        } else {
            Err(GuardianError::OptimizationFailed(format!(
                "Windows denied I/O priority/rate modification for {} (PID {})",
                proc_name, pid
            )))
        }
    }

    pub fn unthrottle_process(&mut self, pid: u32) -> Result<ThrottleResult> {
        let Some(job) = self.active.remove(&pid) else {
            return Ok(ThrottleResult {
                pid,
                process_name: format!("PID {}", pid),
                throttled: false,
                mode: "None".into(),
                max_bytes_per_sec: 0,
                message: "Process was not actively throttled".into(),
            });
        };

        if job.used_background_priority {
            // SAFETY: Standard Win32 OpenProcess + SetPriorityClass to restore normal priority.
            let h = unsafe { OpenProcess(PROCESS_SET_INFORMATION, 0, pid) };
            if !h.is_null() {
                unsafe {
                    let _ = SetPriorityClass(h, PROCESS_MODE_BACKGROUND_END);
                    let _ = SetPriorityClass(h, NORMAL_PRIORITY_CLASS);
                    CloseHandle(h);
                }
            }
        }
        // Dropping `job` automatically closes `job_handle`, releasing the Job Object limit.
        let name = job.process_name.clone();
        let bps = job.max_bytes_per_sec;
        drop(job);

        Ok(ThrottleResult {
            pid,
            process_name: name,
            throttled: false,
            mode: "Released".into(),
            max_bytes_per_sec: bps,
            message: "Released I/O throttle on process".into(),
        })
    }
}

impl Default for ProcessThrottleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub fn is_protected_system_process(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "system"
            | "registry"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "svchost.exe"
            | "dwm.exe"
            | "explorer.exe"
            | "msmpeng.exe"
            | "nissrv.exe"
            | "audiodg.exe"
            | "ssdguardian.app.exe"
    )
}

fn query_process_name(pid: u32) -> Option<String> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) } != 0;
    unsafe {
        CloseHandle(h);
    }
    if ok && len > 0 {
        let full = OsString::from_wide(&buf[..len as usize])
            .to_string_lossy()
            .into_owned();
        Some(
            std::path::Path::new(&full)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&full)
                .to_string(),
        )
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_throttle_system_and_self_pids() {
        let mut reg = ProcessThrottleRegistry::new();
        assert!(reg.throttle_process(4, 5_000_000).is_err());
        let self_pid = unsafe { GetCurrentProcessId() };
        assert!(reg.throttle_process(self_pid, 5_000_000).is_err());
        assert!(is_protected_system_process("svchost.exe"));
        assert!(!is_protected_system_process("cargo.exe"));
    }
}

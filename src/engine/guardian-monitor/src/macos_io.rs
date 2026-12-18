use chrono::Utc;
use guardian_core::types::{DataProvenance, IoEvent};
use std::collections::HashMap;
use std::ffi::CStr;
use std::mem;
use std::process::Command;

#[derive(Debug, Clone)]
struct PrevCounters {
    process_name: String,
    read_bytes: u64,
    write_bytes: u64,
}

/// Samples per-process disk I/O on macOS using `proc_pid_rusage` (RUSAGE_INFO_V2).
/// This is directly measured from the kernel per process; no fabricated values.
pub struct ProcessIoSampler {
    baselines: HashMap<u32, PrevCounters>,
}

impl ProcessIoSampler {
    pub fn new() -> Self {
        Self { baselines: HashMap::with_capacity(256) }
    }

    pub fn sample_deltas(&mut self) -> Vec<IoEvent> {
        let now_ms = Utc::now().timestamp_millis();
        let mut events = Vec::new();
        let mut seen = Vec::new();

        for pid in list_pids() {
            if pid <= 1 { continue; }
            seen.push(pid);
            if let Some((name, read_total, write_total, exe_path)) = query_pid_io(pid) {
                if let Some(prev) = self.baselines.get_mut(&pid) {
                    if prev.process_name == name && write_total >= prev.write_bytes && read_total >= prev.read_bytes {
                        let d_write = write_total - prev.write_bytes;
                        let d_read = read_total - prev.read_bytes;
                        if d_write > 0 || d_read > 0 {
                            events.push(IoEvent {
                                timestamp_ms: now_ms,
                                pid,
                                process_name: name.clone(),
                                exe_path,
                                drive_index: None,
                                read_bytes: d_read,
                                write_bytes: d_write,
                                provenance: DataProvenance::DirectlyMeasured,
                            });
                        }
                    }
                    prev.process_name = name;
                    prev.read_bytes = read_total;
                    prev.write_bytes = write_total;
                } else {
                    self.baselines.insert(pid, PrevCounters { process_name: name, read_bytes: read_total, write_bytes: write_total });
                }
            }
        }
        self.baselines.retain(|pid, _| seen.contains(pid));
        events
    }
}

impl Default for ProcessIoSampler {
    fn default() -> Self { Self::new() }
}

pub fn is_process_elevated() -> bool {
    unsafe { libc::geteuid() == 0 }
}

fn list_pids() -> Vec<u32> {
    // Use sysctl kern.proc.all via ps as a portable fallback; keeps dependencies minimal.
    // We only need PIDs; ps is available on all macOS systems.
    let out = Command::new("/bin/ps").args(["-axo", "pid="]).output();
    let Ok(out) = out else { return Vec::new(); };
    if !out.status.success() { return Vec::new(); }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().parse::<u32>().ok())
        .collect()
}

#[repr(C)]
struct RusageInfoV2 {
    ri_uuid: [u8; 16],
    ri_user_time: u64,
    ri_system_time: u64,
    ri_pkg_idle_wkups: u64,
    ri_interrupt_wkups: u64,
    ri_pageins: u64,
    ri_wired_size: u64,
    ri_resident_size: u64,
    ri_phys_footprint: u64,
    ri_proc_start_abstime: u64,
    ri_proc_exit_abstime: u64,
    ri_child_user_time: u64,
    ri_child_system_time: u64,
    ri_child_pkg_idle_wkups: u64,
    ri_child_interrupt_wkups: u64,
    ri_child_pageins: u64,
    ri_child_elapsed_abstime: u64,
    ri_diskio_bytesread: u64,
    ri_diskio_byteswritten: u64,
}

const RUSAGE_INFO_V2: i32 = 2;

unsafe extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut libc::c_void) -> i32;
    fn proc_name(pid: i32, buffer: *mut libc::c_void, buffersize: u32) -> i32;
    fn proc_pidpath(pid: i32, buffer: *mut libc::c_void, buffersize: u32) -> i32;
}

fn query_pid_io(pid: u32) -> Option<(String, u64, u64, Option<String>)> {
    let mut ri: RusageInfoV2 = unsafe { mem::zeroed() };
    let ret = unsafe { proc_pid_rusage(pid as i32, RUSAGE_INFO_V2, (&mut ri as *mut RusageInfoV2).cast()) };
    if ret != 0 { return None; }

    let mut name_buf = [0u8; 1024];
    let n = unsafe { proc_name(pid as i32, name_buf.as_mut_ptr().cast(), name_buf.len() as u32) };
    let mut name = if n > 0 {
        unsafe { CStr::from_ptr(name_buf.as_ptr().cast()) }.to_string_lossy().into_owned()
    } else {
        String::new()
    };
    if name.is_empty() {
        // fallback to basename of path
        name = format!("pid-{}", pid);
    }

    let mut path_buf = [0u8; 4096];
    let p = unsafe { proc_pidpath(pid as i32, path_buf.as_mut_ptr().cast(), path_buf.len() as u32) };
    let exe_path = if p > 0 {
        let s = unsafe { CStr::from_ptr(path_buf.as_ptr().cast()) }.to_string_lossy().into_owned();
        if s.is_empty() { None } else {
            if name.starts_with("pid-") {
                if let Some(base) = std::path::Path::new(&s).file_name().and_then(|x| x.to_str()) {
                    name = base.to_string();
                }
            }
            Some(s)
        }
    } else { None };

    Some((name, ri.ri_diskio_bytesread, ri.ri_diskio_byteswritten, exe_path))
}

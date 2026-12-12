use chrono::Utc;
use guardian_core::types::{DataProvenance, IoEvent};
use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessIoCounters, OpenProcess, QueryFullProcessImageNameW, IO_COUNTERS,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Debug, Clone)]
struct PrevCounters {
    process_name: String,
    read_bytes: u64,
    write_bytes: u64,
}

/// Samples Windows process I/O counters (`GetProcessIoCounters`) without requiring admin rights.
/// Tracks per-(PID, name) baselines to handle PID reuse cleanly.
pub struct ProcessIoSampler {
    baselines: HashMap<u32, PrevCounters>,
}

impl ProcessIoSampler {
    pub fn new() -> Self {
        Self {
            baselines: HashMap::with_capacity(256),
        }
    }

    /// Samples all accessible running processes and returns delta I/O events since the last sample.
    /// On the very first sample for a process, establishes the baseline without emitting a synthetic spike.
    pub fn sample_deltas(&mut self) -> Vec<IoEvent> {
        let now_ms = Utc::now().timestamp_millis();
        let mut events = Vec::new();
        let mut seen_pids = Vec::with_capacity(256);

        // SAFETY: CreateToolhelp32Snapshot with TH32CS_SNAPPROCESS is a standard read-only Win32 API.
        // We validate the returned handle against INVALID_HANDLE_VALUE and always close it.
        let snapshot: HANDLE = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return events;
        }

        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        // SAFETY: `entry` is initialized with `dwSize` set to sizeof(PROCESSENTRY32W).
        let mut has_next = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
        while has_next {
            let pid = entry.th32ProcessID;
            if pid > 4 {
                seen_pids.push(pid);
                let name = utf16_cstr_to_string(&entry.szExeFile);
                if let Some((read_total, write_total, exe_path)) = query_process_io(pid) {
                    if let Some(prev) = self.baselines.get_mut(&pid) {
                        // Guard against PID reuse or counter reset.
                        if prev.process_name == name
                            && write_total >= prev.write_bytes
                            && read_total >= prev.read_bytes
                        {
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
                        self.baselines.insert(
                            pid,
                            PrevCounters {
                                process_name: name,
                                read_bytes: read_total,
                                write_bytes: write_total,
                            },
                        );
                    }
                }
            }
            // SAFETY: `snapshot` is valid and `entry` has valid `dwSize`.
            has_next = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
        }

        // SAFETY: `snapshot` is a valid handle from CreateToolhelp32Snapshot.
        unsafe {
            CloseHandle(snapshot);
        }

        // Prune terminated PIDs so baseline map never leaks memory.
        self.baselines.retain(|pid, _| seen_pids.contains(pid));
        events
    }
}

impl Default for ProcessIoSampler {
    fn default() -> Self {
        Self::new()
    }
}

fn query_process_io(pid: u32) -> Option<(u64, u64, Option<String>)> {
    // SAFETY: OpenProcess with PROCESS_QUERY_LIMITED_INFORMATION is read-only.
    // Returned handle is checked for null and closed before returning.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }

    let mut io: IO_COUNTERS = unsafe { std::mem::zeroed() };
    // SAFETY: `handle` is valid and `io` is properly aligned and sized.
    let ok = unsafe { GetProcessIoCounters(handle, &mut io) } != 0;

    let exe_path = if ok {
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        // SAFETY: `handle` is valid, `buf` is a mutable stack buffer of `len` u16 elements.
        let path_ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) } != 0;
        if path_ok && len > 0 {
            Some(OsString::from_wide(&buf[..len as usize]).to_string_lossy().into_owned())
        } else {
            None
        }
    } else {
        None
    };

    // SAFETY: `handle` is a valid process handle.
    unsafe {
        CloseHandle(handle);
    }

    if ok {
        Some((io.ReadTransferCount, io.WriteTransferCount, exe_path))
    } else {
        None
    }
}

fn utf16_cstr_to_string(slice: &[u16]) -> String {
    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    OsString::from_wide(&slice[..len])
        .to_string_lossy()
        .into_owned()
}

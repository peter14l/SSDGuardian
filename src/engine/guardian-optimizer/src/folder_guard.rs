use crate::safety::validate_safe_user_path;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::SystemTime;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadDirectoryChangesW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED,
    FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use windows_sys::Win32::System::IO::{CancelIoEx, OVERLAPPED};

/// Watches user-scoped CrashDumps and SSDGuardian logs using overlapped `ReadDirectoryChangesW`
/// and prunes oldest files when total folder size exceeds `max_bytes`.
/// Uses a manual-reset stop event so `stop()` wakes immediately without blocking.
pub struct FolderGuardWatcher {
    running: Arc<AtomicBool>,
    stop_event: HANDLE,
    workers: Vec<JoinHandle<()>>,
}

// SAFETY: `stop_event` is a Win32 event handle signaled via `SetEvent` on shutdown.
unsafe impl Send for FolderGuardWatcher {}
unsafe impl Sync for FolderGuardWatcher {}

impl FolderGuardWatcher {
    pub fn start(max_bytes_per_folder: u64) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        // SAFETY: Standard manual-reset Win32 event.
        let stop_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        let mut workers = Vec::new();

        if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            let targets = [
                (local.join("CrashDumps"), "dmp"),
                (local.join("SSDGuardian").join("logs"), "log"),
            ];
            for (dir, ext) in targets {
                if validate_safe_user_path(&dir).is_ok() {
                    let r = Arc::clone(&running);
                    let ext_owned = ext.to_string();
                    let ev = stop_event as usize;
                    workers.push(thread::spawn(move || {
                        watch_folder_loop(&dir, &ext_owned, max_bytes_per_folder, r, ev as HANDLE);
                    }));
                }
            }
        }

        Self {
            running,
            stop_event,
            workers,
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if !self.stop_event.is_null() {
            // SAFETY: `stop_event` is a valid Win32 event handle.
            unsafe {
                SetEvent(self.stop_event);
            }
        }
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
        if !self.stop_event.is_null() {
            // SAFETY: All worker threads have joined; safe to close `stop_event`.
            unsafe {
                CloseHandle(self.stop_event);
            }
            self.stop_event = std::ptr::null_mut();
        }
    }
}

impl Drop for FolderGuardWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

fn watch_folder_loop(
    dir: &Path,
    ext: &str,
    max_bytes: u64,
    running: Arc<AtomicBool>,
    stop_event: HANDLE,
) {
    let _ = enforce_folder_cap(dir, ext, max_bytes);

    while running.load(Ordering::Relaxed) {
        if !dir.exists() {
            if !stop_event.is_null() {
                let handles = [stop_event];
                unsafe {
                    WaitForMultipleObjects(1, handles.as_ptr(), 0, 5000);
                }
            } else {
                thread::sleep(std::time::Duration::from_secs(5));
            }
            continue;
        }

        let wide: Vec<u16> = OsStr::new(dir)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: Opening directory with FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED.
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            )
        };

        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            break;
        }

        let io_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if io_event.is_null() {
            unsafe {
                CloseHandle(handle);
            }
            break;
        }

        let mut buf = [0u8; 4096];
        while running.load(Ordering::Relaxed) {
            let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
            overlapped.hEvent = io_event;
            let mut bytes_returned = 0u32;

            // SAFETY: Overlapped ReadDirectoryChangesW on valid directory handle.
            let ok = unsafe {
                ReadDirectoryChangesW(
                    handle,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    0,
                    FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE,
                    &mut bytes_returned,
                    &mut overlapped,
                    None,
                )
            };
            if ok == 0 {
                break;
            }

            let wait_handles = [stop_event, io_event];
            let wait_res = unsafe { WaitForMultipleObjects(2, wait_handles.as_ptr(), 0, u32::MAX) };
            if wait_res == WAIT_OBJECT_0 || !running.load(Ordering::Relaxed) {
                unsafe {
                    CancelIoEx(handle, &overlapped);
                }
                break;
            }
            let _ = enforce_folder_cap(dir, ext, max_bytes);
        }

        unsafe {
            CloseHandle(io_event);
            CloseHandle(handle);
        }
    }
}

/// Enforces `max_bytes` cap on files matching `ext` inside `dir`, removing oldest first.
pub fn enforce_folder_cap(dir: &Path, ext: &str, max_bytes: u64) -> u64 {
    if !dir.exists() || validate_safe_user_path(dir).is_err() {
        return 0;
    }

    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total = 0u64;

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten().take(1000) {
            let p = entry.path();
            if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some(ext) {
                if let Ok(meta) = entry.metadata() {
                    let size = meta.len();
                    let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                    total = total.saturating_add(size);
                    files.push((p, size, modified));
                }
            }
        }
    }

    if total <= max_bytes {
        return 0;
    }

    files.sort_by_key(|(_, _, modified)| *modified);
    let mut freed = 0u64;
    for (path, size, _) in files {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
            freed = freed.saturating_add(size);
        }
    }
    freed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_cap_prunes_oldest_files_only_when_over_limit() {
        let dir = std::env::temp_dir().join(format!("ssdg-cap-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f1 = dir.join("old.dmp");
        let f2 = dir.join("new.dmp");
        std::fs::write(&f1, vec![1u8; 1024]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&f2, vec![2u8; 1024]).unwrap();

        let freed = enforce_folder_cap(&dir, "dmp", 1200);
        assert_eq!(freed, 1024);
        assert!(!f1.exists());
        assert!(f2.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Stable C ABI for SSD Guardian's Rust monitoring, telemetry, intelligence, and optimization engine.
//!
//! # Memory Ownership
//! - `guardian_engine_create` returns an opaque `*mut GuardianEngineHandle` owned by the caller,
//!   which MUST be freed with `guardian_engine_destroy`.
//! - Any `*mut c_char` returned by `guardian_*_json` or `guardian_execute_*` is heap-allocated
//!   C string owned by the caller, which MUST be freed with `guardian_string_free`.

use chrono::Utc;
use guardian_core::config::{EngineConfig, ProtectionProfile};
use guardian_core::logging::init_logging;
use guardian_core::types::{
    DriveHealthTelemetry, EngineStatusSnapshot, OptimizationExecutionResult, WorkloadCategory,
};
use guardian_core::ABI_VERSION;
use guardian_intelligence::{
    classify_process, detect_patterns_with_profile, generate_recommendations,
};
use guardian_monitor::{is_process_elevated, IoAggregator, ProcessIoSampler};
use guardian_optimizer::{
    execute_optimization_with_profile, is_protected_system_process, rollback_optimization,
    FolderGuardWatcher, ProcessThrottleRegistry, ThrottleResult,
};
use guardian_storage::GuardianDb;
use guardian_telemetry::discover_drives;
#[cfg(target_os = "windows")]
use guardian_telemetry::query_system_storage_health;
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

struct EngineState {
    config: EngineConfig,
    aggregator: IoAggregator,
    drives: Vec<DriveHealthTelemetry>,
    db: Option<GuardianDb>,
    applied_optimizations: HashSet<String>,
    throttle_registry: ProcessThrottleRegistry,
    last_error: Option<String>,
}

pub struct GuardianEngineHandle {
    state: Arc<Mutex<EngineState>>,
    running: Arc<AtomicBool>,
    started_at: Instant,
    worker: Option<JoinHandle<()>>,
    folder_guard: Option<FolderGuardWatcher>,
    etw_active: bool,
}

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new("{\"error\":\"interior nul\"}").expect("valid fallback"))
        .into_raw()
}

fn to_json_ptr<T: serde::Serialize>(val: &T) -> *mut c_char {
    match serde_json::to_string(val) {
        Ok(json) => to_c_string(json),
        Err(e) => to_c_string(format!("{{\"error\":\"{}\"}}", e)),
    }
}

/// Returns the C ABI version implemented by this DLL.
#[unsafe(no_mangle)]
pub extern "C" fn guardian_abi_version() -> u32 {
    ABI_VERSION
}

/// Frees a C string previously returned by `guardian_ffi`. Null pointers are safely ignored.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        // SAFETY: `ptr` was created by `CString::into_raw` in this DLL.
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}

/// Creates a new engine instance using optional JSON config (or defaults if null/empty).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_engine_create(config_json: *const c_char) -> *mut GuardianEngineHandle {
    init_logging();

    let mut config = EngineConfig::default();
    if !config_json.is_null() {
        // SAFETY: Caller guarantees `config_json` is a valid null-terminated UTF-8 C string.
        if let Ok(raw) = unsafe { CStr::from_ptr(config_json) }.to_str() {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                if let Ok(parsed) = serde_json::from_str::<EngineConfig>(trimmed) {
                    if parsed.validate().is_ok() {
                        config = parsed;
                    }
                }
            }
        }
    }

    let mut applied_optimizations = HashSet::new();
    let mut last_error = None;
    let db = match GuardianDb::open(&config.db_path) {
        Ok(db) => {
            if let Ok(hist) = db.get_optimization_history(100) {
                for entry in hist {
                    if !entry.dry_run && entry.success {
                        applied_optimizations.insert(entry.recommendation_id);
                    }
                }
            }
            Some(db)
        }
        Err(e) => {
            last_error = Some(format!("Database init fallback: {}", e));
            GuardianDb::open_in_memory().ok()
        }
    };

    let drives = discover_drives();
    let aggregator = IoAggregator::new(config.max_ring_events, config.max_timeseries_buckets);

    let handle = Box::new(GuardianEngineHandle {
        state: Arc::new(Mutex::new(EngineState {
            config,
            aggregator,
            drives,
            db,
            applied_optimizations,
            throttle_registry: ProcessThrottleRegistry::new(),
            last_error,
        })),
        running: Arc::new(AtomicBool::new(false)),
        started_at: Instant::now(),
        worker: None,
        folder_guard: None,
        etw_active: false,
    });

    Box::into_raw(handle)
}

/// Starts the background storage monitoring loop. Safe to call multiple times.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_engine_start(handle: *mut GuardianEngineHandle) -> i32 {
    if handle.is_null() {
        return -1;
    }
    // SAFETY: Caller guarantees `handle` is a valid pointer from `guardian_engine_create`.
    let engine = unsafe { &mut *handle };
    if engine.running.swap(true, Ordering::SeqCst) {
        return 0; // Already running
    }

    let state = Arc::clone(&engine.state);
    let running = Arc::clone(&engine.running);

    // Start real-time 256 MB folder cap watcher for CrashDumps & SSDGuardian logs
    engine.folder_guard = Some(FolderGuardWatcher::start(256 * 1024 * 1024));

    let worker = thread::spawn(move || {
        let mut sampler = ProcessIoSampler::new();
        // Initial baseline sample (emits no synthetic spike)
        let _ = sampler.sample_deltas();

        let mut tick_count: u64 = 0;
        let mut runaway_streaks: HashMap<u32, u32> = HashMap::new();
        while running.load(Ordering::Relaxed) {
            let interval_ms = {
                let st = state.lock();
                st.config.sampling_interval_ms
            };

            // Sleep in small increments so shutdown is responsive (< 200ms).
            let mut slept = 0u64;
            while slept < interval_ms && running.load(Ordering::Relaxed) {
                let step = (interval_ms - slept).min(200);
                thread::sleep(Duration::from_millis(step));
                slept += step;
            }
            if !running.load(Ordering::Relaxed) {
                break;
            }

            let batch = sampler.sample_deltas();
            let now_ms = Utc::now().timestamp_millis();
            tick_count = tick_count.saturating_add(1);

            let mut st = state.lock();
            st.aggregator
                .ingest_batch(batch, now_ms, interval_ms, classify_process);

            // Automated Runaway-Writer Guard (opt-in under Balanced / Developer)
            if st.config.auto_throttle_runaway
                && st.config.protection_profile != ProtectionProfile::Conservative
            {
                let procs_snap = st.aggregator.top_processes(30);
                let mut active_high = Vec::new();
                for p in &procs_snap {
                    let eligible_cat = matches!(
                        p.category,
                        WorkloadCategory::BackgroundApps
                            | WorkloadCategory::Browsers
                            | WorkloadCategory::Unknown
                    );
                    if eligible_cat
                        && !is_protected_system_process(&p.process_name)
                        && p.write_rate_bps > 25.0 * 1024.0 * 1024.0
                    {
                        let streak = runaway_streaks.entry(p.pid).or_insert(0);
                        *streak = streak.saturating_add(1);
                        active_high.push((p.pid, p.process_name.clone(), *streak));
                    } else {
                        runaway_streaks.remove(&p.pid);
                    }
                }
                for (pid, name, streak) in active_high {
                    if streak >= 15 && !st.throttle_registry.active_pids().contains(&pid) {
                        if let Ok(res) = st.throttle_registry.throttle_process(pid, 5 * 1024 * 1024) {
                            st.last_error = Some(format!(
                                "Auto-throttled runaway writer {} (PID {}) to 5 MB/s: {}",
                                name, pid, res.message
                            ));
                        }
                    }
                }
            } else {
                runaway_streaks.clear();
            }

            // Persist batched summary every 5 ticks (~10s) to minimize SQLite disk writes.
            if tick_count % 5 == 0 {
                let drives_snap = st.drives.clone();
                let procs_snap = st.aggregator.top_processes(30);
                let ts_snap = st.aggregator.timeseries();
                let retention_days = st.config.retention_days;
                let max_size_mb = st.config.db_max_size_mb;
                let mut persist_err = None;
                if let Some(ref mut db) = st.db {
                    if let Err(e) = db.persist_batch(&drives_snap, &procs_snap, &ts_snap) {
                        persist_err = Some(e.to_string());
                    }
                    if tick_count % 30 == 0 {
                        let _ = db.enforce_retention(retention_days, max_size_mb);
                    }
                }
                if let Some(err) = persist_err {
                    st.last_error = Some(err);
                }
            }
        }
    });

    engine.worker = Some(worker);
    0
}

/// Stops the background monitoring loop cleanly.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_engine_stop(handle: *mut GuardianEngineHandle) -> i32 {
    if handle.is_null() {
        return -1;
    }
    // SAFETY: Caller guarantees `handle` is valid.
    let engine = unsafe { &mut *handle };
    engine.running.store(false, Ordering::SeqCst);
    if let Some(mut fg) = engine.folder_guard.take() {
        fg.stop();
    }
    if let Some(worker) = engine.worker.take() {
        let _ = worker.join();
    }
    0
}

/// Stops monitoring and frees the engine handle. Null pointers are safely ignored.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_engine_destroy(handle: *mut GuardianEngineHandle) {
    if handle.is_null() {
        return;
    }
    // SAFETY: `handle` was allocated via `Box::into_raw` in `guardian_engine_create`.
    unsafe {
        let _ = guardian_engine_stop(handle);
        let _ = Box::from_raw(handle);
    }
}

/// Refreshes physical drive discovery and NVMe/SMART telemetry.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_refresh_drives(handle: *mut GuardianEngineHandle) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let fresh = discover_drives();
    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let mut st = engine.state.lock();
    st.drives = fresh;
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_status_json(handle: *mut GuardianEngineHandle) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("{\"error\":\"null handle\"}".into());
    }
    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let st = engine.state.lock();
    let elevated = is_process_elevated();
    let snap = EngineStatusSnapshot {
        abi_version: ABI_VERSION,
        engine_version: env!("CARGO_PKG_VERSION").to_string(),
        is_monitoring: engine.running.load(Ordering::Relaxed),
        etw_active: engine.etw_active,
        monitoring_mode: {
            #[cfg(target_os = "windows")]
            { if elevated { "ProcessIoCounters + Elevated Telemetry".into() } else { "ProcessIoCounters (Standard User)".into() } }
            #[cfg(target_os = "macos")]
            { if elevated { "macOS proc_pid_rusage (root)".into() } else { "macOS proc_pid_rusage (user)".into() } }
            #[cfg(not(any(target_os="windows", target_os="macos")))]
            { "Unsupported platform".into() }
        },
        dropped_events: st.aggregator.dropped_events(),
        total_events_processed: st.aggregator.total_events_processed(),
        uptime_seconds: engine.started_at.elapsed().as_secs(),
        last_error: st.last_error.clone(),
    };
    to_json_ptr(&snap)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_drives_json(handle: *mut GuardianEngineHandle) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let st = engine.state.lock();
    to_json_ptr(&st.drives)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_processes_json(
    handle: *mut GuardianEngineHandle,
    limit: u32,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let st = engine.state.lock();
    let list = st.aggregator.top_processes(limit.max(1).min(512) as usize);
    to_json_ptr(&list)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_timeseries_json(
    handle: *mut GuardianEngineHandle,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let st = engine.state.lock();
    let ts = st.aggregator.timeseries();
    to_json_ptr(&ts)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_patterns_json(
    handle: *mut GuardianEngineHandle,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let st = engine.state.lock();
    let procs = st.aggregator.top_processes(100);
    let ts = st.aggregator.timeseries();
    let patterns = detect_patterns_with_profile(&procs, &ts, st.config.protection_profile);
    to_json_ptr(&patterns)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_recommendations_json(
    handle: *mut GuardianEngineHandle,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let st = engine.state.lock();
    let procs = st.aggregator.top_processes(100);
    let ts = st.aggregator.timeseries();
    let patterns = detect_patterns_with_profile(&procs, &ts, st.config.protection_profile);
    let recs = generate_recommendations(&procs, &patterns, &st.applied_optimizations);
    to_json_ptr(&recs)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_optimization_history_json(
    handle: *mut GuardianEngineHandle,
    limit: u32,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let st = engine.state.lock();
    if let Some(ref db) = st.db {
        if let Ok(hist) = db.get_optimization_history(limit.max(1).min(200) as usize) {
            return to_json_ptr(&hist);
        }
    }
    to_c_string("[]".into())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_execute_optimization(
    handle: *mut GuardianEngineHandle,
    id_utf8: *const c_char,
    dry_run: bool,
    user_confirmed: bool,
) -> *mut c_char {
    if handle.is_null() || id_utf8.is_null() {
        return to_json_ptr(&OptimizationExecutionResult {
            recommendation_id: "".into(),
            dry_run,
            success: false,
            message: "Invalid null argument".into(),
            affected_paths: Vec::new(),
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: Utc::now().timestamp_millis(),
        });
    }

    // SAFETY: `id_utf8` is checked non-null and expected to be null-terminated UTF-8.
    let id = match unsafe { CStr::from_ptr(id_utf8) }.to_str() {
        Ok(s) => s,
        Err(_) => {
            return to_json_ptr(&OptimizationExecutionResult {
                recommendation_id: "".into(),
                dry_run,
                success: false,
                message: "Invalid UTF-8 recommendation id".into(),
                affected_paths: Vec::new(),
                bytes_reclaimed_or_saved: 0,
                rollback_token: None,
                executed_at_ms: Utc::now().timestamp_millis(),
            })
        }
    };

    let profile = {
        let engine = unsafe { &*handle };
        engine.state.lock().config.protection_profile
    };

    let result = match execute_optimization_with_profile(id, dry_run, user_confirmed, profile) {
        Ok(res) => res,
        Err(e) => OptimizationExecutionResult {
            recommendation_id: id.into(),
            dry_run,
            success: false,
            message: e.to_string(),
            affected_paths: Vec::new(),
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: Utc::now().timestamp_millis(),
        },
    };

    // SAFETY: `handle` is valid.
    let engine = unsafe { &*handle };
    let mut st = engine.state.lock();
    if result.success && !result.dry_run {
        st.applied_optimizations.insert(id.to_string());
    }
    if !result.dry_run {
        if let Some(ref db) = st.db {
            let _ = db.record_optimization(&result);
        }
    }

    to_json_ptr(&result)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_rollback_optimization(
    handle: *mut GuardianEngineHandle,
    token_utf8: *const c_char,
) -> *mut c_char {
    if handle.is_null() || token_utf8.is_null() {
        return to_c_string("{\"success\":false,\"message\":\"Invalid null argument\"}".into());
    }
    // SAFETY: `token_utf8` is checked non-null.
    let token = match unsafe { CStr::from_ptr(token_utf8) }.to_str() {
        Ok(s) => s,
        Err(_) => return to_c_string("{\"success\":false,\"message\":\"Invalid UTF-8\"}".into()),
    };

    match rollback_optimization(token) {
        Ok(msg) => to_json_ptr(&serde_json::json!({ "success": true, "message": msg })),
        Err(e) => to_json_ptr(&serde_json::json!({ "success": false, "message": e.to_string() })),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_set_protection_profile(
    handle: *mut GuardianEngineHandle,
    profile_utf8: *const c_char,
) -> i32 {
    if handle.is_null() || profile_utf8.is_null() {
        return -1;
    }
    let Ok(raw) = (unsafe { CStr::from_ptr(profile_utf8) }).to_str() else {
        return -1;
    };
    let parsed = match raw.trim() {
        "Balanced" => ProtectionProfile::Balanced,
        "Developer" => ProtectionProfile::Developer,
        "Conservative" => ProtectionProfile::Conservative,
        _ => return -1,
    };
    let engine = unsafe { &*handle };
    engine.state.lock().config.protection_profile = parsed;
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_system_storage_health_json(
    handle: *mut GuardianEngineHandle,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("{}".into());
    }
    #[cfg(target_os = "windows")]
    {
        let health = query_system_storage_health();
        return to_json_ptr(&health);
    }
    #[cfg(not(target_os = "windows"))]
    {
        return to_c_string("{\"supported\":false,\"reason\":\"System storage health query is only available on Windows in this build.\"}".into());
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_throttle_process(
    handle: *mut GuardianEngineHandle,
    pid: u32,
    max_bytes_per_sec: u64,
    user_confirmed: bool,
) -> *mut c_char {
    if handle.is_null() {
        return to_json_ptr(&ThrottleResult {
            pid,
            process_name: String::new(),
            throttled: false,
            mode: "Error".into(),
            max_bytes_per_sec,
            message: "Null handle".into(),
        });
    }
    if !user_confirmed {
        return to_json_ptr(&ThrottleResult {
            pid,
            process_name: String::new(),
            throttled: false,
            mode: "Denied".into(),
            max_bytes_per_sec,
            message: "Explicit user confirmation required to throttle process I/O".into(),
        });
    }
    let engine = unsafe { &*handle };
    let mut st = engine.state.lock();
    if st.config.protection_profile == ProtectionProfile::Conservative {
        return to_json_ptr(&ThrottleResult {
            pid,
            process_name: String::new(),
            throttled: false,
            mode: "Blocked".into(),
            max_bytes_per_sec,
            message: "Conservative profile is read-only; switch to Balanced or Developer to throttle I/O.".into(),
        });
    }
    match st.throttle_registry.throttle_process(pid, max_bytes_per_sec) {
        Ok(res) => to_json_ptr(&res),
        Err(e) => to_json_ptr(&ThrottleResult {
            pid,
            process_name: String::new(),
            throttled: false,
            mode: "Error".into(),
            max_bytes_per_sec,
            message: e.to_string(),
        }),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_unthrottle_process(
    handle: *mut GuardianEngineHandle,
    pid: u32,
) -> *mut c_char {
    if handle.is_null() {
        return to_json_ptr(&ThrottleResult {
            pid,
            process_name: String::new(),
            throttled: false,
            mode: "Error".into(),
            max_bytes_per_sec: 0,
            message: "Null handle".into(),
        });
    }
    let engine = unsafe { &*handle };
    let mut st = engine.state.lock();
    match st.throttle_registry.unthrottle_process(pid) {
        Ok(res) => to_json_ptr(&res),
        Err(e) => to_json_ptr(&ThrottleResult {
            pid,
            process_name: String::new(),
            throttled: false,
            mode: "Error".into(),
            max_bytes_per_sec: 0,
            message: e.to_string(),
        }),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_set_auto_throttle(
    handle: *mut GuardianEngineHandle,
    enabled: bool,
) -> i32 {
    if handle.is_null() {
        return -1;
    }
    let engine = unsafe { &*handle };
    engine.state.lock().config.auto_throttle_runaway = enabled;
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn guardian_get_throttled_pids_json(
    handle: *mut GuardianEngineHandle,
) -> *mut c_char {
    if handle.is_null() {
        return to_c_string("[]".into());
    }
    let engine = unsafe { &*handle };
    let st = engine.state.lock();
    to_json_ptr(&st.throttle_registry.active_pids())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_lifecycle_and_null_guards() {
        assert_eq!(guardian_abi_version(), ABI_VERSION);
        unsafe {
            guardian_string_free(std::ptr::null_mut());
            guardian_engine_destroy(std::ptr::null_mut());
            assert_eq!(guardian_engine_start(std::ptr::null_mut()), -1);

            let cfg = CString::new("{}").unwrap();
            let engine = guardian_engine_create(cfg.as_ptr());
            assert!(!engine.is_null());
            assert_eq!(guardian_engine_start(engine), 0);
            let status_ptr = guardian_get_status_json(engine);
            let status_str = CStr::from_ptr(status_ptr).to_str().unwrap();
            assert!(status_str.contains("\"is_monitoring\":true"));
            guardian_string_free(status_ptr);

            let drives_ptr = guardian_get_drives_json(engine);
            assert!(!drives_ptr.is_null());
            guardian_string_free(drives_ptr);

            assert_eq!(guardian_engine_stop(engine), 0);
            guardian_engine_destroy(engine);
        }
    }
}

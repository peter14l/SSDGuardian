use chrono::Utc;
use guardian_core::config::ProtectionProfile;
use guardian_core::error::{GuardianError, Result};
use guardian_core::types::OptimizationExecutionResult;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub fn execute_optimization(recommendation_id: &str, dry_run: bool, user_confirmed: bool) -> Result<OptimizationExecutionResult> {
    execute_optimization_with_profile(recommendation_id, dry_run, user_confirmed, ProtectionProfile::Balanced)
}

pub fn execute_optimization_with_profile(
    recommendation_id: &str,
    dry_run: bool,
    user_confirmed: bool,
    profile: ProtectionProfile,
) -> Result<OptimizationExecutionResult> {
    if !dry_run && !user_confirmed {
        return Err(GuardianError::PermissionDenied("Explicit user confirmation is required to apply optimizations".into()));
    }
    if !dry_run && profile == ProtectionProfile::Conservative {
        return Err(GuardianError::PermissionDenied("Conservative protection profile is read-only. Switch to Balanced or Developer in Settings.".into()));
    }
    let now_ms = Utc::now().timestamp_millis();
    match recommendation_id {
        "opt_macos_user_caches" => cleanup_dir(recommendation_id, &home().join("Library/Caches"), Duration::from_secs(30*86_400), None, dry_run, now_ms),
        "opt_macos_logs" => cleanup_dir(recommendation_id, &home().join("Library/Logs"), Duration::from_secs(30*86_400), Some("log"), dry_run, now_ms),
        "opt_macos_xcode_derived" => cleanup_dir(recommendation_id, &home().join("Library/Developer/Xcode/DerivedData"), Duration::from_secs(14*86_400), None, dry_run, now_ms),
        "opt_macos_trash_old" => cleanup_dir(recommendation_id, &home().join(".Trash"), Duration::from_secs(30*86_400), None, dry_run, now_ms),
        "opt_temp_cleanup" => cleanup_dir(recommendation_id, &std::env::temp_dir(), Duration::from_secs(7*86_400), None, dry_run, now_ms),
        _ => Err(GuardianError::InvalidInput(format!("Optimization '{}' is not supported on macOS in this build.", recommendation_id))),
    }
}

pub fn rollback_optimization(_rollback_token_json: &str) -> Result<String> {
    Err(GuardianError::InvalidInput("No reversible macOS optimizations have been applied in this build.".into()))
}

fn home() -> PathBuf { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")) }

fn cleanup_dir(id: &str, dir: &Path, max_age: Duration, ext_filter: Option<&str>, dry_run: bool, now_ms: i64) -> Result<OptimizationExecutionResult> {
    if !dir.exists() {
        return Ok(OptimizationExecutionResult { recommendation_id: id.into(), dry_run, success: true,
            message: format!("Directory {} does not exist; 0 bytes to clean.", dir.display()),
            affected_paths: vec![], bytes_reclaimed_or_saved: 0, rollback_token: None, executed_at_ms: now_ms });
    }
    // Safety: only allow paths under HOME or temp
    let home = home();
    let canon = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let home_c = home.canonicalize().unwrap_or(home.clone());
    let tmp_c = std::env::temp_dir().canonicalize().unwrap_or(std::env::temp_dir());
    if !(canon.starts_with(&home_c) || canon.starts_with(&tmp_c)) {
        return Err(GuardianError::PermissionDenied(format!("Refusing to modify path outside user scope: {}", dir.display())));
    }
    let cutoff = SystemTime::now().checked_sub(max_age).unwrap_or(SystemTime::UNIX_EPOCH);
    let mut total: u64 = 0; let mut count: usize = 0; let mut removed: usize = 0; let mut sample = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&canon) {
        for entry in entries.flatten().take(2000) {
            let path = entry.path();
            if let Some(ext) = ext_filter {
                if path.extension().and_then(|e| e.to_str()) != Some(ext) { continue; }
            }
            let Ok(meta) = entry.metadata() else { continue; };
            let modified = meta.modified().unwrap_or(SystemTime::now());
            if modified >= cutoff { continue; }
            let size = if meta.is_file() { meta.len() } else { dir_size(&path).unwrap_or(0) };
            if dry_run {
                count += 1; total += size; if sample.len() < 10 { sample.push(path.to_string_lossy().into_owned()); }
            } else {
                let ok = if meta.is_dir() { std::fs::remove_dir_all(&path).is_ok() } else { std::fs::remove_file(&path).is_ok() };
                if ok { removed += 1; total += size; if sample.len() < 10 { sample.push(path.to_string_lossy().into_owned()); } }
            }
        }
    }
    let msg = if dry_run {
        format!("Dry run: {} item(s), ~{} bytes eligible for cleanup in {}.", count, total, canon.display())
    } else {
        format!("Removed {} item(s), reclaimed ~{} bytes from {}.", removed, total, canon.display())
    };
    Ok(OptimizationExecutionResult { recommendation_id: id.into(), dry_run, success: true, message: msg, affected_paths: sample, bytes_reclaimed_or_saved: total, rollback_token: None, executed_at_ms: now_ms })
}

fn dir_size(path: &Path) -> std::io::Result<u64> {
    let mut total = 0u64;
    if path.is_dir() {
        for e in std::fs::read_dir(path)?.flatten().take(2000) {
            let m = e.metadata()?;
            if m.is_file() { total += m.len(); } else if m.is_dir() { total += dir_size(&e.path()).unwrap_or(0); }
        }
    } else { total = std::fs::metadata(path)?.len(); }
    Ok(total)
}

use crate::safety::validate_safe_user_path;
use chrono::Utc;
use guardian_core::config::ProtectionProfile;
use guardian_core::error::{GuardianError, Result};
use guardian_core::types::OptimizationExecutionResult;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::RegKey;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind")]
enum RollbackToken {
    EnvVar {
        var_name: String,
        previous_value: Option<String>,
    },
    BrowserCachePolicy {
        edge_prev: Option<u32>,
        chrome_prev: Option<u32>,
    },
}

/// Executes or dry-runs a supported optimization using the active `ProtectionProfile` guardrails.
pub fn execute_optimization(
    recommendation_id: &str,
    dry_run: bool,
    user_confirmed: bool,
) -> Result<OptimizationExecutionResult> {
    execute_optimization_with_profile(
        recommendation_id,
        dry_run,
        user_confirmed,
        ProtectionProfile::Balanced,
    )
}

pub fn execute_optimization_with_profile(
    recommendation_id: &str,
    dry_run: bool,
    user_confirmed: bool,
    profile: ProtectionProfile,
) -> Result<OptimizationExecutionResult> {
    if !dry_run && !user_confirmed {
        return Err(GuardianError::PermissionDenied(
            "Explicit user confirmation is required to apply optimizations".into(),
        ));
    }

    if !dry_run {
        match profile {
            ProtectionProfile::Conservative => {
                return Err(GuardianError::PermissionDenied(
                    "Conservative protection profile is read-only. Switch to Balanced or Developer in Settings to apply optimizations.".into(),
                ));
            }
            ProtectionProfile::Balanced => {
                if matches!(
                    recommendation_id,
                    "opt_build_cache_env" | "opt_ram_temp_scoped" | "opt_wsearch_dev_exclude"
                ) {
                    return Err(GuardianError::PermissionDenied(format!(
                        "'{}' requires the Developer protection profile in Settings.",
                        recommendation_id
                    )));
                }
            }
            ProtectionProfile::Developer => {}
        }
    }

    let now_ms = Utc::now().timestamp_millis();
    match recommendation_id {
        "opt_temp_cleanup" => run_expired_file_cleanup(
            recommendation_id,
            &local_app_data()?.join("Temp"),
            Duration::from_secs(7 * 86_400),
            None,
            dry_run,
            now_ms,
        ),
        "opt_npm_pnpm_cache" => run_expired_file_cleanup(
            recommendation_id,
            &local_app_data()?.join("npm-cache"),
            Duration::from_secs(30 * 86_400),
            None,
            dry_run,
            now_ms,
        ),
        "opt_log_retention" => run_expired_file_cleanup(
            recommendation_id,
            &local_app_data()?.join("SSDGuardian").join("logs"),
            Duration::from_secs(30 * 86_400),
            Some("log"),
            dry_run,
            now_ms,
        ),
        "opt_crashdump_cap" => run_expired_file_cleanup(
            recommendation_id,
            &local_app_data()?.join("CrashDumps"),
            Duration::from_secs(7 * 86_400),
            Some("dmp"),
            dry_run,
            now_ms,
        ),
        "opt_build_cache_env" => run_build_cache_env(dry_run, now_ms),
        "opt_browser_cache_policy" => run_browser_cache_policy(dry_run, now_ms),
        "opt_trim_volumes" => run_trim_volumes(dry_run, now_ms),
        "opt_wsearch_dev_exclude" => run_wsearch_dev_exclude(dry_run, now_ms),
        "opt_ram_temp_scoped" => run_ram_temp_check(dry_run, now_ms),
        "opt_fast_startup_hibernation" => run_fast_startup_hibernation(dry_run, now_ms),
        _ => Err(GuardianError::InvalidInput(format!(
            "Unknown optimization id: {}",
            recommendation_id
        ))),
    }
}

/// Reverts a previously applied reversible optimization using its JSON rollback token.
pub fn rollback_optimization(rollback_token_json: &str) -> Result<String> {
    let token: RollbackToken = serde_json::from_str(rollback_token_json)
        .map_err(|e| GuardianError::InvalidInput(format!("Invalid rollback token: {}", e)))?;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match token {
        RollbackToken::EnvVar {
            var_name,
            previous_value,
        } => {
            let env_key = hkcu
                .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)
                .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;
            match previous_value {
                Some(prev) => env_key
                    .set_value(&var_name, &prev)
                    .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?,
                None => {
                    let _ = env_key.delete_value(&var_name);
                }
            }
            Ok(format!("Reverted HKCU\\Environment\\{}", var_name))
        }
        RollbackToken::BrowserCachePolicy {
            edge_prev,
            chrome_prev,
        } => {
            restore_dword_policy(&hkcu, "Software\\Policies\\Microsoft\\Edge", "DiskCacheSize", edge_prev)?;
            restore_dword_policy(&hkcu, "Software\\Policies\\Google\\Chrome", "DiskCacheSize", chrome_prev)?;
            Ok("Reverted Edge & Chrome DiskCacheSize policies".into())
        }
    }
}

fn restore_dword_policy(hkcu: &RegKey, subkey: &str, name: &str, prev: Option<u32>) -> Result<()> {
    if let Ok(key) = hkcu.open_subkey_with_flags(subkey, KEY_READ | KEY_WRITE) {
        match prev {
            Some(v) => key
                .set_value(name, &v)
                .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?,
            None => {
                let _ = key.delete_value(name);
            }
        }
    }
    Ok(())
}

fn run_expired_file_cleanup(
    id: &str,
    dir: &Path,
    max_age: Duration,
    ext_filter: Option<&str>,
    dry_run: bool,
    now_ms: i64,
) -> Result<OptimizationExecutionResult> {
    let safe_dir = validate_safe_user_path(dir)?;
    if !safe_dir.exists() {
        return Ok(OptimizationExecutionResult {
            recommendation_id: id.into(),
            dry_run,
            success: true,
            message: format!("Directory {} does not exist; 0 bytes to clean.", safe_dir.display()),
            affected_paths: Vec::new(),
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: now_ms,
        });
    }

    let cutoff = SystemTime::now()
        .checked_sub(max_age)
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut total_bytes = 0u64;
    let mut matched_count = 0usize;
    let mut removed_count = 0usize;
    let mut sample_paths = Vec::new();

    if let Ok(entries) = std::fs::read_dir(&safe_dir) {
        for entry in entries.flatten().take(2000) {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(ext) = ext_filter {
                if path.extension().and_then(|e| e.to_str()) != Some(ext) {
                    continue;
                }
            }
            if let Ok(meta) = entry.metadata() {
                let modified = meta.modified().unwrap_or(SystemTime::now());
                if modified < cutoff {
                    let size = meta.len();
                    if dry_run {
                        matched_count += 1;
                        total_bytes = total_bytes.saturating_add(size);
                        if sample_paths.len() < 10 {
                            sample_paths.push(path.to_string_lossy().into_owned());
                        }
                    } else if std::fs::remove_file(&path).is_ok() {
                        removed_count += 1;
                        total_bytes = total_bytes.saturating_add(size);
                        if sample_paths.len() < 10 {
                            sample_paths.push(path.to_string_lossy().into_owned());
                        }
                    }
                }
            }
        }
    }

    let msg = if dry_run {
        format!(
            "Dry-run: found {} expired {} ({:.2} MB) in {}",
            matched_count,
            if matched_count == 1 { "file" } else { "files" },
            total_bytes as f64 / (1024.0 * 1024.0),
            safe_dir.display()
        )
    } else {
        format!(
            "Removed {} expired {} ({:.2} MB) from {}",
            removed_count,
            if removed_count == 1 { "file" } else { "files" },
            total_bytes as f64 / (1024.0 * 1024.0),
            safe_dir.display()
        )
    };

    Ok(OptimizationExecutionResult {
        recommendation_id: id.into(),
        dry_run,
        success: true,
        message: msg,
        affected_paths: sample_paths,
        bytes_reclaimed_or_saved: total_bytes,
        rollback_token: None,
        executed_at_ms: now_ms,
    })
}

fn run_build_cache_env(dry_run: bool, now_ms: i64) -> Result<OptimizationExecutionResult> {
    let target_dir = validate_safe_user_path(&local_app_data()?.join("SSDGuardian").join("cargo-target"))?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env_key = hkcu
        .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)
        .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;

    let prev: Option<String> = env_key.get_value("CARGO_TARGET_DIR").ok();
    let token = serde_json::to_string(&RollbackToken::EnvVar {
        var_name: "CARGO_TARGET_DIR".into(),
        previous_value: prev.clone(),
    })
    .ok();

    if dry_run {
        return Ok(OptimizationExecutionResult {
            recommendation_id: "opt_build_cache_env".into(),
            dry_run: true,
            success: true,
            message: format!(
                "Dry-run: would set HKCU\\Environment\\CARGO_TARGET_DIR = {} (current: {})",
                target_dir.display(),
                prev.as_deref().unwrap_or("Not set")
            ),
            affected_paths: vec![target_dir.to_string_lossy().into_owned()],
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: now_ms,
        });
    }

    std::fs::create_dir_all(&target_dir)?;
    env_key
        .set_value("CARGO_TARGET_DIR", &target_dir.to_string_lossy().as_ref())
        .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;

    Ok(OptimizationExecutionResult {
        recommendation_id: "opt_build_cache_env".into(),
        dry_run: false,
        success: true,
        message: format!("Configured CARGO_TARGET_DIR = {}", target_dir.display()),
        affected_paths: vec![target_dir.to_string_lossy().into_owned()],
        bytes_reclaimed_or_saved: 0,
        rollback_token: token,
        executed_at_ms: now_ms,
    })
}

fn run_browser_cache_policy(dry_run: bool, now_ms: i64) -> Result<OptimizationExecutionResult> {
    const CAP_BYTES: u32 = 268_435_456; // 256 MB
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let edge_prev: Option<u32> = hkcu
        .open_subkey("Software\\Policies\\Microsoft\\Edge")
        .ok()
        .and_then(|k| k.get_value("DiskCacheSize").ok());
    let chrome_prev: Option<u32> = hkcu
        .open_subkey("Software\\Policies\\Google\\Chrome")
        .ok()
        .and_then(|k| k.get_value("DiskCacheSize").ok());

    let token = serde_json::to_string(&RollbackToken::BrowserCachePolicy {
        edge_prev,
        chrome_prev,
    })
    .ok();

    let format_mb = |val: Option<u32>| -> String {
        match val {
            Some(bytes) => format!("{:.0} MB", bytes as f64 / (1024.0 * 1024.0)),
            None => "Not set".into(),
        }
    };

    if dry_run {
        return Ok(OptimizationExecutionResult {
            recommendation_id: "opt_browser_cache_policy".into(),
            dry_run: true,
            success: true,
            message: format!(
                "Dry-run: would cap Edge & Chrome DiskCacheSize to 256 MB (Edge: {}, Chrome: {})",
                format_mb(edge_prev),
                format_mb(chrome_prev)
            ),
            affected_paths: vec![
                "HKCU\\Software\\Policies\\Microsoft\\Edge\\DiskCacheSize".into(),
                "HKCU\\Software\\Policies\\Google\\Chrome\\DiskCacheSize".into(),
            ],
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: now_ms,
        });
    }

    let (edge_key, _) = hkcu
        .create_subkey("Software\\Policies\\Microsoft\\Edge")
        .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;
    edge_key
        .set_value("DiskCacheSize", &CAP_BYTES)
        .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;

    let (chrome_key, _) = hkcu
        .create_subkey("Software\\Policies\\Google\\Chrome")
        .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;
    chrome_key
        .set_value("DiskCacheSize", &CAP_BYTES)
        .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;

    Ok(OptimizationExecutionResult {
        recommendation_id: "opt_browser_cache_policy".into(),
        dry_run: false,
        success: true,
        message: "Configured 256 MB DiskCacheSize cap for Microsoft Edge and Google Chrome (reversible).".into(),
        affected_paths: vec![
            "HKCU\\Software\\Policies\\Microsoft\\Edge\\DiskCacheSize".into(),
            "HKCU\\Software\\Policies\\Google\\Chrome\\DiskCacheSize".into(),
        ],
        bytes_reclaimed_or_saved: 0,
        rollback_token: token,
        executed_at_ms: now_ms,
    })
}

fn run_trim_volumes(dry_run: bool, now_ms: i64) -> Result<OptimizationExecutionResult> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let disable_notify: u32 = hklm
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\FileSystem")
        .ok()
        .and_then(|k| k.get_value("NtfsDisableDeleteNotify").ok())
        .unwrap_or(0);

    if dry_run {
        return Ok(OptimizationExecutionResult {
            recommendation_id: "opt_trim_volumes".into(),
            dry_run: true,
            success: true,
            message: format!(
                "Dry-run: OS TRIM is {} (NtfsDisableDeleteNotify={}). Applying runs 'Optimize-Volume -DriveLetter C -ReTrim' (requires Administrator).",
                if disable_notify == 0 { "Enabled" } else { "Disabled" },
                disable_notify
            ),
            affected_paths: vec!["C:\\".into()],
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: now_ms,
        });
    }

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Optimize-Volume -DriveLetter C -ReTrim -Verbose",
        ])
        .output()
        .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;

    if output.status.success() {
        Ok(OptimizationExecutionResult {
            recommendation_id: "opt_trim_volumes".into(),
            dry_run: false,
            success: true,
            message: "Completed SSD ReTrim on volume C:.".into(),
            affected_paths: vec!["C:\\".into()],
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: now_ms,
        })
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(GuardianError::PermissionDenied(if stderr.is_empty() {
            "Optimize-Volume -ReTrim requires Administrator privileges".into()
        } else {
            stderr
        }))
    }
}

fn run_wsearch_dev_exclude(dry_run: bool, now_ms: i64) -> Result<OptimizationExecutionResult> {
    let user_profile = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Public"));
    let candidates = [
        local_app_data()?.join("SSDGuardian").join("cargo-target"),
        user_profile.join(".cargo"),
        local_app_data()?.join("pnpm"),
        local_app_data()?.join("npm-cache"),
    ];
    let existing: Vec<String> = candidates
        .iter()
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();

    if dry_run {
        return Ok(OptimizationExecutionResult {
            recommendation_id: "opt_wsearch_dev_exclude".into(),
            dry_run: true,
            success: true,
            message: format!(
                "Dry-run: found {} developer cache path(s) eligible for Windows Search / Defender exclusion guidance.",
                existing.len()
            ),
            affected_paths: existing,
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: now_ms,
        });
    }

    // Attempt to add Windows Defender path exclusions (requires Administrator; safe and reversible via Remove-MpPreference).
    let mut added = Vec::new();
    for path in &existing {
        let status = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("Add-MpPreference -ExclusionPath '{}'", path.replace('\'', "''")),
            ])
            .status();
        if status.map(|s| s.success()).unwrap_or(false) {
            added.push(path.clone());
        }
    }

    if added.is_empty() && !existing.is_empty() {
        return Err(GuardianError::PermissionDenied(
            "Adding Windows Defender / Search exclusions requires Administrator privileges".into(),
        ));
    }

    Ok(OptimizationExecutionResult {
        recommendation_id: "opt_wsearch_dev_exclude".into(),
        dry_run: false,
        success: true,
        message: format!("Excluded {} developer cache path(s) from real-time scan churn.", added.len()),
        affected_paths: added,
        bytes_reclaimed_or_saved: 0,
        rollback_token: None,
        executed_at_ms: now_ms,
    })
}

fn run_ram_temp_check(dry_run: bool, now_ms: i64) -> Result<OptimizationExecutionResult> {
    let (total_gb, avail_gb) = query_memory_gb();
    let eligible = total_gb >= 15.5 && avail_gb >= 4.0;
    let msg = if eligible {
        format!(
            "System has {:.1} GB total RAM ({:.1} GB available). Eligible for scoped 2 GB RAM-backed build scratch (Windows system TEMP remains untouched).",
            total_gb, avail_gb
        )
    } else {
        format!(
            "RAM-backed temporary storage not recommended: {:.1} GB total / {:.1} GB available (requires >= 16 GB total and >= 4 GB free).",
            total_gb, avail_gb
        )
    };

    Ok(OptimizationExecutionResult {
        recommendation_id: "opt_ram_temp_scoped".into(),
        dry_run,
        success: eligible,
        message: msg,
        affected_paths: Vec::new(),
        bytes_reclaimed_or_saved: 0,
        rollback_token: None,
        executed_at_ms: now_ms,
    })
}

fn run_fast_startup_hibernation(dry_run: bool, now_ms: i64) -> Result<OptimizationExecutionResult> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hib: u32 = hklm
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\Power")
        .ok()
        .and_then(|k| k.get_value("HibernateEnabled").ok())
        .unwrap_or(0);
    let fast: u32 = hklm
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Power")
        .ok()
        .and_then(|k| k.get_value("HiberbootEnabled").ok())
        .unwrap_or(0);

    if dry_run {
        return Ok(OptimizationExecutionResult {
            recommendation_id: "opt_fast_startup_hibernation".into(),
            dry_run: true,
            success: true,
            message: format!(
                "Dry-run: Hibernation is {} and Fast Startup is {}. Disabling hibernation via 'powercfg /h off' (requires Administrator) eliminates hiberfil.sys shutdown writes.",
                if hib != 0 { "Enabled" } else { "Disabled" },
                if fast != 0 { "Enabled" } else { "Disabled" }
            ),
            affected_paths: vec!["C:\\hiberfil.sys".into()],
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: now_ms,
        });
    }

    let output = Command::new("powercfg.exe")
        .args(["/h", "off"])
        .output()
        .map_err(|e| GuardianError::OptimizationFailed(e.to_string()))?;

    if output.status.success() {
        Ok(OptimizationExecutionResult {
            recommendation_id: "opt_fast_startup_hibernation".into(),
            dry_run: false,
            success: true,
            message: "Disabled Hibernation & Fast Startup ('powercfg /h off'). Re-enable anytime with 'powercfg /h on'.".into(),
            affected_paths: vec!["C:\\hiberfil.sys".into()],
            bytes_reclaimed_or_saved: 0,
            rollback_token: None,
            executed_at_ms: now_ms,
        })
    } else {
        Err(GuardianError::PermissionDenied(
            "Disabling Hibernation ('powercfg /h off') requires Administrator privileges".into(),
        ))
    }
}

fn query_memory_gb() -> (f64, f64) {
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut mem) };
    if ok == 0 {
        return (0.0, 0.0);
    }
    let gb = 1024.0 * 1024.0 * 1024.0;
    (mem.ullTotalPhys as f64 / gb, mem.ullAvailPhys as f64 / gb)
}

fn local_app_data() -> Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| GuardianError::InvalidConfig("LOCALAPPDATA is not set".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_apply_without_user_confirmation() {
        let res = execute_optimization("opt_temp_cleanup", false, false);
        assert!(res.is_err());
    }

    #[test]
    fn conservative_profile_blocks_apply() {
        let res = execute_optimization_with_profile(
            "opt_temp_cleanup",
            false,
            true,
            ProtectionProfile::Conservative,
        );
        assert!(res.is_err());
    }

    #[test]
    fn dry_run_temp_and_browser_policies_succeed_safely() {
        let res = execute_optimization("opt_temp_cleanup", true, false).expect("dry-run temp");
        assert!(res.dry_run && res.success);
        let browser = execute_optimization("opt_browser_cache_policy", true, false).expect("dry-run browser");
        assert!(browser.dry_run && browser.success);
    }
}

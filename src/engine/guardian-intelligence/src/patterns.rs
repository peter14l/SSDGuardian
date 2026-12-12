use chrono::Utc;
use guardian_core::config::ProtectionProfile;
use guardian_core::types::{
    ConfidenceLevel, OptimizationRecommendation, ProcessWriteSummary, RiskLevel, TimeSeriesPoint,
    WorkloadCategory, WritePattern,
};
use std::collections::HashSet;

const HIGH_VOLUME_PROCESS_BYTES: u64 = 100 * 1024 * 1024; // 100 MB observed

/// Detects recurring or high-impact write patterns using the active `ProtectionProfile`.
pub fn detect_patterns(
    processes: &[ProcessWriteSummary],
    timeseries: &[TimeSeriesPoint],
) -> Vec<WritePattern> {
    detect_patterns_with_profile(processes, timeseries, ProtectionProfile::Balanced)
}

pub fn detect_patterns_with_profile(
    processes: &[ProcessWriteSummary],
    timeseries: &[TimeSeriesPoint],
    profile: ProtectionProfile,
) -> Vec<WritePattern> {
    let burst_threshold_bps: f64 = match profile {
        ProtectionProfile::Developer => 75.0 * 1024.0 * 1024.0,
        ProtectionProfile::Balanced => 25.0 * 1024.0 * 1024.0,
        ProtectionProfile::Conservative => 15.0 * 1024.0 * 1024.0,
    };
    let mut patterns = Vec::new();
    let now_ms = Utc::now().timestamp_millis();

    for p in processes {
        if p.total_write_bytes < 1024 * 1024 {
            continue;
        }

        match p.category {
            WorkloadCategory::BuildSystems if p.total_write_bytes >= HIGH_VOLUME_PROCESS_BYTES => {
                patterns.push(WritePattern {
                    id: format!("pattern-build-{}", p.pid),
                    title: "High-volume build artifact writes".into(),
                    process_name: p.process_name.clone(),
                    category: p.category,
                    path_hint: p.exe_path.clone(),
                    confidence: ConfidenceLevel::High,
                    evidence: format!(
                        "{} wrote {:.1} MB across {} samples",
                        p.process_name,
                        p.total_write_bytes as f64 / (1024.0 * 1024.0),
                        p.sample_count
                    ),
                    estimated_daily_bytes: p.total_write_bytes,
                    detected_at_ms: now_ms,
                });
            }
            WorkloadCategory::PackageManagers => {
                patterns.push(WritePattern {
                    id: format!("pattern-pkg-{}", p.pid),
                    title: "Package manager cache / extraction activity".into(),
                    process_name: p.process_name.clone(),
                    category: p.category,
                    path_hint: p.exe_path.clone(),
                    confidence: ConfidenceLevel::Medium,
                    evidence: format!(
                        "{} wrote {:.1} MB; shared content-addressable caches can avoid duplicate writes",
                        p.process_name,
                        p.total_write_bytes as f64 / (1024.0 * 1024.0)
                    ),
                    estimated_daily_bytes: p.total_write_bytes / 2,
                    detected_at_ms: now_ms,
                });
            }
            WorkloadCategory::Browsers if p.total_write_bytes >= 50 * 1024 * 1024 => {
                patterns.push(WritePattern {
                    id: format!("pattern-browser-{}", p.pid),
                    title: "Sustained browser disk cache churn".into(),
                    process_name: p.process_name.clone(),
                    category: p.category,
                    path_hint: p.exe_path.clone(),
                    confidence: ConfidenceLevel::Medium,
                    evidence: format!(
                        "{} wrote {:.1} MB during active browsing",
                        p.process_name,
                        p.total_write_bytes as f64 / (1024.0 * 1024.0)
                    ),
                    estimated_daily_bytes: p.total_write_bytes / 3,
                    detected_at_ms: now_ms,
                });
            }
            WorkloadCategory::AiApplications if p.total_write_bytes >= 50 * 1024 * 1024 => {
                patterns.push(WritePattern {
                    id: format!("pattern-ai-{}", p.pid),
                    title: "Local AI runtime / model cache writes".into(),
                    process_name: p.process_name.clone(),
                    category: p.category,
                    path_hint: p.exe_path.clone(),
                    confidence: ConfidenceLevel::Medium,
                    evidence: format!(
                        "{} wrote {:.1} MB; verify model weights are not repeatedly copied or logged",
                        p.process_name,
                        p.total_write_bytes as f64 / (1024.0 * 1024.0)
                    ),
                    estimated_daily_bytes: p.total_write_bytes / 4,
                    detected_at_ms: now_ms,
                });
            }
            _ => {}
        }
    }

    let burst_count = timeseries
        .iter()
        .filter(|t| t.write_rate_bps >= burst_threshold_bps)
        .count();
    if burst_count >= 2 {
        let peak_mbps = timeseries
            .iter()
            .map(|t| t.write_rate_bps)
            .fold(0.0f64, f64::max)
            / (1024.0 * 1024.0);
        patterns.push(WritePattern {
            id: "pattern-write-burst".into(),
            title: "Repeated high-throughput write bursts".into(),
            process_name: "Multiple processes".into(),
            category: WorkloadCategory::Unknown,
            path_hint: None,
            confidence: ConfidenceLevel::High,
            evidence: format!(
                "Detected {} sampling intervals above {:.0} MB/s (peak {:.1} MB/s)",
                burst_count,
                burst_threshold_bps / (1024.0 * 1024.0),
                peak_mbps
            ),
            estimated_daily_bytes: 0,
            detected_at_ms: now_ms,
        });
    }

    patterns
}

/// Builds explainable, safe optimization recommendations grounded in observed evidence.
pub fn generate_recommendations(
    processes: &[ProcessWriteSummary],
    patterns: &[WritePattern],
    applied_ids: &HashSet<String>,
) -> Vec<OptimizationRecommendation> {
    let build_bytes: u64 = processes
        .iter()
        .filter(|p| p.category == WorkloadCategory::BuildSystems)
        .map(|p| p.total_write_bytes)
        .sum();
    let pkg_bytes: u64 = processes
        .iter()
        .filter(|p| p.category == WorkloadCategory::PackageManagers)
        .map(|p| p.total_write_bytes)
        .sum();

    vec![
        OptimizationRecommendation {
            id: "opt_temp_cleanup".into(),
            title: "Clean obsolete temporary files (> 7 days)".into(),
            description: "Removes expired temporary files in %LOCALAPPDATA%\\Temp older than 7 days while skipping active or locked files.".into(),
            reason: "Abandoned installer and build temp files accumulate and trigger unnecessary filesystem metadata churn.".into(),
            expected_effect: "Reclaims disk space and reduces temp directory scan overhead.".into(),
            risk_level: RiskLevel::Low,
            preconditions: vec![
                "Only files older than 7 days in user %LOCALAPPDATA%\\Temp".into(),
                "Locked or recently modified files are never deleted".into(),
            ],
            rollback_strategy: "Dry-run preview lists exact files before deletion; expired temp files are non-recoverable once deleted.".into(),
            is_reversible: false,
            requires_elevation: false,
            estimated_daily_savings_bytes: 256 * 1024 * 1024,
            confidence: ConfidenceLevel::High,
            evidence_summary: "Safe user-scoped temp hygiene check.".into(),
            is_applied: applied_ids.contains("opt_temp_cleanup"),
        },
        OptimizationRecommendation {
            id: "opt_build_cache_env".into(),
            title: "Configure shared Rust build cache (CARGO_TARGET_DIR)".into(),
            description: "Sets user-level CARGO_TARGET_DIR to %LOCALAPPDATA%\\SSDGuardian\\cargo-target so multiple repositories share compiled dependencies.".into(),
            reason: if build_bytes > 0 {
                format!("Build systems wrote {:.1} MB in the current session.", build_bytes as f64 / (1024.0 * 1024.0))
            } else {
                "Sharing compiled crate artifacts prevents redundant multi-gigabyte target/ rebuilds across projects.".into()
            },
            expected_effect: "Reduces duplicate Rust/C++ build artifact writes across workspaces.".into(),
            risk_level: RiskLevel::Low,
            preconditions: vec![
                "Modifies only HKCU\\Environment\\CARGO_TARGET_DIR".into(),
                "Previous environment value is saved for instant rollback".into(),
            ],
            rollback_strategy: "Restores previous HKCU\\Environment\\CARGO_TARGET_DIR value (or removes it if unset).".into(),
            is_reversible: true,
            requires_elevation: false,
            estimated_daily_savings_bytes: if build_bytes > 0 { build_bytes / 2 } else { 512 * 1024 * 1024 },
            confidence: if build_bytes > 0 { ConfidenceLevel::High } else { ConfidenceLevel::Medium },
            evidence_summary: format!("{} build patterns detected.", patterns.iter().filter(|p| p.category == WorkloadCategory::BuildSystems).count()),
            is_applied: applied_ids.contains("opt_build_cache_env"),
        },
        OptimizationRecommendation {
            id: "opt_npm_pnpm_cache".into(),
            title: "Audit and prune stale package manager HTTP caches".into(),
            description: "Inspects user npm/pnpm/pip HTTP cache directories and prunes expired cache entries older than 30 days.".into(),
            reason: if pkg_bytes > 0 {
                format!("Package managers generated {:.1} MB of write activity.", pkg_bytes as f64 / (1024.0 * 1024.0))
            } else {
                "Package managers retain stale tarball caches that bloat user AppData.".into()
            },
            expected_effect: "Reclaims stale package cache space without deleting active lockfiles or node_modules.".into(),
            risk_level: RiskLevel::Low,
            preconditions: vec![
                "Never touches project directories or node_modules".into(),
                "Only inspects %LOCALAPPDATA%\\npm-cache and %LOCALAPPDATA%\\pip\\cache".into(),
            ],
            rollback_strategy: "Package managers automatically re-fetch any needed tarball if required.".into(),
            is_reversible: false,
            requires_elevation: false,
            estimated_daily_savings_bytes: 128 * 1024 * 1024,
            confidence: ConfidenceLevel::Medium,
            evidence_summary: "Scoped to user package cache directories only.".into(),
            is_applied: applied_ids.contains("opt_npm_pnpm_cache"),
        },
        OptimizationRecommendation {
            id: "opt_log_retention".into(),
            title: "Enforce bounded application log retention (30 days)".into(),
            description: "Prunes SSD Guardian and user diagnostic log files older than 30 days.".into(),
            reason: "Unbounded debug logs cause continuous small random writes.".into(),
            expected_effect: "Keeps local log footprint bounded under 50 MB.".into(),
            risk_level: RiskLevel::Low,
            preconditions: vec!["Operates only on %LOCALAPPDATA%\\SSDGuardian\\logs".into()],
            rollback_strategy: "Dry-run previews exact log files before removal.".into(),
            is_reversible: false,
            requires_elevation: false,
            estimated_daily_savings_bytes: 32 * 1024 * 1024,
            confidence: ConfidenceLevel::High,
            evidence_summary: "Maintains bounded diagnostic log retention.".into(),
            is_applied: applied_ids.contains("opt_log_retention"),
        },
        OptimizationRecommendation {
            id: "opt_ram_temp_scoped".into(),
            title: "Evaluate scoped RAM-backed temporary storage (2 GB limit)".into(),
            description: "Verifies physical RAM headroom (>= 16 GB total, >= 4 GB free) before recommending a scoped RAM-backed scratch folder for build tools.".into(),
            reason: "High-churn build scratch files can wear SSDs unnecessarily when ample RAM is idle.".into(),
            expected_effect: "Reports memory eligibility without altering Windows system TEMP/TMP.".into(),
            risk_level: RiskLevel::Medium,
            preconditions: vec![
                "Requires >= 16 GB physical RAM and >= 4 GB available memory".into(),
                "Never alters Windows system TEMP or pagefile".into(),
            ],
            rollback_strategy: "Read-only eligibility check and scoped env var configuration; reversible via rollback token.".into(),
            is_reversible: true,
            requires_elevation: false,
            estimated_daily_savings_bytes: 1024 * 1024 * 1024,
            confidence: ConfidenceLevel::Low,
            evidence_summary: "Requires physical memory verification.".into(),
            is_applied: applied_ids.contains("opt_ram_temp_scoped"),
        },
        OptimizationRecommendation {
            id: "opt_browser_cache_policy".into(),
            title: "Cap Edge & Chrome disk cache size (256 MB)".into(),
            description: "Sets user-scoped HKCU\\Software\\Policies DiskCacheSize to 256 MB for Microsoft Edge and Google Chrome.".into(),
            reason: "Uncapped browser disk caches continuously overwrite gigabytes of small web assets.".into(),
            expected_effect: "Caps browser SSD cache churn while keeping browsing smooth.".into(),
            risk_level: RiskLevel::Low,
            preconditions: vec!["Modifies only HKCU\\Software\\Policies; reversible via Rollback.".into()],
            rollback_strategy: "Restores previous Edge & Chrome DiskCacheSize policy values.".into(),
            is_reversible: true,
            requires_elevation: false,
            estimated_daily_savings_bytes: 200 * 1024 * 1024,
            confidence: ConfidenceLevel::High,
            evidence_summary: "Reversible user-level browser policy.".into(),
            is_applied: applied_ids.contains("opt_browser_cache_policy"),
        },
        OptimizationRecommendation {
            id: "opt_crashdump_cap".into(),
            title: "Prune expired crash dumps (> 7 days)".into(),
            description: "Removes .dmp crash dump files older than 7 days in %LOCALAPPDATA%\\CrashDumps.".into(),
            reason: "Repeated app crashes can silently leave multi-gigabyte dump files.".into(),
            expected_effect: "Reclaims space and keeps free-space margin healthy for SSD wear leveling.".into(),
            risk_level: RiskLevel::Low,
            preconditions: vec!["Operates only on %LOCALAPPDATA%\\CrashDumps (*.dmp > 7 days).".into()],
            rollback_strategy: "Dry-run lists exact .dmp files before removal.".into(),
            is_reversible: false,
            requires_elevation: false,
            estimated_daily_savings_bytes: 64 * 1024 * 1024,
            confidence: ConfidenceLevel::High,
            evidence_summary: "Safe user-scoped crash-dump hygiene.".into(),
            is_applied: applied_ids.contains("opt_crashdump_cap"),
        },
        OptimizationRecommendation {
            id: "opt_trim_volumes".into(),
            title: "Verify OS TRIM and run ReTrim on C:".into(),
            description: "Checks NtfsDisableDeleteNotify and runs Optimize-Volume -DriveLetter C -ReTrim.".into(),
            reason: "Ensuring TRIM is active allows the SSD controller to garbage-collect deleted blocks efficiently.".into(),
            expected_effect: "Reduces internal SSD write amplification.".into(),
            risk_level: RiskLevel::Low,
            preconditions: vec!["Dry-run checks TRIM status without elevation; ReTrim requires Administrator.".into()],
            rollback_strategy: "Non-destructive standard Windows storage maintenance.".into(),
            is_reversible: false,
            requires_elevation: true,
            estimated_daily_savings_bytes: 128 * 1024 * 1024,
            confidence: ConfidenceLevel::High,
            evidence_summary: "Checks OS TRIM health.".into(),
            is_applied: applied_ids.contains("opt_trim_volumes"),
        },
        OptimizationRecommendation {
            id: "opt_wsearch_dev_exclude".into(),
            title: "Exclude developer cache paths from scan/index churn".into(),
            description: "Adds Windows Defender/Search exclusions for cargo-target, .cargo, pnpm, and npm-cache.".into(),
            reason: "Real-time indexing and scanning of thousands of build artifacts triggers heavy background I/O.".into(),
            expected_effect: "Reduces background SearchIndexer and Defender scan I/O during builds.".into(),
            risk_level: RiskLevel::Medium,
            preconditions: vec!["Requires Developer profile and Administrator privileges.".into()],
            rollback_strategy: "Exclusions can be removed via Windows Security / Remove-MpPreference.".into(),
            is_reversible: true,
            requires_elevation: true,
            estimated_daily_savings_bytes: 300 * 1024 * 1024,
            confidence: ConfidenceLevel::Medium,
            evidence_summary: "Developer build-cache I/O reduction.".into(),
            is_applied: applied_ids.contains("opt_wsearch_dev_exclude"),
        },
        OptimizationRecommendation {
            id: "opt_fast_startup_hibernation".into(),
            title: "Disable Hibernation & Fast Startup on desktop PCs".into(),
            description: "Checks HibernateEnabled / HiberbootEnabled and runs 'powercfg /h off' to eliminate multi-gigabyte RAM-to-SSD writes on shutdown.".into(),
            reason: "Fast Startup writes a compressed RAM image to hiberfil.sys on every shutdown.".into(),
            expected_effect: "Eliminates hiberfil.sys writes and reclaims several gigabytes of SSD space.".into(),
            risk_level: RiskLevel::Medium,
            preconditions: vec!["Requires Administrator privileges; reversible via 'powercfg /h on'.".into()],
            rollback_strategy: "Run 'powercfg /h on' in an elevated prompt to restore hibernation.".into(),
            is_reversible: true,
            requires_elevation: true,
            estimated_daily_savings_bytes: 512 * 1024 * 1024,
            confidence: ConfidenceLevel::Medium,
            evidence_summary: "Checks OS hibernation & Fast Startup state.".into(),
            is_applied: applied_ids.contains("opt_fast_startup_hibernation"),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use guardian_core::types::DataProvenance;

    #[test]
    fn generates_recommendations_with_evidence() {
        let procs = vec![ProcessWriteSummary {
            pid: 10,
            process_name: "cargo.exe".into(),
            exe_path: None,
            category: WorkloadCategory::BuildSystems,
            total_write_bytes: 250 * 1024 * 1024,
            total_read_bytes: 1000,
            write_rate_bps: 5_000_000.0,
            sample_count: 5,
            provenance: DataProvenance::DirectlyMeasured,
            first_seen_ms: 0,
            last_seen_ms: 10_000,
        }];
        let patterns = detect_patterns(&procs, &[]);
        assert!(!patterns.is_empty());
        let recs = generate_recommendations(&procs, &patterns, &HashSet::new());
        assert_eq!(recs.len(), 10);
        assert!(recs.iter().all(|r| !r.reason.is_empty()));
    }
}

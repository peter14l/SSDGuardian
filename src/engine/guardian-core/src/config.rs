use crate::error::{GuardianError, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProtectionProfile {
    Balanced,
    Developer,
    Conservative,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    /// Sampling interval in milliseconds for process/disk polling (minimum 500ms).
    pub sampling_interval_ms: u64,
    /// Maximum number of raw events held in the bounded in-memory ring buffer.
    pub max_ring_events: usize,
    /// Maximum number of time-series buckets kept in memory.
    pub max_timeseries_buckets: usize,
    /// Local SQLite database path.
    pub db_path: PathBuf,
    /// Maximum SQLite database size in MB before retention pruning triggers.
    pub db_max_size_mb: u64,
    /// Number of days to retain aggregated historical samples.
    pub retention_days: u32,
    /// Active protection profile.
    pub protection_profile: ProtectionProfile,
    /// Whether to attempt ETW kernel disk session when elevated.
    pub enable_etw: bool,
    /// Whether to automatically throttle sustained runaway non-system background writers.
    #[serde(default)]
    pub auto_throttle_runaway: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            sampling_interval_ms: 2000,
            max_ring_events: 4096,
            max_timeseries_buckets: 720,
            db_path: base.join("SSDGuardian").join("guardian.db"),
            db_max_size_mb: 64,
            retention_days: 30,
            protection_profile: ProtectionProfile::Balanced,
            enable_etw: true,
            auto_throttle_runaway: false,
        }
    }
}

impl EngineConfig {
    pub fn validate(&self) -> Result<()> {
        if self.sampling_interval_ms < 500 || self.sampling_interval_ms > 60_000 {
            return Err(GuardianError::InvalidConfig(
                "sampling_interval_ms must be between 500 and 60000".into(),
            ));
        }
        if self.max_ring_events < 64 || self.max_ring_events > 65_536 {
            return Err(GuardianError::InvalidConfig(
                "max_ring_events must be between 64 and 65536".into(),
            ));
        }
        if self.db_max_size_mb < 8 || self.db_max_size_mb > 1024 {
            return Err(GuardianError::InvalidConfig(
                "db_max_size_mb must be between 8 and 1024".into(),
            ));
        }
        if self.retention_days < 1 || self.retention_days > 365 {
            return Err(GuardianError::InvalidConfig(
                "retention_days must be between 1 and 365".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        assert!(EngineConfig::default().validate().is_ok());
    }

    #[test]
    fn rejects_excessive_polling_rate() {
        let mut cfg = EngineConfig::default();
        cfg.sampling_interval_ms = 50;
        assert!(cfg.validate().is_err());
    }
}

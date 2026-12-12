use serde::{Deserialize, Serialize};

/// Distinguishes how a metric or attribution was obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataProvenance {
    /// Directly read from hardware SMART/NVMe logs or OS kernel counters.
    DirectlyMeasured,
    /// Derived by correlating ETW/process I/O events with process metadata.
    Correlated,
    /// Projected or estimated (e.g. avoidable writes, endurance projection).
    Estimated,
    /// Hardware/bridge does not support this metric or access was denied.
    Unavailable,
}

/// Classification of storage-writing workloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WorkloadCategory {
    SystemActivity,
    DevelopmentTools,
    AiApplications,
    Browsers,
    Games,
    BuildSystems,
    PackageManagers,
    BackgroundApps,
    Unknown,
}

impl WorkloadCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SystemActivity => "System Activity",
            Self::DevelopmentTools => "Development Tools",
            Self::AiApplications => "AI Applications",
            Self::Browsers => "Browsers",
            Self::Games => "Games",
            Self::BuildSystems => "Build Systems",
            Self::PackageManagers => "Package Managers",
            Self::BackgroundApps => "Background Apps",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfidenceLevel {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageBusType {
    Nvme,
    Sata,
    Usb,
    Raid,
    Virtual,
    Unknown,
}

/// Physical storage drive metadata and health telemetry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveHealthTelemetry {
    pub drive_id: String,
    pub physical_index: u32,
    pub model: String,
    pub manufacturer: String,
    pub firmware: String,
    pub capacity_bytes: u64,
    pub bus_type: StorageBusType,
    pub mount_points: Vec<String>,
    pub smart_supported: bool,
    pub unavailable_reason: Option<String>,
    /// Manufacturer-reported percentage of rated endurance used (0-100+).
    pub percentage_used: Option<u8>,
    /// Derived remaining health (100 - percentage_used, clamped 0..100) only when percentage_used is reported.
    pub health_remaining_pct: Option<u8>,
    pub available_spare_pct: Option<u8>,
    pub temperature_celsius: Option<i16>,
    pub critical_warnings: Option<u8>,
    /// Raw NVMe 512KB * 1000 data units written (1 unit = 512,000 bytes).
    pub data_units_written: Option<u128>,
    pub host_bytes_written: Option<u64>,
    pub nand_bytes_written: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub provenance: DataProvenance,
    pub collected_at_ms: i64,
}

/// Raw or sampled I/O event from the storage monitor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IoEvent {
    pub timestamp_ms: i64,
    pub pid: u32,
    pub process_name: String,
    pub exe_path: Option<String>,
    pub drive_index: Option<u32>,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub provenance: DataProvenance,
}

/// Aggregated per-process write attribution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessWriteSummary {
    pub pid: u32,
    pub process_name: String,
    pub exe_path: Option<String>,
    pub category: WorkloadCategory,
    pub total_write_bytes: u64,
    pub total_read_bytes: u64,
    pub write_rate_bps: f64,
    pub sample_count: u64,
    pub provenance: DataProvenance,
    pub first_seen_ms: i64,
    pub last_seen_ms: i64,
}

/// Time-bucketed write/read throughput point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSeriesPoint {
    pub bucket_start_ms: i64,
    pub write_bytes: u64,
    pub read_bytes: u64,
    pub write_rate_bps: f64,
    pub provenance: DataProvenance,
}

/// Detected storage write anti-pattern.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WritePattern {
    pub id: String,
    pub title: String,
    pub process_name: String,
    pub category: WorkloadCategory,
    pub path_hint: Option<String>,
    pub confidence: ConfidenceLevel,
    pub evidence: String,
    pub estimated_daily_bytes: u64,
    pub detected_at_ms: i64,
}

/// Actionable, explainable optimization recommendation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationRecommendation {
    pub id: String,
    pub title: String,
    pub description: String,
    pub reason: String,
    pub expected_effect: String,
    pub risk_level: RiskLevel,
    pub preconditions: Vec<String>,
    pub rollback_strategy: String,
    pub is_reversible: bool,
    pub requires_elevation: bool,
    pub estimated_daily_savings_bytes: u64,
    pub confidence: ConfidenceLevel,
    pub evidence_summary: String,
    pub is_applied: bool,
}

/// Result of executing or dry-running an optimization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationExecutionResult {
    pub recommendation_id: String,
    pub dry_run: bool,
    pub success: bool,
    pub message: String,
    pub affected_paths: Vec<String>,
    pub bytes_reclaimed_or_saved: u64,
    pub rollback_token: Option<String>,
    pub executed_at_ms: i64,
}

/// Snapshot of overall engine status for FFI/UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatusSnapshot {
    pub abi_version: u32,
    pub engine_version: String,
    pub is_monitoring: bool,
    pub etw_active: bool,
    pub monitoring_mode: String,
    pub dropped_events: u64,
    pub total_events_processed: u64,
    pub uptime_seconds: u64,
    pub last_error: Option<String>,
}

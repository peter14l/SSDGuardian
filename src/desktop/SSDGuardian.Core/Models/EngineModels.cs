using System.Text.Json.Serialization;

namespace SSDGuardian.Core.Models;

[JsonConverter(typeof(JsonStringEnumConverter))]
public enum DataProvenance
{
    DirectlyMeasured,
    Correlated,
    Estimated,
    Unavailable
}

[JsonConverter(typeof(JsonStringEnumConverter))]
public enum WorkloadCategory
{
    SystemActivity,
    DevelopmentTools,
    AiApplications,
    Browsers,
    Games,
    BuildSystems,
    PackageManagers,
    BackgroundApps,
    Unknown
}

[JsonConverter(typeof(JsonStringEnumConverter))]
public enum ConfidenceLevel
{
    High,
    Medium,
    Low
}

[JsonConverter(typeof(JsonStringEnumConverter))]
public enum RiskLevel
{
    Low,
    Medium,
    High
}

[JsonConverter(typeof(JsonStringEnumConverter))]
public enum StorageBusType
{
    Nvme,
    Sata,
    Usb,
    Raid,
    Virtual,
    Unknown
}

public sealed record DriveHealthTelemetry(
    [property: JsonPropertyName("drive_id")] string DriveId,
    [property: JsonPropertyName("physical_index")] uint PhysicalIndex,
    [property: JsonPropertyName("model")] string Model,
    [property: JsonPropertyName("manufacturer")] string Manufacturer,
    [property: JsonPropertyName("firmware")] string Firmware,
    [property: JsonPropertyName("capacity_bytes")] ulong CapacityBytes,
    [property: JsonPropertyName("bus_type")] StorageBusType BusType,
    [property: JsonPropertyName("mount_points")] IReadOnlyList<string> MountPoints,
    [property: JsonPropertyName("smart_supported")] bool SmartSupported,
    [property: JsonPropertyName("unavailable_reason")] string? UnavailableReason,
    [property: JsonPropertyName("percentage_used")] byte? PercentageUsed,
    [property: JsonPropertyName("health_remaining_pct")] byte? HealthRemainingPct,
    [property: JsonPropertyName("available_spare_pct")] byte? AvailableSparePct,
    [property: JsonPropertyName("temperature_celsius")] short? TemperatureCelsius,
    [property: JsonPropertyName("critical_warnings")] byte? CriticalWarnings,
    [property: JsonPropertyName("host_bytes_written")] ulong? HostBytesWritten,
    [property: JsonPropertyName("nand_bytes_written")] ulong? NandBytesWritten,
    [property: JsonPropertyName("power_on_hours")] ulong? PowerOnHours,
    [property: JsonPropertyName("provenance")] DataProvenance Provenance,
    [property: JsonPropertyName("collected_at_ms")] long CollectedAtMs);

public sealed record ProcessWriteSummary(
    [property: JsonPropertyName("pid")] uint Pid,
    [property: JsonPropertyName("process_name")] string ProcessName,
    [property: JsonPropertyName("exe_path")] string? ExePath,
    [property: JsonPropertyName("category")] WorkloadCategory Category,
    [property: JsonPropertyName("total_write_bytes")] ulong TotalWriteBytes,
    [property: JsonPropertyName("total_read_bytes")] ulong TotalReadBytes,
    [property: JsonPropertyName("write_rate_bps")] double WriteRateBps,
    [property: JsonPropertyName("sample_count")] ulong SampleCount,
    [property: JsonPropertyName("provenance")] DataProvenance Provenance,
    [property: JsonPropertyName("first_seen_ms")] long FirstSeenMs,
    [property: JsonPropertyName("last_seen_ms")] long LastSeenMs);

public sealed record TimeSeriesPoint(
    [property: JsonPropertyName("bucket_start_ms")] long BucketStartMs,
    [property: JsonPropertyName("write_bytes")] ulong WriteBytes,
    [property: JsonPropertyName("read_bytes")] ulong ReadBytes,
    [property: JsonPropertyName("write_rate_bps")] double WriteRateBps,
    [property: JsonPropertyName("provenance")] DataProvenance Provenance);

public sealed record WritePattern(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("title")] string Title,
    [property: JsonPropertyName("process_name")] string ProcessName,
    [property: JsonPropertyName("category")] WorkloadCategory Category,
    [property: JsonPropertyName("path_hint")] string? PathHint,
    [property: JsonPropertyName("confidence")] ConfidenceLevel Confidence,
    [property: JsonPropertyName("evidence")] string Evidence,
    [property: JsonPropertyName("estimated_daily_bytes")] ulong EstimatedDailyBytes,
    [property: JsonPropertyName("detected_at_ms")] long DetectedAtMs);

public sealed record OptimizationRecommendation(
    [property: JsonPropertyName("id")] string Id,
    [property: JsonPropertyName("title")] string Title,
    [property: JsonPropertyName("description")] string Description,
    [property: JsonPropertyName("reason")] string Reason,
    [property: JsonPropertyName("expected_effect")] string ExpectedEffect,
    [property: JsonPropertyName("risk_level")] RiskLevel RiskLevel,
    [property: JsonPropertyName("preconditions")] IReadOnlyList<string> Preconditions,
    [property: JsonPropertyName("rollback_strategy")] string RollbackStrategy,
    [property: JsonPropertyName("is_reversible")] bool IsReversible,
    [property: JsonPropertyName("requires_elevation")] bool RequiresElevation,
    [property: JsonPropertyName("estimated_daily_savings_bytes")] ulong EstimatedDailySavingsBytes,
    [property: JsonPropertyName("confidence")] ConfidenceLevel Confidence,
    [property: JsonPropertyName("evidence_summary")] string EvidenceSummary,
    [property: JsonPropertyName("is_applied")] bool IsApplied);

public sealed record OptimizationExecutionResult(
    [property: JsonPropertyName("recommendation_id")] string RecommendationId,
    [property: JsonPropertyName("dry_run")] bool DryRun,
    [property: JsonPropertyName("success")] bool Success,
    [property: JsonPropertyName("message")] string Message,
    [property: JsonPropertyName("affected_paths")] IReadOnlyList<string> AffectedPaths,
    [property: JsonPropertyName("bytes_reclaimed_or_saved")] ulong BytesReclaimedOrSaved,
    [property: JsonPropertyName("rollback_token")] string? RollbackToken,
    [property: JsonPropertyName("executed_at_ms")] long ExecutedAtMs);

public sealed record EngineStatusSnapshot(
    [property: JsonPropertyName("abi_version")] uint AbiVersion,
    [property: JsonPropertyName("engine_version")] string EngineVersion,
    [property: JsonPropertyName("is_monitoring")] bool IsMonitoring,
    [property: JsonPropertyName("etw_active")] bool EtwActive,
    [property: JsonPropertyName("monitoring_mode")] string MonitoringMode,
    [property: JsonPropertyName("dropped_events")] ulong DroppedEvents,
    [property: JsonPropertyName("total_events_processed")] ulong TotalEventsProcessed,
    [property: JsonPropertyName("uptime_seconds")] ulong UptimeSeconds,
    [property: JsonPropertyName("last_error")] string? LastError);

public sealed record AppSettings(
    int SamplingIntervalMs = 2000,
    int RetentionDays = 30,
    int DbMaxSizeMb = 64,
    string ProtectionProfile = "Balanced",
    bool EnableEtwWhenElevated = true,
    bool AutoThrottleRunaway = false,
    Dictionary<string, double>? DriveRatedTbw = null);

public sealed record VolumeSpaceStatus(
    [property: JsonPropertyName("drive_letter")] string DriveLetter,
    [property: JsonPropertyName("total_bytes")] ulong TotalBytes,
    [property: JsonPropertyName("free_bytes")] ulong FreeBytes,
    [property: JsonPropertyName("free_percent")] double FreePercent,
    [property: JsonPropertyName("low_space_warning")] bool LowSpaceWarning);

public sealed record SystemStorageHealth(
    [property: JsonPropertyName("trim_enabled")] bool? TrimEnabled,
    [property: JsonPropertyName("trim_status_text")] string TrimStatusText,
    [property: JsonPropertyName("total_ram_bytes")] ulong TotalRamBytes,
    [property: JsonPropertyName("available_ram_bytes")] ulong AvailableRamBytes,
    [property: JsonPropertyName("memory_load_pct")] uint MemoryLoadPct,
    [property: JsonPropertyName("commit_total_bytes")] ulong CommitTotalBytes,
    [property: JsonPropertyName("commit_limit_bytes")] ulong CommitLimitBytes,
    [property: JsonPropertyName("pagefile_pressure_high")] bool PagefilePressureHigh,
    [property: JsonPropertyName("pagefile_pressure_text")] string PagefilePressureText,
    [property: JsonPropertyName("hibernation_enabled")] bool? HibernationEnabled,
    [property: JsonPropertyName("fast_startup_enabled")] bool? FastStartupEnabled,
    [property: JsonPropertyName("hibernation_status_text")] string HibernationStatusText,
    [property: JsonPropertyName("dev_drive_detected")] bool DevDriveDetected,
    [property: JsonPropertyName("dev_drive_volumes")] IReadOnlyList<string> DevDriveVolumes,
    [property: JsonPropertyName("volumes")] IReadOnlyList<VolumeSpaceStatus> Volumes,
    [property: JsonPropertyName("collected_at_ms")] long CollectedAtMs);

public sealed record ThrottleResult(
    [property: JsonPropertyName("pid")] uint Pid,
    [property: JsonPropertyName("process_name")] string ProcessName,
    [property: JsonPropertyName("throttled")] bool Throttled,
    [property: JsonPropertyName("mode")] string Mode,
    [property: JsonPropertyName("max_bytes_per_sec")] ulong MaxBytesPerSec,
    [property: JsonPropertyName("message")] string Message);

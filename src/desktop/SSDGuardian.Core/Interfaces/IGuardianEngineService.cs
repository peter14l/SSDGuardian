using SSDGuardian.Core.Models;

namespace SSDGuardian.Core.Interfaces;

public interface IGuardianEngineService : IDisposable
{
    bool IsNativeAvailable { get; }
    string? InitializationError { get; }

    Task StartAsync(CancellationToken ct = default);
    Task StopAsync(CancellationToken ct = default);
    Task RefreshDrivesAsync(CancellationToken ct = default);

    Task<EngineStatusSnapshot> GetStatusAsync(CancellationToken ct = default);
    Task<IReadOnlyList<DriveHealthTelemetry>> GetDrivesAsync(CancellationToken ct = default);
    Task<IReadOnlyList<ProcessWriteSummary>> GetProcessesAsync(int limit = 50, CancellationToken ct = default);
    Task<IReadOnlyList<TimeSeriesPoint>> GetTimeSeriesAsync(CancellationToken ct = default);
    Task<IReadOnlyList<WritePattern>> GetPatternsAsync(CancellationToken ct = default);
    Task<IReadOnlyList<OptimizationRecommendation>> GetRecommendationsAsync(CancellationToken ct = default);
    Task<IReadOnlyList<OptimizationExecutionResult>> GetOptimizationHistoryAsync(int limit = 25, CancellationToken ct = default);
    Task<OptimizationExecutionResult> ExecuteOptimizationAsync(string id, bool dryRun, bool userConfirmed, CancellationToken ct = default);
    Task<(bool Success, string Message)> RollbackOptimizationAsync(string rollbackToken, CancellationToken ct = default);
    Task SetProtectionProfileAsync(string profile, CancellationToken ct = default);
    Task SetAutoThrottleAsync(bool enabled, CancellationToken ct = default);
    Task<SystemStorageHealth?> GetSystemStorageHealthAsync(CancellationToken ct = default);
    Task<ThrottleResult> ThrottleProcessAsync(uint pid, ulong maxBytesPerSec, bool userConfirmed, CancellationToken ct = default);
    Task<ThrottleResult> UnthrottleProcessAsync(uint pid, CancellationToken ct = default);
    Task<IReadOnlyList<uint>> GetThrottledPidsAsync(CancellationToken ct = default);
}

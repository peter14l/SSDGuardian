using System.Text.Json;
using Microsoft.Extensions.Logging;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Core.Models;
using SSDGuardian.Interop;

namespace SSDGuardian.Infrastructure.Services;

public sealed class RustGuardianEngineService : IGuardianEngineService
{
    private static readonly JsonSerializerOptions JsonOpts = new()
    {
        PropertyNameCaseInsensitive = true
    };

    private readonly ILogger<RustGuardianEngineService> _logger;
    private readonly GuardianEngineSafeHandle? _handle;
    private readonly object _sync = new();
    private bool _disposed;

    public bool IsNativeAvailable { get; }
    public string? InitializationError { get; }

    public RustGuardianEngineService(
        ILogger<RustGuardianEngineService> logger,
        SettingsService settingsService,
        string? customDbPath = null)
    {
        _logger = logger;
        try
        {
            var abi = NativeMethods.guardian_abi_version();
            if (abi != NativeMethods.ExpectedAbiVersion)
            {
                InitializationError = $"Native engine ABI mismatch: expected v{NativeMethods.ExpectedAbiVersion}, got v{abi}.";
                IsNativeAvailable = false;
                return;
            }

            var settings = settingsService.Current;
            var cfgDict = new Dictionary<string, object>
            {
                ["sampling_interval_ms"] = settings.SamplingIntervalMs,
                ["retention_days"] = settings.RetentionDays,
                ["db_max_size_mb"] = settings.DbMaxSizeMb,
                ["protection_profile"] = settings.ProtectionProfile,
                ["enable_etw"] = settings.EnableEtwWhenElevated,
                ["auto_throttle_runaway"] = settings.AutoThrottleRunaway
            };
            if (!string.IsNullOrWhiteSpace(customDbPath))
            {
                cfgDict["db_path"] = customDbPath;
            }
            var cfgJson = JsonSerializer.Serialize(cfgDict);

            var h = NativeMethods.guardian_engine_create(cfgJson);
            if (h.IsInvalid)
            {
                InitializationError = "Failed to initialize native Rust engine handle.";
                IsNativeAvailable = false;
                h.Dispose();
                return;
            }

            _handle = h;
            IsNativeAvailable = true;
        }
        catch (DllNotFoundException ex)
        {
            InitializationError = $"guardian_ffi.dll not found: {ex.Message}";
            IsNativeAvailable = false;
            _logger.LogError(ex, "Native DLL missing");
        }
        catch (BadImageFormatException ex)
        {
            InitializationError = $"guardian_ffi.dll architecture mismatch: {ex.Message}";
            IsNativeAvailable = false;
            _logger.LogError(ex, "Native DLL bad image format");
        }
        catch (Exception ex)
        {
            InitializationError = $"Native engine initialization error: {ex.Message}";
            IsNativeAvailable = false;
            _logger.LogError(ex, "Native engine init failed");
        }
    }

    public Task StartAsync(CancellationToken ct = default) => Task.Run(() =>
    {
        ct.ThrowIfCancellationRequested();
        lock (_sync)
        {
            if (_handle is { IsInvalid: false, IsClosed: false })
            {
                NativeMethods.guardian_engine_start(_handle);
            }
        }
    }, ct);

    public Task StopAsync(CancellationToken ct = default) => Task.Run(() =>
    {
        lock (_sync)
        {
            if (_handle is { IsInvalid: false, IsClosed: false })
            {
                NativeMethods.guardian_engine_stop(_handle);
            }
        }
    }, ct);

    public Task RefreshDrivesAsync(CancellationToken ct = default) => Task.Run(() =>
    {
        ct.ThrowIfCancellationRequested();
        lock (_sync)
        {
            if (_handle is { IsInvalid: false, IsClosed: false })
            {
                NativeMethods.guardian_refresh_drives(_handle);
            }
        }
    }, ct);

    public Task<EngineStatusSnapshot> GetStatusAsync(CancellationToken ct = default) => Task.Run(() =>
    {
        ct.ThrowIfCancellationRequested();
        if (!IsNativeAvailable || _handle is null)
        {
            return new EngineStatusSnapshot(0, "unavailable", false, false, "Native Engine Unavailable", 0, 0, 0, InitializationError);
        }
        lock (_sync)
        {
            var json = NativeMethods.ConsumeUtf8String(NativeMethods.guardian_get_status_json(_handle));
            return JsonSerializer.Deserialize<EngineStatusSnapshot>(json, JsonOpts)
                ?? new EngineStatusSnapshot(0, "unknown", false, false, "Error", 0, 0, 0, "Invalid JSON");
        }
    }, ct);

    public Task<IReadOnlyList<DriveHealthTelemetry>> GetDrivesAsync(CancellationToken ct = default) =>
        QueryListAsync<DriveHealthTelemetry>(h => NativeMethods.guardian_get_drives_json(h), ct);

    public Task<IReadOnlyList<ProcessWriteSummary>> GetProcessesAsync(int limit = 50, CancellationToken ct = default) =>
        QueryListAsync<ProcessWriteSummary>(h => NativeMethods.guardian_get_processes_json(h, (uint)Math.Clamp(limit, 1, 512)), ct);

    public Task<IReadOnlyList<TimeSeriesPoint>> GetTimeSeriesAsync(CancellationToken ct = default) =>
        QueryListAsync<TimeSeriesPoint>(h => NativeMethods.guardian_get_timeseries_json(h), ct);

    public Task<IReadOnlyList<WritePattern>> GetPatternsAsync(CancellationToken ct = default) =>
        QueryListAsync<WritePattern>(h => NativeMethods.guardian_get_patterns_json(h), ct);

    public Task<IReadOnlyList<OptimizationRecommendation>> GetRecommendationsAsync(CancellationToken ct = default) =>
        QueryListAsync<OptimizationRecommendation>(h => NativeMethods.guardian_get_recommendations_json(h), ct);

    public Task<IReadOnlyList<OptimizationExecutionResult>> GetOptimizationHistoryAsync(int limit = 25, CancellationToken ct = default) =>
        QueryListAsync<OptimizationExecutionResult>(h => NativeMethods.guardian_get_optimization_history_json(h, (uint)Math.Clamp(limit, 1, 200)), ct);

    public Task<OptimizationExecutionResult> ExecuteOptimizationAsync(string id, bool dryRun, bool userConfirmed, CancellationToken ct = default) =>
        Task.Run(() =>
        {
            ct.ThrowIfCancellationRequested();
            if (!IsNativeAvailable || _handle is null)
            {
                return new OptimizationExecutionResult(id, dryRun, false, InitializationError ?? "Native engine unavailable", [], 0, null, DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
            }
            lock (_sync)
            {
                var json = NativeMethods.ConsumeUtf8String(NativeMethods.guardian_execute_optimization(_handle, id, dryRun, userConfirmed));
                return JsonSerializer.Deserialize<OptimizationExecutionResult>(json, JsonOpts)
                    ?? new OptimizationExecutionResult(id, dryRun, false, "Invalid response from engine", [], 0, null, DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
            }
        }, ct);

    public Task<(bool Success, string Message)> RollbackOptimizationAsync(string rollbackToken, CancellationToken ct = default) =>
        Task.Run(() =>
        {
            ct.ThrowIfCancellationRequested();
            if (!IsNativeAvailable || _handle is null)
            {
                return (false, InitializationError ?? "Native engine unavailable");
            }
            lock (_sync)
            {
                var json = NativeMethods.ConsumeUtf8String(NativeMethods.guardian_rollback_optimization(_handle, rollbackToken));
                using var doc = JsonDocument.Parse(json);
                var ok = doc.RootElement.TryGetProperty("success", out var s) && s.GetBoolean();
                var msg = doc.RootElement.TryGetProperty("message", out var m) ? m.GetString() ?? "" : "";
                return (ok, msg);
            }
        }, ct);

    public Task SetProtectionProfileAsync(string profile, CancellationToken ct = default) =>
        Task.Run(() =>
        {
            ct.ThrowIfCancellationRequested();
            if (!IsNativeAvailable || _handle is null) return;
            lock (_sync)
            {
                if (_handle is { IsInvalid: false, IsClosed: false })
                {
                    NativeMethods.guardian_set_protection_profile(_handle, profile);
                }
            }
        }, ct);

    public Task SetAutoThrottleAsync(bool enabled, CancellationToken ct = default) =>
        Task.Run(() =>
        {
            ct.ThrowIfCancellationRequested();
            if (!IsNativeAvailable || _handle is null) return;
            lock (_sync)
            {
                if (_handle is { IsInvalid: false, IsClosed: false })
                {
                    NativeMethods.guardian_set_auto_throttle(_handle, enabled);
                }
            }
        }, ct);

    public Task<SystemStorageHealth?> GetSystemStorageHealthAsync(CancellationToken ct = default) =>
        Task.Run(() =>
        {
            ct.ThrowIfCancellationRequested();
            if (!IsNativeAvailable || _handle is null) return null;
            lock (_sync)
            {
                if (_handle.IsInvalid || _handle.IsClosed) return null;
                var json = NativeMethods.ConsumeUtf8String(NativeMethods.guardian_get_system_storage_health_json(_handle));
                return string.IsNullOrWhiteSpace(json)
                    ? null
                    : JsonSerializer.Deserialize<SystemStorageHealth>(json, JsonOpts);
            }
        }, ct);

    public Task<ThrottleResult> ThrottleProcessAsync(uint pid, ulong maxBytesPerSec, bool userConfirmed, CancellationToken ct = default) =>
        Task.Run(() =>
        {
            ct.ThrowIfCancellationRequested();
            if (!IsNativeAvailable || _handle is null)
            {
                return new ThrottleResult(pid, "", false, "Unavailable", maxBytesPerSec, InitializationError ?? "Native engine unavailable");
            }
            lock (_sync)
            {
                var json = NativeMethods.ConsumeUtf8String(NativeMethods.guardian_throttle_process(_handle, pid, maxBytesPerSec, userConfirmed));
                return JsonSerializer.Deserialize<ThrottleResult>(json, JsonOpts)
                    ?? new ThrottleResult(pid, "", false, "Error", maxBytesPerSec, "Invalid engine response");
            }
        }, ct);

    public Task<ThrottleResult> UnthrottleProcessAsync(uint pid, CancellationToken ct = default) =>
        Task.Run(() =>
        {
            ct.ThrowIfCancellationRequested();
            if (!IsNativeAvailable || _handle is null)
            {
                return new ThrottleResult(pid, "", false, "Unavailable", 0, InitializationError ?? "Native engine unavailable");
            }
            lock (_sync)
            {
                var json = NativeMethods.ConsumeUtf8String(NativeMethods.guardian_unthrottle_process(_handle, pid));
                return JsonSerializer.Deserialize<ThrottleResult>(json, JsonOpts)
                    ?? new ThrottleResult(pid, "", false, "Error", 0, "Invalid engine response");
            }
        }, ct);

    public Task<IReadOnlyList<uint>> GetThrottledPidsAsync(CancellationToken ct = default) =>
        QueryListAsync<uint>(h => NativeMethods.guardian_get_throttled_pids_json(h), ct);

    private Task<IReadOnlyList<T>> QueryListAsync<T>(Func<GuardianEngineSafeHandle, IntPtr> nativeCall, CancellationToken ct) =>
        Task.Run<IReadOnlyList<T>>(() =>
        {
            ct.ThrowIfCancellationRequested();
            if (!IsNativeAvailable || _handle is null)
            {
                return [];
            }
            lock (_sync)
            {
                if (_handle.IsInvalid || _handle.IsClosed) return [];
                var json = NativeMethods.ConsumeUtf8String(nativeCall(_handle));
                if (string.IsNullOrWhiteSpace(json)) return [];
                return JsonSerializer.Deserialize<List<T>>(json, JsonOpts) ?? [];
            }
        }, ct);

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        lock (_sync)
        {
            _handle?.Dispose();
        }
    }
}

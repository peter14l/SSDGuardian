using Microsoft.Extensions.Logging.Abstractions;
using SSDGuardian.Core.Formatting;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Core.Models;
using SSDGuardian.Infrastructure.Services;
using SSDGuardian.Infrastructure.ViewModels;
using Xunit;

namespace SSDGuardian.Tests;

public sealed class GuardianTests
{
    [Fact]
    public void ByteFormatter_FormatsBytesAndRates()
    {
        Assert.Equal("0 B", ByteFormatter.FormatBytes(0));
        Assert.Equal("512 B", ByteFormatter.FormatBytes(512));
        Assert.Equal("1.00 KB", ByteFormatter.FormatBytes(1024));
        Assert.Equal("1.00 MB", ByteFormatter.FormatBytes(1024 * 1024));
        Assert.Equal("0 B/s", ByteFormatter.FormatRate(0));
        Assert.Equal("2.00 MB/s", ByteFormatter.FormatRate(2 * 1024 * 1024));
    }

    [Fact]
    public void SettingsService_SanitizesOutOfBoundsAndCorruptFiles()
    {
        var tempPath = Path.Combine(Path.GetTempPath(), $"ssdg-test-{Guid.NewGuid()}.json");
        try
        {
            File.WriteAllText(tempPath, "{corrupt json");
            var svc = new SettingsService(tempPath);
            Assert.Equal(2000, svc.Current.SamplingIntervalMs);

            svc.Save(new AppSettings(SamplingIntervalMs: 10, RetentionDays: 9999, DbMaxSizeMb: 1, ProtectionProfile: "Invalid"));
            Assert.Equal(500, svc.Current.SamplingIntervalMs);
            Assert.Equal(365, svc.Current.RetentionDays);
            Assert.Equal(8, svc.Current.DbMaxSizeMb);
            Assert.Equal("Balanced", svc.Current.ProtectionProfile);
        }
        finally
        {
            if (File.Exists(tempPath)) File.Delete(tempPath);
        }
    }

    [Fact]
    public async Task NativeEngine_PInvokeIntegration_LifecycleWorks()
    {
        var tempSettings = Path.Combine(Path.GetTempPath(), $"ssdg-eng-{Guid.NewGuid()}.json");
        var tempDb = Path.Combine(Path.GetTempPath(), $"ssdg-db-{Guid.NewGuid()}.db");
        try
        {
            var settings = new SettingsService(tempSettings);
            using var engine = new RustGuardianEngineService(NullLogger<RustGuardianEngineService>.Instance, settings, tempDb);
            Assert.True(engine.IsNativeAvailable, engine.InitializationError ?? "Native DLL should be available");

            await engine.StartAsync();
            var status = await engine.GetStatusAsync();
            Assert.True(status.IsMonitoring);
            Assert.Equal((uint)1, status.AbiVersion);

            var drives = await engine.GetDrivesAsync();
            Assert.NotNull(drives);

            var recs = await engine.GetRecommendationsAsync();
            Assert.True(recs.Count >= 9);

            var sysHealth = await engine.GetSystemStorageHealthAsync();
            Assert.NotNull(sysHealth);
            Assert.True(sysHealth.TotalRamBytes > 0);
            Assert.NotEmpty(sysHealth.Volumes);

            await engine.SetProtectionProfileAsync("Conservative");
            var blocked = await engine.ExecuteOptimizationAsync("opt_temp_cleanup", dryRun: false, userConfirmed: true);
            Assert.False(blocked.Success);
            await engine.SetProtectionProfileAsync("Balanced");

            var dryRun = await engine.ExecuteOptimizationAsync("opt_temp_cleanup", dryRun: true, userConfirmed: false);
            Assert.True(dryRun.DryRun);
            Assert.True(dryRun.Success);

            await engine.StopAsync();
            var stopped = await engine.GetStatusAsync();
            Assert.False(stopped.IsMonitoring);
        }
        finally
        {
            if (File.Exists(tempSettings)) File.Delete(tempSettings);
            if (File.Exists(tempDb)) File.Delete(tempDb);
        }
    }

    [Fact]
    public async Task ViewModels_HandleUnsupportedUsbDriveAndFilteringGracefully()
    {
        var mock = new FakeEngineService();
        var ssdSettings = new SettingsService(Path.Combine(Path.GetTempPath(), $"ssdg-ssd-{Guid.NewGuid()}.json"));
        var ssdVm = new SsdHealthViewModel(mock, ssdSettings);
        await ssdVm.RefreshAsync();
        Assert.NotNull(ssdVm.SelectedDrive);
        Assert.True(ssdVm.HasUnsupportedNotice);
        Assert.Contains("USB bridge", ssdVm.UnsupportedNoticeText);
        Assert.Contains("Unavailable", ssdVm.SmartWearProjectionText);

        var monitorVm = new WriteMonitorViewModel(mock);
        await monitorVm.RefreshAsync();
        Assert.Equal(2, monitorVm.Processes.Count);
        monitorVm.SearchQuery = "cargo";
        Assert.Single(monitorVm.Processes);

        var appsVm = new ApplicationsViewModel(mock);
        await appsVm.RefreshAsync();
        appsVm.SelectedCategory = "AiApplications";
        Assert.Single(appsVm.FilteredProcesses);

        var insightsVm = new InsightsViewModel(mock);
        await insightsVm.RefreshAsync();
        Assert.Equal(2, insightsVm.CategoryBreakdown.Count);
    }

    [Fact]
    public async Task WriteMonitorViewModel_UpdatesExistingRowsInPlaceWithoutRebuilding()
    {
        var mock = new FakeEngineService();
        var vm = new WriteMonitorViewModel(mock);
        await vm.RefreshAsync();
        Assert.Equal(2, vm.Processes.Count);

        var firstRowRef = vm.Processes[0];
        await vm.RefreshAsync();
        Assert.Same(firstRowRef, vm.Processes[0]);
    }

    private sealed class FakeEngineService : IGuardianEngineService
    {
        public bool IsNativeAvailable => true;
        public string? InitializationError => null;

        public Task StartAsync(CancellationToken ct = default) => Task.CompletedTask;
        public Task StopAsync(CancellationToken ct = default) => Task.CompletedTask;
        public Task RefreshDrivesAsync(CancellationToken ct = default) => Task.CompletedTask;
        public Task<EngineStatusSnapshot> GetStatusAsync(CancellationToken ct = default) =>
            Task.FromResult(new EngineStatusSnapshot(1, "0.1.0", true, false, "Mock", 0, 10, 5, null));

        public Task<IReadOnlyList<DriveHealthTelemetry>> GetDrivesAsync(CancellationToken ct = default) =>
            Task.FromResult<IReadOnlyList<DriveHealthTelemetry>>([
                new DriveHealthTelemetry("physical-1", 1, "External USB SSD", "Generic", "1.0", 1_000_000_000_000,
                    StorageBusType.Usb, ["E:"], false, "Drive SMART telemetry not supported over USB bridge",
                    null, null, null, null, null, null, null, null, DataProvenance.Unavailable, 0)
            ]);

        public Task<IReadOnlyList<ProcessWriteSummary>> GetProcessesAsync(int limit = 50, CancellationToken ct = default) =>
            Task.FromResult<IReadOnlyList<ProcessWriteSummary>>([
                new ProcessWriteSummary(100, "cargo.exe", null, WorkloadCategory.BuildSystems, 50_000_000, 1000, 1024, 5, DataProvenance.DirectlyMeasured, 0, 10),
                new ProcessWriteSummary(200, "ollama.exe", null, WorkloadCategory.AiApplications, 20_000_000, 500, 512, 3, DataProvenance.DirectlyMeasured, 0, 10)
            ]);

        public Task<IReadOnlyList<TimeSeriesPoint>> GetTimeSeriesAsync(CancellationToken ct = default) =>
            Task.FromResult<IReadOnlyList<TimeSeriesPoint>>([
                new TimeSeriesPoint(1000, 1024, 512, 512.0, DataProvenance.DirectlyMeasured)
            ]);

        public Task<IReadOnlyList<WritePattern>> GetPatternsAsync(CancellationToken ct = default) =>
            Task.FromResult<IReadOnlyList<WritePattern>>([]);

        public Task<IReadOnlyList<OptimizationRecommendation>> GetRecommendationsAsync(CancellationToken ct = default) =>
            Task.FromResult<IReadOnlyList<OptimizationRecommendation>>([]);

        public Task<IReadOnlyList<OptimizationExecutionResult>> GetOptimizationHistoryAsync(int limit = 25, CancellationToken ct = default) =>
            Task.FromResult<IReadOnlyList<OptimizationExecutionResult>>([]);

        public Task<OptimizationExecutionResult> ExecuteOptimizationAsync(string id, bool dryRun, bool userConfirmed, CancellationToken ct = default) =>
            Task.FromResult(new OptimizationExecutionResult(id, dryRun, true, "OK", [], 0, null, 0));

        public Task<(bool Success, string Message)> RollbackOptimizationAsync(string rollbackToken, CancellationToken ct = default) =>
            Task.FromResult((true, "Reverted"));

        public Task SetProtectionProfileAsync(string profile, CancellationToken ct = default) => Task.CompletedTask;
        public Task SetAutoThrottleAsync(bool enabled, CancellationToken ct = default) => Task.CompletedTask;
        public Task<SystemStorageHealth?> GetSystemStorageHealthAsync(CancellationToken ct = default) =>
            Task.FromResult<SystemStorageHealth?>(null);
        public Task<ThrottleResult> ThrottleProcessAsync(uint pid, ulong maxBytesPerSec, bool userConfirmed, CancellationToken ct = default) =>
            Task.FromResult(new ThrottleResult(pid, "test.exe", true, "JobObject", maxBytesPerSec, "Throttled"));
        public Task<ThrottleResult> UnthrottleProcessAsync(uint pid, CancellationToken ct = default) =>
            Task.FromResult(new ThrottleResult(pid, "test.exe", false, "Released", 0, "Released"));
        public Task<IReadOnlyList<uint>> GetThrottledPidsAsync(CancellationToken ct = default) =>
            Task.FromResult<IReadOnlyList<uint>>([]);

        public void Dispose() { }
    }
}

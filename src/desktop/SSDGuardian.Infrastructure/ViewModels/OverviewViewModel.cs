using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using SSDGuardian.Core.Formatting;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Core.Models;
using SSDGuardian.Infrastructure.Collections;
using System.Collections.ObjectModel;

namespace SSDGuardian.Infrastructure.ViewModels;

public sealed partial class OverviewViewModel : ObservableObject
{
    private readonly IGuardianEngineService _engine;

    [ObservableProperty] private string _primaryDriveModel = "Scanning drives...";
    [ObservableProperty] private string _primaryDriveMeta = "";
    [ObservableProperty] private string _healthText = "Unavailable";
    [ObservableProperty] private string _healthProvenance = "Unavailable";
    [ObservableProperty] private string _temperatureText = "Unavailable";
    [ObservableProperty] private string _hostWritesText = "Unavailable";
    [ObservableProperty] private string _currentWriteRateText = "0 B/s";
    [ObservableProperty] private string _monitoringStatusText = "Starting...";
    [ObservableProperty] private string _statusBannerMessage = "";
    [ObservableProperty] private bool _hasStatusBanner;
    [ObservableProperty] private bool _isLoading = true;

    public ObservableCollection<ProcessRowViewModel> TopProcesses { get; } = [];
    public ObservableCollection<RecommendationRowViewModel> TopRecommendations { get; } = [];
    public ObservableCollection<TimeSeriesPoint> RecentSeries { get; } = [];

    public OverviewViewModel(IGuardianEngineService engine)
    {
        _engine = engine;
    }

    [RelayCommand]
    public async Task RefreshAsync(CancellationToken ct = default)
    {
        try
        {
            var status = await _engine.GetStatusAsync(ct);
            var drives = await _engine.GetDrivesAsync(ct);
            var procs = await _engine.GetProcessesAsync(5, ct);
            var recs = await _engine.GetRecommendationsAsync(ct);
            var ts = await _engine.GetTimeSeriesAsync(ct);

            MonitoringStatusText = status.IsMonitoring
                ? $"Monitoring active ({status.MonitoringMode})"
                : "Monitoring paused";

            if (!_engine.IsNativeAvailable && !string.IsNullOrWhiteSpace(_engine.InitializationError))
            {
                StatusBannerMessage = _engine.InitializationError!;
                HasStatusBanner = true;
            }
            else if (!string.IsNullOrWhiteSpace(status.LastError))
            {
                StatusBannerMessage = status.LastError!;
                HasStatusBanner = true;
            }
            else
            {
                HasStatusBanner = false;
            }

            var primary = drives.FirstOrDefault(d => d.MountPoints.Any(m => m.StartsWith("C:", StringComparison.OrdinalIgnoreCase)))
                ?? drives.FirstOrDefault();

            if (primary is not null)
            {
                PrimaryDriveModel = primary.Model;
                var mounts = primary.MountPoints.Count > 0 ? string.Join(", ", primary.MountPoints) : "No mount";
                PrimaryDriveMeta = $"{primary.BusType} • {ByteFormatter.FormatBytes(primary.CapacityBytes)} • {mounts} • FW {primary.Firmware}";

                if (primary.SmartSupported)
                {
                    HealthText = primary.HealthRemainingPct.HasValue ? $"{primary.HealthRemainingPct}%" : "Unavailable";
                    HealthProvenance = primary.Provenance.ToString();
                    TemperatureText = primary.TemperatureCelsius.HasValue ? $"{primary.TemperatureCelsius} °C" : "Unavailable";
                    HostWritesText = primary.HostBytesWritten.HasValue ? ByteFormatter.FormatBytes(primary.HostBytesWritten.Value) : "Unavailable";
                }
                else
                {
                    HealthText = "Unavailable";
                    HealthProvenance = primary.UnavailableReason ?? "SMART telemetry unavailable";
                    TemperatureText = "Unavailable";
                    HostWritesText = "Unavailable";
                }
            }
            else
            {
                PrimaryDriveModel = "No physical drives detected";
                PrimaryDriveMeta = "Check storage permissions or hardware connection";
            }

            if (ts.Count > 0)
            {
                CurrentWriteRateText = ByteFormatter.FormatRate(ts[^1].WriteRateBps);
            }

            CollectionSync.SyncByKey(
                TopProcesses,
                procs,
                vm => (vm.Pid, vm.ProcessName),
                src => (src.Pid, src.ProcessName),
                src => new ProcessRowViewModel(src),
                (vm, src) => vm.UpdateFrom(src));

            CollectionSync.SyncByKey(
                TopRecommendations,
                recs.Take(3).ToList(),
                vm => vm.Id,
                src => src.Id,
                src => new RecommendationRowViewModel(src),
                (vm, src) => vm.UpdateFrom(src));

            CollectionSync.SyncByKey(
                RecentSeries,
                ts.TakeLast(30).ToList(),
                pt => pt.BucketStartMs,
                pt => pt.BucketStartMs,
                pt => pt,
                (_, _) => { });
        }
        finally
        {
            IsLoading = false;
        }
    }
}

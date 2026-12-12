using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using SSDGuardian.Core.Formatting;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Core.Models;
using SSDGuardian.Infrastructure.Collections;
using SSDGuardian.Infrastructure.Services;
using System.Collections.ObjectModel;

namespace SSDGuardian.Infrastructure.ViewModels;

public sealed partial class SsdHealthViewModel : ObservableObject
{
    private readonly IGuardianEngineService _engine;
    private readonly SettingsService _settingsService;

    [ObservableProperty] private DriveHealthTelemetry? _selectedDrive;
    [ObservableProperty] private bool _hasUnsupportedNotice;
    [ObservableProperty] private string _unsupportedNoticeText = "";
    [ObservableProperty] private string _trimStatusText = "Checking OS TRIM...";
    [ObservableProperty] private string _pagefilePressureText = "Checking memory & commit pressure...";
    [ObservableProperty] private string _hibernationStatusText = "Checking hibernation & Fast Startup...";
    [ObservableProperty] private string _devDriveStatusText = "Checking for Windows 11 Dev Drive (ReFS)...";
    [ObservableProperty] private bool _hasLowSpaceWarning;

    // Estimated Lifespan Projections (Explicitly labeled Estimated, never failure dates)
    [ObservableProperty] private string _smartWearProjectionText = "Unavailable";
    [ObservableProperty] private string _tbwProjectionText = "Enter drive rated TBW (optional) to estimate";
    [ObservableProperty] private string _avgDailyWriteText = "Measuring...";
    [ObservableProperty] private double _ratedTbwInput;

    public ObservableCollection<DriveHealthTelemetry> Drives { get; } = [];
    public ObservableCollection<VolumeSpaceStatus> Volumes { get; } = [];

    private double _lastAvgDailyWriteBytes;

    public SsdHealthViewModel(IGuardianEngineService engine, SettingsService settingsService)
    {
        _engine = engine;
        _settingsService = settingsService;
    }

    partial void OnSelectedDriveChanged(DriveHealthTelemetry? value)
    {
        if (value is null)
        {
            HasUnsupportedNotice = false;
            SmartWearProjectionText = "Unavailable";
            TbwProjectionText = "Unavailable";
            return;
        }
        HasUnsupportedNotice = !value.SmartSupported;
        UnsupportedNoticeText = value.UnavailableReason ?? "SMART telemetry unavailable for this drive.";

        if (_settingsService.Current.DriveRatedTbw is { } map && map.TryGetValue(value.DriveId, out var tbw))
        {
            RatedTbwInput = tbw;
        }
        else
        {
            RatedTbwInput = 0;
        }

        UpdateLifespanProjections(value);
    }

    [RelayCommand]
    public void SaveDriveTbw()
    {
        if (SelectedDrive is null) return;
        _settingsService.SaveDriveTbw(SelectedDrive.DriveId, RatedTbwInput);
        UpdateLifespanProjections(SelectedDrive);
    }

    private void UpdateLifespanProjections(DriveHealthTelemetry drive)
    {
        // 1. Automatic SMART Wear-Rate Projection
        if (!drive.SmartSupported)
        {
            SmartWearProjectionText = "Unavailable (SMART not supported)";
        }
        else if (drive.PercentageUsed is null)
        {
            SmartWearProjectionText = "Unavailable (PercentageUsed not reported)";
        }
        else if (drive.PercentageUsed == 0)
        {
            SmartWearProjectionText = "< 1% wear recorded — insufficient wear data to project";
        }
        else if (drive.PowerOnHours is null or 0)
        {
            SmartWearProjectionText = "Unavailable (Power-On Hours not reported)";
        }
        else
        {
            double wearPerHour = drive.PercentageUsed.Value / (double)drive.PowerOnHours.Value;
            double remainingPct = Math.Max(0, 100.0 - drive.PercentageUsed.Value);
            double remainingDays = (remainingPct / wearPerHour) / 24.0;
            double remainingYears = remainingDays / 365.25;
            SmartWearProjectionText = $"Estimated: ~{remainingDays:N0} days (~{remainingYears:F1} yrs) at historical SMART wear rate (not a failure date)";
        }

        // 2. Average Daily Write Rate & Optional TBW Projection
        double avgDailyBytes = _lastAvgDailyWriteBytes;
        if (avgDailyBytes <= 0 && drive.HostBytesWritten is > 0 && drive.PowerOnHours is > 0)
        {
            double daysOn = Math.Max(1.0, drive.PowerOnHours.Value / 24.0);
            avgDailyBytes = drive.HostBytesWritten.Value / daysOn;
        }

        AvgDailyWriteText = avgDailyBytes > 0
            ? $"{ByteFormatter.FormatBytes((ulong)avgDailyBytes)} / day"
            : "Insufficient write samples yet";

        if (RatedTbwInput > 0 && drive.HostBytesWritten is { } hostBytes && avgDailyBytes > 0)
        {
            double ratedBytes = RatedTbwInput * 1_000_000_000_000.0; // 1 TBW = 10^12 bytes
            if (hostBytes >= ratedBytes)
            {
                TbwProjectionText = "Estimated: 100%+ of rated TBW reached (manufacturer warranty milestone, not a failure date)";
            }
            else
            {
                double daysToTbw = (ratedBytes - hostBytes) / avgDailyBytes;
                TbwProjectionText = $"Estimated: ~{daysToTbw:N0} days (~{daysToTbw / 365.25:F1} yrs) to {RatedTbwInput:N0} TBW milestone (not a failure date)";
            }
        }
        else if (RatedTbwInput <= 0)
        {
            TbwProjectionText = "Enter drive rated TBW (TB) above to estimate TBW milestone";
        }
        else
        {
            TbwProjectionText = "Unavailable (requires HostBytesWritten & average write rate)";
        }
    }

    [RelayCommand]
    public async Task RefreshAsync(CancellationToken ct = default)
    {
        await _engine.RefreshDrivesAsync(ct);
        var drives = await _engine.GetDrivesAsync(ct);
        var sysHealth = await _engine.GetSystemStorageHealthAsync(ct);
        var ts = await _engine.GetTimeSeriesAsync(ct);
        var prevId = SelectedDrive?.DriveId;

        if (ts.Count > 0)
        {
            double avgBps = ts.Average(p => p.WriteRateBps);
            _lastAvgDailyWriteBytes = avgBps * 86_400.0;
        }

        Drives.Clear();
        foreach (var d in drives) Drives.Add(d);

        SelectedDrive = Drives.FirstOrDefault(d => d.DriveId == prevId) ?? Drives.FirstOrDefault();
        if (SelectedDrive is not null)
        {
            UpdateLifespanProjections(SelectedDrive);
        }

        if (sysHealth is not null)
        {
            TrimStatusText = sysHealth.TrimStatusText;
            PagefilePressureText = sysHealth.PagefilePressureText;
            HibernationStatusText = sysHealth.HibernationStatusText;
            DevDriveStatusText = sysHealth.DevDriveDetected
                ? $"Dev Drive (ReFS) detected on: {string.Join(", ", sysHealth.DevDriveVolumes)} — ideal for CARGO_TARGET_DIR & package caches"
                : "No ReFS Dev Drive detected (standard NTFS volumes)";
            HasLowSpaceWarning = sysHealth.Volumes.Any(v => v.LowSpaceWarning);
            CollectionSync.SyncByKey(
                Volumes,
                sysHealth.Volumes,
                v => v.DriveLetter,
                v => v.DriveLetter,
                v => v,
                (_, _) => { });
        }
    }
}

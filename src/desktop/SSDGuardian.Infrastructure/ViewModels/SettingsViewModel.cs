using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Core.Models;
using SSDGuardian.Infrastructure.Services;

namespace SSDGuardian.Infrastructure.ViewModels;

public sealed partial class SettingsViewModel : ObservableObject
{
    private readonly SettingsService _settingsService;
    private readonly StartupService _startupService;
    private readonly IGuardianEngineService _engine;

    [ObservableProperty] private int _samplingIntervalMs;
    [ObservableProperty] private int _retentionDays;
    [ObservableProperty] private int _dbMaxSizeMb;
    [ObservableProperty] private string _protectionProfile = "Balanced";
    [ObservableProperty] private string _profileDescription = "";
    [ObservableProperty] private bool _enableEtwWhenElevated;
    [ObservableProperty] private bool _autoThrottleRunaway;
    [ObservableProperty] private bool _runAtWindowsStartup;
    [ObservableProperty] private string _saveStatusMessage = "";

    public IReadOnlyList<string> Profiles { get; } = ["Balanced", "Developer", "Conservative"];

    public SettingsViewModel(SettingsService settingsService, StartupService startupService, IGuardianEngineService engine)
    {
        _settingsService = settingsService;
        _startupService = startupService;
        _engine = engine;
        LoadFromCurrent();
    }

    partial void OnProtectionProfileChanged(string value)
    {
        ProfileDescription = value switch
        {
            "Conservative" => "Read-only guardrails: monitoring & recommendations only. Blocks I/O throttling and optimization writes.",
            "Developer" => "Full write-diversion policies (CARGO_TARGET_DIR, scan exclusions, RAM scratch check), I/O throttling, and 75 MB/s compile burst tolerance.",
            _ => "Balanced: safe temp/log/crashdump/browser-cache hygiene, I/O throttling on runaway apps, and 25 MB/s burst detection."
        };
    }

    private void LoadFromCurrent()
    {
        var s = _settingsService.Current;
        SamplingIntervalMs = s.SamplingIntervalMs;
        RetentionDays = s.RetentionDays;
        DbMaxSizeMb = s.DbMaxSizeMb;
        ProtectionProfile = s.ProtectionProfile;
        OnProtectionProfileChanged(ProtectionProfile);
        EnableEtwWhenElevated = s.EnableEtwWhenElevated;
        AutoThrottleRunaway = s.AutoThrottleRunaway;
        RunAtWindowsStartup = OperatingSystem.IsWindows() && _startupService.IsEnabled();
    }

    [RelayCommand]
    public async Task SaveAsync()
    {
        var updated = new AppSettings(
            SamplingIntervalMs,
            RetentionDays,
            DbMaxSizeMb,
            ProtectionProfile,
            EnableEtwWhenElevated,
            AutoThrottleRunaway,
            _settingsService.Current.DriveRatedTbw);
        _settingsService.Save(updated);
        if (OperatingSystem.IsWindows())
        {
            _startupService.SetEnabled(RunAtWindowsStartup);
        }
        await _engine.SetProtectionProfileAsync(updated.ProtectionProfile);
        await _engine.SetAutoThrottleAsync(updated.AutoThrottleRunaway);
        LoadFromCurrent();
        SaveStatusMessage = $"Settings saved. Protection profile '{updated.ProtectionProfile}' is active now.";
    }
}

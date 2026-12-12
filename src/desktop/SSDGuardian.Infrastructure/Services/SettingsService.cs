using System.Text.Json;
using SSDGuardian.Core.Models;

namespace SSDGuardian.Infrastructure.Services;

public sealed class SettingsService
{
    private static readonly JsonSerializerOptions JsonOpts = new() { WriteIndented = true };
    private readonly string _settingsPath;

    public AppSettings Current { get; private set; }

    public SettingsService(string? customPath = null)
    {
        var baseDir = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "SSDGuardian");
        _settingsPath = customPath ?? Path.Combine(baseDir, "ui-settings.json");
        Current = Load();
    }

    public AppSettings Load()
    {
        try
        {
            if (File.Exists(_settingsPath))
            {
                var json = File.ReadAllText(_settingsPath);
                var loaded = JsonSerializer.Deserialize<AppSettings>(json);
                if (loaded is not null)
                {
                    return Sanitize(loaded);
                }
            }
        }
        catch
        {
            // Corrupt settings file falls back cleanly to safe defaults.
        }
        return new AppSettings();
    }

    public void Save(AppSettings settings)
    {
        Current = Sanitize(settings);
        var dir = Path.GetDirectoryName(_settingsPath);
        if (!string.IsNullOrEmpty(dir))
        {
            Directory.CreateDirectory(dir);
        }
        File.WriteAllText(_settingsPath, JsonSerializer.Serialize(Current, JsonOpts));
    }

    public void SaveDriveTbw(string driveId, double tbwTerabytes)
    {
        var map = Current.DriveRatedTbw is not null
            ? new Dictionary<string, double>(Current.DriveRatedTbw)
            : new Dictionary<string, double>();
        if (tbwTerabytes > 0)
        {
            map[driveId] = Math.Clamp(tbwTerabytes, 10, 100_000);
        }
        else
        {
            map.Remove(driveId);
        }
        Save(Current with { DriveRatedTbw = map });
    }

    private static AppSettings Sanitize(AppSettings s) => new(
        SamplingIntervalMs: Math.Clamp(s.SamplingIntervalMs, 500, 60_000),
        RetentionDays: Math.Clamp(s.RetentionDays, 1, 365),
        DbMaxSizeMb: Math.Clamp(s.DbMaxSizeMb, 8, 1024),
        ProtectionProfile: s.ProtectionProfile is "Balanced" or "Developer" or "Conservative"
            ? s.ProtectionProfile
            : "Balanced",
        EnableEtwWhenElevated: s.EnableEtwWhenElevated,
        AutoThrottleRunaway: s.AutoThrottleRunaway,
        DriveRatedTbw: s.DriveRatedTbw);
}

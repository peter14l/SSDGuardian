using CommunityToolkit.Mvvm.ComponentModel;
using SSDGuardian.Core.Formatting;
using SSDGuardian.Core.Models;

namespace SSDGuardian.Infrastructure.ViewModels;

public sealed partial class ProcessRowViewModel : ObservableObject
{
    public uint Pid { get; }
    public string ProcessName { get; }

    [ObservableProperty] private string? _exePath;
    [ObservableProperty] private WorkloadCategory _category;
    [ObservableProperty] private ulong _totalWriteBytes;
    [ObservableProperty] private ulong _totalReadBytes;
    [ObservableProperty] private double _writeRateBps;
    [ObservableProperty] private ulong _sampleCount;
    [ObservableProperty] private DataProvenance _provenance;
    [ObservableProperty] private bool _isThrottled;

    public string ThrottleActionLabel => IsThrottled ? "Release I/O" : "Throttle 5 MB/s";

    partial void OnIsThrottledChanged(bool value) => OnPropertyChanged(nameof(ThrottleActionLabel));

    public ProcessRowViewModel(ProcessWriteSummary src)
    {
        Pid = src.Pid;
        ProcessName = src.ProcessName;
        UpdateFrom(src);
    }

    public void UpdateFrom(ProcessWriteSummary src)
    {
        ExePath = src.ExePath;
        Category = src.Category;
        TotalWriteBytes = src.TotalWriteBytes;
        TotalReadBytes = src.TotalReadBytes;
        WriteRateBps = src.WriteRateBps;
        SampleCount = src.SampleCount;
        Provenance = src.Provenance;
    }
}

public sealed partial class RecommendationRowViewModel : ObservableObject
{
    public string Id { get; }

    [ObservableProperty] private string _title = "";
    [ObservableProperty] private string _description = "";
    [ObservableProperty] private string _reason = "";
    [ObservableProperty] private string _expectedEffect = "";
    [ObservableProperty] private RiskLevel _riskLevel;
    [ObservableProperty] private string _rollbackStrategy = "";
    [ObservableProperty] private ulong _estimatedDailySavingsBytes;
    [ObservableProperty] private ConfidenceLevel _confidence;
    [ObservableProperty] private bool _isApplied;
    [ObservableProperty] private bool _requiresElevation;

    public bool IsDeveloperOnly => Id is "opt_build_cache_env" or "opt_ram_temp_scoped" or "opt_wsearch_dev_exclude";

    public string StatusBadge => IsApplied
        ? "Applied"
        : RequiresElevation
            ? "Requires Administrator"
            : IsDeveloperOnly
                ? "Requires Developer Profile"
                : "Ready";

    partial void OnIsAppliedChanged(bool value) => OnPropertyChanged(nameof(StatusBadge));

    public RecommendationRowViewModel(OptimizationRecommendation src)
    {
        Id = src.Id;
        UpdateFrom(src);
    }

    public void UpdateFrom(OptimizationRecommendation src)
    {
        Title = src.Title;
        Description = src.Description;
        Reason = src.Reason;
        ExpectedEffect = src.ExpectedEffect;
        RiskLevel = src.RiskLevel;
        RollbackStrategy = src.RollbackStrategy;
        EstimatedDailySavingsBytes = src.EstimatedDailySavingsBytes;
        Confidence = src.Confidence;
        IsApplied = src.IsApplied;
        RequiresElevation = src.RequiresElevation;
    }
}

public sealed partial class PatternRowViewModel : ObservableObject
{
    public string Id { get; }

    [ObservableProperty] private string _title = "";
    [ObservableProperty] private string _evidence = "";
    [ObservableProperty] private ConfidenceLevel _confidence;

    public PatternRowViewModel(WritePattern src)
    {
        Id = src.Id;
        UpdateFrom(src);
    }

    public void UpdateFrom(WritePattern src)
    {
        Title = src.Title;
        Evidence = src.Evidence;
        Confidence = src.Confidence;
    }
}

public sealed partial class CategoryBreakdownRowViewModel : ObservableObject
{
    public string Category { get; }

    [ObservableProperty] private ulong _bytes;
    [ObservableProperty] private string _formattedBytes = "0 B";
    [ObservableProperty] private double _sharePercent;

    public CategoryBreakdownRowViewModel(string category, ulong bytes, double sharePercent)
    {
        Category = category;
        UpdateFrom(bytes, sharePercent);
    }

    public void UpdateFrom(ulong bytes, double sharePercent)
    {
        Bytes = bytes;
        FormattedBytes = ByteFormatter.FormatBytes(bytes);
        SharePercent = sharePercent;
    }
}

public sealed partial class HistoryRowViewModel : ObservableObject
{
    public string Key { get; }
    public string RecommendationId { get; }
    public string DisplayTitle { get; }
    public bool DryRun { get; }
    public bool Success { get; }

    [ObservableProperty] private string _message = "";
    [ObservableProperty] private string? _rollbackToken;

    public bool CanRollback => !DryRun && Success && !string.IsNullOrWhiteSpace(RollbackToken);

    partial void OnRollbackTokenChanged(string? value) => OnPropertyChanged(nameof(CanRollback));

    public HistoryRowViewModel(OptimizationExecutionResult src)
    {
        RecommendationId = src.RecommendationId;
        DryRun = src.DryRun;
        Success = src.Success;
        DisplayTitle = src.RecommendationId switch
        {
            "opt_temp_cleanup" => "Temp Cleanup (> 7 days)",
            "opt_build_cache_env" => "Shared Cargo Target Dir",
            "opt_npm_pnpm_cache" => "Package Cache Prune",
            "opt_log_retention" => "Log Retention (30 days)",
            "opt_ram_temp_scoped" => "Scoped RAM Scratch Check",
            "opt_browser_cache_policy" => "Browser Disk Cache Cap (256 MB)",
            "opt_crashdump_cap" => "Crash Dump Cleanup (> 7 days)",
            "opt_trim_volumes" => "OS TRIM / ReTrim (C:)",
            "opt_wsearch_dev_exclude" => "Dev Cache Scan Exclusions",
            "opt_fast_startup_hibernation" => "Hibernation & Fast Startup",
            _ => src.RecommendationId
        };
        Key = $"{src.RecommendationId}:{src.ExecutedAtMs}:{src.DryRun}";
        UpdateFrom(src);
    }

    public void UpdateFrom(OptimizationExecutionResult src)
    {
        Message = src.Message;
        RollbackToken = src.RollbackToken;
    }
}

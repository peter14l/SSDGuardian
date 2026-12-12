using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Core.Models;
using SSDGuardian.Infrastructure.Collections;
using SSDGuardian.Infrastructure.Services;
using System.Collections.ObjectModel;

namespace SSDGuardian.Infrastructure.ViewModels;

public sealed partial class OptimizationViewModel : ObservableObject
{
    private readonly IGuardianEngineService _engine;
    private readonly SettingsService _settingsService;

    [ObservableProperty] private string _lastExecutionMessage = "Select an optimization to preview (Dry-Run) or apply.";
    [ObservableProperty] private bool _isBusy;

    public ObservableCollection<RecommendationRowViewModel> Recommendations { get; } = [];
    public ObservableCollection<HistoryRowViewModel> History { get; } = [];

    public OptimizationViewModel(IGuardianEngineService engine, SettingsService settingsService)
    {
        _engine = engine;
        _settingsService = settingsService;
    }

    public string? GetPreApplyBlockReason(string id)
    {
        var profile = _settingsService.Current.ProtectionProfile;
        if (profile == "Conservative")
        {
            return "The active Protection Profile is 'Conservative' (read-only). Switch to 'Balanced' or 'Developer' in Settings to apply optimizations.";
        }
        if (profile == "Balanced" && id is "opt_build_cache_env" or "opt_ram_temp_scoped" or "opt_wsearch_dev_exclude")
        {
            return $"This optimization requires the 'Developer' Protection Profile in Settings (current: {profile}).";
        }
        return null;
    }

    [RelayCommand]
    public async Task RefreshAsync(CancellationToken ct = default)
    {
        var recs = await _engine.GetRecommendationsAsync(ct);
        var hist = await _engine.GetOptimizationHistoryAsync(20, ct);

        CollectionSync.SyncByKey(
            Recommendations,
            recs,
            vm => vm.Id,
            src => src.Id,
            src => new RecommendationRowViewModel(src),
            (vm, src) => vm.UpdateFrom(src));

        CollectionSync.SyncByKey(
            History,
            hist,
            vm => vm.Key,
            src => $"{src.RecommendationId}:{src.ExecutedAtMs}:{src.DryRun}",
            src => new HistoryRowViewModel(src),
            (vm, src) => vm.UpdateFrom(src));
    }

    public async Task<OptimizationExecutionResult> PreviewAsync(string id, CancellationToken ct = default)
    {
        IsBusy = true;
        try
        {
            var res = await _engine.ExecuteOptimizationAsync(id, dryRun: true, userConfirmed: false, ct);
            LastExecutionMessage = res.Message;
            await RefreshAsync(ct);
            return res;
        }
        finally
        {
            IsBusy = false;
        }
    }

    public async Task<OptimizationExecutionResult> ApplyAsync(string id, CancellationToken ct = default)
    {
        IsBusy = true;
        try
        {
            var res = await _engine.ExecuteOptimizationAsync(id, dryRun: false, userConfirmed: true, ct);
            LastExecutionMessage = res.Message;
            await RefreshAsync(ct);
            return res;
        }
        finally
        {
            IsBusy = false;
        }
    }

    public async Task<string> RollbackAsync(string rollbackToken, CancellationToken ct = default)
    {
        IsBusy = true;
        try
        {
            var (_, msg) = await _engine.RollbackOptimizationAsync(rollbackToken, ct);
            LastExecutionMessage = msg;
            await RefreshAsync(ct);
            return msg;
        }
        finally
        {
            IsBusy = false;
        }
    }
}

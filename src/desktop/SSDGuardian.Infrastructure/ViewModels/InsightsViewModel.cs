using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Infrastructure.Collections;
using System.Collections.ObjectModel;

namespace SSDGuardian.Infrastructure.ViewModels;

public sealed partial class InsightsViewModel : ObservableObject
{
    private readonly IGuardianEngineService _engine;

    [ObservableProperty] private string _summaryText = "Analyzing observed write patterns...";

    public ObservableCollection<PatternRowViewModel> Patterns { get; } = [];
    public ObservableCollection<CategoryBreakdownRowViewModel> CategoryBreakdown { get; } = [];

    public InsightsViewModel(IGuardianEngineService engine)
    {
        _engine = engine;
    }

    [RelayCommand]
    public async Task RefreshAsync(CancellationToken ct = default)
    {
        var procs = await _engine.GetProcessesAsync(100, ct);
        var patterns = await _engine.GetPatternsAsync(ct);

        CollectionSync.SyncByKey(
            Patterns,
            patterns,
            vm => vm.Id,
            src => src.Id,
            src => new PatternRowViewModel(src),
            (vm, src) => vm.UpdateFrom(src));

        var total = procs.Sum(p => (double)p.TotalWriteBytes);
        var grouped = procs
            .GroupBy(p => p.Category)
            .Select(g => (
                Category: g.Key.ToString(),
                Bytes: (ulong)g.Sum(x => (long)x.TotalWriteBytes),
                Share: total > 0 ? g.Sum(x => (double)x.TotalWriteBytes) / total * 100.0 : 0.0))
            .OrderByDescending(x => x.Bytes)
            .ToList();

        CollectionSync.SyncByKey(
            CategoryBreakdown,
            grouped,
            vm => vm.Category,
            src => src.Category,
            src => new CategoryBreakdownRowViewModel(src.Category, src.Bytes, src.Share),
            (vm, src) => vm.UpdateFrom(src.Bytes, src.Share));

        SummaryText = patterns.Count > 0
            ? $"Detected {patterns.Count} recurring or high-impact write pattern(s) from directly measured session activity."
            : "No unusual write patterns detected yet. Keep monitoring active during normal workflows.";
    }
}

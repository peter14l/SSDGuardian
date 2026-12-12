using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using SSDGuardian.Core.Formatting;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Core.Models;
using SSDGuardian.Infrastructure.Collections;
using System.Collections.ObjectModel;

namespace SSDGuardian.Infrastructure.ViewModels;

public sealed partial class WriteMonitorViewModel : ObservableObject
{
    private readonly IGuardianEngineService _engine;

    [ObservableProperty] private string _liveWriteRateText = "0 B/s";
    [ObservableProperty] private string _totalSessionWritesText = "0 B";
    [ObservableProperty] private string _totalSessionReadsText = "0 B";
    [ObservableProperty] private string _droppedEventsText = "0";
    [ObservableProperty] private string _searchQuery = string.Empty;
    [ObservableProperty] private string _throttleStatusMessage = string.Empty;

    public ObservableCollection<ProcessRowViewModel> Processes { get; } = [];
    public ObservableCollection<TimeSeriesPoint> Series { get; } = [];
    private List<ProcessWriteSummary> _allProcesses = [];
    private HashSet<uint> _throttledPids = [];

    public WriteMonitorViewModel(IGuardianEngineService engine)
    {
        _engine = engine;
    }

    partial void OnSearchQueryChanged(string value) => ApplyFilter();

    [RelayCommand]
    public async Task RefreshAsync(CancellationToken ct = default)
    {
        var status = await _engine.GetStatusAsync(ct);
        var procs = await _engine.GetProcessesAsync(100, ct);
        var ts = await _engine.GetTimeSeriesAsync(ct);
        var throttled = await _engine.GetThrottledPidsAsync(ct);

        _throttledPids = throttled.ToHashSet();
        _allProcesses = procs.ToList();
        DroppedEventsText = status.DroppedEvents.ToString("N0");

        ulong totalWrite = 0;
        ulong totalRead = 0;
        foreach (var p in procs)
        {
            totalWrite += p.TotalWriteBytes;
            totalRead += p.TotalReadBytes;
        }
        TotalSessionWritesText = ByteFormatter.FormatBytes(totalWrite);
        TotalSessionReadsText = ByteFormatter.FormatBytes(totalRead);
        LiveWriteRateText = ts.Count > 0 ? ByteFormatter.FormatRate(ts[^1].WriteRateBps) : "0 B/s";

        CollectionSync.SyncByKey(
            Series,
            ts.TakeLast(60).ToList(),
            pt => pt.BucketStartMs,
            pt => pt.BucketStartMs,
            pt => pt,
            (_, _) => { });

        ApplyFilter();
    }

    private void ApplyFilter()
    {
        var q = SearchQuery?.Trim() ?? string.Empty;
        var filtered = _allProcesses
            .Where(p => string.IsNullOrEmpty(q) ||
                        p.ProcessName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                        p.Category.ToString().Contains(q, StringComparison.OrdinalIgnoreCase))
            .ToList();

        CollectionSync.SyncByKey(
            Processes,
            filtered,
            vm => (vm.Pid, vm.ProcessName),
            src => (src.Pid, src.ProcessName),
            src =>
            {
                var row = new ProcessRowViewModel(src);
                row.IsThrottled = _throttledPids.Contains(src.Pid);
                return row;
            },
            (vm, src) =>
            {
                vm.UpdateFrom(src);
                vm.IsThrottled = _throttledPids.Contains(src.Pid);
            },
            preserveExistingOrder: true);
    }

    [RelayCommand]
    public void SortByWrites()
    {
        var q = SearchQuery?.Trim() ?? string.Empty;
        var sorted = _allProcesses
            .Where(p => string.IsNullOrEmpty(q) ||
                        p.ProcessName.Contains(q, StringComparison.OrdinalIgnoreCase) ||
                        p.Category.ToString().Contains(q, StringComparison.OrdinalIgnoreCase))
            .OrderByDescending(p => p.TotalWriteBytes)
            .ToList();

        CollectionSync.SyncByKey(
            Processes,
            sorted,
            vm => (vm.Pid, vm.ProcessName),
            src => (src.Pid, src.ProcessName),
            src =>
            {
                var row = new ProcessRowViewModel(src);
                row.IsThrottled = _throttledPids.Contains(src.Pid);
                return row;
            },
            (vm, src) =>
            {
                vm.UpdateFrom(src);
                vm.IsThrottled = _throttledPids.Contains(src.Pid);
            },
            preserveExistingOrder: false);
    }

    public async Task<ThrottleResult> ToggleThrottleAsync(uint pid, bool isCurrentlyThrottled, CancellationToken ct = default)
    {
        var res = isCurrentlyThrottled
            ? await _engine.UnthrottleProcessAsync(pid, ct)
            : await _engine.ThrottleProcessAsync(pid, 5 * 1024 * 1024, userConfirmed: true, ct);
        ThrottleStatusMessage = res.Message;
        await RefreshAsync(ct);
        return res;
    }
}

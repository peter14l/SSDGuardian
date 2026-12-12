using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Core.Models;
using SSDGuardian.Infrastructure.Collections;
using System.Collections.ObjectModel;

namespace SSDGuardian.Infrastructure.ViewModels;

public sealed partial class ApplicationsViewModel : ObservableObject
{
    private readonly IGuardianEngineService _engine;

    [ObservableProperty] private string _selectedCategory = "All";
    [ObservableProperty] private ProcessRowViewModel? _selectedProcess;

    public IReadOnlyList<string> Categories { get; } =
    [
        "All", "BuildSystems", "DevelopmentTools", "AiApplications",
        "Browsers", "PackageManagers", "SystemActivity", "BackgroundApps", "Games", "Unknown"
    ];

    public ObservableCollection<ProcessRowViewModel> FilteredProcesses { get; } = [];
    private List<ProcessWriteSummary> _all = [];

    public ApplicationsViewModel(IGuardianEngineService engine)
    {
        _engine = engine;
    }

    partial void OnSelectedCategoryChanged(string value) => ApplyFilter();

    [RelayCommand]
    public async Task RefreshAsync(CancellationToken ct = default)
    {
        var procs = await _engine.GetProcessesAsync(150, ct);
        _all = procs.ToList();
        ApplyFilter();
        if (SelectedProcess is null && FilteredProcesses.Count > 0)
        {
            SelectedProcess = FilteredProcesses[0];
        }
    }

    private void ApplyFilter()
    {
        var filtered = _all
            .Where(p => SelectedCategory == "All" || p.Category.ToString() == SelectedCategory)
            .ToList();

        CollectionSync.SyncByKey(
            FilteredProcesses,
            filtered,
            vm => (vm.Pid, vm.ProcessName),
            src => (src.Pid, src.ProcessName),
            src => new ProcessRowViewModel(src),
            (vm, src) => vm.UpdateFrom(src));
    }
}

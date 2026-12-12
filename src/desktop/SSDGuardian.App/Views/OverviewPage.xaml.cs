using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml.Controls;
using SSDGuardian.Infrastructure.ViewModels;

namespace SSDGuardian.App.Views;

public sealed partial class OverviewPage : Page, IRefreshablePage
{
    public OverviewViewModel ViewModel { get; }

    public OverviewPage()
    {
        ViewModel = App.Current.Services.GetRequiredService<OverviewViewModel>();
        InitializeComponent();
    }

    public Task RefreshAsync() => ViewModel.RefreshAsync();
}

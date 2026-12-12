using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml.Controls;
using SSDGuardian.Infrastructure.ViewModels;

namespace SSDGuardian.App.Views;

public sealed partial class InsightsPage : Page, IRefreshablePage
{
    public InsightsViewModel ViewModel { get; }

    public InsightsPage()
    {
        ViewModel = App.Current.Services.GetRequiredService<InsightsViewModel>();
        InitializeComponent();
    }

    public Task RefreshAsync() => ViewModel.RefreshAsync();
}

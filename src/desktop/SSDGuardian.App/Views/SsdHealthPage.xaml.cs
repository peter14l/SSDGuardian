using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml.Controls;
using SSDGuardian.Infrastructure.ViewModels;

namespace SSDGuardian.App.Views;

public sealed partial class SsdHealthPage : Page, IRefreshablePage
{
    public SsdHealthViewModel ViewModel { get; }

    public SsdHealthPage()
    {
        ViewModel = App.Current.Services.GetRequiredService<SsdHealthViewModel>();
        InitializeComponent();
    }

    public Task RefreshAsync() => ViewModel.RefreshAsync();
}

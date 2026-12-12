using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml.Controls;
using SSDGuardian.Infrastructure.ViewModels;

namespace SSDGuardian.App.Views;

public sealed partial class SettingsPage : Page, IRefreshablePage
{
    public SettingsViewModel ViewModel { get; }

    public SettingsPage()
    {
        ViewModel = App.Current.Services.GetRequiredService<SettingsViewModel>();
        InitializeComponent();
    }

    public Task RefreshAsync() => Task.CompletedTask;
}

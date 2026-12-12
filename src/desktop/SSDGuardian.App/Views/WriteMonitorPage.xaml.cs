using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SSDGuardian.Infrastructure.ViewModels;

namespace SSDGuardian.App.Views;

public sealed partial class WriteMonitorPage : Page, IRefreshablePage
{
    public WriteMonitorViewModel ViewModel { get; }

    public WriteMonitorPage()
    {
        ViewModel = App.Current.Services.GetRequiredService<WriteMonitorViewModel>();
        InitializeComponent();
    }

    public Task RefreshAsync() => ViewModel.RefreshAsync();

    private async void OnThrottleClick(object sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: ProcessRowViewModel row }) return;

        if (!row.IsThrottled)
        {
            var dialog = new ContentDialog
            {
                Title = "Confirm I/O Throttle",
                Content = $"Cap disk I/O bandwidth for {row.ProcessName} (PID {row.Pid}) to 5 MB/s via Windows Job Object / Background I/O Priority?",
                PrimaryButtonText = "Throttle I/O",
                CloseButtonText = "Cancel",
                DefaultButton = ContentDialogButton.Close,
                XamlRoot = XamlRoot
            };
            if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;
        }

        await ViewModel.ToggleThrottleAsync(row.Pid, row.IsThrottled);
    }
}

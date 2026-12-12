using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using SSDGuardian.Infrastructure.ViewModels;

namespace SSDGuardian.App.Views;

public sealed partial class OptimizationPage : Page, IRefreshablePage
{
    public OptimizationViewModel ViewModel { get; }

    public OptimizationPage()
    {
        ViewModel = App.Current.Services.GetRequiredService<OptimizationViewModel>();
        InitializeComponent();
    }

    public Task RefreshAsync() => ViewModel.RefreshAsync();

    private async void OnDryRunClick(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: string id })
        {
            await ViewModel.PreviewAsync(id);
        }
    }

    private async void OnApplyClick(object sender, RoutedEventArgs e)
    {
        if (sender is not Button { Tag: string id }) return;

        var blockReason = ViewModel.GetPreApplyBlockReason(id);
        if (!string.IsNullOrWhiteSpace(blockReason))
        {
            ViewModel.LastExecutionMessage = blockReason;
            var blockedDialog = new ContentDialog
            {
                Title = "Profile requirement",
                Content = blockReason,
                CloseButtonText = "Understood",
                XamlRoot = XamlRoot
            };
            await blockedDialog.ShowAsync();
            return;
        }

        var preview = await ViewModel.PreviewAsync(id);
        var dialog = new ContentDialog
        {
            Title = "Confirm optimization",
            Content = $"{preview.Message}\n\nDo you want to apply this optimization now?",
            PrimaryButtonText = "Apply optimization",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Close,
            XamlRoot = XamlRoot
        };

        var result = await dialog.ShowAsync();
        if (result == ContentDialogResult.Primary)
        {
            await ViewModel.ApplyAsync(id);
        }
    }

    private async void OnRollbackClick(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: string token } && !string.IsNullOrWhiteSpace(token))
        {
            await ViewModel.RollbackAsync(token);
        }
    }
}

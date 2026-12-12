using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml.Controls;
using SSDGuardian.Infrastructure.ViewModels;

namespace SSDGuardian.App.Views;

public sealed partial class ApplicationsPage : Page, IRefreshablePage
{
    public ApplicationsViewModel ViewModel { get; }

    public ApplicationsPage()
    {
        ViewModel = App.Current.Services.GetRequiredService<ApplicationsViewModel>();
        InitializeComponent();
    }

    public Task RefreshAsync() => ViewModel.RefreshAsync();
}

using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;
using Microsoft.UI.Xaml;
using SSDGuardian.Core.Interfaces;
using SSDGuardian.Infrastructure.Services;
using SSDGuardian.Infrastructure.ViewModels;

namespace SSDGuardian.App;

public partial class App : Application
{
    private Window? _window;
    public IServiceProvider Services { get; }

    public static new App Current => (App)Application.Current;

    public App()
    {
        InitializeComponent();
        var services = new ServiceCollection();
        services.AddLogging(b => b.SetMinimumLevel(LogLevel.Information));
        services.AddSingleton<SettingsService>();
        services.AddSingleton<StartupService>();
        services.AddSingleton<IGuardianEngineService, RustGuardianEngineService>();
        services.AddSingleton<OverviewViewModel>();
        services.AddSingleton<WriteMonitorViewModel>();
        services.AddSingleton<ApplicationsViewModel>();
        services.AddSingleton<OptimizationViewModel>();
        services.AddSingleton<SsdHealthViewModel>();
        services.AddSingleton<InsightsViewModel>();
        services.AddSingleton<SettingsViewModel>();
        Services = services.BuildServiceProvider();
    }

    private static Mutex? _singleInstanceMutex;

    protected override async void OnLaunched(LaunchActivatedEventArgs args)
    {
        _singleInstanceMutex = new Mutex(true, @"Local\SSDGuardian_SingleInstance", out bool createdNew);
        if (!createdNew)
        {
            Exit();
            return;
        }

        bool startMinimized = Environment.GetCommandLineArgs()
            .Any(a => a.Equals("--minimized", StringComparison.OrdinalIgnoreCase));

        var engine = Services.GetRequiredService<IGuardianEngineService>();
        var mainWindow = new MainWindow(engine);
        _window = mainWindow;
        await engine.StartAsync();

        if (startMinimized)
        {
            mainWindow.HideToTray();
        }
        else
        {
            mainWindow.Activate();
        }
    }
}

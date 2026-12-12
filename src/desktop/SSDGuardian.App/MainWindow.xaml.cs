using H.NotifyIcon;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using SSDGuardian.App.Views;
using SSDGuardian.Core.Interfaces;
using System.Runtime.InteropServices;
using System.Windows.Input;
using Windows.UI;
using WinRT.Interop;

namespace SSDGuardian.App;

public sealed partial class MainWindow : Window
{
    private const int SwRestore = 9;

    [DllImport("user32.dll")]
    private static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    private static extern bool SetForegroundWindow(IntPtr hWnd);

    private readonly IGuardianEngineService _engine;
    private readonly DispatcherTimer _refreshTimer;
    private readonly TaskbarIcon _trayIcon;
    private bool _isMonitoring = true;
    private bool _isExiting;
    private string _currentRoute = "Overview";

    public MainWindow(IGuardianEngineService engine)
    {
        InitializeComponent();
        _engine = engine;

        var openItem = new MenuFlyoutItem { Text = "Open SSD Guardian" };
        openItem.Click += OnTrayOpenClick;
        var toggleItem = new MenuFlyoutItem { Text = "Pause / Resume Monitoring" };
        toggleItem.Click += OnToggleMonitorClick;
        var exitItem = new MenuFlyoutItem { Text = "Exit SSD Guardian" };
        exitItem.Click += OnTrayExitClick;

        var flyout = new MenuFlyout();
        flyout.Items.Add(openItem);
        flyout.Items.Add(toggleItem);
        flyout.Items.Add(new MenuFlyoutSeparator());
        flyout.Items.Add(exitItem);

        var showCmd = new DelegateCommand(ShowFromTray);
        _trayIcon = new TaskbarIcon
        {
            ToolTipText = "SSD Guardian — Storage Protection Active",
            ContextMenuMode = ContextMenuMode.PopupMenu,
            ContextFlyout = flyout,
            LeftClickCommand = showCmd,
            DoubleClickCommand = showCmd,
            NoLeftClickDelay = true
        };
        _trayIcon.UpdateIcon(System.Drawing.SystemIcons.Shield);
        _trayIcon.ForceCreate();

        AppWindow.Closing += (_, args) =>
        {
            if (!_isExiting)
            {
                args.Cancel = true;
                HideToTray();
            }
        };

        _refreshTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
        _refreshTimer.Tick += async (_, _) => await RefreshActivePageAsync();
        _refreshTimer.Start();

        NavigateTo("Overview");
    }

    public void HideToTray()
    {
        AppWindow.Hide();
    }

    public void ShowFromTray()
    {
        DispatcherQueue.TryEnqueue(() =>
        {
            var hwnd = WindowNative.GetWindowHandle(this);
            AppWindow.Show();
            ShowWindow(hwnd, SwRestore);
            Activate();
            SetForegroundWindow(hwnd);
        });
    }

    private void OnTrayOpenClick(object sender, RoutedEventArgs e) => ShowFromTray();

    private async void OnTrayExitClick(object sender, RoutedEventArgs e)
    {
        _isExiting = true;
        _refreshTimer.Stop();
        _trayIcon.Dispose();
        await _engine.StopAsync();
        _engine.Dispose();
        DispatcherQueue.TryEnqueue(() =>
        {
            Close();
            Application.Current.Exit();
        });
    }

    private sealed class DelegateCommand(Action action) : ICommand
    {
        public event EventHandler? CanExecuteChanged { add { } remove { } }
        public bool CanExecute(object? parameter) => true;
        public void Execute(object? parameter) => action();
    }

    private void OnNavClick(object sender, RoutedEventArgs e)
    {
        if (sender is Button btn && btn.Tag is string route)
        {
            NavigateTo(route);
        }
    }

    public void NavigateTo(string route)
    {
        _currentRoute = route;
        TopBarTitle.Text = route switch
        {
            "Overview" => "Overview",
            "WriteMonitor" => "Write Monitor",
            "Applications" => "Applications",
            "Optimization" => "Optimization Center",
            "SsdHealth" => "SSD Health",
            "Insights" => "Insights",
            "Settings" => "Settings",
            _ => "Overview"
        };

        UpdateNavHighlight(route);

        var pageType = route switch
        {
            "Overview" => typeof(OverviewPage),
            "WriteMonitor" => typeof(WriteMonitorPage),
            "Applications" => typeof(ApplicationsPage),
            "Optimization" => typeof(OptimizationPage),
            "SsdHealth" => typeof(SsdHealthPage),
            "Insights" => typeof(InsightsPage),
            "Settings" => typeof(SettingsPage),
            _ => typeof(OverviewPage)
        };

        ContentFrame.Navigate(pageType);
        _ = RefreshActivePageAsync();
    }

    private void UpdateNavHighlight(string activeRoute)
    {
        var activeBg = new SolidColorBrush(Color.FromArgb(0xFF, 0x2B, 0x27, 0x10));
        var activeFg = new SolidColorBrush(Color.FromArgb(0xFF, 0xFF, 0xE5, 0x47));
        var inactiveBg = new SolidColorBrush(Colors.Transparent);
        var inactiveFg = new SolidColorBrush(Color.FromArgb(0xFF, 0x9A, 0xA4, 0xB2));

        foreach (var btn in new[] { NavOverview, NavMonitor, NavApps, NavOptimize, NavHealth, NavInsights, NavSettings })
        {
            bool isActive = (btn.Tag as string) == activeRoute;
            btn.Background = isActive ? activeBg : inactiveBg;
            btn.Foreground = isActive ? activeFg : inactiveFg;
        }
    }

    private async void OnToggleMonitorClick(object sender, RoutedEventArgs e)
    {
        if (_isMonitoring)
        {
            await _engine.StopAsync();
            _isMonitoring = false;
            ToggleMonitorBtn.Content = "Resume Monitoring";
        }
        else
        {
            await _engine.StartAsync();
            _isMonitoring = true;
            ToggleMonitorBtn.Content = "Pause Monitoring";
        }
        await RefreshActivePageAsync();
    }

    private async void OnRefreshClick(object sender, RoutedEventArgs e)
    {
        await RefreshActivePageAsync();
    }

    private async Task RefreshActivePageAsync()
    {
        var status = await _engine.GetStatusAsync();
        _isMonitoring = status.IsMonitoring;
        ToggleMonitorBtn.Content = _isMonitoring ? "Pause Monitoring" : "Resume Monitoring";
        SidebarEngineStatus.Text = _engine.IsNativeAvailable
            ? $"{status.MonitoringMode} • {status.TotalEventsProcessed:N0} events"
            : (_engine.InitializationError ?? "Native engine unavailable");

        if (ContentFrame.Content is IRefreshablePage page)
        {
            await page.RefreshAsync();
        }
    }
}

public interface IRefreshablePage
{
    Task RefreshAsync();
}

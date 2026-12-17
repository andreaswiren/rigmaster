using System.Windows;
using System.Windows.Threading;
using Rigmaster.Models;
using Rigmaster.Services;
using Rigmaster.ViewModels;

namespace Rigmaster;

public partial class App : Application
{
    private static Mutex? _singleInstanceMutex;

    private MainWindow? _mainWindow;
    private MainViewModel? _mainViewModel;
    private TrayIcon? _trayIcon;
    private DispatcherTimer? _timer;
    private FanatecService? _fanatecService;
    private CheckStatus _lastNotifiedStatus = CheckStatus.Unknown;

    protected override void OnStartup(StartupEventArgs e)
    {
        _singleInstanceMutex = new Mutex(true, "Rigmaster_SingleInstance", out var isNew);
        if (!isNew)
        {
            MessageBox.Show("Rigmaster is already running — check the system tray.", "Rigmaster");
            Shutdown();
            return;
        }

        base.OnStartup(e);

        // Composition root — plain constructor wiring, no container needed.
        var config = new ConfigurationService();
        var profileService = new ProfileService();
        var brakeProfileService = new BrakeProfileService();
        _fanatecService = new FanatecService();
        var audioService = new AudioService(config);
        var sonarService = new SonarService();
        var batteryService = new HeadsetBatteryService();
        var audioDoctor = new AudioDoctorService(config, sonarService, batteryService);
        var audioVendors = new AudioVendorService(config);
        var speakerTest = new SpeakerTestService();
        var rigHardware = new RigHardwareService(config);
        var gameDetection = new GameDetectionService(config);
        var appMonitor = new ApplicationMonitorService(config);
        var systemMonitor = new SystemMonitorService(config);
        var networkService = new NetworkService(config);
        var autoStart = new AutoStartService();
        var iracing = new IRacingService(config);
        var lmu = new LmuService(config);
        var trackCatalog = new TrackCatalogService();
        var carCatalog = new CarCatalogService();
        var mappingService = new MappingService();
        var rigProfileService = new RigProfileService();

        var dashboard = new DashboardViewModel(appMonitor, audioService, audioDoctor, audioVendors, rigHardware, systemMonitor, networkService);
        var profiles = new ProfilesViewModel(_fanatecService, profileService, config);
        var brakes = new BrakeProfilesViewModel(_fanatecService, brakeProfileService, config, profiles);
        var mapping = new MappingViewModel(mappingService, profileService, brakeProfileService,
            config, _fanatecService, trackCatalog, carCatalog, rigProfileService);
        var shifter = new RigDeviceViewModel("Shifter", "Shifter",
            "Presence checks and profiles for your shifter — H-pattern or sequential, any manufacturer.", config, rigHardware, rigProfileService);
        var belt = new RigDeviceViewModel("Belt tensioner", "Belt Tensioner",
            "Presence checks and profiles for belt tensioner hardware and its companion software.", config, rigHardware, rigProfileService);
        var motion = new RigDeviceViewModel("Motion", "Motion",
            "Presence checks and profiles for your motion platform and its control software (SimFeedback, SRS, QubicManager, …).", config, rigHardware, rigProfileService);
        var audio = new AudioViewModel(audioDoctor, audioVendors, speakerTest, audioService, config);
        var cars = new CarsViewModel(iracing, lmu, carCatalog);
        var tracks = new TracksViewModel(iracing, lmu, trackCatalog);
        var settings = new SettingsViewModel(config, autoStart);

        _mainViewModel = new MainViewModel(config, gameDetection, dashboard, profiles, brakes,
            mapping, shifter, belt, motion, audio, cars, tracks, settings);
        _mainWindow = new MainWindow(_mainViewModel);

        _trayIcon = new TrayIcon();
        _trayIcon.OpenRequested += (_, _) => ShowMainWindow();
        _trayIcon.RunChecksRequested += (_, _) => _ = _mainViewModel.Dashboard.RunChecksAsync();
        _trayIcon.FixAllRequested += (_, _) => _mainViewModel.Dashboard.FixAllCommand.Execute(null);
        _trayIcon.StartAllAppsRequested += (_, _) => _ = appMonitor.StartAllMissingApplicationsAsync();
        _trayIcon.UnmuteRequested += (_, _) => audioService.UnmuteAll();
        _trayIcon.ExitRequested += (_, _) => ExitApplication();

        _mainViewModel.StatusChanged += (_, status) =>
        {
            _trayIcon.SetStatus(status, _mainViewModel.StatusText);
            if (config.Settings.General.ShowNotifications &&
                status != _lastNotifiedStatus && status != CheckStatus.OK && _lastNotifiedStatus != CheckStatus.Unknown)
            {
                _trayIcon.ShowNotification("Rigmaster", _mainViewModel.StatusText, status);
            }
            _lastNotifiedStatus = status;
        };

        var startMinimized = e.Args.Contains("--minimized") || config.Settings.General.StartMinimized;
        if (!startMinimized)
            ShowMainWindow();

        _timer = new DispatcherTimer
        {
            Interval = TimeSpan.FromSeconds(_mainViewModel.CheckIntervalSeconds),
        };
        _timer.Tick += async (_, _) =>
        {
            _timer.Interval = TimeSpan.FromSeconds(_mainViewModel.CheckIntervalSeconds);
            await _mainViewModel.PeriodicTickAsync();
        };
        _timer.Start();

        _ = _mainViewModel.InitializeAsync();
    }

    private void ShowMainWindow()
    {
        if (_mainWindow == null) return;
        _mainWindow.Show();
        if (_mainWindow.WindowState == WindowState.Minimized)
            _mainWindow.WindowState = WindowState.Normal;
        _mainWindow.Activate();
    }

    private void ExitApplication()
    {
        _timer?.Stop();
        _trayIcon?.Dispose();
        _fanatecService?.Disconnect();
        _mainWindow?.CloseForReal();
        Shutdown();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        _trayIcon?.Dispose();
        _singleInstanceMutex?.ReleaseMutex();
        base.OnExit(e);
    }
}

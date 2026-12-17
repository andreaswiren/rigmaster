using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

public partial class MainViewModel : ObservableObject
{
    private readonly ConfigurationService _configService;
    private readonly GameDetectionService _gameDetection;

    public DashboardViewModel Dashboard { get; }
    public ProfilesViewModel Profiles { get; }
    public BrakeProfilesViewModel Brakes { get; }
    public MappingViewModel Mapping { get; }
    public RigDeviceViewModel Shifter { get; }
    public RigDeviceViewModel Belt { get; }
    public RigDeviceViewModel Motion { get; }
    public AudioViewModel Audio { get; }
    public CarsViewModel Cars { get; }
    public TracksViewModel Tracks { get; }
    public SettingsViewModel Settings { get; }

    [ObservableProperty] private ObservableObject _currentPage;
    [ObservableProperty] private string _statusText = "Initializing…";
    [ObservableProperty] private CheckStatus _overallStatus = CheckStatus.Unknown;

    public event EventHandler<CheckStatus>? StatusChanged;

    public MainViewModel(
        ConfigurationService configService,
        GameDetectionService gameDetection,
        DashboardViewModel dashboard,
        ProfilesViewModel profiles,
        BrakeProfilesViewModel brakes,
        MappingViewModel mapping,
        RigDeviceViewModel shifter,
        RigDeviceViewModel belt,
        RigDeviceViewModel motion,
        AudioViewModel audio,
        CarsViewModel cars,
        TracksViewModel tracks,
        SettingsViewModel settings)
    {
        _configService = configService;
        _gameDetection = gameDetection;
        Dashboard = dashboard;
        Profiles = profiles;
        Brakes = brakes;
        Mapping = mapping;
        Shifter = shifter;
        Belt = belt;
        Motion = motion;
        Audio = audio;
        Cars = cars;
        Tracks = tracks;
        Settings = settings;
        _currentPage = dashboard;

        Dashboard.StatusChanged += (_, status) =>
        {
            OverallStatus = status;
            StatusText = Dashboard.Summary;
            StatusChanged?.Invoke(this, status);
        };

        Cars.CreateProfileRequested += (_, car) =>
        {
            Profiles.NewProfileForCar(car);
            CurrentPage = Profiles;
        };
    }

    public int CheckIntervalSeconds => Math.Max(5, _configService.Settings.General.CheckIntervalSeconds);

    public string VersionText
    {
        get
        {
            var version = System.Reflection.Assembly.GetExecutingAssembly().GetName().Version;
            return $"Rigmaster v{version?.ToString(3) ?? "1.0.0"}";
        }
    }

    [RelayCommand] private void ShowDashboard() => CurrentPage = Dashboard;
    [RelayCommand] private void ShowProfiles() => CurrentPage = Profiles;
    [RelayCommand] private void ShowBrakes() => CurrentPage = Brakes;

    [RelayCommand]
    private void ShowMapping()
    {
        // Profiles may have changed since last visit — refresh the option lists.
        Mapping.Reload();
        CurrentPage = Mapping;
    }

    [RelayCommand] private void ShowShifter() => CurrentPage = Shifter;
    [RelayCommand] private void ShowBelt() => CurrentPage = Belt;
    [RelayCommand] private void ShowMotion() => CurrentPage = Motion;
    [RelayCommand] private void ShowAudio() => CurrentPage = Audio;
    [RelayCommand] private void ShowCars() => CurrentPage = Cars;
    [RelayCommand] private void ShowTracks() => CurrentPage = Tracks;
    [RelayCommand] private void ShowSettings() => CurrentPage = Settings;

    public async Task InitializeAsync()
    {
        await Dashboard.RunChecksAsync();
        await Profiles.RefreshWheelbaseAsync();
        await Shifter.RefreshAsync();
        await Belt.RefreshAsync();
        await Motion.RefreshAsync();
        await Cars.RefreshAsync();
        await Tracks.RefreshAsync();
    }

    public async Task PeriodicTickAsync()
    {
        // While a sim is running we stay out of the way completely: no WMI,
        // no pings, no audio probing — every frame counts.
        var game = _gameDetection.GetRunningGame();
        if (game != null)
        {
            StatusText = $"Paused — {game} is running";
            return;
        }

        await Dashboard.RunChecksAsync();
    }
}

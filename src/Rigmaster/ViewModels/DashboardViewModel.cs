using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

public partial class DashboardViewModel : ObservableObject
{
    private readonly ApplicationMonitorService _appMonitor;
    private readonly AudioService _audioService;
    private readonly AudioDoctorService _audioDoctor;
    private readonly AudioVendorService _audioVendors;
    private readonly RigHardwareService _rigHardware;
    private readonly SystemMonitorService _systemMonitor;
    private readonly NetworkService _networkService;

    public ObservableCollection<CheckResultViewModel> Applications { get; } = new();
    public ObservableCollection<CheckResultViewModel> Audio { get; } = new();
    public ObservableCollection<CheckResultViewModel> Hardware { get; } = new();
    public ObservableCollection<CheckResultViewModel> System { get; } = new();
    public ObservableCollection<CheckResultViewModel> Network { get; } = new();

    [ObservableProperty] private bool _isChecking;
    [ObservableProperty] private string _summary = "Not checked yet";
    [ObservableProperty] private CheckStatus _overallStatus = CheckStatus.Unknown;
    [ObservableProperty] private string _lastChecked = "";

    public event EventHandler<CheckStatus>? StatusChanged;

    public DashboardViewModel(
        ApplicationMonitorService appMonitor,
        AudioService audioService,
        AudioDoctorService audioDoctor,
        AudioVendorService audioVendors,
        RigHardwareService rigHardware,
        SystemMonitorService systemMonitor,
        NetworkService networkService)
    {
        _appMonitor = appMonitor;
        _audioService = audioService;
        _audioDoctor = audioDoctor;
        _audioVendors = audioVendors;
        _rigHardware = rigHardware;
        _systemMonitor = systemMonitor;
        _networkService = networkService;
    }

    [RelayCommand]
    public async Task RunChecksAsync()
    {
        if (IsChecking) return;
        IsChecking = true;
        try
        {
            var appResults = await Task.Run(() => _appMonitor.CheckApplications());
            var audioResults = await Task.Run(() => _audioService.CheckAudioSettings());
            var doctorResults = await _audioDoctor.RunChecksAsync();
            var vendorResults = await Task.Run(_audioVendors.RunChecks);
            var hardwareResults = await Task.Run(() => _rigHardware.CheckHardware());
            var systemResults = await Task.Run(() => _systemMonitor.CheckSystemStatus());
            var networkResults = await _networkService.CheckNetworkAsync();

            audioResults.AddRange(doctorResults);
            audioResults.AddRange(vendorResults);

            Fill(Applications, appResults);
            Fill(Audio, audioResults);
            Fill(Hardware, hardwareResults);
            Fill(System, systemResults);
            Fill(Network, networkResults);

            var all = appResults.Concat(audioResults).Concat(hardwareResults)
                .Concat(systemResults).Concat(networkResults).ToList();
            var errors = all.Count(r => r.Status == CheckStatus.Error);
            var warnings = all.Count(r => r.Status == CheckStatus.Warning);

            OverallStatus = errors > 0 ? CheckStatus.Error
                : warnings > 0 ? CheckStatus.Warning
                : CheckStatus.OK;
            Summary = OverallStatus switch
            {
                CheckStatus.OK => "All systems go — ready to race",
                CheckStatus.Warning => $"{warnings} warning(s)",
                _ => $"{errors} error(s), {warnings} warning(s)",
            };
            LastChecked = $"Last checked {DateTime.Now:HH:mm:ss}";
            StatusChanged?.Invoke(this, OverallStatus);
        }
        finally
        {
            IsChecking = false;
        }
    }

    [RelayCommand]
    private async Task FixAllAsync()
    {
        await _appMonitor.StartAllMissingApplicationsAsync();
        _audioService.UnmuteAll();
        await RunChecksAsync();
    }

    private void Fill(ObservableCollection<CheckResultViewModel> target, IEnumerable<CheckResult> results)
    {
        target.Clear();
        foreach (var result in results)
            target.Add(new CheckResultViewModel(result, RunChecksAsync));
    }
}

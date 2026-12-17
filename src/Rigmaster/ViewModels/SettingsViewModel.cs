using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

/// <summary>
/// Generic application settings. Section-specific settings (audio, profiles,
/// shifter/belt/motion hardware) live under each section's own ⚙ Settings.
/// </summary>
public partial class SettingsViewModel : ObservableObject
{
    /// <summary>Categories managed by their own section pages.</summary>
    private static readonly string[] PageCategories = { "Shifter", "Belt tensioner", "Motion" };

    private readonly ConfigurationService _configService;
    private readonly AutoStartService _autoStart;

    public ObservableCollection<RequiredApplication> Applications { get; } = new();
    public ObservableCollection<PingTarget> PingTargets { get; } = new();
    /// <summary>Hardware not covered by a section page (handbrake, other).</summary>
    public ObservableCollection<RigHardwareItem> RigHardware { get; } = new();

    public string[] HardwareCategories { get; } = { "Handbrake", "Bass shaker", "Other" };
    public string[] HardwareDetectionTypes => RigHardwareCategories.DetectionTypes;

    [ObservableProperty] private int _checkIntervalSeconds;
    [ObservableProperty] private bool _pauseChecksDuringGame;
    [ObservableProperty] private string _gameProcessNames = "";
    [ObservableProperty] private bool _startMinimized;
    [ObservableProperty] private bool _autoStartWithWindows;
    [ObservableProperty] private bool _showNotifications;
    [ObservableProperty] private string _statusMessage = "";

    public SettingsViewModel(ConfigurationService configService, AutoStartService autoStart)
    {
        _configService = configService;
        _autoStart = autoStart;
        LoadFromSettings();
    }

    public void LoadFromSettings()
    {
        var s = _configService.Settings;

        Applications.Clear();
        foreach (var app in s.RequiredApplications)
            Applications.Add(app);

        PingTargets.Clear();
        foreach (var target in s.PingTargets)
            PingTargets.Add(target);

        RigHardware.Clear();
        foreach (var item in s.RigHardware.Where(i => !PageCategories.Contains(i.Category)))
            RigHardware.Add(item);

        CheckIntervalSeconds = s.General.CheckIntervalSeconds;
        PauseChecksDuringGame = s.General.PauseChecksDuringGame;
        GameProcessNames = s.General.GameProcessNames;
        StartMinimized = s.General.StartMinimized;
        AutoStartWithWindows = _autoStart.IsAutoStartEnabled();
        ShowNotifications = s.General.ShowNotifications;
    }

    [RelayCommand]
    private void AddApplication() =>
        Applications.Add(new RequiredApplication { Name = "New app", Enabled = true });

    [RelayCommand]
    private void RemoveApplication(RequiredApplication app) => Applications.Remove(app);

    [RelayCommand]
    private void AddPingTarget() =>
        PingTargets.Add(new PingTarget { Name = "New target", Address = "1.1.1.1", MaxPingMs = 100 });

    [RelayCommand]
    private void RemovePingTarget(PingTarget target) => PingTargets.Remove(target);

    [RelayCommand]
    private void AddRigHardware() =>
        RigHardware.Add(new RigHardwareItem { Name = "New device", Category = "Other", DetectionType = "UsbDevice" });

    [RelayCommand]
    private void RemoveRigHardware(RigHardwareItem item) => RigHardware.Remove(item);

    [RelayCommand]
    private void Save()
    {
        var s = _configService.Settings;
        s.RequiredApplications = Applications.ToList();
        s.PingTargets = PingTargets.ToList();

        // Preserve the items owned by the section pages.
        s.RigHardware = s.RigHardware
            .Where(i => PageCategories.Contains(i.Category))
            .Concat(RigHardware)
            .ToList();

        s.General.CheckIntervalSeconds = Math.Max(5, CheckIntervalSeconds);
        s.General.PauseChecksDuringGame = PauseChecksDuringGame;
        s.General.GameProcessNames = GameProcessNames;
        s.General.StartMinimized = StartMinimized;
        s.General.AutoStartWithWindows = AutoStartWithWindows;
        s.General.ShowNotifications = ShowNotifications;

        _configService.Save();
        _autoStart.SetAutoStart(AutoStartWithWindows);
        StatusMessage = $"Settings saved {DateTime.Now:HH:mm:ss}.";
    }
}

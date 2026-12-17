using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using NAudio.CoreAudioApi;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

/// <summary>A vendor recovery action bound to a button.</summary>
public partial class VendorActionViewModel : ObservableObject
{
    private readonly Func<Task<string>> _execute;
    private readonly Func<Func<Task<string>>, string, Task> _runner;

    public string Label { get; }

    public VendorActionViewModel(VendorAction action, Func<Func<Task<string>>, string, Task> runner)
    {
        Label = action.Label;
        _execute = action.Execute;
        _runner = runner;
    }

    [RelayCommand]
    private Task Run() => _runner(_execute, $"{Label}…");
}

public partial class AudioViewModel : ObservableObject
{
    private readonly AudioDoctorService _doctor;
    private readonly AudioVendorService _vendorService;
    private readonly SpeakerTestService _speakerTest;
    private readonly AudioService _audioService;
    private readonly ConfigurationService _configService;

    public ObservableCollection<CheckResultViewModel> Checks { get; } = new();
    public ObservableCollection<string> Log { get; } = new();
    public ObservableCollection<string> OutputDevices { get; } = new();
    public ObservableCollection<string> InputDevices { get; } = new();
    public ObservableCollection<VendorActionViewModel> VendorActions { get; } = new();
    public ObservableCollection<Models.AudioVendorConfig> VendorsEdit { get; } = new();

    [ObservableProperty] private bool _isBusy;
    [ObservableProperty] private bool _isSettingsOpen;
    [ObservableProperty] private string _surroundDevice = "";
    [ObservableProperty] private string _shakerDevice = "";

    public string HeadsetName => _configService.Settings.AudioDoctor.HeadsetDeviceName;
    public string SpdifName => _configService.Settings.AudioDoctor.SpdifDeviceName;
    public string LogText => string.Join(Environment.NewLine, Log);

    /// <summary>Direct access for section-settings bindings.</summary>
    public Models.AppSettings Cfg => _configService.Settings;

    /// <summary>Gates the SteelSeries recovery ladder + Sonar test in the UI.</summary>
    public bool IsSteelSeriesPresent => _doctor.IsSteelSeriesPresent;

    public AudioViewModel(
        AudioDoctorService doctor,
        AudioVendorService vendorService,
        SpeakerTestService speakerTest,
        AudioService audioService,
        ConfigurationService configService)
    {
        _doctor = doctor;
        _vendorService = vendorService;
        _speakerTest = speakerTest;
        _audioService = audioService;
        _configService = configService;

        RefreshDevices();
        RebuildVendorActions();
        LoadVendorsEdit();
        SurroundDevice = _configService.Settings.AudioSettings.OutputDeviceName;
        ShakerDevice = _configService.Settings.Shakers.OutputDeviceName;
    }

    private void RebuildVendorActions()
    {
        VendorActions.Clear();
        foreach (var action in _vendorService.GetRecoveryActions())
            VendorActions.Add(new VendorActionViewModel(action, RunStep));
    }

    private void LoadVendorsEdit()
    {
        VendorsEdit.Clear();
        foreach (var vendor in _configService.Settings.AudioDoctor.Vendors)
            VendorsEdit.Add(vendor);
    }

    [RelayCommand]
    private void ToggleSettings() => IsSettingsOpen = !IsSettingsOpen;

    [RelayCommand]
    private void AddVendor() => VendorsEdit.Add(new Models.AudioVendorConfig { Name = "New vendor" });

    [RelayCommand]
    private void RemoveVendor(Models.AudioVendorConfig vendor) => VendorsEdit.Remove(vendor);

    [RelayCommand]
    private async Task SaveSettingsAsync()
    {
        _configService.Settings.AudioDoctor.Vendors = VendorsEdit.ToList();
        _configService.Save();
        RebuildVendorActions();
        OnPropertyChanged(nameof(IsSteelSeriesPresent));
        OnPropertyChanged(nameof(HeadsetName));
        OnPropertyChanged(nameof(SpdifName));
        AddLog("Audio settings saved.");
        await RunChecksAsync();
    }

    [RelayCommand]
    private void CopyLog()
    {
        try
        {
            System.Windows.Clipboard.SetText(LogText);
            AddLog("Log copied to clipboard.");
        }
        catch (Exception ex)
        {
            AddLog($"Copy failed: {ex.Message}");
        }
    }

    [RelayCommand]
    private void RefreshDevices()
    {
        OutputDevices.Clear();
        foreach (var device in _audioService.GetDevices(DataFlow.Render))
            OutputDevices.Add(device);
        InputDevices.Clear();
        foreach (var device in _audioService.GetDevices(DataFlow.Capture))
            InputDevices.Add(device);
    }

    [RelayCommand]
    public async Task RunChecksAsync()
    {
        if (IsBusy) return;
        IsBusy = true;
        try
        {
            var results = await _doctor.RunChecksAsync();
            results.AddRange(await Task.Run(_vendorService.RunChecks));
            Checks.Clear();
            foreach (var result in results)
                Checks.Add(new CheckResultViewModel(result, RunChecksAsync));
            AddLog($"Checks complete: {results.Count(r => r.Status == Models.CheckStatus.OK)}/{results.Count} OK.");
        }
        finally
        {
            IsBusy = false;
        }
    }

    [RelayCommand]
    private async Task FixRoutingAsync() => await RunStep(_doctor.FixRoutingAsync, "Re-routing Sonar channels…");

    [RelayCommand]
    private async Task RestartGgAsync() => await RunStep(_doctor.RestartSteelSeriesGgAsync, "Restarting SteelSeries GG (takes ~30 s)…");

    [RelayCommand]
    private async Task ResetUsbAsync() => await RunStep(_doctor.ResetHeadsetUsbAsync, "Restarting headset USB device (UAC prompt)…");

    [RelayCommand]
    private async Task TestHeadsetAsync() => await RunStep(() => _doctor.PlayTestToneAsync(HeadsetName), "Playing tone on headset…");

    [RelayCommand]
    private async Task TestSpdifAsync() => await RunStep(() => _doctor.PlayTestToneAsync(SpdifName), "Playing tone on SPDIF…");

    [RelayCommand]
    private async Task TestSonarAsync() => await RunStep(() => _doctor.PlayTestToneAsync("SteelSeries Sonar - Gaming"), "Playing tone through Sonar Gaming…");

    /// <summary>Voice + hum on every channel of the selected output, one by one.</summary>
    [RelayCommand]
    private async Task SurroundSweepAsync()
    {
        if (IsBusy) return;
        if (string.IsNullOrWhiteSpace(SurroundDevice))
        {
            AddLog("Pick an output device for the surround test first.");
            return;
        }
        IsBusy = true;
        try
        {
            AddLog($"Surround sweep on '{SurroundDevice}' — listen for each speaker being named…");
            var progress = new Progress<string>(AddLog);
            AddLog(await _speakerTest.RunSurroundSweepAsync(SurroundDevice, progress));
        }
        catch (Exception ex)
        {
            AddLog($"Surround sweep failed: {ex.Message}");
        }
        finally
        {
            IsBusy = false;
        }
    }

    [RelayCommand]
    private async Task KerbEffectAsync() =>
        await RunStep(() => _speakerTest.RunKerbEffectAsync(ShakerDevice), "Playing kerb-effect bursts on the shaker output…");

    [RelayCommand]
    private async Task ShakerRumbleAsync() =>
        await RunStep(() => _speakerTest.RunShakerRumbleAsync(ShakerDevice), "Playing calibration rumble on the shaker output…");

    /// <summary>Persists the picked shaker device so the dashboard presence check uses it.</summary>
    partial void OnShakerDeviceChanged(string value)
    {
        if (string.IsNullOrWhiteSpace(value)) return;
        _configService.Settings.Shakers.OutputDeviceName = value;
        _configService.Save();
    }

    private async Task RunStep(Func<Task<string>> step, string startMessage)
    {
        if (IsBusy) return;
        IsBusy = true;
        try
        {
            AddLog(startMessage);
            AddLog(await step());
        }
        catch (Exception ex)
        {
            AddLog($"Failed: {ex.Message}");
        }
        finally
        {
            IsBusy = false;
        }
        await RunChecksAsync();
    }

    private void AddLog(string message)
    {
        Log.Insert(0, $"[{DateTime.Now:HH:mm:ss}] {message}");
        while (Log.Count > 100)
            Log.RemoveAt(Log.Count - 1);
        OnPropertyChanged(nameof(LogText));
    }
}

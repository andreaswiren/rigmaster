using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Loads and saves Rigmaster settings as JSON under %APPDATA%\Rigmaster.
/// </summary>
public class ConfigurationService
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        DefaultIgnoreCondition = JsonIgnoreCondition.Never,
        PropertyNameCaseInsensitive = true,
    };

    public static string DataDirectory { get; } =
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Rigmaster");

    private readonly string _settingsPath = Path.Combine(DataDirectory, "settings.json");

    public AppSettings Settings { get; private set; } = new();

    public event EventHandler? SettingsChanged;

    public ConfigurationService()
    {
        Load();
    }

    public void Load()
    {
        try
        {
            if (File.Exists(_settingsPath))
            {
                var json = File.ReadAllText(_settingsPath);
                Settings = JsonSerializer.Deserialize<AppSettings>(json, JsonOptions) ?? new AppSettings();
                EnsureCompanionDefaults();
                return;
            }
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to load settings: {ex.Message}");
        }

        Settings = CreateDefaultSettings();
        EnsureCompanionDefaults();
        Save();
    }

    /// <summary>
    /// Adds known sim-racing companion apps to the monitored list (disabled —
    /// enable the ones you use). Runs on every load so new companions appear
    /// after updates without wiping user settings.
    /// </summary>
    private void EnsureCompanionDefaults()
    {
        bool added = false;
        foreach (var companion in CompanionAppDefaults())
        {
            if (!Settings.RequiredApplications.Any(a =>
                    a.Name.Equals(companion.Name, StringComparison.OrdinalIgnoreCase) ||
                    a.ProcessName.Equals(companion.ProcessName, StringComparison.OrdinalIgnoreCase)))
            {
                Settings.RequiredApplications.Add(companion);
                added = true;
            }
        }
        if (added)
            Save();
    }

    /// <summary>
    /// Companion apps with running + (where externally detectable) logged-in
    /// checks. Login heuristics per app:
    ///  - Coach Dave Delta: settings file created once signed in
    ///  - Racelab: preferences file written after first login
    ///  - TrackTitan: app log exists once the app has run/signed in
    ///  - JRT: key.lic license file (strongest signal)
    ///  - Kapps: local backend on port 8185 answers when active
    ///  - Garage 61 / iOverlay / iRon: no documented external login state
    /// </summary>
    private static List<RequiredApplication> CompanionAppDefaults() => new()
    {
        new() { Name = "Coach Dave Delta", ProcessName = "Coach Dave Delta", Enabled = false,
                ExecutablePath = @"%LOCALAPPDATA%\CoachDaveDelta\Coach Dave Delta.exe",
                Login = new LoginCheck { Type = "FileExists", Path = @"%USERPROFILE%\.coachdavedelta.settings.json" } },
        new() { Name = "Racelab", ProcessName = "RacelabApps", Enabled = false,
                ExecutablePath = @"%LOCALAPPDATA%\racelabapps\RacelabApps.exe",
                Login = new LoginCheck { Type = "FileExists", Path = @"%APPDATA%\RacelabApps\user-preferences_v5.json" } },
        new() { Name = "TrackTitan", ProcessName = "Track Titan Desktop Application", Enabled = false,
                Login = new LoginCheck { Type = "FileExists", Path = @"%APPDATA%\track-titan-ghost-application\logs\main.log" } },
        new() { Name = "Garage 61", ProcessName = "garage61-launcher", Enabled = false },
        new() { Name = "iOverlay", ProcessName = "iOverlay", Enabled = false,
                ExecutablePath = @"C:\Program Files\iOverlay\iOverlay.exe" },
        new() { Name = "Kapps", ProcessName = "Kapps", Enabled = false,
                ExecutablePath = @"%LOCALAPPDATA%\kapps\Kapps.exe",
                Login = new LoginCheck { Type = "HttpOk", Path = "http://127.0.0.1:8185/" } },
        new() { Name = "JRT (Joel Real Timing)", ProcessName = "timing", Enabled = false,
                ExecutablePath = @"C:\Joel Real Timing\timing.exe",
                Login = new LoginCheck { Type = "FileExists", Path = @"C:\Joel Real Timing\key.lic" } },
        new() { Name = "iRon", ProcessName = "iron", Enabled = false },
    };

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(DataDirectory);
            File.WriteAllText(_settingsPath, JsonSerializer.Serialize(Settings, JsonOptions));
            SettingsChanged?.Invoke(this, EventArgs.Empty);
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to save settings: {ex.Message}");
        }
    }

    private static AppSettings CreateDefaultSettings() => new()
    {
        RequiredApplications = new List<RequiredApplication>
        {
            new() { Name = "Discord", ProcessName = "discord",
                    ExecutablePath = @"C:\Users\%USERNAME%\AppData\Local\Discord\Update.exe",
                    Arguments = "--processStart Discord.exe" },
            new() { Name = "Steam", ProcessName = "steam",
                    ExecutablePath = @"C:\Program Files (x86)\Steam\steam.exe" },
            new() { Name = "SimHub", ProcessName = "simhubwpf",
                    ExecutablePath = @"C:\Program Files (x86)\SimHub\SimHubWPF.exe" },
            new() { Name = "Fanatec App", ProcessName = "fanatec",
                    ExecutablePath = @"C:\Program Files\Fanatec\FanatecUI\UI\Fanatec.exe" },
            new() { Name = "SteelSeries GG", ProcessName = "steelseriesgg",
                    ExecutablePath = @"C:\Program Files\SteelSeries\GG\SteelSeriesGG.exe" },
        },
        AudioSettings = new AudioSettings
        {
            OutputDeviceName = "SteelSeries Sonar - Gaming",
            InputDeviceName = "SteelSeries Sonar - Microphone",
            OutputVolume = 70,
            InputVolume = 100,
        },
        PingTargets = new List<PingTarget>
        {
            new() { Name = "Google DNS", Address = "8.8.8.8", MaxPingMs = 20 },
            new() { Name = "Cloudflare DNS", Address = "1.1.1.1", MaxPingMs = 20 },
            new() { Name = "iRacing", Address = "members.iracing.com", MaxPingMs = 130 },
        },
    };
}

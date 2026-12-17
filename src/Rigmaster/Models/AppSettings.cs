namespace Rigmaster.Models;

public class AppSettings
{
    public List<RequiredApplication> RequiredApplications { get; set; } = new();
    public AudioSettings AudioSettings { get; set; } = new();
    public AudioDoctorSettings AudioDoctor { get; set; } = new();
    public ShakerSettings Shakers { get; set; } = new();
    public ProfileSettings Profiles { get; set; } = new();
    public List<RigHardwareItem> RigHardware { get; set; } = new();
    public SystemThresholds SystemThresholds { get; set; } = new();
    public List<PingTarget> PingTargets { get; set; } = new();
    public SimSettings Sims { get; set; } = new();
    public GeneralSettings General { get; set; } = new();
}

/// <summary>Profile-section settings: manufacturer lists and default profiles.</summary>
public class ProfileSettings
{
    public string FfbManufacturers { get; set; } =
        "Fanatec;Simucube;Moza;Asetek;Simagic;Logitech;Thrustmaster;Other";
    public string PedalManufacturers { get; set; } =
        "Fanatec;Heusinkveld;VRS;Simagic;Asetek;Moza;Simtrecs;Logitech;Thrustmaster;Other";
    /// <summary>Fallback profiles when no mapping matches.</summary>
    public Guid DefaultFfbProfileId { get; set; }
    public Guid DefaultBrakeProfileId { get; set; }
}

public class ShakerSettings
{
    /// <summary>Friendly-name fragment of the audio output device driving the bass shakers (SimHub ShakeIt output).</summary>
    public string OutputDeviceName { get; set; } = string.Empty;
    /// <summary>Include a presence check for the shaker output device in the dashboard.</summary>
    public bool CheckPresence { get; set; } = true;
}

/// <summary>
/// A rig hardware item to presence-check: shifter, belt tensioner, motion
/// platform, etc. Detection works via USB hardware id, audio endpoint name
/// or a running process, so any manufacturer can be covered.
/// </summary>
public class RigHardwareItem
{
    public string Name { get; set; } = string.Empty;
    /// <summary>Shifter, Belt tensioner, Motion, Bass shaker, Other.</summary>
    public string Category { get; set; } = "Other";
    /// <summary>"UsbDevice" (PnP id/name fragment), "AudioDevice" (endpoint name fragment) or "Process" (process name).</summary>
    public string DetectionType { get; set; } = "UsbDevice";
    /// <summary>Fragment to match, e.g. "VID_16D0", "SFX-100", "simfeedback".</summary>
    public string Match { get; set; } = string.Empty;
    public bool Enabled { get; set; } = true;
}

public static class RigHardwareCategories
{
    public static readonly string[] All = { "Shifter", "Handbrake", "Belt tensioner", "Motion", "Bass shaker", "Other" };
    public static readonly string[] DetectionTypes = { "UsbDevice", "AudioDevice", "Process" };
}

public class RequiredApplication
{
    public string Name { get; set; } = string.Empty;
    public string ProcessName { get; set; } = string.Empty;
    public string ExecutablePath { get; set; } = string.Empty;
    public string Arguments { get; set; } = string.Empty;
    public bool Enabled { get; set; } = true;
    /// <summary>Optional logged-in detection on top of the running check.</summary>
    public LoginCheck? Login { get; set; }
}

/// <summary>
/// How to verify a companion app is logged in, not just running.
/// Types: "FileExists" (a token/session file exists), "FileContains" (file
/// exists and contains Pattern, e.g. a refreshToken key), "WindowTitle"
/// (a window title of the process contains Pattern).
/// </summary>
public class LoginCheck
{
    public string Type { get; set; } = "FileExists";
    /// <summary>File path for File* types; environment variables are expanded.</summary>
    public string Path { get; set; } = string.Empty;
    /// <summary>Substring for FileContains / WindowTitle.</summary>
    public string Pattern { get; set; } = string.Empty;
}

public class AudioSettings
{
    public string OutputDeviceName { get; set; } = string.Empty;
    public string InputDeviceName { get; set; } = string.Empty;
    public int OutputVolume { get; set; } = 80;
    public int InputVolume { get; set; } = 80;
    public bool EnsureUnmuted { get; set; } = true;
}

public class AudioDoctorSettings
{
    /// <summary>Friendly-name fragment of the headset endpoint (e.g. "Arctis Nova").</summary>
    public string HeadsetDeviceName { get; set; } = "Arctis Nova";
    /// <summary>Friendly-name fragment of the SPDIF/optical fallback endpoint.</summary>
    public string SpdifDeviceName { get; set; } = "SPDIF";
    /// <summary>Expect the SteelSeries Sonar virtual devices to be present and active.</summary>
    public bool ExpectSonar { get; set; } = true;
    /// <summary>USB hardware id prefix of the headset base station (Arctis Nova Pro Wireless).</summary>
    public string HeadsetUsbHardwareId { get; set; } = @"USB\VID_1038&PID_12E5";
    public string SteelSeriesGgLauncherPath { get; set; } = @"C:\Program Files\SteelSeries\GG\SteelSeriesGGEZ.exe";
    /// <summary>Check the wireless headset's battery and warn below this percentage.</summary>
    public bool CheckHeadsetBattery { get; set; } = true;
    public int MinHeadsetBatteryPercent { get; set; } = 40;
    /// <summary>Additional audio vendor software modules (Corsair, Razer, Logitech, …).</summary>
    public List<AudioVendorConfig> Vendors { get; set; } = DefaultVendors();

    public static List<AudioVendorConfig> DefaultVendors() => new()
    {
        new() { Name = "Corsair iCUE", ProcessNames = "iCUE",
                LauncherPath = @"C:\Program Files\Corsair\CORSAIR iCUE 5 Software\iCUE.exe" },
        new() { Name = "Razer Synapse", ProcessNames = "Razer Synapse 3;RzSDKService",
                LauncherPath = @"C:\Program Files (x86)\Razer\Synapse3\WPFUI\Framework\Razer Synapse 3 Host\Razer Synapse 3.exe" },
        new() { Name = "Logitech G HUB", ProcessNames = "lghub;lghub_agent",
                LauncherPath = @"C:\Program Files\LGHUB\lghub.exe" },
    };
}

/// <summary>
/// A pluggable audio vendor software module: which processes should run,
/// how to restart the suite, which endpoint/USB device to expect. SteelSeries
/// has a dedicated module (Sonar API integration); everything else is
/// covered by this data-driven config so new manufacturers need no code.
/// </summary>
public class AudioVendorConfig
{
    public string Name { get; set; } = string.Empty;
    public bool Enabled { get; set; }
    /// <summary>Semicolon-separated process names that should be running.</summary>
    public string ProcessNames { get; set; } = string.Empty;
    /// <summary>Executable used to (re)start the vendor suite.</summary>
    public string LauncherPath { get; set; } = string.Empty;
    /// <summary>Optional: audio endpoint name fragment that should be active.</summary>
    public string DeviceNameFragment { get; set; } = string.Empty;
    /// <summary>Optional: USB hardware id (e.g. USB\VID_1B1C) for presence check + USB reset.</summary>
    public string UsbHardwareId { get; set; } = string.Empty;
}

public class SystemThresholds
{
    public int MaxCpuUsagePercent { get; set; } = 80;
    public int MaxMemoryUsagePercent { get; set; } = 85;
    public int MaxDiskUsagePercent { get; set; } = 90;
    public int ProcessMemoryWarningMB { get; set; } = 2048;
    public int MaxBandwidthMbps { get; set; } = 100;
    public int MaxPingMs { get; set; } = 100;
}

public class PingTarget
{
    public string Name { get; set; } = string.Empty;
    public string Address { get; set; } = string.Empty;
    public bool Enabled { get; set; } = true;
    public int MaxPingMs { get; set; } = 100;
}

public class SimSettings
{
    public bool EnableIRacing { get; set; } = true;
    public bool EnableLmu { get; set; } = true;
    /// <summary>iRacing Documents folder; empty = auto-detect.</summary>
    public string IRacingDocumentsPath { get; set; } = string.Empty;
    /// <summary>LMU install folder; empty = auto-detect via Steam.</summary>
    public string LmuInstallPath { get; set; } = string.Empty;
    public string LmuRestUrl { get; set; } = "http://localhost:6397";
}

public class GeneralSettings
{
    public int CheckIntervalSeconds { get; set; } = 30;
    public bool StartMinimized { get; set; } = false;
    public bool AutoStartWithWindows { get; set; } = false;
    public bool ShowNotifications { get; set; } = true;
    /// <summary>Skip periodic checks while a sim/game is running to save resources.</summary>
    public bool PauseChecksDuringGame { get; set; } = true;
    /// <summary>Semicolon-separated process names that count as "in game".</summary>
    public string GameProcessNames { get; set; } =
        "iRacingSim64DX11;iRacingSim64DX12;Le Mans Ultimate;acs;AC2-Win64-Shipping;accs;rFactor2;AMS2AVX;F1_24;F1_25;RRRE64;eurotrucks2";
}

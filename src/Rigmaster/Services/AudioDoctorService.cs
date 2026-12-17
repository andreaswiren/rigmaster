using System.Diagnostics;
using System.IO;
using NAudio.CoreAudioApi;
using NAudio.Wave;
using NAudio.Wave.SampleProviders;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Diagnoses and repairs the SteelSeries GG / Sonar audio chain that keeps
/// breaking between the Arctis headset and the SPDIF output.
///
/// Recovery ladder (mildest first):
///   1. Re-route Sonar channels to the current physical endpoint ids
///   2. Restart the whole SteelSeries GG process tree
///   3. USB-restart the Arctis base station (re-enumerates the endpoints)
/// </summary>
public class AudioDoctorService
{
    private static readonly string[] GgProcessNames =
    {
        // kill order: backends first, launcher last
        "SteelSeriesSonar", "SteelSeriesEngine", "SteelSeriesPrism",
        "SteelSeriesGGClient", "SteelSeriesGG", "SteelSeriesGGEZ",
    };

    private static readonly string[] SonarRenderEndpoints =
    {
        "SteelSeries Sonar - Gaming", "SteelSeries Sonar - Chat",
        "SteelSeries Sonar - Media", "SteelSeries Sonar - Aux",
    };

    private readonly ConfigurationService _configService;
    private readonly SonarService _sonarService;
    private readonly HeadsetBatteryService _batteryService;

    public AudioDoctorService(ConfigurationService configService, SonarService sonarService, HeadsetBatteryService batteryService)
    {
        _configService = configService;
        _sonarService = sonarService;
        _batteryService = batteryService;
    }

    private AudioDoctorSettings Settings => _configService.Settings.AudioDoctor;

    /// <summary>
    /// SteelSeries module is active only when the environment is actually
    /// there: GG installed (coreProps/launcher) or a SteelSeries USB device
    /// (VID 1038) enumerated — and not disabled in settings.
    /// </summary>
    public bool IsSteelSeriesPresent
    {
        get
        {
            if (!Settings.ExpectSonar)
                return false;
            try
            {
                if (File.Exists(@"C:\ProgramData\SteelSeries\GG\coreProps.json") ||
                    File.Exists(@"C:\ProgramData\SteelSeries\SteelSeries Engine 3\coreProps.json") ||
                    File.Exists(Settings.SteelSeriesGgLauncherPath))
                    return true;
                return UsbDeviceReset.FindInstanceIds(@"USB\VID_1038").Count > 0;
            }
            catch
            {
                return false;
            }
        }
    }

    public async Task<List<CheckResult>> RunChecksAsync()
    {
        var results = new List<CheckResult>();

        if (!IsSteelSeriesPresent)
        {
            // Nothing vendor-specific to check; generic endpoint checks only.
            results.AddRange(CheckWindowsEndpoints());
            return results;
        }

        // 1. GG processes
        var missing = GgProcessNames.Where(p => Process.GetProcessesByName(p).Length == 0).ToList();
        if (missing.Contains("SteelSeriesSonar") || missing.Contains("SteelSeriesEngine"))
        {
            results.Add(CheckResult.Error("SteelSeries GG", CheckCategory.Audio,
                "Sonar backend not running", $"Missing: {string.Join(", ", missing)}",
                () => _ = RestartSteelSeriesGgAsync(), "Restart GG"));
        }
        else
        {
            results.Add(CheckResult.OK("SteelSeries GG", CheckCategory.Audio, "All GG processes running",
                "Sonar, Engine and client are alive"));
        }

        // 2. Sonar API health
        var status = await _sonarService.GetStatusAsync();
        if (!status.Healthy)
        {
            results.Add(CheckResult.Error("Sonar engine", CheckCategory.Audio,
                "Sonar is not healthy", status.Error ?? "Sonar sub-app not ready/running",
                () => _ = RestartSteelSeriesGgAsync(), "Restart GG"));
            results.AddRange(CheckWindowsEndpoints());
            return results; // deeper checks need the API
        }
        results.Add(CheckResult.OK("Sonar engine", CheckCategory.Audio, "Sonar API is healthy", status.SonarBaseUrl ?? ""));

        // 3. Routing table: every channel running and pointing at an active device
        try
        {
            var devices = await _sonarService.GetAudioDevicesAsync();
            var redirections = await _sonarService.GetRedirectionsAsync();
            var activeIds = devices.Where(d => d.State == "active").Select(d => d.Id).ToHashSet();

            var broken = redirections
                .Where(r => !r.IsRunning || (r.DeviceId.Length > 0 && !activeIds.Contains(r.DeviceId)))
                .Select(r => r.Id)
                .ToList();

            if (broken.Count > 0)
            {
                results.Add(CheckResult.Error("Sonar routing", CheckCategory.Audio,
                    $"Broken channels: {string.Join(", ", broken)}",
                    "Channel stopped or routed to a missing device (typical after the headset re-enumerates)",
                    () => _ = FixRoutingAsync(), "Re-route"));
            }
            else
            {
                results.Add(CheckResult.OK("Sonar routing", CheckCategory.Audio,
                    "All channels routed and running", $"{redirections.Count} channels checked"));
            }

            // 4. Physical headset visible to Sonar
            var headset = devices.FirstOrDefault(d =>
                d.DataFlow == "render" && !d.IsVad &&
                d.FriendlyName.Contains(Settings.HeadsetDeviceName, StringComparison.OrdinalIgnoreCase));
            if (headset == null)
            {
                results.Add(CheckResult.Error("Headset", CheckCategory.Audio,
                    $"{Settings.HeadsetDeviceName} not visible to Sonar",
                    "Base station may be wedged — USB reset re-enumerates it",
                    () => _ = ResetHeadsetUsbAsync(), "USB reset"));
            }
            else if (headset.State != "active")
            {
                results.Add(CheckResult.Warning("Headset", CheckCategory.Audio,
                    $"{headset.FriendlyName} is {headset.State}",
                    "Endpoint exists but is not active",
                    () => _ = ResetHeadsetUsbAsync(), "USB reset"));
            }
            else
            {
                results.Add(CheckResult.OK("Headset", CheckCategory.Audio, $"{headset.FriendlyName} active", ""));
            }
        }
        catch (Exception ex)
        {
            results.Add(CheckResult.Error("Sonar routing", CheckCategory.Audio, "Error reading Sonar routing", ex.Message));
        }

        results.AddRange(CheckWindowsEndpoints());

        if (Settings.CheckHeadsetBattery)
            results.Add(await CheckHeadsetBatteryAsync());

        return results;
    }

    /// <summary>
    /// Headset battery via direct HID to the base station — flat batteries
    /// mid-race are exactly the kind of thing Rigmaster exists to prevent.
    /// </summary>
    private async Task<CheckResult> CheckHeadsetBatteryAsync()
    {
        var battery = await _batteryService.ReadAsync();

        if (!battery.Found)
            return CheckResult.Warning("Headset battery", CheckCategory.Audio,
                "Cannot read battery", battery.Error ?? "Base station not found");

        if (battery.HeadsetOffline)
            return CheckResult.Warning("Headset battery", CheckCategory.Audio,
                "Headset is powered off", "Turn the headset on to read its charge");

        if (battery.Percent < 0)
            return CheckResult.Warning("Headset battery", CheckCategory.Audio,
                "Battery level unknown", battery.Error ?? "No reading");

        if (battery.Charging)
            return CheckResult.OK("Headset battery", CheckCategory.Audio,
                $"{battery.Percent}% — charging", "On cable/dock power");

        return battery.Percent >= Settings.MinHeadsetBatteryPercent
            ? CheckResult.OK("Headset battery", CheckCategory.Audio,
                $"{battery.Percent}%", $"Threshold: {Settings.MinHeadsetBatteryPercent}%")
            : CheckResult.Error("Headset battery", CheckCategory.Audio,
                $"Low: {battery.Percent}%",
                $"Below the {Settings.MinHeadsetBatteryPercent}% threshold — swap/charge the battery before the session");
    }

    /// <summary>
    /// Vendor-neutral endpoint checks (headset + SPDIF by configured name)
    /// plus the Sonar virtual devices when the SteelSeries module is active.
    /// </summary>
    private List<CheckResult> CheckWindowsEndpoints()
    {
        var results = new List<CheckResult>();
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            var render = enumerator.EnumerateAudioEndPoints(DataFlow.Render, DeviceState.Active)
                .Select(d => d.FriendlyName).ToList();

            if (!string.IsNullOrEmpty(Settings.HeadsetDeviceName))
            {
                var headset = render.FirstOrDefault(r => r.Contains(Settings.HeadsetDeviceName, StringComparison.OrdinalIgnoreCase));
                results.Add(headset != null
                    ? CheckResult.OK("Headset output", CheckCategory.Audio, $"{headset} active", "")
                    : CheckResult.Error("Headset output", CheckCategory.Audio,
                        $"No active endpoint matching '{Settings.HeadsetDeviceName}'",
                        "Headset endpoint missing — check power/USB, or adjust the name in section settings"));
            }

            if (!string.IsNullOrEmpty(Settings.SpdifDeviceName))
            {
                var spdif = render.FirstOrDefault(r => r.Contains(Settings.SpdifDeviceName, StringComparison.OrdinalIgnoreCase));
                results.Add(spdif != null
                    ? CheckResult.OK("SPDIF output", CheckCategory.Audio, $"{spdif} active", "Fallback output available")
                    : CheckResult.Warning("SPDIF output", CheckCategory.Audio,
                        $"No active endpoint matching '{Settings.SpdifDeviceName}'",
                        "The optical fallback output is not available"));
            }

            if (IsSteelSeriesPresent)
            {
                var missingVad = SonarRenderEndpoints
                    .Where(name => !render.Any(r => r.Contains(name, StringComparison.OrdinalIgnoreCase)))
                    .ToList();

                results.Add(missingVad.Count == 0
                    ? CheckResult.OK("Sonar virtual devices", CheckCategory.Audio,
                        "All Sonar endpoints present in Windows", $"{SonarRenderEndpoints.Length} render endpoints active")
                    : CheckResult.Error("Sonar virtual devices", CheckCategory.Audio,
                        $"Missing: {string.Join(", ", missingVad.Select(m => m.Replace("SteelSeries Sonar - ", "")))}",
                        "Virtual audio devices vanished — restart GG to recreate them",
                        () => _ = RestartSteelSeriesGgAsync(), "Restart GG"));
            }
        }
        catch (Exception ex)
        {
            results.Add(CheckResult.Error("Windows audio endpoints", CheckCategory.Audio, "Enumeration failed", ex.Message));
        }
        return results;
    }

    /// <summary>
    /// Step 1 of the ladder: points every broken Sonar channel back at the
    /// physical headset (mic channel at the headset's capture endpoint).
    /// </summary>
    public async Task<string> FixRoutingAsync()
    {
        try
        {
            var devices = await _sonarService.GetAudioDevicesAsync();
            var redirections = await _sonarService.GetRedirectionsAsync();
            var activeIds = devices.Where(d => d.State == "active").Select(d => d.Id).ToHashSet();

            var headsetRender = devices.FirstOrDefault(d =>
                d.DataFlow == "render" && !d.IsVad && d.State == "active" &&
                d.FriendlyName.Contains(Settings.HeadsetDeviceName, StringComparison.OrdinalIgnoreCase));
            var headsetCapture = devices.FirstOrDefault(d =>
                d.DataFlow == "capture" && !d.IsVad && d.State == "active" &&
                d.FriendlyName.Contains(Settings.HeadsetDeviceName, StringComparison.OrdinalIgnoreCase));

            // Fall back to SPDIF when the headset is gone — that path "usually works".
            headsetRender ??= devices.FirstOrDefault(d =>
                d.DataFlow == "render" && !d.IsVad && d.State == "active" &&
                d.FriendlyName.Contains(Settings.SpdifDeviceName, StringComparison.OrdinalIgnoreCase));

            if (headsetRender == null)
                return "No active physical output found (headset and SPDIF both missing). Try the USB reset.";

            int fixedCount = 0;
            foreach (var redirection in redirections)
            {
                var healthy = redirection.IsRunning && activeIds.Contains(redirection.DeviceId);
                if (healthy) continue;

                var target = redirection.Id == "mic" ? headsetCapture : headsetRender;
                if (target == null) continue;

                if (await _sonarService.SetRedirectionAsync(redirection.Id, target.Id))
                    fixedCount++;
            }
            return fixedCount > 0
                ? $"Re-routed {fixedCount} channel(s) to {headsetRender.FriendlyName}."
                : "No channels needed re-routing.";
        }
        catch (Exception ex)
        {
            return $"Re-routing failed: {ex.Message}";
        }
    }

    /// <summary>
    /// Step 2: kills the entire GG process tree and relaunches it the same way
    /// the autostart registry entry does, then waits for Sonar to come back.
    /// </summary>
    public async Task<string> RestartSteelSeriesGgAsync()
    {
        try
        {
            foreach (var name in GgProcessNames)
            {
                foreach (var process in Process.GetProcessesByName(name))
                {
                    try { process.Kill(entireProcessTree: true); } catch { /* already gone */ }
                }
            }
            await Task.Delay(2000);

            var launcher = Settings.SteelSeriesGgLauncherPath;
            if (!File.Exists(launcher))
                return $"GG launcher not found at {launcher} — fix the path in Settings.";

            Process.Start(new ProcessStartInfo
            {
                FileName = launcher,
                Arguments = "-dataPath=\"C:\\ProgramData\\SteelSeries\\GG\" -dbEnv=production -auto=true",
                UseShellExecute = true,
            });

            // Sonar's web server port changes on every restart.
            _sonarService.InvalidateCache();

            for (int i = 0; i < 30; i++)
            {
                await Task.Delay(2000);
                var status = await _sonarService.GetStatusAsync();
                if (status.Healthy)
                    return "SteelSeries GG restarted — Sonar is healthy again.";
            }
            return "GG restarted but Sonar did not report healthy within 60 s. Try the USB reset next.";
        }
        catch (Exception ex)
        {
            return $"GG restart failed: {ex.Message}";
        }
    }

    /// <summary>
    /// Step 3: restarts the Arctis base station's composite USB device so all
    /// audio/HID functions re-enumerate (elevated pnputil, UAC prompt).
    /// </summary>
    public Task<string> ResetHeadsetUsbAsync() =>
        UsbDeviceReset.RestartDeviceAsync(Settings.HeadsetUsbHardwareId);

    /// <summary>
    /// Plays a short test tone on the endpoint whose name contains
    /// <paramref name="deviceNameFragment"/> so the user can verify the path
    /// end-to-end (Sonar → headset or SPDIF).
    /// </summary>
    public async Task<string> PlayTestToneAsync(string deviceNameFragment)
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            var device = enumerator.EnumerateAudioEndPoints(DataFlow.Render, DeviceState.Active)
                .FirstOrDefault(d => d.FriendlyName.Contains(deviceNameFragment, StringComparison.OrdinalIgnoreCase));
            if (device == null)
                return $"No active output matching '{deviceNameFragment}'.";

            var tone = new SignalGenerator(44100, 2) { Gain = 0.25, Frequency = 440, Type = SignalGeneratorType.Sin }
                .Take(TimeSpan.FromSeconds(1.5));
            using var output = new WasapiOut(device, AudioClientShareMode.Shared, useEventSync: true, latency: 100);
            output.Init(tone);
            output.Play();
            while (output.PlaybackState == PlaybackState.Playing)
                await Task.Delay(100);

            return $"Test tone played on {device.FriendlyName}.";
        }
        catch (Exception ex)
        {
            return $"Test tone failed: {ex.Message}";
        }
    }
}

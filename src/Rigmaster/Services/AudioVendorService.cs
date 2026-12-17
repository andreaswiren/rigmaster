using System.Diagnostics;
using System.IO;
using NAudio.CoreAudioApi;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>A recovery action contributed by a vendor module, rendered as a button.</summary>
public record VendorAction(string Label, Func<Task<string>> Execute);

/// <summary>
/// Data-driven audio vendor modules (Corsair iCUE, Razer Synapse, Logitech
/// G HUB, anything the user configures). Each enabled vendor contributes
/// checks (processes running, endpoint active, USB device healthy) and
/// recovery actions (restart suite, USB reset) — no vendor-specific code
/// needed. SteelSeries keeps its dedicated module with Sonar API integration.
/// </summary>
public class AudioVendorService
{
    private readonly ConfigurationService _configService;

    public AudioVendorService(ConfigurationService configService)
    {
        _configService = configService;
    }

    private IEnumerable<AudioVendorConfig> EnabledVendors =>
        _configService.Settings.AudioDoctor.Vendors.Where(v => v.Enabled && v.Name.Length > 0);

    public List<CheckResult> RunChecks()
    {
        var results = new List<CheckResult>();
        foreach (var vendor in EnabledVendors)
        {
            try
            {
                results.AddRange(CheckVendor(vendor));
            }
            catch (Exception ex)
            {
                results.Add(CheckResult.Error(vendor.Name, CheckCategory.Audio, "Vendor check failed", ex.Message));
            }
        }
        return results;
    }

    public List<VendorAction> GetRecoveryActions()
    {
        var actions = new List<VendorAction>();
        foreach (var vendor in EnabledVendors)
        {
            var captured = vendor;
            actions.Add(new VendorAction($"Restart {captured.Name}", () => RestartVendorAsync(captured)));
            if (!string.IsNullOrWhiteSpace(captured.UsbHardwareId))
                actions.Add(new VendorAction($"USB-reset {captured.Name} device",
                    () => UsbDeviceReset.RestartDeviceAsync(captured.UsbHardwareId)));
        }
        return actions;
    }

    private List<CheckResult> CheckVendor(AudioVendorConfig vendor)
    {
        var results = new List<CheckResult>();

        var processes = SplitProcesses(vendor.ProcessNames);
        if (processes.Count > 0)
        {
            var missing = processes.Where(p => Process.GetProcessesByName(p).Length == 0).ToList();
            results.Add(missing.Count == 0
                ? CheckResult.OK(vendor.Name, CheckCategory.Audio, "Software running",
                    string.Join(", ", processes))
                : CheckResult.Error(vendor.Name, CheckCategory.Audio,
                    $"Not running: {string.Join(", ", missing)}",
                    "Audio routing/EQ from this vendor will be inactive",
                    () => _ = RestartVendorAsync(vendor), "Start"));
        }

        if (!string.IsNullOrWhiteSpace(vendor.DeviceNameFragment))
        {
            results.Add(AudioDevicePresent(vendor.DeviceNameFragment)
                ? CheckResult.OK($"{vendor.Name} device", CheckCategory.Audio,
                    "Endpoint active", vendor.DeviceNameFragment)
                : CheckResult.Error($"{vendor.Name} device", CheckCategory.Audio,
                    "Endpoint missing", $"No active endpoint matching '{vendor.DeviceNameFragment}'"));
        }

        if (!string.IsNullOrWhiteSpace(vendor.UsbHardwareId))
        {
            results.Add(UsbDeviceReset.FindInstanceIds(vendor.UsbHardwareId).Count > 0
                ? CheckResult.OK($"{vendor.Name} USB", CheckCategory.Audio, "Device enumerated", vendor.UsbHardwareId)
                : CheckResult.Warning($"{vendor.Name} USB", CheckCategory.Audio,
                    "USB device not found", vendor.UsbHardwareId));
        }

        return results;
    }

    public async Task<string> RestartVendorAsync(AudioVendorConfig vendor)
    {
        try
        {
            foreach (var name in SplitProcesses(vendor.ProcessNames))
            {
                foreach (var process in Process.GetProcessesByName(name))
                {
                    try { process.Kill(entireProcessTree: true); } catch { /* already gone */ }
                }
            }
            await Task.Delay(1500);

            if (string.IsNullOrWhiteSpace(vendor.LauncherPath))
                return $"{vendor.Name} processes stopped (no launcher path configured to restart it).";
            if (!File.Exists(vendor.LauncherPath))
                return $"Launcher not found at {vendor.LauncherPath} — fix the path in Settings.";

            Process.Start(new ProcessStartInfo { FileName = vendor.LauncherPath, UseShellExecute = true });
            return $"{vendor.Name} restarted.";
        }
        catch (Exception ex)
        {
            return $"Restart of {vendor.Name} failed: {ex.Message}";
        }
    }

    private static List<string> SplitProcesses(string processNames) =>
        processNames.Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Select(p => p.Replace(".exe", "", StringComparison.OrdinalIgnoreCase))
            .ToList();

    private static bool AudioDevicePresent(string nameFragment)
    {
        using var enumerator = new MMDeviceEnumerator();
        foreach (var device in enumerator.EnumerateAudioEndPoints(DataFlow.Render, DeviceState.Active))
        {
            using (device)
            {
                if (device.FriendlyName.Contains(nameFragment, StringComparison.OrdinalIgnoreCase))
                    return true;
            }
        }
        return false;
    }
}

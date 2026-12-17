using System.Diagnostics;
using System.Management;
using NAudio.CoreAudioApi;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Presence checks for rig hardware beyond the wheel base: shifter, handbrake,
/// belt tensioner, motion platform, bass shakers. Each item is detected via
/// USB PnP device, audio endpoint or running process, so any manufacturer works.
/// </summary>
public class RigHardwareService
{
    private readonly ConfigurationService _configService;

    public RigHardwareService(ConfigurationService configService)
    {
        _configService = configService;
    }

    public List<CheckResult> CheckHardware()
    {
        var results = new List<CheckResult>();

        // Bass shaker output device (the one SimHub ShakeIt drives)
        var shakers = _configService.Settings.Shakers;
        if (shakers.CheckPresence && !string.IsNullOrWhiteSpace(shakers.OutputDeviceName))
        {
            results.Add(AudioDevicePresent(shakers.OutputDeviceName)
                ? CheckResult.OK("Bass shakers", CheckCategory.Hardware,
                    "Shaker output device active", shakers.OutputDeviceName)
                : CheckResult.Error("Bass shakers", CheckCategory.Hardware,
                    "Shaker output device missing",
                    $"No active endpoint matching '{shakers.OutputDeviceName}' — SimHub ShakeIt has nothing to play to"));
        }

        foreach (var item in _configService.Settings.RigHardware.Where(h => h.Enabled))
            results.Add(CheckItem(item));

        return results;
    }

    /// <summary>Checks only items of one category — used by the section pages.</summary>
    public List<CheckResult> CheckCategoryItems(string category) =>
        _configService.Settings.RigHardware
            .Where(h => h.Enabled && h.Category.Equals(category, StringComparison.OrdinalIgnoreCase))
            .Select(CheckItem)
            .ToList();

    private CheckResult CheckItem(RigHardwareItem item)
    {
        try
        {
            var (found, detail) = item.DetectionType switch
            {
                "AudioDevice" => (AudioDevicePresent(item.Match), $"audio endpoint '{item.Match}'"),
                "Process" => (Process.GetProcessesByName(item.Match.Replace(".exe", "", StringComparison.OrdinalIgnoreCase)).Length > 0,
                              $"process '{item.Match}'"),
                _ => (UsbDevicePresent(item.Match), $"USB device '{item.Match}'"),
            };

            var name = $"{item.Category}: {item.Name}";
            return found
                ? CheckResult.OK(name, CheckCategory.Hardware, "Detected", detail)
                : CheckResult.Error(name, CheckCategory.Hardware, "Not detected", $"No match for {detail}");
        }
        catch (Exception ex)
        {
            return CheckResult.Error($"{item.Category}: {item.Name}", CheckCategory.Hardware,
                "Error during detection", ex.Message);
        }
    }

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

    /// <summary>Matches PnP entities by hardware id or display name fragment, status OK.</summary>
    private static bool UsbDevicePresent(string fragment)
    {
        var escaped = fragment.Replace(@"\", @"\\").Replace("'", "''");
        using var searcher = new ManagementObjectSearcher(
            "SELECT Name, PNPDeviceID, Status FROM Win32_PnPEntity " +
            $"WHERE (PNPDeviceID LIKE '%{escaped}%' OR Name LIKE '%{escaped}%') AND Status = 'OK'");
        return searcher.Get().Count > 0;
    }
}

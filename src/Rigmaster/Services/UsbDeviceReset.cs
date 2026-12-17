using System.Diagnostics;
using System.Management;

namespace Rigmaster.Services;

/// <summary>
/// Shared USB device restart helper: resolves PnP instance ids from a
/// hardware-id fragment and restarts the composite parent via elevated
/// pnputil (UAC prompt). Used by the SteelSeries module and any configured
/// vendor module.
/// </summary>
public static class UsbDeviceReset
{
    public static async Task<string> RestartDeviceAsync(string hardwareIdFragment)
    {
        try
        {
            var instanceIds = FindInstanceIds(hardwareIdFragment);
            if (instanceIds.Count == 0)
                return $"No USB device matching {hardwareIdFragment} found — check the hardware id or replug the device.";

            // Restart the composite parent (shortest id without an &MI_ function suffix).
            var parent = instanceIds
                .Where(id => !id.Contains("&MI_", StringComparison.OrdinalIgnoreCase))
                .OrderBy(id => id.Length)
                .FirstOrDefault() ?? instanceIds.OrderBy(id => id.Length).First();

            var psi = new ProcessStartInfo
            {
                FileName = "powershell.exe",
                Arguments = $"-NoProfile -Command \"pnputil /restart-device \\\"{parent}\\\"; exit $LASTEXITCODE\"",
                UseShellExecute = true,
                Verb = "runas", // pnputil needs admin
                WindowStyle = ProcessWindowStyle.Hidden,
            };
            using var process = Process.Start(psi);
            if (process == null)
                return "Could not launch elevated pnputil.";
            await process.WaitForExitAsync();

            return process.ExitCode == 0
                ? $"USB device restarted ({parent}). Give Windows a few seconds to re-enumerate."
                : $"pnputil exited with code {process.ExitCode}.";
        }
        catch (System.ComponentModel.Win32Exception)
        {
            return "USB reset cancelled (UAC prompt declined).";
        }
        catch (Exception ex)
        {
            return $"USB reset failed: {ex.Message}";
        }
    }

    public static List<string> FindInstanceIds(string hardwareIdFragment)
    {
        var ids = new List<string>();
        var escaped = hardwareIdFragment.Replace(@"\", @"\\").Replace("'", "''");
        using var searcher = new ManagementObjectSearcher(
            $"SELECT PNPDeviceID FROM Win32_PnPEntity WHERE PNPDeviceID LIKE '{escaped}%'");
        foreach (var obj in searcher.Get())
        {
            if (obj["PNPDeviceID"] is string id)
                ids.Add(id);
        }
        return ids;
    }
}

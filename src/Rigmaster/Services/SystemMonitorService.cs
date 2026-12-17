using System.Diagnostics;
using System.IO;
using System.Management;
using System.Net.NetworkInformation;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>CPU, memory, disk and bandwidth checks against configured thresholds.</summary>
public class SystemMonitorService
{
    private readonly ConfigurationService _configService;
    private readonly PerformanceCounter _cpuCounter;
    private NetworkStats? _previousNetworkStats;
    private DateTime _previousNetworkTime;

    public SystemMonitorService(ConfigurationService configService)
    {
        _configService = configService;
        _cpuCounter = new PerformanceCounter("Processor", "% Processor Time", "_Total");
        _cpuCounter.NextValue(); // first read is always 0
    }

    public List<CheckResult> CheckSystemStatus()
    {
        var thresholds = _configService.Settings.SystemThresholds;
        var results = new List<CheckResult>
        {
            CheckCpuUsage(thresholds),
            CheckMemoryUsage(thresholds),
        };
        results.AddRange(CheckDiskUsage(thresholds));
        results.AddRange(CheckProcessMemoryUsage(thresholds));
        results.Add(CheckNetworkBandwidth(thresholds));
        return results;
    }

    private CheckResult CheckCpuUsage(SystemThresholds thresholds)
    {
        try
        {
            var cpuUsage = (int)_cpuCounter.NextValue();
            return cpuUsage <= thresholds.MaxCpuUsagePercent
                ? CheckResult.OK("CPU usage", CheckCategory.System, $"{cpuUsage}%", $"Threshold: {thresholds.MaxCpuUsagePercent}%")
                : CheckResult.Warning("CPU usage", CheckCategory.System, $"High: {cpuUsage}%",
                    $"Threshold: {thresholds.MaxCpuUsagePercent}%", OpenTaskManager, "Task Manager");
        }
        catch (Exception ex)
        {
            return CheckResult.Error("CPU usage", CheckCategory.System, "Error checking CPU", ex.Message);
        }
    }

    private CheckResult CheckMemoryUsage(SystemThresholds thresholds)
    {
        try
        {
            var (total, available) = GetMemoryInfo();
            if (total == 0)
                return CheckResult.Error("Memory usage", CheckCategory.System, "Could not read memory info", "");

            var usedPercent = (int)((total - available) * 100 / total);
            var detail = $"{available / 1024.0:F1} GB free of {total / 1024.0:F1} GB";
            return usedPercent <= thresholds.MaxMemoryUsagePercent
                ? CheckResult.OK("Memory usage", CheckCategory.System, $"{usedPercent}%", detail)
                : CheckResult.Warning("Memory usage", CheckCategory.System, $"High: {usedPercent}%", detail, OpenTaskManager, "Task Manager");
        }
        catch (Exception ex)
        {
            return CheckResult.Error("Memory usage", CheckCategory.System, "Error checking memory", ex.Message);
        }
    }

    private List<CheckResult> CheckDiskUsage(SystemThresholds thresholds)
    {
        var results = new List<CheckResult>();
        try
        {
            foreach (var drive in DriveInfo.GetDrives().Where(d => d.IsReady && d.DriveType == DriveType.Fixed))
            {
                var usedPercent = (int)((drive.TotalSize - drive.AvailableFreeSpace) * 100 / drive.TotalSize);
                var freeGB = drive.AvailableFreeSpace / (1024 * 1024 * 1024);
                var totalGB = drive.TotalSize / (1024 * 1024 * 1024);
                var name = $"Disk {drive.Name.TrimEnd('\\')}";
                var detail = $"{freeGB} GB free of {totalGB} GB";

                results.Add(usedPercent <= thresholds.MaxDiskUsagePercent
                    ? CheckResult.OK(name, CheckCategory.System, $"{usedPercent}% used", detail)
                    : CheckResult.Warning(name, CheckCategory.System, $"High: {usedPercent}% used", detail,
                        () => OpenDiskCleanup(drive.Name), "Disk Cleanup"));
            }
        }
        catch (Exception ex)
        {
            results.Add(CheckResult.Error("Disk usage", CheckCategory.System, "Error checking disks", ex.Message));
        }
        return results;
    }

    private List<CheckResult> CheckProcessMemoryUsage(SystemThresholds thresholds)
    {
        var results = new List<CheckResult>();
        try
        {
            var heavy = GetHighMemoryProcesses(thresholds.ProcessMemoryWarningMB);
            if (heavy.Count == 0)
            {
                results.Add(CheckResult.OK("Process memory", CheckCategory.System,
                    "No memory hogs", $"Threshold: {thresholds.ProcessMemoryWarningMB} MB"));
            }
            else
            {
                foreach (var proc in heavy.Take(5))
                {
                    results.Add(CheckResult.Warning($"High memory: {proc.ProcessName}", CheckCategory.System,
                        $"{proc.MemoryMB} MB", $"PID {proc.ProcessId}",
                        OpenTaskManager, "Task Manager"));
                }
            }
        }
        catch (Exception ex)
        {
            results.Add(CheckResult.Error("Process memory", CheckCategory.System, "Error checking processes", ex.Message));
        }
        return results;
    }

    private CheckResult CheckNetworkBandwidth(SystemThresholds thresholds)
    {
        try
        {
            var currentStats = GetNetworkStats();
            var now = DateTime.Now;

            if (_previousNetworkStats == null)
            {
                _previousNetworkStats = currentStats;
                _previousNetworkTime = now;
                return CheckResult.OK("Network bandwidth", CheckCategory.System, "Measuring…", "First sample in progress");
            }

            var seconds = Math.Max(1, (now - _previousNetworkTime).TotalSeconds);
            var mbpsSent = (currentStats.BytesSent - _previousNetworkStats.BytesSent) * 8 / (seconds * 1_000_000);
            var mbpsReceived = (currentStats.BytesReceived - _previousNetworkStats.BytesReceived) * 8 / (seconds * 1_000_000);
            _previousNetworkStats = currentStats;
            _previousNetworkTime = now;

            var total = mbpsSent + mbpsReceived;
            var message = $"↓ {mbpsReceived:F1} / ↑ {mbpsSent:F1} Mbps";
            return total <= thresholds.MaxBandwidthMbps
                ? CheckResult.OK("Network bandwidth", CheckCategory.System, message, $"Total: {total:F1} Mbps")
                : CheckResult.Warning("Network bandwidth", CheckCategory.System, $"High: {total:F1} Mbps", message,
                    OpenResourceMonitor, "Resource Monitor");
        }
        catch (Exception ex)
        {
            return CheckResult.Error("Network bandwidth", CheckCategory.System, "Error checking bandwidth", ex.Message);
        }
    }

    private static (long totalMB, long availableMB) GetMemoryInfo()
    {
        using var searcher = new ManagementObjectSearcher(
            "SELECT TotalVisibleMemorySize, FreePhysicalMemory FROM Win32_OperatingSystem");
        foreach (var obj in searcher.Get())
        {
            var total = Convert.ToInt64(obj["TotalVisibleMemorySize"]) / 1024;
            var free = Convert.ToInt64(obj["FreePhysicalMemory"]) / 1024;
            return (total, free);
        }
        return (0, 0);
    }

    private static List<ProcessMemoryInfo> GetHighMemoryProcesses(int thresholdMB)
    {
        var result = new List<ProcessMemoryInfo>();
        foreach (var proc in Process.GetProcesses())
        {
            try
            {
                var memoryMB = proc.WorkingSet64 / (1024 * 1024);
                if (memoryMB >= thresholdMB)
                    result.Add(new ProcessMemoryInfo { ProcessName = proc.ProcessName, ProcessId = proc.Id, MemoryMB = memoryMB });
            }
            catch
            {
                // access denied for some system processes
            }
        }
        return result.OrderByDescending(p => p.MemoryMB).ToList();
    }

    private static NetworkStats GetNetworkStats()
    {
        var stats = new NetworkStats();
        foreach (var ni in NetworkInterface.GetAllNetworkInterfaces()
                     .Where(n => n.OperationalStatus == OperationalStatus.Up &&
                                 n.NetworkInterfaceType != NetworkInterfaceType.Loopback))
        {
            var ipStats = ni.GetIPv4Statistics();
            stats.BytesSent += ipStats.BytesSent;
            stats.BytesReceived += ipStats.BytesReceived;
        }
        return stats;
    }

    private static void OpenTaskManager() => TryStart("taskmgr.exe");
    private static void OpenResourceMonitor() => TryStart("resmon.exe");
    private static void OpenDiskCleanup(string driveName) =>
        TryStart("cleanmgr.exe", $"/d {driveName.TrimEnd('\\', ':')}");

    private static void TryStart(string fileName, string arguments = "")
    {
        try
        {
            Process.Start(new ProcessStartInfo { FileName = fileName, Arguments = arguments, UseShellExecute = true });
        }
        catch (Exception ex)
        {
            Debug.WriteLine($"Failed to start {fileName}: {ex.Message}");
        }
    }
}

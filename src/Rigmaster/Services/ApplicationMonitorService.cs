using System.Diagnostics;
using System.IO;
using System.Net.Http;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>Checks that the configured racing companion apps are running and can start them.</summary>
public class ApplicationMonitorService
{
    private static readonly HttpClient Http = new() { Timeout = TimeSpan.FromSeconds(2) };

    private readonly ConfigurationService _configService;

    public ApplicationMonitorService(ConfigurationService configService)
    {
        _configService = configService;
    }

    public List<CheckResult> CheckApplications() =>
        _configService.Settings.RequiredApplications
            .Where(a => a.Enabled)
            .Select(CheckApplication)
            .ToList();

    public CheckResult CheckApplication(RequiredApplication app)
    {
        try
        {
            if (!IsProcessRunning(app.ProcessName))
            {
                Action? fix = string.IsNullOrEmpty(app.ExecutablePath) ? null : () => StartApplication(app);
                return CheckResult.Error(app.Name, CheckCategory.Application, "Not running",
                    string.IsNullOrEmpty(app.ExecutablePath) ? "No executable path configured" : app.ExecutablePath,
                    fix, "Start");
            }

            if (app.Login != null)
            {
                var (loggedIn, detail) = CheckLogin(app);
                return loggedIn
                    ? CheckResult.OK(app.Name, CheckCategory.Application, "Running, logged in", detail)
                    : CheckResult.Warning(app.Name, CheckCategory.Application, "Running but not logged in",
                        $"{detail} — log in before the session starts");
            }

            return CheckResult.OK(app.Name, CheckCategory.Application, "Running", GetProcessDetails(app.ProcessName));
        }
        catch (Exception ex)
        {
            return CheckResult.Error(app.Name, CheckCategory.Application, $"Error checking {app.Name}", ex.Message);
        }
    }

    private static (bool loggedIn, string detail) CheckLogin(RequiredApplication app)
    {
        var login = app.Login!;
        var path = Environment.ExpandEnvironmentVariables(login.Path);

        switch (login.Type)
        {
            case "FileExists":
                return File.Exists(path)
                    ? (true, $"Session file present: {Path.GetFileName(path)}")
                    : (false, $"Session file missing: {path}");

            case "FileContains":
                if (!File.Exists(path))
                    return (false, $"Session file missing: {path}");
                try
                {
                    var content = File.ReadAllText(path);
                    return content.Contains(login.Pattern, StringComparison.OrdinalIgnoreCase)
                        ? (true, $"'{login.Pattern}' found in {Path.GetFileName(path)}")
                        : (false, $"'{login.Pattern}' not found in {Path.GetFileName(path)}");
                }
                catch (IOException)
                {
                    // file locked by the app — it exists and is in use, treat as logged in
                    return (true, $"Session file in use: {Path.GetFileName(path)}");
                }

            case "HttpOk":
                try
                {
                    using var response = Http.GetAsync(login.Path).GetAwaiter().GetResult();
                    return response.IsSuccessStatusCode
                        ? (true, $"Local API answering at {login.Path}")
                        : (false, $"{login.Path} returned {(int)response.StatusCode}");
                }
                catch (Exception)
                {
                    return (false, $"No response from {login.Path}");
                }

            case "WindowTitle":
                var processName = app.ProcessName.Replace(".exe", "", StringComparison.OrdinalIgnoreCase);
                var titles = Process.GetProcessesByName(processName)
                    .Select(p => p.MainWindowTitle)
                    .Where(t => !string.IsNullOrEmpty(t))
                    .ToList();
                return titles.Any(t => t.Contains(login.Pattern, StringComparison.OrdinalIgnoreCase))
                    ? (true, $"Window title matches '{login.Pattern}'")
                    : (false, $"No window title containing '{login.Pattern}' (titles: {string.Join(" | ", titles.Take(2))})");

            default:
                return (true, "No login check configured");
        }
    }

    public bool IsProcessRunning(string processName)
    {
        processName = processName.Replace(".exe", "", StringComparison.OrdinalIgnoreCase);
        return Process.GetProcessesByName(processName).Length > 0;
    }

    public void StartApplication(RequiredApplication app)
    {
        if (string.IsNullOrEmpty(app.ExecutablePath))
            throw new InvalidOperationException($"No executable path configured for {app.Name}");

        var expandedPath = Environment.ExpandEnvironmentVariables(app.ExecutablePath)
            .Replace("%USERNAME%", Environment.UserName)
            .Trim('"');

        if (!File.Exists(expandedPath))
            throw new FileNotFoundException($"Executable not found: {expandedPath}");

        Process.Start(new ProcessStartInfo
        {
            FileName = expandedPath,
            Arguments = app.Arguments,
            UseShellExecute = true,
            WorkingDirectory = Path.GetDirectoryName(expandedPath),
        });
    }

    public async Task StartAllMissingApplicationsAsync()
    {
        foreach (var app in _configService.Settings.RequiredApplications.Where(a => a.Enabled))
        {
            if (!IsProcessRunning(app.ProcessName) && !string.IsNullOrEmpty(app.ExecutablePath))
            {
                try
                {
                    StartApplication(app);
                    await Task.Delay(2000); // give each app a moment before launching the next
                }
                catch (Exception ex)
                {
                    Debug.WriteLine($"Failed to start {app.Name}: {ex.Message}");
                }
            }
        }
    }

    private static string GetProcessDetails(string processName)
    {
        try
        {
            processName = processName.Replace(".exe", "", StringComparison.OrdinalIgnoreCase);
            var processes = Process.GetProcessesByName(processName);
            if (processes.Length == 0) return "Process not found";
            var process = processes[0];
            return $"PID {process.Id}, {process.WorkingSet64 / (1024 * 1024)} MB";
        }
        catch
        {
            return "Details unavailable";
        }
    }
}

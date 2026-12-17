using System.Diagnostics;

namespace Rigmaster.Services;

/// <summary>
/// Detects whether a sim/game is currently running so periodic checks can be
/// paused — no WMI queries, pings or audio probing while frames matter.
/// </summary>
public class GameDetectionService
{
    private readonly ConfigurationService _configService;

    public GameDetectionService(ConfigurationService configService)
    {
        _configService = configService;
    }

    /// <summary>Name of the first running game process, or null.</summary>
    public string? GetRunningGame()
    {
        if (!_configService.Settings.General.PauseChecksDuringGame)
            return null;

        foreach (var name in _configService.Settings.General.GameProcessNames
                     .Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            var processName = name.Replace(".exe", "", StringComparison.OrdinalIgnoreCase);
            if (Process.GetProcessesByName(processName).Length > 0)
                return processName;
        }
        return null;
    }
}

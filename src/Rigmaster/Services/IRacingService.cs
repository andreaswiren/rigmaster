using System.IO;
using System.IO.MemoryMappedFiles;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.Win32;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// iRacing integration without web credentials:
///  - installed cars enumerated from the iRacing cars folder on disk
///  - the car currently being driven read live from the irsdk shared-memory
///    session-info YAML (works whenever the sim is running).
/// The members-ng Data API needs an OAuth client id (new registrations are
/// currently paused by iRacing), so local sources are the reliable path.
/// </summary>
public class IRacingService
{
    private const string MemMapName = "Local\\IRSDKMemMapFileName";

    private readonly ConfigurationService _configService;

    public IRacingService(ConfigurationService configService)
    {
        _configService = configService;
    }

    public bool IsSimRunning =>
        System.Diagnostics.Process.GetProcessesByName("iRacingSim64DX11").Length > 0 ||
        System.Diagnostics.Process.GetProcessesByName("iRacingSim64DX12").Length > 0;

    /// <summary>Cars downloaded to disk. Folder names are iRacing carPath ids.</summary>
    public List<CarInfo> GetInstalledCars()
    {
        var cars = new List<CarInfo>();
        var carsDir = FindCarsDirectory();
        if (carsDir == null) return cars;

        var current = GetCurrentCar();
        foreach (var dir in Directory.EnumerateDirectories(carsDir))
        {
            var carPath = Path.GetFileName(dir);
            cars.Add(new CarInfo
            {
                Sim = "iRacing",
                Id = carPath,
                Name = PrettifyCarPath(carPath),
                Source = "disk",
                Installed = true,
                IsCurrent = current != null && string.Equals(current.Id, carPath, StringComparison.OrdinalIgnoreCase),
            });
        }

        // The live session knows the real display name — use it where we have it.
        if (current != null)
        {
            var match = cars.FirstOrDefault(c => c.IsCurrent);
            if (match != null)
            {
                match.Name = current.Name;
                match.CarClass = current.CarClass;
            }
        }

        return cars.OrderByDescending(c => c.IsCurrent).ThenBy(c => c.Name).ToList();
    }

    /// <summary>The car the player is in right now, or null when not in a session.</summary>
    public CarInfo? GetCurrentCar()
    {
        try
        {
            var yaml = ReadSessionInfoYaml();
            if (yaml == null) return null;

            var idxMatch = Regex.Match(yaml, @"DriverCarIdx:\s*(\d+)");
            if (!idxMatch.Success) return null;
            var driverCarIdx = idxMatch.Groups[1].Value;

            // Find the player's entry in the Drivers list by CarIdx.
            var driverBlock = Regex.Match(yaml,
                $@"-\s*CarIdx:\s*{driverCarIdx}\b(?<block>(?:\n(?!\s*-\s*CarIdx:).*)*)",
                RegexOptions.Multiline);
            if (!driverBlock.Success) return null;

            var block = driverBlock.Groups["block"].Value;
            string Field(string name)
            {
                var m = Regex.Match(block, $@"{name}:\s*(.+)");
                return m.Success ? m.Groups[1].Value.Trim().Trim('\'', '"') : string.Empty;
            }

            var carPath = Field("CarPath");
            if (carPath.Length == 0) return null;

            return new CarInfo
            {
                Sim = "iRacing",
                Id = carPath,
                Name = Field("CarScreenName"),
                CarClass = Field("CarClassShortName"),
                Source = "live",
                Installed = true,
                IsCurrent = true,
            };
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"irsdk read failed: {ex.Message}");
            return null;
        }
    }

    /// <summary>Tracks downloaded to disk. Folder names are iRacing track ids.</summary>
    public List<TrackInfo> GetInstalledTracks()
    {
        var tracks = new List<TrackInfo>();
        var tracksDir = FindContentDirectory("tracks");
        if (tracksDir != null)
        {
            foreach (var dir in Directory.EnumerateDirectories(tracksDir))
            {
                var trackPath = Path.GetFileName(dir);
                tracks.Add(new TrackInfo
                {
                    Sim = "iRacing",
                    Id = trackPath,
                    Name = PrettifyCarPath(trackPath),
                    Source = "disk",
                    Installed = true,
                });
            }
        }

        var current = GetCurrentTrack();
        if (current != null)
        {
            var match = tracks.FirstOrDefault(t => string.Equals(t.Id, current.Id, StringComparison.OrdinalIgnoreCase));
            if (match != null)
            {
                match.Name = current.Name;
                match.Config = current.Config;
                match.IsCurrent = true;
                match.Source = "live";
            }
            else
            {
                tracks.Add(current);
            }
        }
        return tracks;
    }

    /// <summary>The track currently loaded in the sim, from the session YAML.</summary>
    public TrackInfo? GetCurrentTrack()
    {
        try
        {
            var yaml = ReadSessionInfoYaml();
            if (yaml == null) return null;

            string Field(string name)
            {
                var m = Regex.Match(yaml, $@"^\s*{name}:\s*(.+)$", RegexOptions.Multiline);
                return m.Success ? m.Groups[1].Value.Trim().Trim('\'', '"') : string.Empty;
            }

            var trackId = Field("TrackName"); // directory-style id, e.g. "spa up"
            if (trackId.Length == 0) return null;

            return new TrackInfo
            {
                Sim = "iRacing",
                Id = trackId,
                Name = Field("TrackDisplayName"),
                Config = Field("TrackConfigName"),
                Source = "live",
                Installed = true,
                IsCurrent = true,
            };
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"irsdk track read failed: {ex.Message}");
            return null;
        }
    }

    /// <summary>
    /// Reads the session-info YAML from the irsdk memory-mapped file.
    /// Header layout per irsdk_defines.h: int ver, status, tickRate,
    /// sessionInfoUpdate, sessionInfoLen, sessionInfoOffset, ...
    /// </summary>
    private static string? ReadSessionInfoYaml()
    {
        MemoryMappedFile mmf;
        try
        {
            mmf = MemoryMappedFile.OpenExisting(MemMapName, MemoryMappedFileRights.Read);
        }
        catch (FileNotFoundException)
        {
            return null; // sim not running
        }

        using (mmf)
        using (var accessor = mmf.CreateViewAccessor(0, 0, MemoryMappedFileAccess.Read))
        {
            int status = accessor.ReadInt32(4);
            if (status == 0) return null; // irsdk_stConnected flag not set

            int sessionInfoLen = accessor.ReadInt32(16);
            int sessionInfoOffset = accessor.ReadInt32(20);
            if (sessionInfoLen <= 0 || sessionInfoOffset <= 0) return null;

            var bytes = new byte[sessionInfoLen];
            accessor.ReadArray(sessionInfoOffset, bytes, 0, sessionInfoLen);
            var nul = Array.IndexOf(bytes, (byte)0);
            return Encoding.UTF8.GetString(bytes, 0, nul >= 0 ? nul : bytes.Length);
        }
    }

    private string? FindCarsDirectory() => FindContentDirectory("cars");

    private string? FindContentDirectory(string subfolder)
    {
        var configured = _configService.Settings.Sims.IRacingDocumentsPath;
        var candidates = new List<string>();
        if (!string.IsNullOrEmpty(configured))
        {
            candidates.Add(Path.Combine(configured, subfolder));
            candidates.Add(configured);
        }

        // InstallDir is written by the iRacing updater.
        foreach (var hive in new[] { Registry.CurrentUser, Registry.LocalMachine })
        {
            try
            {
                using var key = hive.OpenSubKey(@"SOFTWARE\iRacing.com\iRacing");
                if (key?.GetValue("InstallDir") is string installDir)
                    candidates.Add(Path.Combine(installDir, subfolder));
            }
            catch
            {
                // registry access denied — fall through to defaults
            }
        }

        candidates.Add($@"C:\Program Files (x86)\iRacing\{subfolder}");
        candidates.Add($@"C:\Program Files\iRacing\{subfolder}");

        return candidates.FirstOrDefault(Directory.Exists);
    }

    private static string PrettifyCarPath(string carPath)
    {
        // carPath ids are lowercase like "ferrari296gt3" or "mclaren720sgt3 evo".
        var name = carPath.Replace('_', ' ');
        return string.Join(' ', name.Split(' ', StringSplitOptions.RemoveEmptyEntries)
            .Select(w => char.ToUpperInvariant(w[0]) + w[1..]));
    }
}

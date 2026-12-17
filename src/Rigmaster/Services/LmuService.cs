using System.IO;
using System.Net.Http;
using System.Text.Json;
using System.Text.RegularExpressions;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Le Mans Ultimate integration:
///  - car list and current selection from the game's local REST API
///    (http://127.0.0.1:6397, available while the game runs, no auth)
///  - installed vehicles from the Steam folder as offline fallback.
/// </summary>
public class LmuService
{
    private const long LmuSteamAppId = 2399420;

    private readonly ConfigurationService _configService;
    private readonly HttpClient _http = new() { Timeout = TimeSpan.FromSeconds(4) };

    public LmuService(ConfigurationService configService)
    {
        _configService = configService;
    }

    public bool IsSimRunning =>
        System.Diagnostics.Process.GetProcessesByName("Le Mans Ultimate").Length > 0 ||
        System.Diagnostics.Process.GetProcessesByName("LMU").Length > 0;

    private string BaseUrl
    {
        get
        {
            var url = _configService.Settings.Sims.LmuRestUrl.TrimEnd('/');
            // localhost can resolve to IPv6 where the LMU server doesn't listen.
            return url.Replace("//localhost", "//127.0.0.1");
        }
    }

    public async Task<List<CarInfo>> GetCarsAsync()
    {
        var cars = await GetCarsFromRestAsync();
        if (cars.Count > 0)
            return cars;
        return GetCarsFromDisk();
    }

    /// <summary>Live car list from the in-game REST server.</summary>
    private async Task<List<CarInfo>> GetCarsFromRestAsync()
    {
        var cars = new List<CarInfo>();
        try
        {
            var json = await _http.GetStringAsync($"{BaseUrl}/rest/race/car");
            using var doc = JsonDocument.Parse(json);

            string currentId = await GetSelectedCarIdAsync();

            foreach (var item in doc.RootElement.EnumerateArray())
            {
                var id = item.TryGetProperty("id", out var idProp) ? idProp.ToString() : "";
                var name = item.TryGetProperty("name", out var n) ? n.GetString() ?? "" : "";
                var carClass = "";
                if (item.TryGetProperty("fullPathTree", out var tree) && tree.ValueKind == JsonValueKind.String)
                {
                    // fullPathTree is like "Hypercar / Ferrari / 499P" — first segment is the class.
                    carClass = (tree.GetString() ?? "").Split('/', StringSplitOptions.TrimEntries).FirstOrDefault() ?? "";
                }

                cars.Add(new CarInfo
                {
                    Sim = "Le Mans Ultimate",
                    Id = id,
                    Name = name,
                    CarClass = carClass,
                    Source = "rest",
                    Installed = true,
                    IsCurrent = id.Length > 0 && id == currentId,
                });
            }
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"LMU REST unavailable: {ex.Message}");
        }
        return cars.OrderByDescending(c => c.IsCurrent).ThenBy(c => c.CarClass).ThenBy(c => c.Name).ToList();
    }

    private async Task<string> GetSelectedCarIdAsync() => await GetSelectionIdAsync("car");

    private async Task<string> GetSelectionIdAsync(string property)
    {
        try
        {
            var json = await _http.GetStringAsync($"{BaseUrl}/rest/race/selection?locale=en-US");
            using var doc = JsonDocument.Parse(json);
            if (doc.RootElement.TryGetProperty(property, out var element) &&
                element.TryGetProperty("id", out var id))
                return id.ToString();
        }
        catch
        {
            // selection endpoint only answers in the menus
        }
        return "";
    }

    /// <summary>
    /// Track list — live from the REST API when LMU runs (the official,
    /// always-current list), otherwise installed locations from disk.
    /// </summary>
    public async Task<List<TrackInfo>> GetTracksAsync()
    {
        var tracks = new List<TrackInfo>();
        try
        {
            var json = await _http.GetStringAsync($"{BaseUrl}/rest/race/track");
            using var doc = JsonDocument.Parse(json);
            var currentId = await GetSelectionIdAsync("track");

            foreach (var item in doc.RootElement.EnumerateArray())
            {
                var id = item.TryGetProperty("id", out var idProp) ? idProp.ToString() : "";
                var name = item.TryGetProperty("name", out var n) ? n.GetString() ?? "" : "";
                if (name.Length == 0) continue;

                tracks.Add(new TrackInfo
                {
                    Sim = "Le Mans Ultimate",
                    Id = id.Length > 0 ? id : TrackCatalogService.Slug(name),
                    Name = name,
                    Source = "rest",
                    Installed = true,
                    IsCurrent = id.Length > 0 && id == currentId,
                });
            }
            if (tracks.Count > 0)
                return tracks;
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"LMU track REST unavailable: {ex.Message}");
        }

        // Offline fallback: location folders on disk.
        var install = FindInstallPath();
        if (install != null)
        {
            var locationsDir = Path.Combine(install, "Installed", "Locations");
            if (Directory.Exists(locationsDir))
            {
                foreach (var dir in Directory.EnumerateDirectories(locationsDir))
                {
                    var name = Path.GetFileName(dir);
                    tracks.Add(new TrackInfo
                    {
                        Sim = "Le Mans Ultimate",
                        Id = name,
                        Name = name.Replace('_', ' '),
                        Source = "disk",
                        Installed = true,
                    });
                }
            }
        }
        return tracks;
    }

    /// <summary>Offline fallback: vehicle folders under Installed\Vehicles.</summary>
    private List<CarInfo> GetCarsFromDisk()
    {
        var cars = new List<CarInfo>();
        var install = FindInstallPath();
        if (install == null) return cars;

        var vehiclesDir = Path.Combine(install, "Installed", "Vehicles");
        if (!Directory.Exists(vehiclesDir)) return cars;

        foreach (var dir in Directory.EnumerateDirectories(vehiclesDir))
        {
            var name = Path.GetFileName(dir);
            cars.Add(new CarInfo
            {
                Sim = "Le Mans Ultimate",
                Id = name,
                Name = name.Replace('_', ' '),
                Source = "disk",
                Installed = true,
            });
        }
        return cars.OrderBy(c => c.Name).ToList();
    }

    private string? FindInstallPath()
    {
        var configured = _configService.Settings.Sims.LmuInstallPath;
        if (!string.IsNullOrEmpty(configured) && Directory.Exists(configured))
            return configured;

        // Walk all Steam library folders for the LMU app manifest.
        var steamRoot = @"C:\Program Files (x86)\Steam";
        var libraryFile = Path.Combine(steamRoot, "steamapps", "libraryfolders.vdf");
        var libraries = new List<string> { steamRoot };
        try
        {
            if (File.Exists(libraryFile))
            {
                foreach (Match m in Regex.Matches(File.ReadAllText(libraryFile), @"""path""\s+""([^""]+)"""))
                    libraries.Add(m.Groups[1].Value.Replace(@"\\", @"\"));
            }
        }
        catch
        {
            // unreadable vdf — fall back to the default library only
        }

        foreach (var lib in libraries.Distinct())
        {
            var manifest = Path.Combine(lib, "steamapps", $"appmanifest_{LmuSteamAppId}.acf");
            if (File.Exists(manifest))
            {
                var path = Path.Combine(lib, "steamapps", "common", "Le Mans Ultimate");
                if (Directory.Exists(path))
                    return path;
            }
        }
        return null;
    }
}

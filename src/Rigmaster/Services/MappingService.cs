using System.IO;
using System.Text.Json;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Persists profile mappings (car/track/weather → FFB + brake profile) and
/// resolves the best mapping for a given situation.
/// </summary>
public class MappingService
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    private readonly string _path = Path.Combine(ConfigurationService.DataDirectory, "mappings.json");

    public List<ProfileMapping> Mappings { get; private set; } = new();

    public MappingService()
    {
        Load();
    }

    public void Load()
    {
        try
        {
            if (File.Exists(_path))
                Mappings = JsonSerializer.Deserialize<List<ProfileMapping>>(File.ReadAllText(_path), JsonOptions) ?? new();
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to load mappings: {ex.Message}");
            Mappings = new();
        }
    }

    public void Save(IEnumerable<ProfileMapping> mappings)
    {
        Mappings = mappings.ToList();
        try
        {
            Directory.CreateDirectory(ConfigurationService.DataDirectory);
            File.WriteAllText(_path, JsonSerializer.Serialize(Mappings, JsonOptions));
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to save mappings: {ex.Message}");
        }
    }

    /// <summary>
    /// Most specific matching mapping wins: car counts more than track,
    /// track more than weather. Empty mapping fields are wildcards.
    /// Returns null when nothing matches (caller falls back to defaults).
    /// </summary>
    public ProfileMapping? Resolve(string sim, string carName, string trackName, string weather)
    {
        ProfileMapping? best = null;
        int bestScore = -1;

        foreach (var mapping in Mappings)
        {
            if (mapping.Sim.Length > 0 && !mapping.Sim.Equals(sim, StringComparison.OrdinalIgnoreCase))
                continue;
            if (mapping.CarName.Length > 0 &&
                !carName.Contains(mapping.CarName, StringComparison.OrdinalIgnoreCase) &&
                !mapping.CarName.Contains(carName, StringComparison.OrdinalIgnoreCase))
                continue;
            if (mapping.TrackName.Length > 0 &&
                !trackName.Contains(mapping.TrackName, StringComparison.OrdinalIgnoreCase) &&
                !mapping.TrackName.Contains(trackName, StringComparison.OrdinalIgnoreCase))
                continue;
            if (mapping.Weather != "Any" && weather.Length > 0 &&
                !mapping.Weather.Equals(weather, StringComparison.OrdinalIgnoreCase))
                continue;

            int score = (mapping.CarName.Length > 0 ? 4 : 0)
                      + (mapping.TrackName.Length > 0 ? 2 : 0)
                      + (mapping.Weather != "Any" ? 1 : 0);
            if (score > bestScore)
            {
                bestScore = score;
                best = mapping;
            }
        }
        return best;
    }
}

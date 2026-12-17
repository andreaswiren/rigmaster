using System.IO;
using System.Text.Json;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Persistent, self-updating track catalog. Seeded once from the bundled
/// rosters (iracing.com capture + LMU base/DLC list), then every refresh
/// merges in what the installations and live sessions report:
///   - LMU's REST API delivers the official current list whenever the game runs
///   - iRacing's tracks folder reflects installed content
///   - the live session adds whatever is currently driven
/// Seed entries are superseded by real data when names match, so the list
/// stays current without manual maintenance.
/// </summary>
public class TrackCatalogService
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    private readonly string _path = Path.Combine(ConfigurationService.DataDirectory, "track-catalog.json");
    private List<TrackInfo> _catalog = new();

    public TrackCatalogService()
    {
        Load();
    }

    private void Load()
    {
        try
        {
            if (File.Exists(_path))
                _catalog = JsonSerializer.Deserialize<List<TrackInfo>>(File.ReadAllText(_path), JsonOptions) ?? new();
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to load track catalog: {ex.Message}");
            _catalog = new();
        }

        SeedIfEmpty("iRacing", TrackSeed.IRacing);
        SeedIfEmpty("Le Mans Ultimate", TrackSeed.LeMansUltimate);
    }

    private void SeedIfEmpty(string sim, IEnumerable<string> names)
    {
        if (_catalog.Any(t => t.Sim == sim))
            return;
        foreach (var name in names)
            _catalog.Add(new TrackInfo { Sim = sim, Id = Slug(name), Name = name, Source = "seed" });
        Save();
    }

    /// <summary>
    /// Merges freshly discovered tracks into the catalog. Matches by id, then
    /// by normalized name (so real data replaces seed entries); new tracks are
    /// added — this is how the catalog keeps itself up to date.
    /// </summary>
    public void Merge(string sim, IEnumerable<TrackInfo> found)
    {
        bool changed = false;
        foreach (var track in found)
        {
            var existing = _catalog.FirstOrDefault(t => t.Sim == sim && t.Id == track.Id)
                ?? _catalog.FirstOrDefault(t => t.Sim == sim && Normalize(t.Name) == Normalize(track.Name));

            if (existing == null)
            {
                _catalog.Add(track);
                changed = true;
                continue;
            }

            // Real sources upgrade seed entries (correct id/name from the sim).
            if (existing.Source == "seed" && track.Source != "seed")
            {
                existing.Id = track.Id;
                existing.Name = track.Name;
                existing.Source = track.Source;
            }
            if (track.Installed && !existing.Installed) { existing.Installed = true; changed = true; }
            if (track.Config.Length > 0) existing.Config = track.Config;
            existing.LastSeenUtc = DateTime.UtcNow;
            changed = true;
        }

        // Current flag is exclusive per sim.
        var currentId = found.FirstOrDefault(t => t.IsCurrent)?.Id;
        foreach (var track in _catalog.Where(t => t.Sim == sim))
            track.IsCurrent = currentId != null && track.Id == currentId;

        if (changed)
            Save();
    }

    public List<TrackInfo> GetTracks(string sim) =>
        _catalog.Where(t => t.Sim == sim)
            .OrderByDescending(t => t.IsCurrent)
            .ThenByDescending(t => t.Installed)
            .ThenBy(t => t.Name)
            .ToList();

    private void Save()
    {
        try
        {
            Directory.CreateDirectory(ConfigurationService.DataDirectory);
            File.WriteAllText(_path, JsonSerializer.Serialize(_catalog, JsonOptions));
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to save track catalog: {ex.Message}");
        }
    }

    internal static string Slug(string name) => Normalize(name);

    private static string Normalize(string name) =>
        new(name.ToLowerInvariant().Where(char.IsLetterOrDigit).ToArray());
}

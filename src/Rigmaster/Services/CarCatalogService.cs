using System.IO;
using System.Text.Json;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Persistent, self-updating car catalog — same design as the track catalog.
/// Seeded once from the bundled official rosters, then every refresh merges
/// what the installations and live sessions report: LMU's REST API delivers
/// the authoritative list while the game runs, iRacing's cars folder marks
/// installed content, and the live session adds whatever is being driven.
/// </summary>
public class CarCatalogService
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    private readonly string _path = Path.Combine(ConfigurationService.DataDirectory, "car-catalog.json");
    private List<CarInfo> _catalog = new();

    public CarCatalogService()
    {
        Load();
    }

    private void Load()
    {
        try
        {
            if (File.Exists(_path))
                _catalog = JsonSerializer.Deserialize<List<CarInfo>>(File.ReadAllText(_path), JsonOptions) ?? new();
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to load car catalog: {ex.Message}");
            _catalog = new();
        }

        if (!_catalog.Any(c => c.Sim == "iRacing"))
        {
            foreach (var name in CarSeed.IRacing)
                _catalog.Add(new CarInfo { Sim = "iRacing", Id = Slug(name), Name = name, Source = "seed" });
            Save();
        }
        if (!_catalog.Any(c => c.Sim == "Le Mans Ultimate"))
        {
            foreach (var entry in CarSeed.LeMansUltimate)
            {
                var parts = entry.Split('|', 2);
                _catalog.Add(new CarInfo
                {
                    Sim = "Le Mans Ultimate",
                    Id = Slug(parts[1]),
                    Name = parts[1],
                    CarClass = parts[0],
                    Source = "seed",
                });
            }
            Save();
        }
    }

    /// <summary>
    /// Merges freshly discovered cars: match by id, then normalized name (so
    /// real sim data replaces seed entries); new cars are added.
    /// </summary>
    public void Merge(string sim, IEnumerable<CarInfo> found)
    {
        bool changed = false;
        var foundList = found.ToList();
        foreach (var car in foundList)
        {
            var existing = _catalog.FirstOrDefault(c => c.Sim == sim && c.Id == car.Id)
                ?? _catalog.FirstOrDefault(c => c.Sim == sim && Normalize(c.Name) == Normalize(car.Name));

            if (existing == null)
            {
                _catalog.Add(car);
                changed = true;
                continue;
            }

            if (existing.Source == "seed" && car.Source != "seed")
            {
                existing.Id = car.Id;
                existing.Name = car.Name;
                existing.Source = car.Source;
            }
            if (car.Installed && !existing.Installed) { existing.Installed = true; changed = true; }
            if (car.CarClass.Length > 0) existing.CarClass = car.CarClass;
            existing.LastSeenUtc = DateTime.UtcNow;
            changed = true;
        }

        var currentId = foundList.FirstOrDefault(c => c.IsCurrent)?.Id;
        foreach (var car in _catalog.Where(c => c.Sim == sim))
            car.IsCurrent = currentId != null && car.Id == currentId;

        if (changed)
            Save();
    }

    public List<CarInfo> GetCars(string sim) =>
        _catalog.Where(c => c.Sim == sim)
            .OrderByDescending(c => c.IsCurrent)
            .ThenByDescending(c => c.Installed)
            .ThenBy(c => c.CarClass)
            .ThenBy(c => c.Name)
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
            System.Diagnostics.Debug.WriteLine($"Failed to save car catalog: {ex.Message}");
        }
    }

    private static string Slug(string name) => Normalize(name);

    private static string Normalize(string name) =>
        new(name.ToLowerInvariant().Where(char.IsLetterOrDigit).ToArray());
}

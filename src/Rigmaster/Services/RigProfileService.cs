using System.IO;
using System.Text.Json;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>Persists rig hardware profiles (shifter/belt/motion) in rig-profiles.json.</summary>
public class RigProfileService
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    private readonly string _path = Path.Combine(ConfigurationService.DataDirectory, "rig-profiles.json");

    public List<RigProfile> Profiles { get; private set; } = new();

    public RigProfileService()
    {
        Load();
    }

    public void Load()
    {
        try
        {
            if (File.Exists(_path))
                Profiles = JsonSerializer.Deserialize<List<RigProfile>>(File.ReadAllText(_path), JsonOptions) ?? new();
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to load rig profiles: {ex.Message}");
            Profiles = new();
        }
    }

    public List<RigProfile> GetByCategory(string category) =>
        Profiles.Where(p => p.Category.Equals(category, StringComparison.OrdinalIgnoreCase))
            .OrderBy(p => p.Name)
            .ToList();

    public void Upsert(RigProfile profile)
    {
        profile.ModifiedUtc = DateTime.UtcNow;
        var index = Profiles.FindIndex(p => p.Id == profile.Id);
        if (index >= 0) Profiles[index] = profile;
        else Profiles.Add(profile);
        Save();
    }

    public void Delete(Guid id)
    {
        Profiles.RemoveAll(p => p.Id == id);
        Save();
    }

    private void Save()
    {
        try
        {
            Directory.CreateDirectory(ConfigurationService.DataDirectory);
            File.WriteAllText(_path, JsonSerializer.Serialize(Profiles, JsonOptions));
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to save rig profiles: {ex.Message}");
        }
    }
}

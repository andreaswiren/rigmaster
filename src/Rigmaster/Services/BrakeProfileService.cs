using System.IO;
using System.Text.Json;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>Persists brake profiles as JSON under %APPDATA%\Rigmaster\brake-profiles.json.</summary>
public class BrakeProfileService
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    private readonly string _path = Path.Combine(ConfigurationService.DataDirectory, "brake-profiles.json");

    public List<BrakeProfile> Profiles { get; private set; } = new();

    public BrakeProfileService()
    {
        Load();
    }

    public void Load()
    {
        try
        {
            if (File.Exists(_path))
            {
                Profiles = JsonSerializer.Deserialize<List<BrakeProfile>>(File.ReadAllText(_path), JsonOptions) ?? new();
            }
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to load brake profiles: {ex.Message}");
            Profiles = new();
        }
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(ConfigurationService.DataDirectory);
            File.WriteAllText(_path, JsonSerializer.Serialize(Profiles, JsonOptions));
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to save brake profiles: {ex.Message}");
        }
    }

    public void Upsert(BrakeProfile profile)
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
}

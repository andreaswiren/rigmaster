using System.IO;
using System.Text.Json;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Persists FFB profiles as JSON under %APPDATA%\Rigmaster\profiles.json.
/// </summary>
public class ProfileService
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    private readonly string _path = Path.Combine(ConfigurationService.DataDirectory, "profiles.json");

    public List<FfbProfile> Profiles { get; private set; } = new();

    public ProfileService()
    {
        Load();
    }

    public void Load()
    {
        try
        {
            if (File.Exists(_path))
            {
                Profiles = JsonSerializer.Deserialize<List<FfbProfile>>(File.ReadAllText(_path), JsonOptions) ?? new();
            }
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Failed to load profiles: {ex.Message}");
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
            System.Diagnostics.Debug.WriteLine($"Failed to save profiles: {ex.Message}");
        }
    }

    public void Upsert(FfbProfile profile)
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

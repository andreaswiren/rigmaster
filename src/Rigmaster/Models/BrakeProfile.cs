using System.Text.Json.Serialization;

namespace Rigmaster.Models;

/// <summary>
/// A brake/pedal setup profile. Pedals are frequently a different
/// manufacturer than the wheel base, so brake profiles live separately from
/// FFB profiles. Fanatec-connected pedals get BRF/BLI read from the base via
/// the SDK; other manufacturers are stored as reference settings.
/// </summary>
public class BrakeProfile
{
    public Guid Id { get; set; } = Guid.NewGuid();
    public string Name { get; set; } = "New brake profile";
    public string Manufacturer { get; set; } = "Fanatec";
    /// <summary>Pedal set model, e.g. "ClubSport Pedals V3", "Heusinkveld Sprint".</summary>
    public string PedalsModel { get; set; } = string.Empty;

    // Fanatec-specific (read/written through the SDK tuning block)
    /// <summary>BRF - load-cell pressure for 100% brake, 0-100.</summary>
    public int BrakeForce { get; set; } = 50;
    /// <summary>BLI - vibration warning point, 0-100, 101 = OFF.</summary>
    public int BrakeLevelIndicator { get; set; } = 101;

    // Generic, manufacturer-neutral values (entered in the vendor's own software)
    /// <summary>Pedal force at 100% brake in kg (load-cell rigs).</summary>
    public double MaxForceKg { get; set; } = 40;
    public int DeadzoneLowPct { get; set; }
    public int DeadzoneHighPct { get; set; }
    /// <summary>Curve/gamma description, e.g. "Linear", "Gamma 1.4", "S-curve".</summary>
    public string Curve { get; set; } = "Linear";
    public string Notes { get; set; } = string.Empty;
    public DateTime ModifiedUtc { get; set; } = DateTime.UtcNow;

    public bool IsFanatec => Manufacturer.Equals("Fanatec", StringComparison.OrdinalIgnoreCase);

    /// <summary>Display-only: set from settings when listing (not persisted here).</summary>
    [JsonIgnore]
    public bool IsDefault { get; set; }

    public BrakeProfile Clone() => (BrakeProfile)MemberwiseClone();
}

public static class Manufacturers
{
    public static readonly string[] Ffb =
    {
        "Fanatec", "Simucube", "Moza", "Asetek", "Simagic", "Logitech", "Thrustmaster", "Other",
    };

    public static readonly string[] Pedals =
    {
        "Fanatec", "Heusinkveld", "VRS", "Simagic", "Asetek", "Moza", "Simtrecs", "Logitech", "Thrustmaster", "Other",
    };
}

namespace Rigmaster.Models;

/// <summary>
/// A reference profile for rig hardware without a writable SDK (shifter,
/// belt tensioner, motion platform): documents the device and the settings
/// dialed into its vendor software, so a mapping can declare the complete
/// rig setup per car/track/weather.
/// </summary>
public class RigProfile
{
    public Guid Id { get; set; } = Guid.NewGuid();
    /// <summary>Shifter, Belt tensioner or Motion.</summary>
    public string Category { get; set; } = "Shifter";
    public string Name { get; set; } = "New profile";
    /// <summary>Device/model, e.g. "Heusinkveld MagShift", "SFX-100".</summary>
    public string Device { get; set; } = string.Empty;
    /// <summary>The settings as configured in the vendor software, freeform.</summary>
    public string Settings { get; set; } = string.Empty;
    public DateTime ModifiedUtc { get; set; } = DateTime.UtcNow;
}

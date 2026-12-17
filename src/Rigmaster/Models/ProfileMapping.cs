namespace Rigmaster.Models;

/// <summary>
/// Maps an FFB profile and a brake profile to a car / track / weather
/// combination. Empty fields act as wildcards, so a mapping can be as broad
/// ("this car anywhere") or as specific ("this car, at Spa, in the wet") as
/// needed. The most specific matching mapping wins; unmatched lookups fall
/// back to the default profiles.
/// </summary>
public class ProfileMapping
{
    public Guid Id { get; set; } = Guid.NewGuid();
    /// <summary>"iRacing", "Le Mans Ultimate" or "" = any sim.</summary>
    public string Sim { get; set; } = string.Empty;
    /// <summary>Car name fragment; empty = any car.</summary>
    public string CarName { get; set; } = string.Empty;
    /// <summary>Track name fragment; empty = any track.</summary>
    public string TrackName { get; set; } = string.Empty;
    /// <summary>Any / Dry / Damp / Wet / Night.</summary>
    public string Weather { get; set; } = "Any";
    public Guid FfbProfileId { get; set; }
    public Guid BrakeProfileId { get; set; }
    public Guid ShifterProfileId { get; set; }
    public Guid BeltProfileId { get; set; }
    public Guid MotionProfileId { get; set; }
}

public static class WeatherConditions
{
    public static readonly string[] All = { "Any", "Dry", "Damp", "Wet", "Night" };
}

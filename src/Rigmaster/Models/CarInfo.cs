namespace Rigmaster.Models;

public class CarInfo
{
    /// <summary>"iRacing" or "Le Mans Ultimate".</summary>
    public string Sim { get; set; } = string.Empty;
    /// <summary>Stable sim-specific identifier (iRacing carPath, LMU vehicle file) or a name slug.</summary>
    public string Id { get; set; } = string.Empty;
    public string Name { get; set; } = string.Empty;
    public string CarClass { get; set; } = string.Empty;
    /// <summary>Where this entry came from: seed | disk | rest | live.</summary>
    public string Source { get; set; } = "seed";
    /// <summary>True when found in the local installation or live session.</summary>
    public bool Installed { get; set; }
    /// <summary>True if this is the car currently on track / in the garage.</summary>
    public bool IsCurrent { get; set; }
    public DateTime LastSeenUtc { get; set; } = DateTime.UtcNow;
}

public class TrackInfo
{
    /// <summary>"iRacing" or "Le Mans Ultimate".</summary>
    public string Sim { get; set; } = string.Empty;
    /// <summary>Stable id: sim-specific where known, otherwise a name slug.</summary>
    public string Id { get; set; } = string.Empty;
    public string Name { get; set; } = string.Empty;
    /// <summary>Layout/config name when known (e.g. "Grand Prix").</summary>
    public string Config { get; set; } = string.Empty;
    /// <summary>Where this entry came from: seed | disk | rest | live.</summary>
    public string Source { get; set; } = "seed";
    /// <summary>True when found in the local installation or live session.</summary>
    public bool Installed { get; set; }
    /// <summary>True if this is the track currently loaded / selected.</summary>
    public bool IsCurrent { get; set; }
    public DateTime LastSeenUtc { get; set; } = DateTime.UtcNow;
}

public class WheelbaseInfo
{
    public bool Connected { get; set; }
    public string Name { get; set; } = string.Empty;
    public string BaseModel { get; set; } = string.Empty;
    public string SteeringWheel { get; set; } = string.Empty;
    /// <summary>Pedals connected through the wheel base, if any.</summary>
    public string Pedals { get; set; } = string.Empty;
    public string Firmware { get; set; } = string.Empty;
    public double MaxTorqueNm { get; set; }
    public bool FullForceSupported { get; set; }
    public bool AutoSetupAvailable { get; set; }
    public bool AutoSetupActive { get; set; }
}

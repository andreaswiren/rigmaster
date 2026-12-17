using System.Text.Json.Serialization;

namespace Rigmaster.Models;

/// <summary>
/// Raw Fanatec Tuning Menu (Automatic Setup) parameters as exposed by the SDK.
/// Value ranges follow FanatecSdkPublicTuningMenu.h.
/// </summary>
public class TuningSetup
{
    /// <summary>Steering angle in degrees. 0 = AUTO (let the game decide).</summary>
    public int SenDegrees { get; set; } = 0;
    /// <summary>Overall FFB strength, 0-100 %.</summary>
    public int Ff { get; set; } = 50;
    /// <summary>FFB scale: 0 = Linear, 1 = Peak (DD bases only).</summary>
    public int Ffs { get; set; } = 0;
    /// <summary>Natural Damper 0-100.</summary>
    public int Ndp { get; set; } = 25;
    /// <summary>Natural Friction 0-100.</summary>
    public int Nfr { get; set; } = 0;
    /// <summary>Natural Inertia 0-100.</summary>
    public int Nin { get; set; } = 0;
    /// <summary>FFB Interpolation filter 0-20. Higher = smoother, more latency.</summary>
    public int Int { get; set; } = 6;
    /// <summary>Force Effect Intensity 0-100. Sharpness of game effects (kerbs, bumps).</summary>
    public int Fei { get; set; } = 80;
    /// <summary>Force effect strength 0-120 (100 = neutral).</summary>
    public int For { get; set; } = 100;
    /// <summary>Spring effect strength 0-120 (100 = neutral).</summary>
    public int Spr { get; set; } = 100;
    /// <summary>Damper effect strength 0-120 (100 = neutral).</summary>
    public int Dpr { get; set; } = 100;
    /// <summary>Wheel vibration/shock strength 0-100.</summary>
    public int Sho { get; set; } = 100;
    /// <summary>Brake level indicator 0-100, 101 = OFF.</summary>
    public int Bli { get; set; } = 101;
    /// <summary>Brake force (load-cell sensitivity) 0-100.</summary>
    public int Brf { get; set; } = 50;
    /// <summary>FullForce strength 0-100 (ClubSport DD / Podium DD2 only).</summary>
    public int Ful { get; set; } = 0;

    public TuningSetup Clone() => (TuningSetup)MemberwiseClone();
}

/// <summary>
/// A named, reusable FFB setup tuned at a specific wheel-base torque.
/// Profiles carry no car/track binding — that lives in the Mapping section.
/// Torque-portable: applying one on a stronger or weaker base rescales FF so
/// the absolute Nm at the rim stays the same.
/// </summary>
public class FfbProfile
{
    public Guid Id { get; set; } = Guid.NewGuid();
    public string Name { get; set; } = "New profile";
    /// <summary>
    /// Wheel-base manufacturer. Only Fanatec profiles can be pushed to the
    /// hardware (via the Fanatec SDK); other manufacturers are stored as
    /// reference setups to dial in via the vendor's own software.
    /// </summary>
    public string Manufacturer { get; set; } = "Fanatec";
    /// <summary>Max torque (Nm) of the base this profile was authored on.</summary>
    public double DesignTorqueNm { get; set; } = 8.0;
    public TuningSetup Tuning { get; set; } = new();
    public string Notes { get; set; } = string.Empty;
    public DateTime ModifiedUtc { get; set; } = DateTime.UtcNow;

    public bool IsFanatec => Manufacturer.Equals("Fanatec", StringComparison.OrdinalIgnoreCase);

    /// <summary>Display-only: set from settings when listing (not persisted here).</summary>
    [JsonIgnore]
    public bool IsDefault { get; set; }

    /// <summary>Absolute wheel torque this profile targets: design torque x FF%.</summary>
    public double TargetTorqueNm => DesignTorqueNm * Tuning.Ff / 100.0;

    /// <summary>
    /// FF% required on a base with <paramref name="baseTorqueNm"/> max torque to
    /// reproduce this profile's absolute target torque (4-25 Nm bases).
    /// </summary>
    public int ScaledFfFor(double baseTorqueNm)
    {
        if (baseTorqueNm <= 0) return Tuning.Ff;
        return Math.Clamp((int)Math.Round(TargetTorqueNm / baseTorqueNm * 100.0), 1, 100);
    }

    // --- Measurable bump-behaviour indices (0-100) -------------------------
    // These make profiles comparable: the same car on different bases should
    // produce similar index values when properly scaled.

    /// <summary>
    /// How sharply bumps and kerbs come through. Driven by Force Effect
    /// Intensity, attenuated by the interpolation filter.
    /// </summary>
    public int BumpSharpness => Math.Clamp(
        (int)Math.Round(Tuning.Fei * (1.0 - Tuning.Int / 20.0 * 0.5)), 0, 100);

    /// <summary>
    /// How much the base itself swallows bump energy (natural damper +
    /// friction). High values calm a bumpy car but mask detail.
    /// </summary>
    public int BumpAbsorption => Math.Clamp(
        (int)Math.Round(Tuning.Ndp * 0.7 + Tuning.Nfr * 0.3), 0, 100);

    /// <summary>
    /// Steering heft / resistance to fast direction changes from natural
    /// inertia and friction. High values reduce oscillation over bumps.
    /// </summary>
    public int SteeringWeight => Math.Clamp(
        (int)Math.Round(Tuning.Nin * 0.6 + Tuning.Nfr * 0.4), 0, 100);

    public FfbProfile Clone()
    {
        var clone = (FfbProfile)MemberwiseClone();
        clone.Tuning = Tuning.Clone();
        return clone;
    }
}

/// <summary>
/// Built-in bump-management presets. Values adapt to the connected base's
/// torque class so a 4 Nm CSL DD and a 25 Nm Podium DD2 end up with the same
/// felt behaviour.
/// </summary>
public static class BumpPresets
{
    public record Preset(string Name, string Description, Func<double, TuningSetup> Build);

    /// <summary>Torque-aware preset list. <c>nm</c> = max torque of connected base.</summary>
    public static IReadOnlyList<Preset> All { get; } = new List<Preset>
    {
        new("Balanced",
            "Even mix of detail and comfort. Good starting point for GT cars.",
            nm => new TuningSetup
            {
                Ff = FfForTarget(nm, targetNm: Math.Min(nm * 0.55, 8.0)),
                Fei = 80, Int = 6,
                Ndp = NdpForTorque(nm, 25), Nfr = nm >= 15 ? 10 : 0, Nin = nm >= 15 ? 5 : 0,
            }),
        new("Kerb tamer",
            "Softens violent kerb strikes and bumpy street circuits. Saves your wrists on high-torque bases.",
            nm => new TuningSetup
            {
                Ff = FfForTarget(nm, targetNm: Math.Min(nm * 0.50, 7.0)),
                Fei = 50, Int = 10,
                Ndp = NdpForTorque(nm, 40), Nfr = nm >= 15 ? 15 : 5, Nin = nm >= 15 ? 15 : 5,
            }),
        new("Max detail",
            "Every slat of the kerb, raw and sharp. Best on rigid rigs and strong hands.",
            nm => new TuningSetup
            {
                Ff = FfForTarget(nm, targetNm: Math.Min(nm * 0.60, 9.0)),
                Fei = 100, Int = 2,
                Ndp = NdpForTorque(nm, 10), Nfr = 0, Nin = 0,
            }),
        new("Smooth cruiser",
            "Heavily filtered, fatigue-free feel for endurance stints.",
            nm => new TuningSetup
            {
                Ff = FfForTarget(nm, targetNm: Math.Min(nm * 0.45, 6.0)),
                Fei = 40, Int = 14,
                Ndp = NdpForTorque(nm, 50), Nfr = 20, Nin = nm >= 15 ? 20 : 10,
            }),
    };

    private static int FfForTarget(double baseNm, double targetNm) =>
        baseNm <= 0 ? 50 : Math.Clamp((int)Math.Round(targetNm / baseNm * 100.0), 1, 100);

    // Stronger motors need more natural damping for the same felt stability.
    private static int NdpForTorque(double nm, int baseline) =>
        Math.Clamp((int)Math.Round(baseline * (0.6 + 0.4 * Math.Min(nm, 25) / 12.0)), 0, 100);
}

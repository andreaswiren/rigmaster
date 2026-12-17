using Rigmaster.Interop;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Talks to the Fanatec wheel base through the native SDK bridge: device
/// identification and reading/writing the Automatic Setup tuning menu.
/// </summary>
public class FanatecService
{
    // Offsets inside the 64-byte FS_WHEEL_TUNING_MENU_DATA block.
    private const int OffSen = 1, OffFf = 2, OffSho = 3, OffBli = 4, OffFfs = 5,
        OffFor = 8, OffSpr = 9, OffDpr = 10, OffNdp = 11, OffNfr = 12, OffBrf = 13,
        OffFei = 15, OffInt = 18, OffNin = 19, OffFul = 20;

    private const byte SenAuto = 253; // SEN byte is degrees/10; >=253 means AUTO on DD bases

    private readonly object _lock = new();
    private bool _nativeAvailable = true;

    public bool IsConnected
    {
        get
        {
            try { return _nativeAvailable && FanatecInterop.Fsb_IsConnected() == 1; }
            catch (DllNotFoundException) { _nativeAvailable = false; return false; }
        }
    }

    /// <summary>Scans for a wheel base and returns its identity, or Connected=false.</summary>
    public WheelbaseInfo Refresh()
    {
        lock (_lock)
        {
            var info = new WheelbaseInfo();
            try
            {
                if (FanatecInterop.Fsb_Connect() != FanatecInterop.FsErrorSuccess)
                    return info;

                if (FanatecInterop.Fsb_GetDeviceInfo(out var native) != FanatecInterop.FsErrorSuccess)
                    return info;

                info.Connected = true;
                info.Name = native.Name;
                info.BaseModel = BaseTypeName(native.BaseType);
                info.SteeringWheel = SteeringWheelName(native.SteeringWheelType);
                info.Pedals = PedalsTypeName(native.PedalsType);
                info.Firmware = $"{native.FirmwareMajor}.{native.FirmwareMinor}.{native.FirmwarePatch}.{native.FirmwareRevision}";
                info.MaxTorqueNm = Math.Round(native.MaxTorqueNm, 1);
                info.FullForceSupported = native.FullForceSupported != 0;
                info.AutoSetupAvailable = FanatecInterop.Fsb_IsAutoSetupAvailable() == 1;
                info.AutoSetupActive = FanatecInterop.Fsb_IsAutoSetupActive() == 1;
            }
            catch (DllNotFoundException)
            {
                _nativeAvailable = false;
            }
            catch (Exception ex)
            {
                System.Diagnostics.Debug.WriteLine($"Fanatec refresh failed: {ex.Message}");
            }
            return info;
        }
    }

    /// <summary>Reads the current Automatic Setup values from the base.</summary>
    public TuningSetup? ReadTuning()
    {
        lock (_lock)
        {
            var raw = new byte[64];
            if (!IsConnected || FanatecInterop.Fsb_TuningGet(raw) != FanatecInterop.FsErrorSuccess)
                return null;

            return new TuningSetup
            {
                SenDegrees = raw[OffSen] >= SenAuto ? 0 : raw[OffSen] * 10,
                Ff = raw[OffFf],
                Sho = raw[OffSho],
                Bli = raw[OffBli],
                Ffs = raw[OffFfs],
                For = raw[OffFor],
                Spr = raw[OffSpr],
                Dpr = raw[OffDpr],
                Ndp = raw[OffNdp],
                Nfr = raw[OffNfr],
                Brf = raw[OffBrf],
                Fei = raw[OffFei],
                Int = raw[OffInt],
                Nin = raw[OffNin],
                Ful = raw[OffFul],
            };
        }
    }

    /// <summary>
    /// Writes a tuning setup to the base's Automatic Setup slot. Reads the
    /// current block first so reserved/unmanaged fields are preserved.
    /// Returns an error string, or null on success.
    /// </summary>
    public string? ApplyTuning(TuningSetup t)
    {
        lock (_lock)
        {
            if (!IsConnected && FanatecInterop.Fsb_Connect() != FanatecInterop.FsErrorSuccess)
                return "No Fanatec wheel base found.";

            var raw = new byte[64];
            int rc = FanatecInterop.Fsb_TuningGet(raw);
            if (rc != FanatecInterop.FsErrorSuccess)
                return $"Could not read tuning menu (error {rc}).";

            raw[OffSen] = t.SenDegrees <= 0 ? SenAuto : (byte)Math.Clamp(t.SenDegrees / 10, 9, 252);
            raw[OffFf] = (byte)Math.Clamp(t.Ff, 0, 100);
            raw[OffSho] = (byte)Math.Clamp(t.Sho, 0, 100);
            raw[OffFfs] = (byte)Math.Clamp(t.Ffs, 0, 1);
            raw[OffFor] = (byte)Math.Clamp(t.For, 0, 120);
            raw[OffSpr] = (byte)Math.Clamp(t.Spr, 0, 120);
            raw[OffDpr] = (byte)Math.Clamp(t.Dpr, 0, 120);
            raw[OffNdp] = (byte)Math.Clamp(t.Ndp, 0, 100);
            raw[OffNfr] = (byte)Math.Clamp(t.Nfr, 0, 100);
            // BRF/BLI intentionally untouched here — brake settings are applied
            // separately via ApplyBrakeSettings so FFB and brake profiles can
            // come from different sources.
            raw[OffFei] = (byte)Math.Clamp(t.Fei, 0, 100);
            raw[OffInt] = (byte)Math.Clamp(t.Int, 0, 20);
            raw[OffNin] = (byte)Math.Clamp(t.Nin, 0, 100);
            raw[OffFul] = (byte)Math.Clamp(t.Ful, 0, 100);

            rc = FanatecInterop.Fsb_TuningSet(raw);
            return rc == FanatecInterop.FsErrorSuccess ? null : $"Tuning write failed (error {rc}).";
        }
    }

    /// <summary>
    /// Writes only the brake-related bytes (BRF, BLI) of the tuning block.
    /// Note: the SDK marks these as not controllable via Auto Setup, so the
    /// write may be ignored by firmware — callers should tell the user to
    /// verify on the wheel display.
    /// </summary>
    public string? ApplyBrakeSettings(int brakeForce, int brakeLevelIndicator)
    {
        lock (_lock)
        {
            if (!IsConnected && FanatecInterop.Fsb_Connect() != FanatecInterop.FsErrorSuccess)
                return "No Fanatec wheel base found.";

            var raw = new byte[64];
            int rc = FanatecInterop.Fsb_TuningGet(raw);
            if (rc != FanatecInterop.FsErrorSuccess)
                return $"Could not read tuning menu (error {rc}).";

            raw[OffBrf] = (byte)Math.Clamp(brakeForce, 0, 100);
            raw[OffBli] = (byte)Math.Clamp(brakeLevelIndicator, 0, 101);

            rc = FanatecInterop.Fsb_TuningSet(raw);
            return rc == FanatecInterop.FsErrorSuccess ? null : $"Brake write failed (error {rc}).";
        }
    }

    /// <summary>Resets the Automatic Setup slot to factory defaults.</summary>
    public string? ResetToDefaults()
    {
        lock (_lock)
        {
            if (!IsConnected && FanatecInterop.Fsb_Connect() != FanatecInterop.FsErrorSuccess)
                return "No Fanatec wheel base found.";
            int rc = FanatecInterop.Fsb_TuningSetDefaults();
            return rc == FanatecInterop.FsErrorSuccess ? null : $"Reset failed (error {rc}).";
        }
    }

    public void Disconnect()
    {
        lock (_lock)
        {
            try { FanatecInterop.Fsb_Disconnect(); } catch { /* native lib missing */ }
        }
    }

    private static string BaseTypeName(int baseType) => baseType switch
    {
        1 => "ClubSport Wheel Base V2",
        2 => "ClubSport Wheel Base V2.5",
        3 => "CSL Elite 1.0",
        4 => "CSL Elite 1.1",
        5 => "CSL Elite PS4",
        6 => "Podium DD1",
        7 => "Podium DD1 PS4",
        8 => "Podium DD2",
        9 => "Gran Turismo DD Pro",
        10 => "CSL DD",
        11 => "ClubSport DD",
        12 => "ClubSport DD+",
        _ => "Unknown base",
    };

    private static string PedalsTypeName(int pedalsType) => pedalsType switch
    {
        2 => "Analog pedals",
        3 => "ClubSport Pedals V3",
        4 => "CSL Elite Pedals LC",
        5 => "CSL Pedals LCK",
        6 => "CSL Elite Pedals",
        7 => "CSL Elite Pedals V2",
        _ => pedalsType > 1 ? "Unknown pedals" : "None",
    };

    private static string SteeringWheelName(int swType) => swType switch
    {
        2 => "ClubSport BMW M3 GT2",
        3 => "ClubSport Formula",
        4 => "ClubSport Porsche 918 RSR",
        5 => "ClubSport Universal Hub",
        6 => "ClubSport Universal Hub Xbox",
        7 => "CSL Elite P1 Xbox",
        8 => "CSL Elite P1 PS4",
        9 => "CSL Elite McLaren GT3",
        10 => "ClubSport Formula V2",
        11 => "CSL Elite McLaren GT3 V2",
        12 => "Podium Hub",
        13 => "GT DD Pro Wheel",
        14 => "CSL Universal Hub",
        15 => "CSL Elite WRC",
        16 => "ClubSport BMW V2",
        17 => "ClubSport RS",
        18 => "ClubSport Universal Hub V2",
        19 => "ClubSport F1 Esports V2",
        20 => "Podium BMW M4 GT3",
        21 => "Podium Bentley GT3",
        22 => "GT SW X",
        23 => "PVGT",
        _ => swType > 0 ? "Unknown wheel" : "None",
    };
}

using System.Runtime.InteropServices;
using NAudio.CoreAudioApi;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>
/// Windows Core Audio checks and fixes: device selection, volume, mute.
/// Can switch the default endpoint via the (undocumented but stable)
/// IPolicyConfig COM interface.
/// </summary>
public class AudioService
{
    private readonly ConfigurationService _configService;

    public AudioService(ConfigurationService configService)
    {
        _configService = configService;
    }

    public List<CheckResult> CheckAudioSettings()
    {
        var results = new List<CheckResult>();
        var settings = _configService.Settings.AudioSettings;

        results.Add(CheckDevice(settings.OutputDeviceName, DataFlow.Render, "Output device"));
        results.Add(CheckDevice(settings.InputDeviceName, DataFlow.Capture, "Microphone"));
        results.Add(CheckVolume(DataFlow.Render, settings.OutputVolume, "Output volume"));
        results.Add(CheckVolume(DataFlow.Capture, settings.InputVolume, "Microphone volume"));
        if (settings.EnsureUnmuted)
            results.Add(CheckMuteStatus());

        return results;
    }

    public List<string> GetDevices(DataFlow flow)
    {
        var devices = new List<string>();
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            foreach (var device in enumerator.EnumerateAudioEndPoints(flow, DeviceState.Active))
                devices.Add(device.FriendlyName);
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Error enumerating audio devices: {ex.Message}");
        }
        return devices;
    }

    public string GetDefaultDevice(DataFlow flow)
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            var role = flow == DataFlow.Render ? Role.Multimedia : Role.Communications;
            return enumerator.GetDefaultAudioEndpoint(flow, role).FriendlyName;
        }
        catch
        {
            return "Unknown";
        }
    }

    private CheckResult CheckDevice(string expectedName, DataFlow flow, string checkName)
    {
        try
        {
            var current = GetDefaultDevice(flow);
            if (string.IsNullOrEmpty(expectedName))
                return CheckResult.OK(checkName, CheckCategory.Audio, "No preferred device configured", $"Current: {current}");

            if (current.Contains(expectedName, StringComparison.OrdinalIgnoreCase))
                return CheckResult.OK(checkName, CheckCategory.Audio, "Correct device selected", $"Using: {current}");

            return CheckResult.Warning(checkName, CheckCategory.Audio,
                "Wrong device selected",
                $"Current: {current} — expected: {expectedName}",
                () => SetDefaultDevice(expectedName, flow), "Switch");
        }
        catch (Exception ex)
        {
            return CheckResult.Error(checkName, CheckCategory.Audio, $"Error checking {checkName.ToLower()}", ex.Message);
        }
    }

    private CheckResult CheckVolume(DataFlow flow, int target, string checkName)
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            var role = flow == DataFlow.Render ? Role.Multimedia : Role.Communications;
            using var device = enumerator.GetDefaultAudioEndpoint(flow, role);
            var current = (int)(device.AudioEndpointVolume.MasterVolumeLevelScalar * 100);

            if (Math.Abs(current - target) <= 5)
                return CheckResult.OK(checkName, CheckCategory.Audio, $"{checkName} is {current}%", $"Target: {target}%");

            return CheckResult.Warning(checkName, CheckCategory.Audio,
                $"{checkName} is {current}%", $"Target: {target}%",
                () => SetVolume(flow, target), "Set volume");
        }
        catch (Exception ex)
        {
            return CheckResult.Error(checkName, CheckCategory.Audio, $"Error checking {checkName.ToLower()}", ex.Message);
        }
    }

    private CheckResult CheckMuteStatus()
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            using var output = enumerator.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            using var input = enumerator.GetDefaultAudioEndpoint(DataFlow.Capture, Role.Communications);

            var muted = new List<string>();
            if (output.AudioEndpointVolume.Mute) muted.Add("Output");
            if (input.AudioEndpointVolume.Mute) muted.Add("Microphone");

            if (muted.Count == 0)
                return CheckResult.OK("Mute status", CheckCategory.Audio, "Nothing is muted", "Output and microphone are live");

            return CheckResult.Warning("Mute status", CheckCategory.Audio,
                $"{string.Join(" and ", muted)} muted", "Audio will be silent in the session",
                UnmuteAll, "Unmute");
        }
        catch (Exception ex)
        {
            return CheckResult.Error("Mute status", CheckCategory.Audio, "Error checking mute status", ex.Message);
        }
    }

    public void SetVolume(DataFlow flow, int volume)
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            var role = flow == DataFlow.Render ? Role.Multimedia : Role.Communications;
            using var device = enumerator.GetDefaultAudioEndpoint(flow, role);
            device.AudioEndpointVolume.MasterVolumeLevelScalar = volume / 100f;
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Error setting volume: {ex.Message}");
        }
    }

    public void UnmuteAll()
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            using var output = enumerator.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            using var input = enumerator.GetDefaultAudioEndpoint(DataFlow.Capture, Role.Communications);
            output.AudioEndpointVolume.Mute = false;
            input.AudioEndpointVolume.Mute = false;
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Error unmuting: {ex.Message}");
        }
    }

    /// <summary>Sets the default endpoint (all roles) whose friendly name contains <paramref name="nameFragment"/>.</summary>
    public bool SetDefaultDevice(string nameFragment, DataFlow flow)
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            foreach (var device in enumerator.EnumerateAudioEndPoints(flow, DeviceState.Active))
            {
                if (!device.FriendlyName.Contains(nameFragment, StringComparison.OrdinalIgnoreCase))
                    continue;

                var policy = (IPolicyConfig)new PolicyConfigClient();
                policy.SetDefaultEndpoint(device.ID, ERole.Console);
                policy.SetDefaultEndpoint(device.ID, ERole.Multimedia);
                policy.SetDefaultEndpoint(device.ID, ERole.Communications);
                return true;
            }
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Error setting default device: {ex.Message}");
        }
        return false;
    }

    #region IPolicyConfig COM interop

    private enum ERole { Console = 0, Multimedia = 1, Communications = 2 }

    [ComImport, Guid("870AF99C-171D-4F9E-AF0D-E63DF40C2BC9")]
    private class PolicyConfigClient { }

    [Guid("F8679F50-850A-41CF-9C72-430F290290C8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IPolicyConfig
    {
        void Unused1(); void Unused2(); void Unused3(); void Unused4(); void Unused5();
        void Unused6(); void Unused7(); void Unused8(); void Unused9(); void Unused10();
        [PreserveSig]
        int SetDefaultEndpoint([MarshalAs(UnmanagedType.LPWStr)] string deviceId, ERole role);
        void Unused11();
    }

    #endregion
}

using HidSharp;

namespace Rigmaster.Services;

public class HeadsetBattery
{
    public bool Found { get; set; }
    public int Percent { get; set; } = -1;
    public bool Charging { get; set; }
    public bool HeadsetOffline { get; set; }
    public string? Error { get; set; }
}

/// <summary>
/// Reads the battery level of a SteelSeries Arctis Nova Pro Wireless headset
/// directly over HID — SteelSeries GG has no local API for it.
///
/// Protocol (from the open-source HeadsetControl project): on USB interface 4
/// of the base station (VID 0x1038, PID 0x12E0/0x12E5), write a 31-byte
/// output report {0x06, 0xB0}; the response echoes 0x06 0xB0, carries the
/// headset charge in byte 6 (0-8 = 0-100%) and power status in byte 15
/// (0x01 offline, 0x02 cable charging, 0x08 online).
/// </summary>
public class HeadsetBatteryService
{
    private const int VendorId = 0x1038;
    private static readonly int[] ProductIds = { 0x12E0, 0x12E5 }; // Nova Pro Wireless / Wireless X base stations
    private const byte ReportId = 0x06;
    private const byte StatusRequest = 0xB0;
    private const int RequestLength = 31;

    public Task<HeadsetBattery> ReadAsync() => Task.Run(Read);

    private static HeadsetBattery Read()
    {
        var result = new HeadsetBattery();
        try
        {
            var device = DeviceList.Local.GetHidDevices(VendorId)
                .FirstOrDefault(d => ProductIds.Contains(d.ProductID) &&
                                     d.DevicePath.Contains("mi_04", StringComparison.OrdinalIgnoreCase));
            if (device == null)
            {
                result.Error = "Base station HID interface not found (is the headset base station plugged in?).";
                return result;
            }
            result.Found = true;

            using var stream = device.Open();
            stream.ReadTimeout = 1500;
            stream.WriteTimeout = 1500;

            // GG polls the same interface, so a foreign response can slip in —
            // retry a few times and match on the packet id.
            for (int attempt = 0; attempt < 3; attempt++)
            {
                var request = new byte[Math.Max(RequestLength, device.GetMaxOutputReportLength())];
                request[0] = ReportId;
                request[1] = StatusRequest;
                stream.Write(request, 0, RequestLength);

                var response = new byte[device.GetMaxInputReportLength()];
                int read = stream.Read(response, 0, response.Length);
                if (read >= 16 && response[0] == ReportId && response[1] == StatusRequest)
                {
                    result.Percent = Math.Clamp(response[6] * 100 / 8, 0, 100);
                    result.Charging = response[15] == 0x02;
                    result.HeadsetOffline = response[15] == 0x01;
                    return result;
                }
            }
            result.Error = "No valid status response (SteelSeries GG may be holding the interface — retry).";
        }
        catch (TimeoutException)
        {
            result.Error = "HID read timed out.";
        }
        catch (Exception ex)
        {
            result.Error = ex.Message;
        }
        return result;
    }
}

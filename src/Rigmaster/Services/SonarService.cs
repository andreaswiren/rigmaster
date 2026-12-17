using System.IO;
using System.Net.Http;
using System.Text.Json;

namespace Rigmaster.Services;

public class SonarStatus
{
    public bool GgInstalled { get; set; }
    public bool ApiReachable { get; set; }
    public bool SonarEnabled { get; set; }
    public bool SonarReady { get; set; }
    public bool SonarRunning { get; set; }
    public string? SonarBaseUrl { get; set; }
    public string? Error { get; set; }
    public bool Healthy => ApiReachable && SonarEnabled && SonarReady && SonarRunning && SonarBaseUrl != null;
}

public class SonarAudioDevice
{
    public string Id { get; set; } = string.Empty;
    public string FriendlyName { get; set; } = string.Empty;
    public string DataFlow { get; set; } = string.Empty;   // "render" / "capture"
    public string State { get; set; } = string.Empty;      // "active" etc.
    public bool IsVad { get; set; }                        // true = Sonar virtual device
}

public class SonarRedirection
{
    public string Id { get; set; } = string.Empty;         // game / chat / media / aux / mic
    public string DeviceId { get; set; } = string.Empty;
    public bool IsRunning { get; set; }
}

/// <summary>
/// Client for the local SteelSeries GG / Sonar HTTP API (reverse-engineered,
/// no official SDK exists). Discovery chain: coreProps.json →
/// https://127.0.0.1:6327/subApps → Sonar's per-session web server.
/// </summary>
public class SonarService
{
    private static readonly string[] CorePropsCandidates =
    {
        @"C:\ProgramData\SteelSeries\GG\coreProps.json",
        @"C:\ProgramData\SteelSeries\SteelSeries Engine 3\coreProps.json",
    };

    private readonly HttpClient _http;
    private string? _sonarBaseUrl;

    public SonarService()
    {
        // The GG server on port 6327 uses a self-signed per-session certificate.
        var handler = new HttpClientHandler
        {
            ServerCertificateCustomValidationCallback = HttpClientHandler.DangerousAcceptAnyServerCertificateValidator,
        };
        _http = new HttpClient(handler) { Timeout = TimeSpan.FromSeconds(5) };
    }

    public async Task<SonarStatus> GetStatusAsync()
    {
        var status = new SonarStatus();
        try
        {
            var coreProps = CorePropsCandidates.FirstOrDefault(File.Exists);
            if (coreProps == null)
            {
                status.Error = "SteelSeries GG does not appear to be installed (coreProps.json not found).";
                return status;
            }
            status.GgInstalled = true;

            using var doc = JsonDocument.Parse(await File.ReadAllTextAsync(coreProps));
            if (!doc.RootElement.TryGetProperty("ggEncryptedAddress", out var addr))
            {
                status.Error = "coreProps.json has no ggEncryptedAddress — GG may not be running.";
                return status;
            }

            var subAppsUrl = $"https://{addr.GetString()}/subApps";
            using var response = await _http.GetAsync(subAppsUrl);
            response.EnsureSuccessStatusCode();
            status.ApiReachable = true;

            using var subApps = JsonDocument.Parse(await response.Content.ReadAsStringAsync());
            var sonar = subApps.RootElement.GetProperty("subApps").GetProperty("sonar");
            status.SonarEnabled = sonar.TryGetProperty("isEnabled", out var e) && e.GetBoolean();
            status.SonarReady = sonar.TryGetProperty("isReady", out var r) && r.GetBoolean();
            status.SonarRunning = sonar.TryGetProperty("isRunning", out var ru) && ru.GetBoolean();

            var webServer = sonar.GetProperty("metadata").GetProperty("webServerAddress").GetString();
            if (!string.IsNullOrEmpty(webServer))
            {
                status.SonarBaseUrl = webServer;
                _sonarBaseUrl = webServer;
            }
        }
        catch (Exception ex)
        {
            status.Error = ex.Message;
        }
        return status;
    }

    private async Task<string?> GetBaseUrlAsync()
    {
        if (_sonarBaseUrl == null)
            await GetStatusAsync();
        return _sonarBaseUrl;
    }

    public async Task<List<SonarAudioDevice>> GetAudioDevicesAsync()
    {
        var devices = new List<SonarAudioDevice>();
        var baseUrl = await GetBaseUrlAsync();
        if (baseUrl == null) return devices;

        using var doc = JsonDocument.Parse(await _http.GetStringAsync($"{baseUrl}/audioDevices"));
        foreach (var item in doc.RootElement.EnumerateArray())
        {
            devices.Add(new SonarAudioDevice
            {
                Id = item.TryGetProperty("id", out var id) ? id.GetString() ?? "" : "",
                FriendlyName = item.TryGetProperty("friendlyName", out var n) ? n.GetString() ?? "" : "",
                DataFlow = item.TryGetProperty("dataFlow", out var f) ? f.GetString() ?? "" : "",
                State = item.TryGetProperty("state", out var s) ? s.GetString() ?? "" : "",
                IsVad = item.TryGetProperty("isVad", out var v) && v.GetBoolean(),
            });
        }
        return devices;
    }

    public async Task<List<SonarRedirection>> GetRedirectionsAsync()
    {
        var redirections = new List<SonarRedirection>();
        var baseUrl = await GetBaseUrlAsync();
        if (baseUrl == null) return redirections;

        using var doc = JsonDocument.Parse(await _http.GetStringAsync($"{baseUrl}/classicRedirections"));
        foreach (var item in doc.RootElement.EnumerateArray())
        {
            redirections.Add(new SonarRedirection
            {
                Id = item.TryGetProperty("id", out var id) ? id.GetString() ?? "" : "",
                DeviceId = item.TryGetProperty("deviceId", out var d) ? d.GetString() ?? "" : "",
                IsRunning = item.TryGetProperty("isRunning", out var r) && r.GetBoolean(),
            });
        }
        return redirections;
    }

    /// <summary>Routes a Sonar channel (game/chat/media/aux/mic) to a physical endpoint.</summary>
    public async Task<bool> SetRedirectionAsync(string channel, string deviceId)
    {
        var baseUrl = await GetBaseUrlAsync();
        if (baseUrl == null) return false;

        using var response = await _http.PutAsync(
            $"{baseUrl}/classicRedirections/{channel}/deviceId/{Uri.EscapeDataString(deviceId)}",
            content: null);
        return response.IsSuccessStatusCode;
    }

    /// <summary>Forgets the cached Sonar URL (it changes every GG restart).</summary>
    public void InvalidateCache() => _sonarBaseUrl = null;
}

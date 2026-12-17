using System.Net.NetworkInformation;
using Rigmaster.Models;

namespace Rigmaster.Services;

/// <summary>Internet connectivity and latency checks against configured ping targets.</summary>
public class NetworkService
{
    private readonly ConfigurationService _configService;

    public NetworkService(ConfigurationService configService)
    {
        _configService = configService;
    }

    public async Task<List<CheckResult>> CheckNetworkAsync()
    {
        var results = new List<CheckResult>();

        var connectivity = await CheckInternetConnectivityAsync();
        results.Add(connectivity);
        if (connectivity.Status != CheckStatus.OK)
            return results;

        var targets = _configService.Settings.PingTargets.Where(t => t.Enabled).ToList();
        var pings = await Task.WhenAll(targets.Select(t => PingTargetAsync(t)));
        results.AddRange(pings);
        return results;
    }

    private async Task<CheckResult> CheckInternetConnectivityAsync()
    {
        try
        {
            var result = await PingAsync("8.8.8.8", 5000);
            return result.Success
                ? CheckResult.OK("Internet connection", CheckCategory.Network, "Online", $"Ping: {result.RoundtripMs} ms")
                : CheckResult.Error("Internet connection", CheckCategory.Network, "No internet connection",
                    result.Error ?? "Check your network adapter");
        }
        catch (Exception ex)
        {
            return CheckResult.Error("Internet connection", CheckCategory.Network, "Error checking connection", ex.Message);
        }
    }

    private async Task<CheckResult> PingTargetAsync(PingTarget target)
    {
        try
        {
            var result = await PingAsync(target.Address, 5000);
            if (!result.Success)
                return CheckResult.Error($"Ping: {target.Name}", CheckCategory.Network,
                    $"Failed to reach {target.Name}", result.Error ?? target.Address);

            return result.RoundtripMs <= target.MaxPingMs
                ? CheckResult.OK($"Ping: {target.Name}", CheckCategory.Network, $"{result.RoundtripMs} ms", target.Address)
                : CheckResult.Warning($"Ping: {target.Name}", CheckCategory.Network,
                    $"High ping: {result.RoundtripMs} ms", $"Threshold: {target.MaxPingMs} ms — {target.Address}");
        }
        catch (Exception ex)
        {
            return CheckResult.Error($"Ping: {target.Name}", CheckCategory.Network, $"Error pinging {target.Name}", ex.Message);
        }
    }

    public async Task<PingResult> PingAsync(string address, int timeout = 5000)
    {
        var result = new PingResult { Address = address, Target = address };
        try
        {
            using var ping = new Ping();
            var reply = await ping.SendPingAsync(address, timeout);
            result.Success = reply.Status == IPStatus.Success;
            result.RoundtripMs = reply.RoundtripTime;
            if (!result.Success)
                result.Error = reply.Status.ToString();
        }
        catch (PingException ex)
        {
            result.Success = false;
            result.Error = ex.InnerException?.Message ?? ex.Message;
        }
        catch (Exception ex)
        {
            result.Success = false;
            result.Error = ex.Message;
        }
        return result;
    }
}

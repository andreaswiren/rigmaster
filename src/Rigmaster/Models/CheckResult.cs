namespace Rigmaster.Models;

public enum CheckStatus
{
    OK,
    Warning,
    Error,
    Unknown
}

public enum CheckCategory
{
    Application,
    Audio,
    System,
    Network,
    Hardware
}

public class CheckResult
{
    public string Name { get; set; } = string.Empty;
    public CheckCategory Category { get; set; }
    public CheckStatus Status { get; set; }
    public string Message { get; set; } = string.Empty;
    public string Details { get; set; } = string.Empty;
    public string FixLabel { get; set; } = "Fix";
    public bool CanFix => FixAction != null;
    public Action? FixAction { get; set; }

    public static CheckResult OK(string name, CheckCategory category, string message, string details = "") =>
        new() { Name = name, Category = category, Status = CheckStatus.OK, Message = message, Details = details };

    public static CheckResult Warning(string name, CheckCategory category, string message, string details = "", Action? fixAction = null, string fixLabel = "Fix") =>
        new() { Name = name, Category = category, Status = CheckStatus.Warning, Message = message, Details = details, FixAction = fixAction, FixLabel = fixLabel };

    public static CheckResult Error(string name, CheckCategory category, string message, string details = "", Action? fixAction = null, string fixLabel = "Fix") =>
        new() { Name = name, Category = category, Status = CheckStatus.Error, Message = message, Details = details, FixAction = fixAction, FixLabel = fixLabel };
}

public class SystemStatus
{
    public List<CheckResult> Results { get; set; } = new();
    public DateTime LastChecked { get; set; } = DateTime.Now;

    public bool AllOK => Results.All(r => r.Status == CheckStatus.OK);
    public bool HasWarnings => Results.Any(r => r.Status == CheckStatus.Warning);
    public bool HasErrors => Results.Any(r => r.Status == CheckStatus.Error);

    public int OKCount => Results.Count(r => r.Status == CheckStatus.OK);
    public int WarningCount => Results.Count(r => r.Status == CheckStatus.Warning);
    public int ErrorCount => Results.Count(r => r.Status == CheckStatus.Error);

    public IEnumerable<CheckResult> FixableIssues => Results.Where(r => r.CanFix && r.Status != CheckStatus.OK);
}

public class ProcessMemoryInfo
{
    public string ProcessName { get; set; } = string.Empty;
    public int ProcessId { get; set; }
    public long MemoryMB { get; set; }
}

public class NetworkStats
{
    public long BytesSent { get; set; }
    public long BytesReceived { get; set; }
}

public class PingResult
{
    public string Target { get; set; } = string.Empty;
    public string Address { get; set; } = string.Empty;
    public bool Success { get; set; }
    public long RoundtripMs { get; set; }
    public string? Error { get; set; }
}

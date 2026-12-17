using System.Drawing;
using System.Drawing.Drawing2D;
using Rigmaster.Models;
using WinForms = System.Windows.Forms;

namespace Rigmaster;

/// <summary>
/// System tray icon with a status-colored, runtime-rendered steering wheel
/// glyph and a quick-action context menu.
/// </summary>
public sealed class TrayIcon : IDisposable
{
    private readonly WinForms.NotifyIcon _notifyIcon;
    private readonly WinForms.ToolStripMenuItem _statusItem;
    private readonly Dictionary<CheckStatus, Icon> _icons = new();

    public event EventHandler? OpenRequested;
    public event EventHandler? RunChecksRequested;
    public event EventHandler? FixAllRequested;
    public event EventHandler? StartAllAppsRequested;
    public event EventHandler? UnmuteRequested;
    public event EventHandler? ExitRequested;

    public TrayIcon()
    {
        foreach (var status in new[] { CheckStatus.OK, CheckStatus.Warning, CheckStatus.Error, CheckStatus.Unknown })
            _icons[status] = RenderIcon(status);

        _statusItem = new WinForms.ToolStripMenuItem("Status: checking…") { Enabled = false };

        var menu = new WinForms.ContextMenuStrip();
        menu.Items.Add("Open Rigmaster", null, (_, _) => OpenRequested?.Invoke(this, EventArgs.Empty));
        menu.Items.Add(new WinForms.ToolStripSeparator());
        menu.Items.Add(_statusItem);
        menu.Items.Add(new WinForms.ToolStripSeparator());
        menu.Items.Add("Run checks now", null, (_, _) => RunChecksRequested?.Invoke(this, EventArgs.Empty));
        menu.Items.Add("Fix all issues", null, (_, _) => FixAllRequested?.Invoke(this, EventArgs.Empty));
        menu.Items.Add("Start all apps", null, (_, _) => StartAllAppsRequested?.Invoke(this, EventArgs.Empty));
        menu.Items.Add("Unmute audio", null, (_, _) => UnmuteRequested?.Invoke(this, EventArgs.Empty));
        menu.Items.Add(new WinForms.ToolStripSeparator());
        menu.Items.Add("Exit", null, (_, _) => ExitRequested?.Invoke(this, EventArgs.Empty));

        _notifyIcon = new WinForms.NotifyIcon
        {
            Icon = _icons[CheckStatus.Unknown],
            Text = "Rigmaster",
            Visible = true,
            ContextMenuStrip = menu,
        };
        _notifyIcon.DoubleClick += (_, _) => OpenRequested?.Invoke(this, EventArgs.Empty);
    }

    public void SetStatus(CheckStatus status, string text)
    {
        _notifyIcon.Icon = _icons[status];
        _notifyIcon.Text = $"Rigmaster — {Truncate(text, 48)}";
        _statusItem.Text = $"Status: {Truncate(text, 60)}";
    }

    public void ShowNotification(string title, string message, CheckStatus status)
    {
        var icon = status switch
        {
            CheckStatus.Error => WinForms.ToolTipIcon.Error,
            CheckStatus.Warning => WinForms.ToolTipIcon.Warning,
            _ => WinForms.ToolTipIcon.Info,
        };
        _notifyIcon.ShowBalloonTip(4000, title, message, icon);
    }

    private static string Truncate(string text, int max) =>
        text.Length <= max ? text : text[..(max - 1)] + "…";

    private static Icon RenderIcon(CheckStatus status)
    {
        var color = status switch
        {
            CheckStatus.OK => Color.FromArgb(61, 214, 140),
            CheckStatus.Warning => Color.FromArgb(255, 180, 84),
            CheckStatus.Error => Color.FromArgb(242, 94, 94),
            _ => Color.FromArgb(139, 149, 168),
        };

        using var bitmap = new Bitmap(32, 32);
        using (var g = Graphics.FromImage(bitmap))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            // steering wheel: outer rim, hub, three spokes
            using var rim = new Pen(color, 4f);
            g.DrawEllipse(rim, 4, 4, 24, 24);
            using var brush = new SolidBrush(color);
            g.FillEllipse(brush, 12, 12, 8, 8);
            using var spoke = new Pen(color, 3f);
            g.DrawLine(spoke, 16, 16, 16, 27);
            g.DrawLine(spoke, 16, 16, 6.5f, 11f);
            g.DrawLine(spoke, 16, 16, 25.5f, 11f);
        }

        var handle = bitmap.GetHicon();
        // Clone so we can release the GDI handle deterministically.
        using var temp = Icon.FromHandle(handle);
        var icon = (Icon)temp.Clone();
        DestroyIcon(handle);
        return icon;
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool DestroyIcon(IntPtr handle);

    public void Dispose()
    {
        _notifyIcon.Visible = false;
        _notifyIcon.Dispose();
        foreach (var icon in _icons.Values)
            icon.Dispose();
    }
}

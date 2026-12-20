use crate::backend::nvidia_surround::DisplayInfo;
use crate::backend::osd_watcher::OsdCategory;
use crate::state::{AppBackend, OsdPosition, OsdSettings};
use gpui_kit::*;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;

const OSD_WIDTH: f32 = 384.0;
const OSD_HEIGHT: f32 = 88.0;

static OSD_HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Debug)]
pub struct ScreenChoice {
    pub key: String,
    pub label: String,
    pub sub_label: String,
    pub is_primary: bool,
    pub display_id: DisplayId,
    pub bounds: Bounds<Pixels>,
}

/// Enumerates all connected GPUI displays sorted left-to-right and enriches them
/// with real EDID monitor model names & refresh rates from `live_displays`.
pub fn enumerate_screen_choices(live_displays: &[DisplayInfo], cx: &App) -> Vec<ScreenChoice> {
    let primary_id = cx.primary_display().map(|d| d.id());
    let mut gpui_displays = cx.displays();
    gpui_displays.sort_by(|a, b| {
        let ax: f32 = a.bounds().origin.x.into();
        let bx: f32 = b.bounds().origin.x.into();
        let ay: f32 = a.bounds().origin.y.into();
        let by: f32 = b.bounds().origin.y.into();
        ax.partial_cmp(&bx)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(ay.partial_cmp(&by).unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut live_sorted = live_displays.to_vec();
    live_sorted.sort_by_key(|d| (d.x, d.y));

    let mut choices = Vec::with_capacity(gpui_displays.len());
    for (idx, disp) in gpui_displays.into_iter().enumerate() {
        let id = disp.id();
        let bounds = disp.bounds();
        let is_primary = primary_id == Some(id);
        let lw: f32 = bounds.size.width.into();
        let lh: f32 = bounds.size.height.into();

        // Match corresponding EDID/Win32 DisplayInfo: prefer primary-to-primary, else left-to-right index
        let matched = if is_primary {
            live_sorted.iter().find(|d| d.is_primary)
        } else {
            None
        }
        .or_else(|| live_sorted.get(idx));

        let key = matched
            .map(|d| d.device_name.clone())
            .unwrap_or_else(|| format!("display-{idx}"));

        let (label, sub_label) = if let Some(m) = matched {
            let clean_model = if m.friendly_name.is_empty()
                || m.friendly_name.eq_ignore_ascii_case("Generic PnP Monitor")
            {
                format!("Display {}", idx + 1)
            } else {
                format!("D{} · {}", idx + 1, m.friendly_name)
            };
            let star = if is_primary { " ★" } else { "" };
            let hz = if m.refresh_hz > 0 {
                format!(" @ {}Hz", m.refresh_hz)
            } else {
                String::new()
            };
            (
                format!("{clean_model}{star}"),
                format!("{}×{}{hz}", m.width, m.height),
            )
        } else {
            let star = if is_primary { " ★ Primary" } else { "" };
            (
                format!("Display {}{star}", idx + 1),
                format!("{:.0}×{:.0}", lw, lh),
            )
        };

        choices.push(ScreenChoice {
            key,
            label,
            sub_label,
            is_primary,
            display_id: id,
            bounds,
        });
    }
    choices
}

/// Compact, always-on-top, click-through, non-focus-stealing transparent OSD popup
/// triggered automatically whenever a Fanatec tuning parameter or Windows audio device
/// volume/mute/default output changes.
pub struct OsdPopupView {
    backend: AppBackend,
}

impl OsdPopupView {
    pub fn new(backend: AppBackend, cx: &mut Context<Self>) -> Self {
        // 30fps refresh for smooth value updates & fade-out + periodic topmost re-assert over borderless sims
        cx.spawn(async move |this, cx| {
            let mut ticks = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_millis(33)).await;
                ticks = ticks.wrapping_add(1);
                if ticks % 9 == 0 {
                    reassert_osd_topmost();
                }
                let ok = this.update(cx, |_, cx| cx.notify()).is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();
        Self { backend }
    }

    pub fn open_window(backend: AppBackend, cx: &mut App) -> Task<Result<AnyWindowHandle>> {
        let osd_cfg = backend.settings.read().osd.clone();
        let live_displays = backend.snapshot.read().displays.live_displays.clone();
        let (display_id, bounds) = compute_osd_placement(&osd_cfg, &live_displays, cx);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id,
            titlebar: None,
            kind: WindowKind::PopUp,
            window_background: WindowBackgroundAppearance::Transparent,
            focus: false,
            show: true,
            is_movable: false,
            is_resizable: false,
            ..Default::default()
        };

        // Bypass gpui_base::Root so DirectComposition renders genuine per-pixel transparency
        let win = cx.open_window(options, move |window, cx| {
            window.set_background_appearance(WindowBackgroundAppearance::Transparent);
            #[cfg(windows)]
            apply_osd_win32_clickthrough();
            cx.new(|cx| OsdPopupView::new(backend.clone(), cx))
        });

        cx.spawn(async move |_| {
            let handle = win.await?;
            Ok(handle.into())
        })
    }
}

fn compute_osd_placement(
    osd: &OsdSettings,
    live_displays: &[DisplayInfo],
    cx: &App,
) -> (Option<DisplayId>, Bounds<Pixels>) {
    let win_size = size(px(OSD_WIDTH), px(OSD_HEIGHT));
    let choices = enumerate_screen_choices(live_displays, cx);

    let chosen = osd
        .monitor_key
        .as_ref()
        .and_then(|want| choices.iter().find(|c| &c.key == want))
        .or_else(|| choices.iter().find(|c| c.is_primary))
        .or_else(|| choices.first());

    if let Some(screen) = chosen {
        let b = screen.bounds;
        let ox: f32 = b.origin.x.into();
        let oy: f32 = b.origin.y.into();
        let dw: f32 = b.size.width.into();
        let dh: f32 = b.size.height.into();
        let m = (osd.margin_px as f32).clamp(12.0, 260.0);
        // Add extra bottom clearance for Windows taskbar on bottom row
        let m_bottom = if screen.is_primary { (m + 32.0).min(dh * 0.4) } else { m };

        let x = match osd.position {
            OsdPosition::TopLeft | OsdPosition::MiddleLeft | OsdPosition::BottomLeft => ox + m,
            OsdPosition::TopCenter | OsdPosition::Center | OsdPosition::BottomCenter => {
                ox + (dw - OSD_WIDTH) * 0.5
            }
            OsdPosition::TopRight | OsdPosition::MiddleRight | OsdPosition::BottomRight => {
                ox + dw - OSD_WIDTH - m
            }
        };

        let y = match osd.position {
            OsdPosition::TopLeft | OsdPosition::TopCenter | OsdPosition::TopRight => oy + m,
            OsdPosition::MiddleLeft | OsdPosition::Center | OsdPosition::MiddleRight => {
                oy + (dh - OSD_HEIGHT) * 0.5
            }
            OsdPosition::BottomLeft | OsdPosition::BottomCenter | OsdPosition::BottomRight => {
                oy + dh - OSD_HEIGHT - m_bottom
            }
        };

        (Some(screen.display_id), Bounds::new(point(px(x), px(y)), win_size))
    } else {
        (None, Bounds::centered(None, win_size, cx))
    }
}

#[cfg(windows)]
pub fn clear_osd_hwnd() {
    OSD_HWND.store(0, Ordering::Relaxed);
}

#[cfg(not(windows))]
pub fn clear_osd_hwnd() {}

/// Re-asserts `HWND_TOPMOST` + `SWP_NOACTIVATE | SWP_SHOWWINDOW` on the active OSD popup window
/// so every new Fanatec FFB, Volume, or Audio Device notification floats cleanly above borderless sims.
#[cfg(windows)]
pub fn reassert_osd_topmost() {
    let raw = OSD_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_TOPMOST, IsWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
        SetWindowPos,
    };
    let hwnd = HWND(raw as *mut _);
    unsafe {
        if IsWindow(Some(hwnd)).as_bool() {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        } else {
            OSD_HWND.store(0, Ordering::Relaxed);
        }
    }
}

#[cfg(not(windows))]
pub fn reassert_osd_topmost() {}

#[cfg(windows)]
fn apply_osd_win32_clickthrough() {
    // Harden the OSD popup window with WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST
    // so it floats cleanly above borderless sims without ever stealing focus or intercepting mouse clicks.
    std::thread::spawn(|| {
        use windows::Win32::Foundation::{HWND, LPARAM, RECT};
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
            HWND_TOPMOST, IsWindowVisible, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        };
        use windows::core::BOOL;

        let main_hwnd = crate::backend::tray::main_hwnd();
        let my_pid = unsafe { GetCurrentProcessId() };

        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(20));
            struct Ctx {
                pid: u32,
                main_hwnd: isize,
                patched: bool,
            }
            unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
                let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
                let mut pid = 0u32;
                unsafe {
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                    if pid == ctx.pid
                        && (hwnd.0 as isize) != ctx.main_hwnd
                        && IsWindowVisible(hwnd).as_bool()
                    {
                        let mut r = RECT::default();
                        if GetWindowRect(hwnd, &mut r).is_ok() {
                            let w = r.right - r.left;
                            let h = r.bottom - r.top;
                            // Match the compact OSD dimensions (accounting for DPI scaling 1.0..2.0)
                            if (300..=820).contains(&w) && (60..=200).contains(&h) && h < w / 2 {
                                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                                let want = ex
                                    | (WS_EX_NOACTIVATE.0 as isize)
                                    | (WS_EX_TRANSPARENT.0 as isize)
                                    | (WS_EX_TOOLWINDOW.0 as isize)
                                    | (WS_EX_TOPMOST.0 as isize);
                                if want != ex {
                                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want);
                                }
                                let _ = SetWindowPos(
                                    hwnd,
                                    Some(HWND_TOPMOST),
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE
                                        | SWP_NOSIZE
                                        | SWP_NOACTIVATE
                                        | SWP_SHOWWINDOW
                                        | SWP_FRAMECHANGED,
                                );
                                OSD_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
                                ctx.patched = true;
                            }
                        }
                    }
                }
                BOOL(1)
            }

            let mut ctx = Ctx {
                pid: my_pid,
                main_hwnd,
                patched: false,
            };
            unsafe {
                let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
            }
            if ctx.patched {
                break;
            }
        }
    });
}

fn color_with_alpha(rgb_hex: u32, alpha_01: f32) -> Rgba {
    let a = ((alpha_01.clamp(0.0, 1.0) * 255.0).round() as u32) & 0xFF;
    rgba((rgb_hex << 8) | a)
}

impl Render for OsdPopupView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let Some((notif, fade)) = self.backend.active_osd() else {
            return div().size_full();
        };
        let osd_cfg = self.backend.settings.read().osd.clone();
        let base_op = osd_cfg.opacity.clamp(0.20, 1.0);
        let eff_op = (base_op * fade).clamp(0.0, 1.0);
        let eff_bg = 0.90;
        let eff_fg = 1.0;

        let (accent_hex, icon) = match notif.category {
            OsdCategory::Fanatec => (0xFF7A1A, "◎"),
            OsdCategory::Volume if notif.muted => (0xEF4444, "🔇"),
            OsdCategory::Volume if notif.badge.starts_with("MIC") => (0x38BDF8, "🎙"),
            OsdCategory::Volume => (0x38BDF8, "♪"),
            OsdCategory::AudioDevice if notif.badge.contains("REMOVED") => (0xF59E0B, "🔌"),
            OsdCategory::AudioDevice if notif.badge.contains("STANDBY") => (0xF59E0B, "🎧"),
            OsdCategory::AudioDevice if notif.badge.contains("HEADSET") => (0x10B981, "🎧"),
            OsdCategory::AudioDevice if notif.badge.contains("CONNECTED") => (0x10B981, "🔊"),
            OsdCategory::AudioDevice if notif.badge.starts_with("MIC") => (0x38BDF8, "🎙"),
            OsdCategory::AudioDevice => (0xA78BFA, "⇄"),
        };

        let bg = color_with_alpha(0x101012, eff_bg);
        let border = color_with_alpha(accent_hex, 0.55 * eff_fg);
        let accent = color_with_alpha(accent_hex, eff_fg);
        let badge_bg = color_with_alpha(accent_hex, 0.18 * eff_fg);
        let text_main = color_with_alpha(0xF5F2EB, eff_fg);
        let text_dim = color_with_alpha(0xA8A29E, eff_fg);
        let track_bg = color_with_alpha(0xFFFFFF, 0.14 * eff_fg);
        let bar_fill = if notif.muted {
            color_with_alpha(0xEF4444, 0.55 * eff_fg)
        } else {
            accent
        };

        let mut content = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(5.0))
            // Top micro header: category badge + delta pill
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(4.0))
                            .bg(badge_bg)
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent)
                            .child(format!("{icon} {}", notif.badge)),
                    )
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(10.0))
                            .text_color(text_dim)
                            .child(notif.delta_text.unwrap_or_default()),
                    ),
            )
            // Main row: setting / device name + large readout value
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_main)
                            .child(notif.title),
                    )
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(16.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent)
                            .child(notif.value_text),
                    ),
            );

        // Optional live progress bar
        if let Some(p) = notif.progress {
            let pct = (p.clamp(0.0, 1.0) * 100.0).round();
            content = content.child(
                div()
                    .w_full()
                    .h(px(6.0))
                    .rounded(px(3.0))
                    .bg(track_bg)
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(pct / 100.0))
                            .rounded(px(3.0))
                            .bg(bar_fill),
                    ),
            );
        }

        div()
            .size_full()
            .opacity(eff_op)
            .p(px(4.0))
            .child(
                div()
                    .size_full()
                    .rounded(px(10.0))
                    .bg(bg)
                    .border_1()
                    .border_color(border)
                    .px(px(12.0))
                    .py(px(9.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    // Glowing category accent bar on left edge
                    .child(
                        div()
                            .w(px(3.5))
                            .h_full()
                            .rounded(px(2.0))
                            .bg(accent),
                    )
                    .child(content),
            )
    }
}

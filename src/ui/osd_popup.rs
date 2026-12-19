use crate::backend::osd_watcher::OsdCategory;
use crate::state::{AppBackend, OsdPosition};
use gpui_kit::*;
use std::time::Duration;

const OSD_WIDTH: f32 = 384.0;
const OSD_HEIGHT: f32 = 88.0;

/// Compact, always-on-top, click-through, non-focus-stealing transparent OSD popup
/// triggered automatically whenever a Fanatec tuning parameter or Windows audio device
/// volume/mute/default output changes.
pub struct OsdPopupView {
    backend: AppBackend,
}

impl OsdPopupView {
    pub fn new(backend: AppBackend, cx: &mut Context<Self>) -> Self {
        // 30fps refresh for smooth value updates & fade-out
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(33)).await;
            let ok = this.update(cx, |_, cx| cx.notify()).is_ok();
            if !ok {
                break;
            }
        })
        .detach();
        Self { backend }
    }

    pub fn open_window(backend: AppBackend, cx: &mut App) -> Task<Result<AnyWindowHandle>> {
        let pos = backend.settings.read().osd.position;
        let bounds = compute_osd_bounds(pos, cx);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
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

fn compute_osd_bounds(pos: OsdPosition, cx: &App) -> Bounds<Pixels> {
    let win_size = size(px(OSD_WIDTH), px(OSD_HEIGHT));
    if let Some(display) = cx.primary_display() {
        let b = display.bounds();
        let ox: f32 = b.origin.x.into();
        let oy: f32 = b.origin.y.into();
        let dw: f32 = b.size.width.into();
        let dh: f32 = b.size.height.into();
        let (x, y) = match pos {
            OsdPosition::TopCenter => (ox + (dw - OSD_WIDTH) * 0.5, oy + 44.0),
            OsdPosition::TopRight => (ox + dw - OSD_WIDTH - 28.0, oy + 44.0),
            OsdPosition::BottomCenter => (ox + (dw - OSD_WIDTH) * 0.5, oy + dh - OSD_HEIGHT - 74.0),
        };
        Bounds::new(point(px(x), px(y)), win_size)
    } else {
        Bounds::centered(None, win_size, cx)
    }
}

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
            SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        };
        use windows::core::BOOL;

        let main_hwnd = crate::backend::tray::main_hwnd();
        let my_pid = unsafe { GetCurrentProcessId() };

        for _ in 0..8 {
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
                                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                                );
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
        let base_op = osd_cfg.opacity.clamp(0.25, 1.0);
        let eff_bg = (base_op * 0.90 * fade).clamp(0.0, 1.0);
        let eff_fg = fade.clamp(0.0, 1.0);

        let (accent_hex, icon) = match notif.category {
            OsdCategory::Fanatec => (0xFF7A1A, "◎"),
            OsdCategory::Volume if notif.muted => (0xEF4444, "🔇"),
            OsdCategory::Volume if notif.badge.starts_with("MIC") => (0x38BDF8, "🎙"),
            OsdCategory::Volume => (0x38BDF8, "♪"),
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

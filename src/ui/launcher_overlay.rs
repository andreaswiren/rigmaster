use crate::backend::fanatec_hid_tuning::slot_index_to_label;
use crate::backend::iracing_quickrace::scan_iracing_ai_presets;
use crate::state::AppBackend;
use crate::theme::PitwallTheme as T;
use gpui_kit::*;
use std::time::Duration;

const OVERLAY_W: f32 = 368.0;
const OVERLAY_H: f32 = 144.0;

/// Compact, always-on-top, translucent floating "Game Launcher Overlay" that appears automatically
/// when `iRacingUI.exe` (or another configured game launcher) is open — offering a 1-click / bound-button
/// **Quick AI Race** launcher, AI preset switcher, and active Fanatec setup readout.
pub struct GameLauncherOverlayView {
    backend: AppBackend,
    sim_id: String,
    presets: Vec<String>,
}

impl GameLauncherOverlayView {
    pub fn new(backend: AppBackend, sim_id: String, cx: &mut Context<Self>) -> Self {
        let presets = scan_iracing_ai_presets();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(120)).await;
            let ok = this.update(cx, |_, cx| cx.notify()).is_ok();
            if !ok {
                break;
            }
        })
        .detach();
        Self {
            backend,
            sim_id,
            presets,
        }
    }

    pub fn open_window(
        backend: AppBackend,
        sim_id: String,
        cx: &mut App,
    ) -> Task<Result<AnyWindowHandle>> {
        // Position cleanly at top-right of primary display so it never obstructs iRacing UI's sidebar or race list
        let win_size = size(px(OVERLAY_W), px(OVERLAY_H));
        let bounds = if let Some(disp) = cx.primary_display() {
            let b = disp.bounds();
            let ox: f32 = b.origin.x.into();
            let oy: f32 = b.origin.y.into();
            let dw: f32 = b.size.width.into();
            let x = ox + dw - OVERLAY_W - 28.0;
            let y = oy + 58.0;
            Bounds::new(point(px(x), px(y)), win_size)
        } else {
            Bounds::centered(None, win_size, cx)
        };

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            window_background: WindowBackgroundAppearance::Transparent,
            focus: false,
            show: true,
            is_movable: true,
            is_resizable: false,
            ..Default::default()
        };

        let win = cx.open_window(options, move |window, cx| {
            window.set_background_appearance(WindowBackgroundAppearance::Transparent);
            #[cfg(windows)]
            apply_topmost_toolwindow();
            cx.new(|cx| GameLauncherOverlayView::new(backend.clone(), sim_id.clone(), cx))
        });

        cx.spawn(async move |_| {
            let handle = win.await?;
            Ok(handle.into())
        })
    }
}

#[cfg(windows)]
fn apply_topmost_toolwindow() {
    std::thread::spawn(|| {
        use windows::Win32::Foundation::{HWND, LPARAM, RECT};
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
            HWND_TOPMOST, IsWindowVisible, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        };
        use windows::core::BOOL;

        let main_hwnd = crate::backend::tray::main_hwnd();
        let my_pid = unsafe { GetCurrentProcessId() };

        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(25));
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
                            if (300..=760).contains(&w) && (110..=300).contains(&h) {
                                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                                let want = ex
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

impl Render for GameLauncherOverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = crate::theme::current_palette();
        let bg = rgba((pal.bg << 8) | 0xED);
        let header_bg = rgba((pal.elevated << 8) | 0xF5);

        let (profile, brand_name) = {
            let s = self.backend.settings.read();
            let p = s
                .game_profiles
                .get(&self.sim_id)
                .cloned()
                .unwrap_or_else(|| {
                    crate::backend::iracing_quickrace::GameProfileConfig::default_for(&self.sim_id)
                });
            (p, s.brand.brand_name.clone())
        };
        let qr_status = self.backend.quick_race_status.read().clone();
        let slot_lbl = slot_index_to_label(profile.default_dd2_slot);
        let preset_name = if profile.ai_preset_name.trim().is_empty() {
            "Single AI Race".to_string()
        } else {
            profile.ai_preset_name.clone()
        };
        let bind_badge = profile.binding_badge();
        let sim_id_prev = self.sim_id.clone();
        let sim_id_next = self.sim_id.clone();
        let sim_id_go = self.sim_id.clone();
        let presets_prev = self.presets.clone();
        let presets_next = self.presets.clone();

        let status_line = if !qr_status.message.is_empty() {
            qr_status.message.clone()
        } else if let Some(b) = &bind_badge {
            format!("Press {b} or click Quick AI Race to launch")
        } else {
            "Click Quick AI Race (bind a wheel button in Settings → Game Profiles)".into()
        };

        div()
            .id("game-launcher-overlay-root")
            .size_full()
            .bg(bg)
            .border_1()
            .border_color(T::accent_border())
            .rounded(px(11.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            // Draggable micro-header separated from Close button
            .child(
                div()
                    .h(px(30.0))
                    .px(px(10.0))
                    .bg(header_bg)
                    .rounded_t(px(10.0))
                    .border_b_1()
                    .border_color(T::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .window_control_area(WindowControlArea::Drag)
                            .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(T::accent()))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child(format!("{brand_name} · iRACING LAUNCHER")),
                            )
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded(px(999.0))
                                    .bg(T::accent_bg())
                                    .font_family("Consolas")
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::accent())
                                    .child(slot_lbl),
                            ),
                    )
                    .child(
                        div()
                            .id("glo-close-btn")
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .hover(|s| s.bg(rgba(0xEF4444AA)).text_color(rgb(0xFFFFFF)))
                            .text_size(px(11.5))
                            .text_color(T::text())
                            .cursor_pointer()
                            .child("✕")
                            .on_click(cx.listener(|this, _, window, _| {
                                this.backend.dismiss_launcher_overlay();
                                window.remove_window();
                            })),
                    ),
            )
            // Body: AI Preset Switcher + Big Quick AI Race CTA + Live Status
            .child(
                div()
                    .flex_1()
                    .px(px(10.0))
                    .py(px(8.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(px(6.0))
                    // Row 1: AI Preset selector + Quick Race Trigger Button
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .px(px(7.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(T::surface())
                                    .border_1()
                                    .border_color(T::border())
                                    .child(
                                        div()
                                            .id("glo-preset-prev")
                                            .px(px(4.0))
                                            .rounded(px(3.0))
                                            .hover(|s| s.bg(T::hover()))
                                            .text_size(px(10.0))
                                            .text_color(T::text_sec())
                                            .cursor_pointer()
                                            .child("◀")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !presets_prev.is_empty() {
                                                    let mut s = this.backend.settings.write();
                                                    if let Some(p) = s.game_profiles.get_mut(&sim_id_prev) {
                                                        let cur = presets_prev
                                                            .iter()
                                                            .position(|n| n == &p.ai_preset_name)
                                                            .unwrap_or(0);
                                                        let next = (cur + presets_prev.len() - 1) % presets_prev.len();
                                                        p.ai_preset_name = presets_prev[next].clone();
                                                    }
                                                    s.save();
                                                    cx.notify();
                                                }
                                            })),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(142.0))
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text())
                                            .child(format!("AI: {preset_name}")),
                                    )
                                    .child(
                                        div()
                                            .id("glo-preset-next")
                                            .px(px(4.0))
                                            .rounded(px(3.0))
                                            .hover(|s| s.bg(T::hover()))
                                            .text_size(px(10.0))
                                            .text_color(T::text_sec())
                                            .cursor_pointer()
                                            .child("▶")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !presets_next.is_empty() {
                                                    let mut s = this.backend.settings.write();
                                                    if let Some(p) = s.game_profiles.get_mut(&sim_id_next) {
                                                        let cur = presets_next
                                                            .iter()
                                                            .position(|n| n == &p.ai_preset_name)
                                                            .unwrap_or(0);
                                                        let next = (cur + 1) % presets_next.len();
                                                        p.ai_preset_name = presets_next[next].clone();
                                                    }
                                                    s.save();
                                                    cx.notify();
                                                }
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .id("glo-quick-race-btn")
                                    .flex_1()
                                    .px(px(10.0))
                                    .py(px(6.5))
                                    .rounded(px(7.0))
                                    .bg(if qr_status.running {
                                        T::warn()
                                    } else {
                                        T::accent_cta()
                                    })
                                    .hover(|s| s.bg(T::accent()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::cta_text())
                                    .cursor_pointer()
                                    .child(if qr_status.running {
                                        "✕ Cancel AI Race".into()
                                    } else if let Some(b) = &bind_badge {
                                        format!("⚡ Quick AI Race [{b}]")
                                    } else {
                                        "⚡ Quick AI Race".into()
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.backend.quick_race_status.read().running {
                                            this.backend.cancel_quick_ai_race();
                                        } else {
                                            this.backend.trigger_quick_ai_race(&sim_id_go, Some("Overlay Button"));
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Row 2: Live status + macro mode pill
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .font_family("Consolas")
                                    .text_size(px(9.5))
                                    .text_color(if qr_status.running {
                                        T::accent()
                                    } else {
                                        T::muted()
                                    })
                                    .child(status_line),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(9.0))
                                    .text_color(T::text_sec())
                                    .child(if profile.custom_click_steps.is_empty() {
                                        "Auto UI".into()
                                    } else {
                                        format!("{} steps", profile.custom_click_steps.len())
                                    }),
                            ),
                    ),
            )
    }
}

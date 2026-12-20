use crate::backend::fanatec_hid_tuning::slot_index_to_label;
use crate::backend::iracing_quickrace::scan_iracing_ai_presets;
use crate::state::AppBackend;
use crate::theme::PitwallTheme as T;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::time::Duration;

const OVERLAY_W: f32 = 432.0;
const OVERLAY_H: f32 = 212.0;

/// Compact, always-on-top, translucent floating "Game Launcher Overlay" that appears automatically
/// when `iRacingUI.exe` (or another configured game launcher) is open — offering a 1-click / bound-button
/// **Quick AI Race** launcher, AI preset switcher, and active Fanatec setup readout.
pub struct GameLauncherOverlayView {
    backend: AppBackend,
    sim_id: String,
    presets: Vec<String>,
    pending_delete_step: Option<usize>,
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
            pending_delete_step: None,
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
                            if (300..=780).contains(&w) && (110..=360).contains(&h) {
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
        let qr_rec = self.backend.quick_race_record.read().clone();
        let is_rec = qr_rec.recording;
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
        let sim_id_rec = self.sim_id.clone();
        let sim_id_add = self.sim_id.clone();
        let sim_id_clr = self.sim_id.clone();
        let presets_prev = self.presets.clone();
        let presets_next = self.presets.clone();
        let step_count = profile.custom_click_steps.len();

        let status_line = if qr_status.running {
            qr_status.message.clone()
        } else if is_rec {
            qr_rec
                .last_registered
                .clone()
                .unwrap_or_else(|| "Listening… Click buttons in iRacing UI (Esc to stop)".into())
        } else if let Some(reg) = &qr_rec.last_registered {
            reg.clone()
        } else if !qr_status.message.is_empty() {
            qr_status.message.clone()
        } else if let Some(b) = &bind_badge {
            format!("Press {b} or click Quick AI Race to launch")
        } else {
            "Click ● Record to capture clicks in one go, or ⚡ Quick AI Race".into()
        };

        // Build visible horizontal row of recorded Quick Race steps right inside the overlay dialog
        let mut steps_strip = div().flex().flex_wrap().items_center().gap(px(4.0));
        if profile.custom_click_steps.is_empty() {
            steps_strip = steps_strip.child(
                div()
                    .font_family("Consolas")
                    .text_size(px(9.5))
                    .text_color(if is_rec { T::warn() } else { T::muted() })
                    .child(if is_rec {
                        "● Waiting for 1st click inside iRacing UI…"
                    } else {
                        "Auto UI mode · Click ● Record to capture your iRacing clicks in one row"
                    }),
            );
        } else {
            for (idx, step) in profile.custom_click_steps.iter().enumerate() {
                if idx > 0 {
                    steps_strip = steps_strip.child(
                        div()
                            .text_size(px(9.0))
                            .text_color(T::muted())
                            .child("→"),
                    );
                }
                let is_newest = is_rec && idx + 1 == step_count;
                let sid_del = self.sim_id.clone();
                let ct_prefix = if step.control_type.is_empty() {
                    String::new()
                } else {
                    format!("[{}] ", step.control_type)
                };
                let full_lbl = format!("{ct_prefix}{}", step.label);
                let short_lbl = if full_lbl.chars().count() > 22 {
                    let s: String = full_lbl.chars().take(21).collect();
                    format!("{s}…")
                } else {
                    full_lbl
                };
                steps_strip = steps_strip.child(
                    div()
                        .px(px(5.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(if is_newest {
                            T::accent_bg()
                        } else {
                            T::surface()
                        })
                        .border_1()
                        .border_color(if is_newest {
                            T::accent()
                        } else {
                            T::border()
                        })
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(9.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if is_newest { T::accent() } else { T::cyan() })
                                .child(format!("#{}", idx + 1)),
                        )
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(9.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text())
                                .child(short_lbl),
                        )
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(8.5))
                                .text_color(T::muted())
                                .child(format!(
                                    "({:.0}%,{:.0}%)",
                                    step.rel_x * 100.0,
                                    step.rel_y * 100.0
                                )),
                        )
                        .child({
                            let confirming = self.pending_delete_step == Some(idx);
                            if confirming {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("glo-step-yes-{idx}")))
                                            .px(px(4.0))
                                            .rounded(px(3.0))
                                            .bg(T::err())
                                            .text_size(px(8.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xFFFFFF))
                                            .cursor_pointer()
                                            .child("Del?")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.pending_delete_step = None;
                                                let mut s = this.backend.settings.write();
                                                if let Some(p) = s.game_profiles.get_mut(&sid_del) {
                                                    if idx < p.custom_click_steps.len() {
                                                        p.custom_click_steps.remove(idx);
                                                    }
                                                }
                                                s.save();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("glo-step-no-{idx}")))
                                            .px(px(3.0))
                                            .rounded(px(3.0))
                                            .bg(T::surface())
                                            .text_size(px(8.5))
                                            .text_color(T::text_sec())
                                            .cursor_pointer()
                                            .child("No")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.pending_delete_step = None;
                                                cx.notify();
                                            })),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .id(SharedString::from(format!("glo-step-del-{idx}")))
                                    .px(px(2.0))
                                    .rounded(px(2.0))
                                    .hover(|s| s.bg(rgba(0xEF4444AA)).text_color(rgb(0xFFFFFF)))
                                    .text_size(px(9.0))
                                    .text_color(T::muted())
                                    .cursor_pointer()
                                    .child("×")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.pending_delete_step = Some(idx);
                                        cx.notify();
                                    }))
                                    .into_any_element()
                            }
                        }),
                );
            }
        }

        div()
            .id("game-launcher-overlay-root")
            .size_full()
            .bg(bg)
            .border_1()
            .border_color(if is_rec {
                rgb(0xEF4444)
            } else {
                T::accent_border()
            })
            .rounded(px(11.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            // Draggable micro-header separated from Record + Close buttons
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
                            .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(if is_rec {
                                rgb(0xEF4444)
                            } else {
                                T::accent()
                            }))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child(if is_rec {
                                        "● RECORDING QUICK RACE STEPS".into()
                                    } else {
                                        format!("{brand_name} · iRACING LAUNCHER")
                                    }),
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
                                    .child(format!(
                                        "{} · {}",
                                        profile.display_mode.short_label(),
                                        slot_lbl
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("glo-rec-btn")
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(if is_rec {
                                        rgb(0xDC2626)
                                    } else {
                                        T::surface()
                                    })
                                    .border_1()
                                    .border_color(if is_rec {
                                        rgb(0xEF4444)
                                    } else {
                                        T::border_strong()
                                    })
                                    .hover(|s| {
                                        s.bg(if is_rec {
                                            rgb(0xEF4444)
                                        } else {
                                            T::hover()
                                        })
                                    })
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if is_rec {
                                        rgb(0xFFFFFF)
                                    } else {
                                        T::text()
                                    })
                                    .cursor_pointer()
                                    .child(if is_rec { "■ Stop" } else { "● Record" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.backend.quick_race_record.read().recording {
                                            this.backend.stop_quick_race_recording();
                                        } else {
                                            this.backend
                                                .start_quick_race_recording(&sim_id_rec, true);
                                        }
                                        cx.notify();
                                    })),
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
                    ),
            )
            // Body: AI Preset Switcher + Quick AI Race CTA + Visible Recorded Steps Strip + Live Feedback
            .child(
                div()
                    .flex_1()
                    .px(px(10.0))
                    .py(px(7.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(px(5.0))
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
                                            .max_w(px(152.0))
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
                                    .py(px(6.0))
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
                                        if this.backend.quick_race_record.read().recording {
                                            this.backend.stop_quick_race_recording();
                                        }
                                        if this.backend.quick_race_status.read().running {
                                            this.backend.cancel_quick_ai_race();
                                        } else {
                                            this.backend.trigger_quick_ai_race(&sim_id_go, Some("Overlay Button"));
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Row 2: Visible Recorded Quick Race Steps Sequence Box
                    .child(
                        div()
                            .flex_1()
                            .min_h(px(54.0))
                            .px(px(7.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(T::well())
                            .border_1()
                            .border_color(if is_rec {
                                T::warn()
                            } else {
                                T::border()
                            })
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(9.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if is_rec {
                                                T::warn()
                                            } else {
                                                T::text_sec()
                                            })
                                            .child(if is_rec {
                                                format!(
                                                    "● CLICK iRACING UI IN ORDER ({step_count} captured · Esc stops)"
                                                )
                                            } else {
                                                format!("QUICK RACE STEPS ({step_count})")
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .when(!is_rec && step_count > 0, |d| {
                                                d.child(
                                                    div()
                                                        .id("glo-steps-add")
                                                        .px(px(5.0))
                                                        .py(px(1.0))
                                                        .rounded(px(3.0))
                                                        .bg(T::surface())
                                                        .border_1()
                                                        .border_color(T::border())
                                                        .hover(|s| s.bg(T::hover()))
                                                        .text_size(px(8.5))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(T::text_sec())
                                                        .cursor_pointer()
                                                        .child("+ Add")
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.backend
                                                                    .start_quick_race_recording(
                                                                        &sim_id_add,
                                                                        false,
                                                                    );
                                                                cx.notify();
                                                            },
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .id("glo-steps-clr")
                                                        .px(px(5.0))
                                                        .py(px(1.0))
                                                        .rounded(px(3.0))
                                                        .bg(T::surface())
                                                        .border_1()
                                                        .border_color(T::border())
                                                        .hover(|s| s.bg(rgba(0xEF444466)))
                                                        .text_size(px(8.5))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(T::muted())
                                                        .cursor_pointer()
                                                        .child("Clear")
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                let mut s =
                                                                    this.backend.settings.write();
                                                                if let Some(p) = s
                                                                    .game_profiles
                                                                    .get_mut(&sim_id_clr)
                                                                {
                                                                    p.custom_click_steps.clear();
                                                                }
                                                                s.save();
                                                                this.backend
                                                                    .quick_race_record
                                                                    .write()
                                                                    .last_registered = None;
                                                                cx.notify();
                                                            },
                                                        )),
                                                )
                                            }),
                                    ),
                            )
                            .child(steps_strip),
                    )
                    // Row 3: Live click registration confirmation / status + mode pill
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
                                    .font_weight(if is_rec || qr_rec.last_registered.is_some() {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if is_rec {
                                        T::ok()
                                    } else if qr_status.running {
                                        T::accent()
                                    } else if qr_rec.last_registered.is_some() {
                                        T::cyan()
                                    } else {
                                        T::muted()
                                    })
                                    .child(status_line),
                            )
                            .child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(if is_rec {
                                        rgba(0xDC262644)
                                    } else {
                                        T::surface()
                                    })
                                    .font_family("Consolas")
                                    .text_size(px(9.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if is_rec {
                                        rgb(0xFCA5A5)
                                    } else {
                                        T::text_sec()
                                    })
                                    .child(if is_rec {
                                        "● REC".into()
                                    } else if step_count == 0 {
                                        "Auto UI".into()
                                    } else {
                                        format!("{step_count} steps")
                                    }),
                            ),
                    ),
            )
    }
}

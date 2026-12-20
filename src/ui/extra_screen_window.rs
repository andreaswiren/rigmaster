use crate::backend::fanatec_hid_tuning::slot_index_to_label;
use crate::backend::screen_power::{ExtraScreenMode, ScreenIdlePhase};
use crate::state::AppBackend;
use crate::theme::PitwallTheme as T;
use crate::ui::hardware_assets::extra_screen_slideshow_at;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::time::{Duration, Instant};

/// Dedicated Extra Screen Companion Window (opens borderless fullscreen on a secondary monitor,
/// or as a preview window on single-display rigs). Displays a giant Pitwall Clock, a rotating
/// 5K2K (5120×2160) Motorsport Artwork Slideshow (or custom user folder), or a Clock + Slideshow
/// hybrid — and automatically dims/blacks out in sync with Big Screen's idle power manager.
pub struct ExtraScreenView {
    pub backend: AppBackend,
    pub slide_idx: usize,
    pub last_slide_advance: Instant,
}

impl ExtraScreenView {
    pub fn new(backend: AppBackend, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                let ok = this
                    .update(cx, |view, cx| {
                        let secs = view
                            .backend
                            .settings
                            .read()
                            .bigscreen_display
                            .extra_screen_slideshow_secs
                            .max(5) as u64;
                        if view.last_slide_advance.elapsed() >= Duration::from_secs(secs) {
                            view.slide_idx = view.slide_idx.wrapping_add(1);
                            view.last_slide_advance = Instant::now();
                        }
                        cx.notify();
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        Self {
            backend,
            slide_idx: 0,
            last_slide_advance: Instant::now(),
        }
    }

    pub fn open_window(
        backend: AppBackend,
        cx: &mut App,
    ) -> Task<Result<WindowHandle<Self>, anyhow::Error>> {
        let displays = backend.snapshot.read().displays.live_displays.clone();
        let target_idx = backend
            .settings
            .read()
            .bigscreen_display
            .extra_screen_monitor_idx;

        // If a secondary physical display exists, fill it edge-to-edge; otherwise open a sleek preview window
        let (x, y, w, h, fullscreen_secondary) = if displays.len() > 1 {
            let chosen = displays
                .get(target_idx)
                .or_else(|| displays.iter().find(|d| !d.is_primary))
                .or_else(|| displays.first())
                .cloned();
            if let Some(d) = chosen {
                (
                    d.x as f32,
                    d.y as f32,
                    (d.width as f32).max(800.0),
                    (d.height as f32).max(500.0),
                    true,
                )
            } else {
                (120.0, 90.0, 1440.0, 610.0, false)
            }
        } else {
            (140.0, 100.0, 1440.0, 610.0, false)
        };

        let bounds = Bounds {
            origin: point(px(x), px(y)),
            size: size(px(w), px(h)),
        };

        cx.spawn(async move |cx| {
            let handle = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: None,
                    window_decorations: Some(WindowDecorations::Client),
                    kind: WindowKind::Normal,
                    focus: !fullscreen_secondary,
                    ..Default::default()
                },
                move |_window, cx| cx.new(|cx| ExtraScreenView::new(backend, cx)),
            )
            .await?;
            Ok(handle)
        })
    }
}

impl Render for ExtraScreenView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snap = self.backend.snapshot.read().clone();
        let sets = self.backend.settings.read().clone();
        let cfg = &sets.bigscreen_display;
        let power = &snap.screen_power;
        let brand = &sets.brand;

        // Full Blackout mode (pure OLED black, click anywhere to wake)
        if power.phase == ScreenIdlePhase::Blackout {
            return div()
                .id("extra-screen-blackout")
                .size_full()
                .bg(rgb(0x000000))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.backend.wake_screen_now();
                    cx.notify();
                }))
                .into_any_element();
        }

        let mode = if cfg.extra_screen_mode == ExtraScreenMode::Off {
            ExtraScreenMode::ClockAndSlideshow
        } else {
            cfg.extra_screen_mode
        };

        let show_slideshow = matches!(
            mode,
            ExtraScreenMode::Slideshow | ExtraScreenMode::ClockAndSlideshow
        );
        let show_clock = matches!(
            mode,
            ExtraScreenMode::Clock | ExtraScreenMode::ClockAndSlideshow
        );

        let slide = if show_slideshow {
            extra_screen_slideshow_at(&cfg.extra_screen_custom_folder, self.slide_idx)
        } else {
            None
        };

        let now = chrono::Local::now();
        let time_str = now.format("%H:%M:%S").to_string();
        let date_str = now.format("%A, %d %B %Y").to_string();
        let drifts = snap.total_drifts();
        let f = &snap.hardware.fanatec;
        let slot_lbl = slot_index_to_label(f.setup_index.clamp(1, 6));
        let batt = &snap.headset_battery;
        let hs_txt = match (batt.headset_online, batt.headset_pct, batt.dock_battery_pct) {
            (true, Some(p), Some(d)) => format!("🎧 {p}% · Dock {d}%"),
            (false, _, Some(d)) => format!("🎧 Standby · Dock {d}%"),
            _ => "🎧 --".into(),
        };

        let dim_alpha = if power.phase == ScreenIdlePhase::Dimmed {
            ((cfg.idle_dim_opacity_pct.clamp(40, 92) as u32) * 255 / 100) as u32
        } else {
            0
        };

        let close_btn = div()
            .id("extra-screen-close")
            .px(px(11.0))
            .py(px(5.0))
            .rounded(px(999.0))
            .bg(rgba(0x070B14CC))
            .border_1()
            .border_color(rgba(0xFFFFFF2E))
            .hover(|s| s.bg(T::err_bg()).border_color(T::err()))
            .text_size(px(11.0))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(0xF8FAFC))
            .cursor_pointer()
            .child("✕ Close")
            .on_click(cx.listener(|_this, _, window, _cx| {
                window.remove_window();
            }));

        div()
            .id("extra-screen-root")
            .relative()
            .size_full()
            .bg(T::bg())
            .overflow_hidden()
            // 1. Centered 5K2K Slideshow backdrop (never clips logos on 16:9, 21:9, or portrait side screens)
            .when_some(slide.clone(), |d, (_sim_lbl, _art_lbl, _total, art_img)| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(rgb(0x04070D))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            img(art_img)
                                .size_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(linear_gradient(
                            0.0,
                            linear_color_stop(rgba(0x050812CC), 0.0),
                            linear_color_stop(rgba(0x05081214), 0.42),
                        )),
                )
            })
            // 2. Top subtle control bar (Mode badge + Prev/Next slide + Close)
            .child(
                div()
                    .relative()
                    .w_full()
                    .p(px(18.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(5.0))
                            .rounded(px(999.0))
                            .bg(rgba(0x070B14CC))
                            .border_1()
                            .border_color(rgba(0xFFFFFF26))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::accent())
                                    .child(format!("{} · EXTRA SCREEN", brand.brand_name)),
                            )
                            .when_some(slide.clone(), |d, (sim_lbl, art_lbl, total, _)| {
                                d.child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(10.5))
                                        .text_color(rgb(0xE2E8F0))
                                        .child(format!(
                                            "· {sim_lbl} — {art_lbl} ({}/{total})",
                                            (self.slide_idx % total) + 1
                                        )),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when(show_slideshow, |d| {
                                d.child(
                                    div()
                                        .id("extra-slide-prev")
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .rounded(px(999.0))
                                        .bg(rgba(0x070B14CC))
                                        .border_1()
                                        .border_color(rgba(0xFFFFFF2A))
                                        .hover(|s| s.border_color(T::accent()))
                                        .text_size(px(11.0))
                                        .text_color(rgb(0xF8FAFC))
                                        .cursor_pointer()
                                        .child("◀")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.slide_idx = this.slide_idx.wrapping_sub(1);
                                            this.last_slide_advance = Instant::now();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("extra-slide-next")
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .rounded(px(999.0))
                                        .bg(rgba(0x070B14CC))
                                        .border_1()
                                        .border_color(rgba(0xFFFFFF2A))
                                        .hover(|s| s.border_color(T::accent()))
                                        .text_size(px(11.0))
                                        .text_color(rgb(0xF8FAFC))
                                        .cursor_pointer()
                                        .child("▶")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.slide_idx = this.slide_idx.wrapping_add(1);
                                            this.last_slide_advance = Instant::now();
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(close_btn),
                    ),
            )
            // 3. Clock display (Centered Hero Clock when Clock-only, or Frosted Corner Capsule when Hybrid)
            .when(show_clock && !show_slideshow, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(14.0))
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(124.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::text())
                                .child(time_str.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(24.0))
                                .text_color(T::text_sec())
                                .child(date_str.clone()),
                        )
                        .child(
                            div()
                                .mt(px(16.0))
                                .px(px(20.0))
                                .py(px(10.0))
                                .rounded(px(999.0))
                                .bg(T::surface())
                                .border_1()
                                .border_color(T::border_strong())
                                .flex()
                                .items_center()
                                .gap(px(16.0))
                                .font_family("Consolas")
                                .text_size(px(13.0))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if drifts == 0 { T::ok() } else { T::warn() })
                                        .child(if drifts == 0 {
                                            "● RIG NOMINAL".into()
                                        } else {
                                            format!("▲ {drifts} DRIFT(S)")
                                        }),
                                )
                                .child(
                                    div()
                                        .text_color(T::accent())
                                        .child(format!("DD2 {slot_lbl} · FF {}% · BRF {}%", f.ff, f.brf)),
                                )
                                .child(div().text_color(T::cyan()).child(hs_txt.clone()))
                                .child(
                                    div()
                                        .text_color(T::text_sec())
                                        .child(format!("CPU {:.0}% · RAM {:.1}G", snap.system.cpu_pct, snap.system.ram_used_gb)),
                                ),
                        ),
                )
            })
            .when(show_clock && show_slideshow, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(28.0))
                        .bottom(px(28.0))
                        .px(px(24.0))
                        .py(px(18.0))
                        .rounded(px(18.0))
                        .bg(rgba(0x060A14CC))
                        .border_1()
                        .border_color(rgba(0xFFFFFF2A))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(62.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xF8FAFC))
                                .child(time_str.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .text_color(rgba(0xE2E8F0E6))
                                .child(date_str.clone()),
                        )
                        .child(
                            div()
                                .mt(px(6.0))
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .font_family("Consolas")
                                .text_size(px(11.5))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if drifts == 0 { T::ok() } else { T::warn() })
                                        .child(if drifts == 0 {
                                            "● ALL NOMINAL".into()
                                        } else {
                                            format!("▲ {drifts} DRIFT(S)")
                                        }),
                                )
                                .child(
                                    div()
                                        .text_color(T::accent())
                                        .child(format!("DD2 {slot_lbl} · FF {}%", f.ff)),
                                )
                                .child(div().text_color(T::cyan()).child(hs_txt.clone())),
                        ),
                )
            })
            // 4. Synced OLED Idle Dimming Veil (click anywhere to wake)
            .when(power.phase == ScreenIdlePhase::Dimmed, |d| {
                d.child(
                    div()
                        .id("extra-screen-dim-veil")
                        .absolute()
                        .inset_0()
                        .bg(rgba(dim_alpha))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.backend.wake_screen_now();
                            cx.notify();
                        })),
                )
            })
            .into_any_element()
    }
}

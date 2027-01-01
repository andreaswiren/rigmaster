use crate::backend::{nvidia_surround, system_health};
use crate::state::AppBackend;
use crate::theme::PitwallTheme as T;
use crate::ui::render_led_meters;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::time::Duration;

/// Independent Always-on-Top Transparent Modular Pitwall HUD Overlay.
/// Component-based: toggle 7.1 Audio Monitor, Headset Battery, Fanatec Profile & Quick-Tune,
/// NVIDIA Display/Surround Profile Switcher, and Rig Health independently.
pub struct SoundOverlayView {
    backend: AppBackend,
    last_compact_mode: Option<bool>,
    last_target_height: Option<f32>,
}

impl SoundOverlayView {
    pub fn new(backend: AppBackend, cx: &mut Context<Self>) -> Self {
        // 30fps live HUD refresh loop
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(33)).await;
            let ok = this.update(cx, |_, cx| cx.notify()).is_ok();
            if !ok {
                break;
            }
        })
        .detach();
        let (init_compact, init_h) = {
            let s = backend.settings.read();
            (s.overlay.compact_mode, s.overlay.preferred_height())
        };
        Self {
            backend,
            last_compact_mode: Some(init_compact),
            last_target_height: Some(init_h),
        }
    }

    pub fn open_window(backend: AppBackend, cx: &mut App) -> Task<Result<AnyWindowHandle>> {
        let ov = backend.settings.read().overlay.clone();
        let w = if ov.compact_mode { 350.0 } else { 440.0 };
        let h = ov.preferred_height();
        let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            window_background: WindowBackgroundAppearance::Transparent,
            is_movable: true,
            is_resizable: true,
            ..Default::default()
        };

        // Open directly via `cx.open_window` (skipping `gpui_base::Root` whose theme plugin
        // paints an opaque `tokens.background` behind translucent views) so DirectComposition
        // renders genuine per-pixel transparency over your sim/desktop!
        let win = cx.open_window(options, move |window, cx| {
            window.set_background_appearance(WindowBackgroundAppearance::Transparent);
            cx.new(|cx| SoundOverlayView::new(backend.clone(), cx))
        });

        cx.spawn(async move |_| {
            let handle = win.await?;
            Ok(handle.into())
        })
    }
}

impl Render for SoundOverlayView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snap = self.backend.snapshot.read().clone();
        let meter = snap.audio_meter;
        let batt = snap.headset_battery;
        let hw = snap.hardware;
        let disp = snap.displays;
        let sys = snap.system;
        let (overlay, brand_name) = {
            let s = self.backend.settings.read();
            (s.overlay.clone(), s.brand.brand_name.clone())
        };

        // Keep window dimensions synchronized whenever compact_mode OR any HUD module toggles
        let target_h = overlay.preferred_height();
        let compact_changed = self.last_compact_mode != Some(overlay.compact_mode);
        let height_changed = self
            .last_target_height
            .map(|prev| (prev - target_h).abs() > 1.0)
            .unwrap_or(true);
        if compact_changed || height_changed {
            self.last_compact_mode = Some(overlay.compact_mode);
            self.last_target_height = Some(target_h);
            let w = if overlay.compact_mode { 350.0 } else { 440.0 };
            window.resize(size(px(w), px(target_h)));
        }

        let live_fmt_badge = meter.format.live_playing_badge();
        let ep_spec_badge = meter.format.endpoint_spec_badge();
        let signal_active = meter.format.active_channels_count > 0 || meter.format.is_bitstream;

        let op = overlay.opacity.clamp(0.15, 1.0);
        // Base glass surface alphas tied to the active theme palette; `.opacity(op)` scales the entire overlay uniformly!
        let pal = crate::theme::current_palette();
        let bg = rgba((pal.bg << 8) | 0xEB);
        let card_bg = rgba((pal.surface << 8) | 0xD8);
        let header_bg = rgba((pal.elevated << 8) | 0xF2);
        let sub_bg = rgba((pal.rail << 8) | 0xD8);

        let devices = meter.devices.clone();
        let cur_idx = devices
            .iter()
            .position(|d| d.name == meter.device_name)
            .unwrap_or(0);
        let short_name = meter
            .device_name
            .split(" (")
            .next()
            .unwrap_or(&meter.device_name)
            .to_string();

        // ===================== COMPACT BORDERLESS STRIP MODE =====================
        if overlay.compact_mode {
            let hs_str = match (batt.headset_online, batt.headset_pct, batt.dock_battery_pct) {
                (true, Some(p), Some(d)) => format!("🎧 {p}% · Dock {d}%"),
                (false, _, Some(d)) => format!("🎧 Standby · Dock {d}%"),
                _ => "🎧 --".into(),
            };
            return div()
                .id("sound-overlay-compact")
                .size_full()
                .opacity(op)
                .bg(bg)
                .border_1()
                .border_color(rgba(0xFFF8EB28))
                .rounded(px(9.0))
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                // Top bar: left drag handle separated from clickable Expand & Close buttons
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
                                .h(px(22.0))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text())
                                .window_control_area(WindowControlArea::Drag)
                                .child(hs_str)
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_color(if signal_active { T::ok() } else { T::muted() })
                                        .child(format!("● {live_fmt_badge}")),
                                )
                                .child(
                                    div()
                                        .text_color(T::accent())
                                        .child(format!(
                                            "FF {}%",
                                            hw.fanatec.ff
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
                                        .id("hud-expand-btn")
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .bg(T::accent_bg())
                                        .border_1()
                                        .border_color(T::accent_border())
                                        .hover(|s| s.bg(T::accent()).text_color(T::cta_text()))
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::accent())
                                        .cursor_pointer()
                                        .child("⤢ Expand")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            let next_h = {
                                                let mut s = this.backend.settings.write();
                                                s.overlay.compact_mode = false;
                                                s.save();
                                                s.overlay.preferred_height()
                                            };
                                            this.last_compact_mode = Some(false);
                                            this.last_target_height = Some(next_h);
                                            window.resize(size(px(440.0), px(next_h)));
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("hud-compact-close-btn")
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .hover(|s| {
                                            s.bg(rgba(0xEF4444AA)).text_color(rgb(0xFFFFFF))
                                        })
                                        .text_size(px(11.0))
                                        .text_color(T::text())
                                        .cursor_pointer()
                                        .child("✕")
                                        .on_click(move |_, window, _| {
                                            window.remove_window();
                                        }),
                                ),
                        ),
                )
                // Clickable LED meter strip (double-click anywhere on meters also expands!)
                .child(
                    div()
                        .id("hud-compact-meters-dblclick")
                        .flex_1()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                            if ev.click_count() >= 2 {
                                let next_h = {
                                    let mut s = this.backend.settings.write();
                                    s.overlay.compact_mode = false;
                                    s.save();
                                    s.overlay.preferred_height()
                                };
                                this.last_compact_mode = Some(false);
                                this.last_target_height = Some(next_h);
                                window.resize(size(px(440.0), px(next_h)));
                                cx.notify();
                            }
                        }))
                        .child(render_led_meters(
                            &meter.channel_labels,
                            &meter.peaks,
                            &meter.peak_holds,
                            14,
                            66.0,
                            true,
                            overlay.db_mode,
                            true,
                        )),
                )
                .into_any_element();
        }

        // ===================== MODULAR COMPONENT TOGGLE STRIP =====================
        let mod_bar = div()
            .px(px(8.0))
            .py(px(5.0))
            .bg(sub_bg)
            .border_b_1()
            .border_color(rgba(0xFFF8EB14))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(hud_mod_pill("hud-mod-audio", "♪ Audio", overlay.show_audio).on_click(
                cx.listener(|this, _, window, cx| {
                    let h = {
                        let mut s = this.backend.settings.write();
                        s.overlay.show_audio = !s.overlay.show_audio;
                        s.save();
                        s.overlay.preferred_height()
                    };
                    this.last_target_height = Some(h);
                    window.resize(size(px(440.0), px(h)));
                    cx.notify();
                }),
            ))
            .child(hud_mod_pill("hud-mod-batt", "⚡ Battery", overlay.show_battery).on_click(
                cx.listener(|this, _, window, cx| {
                    let h = {
                        let mut s = this.backend.settings.write();
                        s.overlay.show_battery = !s.overlay.show_battery;
                        s.save();
                        s.overlay.preferred_height()
                    };
                    this.last_target_height = Some(h);
                    window.resize(size(px(440.0), px(h)));
                    cx.notify();
                }),
            ))
            .child(hud_mod_pill("hud-mod-fanatec", "◎ Fanatec", overlay.show_fanatec).on_click(
                cx.listener(|this, _, window, cx| {
                    let h = {
                        let mut s = this.backend.settings.write();
                        s.overlay.show_fanatec = !s.overlay.show_fanatec;
                        s.save();
                        s.overlay.preferred_height()
                    };
                    this.last_target_height = Some(h);
                    window.resize(size(px(440.0), px(h)));
                    cx.notify();
                }),
            ))
            .child(hud_mod_pill("hud-mod-nv", "▣ NV", overlay.show_nvidia).on_click(
                cx.listener(|this, _, window, cx| {
                    let h = {
                        let mut s = this.backend.settings.write();
                        s.overlay.show_nvidia = !s.overlay.show_nvidia;
                        s.save();
                        s.overlay.preferred_height()
                    };
                    this.last_target_height = Some(h);
                    window.resize(size(px(440.0), px(h)));
                    cx.notify();
                }),
            ))
            .child(hud_mod_pill("hud-mod-apps", "⚡ Apps", overlay.show_apps).on_click(
                cx.listener(|this, _, window, cx| {
                    let h = {
                        let mut s = this.backend.settings.write();
                        s.overlay.show_apps = !s.overlay.show_apps;
                        s.save();
                        s.overlay.preferred_height()
                    };
                    this.last_target_height = Some(h);
                    window.resize(size(px(440.0), px(h)));
                    cx.notify();
                }),
            ))
            .child(hud_mod_pill("hud-mod-health", "♥ Sys", overlay.show_health).on_click(
                cx.listener(|this, _, window, cx| {
                    let h = {
                        let mut s = this.backend.settings.write();
                        s.overlay.show_health = !s.overlay.show_health;
                        s.save();
                        s.overlay.preferred_height()
                    };
                    this.last_target_height = Some(h);
                    window.resize(size(px(440.0), px(h)));
                    cx.notify();
                }),
            ));

        // ===================== MODULAR COMPONENT STACK =====================
        let mut stack = div()
            .id("hud-modules-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(8.0))
            .flex()
            .flex_col()
            .gap(px(7.0));

        // --- MODULE 1: 7.1 WASAPI AUDIO MONITOR ---
        if overlay.show_audio {
            stack = stack.child(
                div()
                    .p(px(8.0))
                    .rounded(px(7.0))
                    .bg(card_bg)
                    .border_1()
                    .border_color(rgba(0xFFF8EB1A))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("hud-cycle-dev")
                                    .px(px(6.0))
                                    .py(px(1.5))
                                    .rounded(px(4.0))
                                    .bg(rgba(0xFFFFFF12))
                                    .hover(|s| s.bg(rgba(0xFFFFFF22)))
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(T::text())
                                    .cursor_pointer()
                                    .child(format!("♪ {short_name} ▾"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !devices.is_empty() {
                                            let next = &devices[(cur_idx + 1) % devices.len()];
                                            this.backend.request_audio_device(Some(next.name.clone()));
                                            cx.notify();
                                        }
                                    })),
                            )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .px(px(6.0))
                                                .py(px(1.5))
                                                .rounded(px(4.0))
                                                .bg(if signal_active { T::ok_bg() } else { rgba(0xFFFFFF10) })
                                                .border_1()
                                                .border_color(if signal_active { T::ok() } else { rgba(0xFFFFFF1C) })
                                                .font_family("Consolas")
                                                .text_size(px(9.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if signal_active { T::ok() } else { T::muted() })
                                                .child(if signal_active {
                                                    format!("● {live_fmt_badge}")
                                                } else {
                                                    "○ Idle".into()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .id("hud-db-btn")
                                                .px(px(5.0))
                                                .py(px(1.5))
                                                .rounded(px(4.0))
                                                .bg(rgba(0xFFFFFF16))
                                                .hover(|s| s.bg(rgba(0xFFFFFF28)))
                                                .text_size(px(9.5))
                                                .text_color(T::text())
                                                .cursor_pointer()
                                                .child(if overlay.db_mode { "dB" } else { "%" })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let mut s = this.backend.settings.write();
                                                    s.overlay.db_mode = !s.overlay.db_mode;
                                                    s.save();
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                    )
                    // Stream codec & channel topology readout row (e.g. `Playing: 2.0 PCM · Output: 7.1 PCM · 48kHz 32f`)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .font_family("Consolas")
                            .text_size(px(9.5))
                            .child(
                                div()
                                    .text_color(if signal_active { T::cyan() } else { T::muted() })
                                    .child(if signal_active {
                                        format!("Stream: {live_fmt_badge} ({} active ch)", meter.format.active_channels_count)
                                    } else {
                                        "Stream: Silent / Idle".into()
                                    }),
                            )
                            .child(
                                div()
                                    .text_color(T::text_sec())
                                    .child(format!("Endpoint: {ep_spec_badge}")),
                            ),
                    )
                    .child(render_led_meters(
                        &meter.channel_labels,
                        &meter.peaks,
                        &meter.peak_holds,
                        14,
                        92.0,
                        false,
                        overlay.db_mode,
                        true,
                    )),
            );
        }

        // --- MODULE 2: HEADSET & DOCK BATTERY (ARCTIS NOVA PRO WIRELESS HID) ---
        if overlay.show_battery {
            let hs_pct = batt.headset_pct.unwrap_or(0);
            let dock_pct = batt.dock_battery_pct.unwrap_or(0);
            let hs_color = if !batt.headset_online {
                T::muted()
            } else if hs_pct <= 25 {
                T::err()
            } else if hs_pct <= 50 {
                T::warn()
            } else {
                T::ok()
            };
            let dock_color = if dock_pct <= 25 {
                T::warn()
            } else {
                T::cyan()
            };

            stack = stack.child(
                div()
                    .p(px(8.0))
                    .rounded(px(7.0))
                    .bg(card_bg)
                    .border_1()
                    .border_color(rgba(0xFFF8EB1A))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.5))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(T::text())
                                    .child(format!("🎧 {}", batt.model)),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(if batt.headset_online { T::ok() } else { T::text_sec() })
                                    .child(if !batt.detected {
                                        "Not Detected"
                                    } else if batt.headset_charging {
                                        "⚡ Charging"
                                    } else if batt.headset_online {
                                        "● 2.4G Wireless"
                                    } else {
                                        "Standby"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(hud_batt_bar(
                                "Headset",
                                if batt.headset_online {
                                    format!("{hs_pct}%")
                                } else {
                                    "Standby".into()
                                },
                                if batt.headset_online { hs_pct as f32 / 100.0 } else { 0.0 },
                                hs_color,
                            ))
                            .child(hud_batt_bar(
                                "Dock Spare",
                                if batt.dock_battery_pct.is_some() {
                                    format!("{dock_pct}%")
                                } else {
                                    "N/A".into()
                                },
                                dock_pct as f32 / 100.0,
                                dock_color,
                            )),
                    )
                    .when(!snap.peripherals_battery.devices.is_empty(), |d| {
                        let mut prow = div()
                            .pt(px(4.0))
                            .border_t_1()
                            .border_color(rgba(0xFFFFFF12))
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0));
                        for pd in snap.peripherals_battery.devices.iter().take(4) {
                            let pcol = if pd.battery_pct.map(|p| p <= 20).unwrap_or(false) && !pd.charging {
                                T::warn()
                            } else if pd.battery_pct.is_some() {
                                T::ok()
                            } else {
                                T::text_sec()
                            };
                            prow = prow.child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(9.0))
                                    .text_color(pcol)
                                    .child(format!("{} {}", pd.name, pd.status_text)),
                            );
                        }
                        d.child(prow)
                    }),
            );
        }

        // --- MODULE 3: FANATEC PROFILE SETTINGS & QUICK TUNE ---
        if overlay.show_fanatec {
            let f = &hw.fanatec;
            let slot = match f.setup_index {
                1..=6 => crate::backend::fanatec_hid_tuning::slot_index_to_label(f.setup_index).to_string(),
                _ => "Active".into(),
            };
            let sen_s = if f.sen == 0 { "AUTO".into() } else { format!("{}°", f.sen) };
            let ffs_s = if f.ffs == 0 { "LIN" } else { "PEAK" };

            let mut slot_pills = div().flex().flex_wrap().items_center().gap(px(3.0));
            for s_idx in 1u8..=6 {
                let s_lbl = crate::backend::fanatec_hid_tuning::slot_index_to_label(s_idx);
                let active = f.setup_index == s_idx;
                slot_pills = slot_pills.child(
                    div()
                        .id(SharedString::from(format!("hud-fslot-{s_idx}")))
                        .px(px(5.0))
                        .py(px(1.5))
                        .rounded(px(3.5))
                        .bg(if active { T::accent_cta() } else { rgba(0xFFFFFF12) })
                        .border_1()
                        .border_color(if active { T::accent() } else { rgba(0xFFFFFF1A) })
                        .hover(|s| s.bg(rgba(0xFF6B0055)))
                        .text_size(px(9.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if active { rgb(0xFFFFFF) } else { T::text_sec() })
                        .cursor_pointer()
                        .child(s_lbl)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.backend.request_fanatec_select_slot(s_idx);
                            cx.notify();
                        })),
                );
            }

            stack = stack.child(
                div()
                    .p(px(8.0))
                    .rounded(px(7.0))
                    .bg(card_bg)
                    .border_1()
                    .border_color(rgba(0xFFF8EB1A))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.5))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(T::text())
                                    .child(format!(
                                        "◎ Fanatec {} · {} ({:.0} Nm)",
                                        if f.connected { "DD2" } else { "Offline" },
                                        slot,
                                        f.max_torque_nm
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child({
                                        let cs_on = self.backend.settings.read().childsafe.enabled;
                                        div()
                                            .id("hud-childsafe-btn")
                                            .px(px(5.0))
                                            .py(px(1.5))
                                            .rounded(px(3.5))
                                            .bg(if cs_on { T::warn_bg() } else { rgba(0xFFFFFF10) })
                                            .border_1()
                                            .border_color(if cs_on { T::warn() } else { rgba(0xFFFFFF1A) })
                                            .font_family("Consolas")
                                            .text_size(px(9.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if cs_on { T::warn() } else { T::text_sec() })
                                            .cursor_pointer()
                                            .child(if cs_on { "🛡 1Nm ON" } else { "🛡 1Nm" })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let on = this.backend.settings.read().childsafe.enabled;
                                                if on {
                                                    this.backend.disable_childsafe_lock();
                                                } else {
                                                    this.backend.enable_childsafe_lock();
                                                }
                                                cx.notify();
                                            }))
                                    })
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(10.0))
                                            .text_color(T::cyan())
                                            .child(format!(
                                                "{:+.0}° · G:{}",
                                                hw.steer_deg, hw.moza_shifter_gear
                                            )),
                                    ),
                            ),
                    )
                    .child(slot_pills)
                    .child(
                        div()
                            .font_family("Consolas")
                            .flex()
                            .flex_wrap()
                            .gap(px(4.0))
                            .text_size(px(9.5))
                            .child(hud_kv_chip("SEN", &sen_s, T::accent()))
                            .child(hud_kv_chip("FF", &format!("{}%", f.ff), T::accent()))
                            .child(hud_kv_chip("FFS", ffs_s, T::cyan()))
                            .child(hud_kv_chip("NDP", &format!("{}", f.ndp), T::text()))
                            .child(hud_kv_chip("NFR", &format!("{}", f.nfr), T::text()))
                            .child(hud_kv_chip("INT", &format!("{}", f.int_val), T::cyan()))
                            .child(hud_kv_chip("FEI", &format!("{}", f.fei), T::text()))
                            .child(hud_kv_chip("BRF", &format!("{}%", f.brf), T::err())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.0))
                                    .child(hud_action_btn("hud-ff-dn", "FF−").on_click(cx.listener(
                                        |this, _, _, cx| {
                                            let v = this.backend.snapshot.read().hardware.fanatec.ff.saturating_sub(5);
                                            this.backend.request_fanatec_param(0x02, 2, v as i32, "FF");
                                            cx.notify();
                                        },
                                    )))
                                    .child(hud_action_btn("hud-ff-up", "FF+").on_click(cx.listener(
                                        |this, _, _, cx| {
                                            let v = (this.backend.snapshot.read().hardware.fanatec.ff + 5).min(100);
                                            this.backend.request_fanatec_param(0x02, 2, v as i32, "FF");
                                            cx.notify();
                                        },
                                    )))
                                    .child(hud_action_btn("hud-ndp-dn", "NDP−").on_click(cx.listener(
                                        |this, _, _, cx| {
                                            let v = this.backend.snapshot.read().hardware.fanatec.ndp.saturating_sub(5);
                                            this.backend.request_fanatec_param(0x0B, 11, v as i32, "NDP");
                                            cx.notify();
                                        },
                                    )))
                                    .child(hud_action_btn("hud-ndp-up", "NDP+").on_click(cx.listener(
                                        |this, _, _, cx| {
                                            let v = (this.backend.snapshot.read().hardware.fanatec.ndp + 5).min(100);
                                            this.backend.request_fanatec_param(0x0B, 11, v as i32, "NDP");
                                            cx.notify();
                                        },
                                    )))
                                    .child(hud_action_btn("hud-brf-dn", "BRF−").on_click(cx.listener(
                                        |this, _, _, cx| {
                                            let v = this.backend.snapshot.read().hardware.fanatec.brf.saturating_sub(5);
                                            this.backend.request_fanatec_raw(13, v, "BRF");
                                            cx.notify();
                                        },
                                    )))
                                    .child(hud_action_btn("hud-brf-up", "BRF+").on_click(cx.listener(
                                        |this, _, _, cx| {
                                            let v = (this.backend.snapshot.read().hardware.fanatec.brf + 5).min(100);
                                            this.backend.request_fanatec_raw(13, v, "BRF");
                                            cx.notify();
                                        },
                                    )))
                                    .child(hud_action_btn("hud-ffs-tog", ffs_s).on_click(cx.listener(
                                        |this, _, _, cx| {
                                            let next = if this.backend.snapshot.read().hardware.fanatec.ffs == 0 { 1 } else { 0 };
                                            this.backend.request_fanatec_param(0x05, 5, next, "FFS");
                                            cx.notify();
                                        },
                                    ))),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(9.5))
                                    .text_color(T::text_sec())
                                    .child(format!(
                                        "T{:.0} B{:.0} C{:.0} H{:.0}",
                                        hw.throttle_pct,
                                        hw.brake_pct,
                                        hw.clutch_pct,
                                        hw.moza_hb_out * 100.0
                                    )),
                            ),
                    ),
            );
        }

        // --- MODULE 4: NVIDIA DISPLAY & SURROUND QUICK SWITCHER ---
        if overlay.show_nvidia {
            let live_summary = disp
                .live_displays
                .first()
                .map(|d| format!("{}×{} @ {}Hz", d.width, d.height, d.refresh_hz))
                .unwrap_or_else(|| "No display".into());

            let mut prof_btns = div().flex().flex_wrap().gap(px(4.0));
            for (idx, p) in disp.saved_profiles.iter().take(4).enumerate() {
                let p_apply = p.clone();
                let p_name = p.name.clone();
                let is_active = disp.active_profile_name.as_deref() == Some(p.name.as_str());
                let res_hint = p
                    .expected_displays
                    .first()
                    .map(|d| format!("{}×{}@{}", d.width, d.height, d.refresh_hz))
                    .unwrap_or_default();
                prof_btns = prof_btns.child(
                    div()
                        .id(SharedString::from(format!("hud-nv-prof-{idx}")))
                        .px(px(7.0))
                        .py(px(3.0))
                        .rounded(px(4.0))
                        .bg(if is_active { T::accent_bg() } else { rgba(0xFFFFFF12) })
                        .border_1()
                        .border_color(if is_active { T::accent() } else { rgba(0xFFFFFF1C) })
                        .hover(|s| s.bg(rgba(0xFF6B0044)))
                        .text_size(px(9.5))
                        .text_color(if is_active { T::accent() } else { T::text() })
                        .cursor_pointer()
                        .child(format!("▶ {} ({})", p.name, res_hint))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            {
                                let mut s = this.backend.settings.write();
                                s.active_display_profile = Some(p_name.clone());
                                s.save();
                            }
                            match nvidia_surround::apply_display_profile(&p_apply) {
                                Ok(m) => this.backend.set_toast(m),
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        })),
                );
            }

            stack = stack.child(
                div()
                    .p(px(8.0))
                    .rounded(px(7.0))
                    .bg(card_bg)
                    .border_1()
                    .border_color(rgba(0xFFF8EB1A))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.5))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(T::text())
                                    .child(format!(
                                        "▣ {} · {live_summary}",
                                        disp.gpu_name.replace("NVIDIA GeForce ", "")
                                    )),
                            )
                            .child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(if disp.compliant { T::ok_bg() } else { T::warn_bg() })
                                    .text_size(px(9.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if disp.compliant { T::ok() } else { T::warn() })
                                    .child(if disp.compliant { "● OK" } else { "▲ DRIFT" }),
                            ),
                    )
                    .child(prof_btns),
            );
        }

        // --- MODULE 5: QUICK LAUNCH / QUICK RESTART APPS (BACKGROUND MINIMIZED) ---
        if overlay.show_apps {
            let apps_list = sys.apps.clone();
            let stopped_apps: Vec<_> = apps_list
                .iter()
                .filter(|a| a.enabled && !a.running && !a.launch_path.is_empty())
                .cloned()
                .collect();

            let mut app_grid = div().flex().flex_wrap().gap(px(4.0));
            for (idx, app) in apps_list.iter().enumerate() {
                let app_launch = app.clone();
                let app_restart = app.clone();
                let has_exe = !app.launch_path.is_empty() && std::path::Path::new(&app.launch_path).exists();
                let is_running = app.running;

                app_grid = app_grid.child(
                    div()
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(4.5))
                        .bg(if is_running { rgba(0x22C55E1A) } else { rgba(0xFFFFFF0E) })
                        .border_1()
                        .border_color(if is_running { rgba(0x22C55E55) } else { rgba(0xFFFFFF18) })
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(9.5))
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(if is_running { T::ok() } else { T::muted() }),
                        )
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if is_running { T::text() } else { T::text_sec() })
                                .child(app.short_name.clone()),
                        )
                        .when(has_exe, |d| {
                            if is_running {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("hud-app-rst-{idx}")))
                                        .px(px(4.5))
                                        .py(px(1.0))
                                        .rounded(px(3.0))
                                        .bg(rgba(0xFF6B0033))
                                        .hover(|s| s.bg(rgba(0xFF6B0088)))
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::accent())
                                        .cursor_pointer()
                                        .child("↻")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            match system_health::restart_app_minimized(&app_restart) {
                                                Ok(m) => this.backend.set_toast(m),
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        })),
                                )
                            } else {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("hud-app-run-{idx}")))
                                        .px(px(4.5))
                                        .py(px(1.0))
                                        .rounded(px(3.0))
                                        .bg(rgba(0x22C55E33))
                                        .hover(|s| s.bg(rgba(0x22C55E88)))
                                        .text_size(px(9.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::ok())
                                        .cursor_pointer()
                                        .child("▶")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            match system_health::launch_app_minimized(
                                                &app_launch.launch_path,
                                                &app_launch.launch_args,
                                                &app_launch.process_name,
                                            ) {
                                                Ok(m) => this.backend.set_toast(m),
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        })),
                                )
                            }
                        }),
                );
            }

            stack = stack.child(
                div()
                    .p(px(8.0))
                    .rounded(px(7.0))
                    .bg(card_bg)
                    .border_1()
                    .border_color(rgba(0xFFF8EB1A))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(10.0))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(T::text())
                                    .child("⚡ Quick Launch / Restart (Minimized)"),
                            )
                            .when(!stopped_apps.is_empty(), |d| {
                                let to_start = stopped_apps.clone();
                                d.child(
                                    hud_action_btn("hud-start-stopped", "▶ Start Missing").on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            let mut launched = 0usize;
                                            for a in &to_start {
                                                if system_health::launch_app_minimized(
                                                    &a.launch_path,
                                                    &a.launch_args,
                                                    &a.process_name,
                                                )
                                                .is_ok()
                                                {
                                                    launched += 1;
                                                }
                                            }
                                            this.backend.set_toast(format!(
                                                "Launched {launched} stopped app(s) minimized in background"
                                            ));
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        }),
                                    ),
                                )
                            }),
                    )
                    .child(app_grid),
            );
        }

        // --- MODULE 6: RIG HEALTH & LATENCY STRIP ---
        if overlay.show_health {
            let ir_ping = sys
                .pings
                .iter()
                .find(|p| p.label.contains("iRacing"))
                .and_then(|p| p.latency_ms)
                .map(|m| format!("{m}ms"))
                .unwrap_or_else(|| "--".into());
            stack = stack.child(
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(7.0))
                    .bg(card_bg)
                    .border_1()
                    .border_color(rgba(0xFFF8EB1A))
                    .flex()
                    .items_center()
                    .justify_between()
                    .font_family("Consolas")
                    .text_size(px(10.0))
                    .text_color(T::text_sec())
                    .child(format!(
                        "♥ CPU {:.0}% · RAM {:.1}G · iR {ir_ping}",
                        sys.cpu_pct, sys.ram_used_gb
                    ))
                    .child(
                        div()
                            .text_color(T::ok())
                            .child(format!(
                                "Apps {}/{}",
                                sys.apps.iter().filter(|a| a.enabled && a.running).count(),
                                sys.apps.iter().filter(|a| a.enabled).count()
                            )),
                    ),
            );
        }

        let enabled_count = [
            overlay.show_audio,
            overlay.show_battery,
            overlay.show_fanatec,
            overlay.show_nvidia,
            overlay.show_apps,
            overlay.show_health,
        ]
        .iter()
        .filter(|&&b| b)
        .count();

        if enabled_count == 0 {
            stack = stack.child(
                div()
                    .p(px(14.0))
                    .text_size(px(11.0))
                    .text_color(T::muted())
                    .child("Enable one or more HUD modules above (Audio, Battery, Fanatec, NVIDIA, Health)."),
            );
        }

        // ===================== FULL MODULAR TRANSPARENT OVERLAY WINDOW =====================
        div()
            .id("sound-overlay-full")
            .size_full()
            .opacity(op)
            .bg(bg)
            .border_1()
            .border_color(rgba(0xFFF8EB2C))
            .rounded(px(10.0))
            .flex()
            .flex_col()
            .overflow_hidden()
            // Draggable micro-header
            .child(
                div()
                    .h(px(30.0))
                    .px(px(8.0))
                    .bg(header_bg)
                    .border_b_1()
                    .border_color(rgba(0xFFF8EB1A))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .window_control_area(WindowControlArea::Drag)
                            .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(T::accent()))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child(format!("{brand_name} PITWALL HUD")),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(T::muted())
                                    .child(format!("({enabled_count} active)")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("hud-compact-btn")
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(rgba(0xFFFFFF16))
                                    .hover(|s| s.bg(rgba(0xFFFFFF28)))
                                    .text_size(px(10.5))
                                    .text_color(T::text())
                                    .cursor_pointer()
                                    .child("⇲")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        {
                                            let mut s = this.backend.settings.write();
                                            s.overlay.compact_mode = true;
                                            s.save();
                                        }
                                        this.last_compact_mode = Some(true);
                                        window.resize(size(px(320.0), px(128.0)));
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("hud-close-btn")
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .hover(|s| s.bg(rgba(0xEF4444AA)).text_color(rgb(0xFFFFFF)))
                                    .text_size(px(12.0))
                                    .text_color(T::text())
                                    .cursor_pointer()
                                    .child("✕")
                                    .on_click(move |_, window, _| {
                                        window.remove_window();
                                    }),
                            ),
                    ),
            )
            .child(mod_bar)
            .child(stack)
            // Opacity & modular footer
            .child(
                div()
                    .h(px(26.0))
                    .px(px(10.0))
                    .bg(sub_bg)
                    .border_t_1()
                    .border_color(rgba(0xFFF8EB14))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(10.0))
                    .text_color(T::text_sec())
                    .child(
                        div()
                            .when_some(snap.last_toast.clone(), |d, t| d.text_color(T::cyan()).child(t))
                            .when(snap.last_toast.is_none(), |d| d.child("Drag header · Click pills to toggle modules")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .flex_shrink_0()
                            .child(format!("{}%", (overlay.opacity * 100.0).round() as i32))
                            .child(
                                div()
                                    .id("hud-op-down")
                                    .px(px(5.0))
                                    .rounded(px(3.0))
                                    .bg(rgba(0xFFFFFF18))
                                    .cursor_pointer()
                                    .child("−")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.overlay.opacity = (s.overlay.opacity - 0.1).max(0.15);
                                        s.save();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("hud-op-up")
                                    .px(px(5.0))
                                    .rounded(px(3.0))
                                    .bg(rgba(0xFFFFFF18))
                                    .cursor_pointer()
                                    .child("+")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.overlay.opacity = (s.overlay.opacity + 0.1).min(1.0);
                                        s.save();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}

fn hud_mod_pill(id: &'static str, label: &'static str, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(6.5))
        .py(px(2.5))
        .rounded(px(4.0))
        .bg(if active { T::accent_bg() } else { rgba(0xFFFFFF0C) })
        .border_1()
        .border_color(if active { T::accent() } else { rgba(0xFFFFFF18) })
        .text_size(px(9.5))
        .font_weight(if active { FontWeight::BOLD } else { FontWeight::NORMAL })
        .text_color(if active { T::accent() } else { T::muted() })
        .cursor_pointer()
        .child(label)
}

fn hud_action_btn(id: &'static str, label: &str) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(4.0))
        .bg(rgba(0xFFFFFF16))
        .hover(|s| s.bg(rgba(0xFF6B0044)))
        .text_size(px(9.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(T::text())
        .cursor_pointer()
        .child(label.to_string())
}

fn hud_kv_chip(k: &str, v: &str, color: Rgba) -> Div {
    div()
        .px(px(5.0))
        .py(px(1.5))
        .rounded(px(3.5))
        .bg(rgba(0x00000044))
        .border_1()
        .border_color(rgba(0xFFFFFF14))
        .flex()
        .gap(px(3.0))
        .child(div().text_color(T::muted()).child(k.to_string()))
        .child(div().font_weight(FontWeight::BOLD).text_color(color).child(v.to_string()))
}

fn hud_batt_bar(label: &str, value_str: String, frac: f32, color: Rgba) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(9.5))
                .child(div().text_color(T::text_sec()).child(label.to_string()))
                .child(div().font_weight(FontWeight::BOLD).text_color(color).child(value_str)),
        )
        .child(
            div()
                .w_full()
                .h(px(6.0))
                .rounded(px(3.0))
                .bg(rgba(0x00000066))
                .overflow_hidden()
                .child(div().h_full().w(relative(frac.clamp(0.0, 1.0))).bg(color)),
        )
}

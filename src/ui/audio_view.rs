use crate::backend::audio_sonar;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, render_led_meters, sim_badge, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_audio(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let snap = shell.backend.snapshot.read().clone();
    let (overlay, osd, sonar_auto) = {
        let s = shell.backend.settings.read();
        (s.overlay.clone(), s.osd.clone(), s.sonar_auto_route.clone())
    };
    let sonar = &snap.sonar;
    let meter = &snap.audio_meter;
    let simhub = &snap.simhub;
    let batt = &snap.headset_battery;

    // Device list buttons for monitoring / speaker tests
    let mut dev_list = div().flex().flex_wrap().gap(px(6.0));
    for (i, d) in meter.devices.iter().enumerate() {
        let active = d.name == meter.device_name;
        let dname = d.name.clone();
        let short = d.name.split(" (").next().unwrap_or(&d.name).to_string();
        dev_list = dev_list.child(
            div()
                .id(SharedString::from(format!("aud-dev-{i}")))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(5.0))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .text_size(px(11.0))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .cursor_pointer()
                .child(format!("{short} ({}ch)", d.channel_count))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.backend.request_audio_device(Some(dname.clone()));
                    cx.notify();
                })),
        );
    }

    // Main Audio 7.1 Surround Speaker Test (isolated per-channel on the selected main audio device — NO bass kerb test here!)
    let main_dev_id = meter.device_id.clone();
    let main_dev_name = meter.device_name.clone();
    let speakers = [
        ("FL", 0usize, 330.0f32),
        ("FR", 1, 392.0),
        ("C", 2, 440.0),
        ("LFE", 3, 60.0),
        ("RL", 4, 294.0),
        ("RR", 5, 349.0),
        ("SL", 6, 311.0),
        ("SR", 7, 370.0),
    ];
    let mut spk_grid = div().flex().flex_wrap().gap(px(6.0));
    for (lbl, ch_idx, freq) in speakers {
        let dev_id = main_dev_id.clone();
        let dev_nm = main_dev_name.clone();
        let label_s = lbl.to_string();
        spk_grid = spk_grid.child(
            pill_btn(SharedString::from(format!("spk-test-{ch_idx}")), label_s.clone(), false)
                .on_click(cx.listener(move |this, _, _, cx| {
                    match audio_sonar::play_wasapi_signal(dev_id.clone(), Some(ch_idx), freq, 800, false, 0.35) {
                        Ok(()) => this.backend.set_toast(format!(
                            "Channel test {label_s} ({freq:.0} Hz) → {}",
                            dev_nm.split(" (").next().unwrap_or(&dev_nm)
                        )),
                        Err(e) => this.backend.set_toast(e),
                    }
                    cx.notify();
                })),
        );
    }

    // SimHub Bass Shakers device (strictly routed to SimHub ShakeIt output — NEVER to main headset!)
    // Match exact OutputId GUID first; if Windows re-enumerated the USB soundcard with a new GUID,
    // fall back to matching SimHub's configured friendly name ("Högtalare (USB2.0 Device)") in active WASAPI devices.
    let active_shaker_dev = simhub
        .shaker_device_id
        .as_ref()
        .and_then(|id| meter.devices.iter().find(|d| &d.id == id))
        .or_else(|| {
            simhub.shaker_device_name.as_ref().and_then(|nm| {
                let nl = nm.to_lowercase();
                meter.devices.iter().find(|d| d.name.to_lowercase() == nl || d.name.to_lowercase().contains(&nl))
            })
        })
        .or_else(|| {
            meter.devices.iter().find(|d| {
                let n = d.name.to_lowercase();
                n.contains("usb2.0") || n.contains("shaker") || n.contains("buttkicker") || n.contains("nobsound")
            })
        });

    let shaker_id = active_shaker_dev.map(|d| d.id.clone());
    let shaker_name = active_shaker_dev
        .map(|d| format!("{} ({}ch)", d.name, d.channel_count))
        .or_else(|| simhub.shaker_device_name.clone())
        .unwrap_or_else(|| "SimHub Shaker Output Not Detected".into());
    let shaker_active = active_shaker_dev.is_some();

    let sh_all = shaker_id.clone();
    let sh_l = shaker_id.clone();
    let sh_r = shaker_id.clone();
    let sh_rumble = shaker_id.clone();
    let sh_nm1 = shaker_name.clone();
    let sh_nm2 = shaker_name.clone();
    let sh_nm3 = shaker_name.clone();
    let sh_nm4 = shaker_name.clone();

    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        // Sound Overlay live panel
        .child(modular_card(
            "7.1 Transparent Sound Overlay (WASAPI IAudioMeterInformation)",
            shell.edit_layout,
            div()
                .flex()
                .gap(px(6.0))
                .child(
                    pill_btn(
                        "aud-toggle-compact",
                        if overlay.compact_mode { "Mode: Compact" } else { "Mode: Full" },
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        let mut s = this.backend.settings.write();
                        s.overlay.compact_mode = !s.overlay.compact_mode;
                        s.save();
                        cx.notify();
                    })),
                )
                .child(
                    pill_btn("aud-pop-overlay", "◰ Open Transparent Overlay", true).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.toggle_sound_overlay(cx);
                        }),
                    ),
                ),
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(dev_list)
                .child(render_led_meters(
                    &meter.channel_labels,
                    &meter.peaks,
                    &meter.peak_holds,
                    18,
                    104.0,
                    false,
                    overlay.db_mode,
                    true,
                )),
        ))
        // Bottom 3-column row: Sonar Doctor | 7.1 Surround Speaker Test | SimHub Bass Shakers Kerb Test
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(modular_card(
                    "SteelSeries GG / Sonar Doctor",
                    shell.edit_layout,
                    status_pill(sonar.healthy(), "SONAR OK", "CHECK"),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .text_size(px(11.0))
                        .child(sonar_step_row("1. GG coreProps.json", sonar.gg_installed))
                        .child(sonar_step_row("2. Local GG API (6327)", sonar.api_reachable))
                        .child(sonar_step_row("3. Sonar Sub-App Running", sonar.sonar_running && sonar.sonar_ready))
                        .child(sonar_step_row(
                            &format!("4. Stream Routes ({})", sonar.routing_summary.len()),
                            !sonar.routing_summary.is_empty(),
                        ))
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(6.0))
                                .rounded(px(5.0))
                                .bg(T::well())
                                .border_1()
                                .border_color(T::border())
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(T::muted())
                                        .child("Active Sonar Output:"),
                                )
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::accent())
                                        .child(
                                            sonar
                                                .active_game_device_name
                                                .clone()
                                                .unwrap_or_else(|| "Detecting…".into()),
                                        ),
                                ),
                        )
                        .child(
                            pill_btn(
                                "sonar-auto-fallback",
                                if sonar_auto.enabled {
                                    "✓ Auto Headset ON → Speakers Fallback"
                                } else {
                                    "○ Auto Headset → Speakers Fallback (OFF)"
                                },
                                sonar_auto.enabled,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let enabled = {
                                    let mut s = this.backend.settings.write();
                                    s.sonar_auto_route.enabled = !s.sonar_auto_route.enabled;
                                    s.save();
                                    s.sonar_auto_route.enabled
                                };
                                *this.backend.sonar_override_state.write() = None;
                                this.backend.set_toast(if enabled {
                                    "Auto Headset Priority enabled (Arctis Nova ON → Headset, OFF → Speakers)"
                                } else {
                                    "Auto Headset Priority disabled"
                                });
                                cx.notify();
                            })),
                        )
                        .when_some(sonar.error.clone(), |d, err| {
                            d.child(div().text_size(px(10.5)).text_color(T::warn()).child(err))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.0))
                                .pt(px(2.0))
                                .child(
                                    pill_btn("sonar-reroute", "🎧 Use Headset", true).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.backend.request_sonar_route_headset();
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    pill_btn("sonar-speakers", "🔊 Use Speakers", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.backend.request_sonar_route_speakers();
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    pill_btn("sonar-restart", "Restart GG", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let res = audio_sonar::restart_steelseries_gg();
                                            this.backend.set_toast(match res {
                                                Ok(m) => m,
                                                Err(e) => e,
                                            });
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        ),
                )))
                .child(div().flex_1().child(modular_card(
                    "7.1 Surround Speaker Test (Main Audio)",
                    shell.edit_layout,
                    div().text_size(px(10.0)).text_color(T::muted()).child("Per-Channel Isolated"),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(T::text_sec())
                                .child(format!(
                                    "Target: {} — plays exclusively to the selected channel.",
                                    meter.device_name
                                )),
                        )
                        .child(spk_grid),
                )))
                .child(div().flex_1().child(modular_card(
                    "SimHub Bass Shakers (Kerb Test)",
                    shell.edit_layout,
                    status_pill(shaker_active, "SHAKER READY", "OFFLINE"),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .p(px(7.0))
                                .rounded(px(5.0))
                                .bg(T::elevated())
                                .border_1()
                                .border_color(if shaker_active { T::ok() } else { T::warn() })
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .child(sim_badge("SimHub"))
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::text())
                                        .child(shaker_name),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(T::text_sec())
                                .child("Routes 42 Hz kerb-slat bursts directly to your SimHub ShakeIt output device (never to main audio)."),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .child(
                                    pill_btn("shaker-kerb-left", "Left Kerb", false).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            if let Some(id) = &sh_l {
                                                let _ = audio_sonar::play_wasapi_signal(id.clone(), Some(0), 42.0, 1800, true, 0.85);
                                                this.backend.set_toast(format!("Left kerb 42Hz → {sh_nm2}"));
                                            } else {
                                                this.backend.set_toast("SimHub shaker output not found");
                                            }
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    pill_btn("shaker-kerb-right", "Right Kerb", false).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            if let Some(id) = &sh_r {
                                                let _ = audio_sonar::play_wasapi_signal(id.clone(), Some(1), 42.0, 1800, true, 0.85);
                                                this.backend.set_toast(format!("Right kerb 42Hz → {sh_nm3}"));
                                            } else {
                                                this.backend.set_toast("SimHub shaker output not found");
                                            }
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    pill_btn("shaker-rumble", "40Hz Rumble", false).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            if let Some(id) = &sh_rumble {
                                                let _ = audio_sonar::play_wasapi_signal(id.clone(), None, 40.0, 2000, false, 0.80);
                                                this.backend.set_toast(format!("40Hz rumble → {sh_nm4}"));
                                            } else {
                                                this.backend.set_toast("SimHub shaker output not found");
                                            }
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        )
                        .child(
                            pill_btn("shaker-kerb-burst", "〰 Kerb-Strike Test on SimHub Shakers (42Hz)", true)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(id) = &sh_all {
                                        let _ = audio_sonar::play_wasapi_signal(id.clone(), None, 42.0, 1800, true, 0.85);
                                        this.backend.set_toast(format!("42Hz kerb-strike bursts → {sh_nm1}"));
                                    } else {
                                        this.backend.set_toast("SimHub shaker output not found — check ShakeIt device");
                                    }
                                    cx.notify();
                                })),
                        ),
                ))),
        )
        .child(modular_card(
            "Modular Pitwall Overlay Components & Wireless Headset Battery",
            shell.edit_layout,
            status_pill(batt.detected, &batt.status_label, "NO WIRELESS HEADSET"),
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(T::text_sec())
                                .child("Active HUD Modules:"),
                        )
                        .child(
                            pill_btn("aud-ov-audio", if overlay.show_audio { "✓ 7.1 Audio" } else { "7.1 Audio" }, overlay.show_audio)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.overlay.show_audio = !s.overlay.show_audio;
                                    s.save();
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn("aud-ov-batt", if overlay.show_battery { "✓ Headset Battery" } else { "Headset Battery" }, overlay.show_battery)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.overlay.show_battery = !s.overlay.show_battery;
                                    s.save();
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn("aud-ov-fanatec", if overlay.show_fanatec { "✓ Fanatec Profile" } else { "Fanatec Profile" }, overlay.show_fanatec)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.overlay.show_fanatec = !s.overlay.show_fanatec;
                                    s.save();
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn("aud-ov-nv", if overlay.show_nvidia { "✓ NVIDIA Profiles" } else { "NVIDIA Profiles" }, overlay.show_nvidia)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.overlay.show_nvidia = !s.overlay.show_nvidia;
                                    s.save();
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn("aud-ov-apps", if overlay.show_apps { "✓ Quick Apps" } else { "Quick Apps" }, overlay.show_apps)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.overlay.show_apps = !s.overlay.show_apps;
                                    s.save();
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn("aud-ov-health", if overlay.show_health { "✓ Rig Health" } else { "Rig Health" }, overlay.show_health)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.overlay.show_health = !s.overlay.show_health;
                                    s.save();
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn("aud-osd-toggle", if osd.enabled { "✓ Live OSD Popups" } else { "Live OSD Popups" }, osd.enabled)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.osd.enabled = !s.osd.enabled;
                                    s.save();
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn("aud-osd-test", "🔔 Test Volume OSD", false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.backend.trigger_test_volume_osd();
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    pill_btn(
                        "aud-pop-modular-hud",
                        if shell.has_overlay() { "Hide Pitwall HUD" } else { "◰ Open Modular HUD" },
                        true,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_sound_overlay(cx);
                    })),
                ),
        ))
}

fn sonar_step_row(label: &str, ok: bool) -> Div {
    div()
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(5.0))
        .bg(T::elevated())
        .border_1()
        .border_color(T::border())
        .flex()
        .items_center()
        .justify_between()
        .child(label.to_string())
        .child(
            div()
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if ok { T::ok() } else { T::muted() })
                .child(if ok { "✓ PASS" } else { "○ CHECK" }),
        )
}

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
                    {
                        let sh_cfg = simhub.shaker_config.clone();
                        let direct_mode = shell.shaker_direct_mode;
                        let direct_pct = shell.shaker_direct_level_pct.clamp(5, 85);
                        let simhub_eff_pct = sh_cfg.summary_effective_pct();
                        let simhub_freq = sh_cfg.kerb_freq_hz;
                        let active_freq = if direct_mode { 42.0 } else { simhub_freq };

                        let sh_cfg_l = sh_cfg.clone();
                        let sh_cfg_r = sh_cfg.clone();
                        let sh_cfg_rum = sh_cfg.clone();
                        let sh_cfg_all = sh_cfg.clone();

                        let mut level_presets = div().flex().flex_wrap().items_center().gap(px(4.0));
                        for pct in [10u8, 20, 35, 50, 75] {
                            let active = direct_pct == pct;
                            level_presets = level_presets.child(
                                pill_btn(
                                    SharedString::from(format!("shaker-lvl-{pct}")),
                                    format!("{pct}%"),
                                    active,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shaker_direct_level_pct = pct;
                                    this.shaker_direct_mode = true;
                                    cx.notify();
                                })),
                            );
                        }

                        div()
                            .flex()
                            .flex_col()
                            .gap(px(7.0))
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
                            // Mode Switcher: SimHub Profile Settings vs Direct Device (20% safe default)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        pill_btn(
                                            "shaker-mode-simhub",
                                            format!("SimHub Profile ({:.0}%)", simhub_eff_pct),
                                            !direct_mode,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.shaker_direct_mode = false;
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        pill_btn(
                                            "shaker-mode-direct",
                                            format!("Direct Device ({direct_pct}%)"),
                                            direct_mode,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.shaker_direct_mode = true;
                                            cx.notify();
                                        })),
                                    ),
                            )
                            // Active Mode Details / Temporary Direct Level Adjuster
                            .child(if !direct_mode {
                                div()
                                    .px(px(8.0))
                                    .py(px(6.0))
                                    .rounded(px(5.0))
                                    .bg(T::well())
                                    .border_1()
                                    .border_color(if sh_cfg.is_muted { T::warn() } else { T::border() })
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(10.0))
                                            .text_color(if sh_cfg.is_muted { T::warn() } else { T::accent() })
                                            .child(if sh_cfg.is_muted {
                                                format!(
                                                    "🔇 MUTED in SimHub ({}) — unmute or switch to Direct Device",
                                                    sh_cfg.profile_name
                                                )
                                            } else {
                                                format!(
                                                    "SimHub {} · Global {:.0}% · {} · {:.0} Hz",
                                                    sh_cfg.profile_name,
                                                    sh_cfg.global_gain_pct,
                                                    sh_cfg.channel_summary_text(),
                                                    simhub_freq
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(9.5))
                                            .text_color(T::muted())
                                            .child(format!(
                                                "Plays at SimHub's configured Global × Channel volume (~{:.0}% effective, never 100%).",
                                                simhub_eff_pct
                                            )),
                                    )
                            } else {
                                div()
                                    .px(px(8.0))
                                    .py(px(6.0))
                                    .rounded(px(5.0))
                                    .bg(T::well())
                                    .border_1()
                                    .border_color(if direct_pct > 50 { T::warn() } else { T::border() })
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .font_family("Consolas")
                                                    .text_size(px(10.0))
                                                    .text_color(if direct_pct > 50 { T::warn() } else { T::text_sec() })
                                                    .child(if direct_pct > 50 {
                                                        format!("⚠ Temporary Direct Level: {direct_pct}% (resets to 20%)")
                                                    } else {
                                                        format!("Direct Level: {direct_pct}% (temporary · resets to 20%)")
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(3.0))
                                                    .child(pill_btn("shaker-lvl-dn", "−5%", false).on_click(
                                                        cx.listener(|this, _, _, cx| {
                                                            this.shaker_direct_level_pct =
                                                                this.shaker_direct_level_pct.saturating_sub(5).max(5);
                                                            cx.notify();
                                                        }),
                                                    ))
                                                    .child(pill_btn("shaker-lvl-up", "+5%", false).on_click(
                                                        cx.listener(|this, _, _, cx| {
                                                            this.shaker_direct_level_pct =
                                                                (this.shaker_direct_level_pct + 5).min(85);
                                                            cx.notify();
                                                        }),
                                                    )),
                                            ),
                                    )
                                    .child(level_presets)
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .child(
                                        pill_btn("shaker-kerb-left", "Left Kerb", false).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                let Some(id) = &sh_l else {
                                                    this.backend.set_toast("SimHub shaker output not found");
                                                    cx.notify();
                                                    return;
                                                };
                                                let (gain, mode_tag) = if direct_mode {
                                                    (direct_pct as f32 / 100.0, format!("Direct {direct_pct}%"))
                                                } else if sh_cfg_l.is_muted {
                                                    this.backend.set_toast("SimHub ShakeIt is MUTED — unmute in SimHub or use Direct Device");
                                                    cx.notify();
                                                    return;
                                                } else {
                                                    let g = sh_cfg_l.effective_channel_gain(0);
                                                    (g, format!("SimHub {:.0}%", g * 100.0))
                                                };
                                                let _ = audio_sonar::play_wasapi_signal(
                                                    id.clone(),
                                                    Some(0),
                                                    active_freq,
                                                    1500,
                                                    true,
                                                    gain,
                                                );
                                                this.backend.set_toast(format!(
                                                    "Left kerb {:.0}Hz @ {mode_tag} → {sh_nm2}",
                                                    active_freq
                                                ));
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        pill_btn("shaker-kerb-right", "Right Kerb", false).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                let Some(id) = &sh_r else {
                                                    this.backend.set_toast("SimHub shaker output not found");
                                                    cx.notify();
                                                    return;
                                                };
                                                let (gain, mode_tag) = if direct_mode {
                                                    (direct_pct as f32 / 100.0, format!("Direct {direct_pct}%"))
                                                } else if sh_cfg_r.is_muted {
                                                    this.backend.set_toast("SimHub ShakeIt is MUTED — unmute in SimHub or use Direct Device");
                                                    cx.notify();
                                                    return;
                                                } else {
                                                    let g = sh_cfg_r.effective_channel_gain(1);
                                                    (g, format!("SimHub {:.0}%", g * 100.0))
                                                };
                                                let _ = audio_sonar::play_wasapi_signal(
                                                    id.clone(),
                                                    Some(1),
                                                    active_freq,
                                                    1500,
                                                    true,
                                                    gain,
                                                );
                                                this.backend.set_toast(format!(
                                                    "Right kerb {:.0}Hz @ {mode_tag} → {sh_nm3}",
                                                    active_freq
                                                ));
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        pill_btn("shaker-rumble", "40Hz Rumble", false).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                let Some(id) = &sh_rumble else {
                                                    this.backend.set_toast("SimHub shaker output not found");
                                                    cx.notify();
                                                    return;
                                                };
                                                if direct_mode {
                                                    let g = direct_pct as f32 / 100.0;
                                                    let _ = audio_sonar::play_wasapi_signal(
                                                        id.clone(),
                                                        None,
                                                        40.0,
                                                        1800,
                                                        false,
                                                        g,
                                                    );
                                                    this.backend.set_toast(format!(
                                                        "40Hz rumble @ Direct {direct_pct}% → {sh_nm4}"
                                                    ));
                                                } else if sh_cfg_rum.is_muted {
                                                    this.backend.set_toast("SimHub ShakeIt is MUTED — unmute in SimHub or use Direct Device");
                                                } else {
                                                    let gains = sh_cfg_rum.all_channel_gains();
                                                    let _ = audio_sonar::play_wasapi_signal_gains(
                                                        id.clone(),
                                                        Some(gains),
                                                        40.0,
                                                        1800,
                                                        false,
                                                        sh_cfg_rum.summary_effective_pct() / 100.0,
                                                    );
                                                    this.backend.set_toast(format!(
                                                        "40Hz rumble @ SimHub {:.0}% → {sh_nm4}",
                                                        sh_cfg_rum.summary_effective_pct()
                                                    ));
                                                }
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            )
                            .child(
                                pill_btn(
                                    "shaker-kerb-burst",
                                    if direct_mode {
                                        format!("〰 Direct Kerb Test ({direct_pct}% · 42Hz)")
                                    } else {
                                        format!(
                                            "〰 SimHub Kerb Test (~{:.0}% · {:.0}Hz)",
                                            simhub_eff_pct, simhub_freq
                                        )
                                    },
                                    true,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let Some(id) = &sh_all else {
                                        this.backend.set_toast("SimHub shaker output not found — check ShakeIt device");
                                        cx.notify();
                                        return;
                                    };
                                    if direct_mode {
                                        let g = direct_pct as f32 / 100.0;
                                        let _ = audio_sonar::play_wasapi_signal(
                                            id.clone(),
                                            None,
                                            42.0,
                                            1600,
                                            true,
                                            g,
                                        );
                                        this.backend.set_toast(format!(
                                            "Direct kerb 42Hz @ {direct_pct}% → {sh_nm1}"
                                        ));
                                    } else if sh_cfg_all.is_muted {
                                        this.backend.set_toast("SimHub ShakeIt is MUTED — unmute in SimHub or switch to Direct Device");
                                    } else {
                                        let gains = sh_cfg_all.all_channel_gains();
                                        let _ = audio_sonar::play_wasapi_signal_gains(
                                            id.clone(),
                                            Some(gains),
                                            simhub_freq,
                                            1600,
                                            true,
                                            sh_cfg_all.summary_effective_pct() / 100.0,
                                        );
                                        this.backend.set_toast(format!(
                                            "SimHub kerb {:.0}Hz @ {:.0}% (Global {:.0}% × Ch) → {sh_nm1}",
                                            simhub_freq,
                                            sh_cfg_all.summary_effective_pct(),
                                            sh_cfg_all.global_gain_pct
                                        ));
                                    }
                                    cx.notify();
                                })),
                            )
                    },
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

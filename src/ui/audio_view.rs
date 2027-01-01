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

    let shaker_id = active_shaker_dev
        .map(|d| d.id.clone())
        .or_else(|| simhub.shaker_health.resolved_device_id.clone())
        .or_else(|| simhub.shaker_device_id.clone());
    let shaker_hint = simhub.shaker_device_name.clone();
    let shaker_name = active_shaker_dev
        .map(|d| format!("{} ({}ch)", d.name, d.channel_count))
        .or_else(|| simhub.shaker_device_name.clone())
        .unwrap_or_else(|| "SimHub Shaker Output Not Detected".into());
    let shaker_active = active_shaker_dev.is_some();

    let sh_all = shaker_id.clone();
    let sh_l = shaker_id.clone();
    let sh_r = shaker_id.clone();
    let sh_rumble = shaker_id.clone();
    let sh_hint_all = shaker_hint.clone();
    let sh_hint_l = shaker_hint.clone();
    let sh_hint_r = shaker_hint.clone();
    let sh_hint_rum = shaker_hint;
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
                .items_center()
                .gap(px(6.0))
                .child({
                    let playing = meter.format.active_channels_count > 0 || meter.format.is_bitstream;
                    div()
                        .px(px(8.0))
                        .py(px(2.5))
                        .rounded(px(999.0))
                        .bg(if playing { T::ok_bg() } else { T::elevated() })
                        .border_1()
                        .border_color(if playing { T::ok() } else { T::border() })
                        .font_family("Consolas")
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if playing { T::ok() } else { T::muted() })
                        .child(if playing {
                            format!("● Playing: {}", meter.format.live_playing_badge())
                        } else {
                            "○ Idle".into()
                        })
                })
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(2.5))
                        .rounded(px(999.0))
                        .bg(T::well())
                        .border_1()
                        .border_color(T::border())
                        .font_family("Consolas")
                        .text_size(px(10.0))
                        .text_color(T::text_sec())
                        .child(meter.format.endpoint_spec_badge()),
                )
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
        // Full-width SteelSeries GG / Sonar 4-Channel Compliance & Backup-Switch Takeover Panel
        .child(render_sonar_compliance_card(shell, &snap, &sonar_auto, cx))
        // Bottom 2-column row: 7.1 Surround Speaker Test | SimHub Bass Shakers Kerb Test
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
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
                                                let res = audio_sonar::play_wasapi_signal_gains_ex(
                                                    id.clone(),
                                                    sh_hint_l.clone(),
                                                    Some(vec![gain, 0.0]),
                                                    active_freq,
                                                    1500,
                                                    true,
                                                    gain,
                                                );
                                                this.backend.set_toast(match res {
                                                    Ok(()) => format!(
                                                        "Left kerb {:.0}Hz @ {mode_tag} → {sh_nm2}",
                                                        active_freq
                                                    ),
                                                    Err(e) => format!("Shaker test failed: {e}"),
                                                });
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
                                                let res = audio_sonar::play_wasapi_signal_gains_ex(
                                                    id.clone(),
                                                    sh_hint_r.clone(),
                                                    Some(vec![0.0, gain]),
                                                    active_freq,
                                                    1500,
                                                    true,
                                                    gain,
                                                );
                                                this.backend.set_toast(match res {
                                                    Ok(()) => format!(
                                                        "Right kerb {:.0}Hz @ {mode_tag} → {sh_nm3}",
                                                        active_freq
                                                    ),
                                                    Err(e) => format!("Shaker test failed: {e}"),
                                                });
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
                                                    let res = audio_sonar::play_wasapi_signal_gains_ex(
                                                        id.clone(),
                                                        sh_hint_rum.clone(),
                                                        None,
                                                        40.0,
                                                        1800,
                                                        false,
                                                        g,
                                                    );
                                                    this.backend.set_toast(match res {
                                                        Ok(()) => format!(
                                                            "40Hz rumble @ Direct {direct_pct}% → {sh_nm4}"
                                                        ),
                                                        Err(e) => format!("Shaker test failed: {e}"),
                                                    });
                                                } else if sh_cfg_rum.is_muted {
                                                    this.backend.set_toast("SimHub ShakeIt is MUTED — unmute in SimHub or use Direct Device");
                                                } else {
                                                    let gains = sh_cfg_rum.all_channel_gains();
                                                    let res = audio_sonar::play_wasapi_signal_gains_ex(
                                                        id.clone(),
                                                        sh_hint_rum.clone(),
                                                        Some(gains),
                                                        40.0,
                                                        1800,
                                                        false,
                                                        sh_cfg_rum.summary_effective_pct() / 100.0,
                                                    );
                                                    this.backend.set_toast(match res {
                                                        Ok(()) => format!(
                                                            "40Hz rumble @ SimHub {:.0}% → {sh_nm4}",
                                                            sh_cfg_rum.summary_effective_pct()
                                                        ),
                                                        Err(e) => format!("Shaker test failed: {e}"),
                                                    });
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
                                        let res = audio_sonar::play_wasapi_signal_gains_ex(
                                            id.clone(),
                                            sh_hint_all.clone(),
                                            None,
                                            42.0,
                                            1600,
                                            true,
                                            g,
                                        );
                                        this.backend.set_toast(match res {
                                            Ok(()) => format!(
                                                "Direct kerb 42Hz @ {direct_pct}% → {sh_nm1}"
                                            ),
                                            Err(e) => format!("Shaker test failed: {e}"),
                                        });
                                    } else if sh_cfg_all.is_muted {
                                        this.backend.set_toast("SimHub ShakeIt is MUTED — unmute in SimHub or switch to Direct Device");
                                    } else {
                                        let gains = sh_cfg_all.all_channel_gains();
                                        let res = audio_sonar::play_wasapi_signal_gains_ex(
                                            id.clone(),
                                            sh_hint_all.clone(),
                                            Some(gains),
                                            simhub_freq,
                                            1600,
                                            true,
                                            sh_cfg_all.summary_effective_pct() / 100.0,
                                        );
                                        this.backend.set_toast(match res {
                                            Ok(()) => format!(
                                                "SimHub kerb {:.0}Hz @ {:.0}% (Global {:.0}% × Ch) → {sh_nm1}",
                                                simhub_freq,
                                                sh_cfg_all.summary_effective_pct(),
                                                sh_cfg_all.global_gain_pct
                                            ),
                                            Err(e) => format!("Shaker test failed: {e}"),
                                        });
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

fn render_sonar_compliance_card(
    shell: &RigmasterShell,
    snap: &crate::state::SharedSnapshot,
    sonar_auto: &audio_sonar::SonarAutoRouteConfig,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let sonar = &snap.sonar;
    let batt = &snap.headset_battery;
    let drifted_cnt = sonar.drifted_channel_count();

    let resolved_headset =
        audio_sonar::resolve_target_headset_device(sonar_auto, &sonar.physical_outputs);
    let resolved_fallback =
        audio_sonar::resolve_target_fallback_device(sonar_auto, &sonar.physical_outputs);

    // Physical output chips for "Headset ON Device"
    let mut headset_picker = div().flex().flex_wrap().gap(px(4.0));
    for (i, (dev_id, dev_name)) in sonar.physical_outputs.iter().enumerate() {
        let is_selected = resolved_headset
            .as_ref()
            .map(|(rid, _)| rid == dev_id)
            .unwrap_or(false);
        let is_locked = sonar_auto
            .headset_device_id
            .as_deref()
            .map(|id| id == dev_id)
            .unwrap_or(false);
        let id_c = dev_id.clone();
        let nm_c = dev_name.clone();
        let label = if is_locked {
            format!("🔒 {dev_name}")
        } else {
            dev_name.clone()
        };
        headset_picker = headset_picker.child(
            div()
                .id(SharedString::from(format!("sonar-pick-hs-{i}")))
                .px(px(7.0))
                .py(px(3.5))
                .rounded(px(4.0))
                .bg(if is_selected { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if is_selected { T::accent() } else { T::border() })
                .text_size(px(10.0))
                .font_weight(if is_selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if is_selected { T::accent() } else { T::text_sec() })
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.sonar_auto_route.headset_device_id = Some(id_c.clone());
                        s.sonar_auto_route.headset_device_name = Some(nm_c.clone());
                        s.save_with_note(&format!("Locked Sonar Headset ON device → {nm_c}"));
                    }
                    *this.backend.sonar_override_state.write() = None;
                    this.backend.reevaluate_sonar_now();
                    this.backend.set_toast(format!("Headset ON device locked → {nm_c}"));
                    cx.notify();
                })),
        );
    }

    // Physical output chips for "Headset OFF Fallback Device (Locked)" — includes SPDIF Sound Blaster X4!
    let mut fallback_picker = div().flex().flex_wrap().gap(px(4.0));
    for (i, (dev_id, dev_name)) in sonar.physical_outputs.iter().enumerate() {
        let is_selected = resolved_fallback
            .as_ref()
            .map(|(rid, _)| rid == dev_id)
            .unwrap_or(false);
        let is_locked = sonar_auto.fallback_locked
            && sonar_auto
                .fallback_device_id
                .as_deref()
                .map(|id| id == dev_id)
                .unwrap_or(false);
        let id_c = dev_id.clone();
        let nm_c = dev_name.clone();
        let label = if is_locked {
            format!("🔒 {dev_name}")
        } else {
            dev_name.clone()
        };
        fallback_picker = fallback_picker.child(
            div()
                .id(SharedString::from(format!("sonar-pick-fb-{i}")))
                .px(px(7.0))
                .py(px(3.5))
                .rounded(px(4.0))
                .bg(if is_selected { T::ok_bg() } else { T::elevated() })
                .border_1()
                .border_color(if is_selected { T::ok() } else { T::border() })
                .text_size(px(10.0))
                .font_weight(if is_selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if is_selected { T::ok() } else { T::text_sec() })
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.sonar_auto_route.fallback_device_id = Some(id_c.clone());
                        s.sonar_auto_route.fallback_device_name = Some(nm_c.clone());
                        s.sonar_auto_route.fallback_speaker_match = nm_c.clone();
                        s.sonar_auto_route.fallback_locked = true;
                        s.save_with_note(&format!("Locked Sonar Headset-OFF fallback → {nm_c}"));
                    }
                    *this.backend.sonar_override_state.write() = None;
                    this.backend.reevaluate_sonar_now();
                    this.backend.set_toast(format!("🔒 Headset-OFF fallback locked → {nm_c}"));
                    cx.notify();
                })),
        );
    }

    // 4-Channel Sonar Compliance Matrix (Gaming | Chat | Media | Aux)
    let mut ch_grid = div().flex().flex_row().items_stretch().gap(px(8.0));
    for (idx, ch) in sonar.channels.iter().enumerate() {
        let ch_id_dev = ch.id.clone();
        let ch_id_vol = ch.id.clone();
        let ch_id_dn = ch.id.clone();
        let ch_id_up = ch.id.clone();
        let ch_id_mute = ch.id.clone();
        let ch_id_apply = ch.id.clone();

        let icon = match ch.id.as_str() {
            "game" => "🎮",
            "chat" => "💬",
            "media" => "🎬",
            "aux" => "🎛",
            _ => "♪",
        };
        let is_ok = ch.is_compliant();
        let live_vol = ch.volume_pct.unwrap_or(0);
        let live_muted = ch.muted.unwrap_or(false);
        let target_vol = ch.target_volume_pct.unwrap_or(live_vol);
        let target_muted = ch.target_muted;

        let dev_drift = ch.check_device && !ch.device_compliant;
        let vol_drift = ch.check_volume && !ch.volume_compliant;

        let fill_w = (live_vol as f32 / 100.0).clamp(0.0, 1.0);
        let target_frac = (target_vol as f32 / 100.0).clamp(0.0, 1.0);

        ch_grid = ch_grid.child(
            div()
                .flex_1()
                .p(px(9.0))
                .rounded(px(7.0))
                .bg(T::well())
                .border_1()
                .border_color(if !is_ok {
                    T::warn()
                } else if ch.id == "media" || ch.id == "aux" {
                    T::accent()
                } else {
                    T::border()
                })
                .flex()
                .flex_col()
                .gap(px(6.0))
                // Channel header
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::text())
                                .child(format!("{icon} {}", ch.label)),
                        )
                        .child(status_pill(
                            is_ok,
                            if ch.check_device || ch.check_volume { "OK" } else { "IGNORED" },
                            if dev_drift && vol_drift {
                                "DEV+VOL DRIFT"
                            } else if dev_drift {
                                "DEV DRIFT"
                            } else {
                                "VOL DRIFT"
                            },
                        )),
                )
                // Active device readout
                .child(
                    div()
                        .px(px(7.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .bg(if dev_drift { T::warn_bg() } else { T::elevated() })
                        .border_1()
                        .border_color(if dev_drift { T::warn() } else { T::border() })
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(T::muted())
                                        .child("ACTIVE DEVICE"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("sonar-chk-dev-{idx}")))
                                        .px(px(5.0))
                                        .py(px(1.5))
                                        .rounded(px(3.0))
                                        .bg(if ch.check_device { T::accent_bg() } else { T::well() })
                                        .border_1()
                                        .border_color(if ch.check_device { T::accent() } else { T::border() })
                                        .text_size(px(9.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if ch.check_device { T::accent() } else { T::muted() })
                                        .cursor_pointer()
                                        .child(if ch.check_device { "✓ Check Dev" } else { "○ Ignore Dev" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            {
                                                let mut s = this.backend.settings.write();
                                                let p = s.sonar_auto_route.policy_mut(&ch_id_dev);
                                                p.check_device = !p.check_device;
                                                s.save();
                                            }
                                            this.backend.reevaluate_sonar_now();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if dev_drift { T::warn() } else { T::text() })
                                .child(ch.device_name.clone()),
                        )
                        .when(dev_drift, |d| {
                            d.child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(9.5))
                                    .text_color(T::warn())
                                    .child(format!(
                                        "Want → {}",
                                        ch.expected_device_name.as_deref().unwrap_or("—")
                                    )),
                            )
                        }),
                )
                // Volume & Mute compliance section
                .child(
                    div()
                        .px(px(7.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .bg(if vol_drift { T::warn_bg() } else { T::elevated() })
                        .border_1()
                        .border_color(if vol_drift { T::warn() } else { T::border() })
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if vol_drift {
                                            T::warn()
                                        } else if live_muted {
                                            T::muted()
                                        } else {
                                            T::accent()
                                        })
                                        .child(if live_muted {
                                            format!("🔇 {live_vol}% (MUTED)")
                                        } else {
                                            format!("🔊 Live: {live_vol}%")
                                        }),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("sonar-chk-vol-{idx}")))
                                        .px(px(5.0))
                                        .py(px(1.5))
                                        .rounded(px(3.0))
                                        .bg(if ch.check_volume { T::accent_bg() } else { T::well() })
                                        .border_1()
                                        .border_color(if ch.check_volume { T::accent() } else { T::border() })
                                        .text_size(px(9.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if ch.check_volume { T::accent() } else { T::muted() })
                                        .cursor_pointer()
                                        .child(if ch.check_volume { "✓ Check Vol" } else { "○ Ignore Vol" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            {
                                                let mut s = this.backend.settings.write();
                                                let p = s.sonar_auto_route.policy_mut(&ch_id_vol);
                                                p.check_volume = !p.check_volume;
                                                if p.check_volume && p.target_volume_pct.is_none() {
                                                    p.target_volume_pct = Some(live_vol);
                                                    p.target_muted = live_muted;
                                                }
                                                s.save();
                                            }
                                            this.backend.reevaluate_sonar_now();
                                            cx.notify();
                                        })),
                                ),
                        )
                        // Visual live bar + target marker
                        .child(
                            div()
                                .w_full()
                                .h(px(6.0))
                                .rounded(px(3.0))
                                .bg(T::well())
                                .relative()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(fill_w))
                                        .rounded(px(3.0))
                                        .bg(if vol_drift {
                                            T::warn()
                                        } else if live_muted {
                                            T::muted()
                                        } else {
                                            T::ok()
                                        }),
                                )
                                .when(ch.check_volume, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom_0()
                                            .left(relative(target_frac.clamp(0.0, 0.98)))
                                            .w(px(2.0))
                                            .bg(T::text()),
                                    )
                                }),
                        )
                        // Target volume controls
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(9.5))
                                        .text_color(if ch.check_volume { T::text_sec() } else { T::muted() })
                                        .child(format!(
                                            "Target: {target_vol}%{}",
                                            if target_muted { " 🔇" } else { "" }
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(3.0))
                                        .child(
                                            pill_btn(SharedString::from(format!("sonar-vol-dn-{idx}")), "−5", false)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let next = target_vol.saturating_sub(5);
                                                    this.backend.request_sonar_set_channel_volume(
                                                        ch_id_dn.clone(),
                                                        next,
                                                        target_muted,
                                                    );
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            pill_btn(SharedString::from(format!("sonar-vol-up-{idx}")), "+5", false)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let next = (target_vol + 5).min(100);
                                                    this.backend.request_sonar_set_channel_volume(
                                                        ch_id_up.clone(),
                                                        next,
                                                        target_muted,
                                                    );
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            pill_btn(
                                                SharedString::from(format!("sonar-vol-m-{idx}")),
                                                if target_muted { "Unmute" } else { "Mute" },
                                                target_muted,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.backend.request_sonar_set_channel_volume(
                                                    ch_id_mute.clone(),
                                                    target_vol,
                                                    !target_muted,
                                                );
                                                cx.notify();
                                            })),
                                        )
                                        .when(vol_drift, |d| {
                                            d.child(
                                                pill_btn(
                                                    SharedString::from(format!("sonar-vol-fix-{idx}")),
                                                    "Fix",
                                                    true,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.backend.request_sonar_set_channel_volume(
                                                        ch_id_apply.clone(),
                                                        target_vol,
                                                        target_muted,
                                                    );
                                                    cx.notify();
                                                })),
                                            )
                                        }),
                                ),
                        ),
                ),
        );
    }

    let fallback_locked_label = if sonar_auto.fallback_locked {
        format!(
            "🔒 LOCKED: {}",
            resolved_fallback
                .as_ref()
                .map(|(_, n)| n.as_str())
                .or(sonar_auto.fallback_device_name.as_deref())
                .unwrap_or("Not Selected")
        )
    } else {
        format!(
            "Auto: {} (click a device below to lock)",
            resolved_fallback
                .as_ref()
                .map(|(_, n)| n.as_str())
                .unwrap_or("Detecting…")
        )
    };

    modular_card(
        "SteelSeries GG / Sonar — 4-Channel Device & Volume Compliance (Gaming · Chat · Media · Aux)",
        shell.edit_layout,
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.0))
            .child(status_pill(
                sonar.fully_compliant(),
                "SONAR 4/4 COMPLIANT",
                &if !sonar.healthy() {
                    "SONAR CHECK".into()
                } else {
                    format!("{drifted_cnt} CH DRIFT")
                },
            ))
            .child(
                pill_btn(
                    "sonar-autofix-takeover",
                    if sonar_auto.enabled {
                        "⚡ Auto-Fix ON (GG Backup Takeover)"
                    } else {
                        "○ Auto-Fix OFF (Manual Only)"
                    },
                    sonar_auto.enabled,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    let enabled = {
                        let mut s = this.backend.settings.write();
                        s.sonar_auto_route.enabled = !s.sonar_auto_route.enabled;
                        s.sonar_auto_route.override_gg_backup_switch = s.sonar_auto_route.enabled;
                        s.save_with_note("Toggled Sonar Auto-Fix / GG Backup Takeover");
                        s.sonar_auto_route.enabled
                    };
                    *this.backend.sonar_override_state.write() = None;
                    this.backend.set_toast(if enabled {
                        "Sonar Auto-Fix ON — Rigmaster now enforces Gaming/Chat/Media/Aux & takes over GG Backup Switching"
                    } else {
                        "Sonar Auto-Fix paused (compliance still monitored)"
                    });
                    if enabled {
                        this.backend.request_sonar_apply_compliance();
                    }
                    cx.notify();
                })),
            )
            .child(
                pill_btn("sonar-fix-all-ch", "⚡ Fix Channels Now", drifted_cnt > 0).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.backend.request_sonar_apply_compliance();
                        cx.notify();
                    }),
                ),
            )
            .child(
                pill_btn("sonar-capture-vols", "📌 Capture Live Volumes", false).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.backend.capture_current_sonar_volumes();
                        cx.notify();
                    }),
                ),
            ),
        div()
            .flex()
            .flex_col()
            .gap(px(9.0))
            // Top bar: Headset ON Device Picker | Headset OFF Locked Fallback Picker
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .gap(px(8.0))
                    // Headset ON Device picker
                    .child(
                        div()
                            .flex_1()
                            .p(px(8.0))
                            .rounded(px(6.0))
                            .bg(T::well())
                            .border_1()
                            .border_color(if batt.detected && batt.headset_online {
                                T::accent()
                            } else {
                                T::border()
                            })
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
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child("🎧 When Headset is ON → Route Checked Channels To:"),
                                    )
                                    .child(status_pill(
                                        batt.detected && batt.headset_online,
                                        &format!(
                                            "HEADSET ON{}",
                                            batt.headset_pct
                                                .map(|p| format!(" ({p}%)"))
                                                .unwrap_or_default()
                                        ),
                                        if batt.detected { "HEADSET OFF" } else { "NO DONGLE" },
                                    )),
                            )
                            .child(headset_picker),
                    )
                    // Headset OFF Locked Fallback Device picker
                    .child(
                        div()
                            .flex_1()
                            .p(px(8.0))
                            .rounded(px(6.0))
                            .bg(T::well())
                            .border_1()
                            .border_color(if batt.detected && !batt.headset_online {
                                T::ok()
                            } else if sonar_auto.fallback_locked {
                                T::ok()
                            } else {
                                T::border()
                            })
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
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child("🔊 When Headset is OFF → Locked Fallback Device (SPDIF / Speakers):"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .font_family("Consolas")
                                                    .text_size(px(9.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(if sonar_auto.fallback_locked {
                                                        T::ok()
                                                    } else {
                                                        T::muted()
                                                    })
                                                    .child(fallback_locked_label),
                                            )
                                            .when(sonar_auto.fallback_locked, |d| {
                                                d.child(
                                                    pill_btn("sonar-fb-unlock", "Unlock", false).on_click(
                                                        cx.listener(|this, _, _, cx| {
                                                            {
                                                                let mut s = this.backend.settings.write();
                                                                s.sonar_auto_route.fallback_locked = false;
                                                                s.sonar_auto_route.fallback_device_id = None;
                                                                s.sonar_auto_route.fallback_device_name = None;
                                                                s.save();
                                                            }
                                                            this.backend.reevaluate_sonar_now();
                                                            this.backend.set_toast("Unlocked Headset-OFF fallback device");
                                                            cx.notify();
                                                        }),
                                                    ),
                                                )
                                            }),
                                    ),
                            )
                            .child(fallback_picker),
                    ),
            )
            // 4-channel matrix (Gaming | Chat | Media | Aux)
            .child(ch_grid)
            .when_some(sonar.error.clone(), |d, err| {
                d.child(div().text_size(px(10.5)).text_color(T::warn()).child(err))
            })
            // Compact Sonar API health + manual override buttons strip
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .pt(px(2.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(10.0))
                            .font_family("Consolas")
                            .text_size(px(10.0))
                            .text_color(T::text_sec())
                            .child(format!(
                                "{} GG coreProps · {} API :6327 · {} Sonar ({}) · Expected: {}",
                                if sonar.gg_installed { "✓" } else { "✕" },
                                if sonar.api_reachable { "✓" } else { "✕" },
                                if sonar.sonar_running && sonar.sonar_ready { "✓" } else { "✕" },
                                if sonar.mode.is_empty() { "classic" } else { sonar.mode.as_str() },
                                sonar.expected_route_summary
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(5.0))
                            .child(
                                pill_btn("sonar-reroute", "🎧 Force Headset", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend.request_sonar_route_headset();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn("sonar-speakers", "🔊 Force Fallback", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend.request_sonar_route_speakers();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn("sonar-restart", "↻ Restart GG", false).on_click(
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
            ),
    )
}

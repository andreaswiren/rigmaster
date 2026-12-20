use crate::backend::{audio_sonar, config_timeline, marvin_ffb, simhub};
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, sim_badge, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_compliance(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let snap = shell.backend.snapshot.read().clone();
    let marvin = &snap.marvin;
    let simhub = &snap.simhub;

    let selected_idx = shell
        .selected_marvin_idx
        .min(marvin.contexts.len().saturating_sub(1));
    let selected_ctx = marvin.contexts.get(selected_idx).cloned();

    // Car context selector pills (first 12 real cars from Settings.xml)
    let mut car_chips = div().flex().flex_wrap().gap(px(4.0));
    for (idx, c) in marvin.contexts.iter().take(12).enumerate() {
        let active = idx == selected_idx;
        let drifted = marvin.drifted_contexts.contains(&c.context_key());
        car_chips = car_chips.child(
            div()
                .id(SharedString::from(format!("marvin-car-{idx}")))
                .px(px(7.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if drifted {
                    T::warn()
                } else if active {
                    T::accent()
                } else {
                    T::border()
                })
                .text_size(px(10.5))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .cursor_pointer()
                .child(format!("{} ({})", c.car_name, c.wet_dry))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_marvin_idx = idx;
                    cx.notify();
                })),
        );
    }

    let marvin_detail = if let Some(ctx) = selected_ctx {
        let base = marvin.baselines.get(&ctx.context_key()).cloned();
        let ctx_pin = ctx.clone();
        let ctx_inc = {
            let mut c = ctx.clone();
            c.wheel_force_nm = (c.wheel_force_nm + 1.0).min(25.0);
            c
        };
        let ctx_dec = {
            let mut c = ctx.clone();
            c.wheel_force_nm = (c.wheel_force_nm - 1.0).max(1.0);
            c
        };
        let base_sync = base.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(format!(
                        "{} · {} ({})",
                        ctx.car_name, ctx.track_name, ctx.wet_dry
                    ))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(T::cyan())
                            .child(ctx.algorithm.clone()),
                    ),
            )
            .child(param_row(
                "RacingWheelWheelForce",
                &format!(
                    "{:.1} Nm",
                    base.as_ref().map(|b| b.wheel_force_nm).unwrap_or(ctx.wheel_force_nm)
                ),
                &format!("{:.1} Nm", ctx.wheel_force_nm),
                base.as_ref()
                    .map(|b| (b.wheel_force_nm - ctx.wheel_force_nm).abs() < 0.05)
                    .unwrap_or(true),
            ))
            .child(param_row(
                "RacingWheelStrength",
                &format!(
                    "{:.0}%",
                    base.as_ref().map(|b| b.strength).unwrap_or(ctx.strength) * 100.0
                ),
                &format!("{:.0}%", ctx.strength * 100.0),
                base.as_ref()
                    .map(|b| (b.strength - ctx.strength).abs() < 0.005)
                    .unwrap_or(true),
            ))
            .child(param_row(
                "RacingWheelDetailBoost",
                &format!(
                    "{:.0}%",
                    base.as_ref().map(|b| b.detail_boost).unwrap_or(ctx.detail_boost) * 100.0
                ),
                &format!("{:.0}%", ctx.detail_boost * 100.0),
                base.as_ref()
                    .map(|b| (b.detail_boost - ctx.detail_boost).abs() < 0.005)
                    .unwrap_or(true),
            ))
            .child(param_row(
                "SteeringEffectsSeatOfPants",
                if base.as_ref().map(|b| b.seat_of_pants).unwrap_or(ctx.seat_of_pants) {
                    "Enabled"
                } else {
                    "Off"
                },
                if ctx.seat_of_pants { "Enabled" } else { "Off" },
                base.as_ref().map(|b| b.seat_of_pants == ctx.seat_of_pants).unwrap_or(true),
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .pt(px(4.0))
                    .child(
                        pill_btn("marvin-nm-minus", "−1 Nm", false).on_click(cx.listener(
                            move |this, _, _, cx| {
                                match marvin_ffb::write_marvin_context(&ctx_dec) {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                this.backend.force_refresh_slow();
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        pill_btn("marvin-nm-plus", "+1 Nm", false).on_click(cx.listener(
                            move |this, _, _, cx| {
                                match marvin_ffb::write_marvin_context(&ctx_inc) {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                this.backend.force_refresh_slow();
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        pill_btn("marvin-pin", "Pin Baseline ★", false).on_click(cx.listener(
                            move |this, _, _, cx| {
                                match marvin_ffb::pin_marvin_baseline(&ctx_pin) {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                this.backend.force_refresh_slow();
                                cx.notify();
                            },
                        )),
                    )
                    .when_some(base_sync, |d, b| {
                        d.child(
                            pill_btn("marvin-sync", "Restore Baseline", true).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    match marvin_ffb::write_marvin_context(&b) {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    this.backend.force_refresh_slow();
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            )
    } else {
        div()
            .text_size(px(12.0))
            .text_color(T::muted())
            .child(
                marvin
                    .error
                    .clone()
                    .unwrap_or_else(|| "No Marvin FFB contexts found.".into()),
            )
    };

    // SimHub compliance list + Live Shaker Hardware Online & Functional Check
    let mut sh_rows = div().flex().flex_col().gap(px(8.0));
    if !simhub.installed {
        sh_rows = sh_rows.child(
            div()
                .text_size(px(12.0))
                .text_color(T::muted())
                .child("SimHub not detected at C:\\Program Files (x86)\\SimHub\\PluginsData\\Common"),
        );
    } else {
        // 1. Live Bass Shaker Device Online & Functional Health Card
        let sh_health = &simhub.shaker_health;
        let sh_cfg = &simhub.shaker_config;
        let dev_name = simhub
            .shaker_device_name
            .clone()
            .unwrap_or_else(|| "No Shaker Device Configured".into());
        let dev_id_opt = sh_health
            .resolved_device_id
            .clone()
            .or_else(|| simhub.shaker_device_id.clone());
        let dev_id_test = dev_id_opt.clone();
        let dev_id_unmute = dev_id_opt.clone();
        let dev_name_hint = simhub.shaker_device_name.clone();
        let test_gains = sh_cfg.all_channel_gains();
        let test_freq = sh_cfg.kerb_freq_hz;
        let test_eff_pct = sh_cfg.summary_effective_pct();
        let test_dev_name = dev_name.clone();
        let needs_unmute = sh_health.online && (sh_health.windows_muted || sh_health.windows_volume_pct < 5.0);

        let mut health_pills = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.0))
            .child(shaker_check_chip(
                "Endpoint",
                if sh_health.state_label.is_empty() {
                    "Checking…"
                } else {
                    &sh_health.state_label
                },
                sh_health.online,
            ))
            .child(shaker_check_chip(
                "WASAPI",
                &if sh_health.wasapi_ready {
                    format!(
                        "{:.1} kHz · {} ch · {}-bit",
                        sh_health.sample_rate_hz as f32 / 1000.0,
                        sh_health.channels,
                        sh_health.bits_per_sample
                    )
                } else if sh_health.online {
                    "Init Failed".into()
                } else {
                    "Offline".into()
                },
                sh_health.wasapi_ready,
            ))
            .child(shaker_check_chip(
                "Win Vol",
                &if !sh_health.online {
                    "—".into()
                } else if sh_health.windows_muted {
                    "MUTED".into()
                } else {
                    format!("{:.0}%", sh_health.windows_volume_pct)
                },
                sh_health.online && !sh_health.windows_muted && sh_health.windows_volume_pct >= 1.0,
            ))
            .child(shaker_check_chip(
                "SimHub Gain",
                &if sh_cfg.is_muted {
                    "MUTED".into()
                } else {
                    format!(
                        "{:.0}% (Eff {:.0}%)",
                        sh_cfg.global_gain_pct,
                        sh_cfg.summary_effective_pct()
                    )
                },
                !sh_cfg.is_muted && sh_cfg.global_gain_pct > 0.0,
            ));

        if !sh_health.checked_at.is_empty() {
            health_pills = health_pills.child(
                div()
                    .font_family("Consolas")
                    .text_size(px(9.0))
                    .text_color(T::muted())
                    .child(format!("Checked {}", sh_health.checked_at)),
            );
        }

        let mut issues_col = div().flex().flex_col().gap(px(2.0));
        for iss in &sh_health.issues {
            issues_col = issues_col.child(
                div()
                    .font_family("Consolas")
                    .text_size(px(10.0))
                    .text_color(T::warn())
                    .child(format!("▲ {iss}")),
            );
        }

        sh_rows = sh_rows.child(
            div()
                .p(px(10.0))
                .rounded(px(7.0))
                .bg(if sh_health.functional {
                    T::well()
                } else {
                    T::warn_bg()
                })
                .border_1()
                .border_color(if sh_health.functional {
                    T::ok()
                } else {
                    T::warn()
                })
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(1.5))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::text())
                                        .child(format!("ShakeIt Bass Shaker: {dev_name}")),
                                )
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(9.5))
                                        .text_color(T::text_sec())
                                        .child(format!(
                                            "Profile: {} · {} · {:.0} Hz",
                                            sh_cfg.profile_name,
                                            sh_cfg.channel_summary_text(),
                                            sh_cfg.kerb_freq_hz
                                        )),
                                ),
                        )
                        .child(status_pill(
                            sh_health.functional,
                            "ONLINE & FUNCTIONAL",
                            if sh_health.online {
                                "SHAKER CHECK"
                            } else {
                                "OFFLINE"
                            },
                        )),
                )
                .child(health_pills)
                .when(!sh_health.issues.is_empty(), |d| d.child(issues_col))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            pill_btn("sh-shaker-test", "⚡ Test Shaker Pulse", sh_health.functional)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let target_id = dev_id_test.clone().unwrap_or_default();
                                    if !target_id.is_empty() || dev_name_hint.is_some() {
                                        let fallback = (test_eff_pct / 100.0).clamp(0.15, 0.55);
                                        match audio_sonar::play_wasapi_signal_gains_ex(
                                            target_id,
                                            dev_name_hint.clone(),
                                            Some(test_gains.clone()),
                                            test_freq,
                                            1100,
                                            true,
                                            fallback,
                                        ) {
                                            Ok(()) => this.backend.set_toast(format!(
                                                "Sent {:.0} Hz kerb test pulse to {} (SimHub level ~{:.0}%) ✓",
                                                test_freq, test_dev_name, test_eff_pct
                                            )),
                                            Err(e) => this.backend.set_toast(format!("Shaker test failed: {e}")),
                                        }
                                    } else {
                                        this.backend.set_toast("No SimHub bass shaker device configured");
                                    }
                                    cx.notify();
                                })),
                        )
                        .when(needs_unmute, |d| {
                            d.child(
                                pill_btn("sh-shaker-unmute", "🔊 Unmute & Fix Vol", true)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(id) = &dev_id_unmute {
                                            match simhub::unmute_and_restore_shaker_volume(id) {
                                                Ok(m) => this.backend.set_toast(m),
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            pill_btn("sh-shaker-recheck", "↻ Re-Check Device", false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.backend.force_refresh_slow();
                                    this.backend.set_toast("Re-probing SimHub bass shaker Core Audio endpoint…");
                                    cx.notify();
                                }),
                            ),
                        ),
                ),
        );

        for (idx, f) in simhub.files.iter().enumerate() {
            let p_rev = f.full_path.to_string_lossy().to_string();
            let p_pin = p_rev.clone();
            sh_rows = sh_rows.child(
                div()
                    .p(px(9.0))
                    .rounded(px(6.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(if f.compliant { T::border() } else { T::warn() })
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
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(sim_badge("SimHub"))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(format!("{} ({} KB)", f.name, f.size_kb)),
                                    ),
                            )
                            .child(status_pill(f.compliant, "COMPLIANT", "DRIFT")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(T::text_sec())
                                    .child(if f.diffs.is_empty() {
                                        "Matches pinned compliant SimHub baseline".into()
                                    } else {
                                        format!(
                                            "{} changed key(s): {} ({} → {})",
                                            f.diffs.len(),
                                            f.diffs[0].key,
                                            f.diffs[0].old_val,
                                            f.diffs[0].new_val
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.0))
                                    .child(
                                        pill_btn(SharedString::from(format!("sh-pin-{idx}")), "Pin ★", false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                match config_timeline::pin_current_as_baseline(&p_pin) {
                                                    Ok(m) => this.backend.set_toast(m),
                                                    Err(e) => this.backend.set_toast(e),
                                                }
                                                this.backend.force_refresh_slow();
                                                cx.notify();
                                            })),
                                    )
                                    .when(!f.compliant, |d| {
                                        d.child(
                                            pill_btn(SharedString::from(format!("sh-rev-{idx}")), "Revert ↺", true)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    match config_timeline::revert_to_baseline(&p_rev) {
                                                        Ok(m) => this.backend.set_toast(m),
                                                        Err(e) => this.backend.set_toast(e),
                                                    }
                                                    this.backend.force_refresh_slow();
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            ),
                    ),
            );
        }
    }

    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_row()
        .items_stretch()
        .gap(px(10.0))
        .child(div().flex_1().child(modular_card(
            format!("Marvin Force Feedback (MAIRA · {} contexts)", marvin.contexts.len()),
            shell.edit_layout,
            status_pill(marvin.drifted_contexts.is_empty(), "COMPLIANT", "DRIFT"),
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(car_chips)
                .child(marvin_detail),
        )))
        .child(div().flex_1().child(modular_card(
            "SimHub Configuration Compliance & History",
            shell.edit_layout,
            status_pill(simhub.compliant, "COMPLIANT", "DRIFT"),
            sh_rows,
        )))
}

fn param_row(key: &str, expected: &str, live: &str, ok: bool) -> Div {
    div()
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(5.0))
        .bg(T::elevated())
        .border_1()
        .border_color(if ok { T::border() } else { T::warn() })
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(11.0))
        .child(div().text_color(T::text_sec()).child(key.to_string()))
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(div().text_color(T::muted()).child(format!("Exp: {expected}")))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if ok { T::ok() } else { T::warn() })
                        .child(format!("Live: {live}")),
                ),
        )
}

fn shaker_check_chip(label: &str, val: &str, ok: bool) -> Div {
    div()
        .px(px(7.0))
        .py(px(2.5))
        .rounded(px(5.0))
        .bg(if ok { T::ok_bg() } else { T::elevated() })
        .border_1()
        .border_color(if ok { T::ok() } else { T::warn() })
        .flex()
        .items_center()
        .gap(px(4.0))
        .font_family("Consolas")
        .text_size(px(9.5))
        .child(
            div()
                .text_color(if ok { T::ok() } else { T::warn() })
                .font_weight(FontWeight::BOLD)
                .child(if ok { "●" } else { "▲" }),
        )
        .child(div().text_color(T::text_sec()).child(format!("{label}:")))
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(if ok { T::text() } else { T::warn() })
                .child(val.to_string()),
        )
}

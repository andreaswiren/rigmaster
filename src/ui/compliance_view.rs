use crate::backend::{config_timeline, marvin_ffb};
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

    // SimHub compliance list
    let mut sh_rows = div().flex().flex_col().gap(px(8.0));
    if !simhub.installed {
        sh_rows = sh_rows.child(
            div()
                .text_size(px(12.0))
                .text_color(T::muted())
                .child("SimHub not detected at C:\\Program Files (x86)\\SimHub\\PluginsData\\Common"),
        );
    } else {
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

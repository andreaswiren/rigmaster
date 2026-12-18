use crate::backend::hardware_inputs::CurvePreset;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, status_pill};
use gpui_kit::*;

pub fn render_hardware(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let hw = shell.backend.snapshot.read().hardware.clone();
    let hb_cfg = shell.backend.settings.read().handbrake.clone();

    // Steering indicator position (0..100%)
    let steer_norm = ((hw.steer_deg / 540.0) * 0.5 + 0.5).clamp(0.0, 1.0);

    // Visual Moza Handbrake curve chart (20 discrete bars showing curve shape + live input highlight)
    let live_bin = (hw.moza_hb_raw * 19.0).round() as usize;
    let mut curve_bars = div()
        .h(px(72.0))
        .p(px(5.0))
        .rounded(px(6.0))
        .bg(T::well())
        .border_1()
        .border_color(T::border())
        .flex()
        .items_end()
        .gap(px(3.0));

    for i in 0..20usize {
        let x = i as f32 / 19.0;
        let y = hb_cfg.evaluate(x);
        let h_px = (y * 58.0).max(3.0);
        let is_live = i == live_bin;
        let in_dz = x < hb_cfg.deadzone_min || x > hb_cfg.deadzone_max;
        let color = if is_live {
            T::cyan()
        } else if in_dz {
            T::muted()
        } else {
            T::accent()
        };
        curve_bars = curve_bars.child(div().flex_1().h(px(h_px)).rounded(px(2.0)).bg(color));
    }

    // Moza H-Gate layout
    let top_gears = ["R", "1", "3", "5", "7"];
    let bot_gears = ["N", "2", "4", "6", "SEQ"];

    let mut presets_row = div().flex().gap(px(4.0));
    for preset in [
        CurvePreset::Linear,
        CurvePreset::Progressive,
        CurvePreset::SCurve,
        CurvePreset::RallyQuickBite,
    ] {
        let active = hb_cfg.preset == preset;
        presets_row = presets_row.child(
            div()
                .id(SharedString::from(format!("hb-preset-{:?}", preset)))
                .px(px(7.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .text_size(px(10.5))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .cursor_pointer()
                .child(preset.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.handbrake.preset = preset;
                    s.save();
                    cx.notify();
                })),
        );
    }

    // Raw detected controllers table
    let mut raw_list = div().flex().flex_col().gap(px(4.0));
    if hw.joysticks.is_empty() {
        raw_list = raw_list.child(
            div()
                .text_size(px(11.0))
                .text_color(T::muted())
                .child("No active WinMM HID game controllers detected right now."),
        );
    } else {
        for j in &hw.joysticks {
            raw_list = raw_list.child(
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
                    .text_size(px(11.0))
                    .child(format!(
                        "#{} {} (VID:{:04X} PID:{:04X})",
                        j.id, j.name, j.vid, j.pid
                    ))
                    .child(
                        div()
                            .text_color(T::cyan())
                            .child(format!(
                                "X:{:.0}% Y:{:.0}% Z:{:.0}% Btn:{:?}",
                                j.x * 100.0,
                                j.y * 100.0,
                                j.z * 100.0,
                                j.active_buttons
                            )),
                    ),
            );
        }
    }

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(10.0))
                // Left: Fanatec SDK + Live Wheel & Pedals
                .child(div().flex_1().child(modular_card(
                    "Fanatec SDK & Real-Time Wheel / Pedals",
                    shell.edit_layout,
                    status_pill(
                        hw.fanatec.connected || hw.fanatec_hid_connected,
                        "CONNECTED",
                        "STANDBY",
                    ),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .text_size(px(11.5))
                        .child(
                            div()
                                .p(px(8.0))
                                .rounded(px(6.0))
                                .bg(T::elevated())
                                .border_1()
                                .border_color(T::border())
                                .flex()
                                .justify_between()
                                .child(if hw.fanatec.connected {
                                    format!(
                                        "{} · FW {} · {:.1} Nm",
                                        hw.fanatec.name, hw.fanatec.firmware, hw.fanatec.max_torque_nm
                                    )
                                } else {
                                    format!(
                                        "Fanatec Bridge DLL: {} · HID: {}",
                                        if hw.fanatec.sdk_dll_loaded { "Loaded" } else { "Not loaded" },
                                        if hw.fanatec_hid_connected { "Active" } else { "Waiting" }
                                    )
                                })
                                .child(
                                    div()
                                        .text_color(T::accent())
                                        .child(format!(
                                            "SEN {} · FF {}% · NDP {} · BRF {}",
                                            if hw.fanatec.sen == 0 {
                                                "AUTO".into()
                                            } else {
                                                format!("{}°", hw.fanatec.sen)
                                            },
                                            hw.fanatec.ff,
                                            hw.fanatec.ndp,
                                            hw.fanatec.brf
                                        )),
                                ),
                        )
                        // Linear steering gauge
                        .child(
                            div()
                                .p(px(10.0))
                                .rounded(px(6.0))
                                .bg(T::well())
                                .border_1()
                                .border_color(T::border())
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .justify_between()
                                        .child("Steering Angle")
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(T::cyan())
                                                .child(format!("{:+.1}°", hw.steer_deg)),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(10.0))
                                        .rounded(px(5.0))
                                        .bg(T::elevated())
                                        .relative()
                                        .child(
                                            div()
                                                .h(px(10.0))
                                                .w(px(14.0))
                                                .rounded(px(5.0))
                                                .bg(T::cyan())
                                                .ml(relative(steer_norm * 0.94)),
                                        ),
                                ),
                        )
                        .child(pedal_bar("Throttle", hw.throttle_pct, T::ok()))
                        .child(pedal_bar("Brake (Load Cell)", hw.brake_pct, T::err()))
                        .child(pedal_bar("Clutch", hw.clutch_pct, T::cyan())),
                )))
                // Right: Moza Handbrake Curves + Moza Shifter
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(modular_card(
                            "Moza Handbrake — Live Input & Curve",
                            shell.edit_layout,
                            status_pill(hw.moza_hb_connected, "MOZA HB", "WAITING"),
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(presets_row)
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(T::cyan())
                                                .child(format!(
                                                    "Raw {:.0}% → Out {:.0}%",
                                                    hw.moza_hb_raw * 100.0,
                                                    hw.moza_hb_out * 100.0
                                                )),
                                        ),
                                )
                                .child(curve_bars)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(11.0))
                                        .text_color(T::text_sec())
                                        .child(format!(
                                            "Deadzone Min {:.0}% · Max {:.0}%",
                                            hb_cfg.deadzone_min * 100.0,
                                            hb_cfg.deadzone_max * 100.0
                                        ))
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(4.0))
                                                .child(
                                                    pill_btn("hb-dz-up", "Min +2%", false).on_click(
                                                        cx.listener(|this, _, _, cx| {
                                                            let mut s = this.backend.settings.write();
                                                            s.handbrake.deadzone_min =
                                                                (s.handbrake.deadzone_min + 0.02).min(0.25);
                                                            s.save();
                                                            cx.notify();
                                                        }),
                                                    ),
                                                )
                                                .child(
                                                    pill_btn("hb-dz-dn", "Min −2%", false).on_click(
                                                        cx.listener(|this, _, _, cx| {
                                                            let mut s = this.backend.settings.write();
                                                            s.handbrake.deadzone_min =
                                                                (s.handbrake.deadzone_min - 0.02).max(0.0);
                                                            s.save();
                                                            cx.notify();
                                                        }),
                                                    ),
                                                ),
                                        ),
                                ),
                        ))
                        .child(modular_card(
                            "Moza HGP / SGP Shifter",
                            shell.edit_layout,
                            status_pill(hw.moza_shifter_connected, "MOZA SHIFTER", "WAITING"),
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(gear_row(&top_gears, &hw.moza_shifter_gear))
                                .child(gear_row(&bot_gears, &hw.moza_shifter_gear)),
                        )),
                ),
        )
        .child(modular_card(
            "Detected USB HID Controllers (Live Poll)",
            shell.edit_layout,
            div()
                .text_size(px(10.5))
                .text_color(T::muted())
                .child(format!("{} active", hw.joysticks.len())),
            raw_list,
        ))
}

fn pedal_bar(label: &str, pct: f32, color: Rgba) -> Div {
    let clamped = (pct / 100.0).clamp(0.0, 1.0);
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(11.0))
                .child(label.to_string())
                .child(div().text_color(color).child(format!("{pct:.0}%"))),
        )
        .child(
            div()
                .w_full()
                .h(px(9.0))
                .rounded(px(4.0))
                .bg(T::well())
                .overflow_hidden()
                .child(div().h_full().w(relative(clamped)).bg(color)),
        )
}

fn gear_row(gears: &[&str], active: &str) -> Div {
    let mut r = div().flex().gap(px(6.0));
    for g in gears {
        let on = *g == active;
        r = r.child(
            div()
                .flex_1()
                .h(px(32.0))
                .rounded(px(5.0))
                .bg(if on { T::accent_cta() } else { T::elevated() })
                .border_1()
                .border_color(if on { T::accent() } else { T::border() })
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .font_weight(FontWeight::BOLD)
                .text_color(if on { rgb(0xFFFFFF) } else { T::text_sec() })
                .child(g.to_string()),
        );
    }
    r
}

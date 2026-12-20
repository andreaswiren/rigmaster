use crate::backend::fanatec_hid_tuning::RevLedTestPattern;
use crate::backend::hardware_catalog::{self, Brand};
use crate::backend::hardware_inputs::{CurvePreset, FanatecMouseEmulDetect};
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::hardware_assets::hardware_image;
use crate::ui::{modular_card, pill_btn, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_hardware(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let hw = shell.backend.snapshot.read().hardware.clone();
    let (hb_cfg, mouse_cfg, kill_leds_idle) = {
        let s = shell.backend.settings.read();
        (s.handbrake.clone(), s.wheel_mouse.clone(), s.fanatec_kill_leds_idle)
    };
    let rev_led_prev = shell.backend.rev_led_preview.read().clone();
    let in_game_now = shell.backend.snapshot.read().watchdog.phase.is_game_running();
    let learn_target = *shell.backend.mouse_learn_target.read();
    let prof = &hw.detected_profile;
    let f = &hw.fanatec;

    // ===================== HERO ROW: WHEEL BASE + STEERING WHEEL + ROTATING WHEEL DIAL =====================
    let base_img = prof
        .base
        .as_ref()
        .and_then(|b| hardware_image(b.image_key))
        .or_else(|| hardware_image("base_fanatec_dd2"));

    let wheel_img = prof
        .wheel
        .as_ref()
        .and_then(|w| hardware_image(w.image_key))
        .or_else(|| hardware_image("wheel_fanatec_podium_hub"));

    let slot_label = match f.setup_index {
        1..=5 => format!("Setup {}", f.setup_index),
        6 => "Auto Setup".into(),
        _ => if f.auto_setup_active { "Auto Setup".into() } else { "Active Profile".into() },
    };

    let base_card = modular_card(
        "Connected Wheel Base",
        shell.edit_layout,
        status_pill(
            f.connected || prof.base.is_some(),
            prof.base.as_ref().map(|b| b.brand.label()).unwrap_or("ONLINE"),
            "STANDBY",
        ),
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .when_some(base_img, |d, image| {
                d.child(
                    div()
                        .w(px(110.0))
                        .h(px(110.0))
                        .rounded(px(8.0))
                        .bg(T::well())
                        .border_1()
                        .border_color(T::border())
                        .overflow_hidden()
                        .flex_shrink_0()
                        .child(img(image).w(px(110.0)).h(px(110.0))),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::text())
                            .child(
                                prof.base
                                    .as_ref()
                                    .map(|b| b.name.to_string())
                                    .unwrap_or_else(|| "No Wheel Base Detected".into()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(T::text_sec())
                            .child(
                                prof.base
                                    .as_ref()
                                    .map(|b| {
                                        if f.connected {
                                            format!(
                                                "{} · FW {} · Active {:.0} Nm / Rated {:.0} Nm",
                                                b.drive_type,
                                                f.firmware,
                                                f.max_torque_nm,
                                                b.max_torque_nm
                                            )
                                        } else {
                                            format!("{} · Rated {:.1} Nm", b.drive_type, b.max_torque_nm)
                                        }
                                    })
                                    .unwrap_or_else(|| "Connect Fanatec, Simagic, Simucube, Moza, or Logitech base".into()),
                            ),
                    )
                    .when(f.connected, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(4.0))
                                .pt(px(2.0))
                                .child(meta_chip(&slot_label, T::accent()))
                                .child(meta_chip(
                                    if f.auto_setup_active { "Auto Setup Active" } else if f.auto_setup_available { "Auto Setup Ready" } else { "Manual" },
                                    if f.auto_setup_active { T::ok() } else { T::cyan() },
                                ))
                                .child(meta_chip(
                                    if f.virtual_mouse_driver_ok { "Virtual Mouse OK" } else { "No Virt Mouse" },
                                    if f.virtual_mouse_driver_ok { T::ok() } else { T::muted() },
                                ))
                                .child(meta_chip(
                                    &format!("PID 0x{:04X}", f.product_id),
                                    T::text_sec(),
                                ))
                                .child(meta_chip(
                                    if f.combined_pedals { "Pedals: Combined" } else { "Pedals: Separate" },
                                    T::text_sec(),
                                )),
                        )
                    })
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(T::muted())
                            .child(prof.detection_source.clone()),
                    ),
            ),
    );

    // Live Glowing Wheel Button Indicators + POV FunkySwitch + Analog Stick Crosshair
    let max_seen = hw
        .wheel_tested_buttons
        .iter()
        .chain(hw.wheel_buttons.iter())
        .copied()
        .max()
        .unwrap_or(0);
    let btn_slots = if max_seen > 32 {
        max_seen.min(hw.wheel_num_buttons.max(64))
    } else {
        32u32.min(hw.wheel_num_buttons.max(32))
    };

    let mut btn_leds = div().flex().flex_wrap().gap(px(3.5));
    for b in 1..=btn_slots {
        let is_live = hw.wheel_buttons.contains(&b);
        let is_tested = hw.wheel_tested_buttons.contains(&b);
        let bg = if is_live {
            T::cyan()
        } else if is_tested {
            rgba(0x22C55E2E)
        } else {
            T::well()
        };
        let border = if is_live {
            rgb(0xFFFFFF)
        } else if is_tested {
            T::ok()
        } else {
            T::border()
        };
        let fg = if is_live {
            rgb(0x090B10)
        } else if is_tested {
            T::ok()
        } else {
            T::muted()
        };
        btn_leds = btn_leds.child(
            div()
                .w(px(21.0))
                .h(px(19.0))
                .rounded(px(9.5))
                .bg(bg)
                .border_1()
                .border_color(border)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(9.0))
                .font_weight(if is_live || is_tested { FontWeight::BOLD } else { FontWeight::NORMAL })
                .text_color(fg)
                .child(format!("{b}")),
        );
    }

    // Mini 4-way POV / FunkySwitch indicator + Stick (Rx/Ry) position
    let pov = hw.wheel_pov_deg;
    let pov_up = matches!(pov, Some(0) | Some(45) | Some(315));
    let pov_dn = matches!(pov, Some(135) | Some(180) | Some(225));
    let pov_lt = matches!(pov, Some(225) | Some(270) | Some(315));
    let pov_rt = matches!(pov, Some(45) | Some(90) | Some(135));
    let stick_active = hw.wheel_stick_x.abs() > 0.08 || hw.wheel_stick_y.abs() > 0.08;

    let wheel_card = modular_card(
        "Connected Steering Wheel & Live Button LEDs",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(
                div()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(4.0))
                    .bg(if !hw.wheel_buttons.is_empty() { T::accent_bg() } else { T::surface() })
                    .text_size(px(9.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if !hw.wheel_buttons.is_empty() { T::cyan() } else { T::ok() })
                    .child(format!("Tested {}/{btn_slots}", hw.wheel_tested_buttons.len())),
            )
            .child(
                pill_btn("hw-reset-btns", "Reset", false).on_click(cx.listener(|this, _, _, cx| {
                    this.backend.request_reset_tested_buttons();
                    cx.notify();
                })),
            ),
        div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .when_some(wheel_img, |d, image| {
                        d.child(
                            div()
                                .w(px(74.0))
                                .h(px(74.0))
                                .rounded(px(8.0))
                                .bg(T::well())
                                .border_1()
                                .border_color(T::border())
                                .overflow_hidden()
                                .flex_shrink_0()
                                .child(img(image).w(px(74.0)).h(px(74.0))),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.5))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child(
                                        prof.wheel
                                            .as_ref()
                                            .map(|w| w.name.to_string())
                                            .unwrap_or_else(|| "No Steering Wheel Detected".into()),
                                    ),
                            )
                            .when_some(prof.wheel.as_ref(), |d, w| {
                                d.child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(T::text_sec())
                                        .child(format!(
                                            "Ø {} mm · {} · {} · {}",
                                            w.diameter_mm,
                                            w.form_factor.label(),
                                            if w.has_display { "OLED" } else { "No Screen" },
                                            if w.has_rev_leds { "RevLEDs" } else { "No LEDs" }
                                        )),
                                )
                            })
                            .when_some(prof.pedals_name.clone(), |d, ped| {
                                d.child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(T::ok())
                                        .child(format!("Pedals: {ped}")),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_size(px(9.5))
                                    .child(meta_chip(
                                        &format!(
                                            "POV: {}{}{}{}",
                                            if pov_up { "▲" } else { "·" },
                                            if pov_dn { "▼" } else { "·" },
                                            if pov_lt { "◄" } else { "·" },
                                            if pov_rt { "►" } else { "·" }
                                        ),
                                        if pov.is_some() { T::cyan() } else { T::muted() },
                                    ))
                                    .child(meta_chip(
                                        &format!("Stick ({:+.2}, {:+.2})", hw.wheel_stick_x, hw.wheel_stick_y),
                                        if stick_active { T::accent() } else { T::muted() },
                                    )),
                            ),
                    ),
            )
            .child(btn_leds)
            // Fanatec RevLED & FlagLED Unfreeze, Auto-Kill Idle & Interactive Test Strip
            .child({
                let mut left_flags = div().flex().items_center().gap(px(3.0));
                for &c in &rev_led_prev.flag_left_rgb {
                    let lit = c != 0;
                    left_flags = left_flags.child(
                        div()
                            .w(px(8.0))
                            .h(px(12.0))
                            .rounded(px(2.5))
                            .bg(if lit { rgb(c) } else { T::surface() })
                            .border_1()
                            .border_color(if lit { rgb(0xFFFFFF) } else { T::border() }),
                    );
                }
                let mut rev_strip = div().flex().items_center().gap(px(4.0));
                for (i, &c) in rev_led_prev.rev_rgb.iter().enumerate() {
                    let lit = c != 0;
                    let idle_tint = match i {
                        0..=2 => rgba(0x22C55E22),
                        3..=5 => rgba(0xFACC1522),
                        6..=7 => rgba(0xEF444422),
                        _ => rgba(0x38BDF822),
                    };
                    rev_strip = rev_strip.child(
                        div()
                            .w(px(13.0))
                            .h(px(13.0))
                            .rounded_full()
                            .bg(if lit { rgb(c) } else { idle_tint })
                            .border_1()
                            .border_color(if lit { rgb(0xFFFFFF) } else { T::border_strong() }),
                    );
                }
                let mut right_flags = div().flex().items_center().gap(px(3.0));
                for &c in &rev_led_prev.flag_right_rgb {
                    let lit = c != 0;
                    right_flags = right_flags.child(
                        div()
                            .w(px(8.0))
                            .h(px(12.0))
                            .rounded(px(2.5))
                            .bg(if lit { rgb(c) } else { T::surface() })
                            .border_1()
                            .border_color(if lit { rgb(0xFFFFFF) } else { T::border() }),
                    );
                }

                let led_status_txt = if rev_led_prev.test_running {
                    format!("● Testing: {}", rev_led_prev.active_pattern)
                } else if !rev_led_prev.last_action.is_empty() {
                    rev_led_prev.last_action.clone()
                } else if kill_leds_idle {
                    if in_game_now {
                        "In-Game (Sim/App controls LEDs)".into()
                    } else {
                        "Idle Auto-Off Active (kills frozen LEDs)".into()
                    }
                } else {
                    "Idle Auto-Off disabled".into()
                };

                div()
                    .p(px(7.0))
                    .rounded(px(7.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(if rev_led_prev.test_running {
                        T::accent()
                    } else {
                        T::border()
                    })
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
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child("Wheel RevLEDs & FlagLEDs"),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(9.0))
                                    .text_color(if rev_led_prev.test_running {
                                        T::cyan()
                                    } else {
                                        T::text_sec()
                                    })
                                    .child(led_status_txt),
                            ),
                    )
                    // Live mirrored 3L Flag + 9 RevLED + 3R Flag LED bar
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(T::bg())
                            .border_1()
                            .border_color(T::border())
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(left_flags)
                            .child(rev_strip)
                            .child(right_flags),
                    )
                    // Row 1: Reset/Unfreeze + Idle Kill Toggle + Restart Fanatec App
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(4.5))
                            .child(
                                pill_btn("hw-led-unfreeze", "↺ Unfreeze LEDs", true).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend.trigger_fanatec_led_unfreeze();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn(
                                    "hw-led-kill-idle",
                                    if kill_leds_idle {
                                        "🌙 Off When Idle: ON"
                                    } else {
                                        "🌙 Off When Idle: OFF"
                                    },
                                    kill_leds_idle,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let now_on = {
                                        let mut s = this.backend.settings.write();
                                        s.fanatec_kill_leds_idle = !s.fanatec_kill_leds_idle;
                                        s.save();
                                        s.fanatec_kill_leds_idle
                                    };
                                    if now_on
                                        && !this
                                            .backend
                                            .snapshot
                                            .read()
                                            .watchdog
                                            .phase
                                            .is_game_running()
                                    {
                                        this.backend.trigger_fanatec_led_unfreeze();
                                    } else {
                                        this.backend.set_toast(if now_on {
                                            "Auto-kill wheel RevLEDs when not in game: ON ✓"
                                        } else {
                                            "Auto-kill wheel RevLEDs when not in game: OFF"
                                        });
                                    }
                                    cx.notify();
                                })),
                            )
                            .child(
                                pill_btn("hw-led-hard-rst", "↻ Restart Fanatec App", false)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.backend.trigger_fanatec_led_hard_reset();
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Row 2: Interactive RevLED & FlagLED Test Buttons
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(4.5))
                            .child(
                                pill_btn("hw-led-test-rpm", "▶ RPM Sweep", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend
                                            .start_fanatec_rev_led_test(RevLedTestPattern::RpmSweep);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn("hw-led-test-flags", "🚩 Flag LEDs", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend
                                            .start_fanatec_rev_led_test(RevLedTestPattern::FlagCycle);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn("hw-led-test-all", "⚡ All LEDs", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend
                                            .start_fanatec_rev_led_test(RevLedTestPattern::AllPulse);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn("hw-led-all-off", "■ All Off", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend.stop_fanatec_rev_led_test();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
            }),
    );

    // Real-time Rotating Steering Wheel Indicator (GPUI Canvas!)
    let steer_deg = hw.steer_deg;
    let max_half = hw.steer_max_half_deg.max(90.0);
    let wheel_dial_card = modular_card(
        "Live Wheel Rotation",
        shell.edit_layout,
        div()
            .text_size(px(12.0))
            .font_weight(FontWeight::BOLD)
            .text_color(T::cyan())
            .child(format!("{steer_deg:+.1}°")),
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .child(render_rotating_wheel_canvas(steer_deg, max_half))
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(T::muted())
                    .child(format!("Range ±{max_half:.0}° · Live 1:1 Rotation")),
            ),
    );

    // ===================== ROW 2: COMPLETE FANATEC BASE SETTINGS (ALL 20 PARAMS) + WHEEL MOUSE EMULATION =====================
    // Determine active hardware slot & currently inspected slot (S_1..S_5, A_S)
    let active_slot_idx = if (1..=6).contains(&f.setup_index) {
        f.setup_index
    } else {
        1
    };
    let viewed_slot_idx = shell.selected_fanatec_slot.unwrap_or(active_slot_idx);
    let viewing_active = viewed_slot_idx == active_slot_idx;

    let viewed_slot = f
        .slots
        .iter()
        .find(|s| s.slot_index == viewed_slot_idx && s.loaded);

    let (
        v_sen, v_ff, v_sho, v_bli, v_ffs, v_dri, v_for, v_spr, v_dpr, v_ndp,
        v_nfr, v_brf, v_fei, v_mps, v_apm, v_int, v_nin, v_ful, v_bil, v_rot,
    ) = if let Some(s) = viewed_slot {
        (
            s.sen, s.ff, s.sho, s.bli, s.ffs, s.dri, s.for_val, s.spr, s.dpr, s.ndp,
            s.nfr, s.brf, s.fei, s.mps, s.apm, s.int_val, s.nin, s.ful, s.bil, s.rot,
        )
    } else {
        (
            f.sen, f.ff, f.sho, f.bli, f.ffs, f.dri, f.for_val, f.spr, f.dpr, f.ndp,
            f.nfr, f.brf, f.fei, f.mps, f.apm, f.int_val, f.nin, f.ful, f.bil, f.rot,
        )
    };

    let viewed_label = crate::backend::fanatec_hid_tuning::slot_index_to_label(viewed_slot_idx);

    let mps_str = match v_mps {
        0 => "AUTO",
        1 => "PULSE",
        2 => "CONST",
        3 => "ENC",
        _ => "AUTO",
    };
    let apm_str = match v_apm {
        0 => "BITE PT",
        1 => "CLU+HB",
        2 => "BRK+THR",
        3 => "ANALOG",
        _ => "BITE PT",
    };
    let sen_str = if v_sen == 0 { "AUTO".into() } else { format!("{}°", v_sen) };
    let bli_str = if v_bli >= 101 { "OFF".into() } else { format!("{}%", v_bli) };
    let int_str = if v_int == 0 { "OFF".into() } else { format!("{}", v_int) };
    let dri_str = if v_dri == 0 { "OFF".into() } else { format!("{:+}", v_dri) };
    let ffs_str = if v_ffs == 0 { "LINEAR" } else { "PEAK" };
    let ful_str = if f.full_force_supported { format!("{}%", v_ful) } else { "N/A".into() };

    // All-6-Slots Overview & Selector Strip (S_1..S_5 & A_S)
    let mut slots_bar = div().flex().gap(px(5.0));
    for idx in 1u8..=6 {
        let s_lbl = crate::backend::fanatec_hid_tuning::slot_index_to_label(idx);
        let is_active = idx == active_slot_idx;
        let is_viewed = idx == viewed_slot_idx;
        let slot_data = f.slots.iter().find(|s| s.slot_index == idx && s.loaded);

        let summary = if let Some(sd) = slot_data {
            format!("FF {} · BRF {} · NDP {}", sd.ff, sd.brf, sd.ndp)
        } else if is_active && f.connected {
            format!("FF {} · BRF {} · NDP {}", f.ff, f.brf, f.ndp)
        } else {
            "Scan Slots".into()
        };

        slots_bar = slots_bar.child(
            div()
                .id(SharedString::from(format!("ft-slot-tab-{idx}")))
                .flex_1()
                .min_w_0()
                .px(px(7.0))
                .py(px(5.0))
                .rounded(px(5.5))
                .bg(if is_viewed {
                    T::accent_bg()
                } else if is_active {
                    rgba(0x22C55E18)
                } else {
                    T::well()
                })
                .border_1()
                .border_color(if is_viewed {
                    T::accent()
                } else if is_active {
                    T::ok()
                } else {
                    T::border()
                })
                .hover(|s| s.bg(T::hover()))
                .cursor_pointer()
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
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if is_viewed {
                                    T::accent()
                                } else if is_active {
                                    T::ok()
                                } else {
                                    T::text()
                                })
                                .child(s_lbl),
                        )
                        .when(is_active, |d| {
                            d.child(
                                div()
                                    .px(px(4.0))
                                    .py(px(0.5))
                                    .rounded(px(3.0))
                                    .bg(T::ok_bg())
                                    .text_size(px(8.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::ok())
                                    .child("● ACTIVE"),
                            )
                        }),
                )
                .child(
                    div()
                        .font_family("Consolas")
                        .text_size(px(8.5))
                        .text_color(if is_viewed { T::text() } else { T::text_sec() })
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(summary),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_fanatec_slot = Some(idx);
                    cx.notify();
                })),
        );
    }

    // Helper to build an interactive Fanatec Tuning Menu tile with inline − / + steppers
    let param_tile = |id_tag: &'static str,
                      code: &'static str,
                      name: &'static str,
                      value_str: String,
                      val_color: Rgba,
                      param_id: Option<i32>,
                      offset: usize,
                      dec_val: i32,
                      inc_val: i32,
                      cx: &mut Context<RigmasterShell>|
     -> Div {
        let dec_btn = div()
            .id(SharedString::from(format!("ft-{id_tag}-dn")))
            .w(px(19.0))
            .h(px(17.0))
            .rounded(px(3.5))
            .bg(T::elevated())
            .border_1()
            .border_color(T::border())
            .hover(|s| s.bg(T::hover()).border_color(T::accent()))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.5))
            .font_weight(FontWeight::BOLD)
            .text_color(T::text())
            .cursor_pointer()
            .child("−")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.backend.request_fanatec_slot_param(
                    viewed_slot_idx,
                    param_id,
                    offset,
                    dec_val,
                    code,
                );
                cx.notify();
            }));

        let inc_btn = div()
            .id(SharedString::from(format!("ft-{id_tag}-up")))
            .w(px(19.0))
            .h(px(17.0))
            .rounded(px(3.5))
            .bg(T::elevated())
            .border_1()
            .border_color(T::border())
            .hover(|s| s.bg(T::hover()).border_color(T::accent()))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.5))
            .font_weight(FontWeight::BOLD)
            .text_color(T::text())
            .cursor_pointer()
            .child("+")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.backend.request_fanatec_slot_param(
                    viewed_slot_idx,
                    param_id,
                    offset,
                    inc_val,
                    code,
                );
                cx.notify();
            }));

        div()
            .flex_1()
            .min_w_0()
            .px(px(7.0))
            .py(px(5.0))
            .rounded(px(5.0))
            .bg(T::well())
            .border_1()
            .border_color(T::border())
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::muted())
                            .child(code),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(val_color)
                            .child(value_str),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(8.5))
                            .text_color(T::text_sec())
                            .child(name),
                    )
                    .child(div().flex().gap(px(3.0)).flex_shrink_0().child(dec_btn).child(inc_btn)),
            )
    };

    // Compute step values for all 20 Fanatec base parameters (SEN raw byte = deg/10, 253 = AUTO)
    let sen_raw = if v_sen == 0 { 253i32 } else { (v_sen / 10) as i32 };
    let sen_dec = if sen_raw >= 253 { 108 } else { (sen_raw - 9).max(9) };
    let sen_inc = if sen_raw >= 252 { 253 } else { (sen_raw + 9).min(253) };
    let bli_dec = if v_bli >= 101 { 100 } else { v_bli.saturating_sub(5) as i32 };
    let bli_inc = if v_bli >= 100 { 101 } else { (v_bli + 5).min(101) as i32 };
    let dri_dec = (v_dri as i32 - 1).max(-5);
    let dri_inc = (v_dri as i32 + 1).min(3);

    let tuning_row1 = div()
        .flex()
        .gap(px(6.0))
        .child(param_tile("sen", "SEN", "Angle", sen_str, T::accent(), Some(0x01), 1, sen_dec, sen_inc, cx))
        .child(param_tile("ff", "FF", "Overall FFB", format!("{}%", v_ff), T::accent(), Some(0x02), 2, v_ff.saturating_sub(5) as i32, (v_ff + 5).min(100) as i32, cx))
        .child(param_tile("ffs", "FFS", "FFB Scale", ffs_str.into(), T::cyan(), Some(0x05), 5, 0, 1, cx))
        .child(param_tile("ndp", "NDP", "Nat Damper", format!("{}%", v_ndp), T::text(), Some(0x0B), 11, v_ndp.saturating_sub(5) as i32, (v_ndp + 5).min(100) as i32, cx))
        .child(param_tile("nfr", "NFR", "Nat Friction", format!("{}%", v_nfr), T::text(), Some(0x0C), 12, v_nfr.saturating_sub(5) as i32, (v_nfr + 5).min(100) as i32, cx));

    let tuning_row2 = div()
        .flex()
        .gap(px(6.0))
        .child(param_tile("nin", "NIN", "Nat Inertia", format!("{}%", v_nin), T::text(), Some(0x13), 19, v_nin.saturating_sub(5) as i32, (v_nin + 5).min(100) as i32, cx))
        .child(param_tile("int", "INT", "FFB Interp", int_str, T::cyan(), Some(0x12), 18, v_int.saturating_sub(1) as i32, (v_int + 1).min(20) as i32, cx))
        .child(param_tile("fei", "FEI", "Force Int", format!("{}", v_fei), T::accent(), Some(0x0F), 15, v_fei.saturating_sub(10) as i32, (v_fei + 10).min(100) as i32, cx))
        .child(param_tile("for", "FOR", "Force Eff", format!("{}%", v_for), T::text(), Some(0x08), 8, v_for.saturating_sub(10) as i32, (v_for + 10).min(120) as i32, cx))
        .child(param_tile("spr", "SPR", "Spring Eff", format!("{}%", v_spr), T::text(), Some(0x09), 9, v_spr.saturating_sub(10) as i32, (v_spr + 10).min(120) as i32, cx));

    let tuning_row3 = div()
        .flex()
        .gap(px(6.0))
        .child(param_tile("dpr", "DPR", "Damper Eff", format!("{}%", v_dpr), T::text(), Some(0x0A), 10, v_dpr.saturating_sub(10) as i32, (v_dpr + 10).min(120) as i32, cx))
        .child(param_tile("sho", "SHO", "Shock / Vib", format!("{}%", v_sho), T::text(), Some(0x03), 3, v_sho.saturating_sub(10) as i32, (v_sho + 10).min(100) as i32, cx))
        .child(param_tile("bli", "BLI", "Brake Ind", bli_str, T::text_sec(), None, 4, bli_dec, bli_inc, cx))
        .child(param_tile("brf", "BRF", "Brake Force", format!("{}%", v_brf), T::err(), None, 13, v_brf.saturating_sub(5) as i32, (v_brf + 5).min(100) as i32, cx))
        .child(param_tile("dri", "DRI", "Drift Mode", dri_str, T::text_sec(), Some(0x07), 7, dri_dec, dri_inc, cx));

    let tuning_row4 = div()
        .flex()
        .gap(px(6.0))
        .child(param_tile("mps", "MPS", "Multi-Pos", mps_str.into(), T::cyan(), Some(0x10), 16, v_mps.saturating_sub(1) as i32, (v_mps + 1).min(3) as i32, cx))
        .child(param_tile("apm", "APM", "Adv Paddles", apm_str.into(), T::cyan(), None, 17, v_apm.saturating_sub(1) as i32, (v_apm + 1).min(3) as i32, cx))
        .child(param_tile("ful", "FUL", "FullForce", ful_str, T::muted(), Some(0x14), 20, v_ful.saturating_sub(5) as i32, (v_ful + 5).min(100) as i32, cx))
        .child(param_tile("bil", "BIL", "Btn Illum", if v_bil == 0 { "ON".into() } else { "OFF".into() }, T::text_sec(), Some(0x15), 21, 1, 0, cx))
        .child(param_tile("rot", "ROT", "Disp Rot", if v_rot == 0 { "ON".into() } else { "OFF".into() }, T::text_sec(), Some(0x16), 22, 1, 0, cx));

    // Quick Copy-Slot Action Bar: copy viewed slot's 20 settings into any target slot S_1..S_5
    let mut copy_bar = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .px(px(7.0))
        .py(px(4.0))
        .rounded(px(5.0))
        .bg(T::elevated())
        .border_1()
        .border_color(T::border())
        .child(
            div()
                .text_size(px(9.5))
                .text_color(T::text_sec())
                .child(format!(
                    "Editing {viewed_label} directly via HID · Use − / + on any setting to write to base"
                )),
        );
    let mut copy_btns = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(9.5))
                .text_color(T::muted())
                .child(format!("Copy {viewed_label} →")),
        );
    for dst_idx in 1u8..=5 {
        if dst_idx == viewed_slot_idx {
            continue;
        }
        let dst_lbl = crate::backend::fanatec_hid_tuning::slot_index_to_label(dst_idx);
        copy_btns = copy_btns.child(
            div()
                .id(SharedString::from(format!("ft-copy-{viewed_slot_idx}-to-{dst_idx}")))
                .px(px(6.0))
                .py(px(1.5))
                .rounded(px(3.5))
                .bg(T::surface())
                .border_1()
                .border_color(T::border())
                .hover(|s| s.bg(T::accent_bg()).border_color(T::accent()))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(T::text())
                .cursor_pointer()
                .child(dst_lbl)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_fanatec_slot = Some(dst_idx);
                    this.backend.request_fanatec_copy_slot(viewed_slot_idx, dst_idx);
                    cx.notify();
                })),
        );
    }
    copy_bar = copy_bar.child(copy_btns);

    let fanatec_tuning_card = modular_card(
        &format!(
            "Fanatec Wheel Base — All 6 Setup Slots & 20 Settings (Viewing {viewed_label}{})",
            if viewing_active { " · Active on Base" } else { " · Preview" }
        ),
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .when(!viewing_active && f.hid_tuning_active, |d| {
                d.child(
                    pill_btn(
                        "ft-activate-slot",
                        format!("⚡ Activate {viewed_label} on Base"),
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.backend.request_fanatec_select_slot(viewed_slot_idx);
                        cx.notify();
                    })),
                )
            })
            .child(status_pill(
                f.connected,
                &format!("{} · {:.0} Nm", slot_label, f.max_torque_nm),
                "OFFLINE",
            ))
            .child(
                pill_btn("ft-scan-slots", "↻ Scan Slots", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.backend.request_fanatec_scan_slots();
                        cx.notify();
                    },
                )),
            )
            .child(
                pill_btn("ft-defaults", "↺ Defaults", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.backend.request_fanatec_defaults();
                        cx.notify();
                    },
                )),
            ),
        div()
            .flex()
            .flex_col()
            .gap(px(5.5))
            .child(slots_bar)
            .child(copy_bar)
            .child(tuning_row1)
            .child(tuning_row2)
            .child(tuning_row3)
            .child(tuning_row4),
    );

    // Fanatec Wheel Mouse Emulation Card (Live Native Driver Detection + Rigmaster Fallback + Non-Blocking Learn)
    let native_mouse_on = hw.fanatec_native_mouse_state == FanatecMouseEmulDetect::ActiveNative;
    let any_mouse_on = hw.mouse_emul_active || native_mouse_on;
    let mouse_badge_text = if hw.mouse_emul_active {
        if hw.mouse_emul_moving { "RIGMASTER MOVING" } else { "RIGMASTER ON" }
    } else if native_mouse_on {
        if hw.mouse_emul_moving { "FANATEC MOVING" } else { "FANATEC ON" }
    } else if hw.fanatec_native_mouse_state == FanatecMouseEmulDetect::InactiveNative {
        "OFF (DETECTED)"
    } else {
        "NUDGE STICK"
    };

    let mouse_card = modular_card(
        "Fanatec Wheel Mouse Emulation",
        shell.edit_layout,
        status_pill(any_mouse_on, mouse_badge_text, mouse_badge_text),
        div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .child(
                div()
                    .p(px(7.0))
                    .rounded(px(6.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(if any_mouse_on { T::ok() } else { T::border() })
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .text_size(px(10.5))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(div().text_color(T::text_sec()).child("Fanatec Virtual Mouse Driver"))
                            .child(status_pill(f.virtual_mouse_driver_ok, "OK", "MISSING")),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(div().text_color(T::text_sec()).child("Fanatec Native Emulation"))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(match hw.fanatec_native_mouse_state {
                                        FanatecMouseEmulDetect::ActiveNative => T::ok(),
                                        FanatecMouseEmulDetect::InactiveNative => T::warn(),
                                        FanatecMouseEmulDetect::Untested => T::muted(),
                                    })
                                    .child(match hw.fanatec_native_mouse_state {
                                        FanatecMouseEmulDetect::ActiveNative => {
                                            format!("● ON ({} moves)", hw.fanatec_native_mouse_moves)
                                        }
                                        FanatecMouseEmulDetect::InactiveNative => {
                                            "○ OFF (stick did not move cursor)".into()
                                        }
                                        FanatecMouseEmulDetect::Untested => {
                                            "Nudge wheel stick to verify".into()
                                        }
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(div().text_color(T::text_sec()).child("Cursor Activity Check"))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if hw.mouse_emul_moving {
                                        T::cyan()
                                    } else if hw.mouse_emul_cursor_moves > 0 || native_mouse_on {
                                        T::ok()
                                    } else {
                                        T::muted()
                                    })
                                    .child(if hw.mouse_emul_moving {
                                        format!(
                                            "● Moving ({:+}, {:+})",
                                            hw.mouse_emul_last_delta.0, hw.mouse_emul_last_delta.1
                                        )
                                    } else if hw.mouse_emul_cursor_moves > 0 {
                                        format!("✓ Rigmaster ({} moves)", hw.mouse_emul_cursor_moves)
                                    } else if native_mouse_on {
                                        "✓ Fanatec driver active".into()
                                    } else if mouse_cfg.enabled {
                                        "Ready — move stick/POV".into()
                                    } else {
                                        "Standby".into()
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(5.0))
                    .child(
                        pill_btn(
                            "mouse-enable-fanatec-native",
                            if native_mouse_on && !mouse_cfg.enabled {
                                "● Fanatec Native ON"
                            } else {
                                "🖱 Enable Fanatec Native"
                            },
                            !native_mouse_on && !mouse_cfg.enabled,
                        )
                        .flex_1()
                        .on_click(cx.listener(|this, _, _, cx| {
                            {
                                let mut s = this.backend.settings.write();
                                s.wheel_mouse.enabled = false;
                                s.save();
                            }
                            this.backend.request_recalibrate_hw();
                            match crate::backend::hardware_inputs::open_fanatec_native_mouse_settings() {
                                Ok(msg) => this.backend.set_toast(msg),
                                Err(e) => this.backend.set_toast(e),
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        pill_btn(
                            "mouse-emul-toggle",
                            if mouse_cfg.enabled {
                                "⚡ Rigmaster 240Hz: ON"
                            } else {
                                "⚡ Rigmaster 240Hz: OFF"
                            },
                            mouse_cfg.enabled,
                        )
                        .flex_1()
                        .on_click(cx.listener(|this, _, _, cx| {
                            let next = {
                                let mut s = this.backend.settings.write();
                                s.wheel_mouse.enabled = !s.wheel_mouse.enabled;
                                s.save();
                                s.wheel_mouse.enabled
                            };
                            this.backend.set_toast(if next {
                                "Rigmaster 240Hz Sub-Pixel Mouse Emulation ENABLED"
                            } else {
                                "Rigmaster Mouse Emulation disabled (Fanatec native driver free)"
                            });
                            cx.notify();
                        })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(5.0))
                    .text_size(px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.0))
                            .child(
                                pill_btn(
                                    "mouse-src-stick",
                                    if mouse_cfg.use_analog_stick { "✓ Stick" } else { "Stick" },
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.wheel_mouse.use_analog_stick = !s.wheel_mouse.use_analog_stick;
                                    s.save();
                                    cx.notify();
                                })),
                            )
                            .child(
                                pill_btn(
                                    "mouse-src-pov",
                                    if mouse_cfg.use_pov_hat { "✓ POV" } else { "POV" },
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.wheel_mouse.use_pov_hat = !s.wheel_mouse.use_pov_hat;
                                    s.save();
                                    cx.notify();
                                })),
                            )
                            .child(
                                pill_btn(
                                    "mouse-inv-x",
                                    if mouse_cfg.invert_x { "✓ Flip X" } else { "Flip X" },
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let next = {
                                        let mut s = this.backend.settings.write();
                                        s.wheel_mouse.invert_x = !s.wheel_mouse.invert_x;
                                        s.save();
                                        s.wheel_mouse.invert_x
                                    };
                                    this.backend.set_toast(format!(
                                        "Wheel Mouse X-Axis Invert: {}",
                                        if next { "ON (Fanatec standard)" } else { "OFF" }
                                    ));
                                    cx.notify();
                                })),
                            )
                            .child(
                                pill_btn(
                                    "mouse-inv-y",
                                    if mouse_cfg.invert_y { "✓ Flip Y" } else { "Flip Y" },
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let next = {
                                        let mut s = this.backend.settings.write();
                                        s.wheel_mouse.invert_y = !s.wheel_mouse.invert_y;
                                        s.save();
                                        s.wheel_mouse.invert_y
                                    };
                                    this.backend.set_toast(format!(
                                        "Wheel Mouse Y-Axis Invert: {}",
                                        if next { "ON" } else { "OFF" }
                                    ));
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(div().text_color(T::text_sec()).child(format!("Speed {:.0}", mouse_cfg.speed_px)))
                            .child(
                                pill_btn("mouse-spd-dn", "−", false).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.wheel_mouse.speed_px = (s.wheel_mouse.speed_px - 2.0).max(4.0);
                                        s.save();
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                pill_btn("mouse-spd-up", "+", false).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.wheel_mouse.speed_px = (s.wheel_mouse.speed_px + 2.0).min(32.0);
                                        s.save();
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .text_size(px(10.0))
                    .child(
                        pill_btn(
                            "mouse-learn-l",
                            if learn_target == Some(1) {
                                "Press Btn… (Cancel)".into()
                            } else {
                                format!("L-Click: B{} [Learn]", mouse_cfg.left_click_btn)
                            },
                            learn_target == Some(1),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let cur = *this.backend.mouse_learn_target.read();
                            if cur == Some(1) {
                                *this.backend.mouse_learn_target.write() = None;
                                this.backend.set_toast("Cancelled Left-Click button learn");
                            } else {
                                *this.backend.mouse_learn_target.write() = Some(1);
                                this.backend.set_toast("Press any button on your Fanatec wheel to bind Mouse Left-Click");
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        pill_btn(
                            "mouse-learn-r",
                            if learn_target == Some(2) {
                                "Press Btn… (Cancel)".into()
                            } else {
                                format!("R-Click: B{} [Learn]", mouse_cfg.right_click_btn)
                            },
                            learn_target == Some(2),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            let cur = *this.backend.mouse_learn_target.read();
                            if cur == Some(2) {
                                *this.backend.mouse_learn_target.write() = None;
                                this.backend.set_toast("Cancelled Right-Click button learn");
                            } else {
                                *this.backend.mouse_learn_target.write() = Some(2);
                                this.backend.set_toast("Press any button on your Fanatec wheel to bind Mouse Right-Click");
                            }
                            cx.notify();
                        })),
                    ),
            ),
    );

    // ===================== MIDDLE ROW: PEDALS + MOZA HANDBRAKE + MOZA SHIFTER =====================
    let pedals_card = modular_card(
        "Live Pedals Telemetry",
        shell.edit_layout,
        status_pill(hw.wheelbase_hid_connected, "LIVE HID", "WAITING"),
        div()
            .flex()
            .flex_col()
            .gap(px(9.0))
            .child(pedal_bar("Throttle", hw.throttle_pct, T::ok()))
            .child(pedal_bar("Brake (Load Cell)", hw.brake_pct, T::err()))
            .child(pedal_bar("Clutch", hw.clutch_pct, T::cyan())),
    );

    // Moza Handbrake curve visualization
    let live_bin = (hw.moza_hb_raw * 19.0).round() as usize;
    let mut curve_bars = div()
        .h(px(74.0))
        .p(px(5.0))
        .rounded(px(6.0))
        .bg(T::well())
        .border_1()
        .border_color(T::border())
        .flex()
        .items_end()
        .gap(px(3.0));

    let hb_pulling = hw.moza_hb_raw > 0.015;
    for i in 0..20usize {
        let x = i as f32 / 19.0;
        let y = hb_cfg.evaluate(x);
        let h_px = (y * 60.0).max(3.0);
        let in_dz = x < hb_cfg.deadzone_min || x > hb_cfg.deadzone_max;
        let is_live = hb_pulling && i == live_bin;
        let is_filled = hb_pulling && i < live_bin;
        let (fill, border_col) = if is_live {
            (T::warn(), T::warn())
        } else if is_filled {
            (T::accent(), T::accent())
        } else if in_dz {
            // Subtle dimmed deadzone silhouette
            (rgba(0xFFFFFF0D), rgba(0xFFFFFF18))
        } else {
            // Unlit curve preview silhouette (clearly shows curve shape without looking active at 0%)
            (T::elevated(), T::border_strong())
        };
        curve_bars = curve_bars.child(
            div()
                .flex_1()
                .h(px(h_px))
                .rounded(px(2.0))
                .bg(fill)
                .border_1()
                .border_color(border_col),
        );
    }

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
                .px(px(6.0))
                .py(px(2.5))
                .rounded(px(4.0))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .text_size(px(10.0))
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

    let handbrake_card = modular_card(
        format!("Moza {}", hw.moza_hb_name),
        shell.edit_layout,
        status_pill(hw.moza_hb_connected, "CONNECTED", "WAITING"),
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(presets_row)
                    .child(
                        div()
                            .text_size(px(10.5))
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
                    .text_size(px(10.5))
                    .text_color(T::text_sec())
                    .child(format!(
                        "DZ {:.0}%–{:.0}%",
                        hb_cfg.deadzone_min * 100.0,
                        hb_cfg.deadzone_max * 100.0
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(px(4.0))
                            .child(
                                pill_btn("hb-dz-up", "Min +2%", false).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.handbrake.deadzone_min = (s.handbrake.deadzone_min + 0.02).min(0.25);
                                        s.save();
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                pill_btn("hb-dz-dn", "Min −2%", false).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.handbrake.deadzone_min = (s.handbrake.deadzone_min - 0.02).max(0.0);
                                        s.save();
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            ),
    );

    // Moza Shifter (auto-switches between SGP Sequential & HGP H-Pattern!)
    let shifter_body = if hw.moza_shifter_is_sequential {
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .h(px(44.0))
                            .rounded(px(6.0))
                            .bg(if hw.moza_shifter_pulse == "DN" { T::accent_cta() } else { T::elevated() })
                            .border_1()
                            .border_color(if hw.moza_shifter_pulse == "DN" { T::accent() } else { T::border() })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .child("▼ SHIFT DN"),
                    )
                    .child(
                        div()
                            .w(px(58.0))
                            .h(px(52.0))
                            .rounded(px(7.0))
                            .bg(T::accent_bg())
                            .border_1()
                            .border_color(T::accent())
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::accent())
                            .child(hw.moza_shifter_gear.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h(px(44.0))
                            .rounded(px(6.0))
                            .bg(if hw.moza_shifter_pulse == "UP" { T::accent_cta() } else { T::elevated() })
                            .border_1()
                            .border_color(if hw.moza_shifter_pulse == "UP" { T::accent() } else { T::border() })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .child("▲ SHIFT UP"),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(T::text_sec())
                    .child(if hw.moza_shifter_buttons.is_empty() {
                        "Sequential Mode · Pull or push lever to test".into()
                    } else {
                        format!("Active Shifter Buttons: {:?}", hw.moza_shifter_buttons)
                    }),
            )
    } else {
        let top_gears = ["R", "1", "3", "5", "7"];
        let bot_gears = ["N", "2", "4", "6", "SEQ"];
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(gear_row(&top_gears, &hw.moza_shifter_gear))
            .child(gear_row(&bot_gears, &hw.moza_shifter_gear))
    };

    let shifter_card = modular_card(
        format!("Moza {}", hw.moza_shifter_name),
        shell.edit_layout,
        status_pill(
            hw.moza_shifter_connected,
            if hw.moza_shifter_is_sequential { "SGP SEQ" } else { "HGP H-GATE" },
            "WAITING",
        ),
        shifter_body,
    );

    // ===================== BOTTOM SECTION: SWITCH BETWEEN LIVE USB HID & 5-BRAND CATALOG =====================
    let bottom_switcher = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .child(
                    pill_btn(
                        "hw-tab-hid",
                        format!("Live USB HID Controllers ({})", hw.joysticks.len()),
                        shell.hardware_tab == 0,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.hardware_tab = 0;
                        cx.notify();
                    })),
                )
                .child(
                    pill_btn(
                        "hw-tab-catalog",
                        "5-Brand Wheel & Base Catalog (Fanatec · Simagic · Simucube · Moza · Logitech)",
                        shell.hardware_tab == 1,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.hardware_tab = 1;
                        cx.notify();
                    })),
                ),
        )
        .child(
            pill_btn("hw-rezero-btn", "⌖ Zero Rest Axes", false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.backend.request_recalibrate_hw();
                    cx.notify();
                },
            )),
        );

    let bottom_panel = if shell.hardware_tab == 0 {
        let mut raw_list = div().flex().flex_col().gap(px(4.0));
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
                        "#{} {} (VID:{:04X} PID:{:04X} · {}ax/{}btn)",
                        j.id, j.name, j.vid, j.pid, j.num_axes, j.num_buttons
                    ))
                    .child(
                        div()
                            .text_color(T::cyan())
                            .child(format!(
                                "X:{:.0}% Y:{:.0}% Z:{:.0}% Rx:{:.0}% Ry:{:.0}% Rz:{:.0}% S0:{:.0}% S1:{:.0}% Btn:{:?}",
                                j.x * 100.0,
                                j.y * 100.0,
                                j.z * 100.0,
                                j.rx * 100.0,
                                j.ry * 100.0,
                                j.rz * 100.0,
                                j.s0 * 100.0,
                                j.s1 * 100.0,
                                j.active_buttons
                            )),
                    ),
            );
        }
        modular_card(
            "Detected DirectInput8 Controllers (All 8 Axes & 128 Buttons Live)",
            shell.edit_layout,
            div().text_size(px(10.5)).text_color(T::muted()).child("DirectInput8 · 30Hz"),
            raw_list,
        )
    } else {
        render_catalog_browser(shell, &hw.detected_profile, cx)
    };

    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        // Hero Row: Base Image + Wheel Image + Rotating Wheel Dial
        .child(
            div()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(base_card))
                .child(div().flex_1().child(wheel_card))
                .child(div().w(px(230.0)).flex_shrink_0().child(wheel_dial_card)),
        )
        // Row 2: Complete Fanatec Base Tuning Menu (All 20 Settings) + Wheel Mouse Emulation
        .child(
            div()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().min_w_0().child(fanatec_tuning_card))
                .child(div().w(px(395.0)).flex_shrink_0().child(mouse_card)),
        )
        // Row 3: Pedals + Moza Handbrake + Moza Shifter
        .child(
            div()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(pedals_card))
                .child(div().flex_1().child(handbrake_card))
                .child(div().flex_1().child(shifter_card)),
        )
        .child(bottom_switcher)
        .child(div().flex_1().child(bottom_panel))
}

/// Renders a real-time 1:1 rotating steering wheel dial using GPUI `canvas()` + `PathBuilder`.
fn render_rotating_wheel_canvas(steer_deg: f32, max_half_deg: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let cx = bounds.origin.x + bounds.size.width / 2.0;
            let cy = bounds.origin.y + bounds.size.height / 2.0;
            let r = (bounds.size.width.min(bounds.size.height) * 0.43).max(px(30.0));
            let rad_rot = steer_deg.to_radians();

            // Helper: point on circle where angle=0 is 12-o'clock (top)
            let pt_at = |angle_rad: f32, radius: Pixels| -> Point<Pixels> {
                point(cx + radius * angle_rad.sin(), cy - radius * angle_rad.cos())
            };

            // 1. Subtle outer degree tick marks (-135°..+135° visual dial reference)
            for deg_tick in (-135..=135).step_by(45) {
                let a = (deg_tick as f32).to_radians();
                let mut pb = PathBuilder::stroke(px(if deg_tick == 0 { 2.0 } else { 1.0 }));
                pb.move_to(pt_at(a, r * 1.08));
                pb.line_to(pt_at(a, r * 1.18));
                if let Ok(path) = pb.build() {
                    window.paint_path(
                        path,
                        if deg_tick == 0 { T::accent() } else { T::border_strong() },
                    );
                }
            }

            // 2. Live cyan rotation sweep arc from 0° to steer_deg (clamped visually to ±360°)
            let visual_deg = steer_deg.clamp(-max_half_deg, max_half_deg).clamp(-350.0, 350.0);
            if visual_deg.abs() > 1.5 {
                let steps = ((visual_deg.abs() / 6.0).ceil() as usize).max(4);
                let mut pb = PathBuilder::stroke(px(3.5));
                for i in 0..=steps {
                    let a = (visual_deg * (i as f32 / steps as f32)).to_radians();
                    let p = pt_at(a, r * 1.13);
                    if i == 0 { pb.move_to(p); } else { pb.line_to(p); }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::cyan());
                }
            }

            // 3. Steering wheel outer rim circle
            {
                let mut pb = PathBuilder::stroke(px(9.0));
                let segs = 48;
                for i in 0..=segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let p = pt_at(a, r);
                    if i == 0 { pb.move_to(p); } else { pb.line_to(p); }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgb(0x2D2A26));
                }
            }

            // 4. Rotating 3 spokes (Left -90°, Right +90°, Bottom +180°) rotated by `rad_rot`
            for spoke_deg in [-90.0f32, 90.0, 180.0] {
                let a = rad_rot + spoke_deg.to_radians();
                let mut pb = PathBuilder::stroke(px(6.5));
                pb.move_to(pt_at(a, r * 0.22));
                pb.line_to(pt_at(a, r * 0.90));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, rgb(0x46413B));
                }
            }

            // 5. Rotating bright Motorsport Amber 12-o'clock top center stripe!
            {
                let mut pb = PathBuilder::stroke(px(10.0));
                let a0 = rad_rot - 0.11;
                let a1 = rad_rot + 0.11;
                pb.move_to(pt_at(a0, r));
                pb.line_to(pt_at(rad_rot, r));
                pb.line_to(pt_at(a1, r));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::accent());
                }
            }

            // 6. Center hub ring
            {
                let mut pb = PathBuilder::stroke(px(4.5));
                let segs = 24;
                for i in 0..=segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let p = pt_at(a, r * 0.24);
                    if i == 0 { pb.move_to(p); } else { pb.line_to(p); }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::accent_cta());
                }
            }
        },
    )
    .w(px(152.0))
    .h(px(136.0))
}

fn render_catalog_browser(
    shell: &RigmasterShell,
    detected: &hardware_catalog::DetectedRigProfile,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let brands = Brand::all();
    let sel_brand = brands[shell.catalog_brand_idx.min(brands.len() - 1)];
    let bases: Vec<_> = hardware_catalog::all_wheel_bases()
        .into_iter()
        .filter(|b| b.brand == sel_brand)
        .collect();
    let wheels: Vec<_> = hardware_catalog::all_steering_wheels()
        .into_iter()
        .filter(|w| w.brand == sel_brand)
        .collect();

    let mut brand_tabs = div().flex().gap(px(5.0));
    for (idx, b) in brands.iter().enumerate() {
        let active = idx == shell.catalog_brand_idx;
        brand_tabs = brand_tabs.child(
            div()
                .id(SharedString::from(format!("cat-brand-{idx}")))
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(5.0))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .text_size(px(11.0))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .cursor_pointer()
                .child(b.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.catalog_brand_idx = idx;
                    cx.notify();
                })),
        );
    }

    let mut base_grid = div().flex().flex_wrap().gap(px(8.0));
    for b in &bases {
        let is_det = detected.base.as_ref().map(|d| d.id == b.id).unwrap_or(false);
        let pids_str = b
            .usb_pids
            .iter()
            .map(|p| format!("{p:04X}"))
            .collect::<Vec<_>>()
            .join("/");
        let im = hardware_image(b.image_key);
        base_grid = base_grid.child(
            div()
                .w(px(290.0))
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(T::elevated())
                .border_1()
                .border_color(if is_det { T::ok() } else { T::border() })
                .flex()
                .items_center()
                .gap(px(8.0))
                .when_some(im, |d, image| {
                    d.child(img(image).w(px(52.0)).h(px(52.0)).rounded(px(5.0)))
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text())
                                .child(b.name),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(T::text_sec())
                                .child(format!("{:.1} Nm · {}", b.max_torque_nm, b.drive_type)),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(if is_det { T::ok() } else { T::muted() })
                                .child(if is_det {
                                    format!("● DETECTED · VID:{:04X} PID:{pids_str}", b.usb_vid)
                                } else {
                                    format!("VID:{:04X} PID:{pids_str}", b.usb_vid)
                                }),
                        ),
                ),
        );
    }

    let mut wheel_grid = div().flex().flex_wrap().gap(px(8.0));
    for w in &wheels {
        let is_det = detected.wheel.as_ref().map(|d| d.id == w.id).unwrap_or(false);
        let im = hardware_image(w.image_key);
        wheel_grid = wheel_grid.child(
            div()
                .w(px(290.0))
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(T::elevated())
                .border_1()
                .border_color(if is_det { T::ok() } else { T::border() })
                .flex()
                .items_center()
                .gap(px(8.0))
                .when_some(im, |d, image| {
                    d.child(img(image).w(px(52.0)).h(px(52.0)).rounded(px(5.0)))
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text())
                                .child(w.name),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(T::text_sec())
                                .child(format!("Ø {} mm · {}", w.diameter_mm, w.form_factor.label())),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(if is_det { T::ok() } else { T::muted() })
                                .child(if is_det {
                                    "● DETECTED ON RIG".into()
                                } else {
                                    format!(
                                        "{} · {}",
                                        if w.has_display { "Display" } else { "Standard" },
                                        if w.has_rev_leds { "RevLEDs" } else { "No LEDs" }
                                    )
                                }),
                        ),
                ),
        );
    }

    modular_card(
        format!(
            "{} Indexed Detection Profiles ({} Bases · {} Wheels)",
            sel_brand.label(),
            bases.len(),
            wheels.len()
        ),
        shell.edit_layout,
        brand_tabs,
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(T::text_sec())
                    .child("WHEEL BASES"),
            )
            .child(base_grid)
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(T::text_sec())
                    .child("STEERING WHEELS & HUBS"),
            )
            .child(wheel_grid),
    )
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
                .h(px(10.0))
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

fn meta_chip(text: &str, color: Rgba) -> Div {
    div()
        .px(px(6.0))
        .py(px(1.5))
        .rounded(px(4.0))
        .bg(T::elevated())
        .border_1()
        .border_color(T::border())
        .text_size(px(9.5))
        .text_color(color)
        .child(text.to_string())
}

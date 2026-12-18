use crate::backend::audio_sonar;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, render_led_meters, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_audio(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let snap = shell.backend.snapshot.read().clone();
    let overlay = shell.backend.settings.read().overlay.clone();
    let sonar = &snap.sonar;
    let meter = &snap.audio_meter;

    // Device list buttons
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

    let speakers = [
        ("FL", 440.0),
        ("C", 523.0),
        ("FR", 587.0),
        ("SL", 392.0),
        ("SR", 392.0),
        ("RL", 330.0),
        ("RR", 330.0),
        ("LFE 42Hz", 42.0),
    ];
    let mut spk_grid = div().flex().flex_wrap().gap(px(6.0));
    for (idx, (lbl, freq)) in speakers.iter().enumerate() {
        let f = *freq;
        let is_lfe = *lbl == "LFE 42Hz";
        let label_s = lbl.to_string();
        spk_grid = spk_grid.child(
            pill_btn(SharedString::from(format!("spk-test-{idx}")), label_s.clone(), is_lfe)
                .on_click(cx.listener(move |this, _, _, cx| {
                    audio_sonar::play_test_tone(f, 700, is_lfe);
                    this.backend.set_toast(format!("Playing test tone on {label_s} ({f:.0} Hz)"));
                    cx.notify();
                })),
        );
    }

    div()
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
                    pill_btn("aud-toggle-compact", if overlay.compact_mode { "Mode: Compact" } else { "Mode: Full" }, false)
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
                    110.0,
                    false,
                    overlay.db_mode,
                    true,
                )),
        ))
        // Bottom 2-column row: Sonar Recovery Ladder + Speaker/Shaker Tests
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(10.0))
                .child(div().flex_1().child(modular_card(
                    "SteelSeries GG / Sonar Audio Doctor",
                    shell.edit_layout,
                    status_pill(sonar.healthy(), "SONAR HEALTHY", "CHECK REQUIRED"),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .text_size(px(11.5))
                        .child(sonar_step_row("1. GG Installed & coreProps.json", sonar.gg_installed))
                        .child(sonar_step_row("2. Local GG API Reachable (127.0.0.1:6327)", sonar.api_reachable))
                        .child(sonar_step_row("3. Sonar Sub-App Enabled & Running", sonar.sonar_running && sonar.sonar_ready))
                        .child(sonar_step_row(
                            &format!("4. Active Stream Redirections ({})", sonar.routing_summary.len()),
                            !sonar.routing_summary.is_empty(),
                        ))
                        .when_some(sonar.error.clone(), |d, err| {
                            d.child(div().text_size(px(11.0)).text_color(T::warn()).child(err))
                        })
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .pt(px(4.0))
                                .child(
                                    pill_btn("sonar-reroute", "Re-Route to Arctis Nova", true).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let res = audio_sonar::reroute_sonar_to_headset("Arctis Nova");
                                            this.backend.set_toast(match res {
                                                Ok(m) => m,
                                                Err(e) => e,
                                            });
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    pill_btn("sonar-restart", "Restart SteelSeries GG", false).on_click(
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
                    "Surround Speaker & Bass Shaker Kerb Test",
                    shell.edit_layout,
                    div().text_size(px(10.5)).text_color(T::muted()).child("42Hz Kerb + Tone"),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(T::text_sec())
                                .child("Trigger channel test bursts or a 42Hz kerb-slat shaker pattern while watching live channel peaks above."),
                        )
                        .child(spk_grid)
                        .child(
                            pill_btn("shaker-kerb-burst", "〰 Play 1.5s Kerb-Strike Shaker Test (42Hz)", true)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    audio_sonar::play_test_tone(42.0, 1500, true);
                                    this.backend.set_toast("Playing 42Hz kerb-strike shaker test…");
                                    cx.notify();
                                })),
                        ),
                ))),
        )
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

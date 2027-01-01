//! Distinct visual widget variants for each of the 6 approved Rigmaster v5.0 Mockup Layouts:
//! - #6 FIA Telemetry Canvas
//! - #8 McLaren Papaya Pitwall
//! - #11 Ferrari AF Corse Pitwall
//! - #13 Red Bull Telemetry Wall
//! - #14 Porsche Weissach Studio
//! - #15 Stealth OLED Pitwall

use crate::backend::system_health;
use crate::backend::vr_runtime::DisplayOutputMode;
use crate::state::{PersistedSettings, SharedSnapshot};
use crate::theme::{OverviewLayoutPreset, PitwallTheme as T};
use crate::ui::app_shell::RigmasterShell;
use crate::ui::hardware_assets::{sim_hero_image, sim_icon_image};
use crate::ui::telemetry_widgets::{
    render_horizontal_pedal_bar, render_horizontal_sonar_bars, render_live_telemetry_waveform,
    render_steering_dial, render_surround_radar_71, render_torque_arc_gauge,
    render_vertical_pedal_bar,
};
use crate::ui::{pill_btn, render_led_meters, status_pill, vendor_icon_el};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// Builds the layout-specific LIVE TELEMETRY & WAVEFORM card body (Mockups #6, #11, #15, etc.).
pub fn render_telemetry_card_body(
    layout: OverviewLayoutPreset,
    snap: &SharedSnapshot,
    settings: &PersistedSettings,
) -> Div {
    let hw = &snap.hardware;
    let eff_nm = hw.fanatec.max_torque_nm.max(25.0) * (hw.fanatec.ff as f32 / 100.0);
    let cs_on = settings.childsafe.enabled;

    match layout {
        // Mockup #11 Ferrari AF Corse: Full-width Live Pitwall Telemetry Banner (Curve + Horizontal Load-Cell Pedals + Metrics)
        OverviewLayoutPreset::AfCorseStrip => div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(14.0))
            .w_full()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .font_family(T::mono_font())
                            .text_size(px(10.0))
                            .child(div().text_color(T::text_sec()).child("FFB TORQUE & STEERING TRACE"))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if cs_on { T::warn() } else { T::accent() })
                                    .child(format!("{eff_nm:.1} Nm · {:+.1}°", hw.steer_deg)),
                            ),
                    )
                    .child(render_live_telemetry_waveform(&snap.telemetry_history, 76.0, false)),
            )
            .child(
                div()
                    .w(px(290.0))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .font_family(T::mono_font())
                            .text_size(px(10.0))
                            .text_color(T::text_sec())
                            .child("PEDAL LOADCELL INPUTS"),
                    )
                    .child(render_horizontal_pedal_bar("THROTTLE", hw.throttle_pct, T::ok()))
                    .child(render_horizontal_pedal_bar("BRAKE", hw.brake_pct, T::err()))
                    .child(render_horizontal_pedal_bar("CLUTCH", hw.clutch_pct, T::cyan()))
                    .child(render_horizontal_pedal_bar("HANDBRAKE", hw.moza_hb_out * 100.0, T::warn())),
            )
            .child(
                div()
                    .w(px(230.0))
                    .flex_shrink_0()
                    .p(px(8.0))
                    .rounded(px(T::badge_radius().max(4.0)))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .font_family(T::mono_font())
                    .text_size(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(kv_mono_row("WHEELBASE", &format!("DD2 {}%", hw.fanatec.ff), T::accent()))
                    .child(kv_mono_row("SHIFTER", &format!("GEAR {}", hw.moza_shifter_gear), T::warn()))
                    .child(kv_mono_row("CPU / RAM", &format!("{:.0}% · {:.1}G", snap.system.cpu_pct, snap.system.ram_used_gb), T::ok()))
                    .child(kv_mono_row("STREAM", &snap.audio_meter.format.live_playing_badge(), T::cyan())),
            ),

        // Mockup #15 Stealth OLED: Dual-trace OLED oscilloscope with crisp top legend
        OverviewLayoutPreset::StealthOledGrid => div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .font_family(T::mono_font())
                    .text_size(px(9.5))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().text_color(T::cyan()).child(format!("● STEER {:+.1}°", hw.steer_deg)))
                            .child(div().text_color(T::ok()).child(format!("● THR {:.0}%", hw.throttle_pct)))
                            .child(div().text_color(T::err()).child(format!("● BRK {:.0}%", hw.brake_pct))),
                    )
                    .child(div().text_color(T::accent()).child(format!("{eff_nm:.1} Nm"))),
            )
            .child(render_live_telemetry_waveform(&snap.telemetry_history, 138.0, false)),

        // Mockup #6 FIA Telemetry Canvas (and default): 3-lane F1 Pitwall Oscilloscope with right-side live numeric readouts!
        _ => div()
            .flex()
            .flex_row()
            .items_stretch()
            .gap(px(10.0))
            .w_full()
            .child(
                div()
                    .flex_1()
                    .min_w(px(180.0))
                    .child(render_live_telemetry_waveform(&snap.telemetry_history, 132.0, true)),
            )
            .child(
                div()
                    .w(px(128.0))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .font_family(T::mono_font())
                    .child(big_telemetry_metric(
                        "FFB TORQUE",
                        &format!("{eff_nm:.1} Nm"),
                        if cs_on { T::warn() } else { T::cyan() },
                    ))
                    .child(big_telemetry_metric(
                        "STEERING",
                        &format!("{:+.1}°", hw.steer_deg),
                        T::accent_secondary(),
                    ))
                    .child(big_telemetry_metric(
                        "THR / BRK",
                        &format!("{:.0}% / {:.0}%", hw.throttle_pct, hw.brake_pct),
                        T::ok(),
                    )),
            ),
    }
}

/// Builds the layout-specific HARDWARE & RIG TELEMETRY card body across all 6 approved mockups!
pub fn render_hardware_card_body(
    layout: OverviewLayoutPreset,
    snap: &SharedSnapshot,
    settings: &PersistedSettings,
) -> Div {
    let hw = &snap.hardware;
    let cs_on = settings.childsafe.enabled;
    let f = &hw.fanatec;
    let sen_s = if f.sen == 0 { "AUTO".into() } else { format!("{}°", f.sen) };

    match layout {
        // Mockup #6 FIA Telemetry Canvas: Crisp vertical Vendor & Hardware status matrix with icons
        OverviewLayoutPreset::FiaTelemetryCanvas => {
            let gpu_name = snap
                .displays
                .live_displays
                .first()
                .map(|d| format!("{}×{} {}Hz", d.width, d.height, d.refresh_hz))
                .unwrap_or_else(|| "Display Active".into());
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(vendor_status_row(
                    "fanatec",
                    if f.connected { &f.name } else { "Fanatec Podium DD2" },
                    if cs_on {
                        format!("SAFE {}%", f.ff)
                    } else if f.connected {
                        format!("OK · {}%", f.ff)
                    } else {
                        "STANDBY".into()
                    },
                    if cs_on { T::warn() } else { T::ok() },
                ))
                .child(vendor_status_row(
                    "moza",
                    &hw.moza_shifter_name,
                    format!("GEAR {} · HB {:.0}%", hw.moza_shifter_gear, hw.moza_hb_out * 100.0),
                    T::cyan(),
                ))
                .child(vendor_status_row(
                    "steelseries",
                    "SteelSeries Sonar 7.1",
                    if snap.sonar.fully_compliant() { "4/4 OK".into() } else { "CHECK".into() },
                    if snap.sonar.fully_compliant() { T::ok() } else { T::warn() },
                ))
                .child(vendor_status_row("nvidia", "NVIDIA Display", gpu_name, T::cyan()))
        }

        // Mockup #8 McLaren Papaya Pitwall: Circular steering dial + Torque bar + Vertical Pedal bars + Big Gear box!
        OverviewLayoutPreset::McLarenPapayaGrid => div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(render_steering_dial(hw.steer_deg, 76.0, T::cyan()))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .font_family(T::mono_font())
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child(format!(
                                                "{:.1} Nm / {:.0} Nm",
                                                f.max_torque_nm.max(25.0) * f.ff as f32 / 100.0,
                                                f.max_torque_nm.max(25.0)
                                            )),
                                    )
                                    .child(
                                        div()
                                            .font_family(T::mono_font())
                                            .text_size(px(10.0))
                                            .text_color(T::accent())
                                            .child(format!("FF {}%", f.ff)),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(7.0))
                                    .rounded(px(3.0))
                                    .bg(T::well())
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative((f.ff as f32 / 100.0).clamp(0.0, 1.0)))
                                            .bg(if cs_on { T::warn() } else { T::accent() }),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family(T::mono_font())
                                    .text_size(px(9.5))
                                    .text_color(T::muted())
                                    .child(format!("SEN {sen_s} · BRF {}% · NDP {}", f.brf, f.ndp)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .p(px(6.0))
                            .rounded(px(T::badge_radius().max(4.0)))
                            .bg(T::elevated())
                            .border_1()
                            .border_color(T::border())
                            .flex()
                            .items_end()
                            .gap(px(6.0))
                            .child(render_vertical_pedal_bar("THR", hw.throttle_pct, T::cyan(), 58.0))
                            .child(render_vertical_pedal_bar("BRK", hw.brake_pct, T::accent(), 58.0))
                            .child(render_vertical_pedal_bar("CLU", hw.clutch_pct, T::ok(), 58.0))
                            .child(render_vertical_pedal_bar("HB", hw.moza_hb_out * 100.0, T::warn(), 58.0)),
                    )
                    .child(
                        div()
                            .w(px(72.0))
                            .h(px(96.0))
                            .rounded(px(T::badge_radius().max(4.0)))
                            .bg(T::elevated())
                            .border_1()
                            .border_color(T::border_strong())
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .font_family(T::mono_font())
                                    .text_size(px(9.0))
                                    .text_color(T::muted())
                                    .child("SHIFTER"),
                            )
                            .child(
                                div()
                                    .font_family(T::mono_font())
                                    .text_size(px(28.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child(hw.moza_shifter_gear.clone()),
                            )
                            .child(
                                div()
                                    .font_family(T::mono_font())
                                    .text_size(px(8.5))
                                    .text_color(T::accent())
                                    .child("ENGAGED"),
                            ),
                    ),
            ),

        // Mockup #11 Ferrari AF Corse: Hardware Ecosystem 3x2 Vendor Tile Grid!
        OverviewLayoutPreset::AfCorseStrip => {
            let tiles = [
                ("fanatec", "Fanatec", format!("DD2 · FF {}%", f.ff), f.connected),
                ("moza", "Moza", format!("SGP/HBP · G:{}", hw.moza_shifter_gear), true),
                ("steelseries", "SteelSeries", if snap.sonar.fully_compliant() { "Sonar 4/4".into() } else { "Sonar Drift".into() }, snap.sonar.fully_compliant()),
                ("nvidia", "NVIDIA", format!("{} Display(s)", snap.displays.live_displays.len()), snap.displays.compliant),
                ("simhub", "SimHub", if snap.simhub.shaker_health.functional { "Shaker OK".into() } else { "Check Shaker".into() }, snap.simhub.compliant),
                ("logitech", "Wireless", format!("{} Dev(s)", snap.peripherals_battery.devices.len()), snap.peripherals_battery.low_count() == 0),
            ];
            let mut grid = div().flex().flex_wrap().gap(px(6.0));
            for (ic_key, title, sub, ok) in tiles {
                grid = grid.child(
                    div()
                        .flex_1()
                        .min_w(px(120.0))
                        .p(px(8.0))
                        .rounded(px(T::badge_radius().max(4.0)))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(if ok { T::border() } else { T::warn() })
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(4.0))
                        .when_some(vendor_icon_el(ic_key, 24.0), |d, ic| d.child(ic))
                        .child(div().text_size(px(10.5)).font_weight(FontWeight::BOLD).text_color(T::text()).child(title))
                        .child(div().font_family(T::mono_font()).text_size(px(9.0)).text_color(T::text_sec()).child(sub))
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded(px(3.0))
                                .bg(if ok { T::ok_bg() } else { T::warn_bg() })
                                .font_family(T::mono_font())
                                .text_size(px(8.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if ok { T::ok() } else { T::warn() })
                                .child(if ok { "CONNECTED" } else { "CHECK" }),
                        ),
                );
            }
            grid
        }

        // Mockup #13 Red Bull Wall: Large Circular DD2 Torque Arc Gauge + Readouts + Torque Bar!
        OverviewLayoutPreset::RedBullWall => div()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(12.0))
                    .child(render_torque_arc_gauge(
                        f.max_torque_nm.max(25.0),
                        f.ff,
                        cs_on,
                        108.0,
                        T::accent_secondary(),
                    ))
                    .child(
                        div()
                            .font_family(T::mono_font())
                            .text_size(px(10.5))
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(kv_mono_row("FFB", &format!("{}%", f.ff), T::accent_secondary()))
                            .child(kv_mono_row("BRF", &format!("{}%", f.brf), T::accent()))
                            .child(kv_mono_row("SEN", &sen_s, T::cyan()))
                            .child(kv_mono_row("STR", &format!("{:+.1}°", hw.steer_deg), T::text())),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .font_family(T::mono_font())
                            .text_size(px(9.0))
                            .text_color(T::muted())
                            .child("TORQUE CAP")
                            .child(if cs_on { "CHILDSAFE ≤1 Nm" } else { "CONNECTED" }),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(6.0))
                            .rounded(px(3.0))
                            .bg(T::well())
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative((f.ff as f32 / 100.0).clamp(0.0, 1.0)))
                                    .bg(if cs_on { T::warn() } else { T::accent_secondary() }),
                            ),
                    ),
            ),

        // Mockup #14 Porsche Weissach Studio: Circular DD2 Torque Dial + Inline Live Curve + Vertical Pedal Bars!
        OverviewLayoutPreset::WeissachStudio => div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .w_full()
            .child(render_torque_arc_gauge(
                f.max_torque_nm.max(25.0),
                f.ff,
                cs_on,
                96.0,
                T::accent_secondary(),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(110.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .font_family(T::mono_font())
                            .text_size(px(9.5))
                            .text_color(T::text_sec())
                            .child(format!("STEER {:+.1}°", hw.steer_deg))
                            .child(format!("G:{}", hw.moza_shifter_gear)),
                    )
                    .child(render_live_telemetry_waveform(&snap.telemetry_history, 82.0, false)),
            )
            .child(
                div()
                    .w(px(104.0))
                    .flex_shrink_0()
                    .flex()
                    .items_end()
                    .gap(px(5.0))
                    .child(render_vertical_pedal_bar("THR", hw.throttle_pct, T::ok(), 68.0))
                    .child(render_vertical_pedal_bar("BRK", hw.brake_pct, T::accent(), 68.0))
                    .child(render_vertical_pedal_bar("CLU", hw.clutch_pct, T::cyan(), 68.0)),
            ),

        // Mockup #15 Stealth OLED Pitwall: 5-Vendor Icon Dock Strip + Large Tabular Telemetry Readouts + Horizontal Pedals + Wheel Dial!
        OverviewLayoutPreset::StealthOledGrid => {
            let vendors = [
                ("fanatec", "Fanatec"),
                ("moza", "Moza"),
                ("steelseries", "SteelSeries"),
                ("nvidia", "NVIDIA"),
                ("logitech", "Logitech"),
            ];
            let mut vstrip = div().flex().gap(px(5.0)).w_full();
            for (k, lbl) in vendors {
                vstrip = vstrip.child(
                    div()
                        .flex_1()
                        .py(px(6.0))
                        .rounded(px(4.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border())
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(3.0))
                        .when_some(vendor_icon_el(k, 20.0), |d, ic| d.child(ic))
                        .child(div().text_size(px(8.5)).text_color(T::text_sec()).child(lbl)),
                );
            }
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(vstrip)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .child(render_horizontal_pedal_bar("THR", hw.throttle_pct, T::ok()))
                                .child(render_horizontal_pedal_bar("BRK", hw.brake_pct, T::err()))
                                .child(render_horizontal_pedal_bar("CLU", hw.clutch_pct, T::cyan()))
                                .child(render_horizontal_pedal_bar("HB", hw.moza_hb_out * 100.0, T::warn())),
                        )
                        .child(render_steering_dial(hw.steer_deg, 74.0, T::accent())),
                )
        }
    }
}

/// Builds the layout-specific 7.1 AUDIO & SONAR card body (Horizontal Bars in #6, Live 7.1 Radar in #13, 8-ch LEDs elsewhere!).
pub fn render_audio_card_body(
    layout: OverviewLayoutPreset,
    snap: &SharedSnapshot,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let dev_short = snap
        .audio_meter
        .device_name
        .split(" (")
        .next()
        .unwrap_or("Output")
        .to_string();

    match layout {
        // Mockup #6 FIA Telemetry Canvas: Horizontal Segmented Sonar Bars (GAME / CHAT / MEDIA / AUX)!
        OverviewLayoutPreset::FiaTelemetryCanvas => {
            let mut ch_rows: Vec<(String, f32, String, bool)> = Vec::new();
            for (idx, ch) in snap.sonar.channels.iter().enumerate() {
                let vol_f = ch.volume_pct.unwrap_or(50) as f32 / 100.0;
                let live_peak = snap
                    .audio_meter
                    .peaks
                    .get(idx)
                    .copied()
                    .unwrap_or(0.0)
                    .max(vol_f * 0.55);
                let txt = ch
                    .volume_pct
                    .map(|v| if ch.muted == Some(true) { "MUTE".into() } else { format!("{v}%") })
                    .unwrap_or_else(|| "—".into());
                ch_rows.push((ch.label.to_uppercase(), live_peak, txt, ch.is_compliant()));
            }
            if ch_rows.is_empty() {
                for i in 0..4 {
                    let lbl = snap
                        .audio_meter
                        .channel_labels
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| format!("CH{}", i + 1));
                    let pk = snap.audio_meter.peaks.get(i).copied().unwrap_or(0.0);
                    ch_rows.push((lbl, pk, format!("{:.0}%", pk * 100.0), true));
                }
            }
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .when_some(vendor_icon_el("steelseries", 16.0), |d, ic| d.child(ic))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::text())
                                        .child(dev_short),
                                ),
                        )
                        .child(status_pill(
                            snap.sonar.fully_compliant(),
                            "4/4 CH OK",
                            &format!("{} DRIFT", snap.sonar.drifted_channel_count()),
                        )),
                )
                .child(render_horizontal_sonar_bars(&ch_rows))
                .child(audio_card_footer_buttons(cx))
        }

        // Mockup #13 Red Bull Wall: Live 7.1 Circular Surround Speaker Radar Ring!
        OverviewLayoutPreset::RedBullWall => div()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .child(render_surround_radar_71(&snap.audio_meter.peaks, 124.0, T::accent_secondary()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(T::text())
                            .child(dev_short),
                    )
                    .child(
                        div()
                            .font_family(T::mono_font())
                            .text_size(px(9.5))
                            .text_color(T::cyan())
                            .child(snap.audio_meter.format.endpoint_spec_badge()),
                    ),
            )
            .child(audio_card_footer_buttons(cx)),

        // Mockups #8, #11, #14, #15: Crisp 8-channel vertical LED peak meters + Sonar channel pills
        _ => div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.0))
                    .child(div().text_color(T::text_sec()).child(dev_short))
                    .child(status_pill(
                        snap.sonar.fully_compliant(),
                        "SONAR 4/4 OK",
                        &format!("{} CH DRIFT", snap.sonar.drifted_channel_count()),
                    )),
            )
            .child(render_led_meters(
                &snap.audio_meter.channel_labels,
                &snap.audio_meter.peaks,
                &snap.audio_meter.peak_holds,
                14,
                74.0,
                true,
                true,
                true,
            ))
            .child(audio_card_footer_buttons(cx)),
    }
}

/// Builds the layout-specific COMPANION APPS & VENDORS card body:
/// - #13 Red Bull Wall: Crisp 5x2 Vendor & App Icon Tile Grid!
/// - #6 FIA / #8 McLaren: Clean stacked vertical status rows with icons & colored badges!
/// - #11 AF Corse / #15 Stealth OLED / #14 Weissach: Crisp icon cards with click-to-launch/restart!
pub fn render_apps_card_body(
    layout: OverviewLayoutPreset,
    snap: &SharedSnapshot,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    match layout {
        // Mockup #13 Red Bull Wall: Iconic 5x2 Vendor & App Compliance Tile Matrix!
        OverviewLayoutPreset::RedBullWall => {
            let mut tiles = div().flex().flex_wrap().gap(px(6.0));
            for (idx, a) in snap.system.apps.iter().enumerate() {
                let ok = a.is_healthy();
                let is_deg = a.health == system_health::AppRunHealth::Degraded;
                let a_clone = a.clone();
                let p = a.launch_path.clone();
                let can_click = (!a.running || is_deg) && !p.is_empty();
                tiles = tiles.child(
                    div()
                        .id(SharedString::from(format!("cockpit-rb-app-{idx}")))
                        .w(px(108.0))
                        .flex_grow(1.0)
                        .p(px(7.0))
                        .rounded(px(T::badge_radius().max(4.0)))
                        .bg(if is_deg { T::warn_bg() } else { T::elevated() })
                        .border_1()
                        .border_color(if ok { T::border() } else if a.enabled || is_deg { T::warn() } else { T::border() })
                        .cursor(if can_click { CursorStyle::PointingHand } else { CursorStyle::Arrow })
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(4.0))
                        .when_some(vendor_icon_el(&a.name, 22.0), |d, ic| d.child(ic))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(a.short_name.clone()),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(1.0))
                                .rounded(px(3.0))
                                .bg(if ok { T::ok_bg() } else if a.enabled { T::warn_bg() } else { T::well() })
                                .font_family(T::mono_font())
                                .text_size(px(8.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if ok { T::ok() } else if a.enabled { T::warn() } else { T::muted() })
                                .child(if ok { "OK" } else if is_deg { "RESTART" } else if a.enabled { "STOPPED" } else { "OFF" }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if can_click {
                                let res = if is_deg {
                                    system_health::restart_app_minimized(&a_clone)
                                } else {
                                    system_health::launch_app(&p)
                                };
                                match res {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                cx.notify();
                            }
                        })),
                );
            }
            tiles
        }

        // Mockup #6 FIA / #8 McLaren: Clean stacked rows with icon on left & colored status badge on right!
        OverviewLayoutPreset::FiaTelemetryCanvas | OverviewLayoutPreset::McLarenPapayaGrid => {
            let mut rows = div().flex().flex_col().gap(px(4.5));
            for (idx, a) in snap.system.apps.iter().take(7).enumerate() {
                let ok = a.is_healthy();
                let is_deg = a.health == system_health::AppRunHealth::Degraded;
                let a_clone = a.clone();
                let p = a.launch_path.clone();
                let can_click = (!a.running || is_deg) && !p.is_empty();
                let badge = if ok {
                    if a.memory_mb > 0 { format!("ON · {}M", a.memory_mb) } else { "ON".into() }
                } else if is_deg {
                    "RESTART ↻".into()
                } else if a.enabled {
                    "STOPPED".into()
                } else {
                    "IGNORED".into()
                };
                let col = if ok { T::ok() } else if is_deg || a.enabled { T::warn() } else { T::muted() };
                rows = rows.child(
                    div()
                        .id(SharedString::from(format!("cockpit-list-app-{idx}")))
                        .px(px(7.0))
                        .py(px(4.0))
                        .rounded(px(T::badge_radius().max(3.0)))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(if ok { T::border() } else if a.enabled { T::warn() } else { T::border() })
                        .cursor(if can_click { CursorStyle::PointingHand } else { CursorStyle::Arrow })
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .when_some(vendor_icon_el(&a.name, 16.0), |d, ic| d.child(ic))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(T::text())
                                        .child(a.name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded(px(3.0))
                                .bg(if ok { T::ok_bg() } else if a.enabled { T::warn_bg() } else { T::well() })
                                .font_family(T::mono_font())
                                .text_size(px(9.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(col)
                                .child(badge),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if can_click {
                                let res = if is_deg {
                                    system_health::restart_app_minimized(&a_clone)
                                } else {
                                    system_health::launch_app(&p)
                                };
                                match res {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                cx.notify();
                            }
                        })),
                );
            }
            rows
        }

        // Mockups #11, #14, #15: Crisp icon-chip wrap + CPU/RAM/Disk footer
        _ => {
            let mut chips = div().flex().flex_wrap().gap(px(6.0));
            for (idx, a) in snap.system.apps.iter().enumerate() {
                let ok = a.is_healthy();
                let is_deg = a.health == system_health::AppRunHealth::Degraded;
                let a_clone = a.clone();
                let p = a.launch_path.clone();
                let can_click = (!a.running || is_deg) && !p.is_empty();
                chips = chips.child(
                    div()
                        .id(SharedString::from(format!("cockpit-app-{idx}")))
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(T::badge_radius().max(4.0)))
                        .bg(if is_deg { T::warn_bg() } else { T::elevated() })
                        .border_1()
                        .border_color(if ok { T::border() } else if is_deg || a.enabled { T::warn() } else { T::border() })
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(10.5))
                        .cursor(if can_click { CursorStyle::PointingHand } else { CursorStyle::Arrow })
                        .when_some(vendor_icon_el(&a.name, 16.0), |d, ic| d.child(ic))
                        .child(
                            div()
                                .text_color(if ok { T::ok() } else if is_deg || a.enabled { T::warn() } else { T::muted() })
                                .child(if ok { "●" } else if is_deg { "▲" } else { "○" }),
                        )
                        .child(a.short_name.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if can_click {
                                let res = if is_deg {
                                    system_health::restart_app_minimized(&a_clone)
                                } else {
                                    system_health::launch_app(&p)
                                };
                                match res {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                cx.notify();
                            }
                        })),
                );
            }
            div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(chips)
                .child(
                    div()
                        .font_family(T::mono_font())
                        .text_size(px(10.0))
                        .text_color(T::text_sec())
                        .child(format!(
                            "CPU {:.1}% · RAM {:.1}/{:.0} GB · C: {:.0} GB Free",
                            snap.system.cpu_pct, snap.system.ram_used_gb, snap.system.ram_total_gb, snap.system.disk_free_gb
                        )),
                )
        }
    }
}

/// Builds the layout-specific SIM LAUNCHER body:
/// - #14 Porsche Weissach Studio: Rich 3x2 KEY-ART POSTER TILES using real embedded cover art!
/// - #8 McLaren Grid: Clean vertical 6-row SIM PROFILES & SYNC list!
/// - #6 / #11 / #13 / #15: Responsive crisp icon cards!
pub fn render_sim_launcher_body(
    layout: OverviewLayoutPreset,
    snap: &SharedSnapshot,
    settings: &PersistedSettings,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let active_sim = snap.watchdog.phase.active_sim_name().map(|s| s.to_string());

    match layout {
        // Mockup #14 Porsche Weissach Studio: Rich Key-Art Cover Poster Cards!
        OverviewLayoutPreset::WeissachStudio => {
            let mut grid = div().w_full().flex().flex_wrap().gap(px(7.0));
            for sim in &snap.watchdog.sims {
                let installed = sim.installed;
                let sim_launch = sim.clone();
                let is_running = active_sim.as_deref() == Some(sim.name.as_str());
                let cover = sim_hero_image(&sim.id);
                let icon = sim_icon_image(&sim.id);
                let active_prof = settings
                    .game_profiles
                    .get(&sim.id)
                    .cloned()
                    .unwrap_or_else(|| crate::backend::iracing_quickrace::GameProfileConfig::default_for(&sim.id));
                grid = grid.child(
                    div()
                        .flex_1()
                        .min_w(px(158.0))
                        .rounded(px(T::radius().min(7.0)))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(if is_running { T::ok() } else { T::border_strong() })
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .w_full()
                                .h(px(62.0))
                                .relative()
                                .bg(T::well())
                                .overflow_hidden()
                                .when_some(cover, |d, img_arc| {
                                    d.child(img(img_arc).w_full().h_full().object_fit(ObjectFit::Cover))
                                })
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(5.0))
                                        .bottom(px(4.0))
                                        .px(px(5.0))
                                        .py(px(1.5))
                                        .rounded(px(3.0))
                                        .bg(rgba(0x07090FCC))
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .when_some(icon, |d, ic| {
                                            d.child(img(ic).w(px(13.0)).h(px(13.0)).object_fit(ObjectFit::Contain))
                                        })
                                        .child(
                                            div()
                                                .text_size(px(9.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(0xFFFFFF))
                                                .child(sim.short_name.clone()),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(5.0))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(T::text())
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(sim.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .font_family(T::mono_font())
                                                .text_size(px(8.5))
                                                .text_color(if is_running { T::ok() } else { T::muted() })
                                                .child(active_prof.wheel_setup_label()),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("cockpit-poster-go-{}", sim.id)))
                                        .px(px(7.0))
                                        .py(px(3.0))
                                        .rounded(px(T::btn_radius().min(6.0)))
                                        .bg(if is_running { T::ok_bg() } else { T::surface() })
                                        .border_1()
                                        .border_color(if is_running { T::ok() } else { T::border_strong() })
                                        .hover(|s| s.bg(T::accent_cta()).text_color(T::cta_text()))
                                        .cursor_pointer()
                                        .font_family(T::mono_font())
                                        .text_size(px(9.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if is_running { T::ok() } else { T::text() })
                                        .child(if is_running { "LIVE" } else if active_sim.is_some() { "LOCK" } else { "LAUNCH" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if installed {
                                                this.backend.launch_sim_entry(&sim_launch);
                                                cx.notify();
                                            }
                                        })),
                                ),
                        ),
                );
            }
            grid
        }

        // Mockup #8 McLaren Grid: Sleek Vertical 6-Row SIM PROFILES & TELEMETRY SYNC List!
        OverviewLayoutPreset::McLarenPapayaGrid => {
            let mut list = div().flex().flex_col().gap(px(4.5)).w_full();
            for sim in &snap.watchdog.sims {
                let installed = sim.installed;
                let sim_launch = sim.clone();
                let is_running = active_sim.as_deref() == Some(sim.name.as_str());
                let icon = sim_icon_image(&sim.id);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("cockpit-mc-sim-{}", sim.id)))
                        .px(px(8.0))
                        .py(px(4.5))
                        .rounded(px(T::badge_radius().max(3.0)))
                        .bg(if is_running { T::ok_bg() } else { T::elevated() })
                        .border_1()
                        .border_color(if is_running { T::ok() } else { T::border() })
                        .hover(|s| s.bg(T::hover()).border_color(T::accent()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .when_some(icon, |d, ic| {
                                    d.child(img(ic).w(px(16.0)).h(px(16.0)).rounded(px(3.0)).object_fit(ObjectFit::Contain))
                                })
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::text())
                                        .child(sim.name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .font_family(T::mono_font())
                                .text_size(px(9.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if is_running {
                                    T::ok()
                                } else if installed {
                                    T::text_sec()
                                } else {
                                    T::muted()
                                })
                                .child(if is_running {
                                    "● ACTIVE SESSION"
                                } else if !installed {
                                    "MISSING"
                                } else if active_sim.is_some() {
                                    "🔒 LOCKED"
                                } else {
                                    "● READY →"
                                }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if installed {
                                this.backend.launch_sim_entry(&sim_launch);
                                cx.notify();
                            }
                        })),
                );
            }
            list
        }

        // Mockups #6, #11, #13, #15: Responsive crisp icon cards (6-across in 12-col, 3x2 in 6-col, 2x3 in 4-col!)
        _ => {
            let mut grid = div().w_full().flex().flex_wrap().flex_row().gap(px(7.0));
            for sim in &snap.watchdog.sims {
                let accent = rgb(sim.accent_hex);
                let accent_bg = rgba((sim.accent_hex << 8) | 0x1A);
                let accent_bd = rgba((sim.accent_hex << 8) | 0x66);
                let icon = sim_icon_image(&sim.id);
                let active_prof = settings
                    .game_profiles
                    .get(&sim.id)
                    .cloned()
                    .unwrap_or_else(|| {
                        crate::backend::iracing_quickrace::GameProfileConfig::default_for(&sim.id)
                    });
                let is_vr = active_prof.display_mode == DisplayOutputMode::Vr;
                let slot_lbl = active_prof.wheel_setup_label();
                let installed = sim.installed;
                let is_running = active_sim.as_deref() == Some(sim.name.as_str());
                let sim_for_launch = sim.clone();
                let sim_id_vr = sim.id.clone();

                grid = grid.child(
                    div()
                        .flex_1()
                        .min_w(px(168.0))
                        .p(px(8.0))
                        .rounded(px(T::radius().min(7.0)))
                        .bg(if installed { T::elevated() } else { T::well() })
                        .border_1()
                        .border_color(if is_running {
                            T::ok()
                        } else if installed {
                            T::border_strong()
                        } else {
                            T::border()
                        })
                        .opacity(if installed { 1.0 } else { 0.58 })
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(
                                    div()
                                        .w(px(28.0))
                                        .h(px(28.0))
                                        .rounded(px(5.0))
                                        .bg(accent_bg)
                                        .border_1()
                                        .border_color(accent_bd)
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .overflow_hidden()
                                        .child(if let Some(ic) = icon {
                                            img(ic)
                                                .w(px(22.0))
                                                .h(px(22.0))
                                                .object_fit(ObjectFit::Contain)
                                                .into_any_element()
                                        } else {
                                            div()
                                                .font_family(T::mono_font())
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(accent)
                                                .child(sim.short_name.clone())
                                                .into_any_element()
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(T::text())
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(sim.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .font_family(T::mono_font())
                                                .text_size(px(9.0))
                                                .text_color(T::text_sec())
                                                .child(format!("{} · {slot_lbl}", if is_vr { "VR" } else { "Flat" })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("cockpit-sim-go-{}", sim.id)))
                                        .flex_1()
                                        .py(px(4.0))
                                        .rounded(px(T::btn_radius().min(6.0)))
                                        .bg(if is_running {
                                            T::ok_bg()
                                        } else if active_sim.is_some() {
                                            T::warn_bg()
                                        } else if installed {
                                            accent_bg
                                        } else {
                                            T::surface()
                                        })
                                        .border_1()
                                        .border_color(if is_running {
                                            T::ok()
                                        } else if active_sim.is_some() {
                                            T::warn()
                                        } else if installed {
                                            accent_bd
                                        } else {
                                            T::border()
                                        })
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_family(T::mono_font())
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if is_running {
                                            T::ok()
                                        } else if active_sim.is_some() {
                                            T::warn()
                                        } else {
                                            T::text()
                                        })
                                        .child(if is_running {
                                            "● RUNNING"
                                        } else if active_sim.is_some() {
                                            "🔒 Active"
                                        } else if !installed {
                                            "Missing"
                                        } else {
                                            "LAUNCH →"
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if installed {
                                                this.backend.launch_sim_entry(&sim_for_launch);
                                                cx.notify();
                                            }
                                        })),
                                )
                                .when(installed, |d| {
                                    d.child(
                                        div()
                                            .id(SharedString::from(format!("cockpit-sim-vr-{}", sim.id)))
                                            .px(px(5.5))
                                            .py(px(4.0))
                                            .rounded(px(4.0))
                                            .bg(if is_vr { T::cyan_bg() } else { T::surface() })
                                            .border_1()
                                            .border_color(if is_vr { T::cyan() } else { T::border() })
                                            .cursor_pointer()
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if is_vr { T::cyan() } else { T::text_sec() })
                                            .child(if is_vr { "VR" } else { "🖥" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let (mode, pname) = {
                                                    let mut s = this.backend.settings.write();
                                                    let res = s.game_profiles.toggle_vr_for_sim(&sim_id_vr);
                                                    s.save();
                                                    res
                                                };
                                                this.backend.set_toast(format!(
                                                    "{} → {} ({})",
                                                    sim_id_vr.to_uppercase(),
                                                    pname,
                                                    mode.label()
                                                ));
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                );
            }
            grid
        }
    }
}

fn audio_card_footer_buttons(cx: &mut Context<RigmasterShell>) -> Div {
    div()
        .w_full()
        .flex()
        .gap(px(6.0))
        .child(
            pill_btn("cockpit-hud-cta", "Toggle Pitwall HUD", true)
                .flex_1()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_sound_overlay(cx);
                })),
        )
        .child(
            pill_btn("cockpit-audio-doc", "Doctor", false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.workspace = crate::state::ActiveWorkspace::Audio;
                    cx.notify();
                },
            )),
        )
}

fn vendor_status_row(icon_key: &str, name: &str, badge: String, col: Rgba) -> Div {
    div()
        .px(px(8.0))
        .py(px(5.5))
        .rounded(px(T::badge_radius().max(3.0)))
        .bg(T::elevated())
        .border_1()
        .border_color(T::border())
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.0))
                .when_some(vendor_icon_el(icon_key, 17.0), |d, ic| d.child(ic))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(T::text())
                        .child(name.to_string()),
                ),
        )
        .child(
            div()
                .px(px(6.5))
                .py(px(1.5))
                .rounded(px(3.0))
                .bg(T::well())
                .border_1()
                .border_color(col)
                .font_family(T::mono_font())
                .text_size(px(9.5))
                .font_weight(FontWeight::BOLD)
                .text_color(col)
                .child(badge),
        )
}

fn kv_mono_row(k: &str, v: &str, col: Rgba) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(div().text_color(T::muted()).child(k.to_string()))
        .child(div().font_weight(FontWeight::BOLD).text_color(col).child(v.to_string()))
}

fn big_telemetry_metric(label: &str, val: &str, col: Rgba) -> Div {
    div()
        .p(px(6.0))
        .rounded(px(4.0))
        .bg(T::well())
        .border_1()
        .border_color(T::border())
        .flex()
        .flex_col()
        .gap(px(1.0))
        .child(div().text_size(px(8.5)).text_color(T::muted()).child(label.to_string()))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::BOLD)
                .text_color(col)
                .child(val.to_string()),
        )
}

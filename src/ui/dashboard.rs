use crate::backend::fanatec_hid_tuning::slot_index_to_label;
use crate::backend::vr_runtime::DisplayOutputMode;
use crate::backend::{config_timeline, nvidia_surround, system_health};
use crate::state::ActiveWorkspace;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::hardware_assets::sim_icon_image;
use crate::ui::{modular_card, pill_btn, render_led_meters, sim_badge, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_cockpit(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let snap = shell.backend.snapshot.read().clone();
    let edit = shell.edit_layout;
    let drifts = snap.total_drifts();

    // --- CARD 1: RIG HEALTH & COMPLIANCE ---
    let apps_enabled = snap.system.apps.iter().filter(|a| a.enabled).count();
    let apps_up = snap.system.apps.iter().filter(|a| a.enabled && a.is_healthy()).count();
    let missing_app = snap
        .system
        .apps
        .iter()
        .find(|a| a.enabled && !a.is_healthy() && !a.launch_path.is_empty())
        .cloned();

    let sim_list = ["iRacing", "LMU", "R3E", "ACE", "ACR", "AMS2"];
    let mut sim_chip_row = div().flex().flex_wrap().gap(px(4.0)).pt(px(4.0));
    for sim in sim_list {
        let found = snap.timeline.targets.iter().any(|t| t.sim == sim);
        let drifted = snap.timeline.targets.iter().any(|t| t.sim == sim && t.drifted);
        let (fg, bd, mark) = if !found {
            (T::muted(), T::border(), "—")
        } else if drifted {
            (T::warn(), T::warn(), "▲")
        } else {
            (T::ok(), T::border(), "✓")
        };
        sim_chip_row = sim_chip_row.child(
            div()
                .id(SharedString::from(format!("cockpit-sim-{sim}")))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(T::elevated())
                .border_1()
                .border_color(bd)
                .text_size(px(10.5))
                .text_color(fg)
                .cursor_pointer()
                .child(format!("{sim} {mark}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.timeline_filter = sim.to_string();
                    this.workspace = ActiveWorkspace::Timeline;
                    cx.notify();
                })),
        );
    }

    let health_card = modular_card(
        "Rig Health & Compliance",
        edit,
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(status_pill(drifts == 0, "ALL READY", &format!("{drifts} DRIFTS")))
            .when(drifts > 0, |d| {
                d.child(
                    pill_btn("cockpit-fix-all", "Fix All", true)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_fix_all();
                            cx.notify();
                        })),
                )
            }),
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .text_size(px(12.0))
            // NVIDIA Surround row
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(5.0))
                    .border_b_1()
                    .border_color(T::border())
                    .child(format!(
                        "{} Displays ({} active · {})",
                        if snap.displays.compliant { "●" } else { "▲" },
                        snap.displays.live_displays.len(),
                        if snap.displays.surround_active { "Surround" } else { "Extended" }
                    ))
                    .child(status_pill(snap.displays.compliant, "COMPLIANT", "DRIFT")),
            )
            // Marvin FFB row
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(5.0))
                    .border_b_1()
                    .border_color(T::border())
                    .child(format!(
                        "{} Marvin FFB ({} car contexts)",
                        if snap.marvin.drifted_contexts.is_empty() { "●" } else { "▲" },
                        snap.marvin.contexts.len()
                    ))
                    .child(status_pill(
                        snap.marvin.drifted_contexts.is_empty(),
                        "SYNCED",
                        &format!("{} DRIFT", snap.marvin.drifted_contexts.len()),
                    )),
            )
            // SimHub row (Config Compliance + Live ShakeIt Shaker Online & Functional check)
            .child({
                let sh_h = &snap.simhub.shaker_health;
                let shaker_txt = if !sh_h.configured {
                    "No Shaker Configured".into()
                } else if sh_h.functional {
                    format!(
                        "Shaker Online ({:.0}kHz {}ch)",
                        sh_h.sample_rate_hz as f32 / 1000.0,
                        sh_h.channels
                    )
                } else if !sh_h.online {
                    format!("Shaker {}", sh_h.state_label)
                } else if sh_h.windows_muted {
                    "Shaker MUTED in Win".into()
                } else {
                    "Shaker Check Needed".into()
                };
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(5.0))
                    .border_b_1()
                    .border_color(T::border())
                    .child(format!(
                        "{} SimHub ({} configs · {shaker_txt})",
                        if snap.simhub.compliant { "●" } else { "▲" },
                        snap.simhub.files.len()
                    ))
                    .child(status_pill(
                        snap.simhub.compliant,
                        "COMPLIANT",
                        if sh_h.configured && !sh_h.functional {
                            "SHAKER CHECK"
                        } else {
                            "DRIFT"
                        },
                    ))
            })
            // Companion apps row
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(5.0))
                    .border_b_1()
                    .border_color(T::border())
                    .child(format!(
                        "Companion Apps ({apps_up}/{apps_enabled} running · CPU {:.0}% · RAM {:.1}G)",
                        snap.system.cpu_pct, snap.system.ram_used_gb
                    ))
                    .child(if let Some(app) = missing_app {
                        let is_degraded = app.health == system_health::AppRunHealth::Degraded;
                        let app_clone = app.clone();
                        let p = app.launch_path.clone();
                        let name = app.name.clone();
                        let btn_lbl = if is_degraded {
                            format!("↻ Restart {name}")
                        } else {
                            format!("Launch {name}")
                        };
                        pill_btn("cockpit-launch-app", btn_lbl, is_degraded)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let res = if is_degraded {
                                    system_health::restart_app_minimized(&app_clone)
                                } else {
                                    system_health::launch_app(&p)
                                };
                                match res {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        status_pill(true, "ALL UP", "").into_any_element()
                    }),
            )
            .child(sim_chip_row),
    );

    // --- CARD 2: MONITOR SETUP (TRUE-ASPECT-RATIO MONITOR PREVIEW + FOV READOUT) ---
    let fov_cfg = shell.backend.settings.read().fov.clone();
    let fov_calc = crate::backend::fov_calculator::calculate_fov(&fov_cfg);
    let live_disps = &snap.displays.live_displays;
    let disp_count = live_disps.len().max(1);

    // Uniform scale preserving each monitor's exact pixel aspect ratio (never artificially stretched!)
    let total_w_px: f32 = live_disps.iter().map(|d| d.width as f32).sum::<f32>().max(1920.0);
    let max_h_px: f32 = live_disps
        .iter()
        .map(|d| d.height as f32)
        .fold(1080.0f32, f32::max);
    let cockpit_scale = (460.0 / total_w_px).min(142.0 / max_h_px).min(0.105);

    let mut disp_boxes = div()
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(10.0));
    for (idx, d) in live_disps.iter().enumerate() {
        let aspect_lbl = crate::backend::fov_calculator::format_aspect_label(d.width, d.height);
        let conn = if d.connector.is_empty() {
            "Digital"
        } else {
            d.connector.as_str()
        };
        let model = if d.friendly_name.is_empty() {
            format!("Display {}", idx + 1)
        } else {
            d.friendly_name.clone()
        };
        let mode_badge = if d.is_surround_span {
            format!("SURROUND · {conn}")
        } else if d.is_primary {
            format!("★ {conn}")
        } else {
            conn.to_string()
        };
        let bw = (d.width as f32 * cockpit_scale).max(96.0);
        let bh = (d.height as f32 * cockpit_scale).max(68.0);
        let compact = bw < 190.0;
        disp_boxes = disp_boxes.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.0))
                // True aspect-ratio monitor bezel
                .child(
                    div()
                        .w(px(bw))
                        .h(px(bh))
                        .p(px(if compact { 7.0 } else { 10.0 }))
                        .rounded(px(9.0))
                        .bg(if d.is_surround_span { T::accent_bg() } else { T::ok_bg() })
                        .border_2()
                        .border_color(if d.is_surround_span { T::accent() } else { T::ok() })
                        .flex()
                        .flex_col()
                        .justify_between()
                        .overflow_hidden()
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
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::text())
                                        .child(format!("D{} · {model}", idx + 1)),
                                )
                                .child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(999.0))
                                        .bg(T::surface())
                                        .text_size(px(8.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if d.is_surround_span { T::accent() } else { T::ok() })
                                        .child(mode_badge),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(1.5))
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(if compact { 13.0 } else { 19.0 }))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::text())
                                        .child(format!("{} × {}", d.width, d.height)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::cyan())
                                        .child(format!("{} Hz · {}° · {aspect_lbl}", d.refresh_hz, d.orientation_deg)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .font_family("Consolas")
                                .text_size(px(8.5))
                                .text_color(T::text_sec())
                                .child(format!(
                                    "FOV h{:.0}°/v{:.0}°",
                                    fov_calc.total_hfov_deg,
                                    fov_calc.vfov_deg
                                ))
                                .child(format!("({},{})", d.x, d.y)),
                        ),
                )
                // Proportional monitor stand neck + base
                .child(div().w(px((bw * 0.08).clamp(14.0, 24.0))).h(px(4.5)).bg(T::border_strong()))
                .child(div().w(px((bw * 0.28).clamp(44.0, 80.0))).h(px(3.5)).rounded(px(2.0)).bg(T::border_strong())),
        );
    }

    let active_prof = snap
        .displays
        .active_profile_name
        .clone()
        .unwrap_or_else(|| "Current Baseline".into());
    let first_prof = snap.displays.saved_profiles.first().cloned();

    let surround_card = modular_card(
        "Monitor Setup",
        edit,
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .font_family("Consolas")
                    .text_size(px(10.0))
                    .text_color(T::text_sec())
                    .child(format!(
                        "{} · {}",
                        snap.displays.gpu_name.replace("NVIDIA GeForce ", ""),
                        if snap.displays.surround_active {
                            "NVIDIA Surround"
                        } else if disp_count > 1 {
                            "Extended"
                        } else {
                            "Single"
                        }
                    )),
            )
            .child(
                div()
                    .id("cockpit-expand-displays")
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(T::accent())
                    .cursor_pointer()
                    .child("FOV & Setup ↗")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.workspace = ActiveWorkspace::Displays;
                        cx.notify();
                    })),
            ),
        div()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .p(px(12.0))
                    .rounded(px(8.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .min_h(px(150.0))
                    .flex()
                    .flex_col()
                    .items_stretch()
                    .justify_center()
                    .child(disp_boxes),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(T::text_sec())
                            .child(format!("Profile: {active_prof}")),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                pill_btn("cockpit-save-disp", "Save Current", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        let res = nvidia_surround::save_current_as_profile("Rigmaster Saved");
                                        this.backend.set_toast(match res {
                                            Ok(p) => format!("Saved display profile '{}'", p.name),
                                            Err(e) => e,
                                        });
                                        this.backend.force_refresh_slow();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn("cockpit-reapply-disp", "Re-Apply", true).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        if let Some(p) = &first_prof {
                                            match nvidia_surround::apply_display_profile(p) {
                                                Ok(m) => this.backend.set_toast(m),
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        }
                                    }),
                                ),
                            ),
                    ),
            ),
    );

    // --- CARD 3: EMBEDDED 7.1 SOUND METERS ---
    let audio_card = modular_card(
        "7.1 Audio & Overlay",
        edit,
        div()
            .id("cockpit-pop-hud")
            .text_size(px(11.0))
            .text_color(T::accent())
            .cursor_pointer()
            .child("Pop Out ◰")
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_sound_overlay(cx);
            })),
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.0))
                    .child(
                        div()
                            .text_color(T::text_sec())
                            .child(
                                snap.audio_meter
                                    .device_name
                                    .split(" (")
                                    .next()
                                    .unwrap_or("Output")
                                    .to_string(),
                            ),
                    )
                    .child(status_pill(
                        snap.sonar.fully_compliant(),
                        "SONAR 4/4 OK",
                        &if !snap.sonar.healthy() {
                            "SONAR CHECK".into()
                        } else {
                            format!("{} CH DRIFT", snap.sonar.drifted_channel_count())
                        },
                    )),
            )
            // Compact 4-channel Sonar strip (Gaming · Chat · Media · Aux)
            .when(!snap.sonar.channels.is_empty(), |d| {
                let mut row = div().flex().flex_wrap().gap(px(4.0));
                for ch in &snap.sonar.channels {
                    let ok = ch.is_compliant();
                    let vol_s = ch
                        .volume_pct
                        .map(|v| if ch.muted == Some(true) { "MUTE".into() } else { format!("{v}%") })
                        .unwrap_or_else(|| "—".into());
                    row = row.child(
                        div()
                            .px(px(5.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(if ok { T::elevated() } else { T::warn_bg() })
                            .border_1()
                            .border_color(if ok { T::border() } else { T::warn() })
                            .font_family("Consolas")
                            .text_size(px(9.5))
                            .text_color(if ok { T::text_sec() } else { T::warn() })
                            .child(format!(
                                "{} {} {}",
                                if ok { "✓" } else { "▲" },
                                ch.label,
                                vol_s
                            )),
                    );
                }
                d.child(row)
            })
            .child(render_led_meters(
                &snap.audio_meter.channel_labels,
                &snap.audio_meter.peaks,
                &snap.audio_meter.peak_holds,
                14,
                76.0,
                true,
                true,
                true,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        pill_btn("cockpit-hud-cta", "Toggle Transparent HUD", true)
                            .flex_1()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sound_overlay(cx);
                            })),
                    )
                    .child(
                        pill_btn("cockpit-audio-doc", "Doctor", false).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.workspace = ActiveWorkspace::Audio;
                                cx.notify();
                            },
                        )),
                    ),
            ),
    );

    // --- CARD 4: EMBEDDED FANATEC + MOZA LIVE ---
    let hw = &snap.hardware;
    let base_title = hw
        .detected_profile
        .base
        .as_ref()
        .map(|b| format!("{} ({:.0} Nm)", b.name, hw.fanatec.max_torque_nm.max(b.max_torque_nm)))
        .unwrap_or_else(|| {
            if hw.fanatec.connected {
                format!("{} ({:.0} Nm)", hw.fanatec.name, hw.fanatec.max_torque_nm)
            } else if hw.wheelbase_hid_connected {
                "Wheelbase USB HID Active".into()
            } else {
                "Wheelbase Standby".into()
            }
        });
    let wheel_sub = hw
        .detected_profile
        .wheel
        .as_ref()
        .map(|w| w.name.to_string())
        .unwrap_or_else(|| format!("{} · {} HID dev(s)", hw.moza_shifter_name, hw.joysticks.len()));
    let wheel_thumb = hw
        .detected_profile
        .wheel
        .as_ref()
        .and_then(|w| crate::ui::hardware_assets::hardware_image(w.image_key));

    let hardware_card = modular_card(
        "Wheel, Base & Moza Live",
        edit,
        div()
            .id("cockpit-expand-hw")
            .text_size(px(11.0))
            .text_color(T::accent())
            .cursor_pointer()
            .child("Telemetry & Catalog ↗")
            .on_click(cx.listener(|this, _, _, cx| {
                this.workspace = ActiveWorkspace::Hardware;
                cx.notify();
            })),
        div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .text_size(px(11.5))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .min_w_0()
                            .when_some(wheel_thumb, |d, image| {
                                d.child(
                                    img(image)
                                        .w(px(34.0))
                                        .h(px(34.0))
                                        .rounded(px(5.0))
                                        .border_1()
                                        .border_color(T::border()),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text())
                                            .child(base_title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(T::text_sec())
                                            .child(wheel_sub),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_color(T::cyan())
                            .font_weight(FontWeight::BOLD)
                            .child(format!("{:+.1}°", hw.steer_deg)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(metric_well("THR", &format!("{:.0}%", hw.throttle_pct), T::ok()))
                    .child(metric_well("BRK", &format!("{:.0}%", hw.brake_pct), T::err()))
                    .child(metric_well("CLU", &format!("{:.0}%", hw.clutch_pct), T::cyan()))
                    .child(metric_well(
                        "MOZA HB",
                        &format!("{:.0}%", hw.moza_hb_out * 100.0),
                        T::warn(),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(2.0))
                    .child(
                        div()
                            .text_color(T::text_sec())
                            .child(format!(
                                "{} · {} HID dev(s)",
                                hw.moza_shifter_name,
                                hw.joysticks.len()
                            )),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(T::accent_bg())
                            .text_color(T::accent())
                            .font_weight(FontWeight::BOLD)
                            .child(format!("Gear {}", hw.moza_shifter_gear)),
                    ),
            ),
    );

    // --- CARD 5: CONFIG DRIFT & HISTORY ---
    let active_drifts: Vec<_> = snap
        .timeline
        .targets
        .iter()
        .filter(|t| t.drifted)
        .collect();
    let total_targets = snap.timeline.targets.len();
    let mut tl_list = div().flex().flex_col().gap(px(6.0));

    if active_drifts.is_empty() {
        // Zero active drift -> show explicit green compliant state instead of alarming orange cards
        tl_list = tl_list.child(
            div()
                .p(px(9.0))
                .rounded(px(6.0))
                .bg(T::ok_bg())
                .border_1()
                .border_color(T::ok())
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::ok())
                                .child(format!(
                                    "✓ All {total_targets} Tracked Configs Match Baseline"
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(T::text_sec())
                                .child("0 active drifts across iRacing, LMU, R3E, ACE, ACR, AMS2, SimHub & Marvin"),
                        ),
                ),
        );

        if !snap.timeline.events.is_empty() {
            tl_list = tl_list.child(
                div()
                    .pt(px(2.0))
                    .text_size(px(9.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(T::muted())
                    .child("RECENT BASELINE ACTIVITY (COMPLIANT)"),
            );
            for ev in snap.timeline.events.iter().take(2) {
                let ev_id = ev.id;
                let summary = format!("{} · {}", ev.file_label, ev.origin);
                tl_list = tl_list.child(
                    div()
                        .id(SharedString::from(format!("cockpit-tl-hist-{ev_id}")))
                        .px(px(8.0))
                        .py(px(5.5))
                        .rounded(px(6.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border())
                        .hover(|s| s.bg(T::hover()))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_diff_event = Some(ev_id);
                            this.workspace = ActiveWorkspace::Timeline;
                            cx.notify();
                        }))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .min_w_0()
                                .child(sim_badge(&ev.sim))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(T::text_sec())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(summary),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(9.5))
                                        .text_color(T::muted())
                                        .child(ev.timestamp.clone()),
                                )
                                .child(div().text_color(T::ok()).text_size(px(10.5)).child("✓")),
                        ),
                );
            }
        }
    } else {
        // Active drifts exist -> surface ONLY the genuinely drifted configs with Accept / Revert
        for (idx, t) in active_drifts.iter().take(3).enumerate() {
            let full_p = t.full_path.to_string_lossy().to_string();
            let path_acc = full_p.clone();
            let path_rev = full_p.clone();
            let path_sel = full_p.clone();
            let diff_summary = if let Some(d) = t.drift_diffs.first() {
                format!("{}: {} → {}", d.key, d.old_val, d.new_val)
            } else {
                format!("{} · Modified vs baseline", t.file_label)
            };

            tl_list = tl_list.child(
                div()
                    .id(SharedString::from(format!("cockpit-tl-drift-{idx}")))
                    .p(px(7.0))
                    .rounded(px(6.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(T::warn())
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_diff_event = None;
                        this.selected_diff_target = Some(path_sel.clone());
                        this.workspace = ActiveWorkspace::Timeline;
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(sim_badge(&t.sim))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::warn())
                                            .child(t.file_label.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(T::text())
                                    .child(diff_summary),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .flex_shrink_0()
                            .child(
                                pill_btn(SharedString::from(format!("cockpit-acc-{idx}")), "✓", false)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match config_timeline::pin_current_as_baseline(&path_acc) {
                                            Ok(m) => this.backend.set_toast(m),
                                            Err(e) => this.backend.set_toast(e),
                                        }
                                        this.backend.force_refresh_slow();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                pill_btn(SharedString::from(format!("cockpit-rev-{idx}")), "↺", true)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match config_timeline::revert_to_baseline(&path_rev) {
                                            Ok(m) => this.backend.set_toast(m),
                                            Err(e) => this.backend.set_toast(e),
                                        }
                                        this.backend.force_refresh_slow();
                                        cx.notify();
                                    })),
                            ),
                    ),
            );
        }
    }

    let timeline_card = modular_card(
        "Config Drift & History",
        edit,
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(status_pill(
                active_drifts.is_empty(),
                "0 DRIFTS",
                &format!("{} DRIFT(S)", active_drifts.len()),
            ))
            .child(
                div()
                    .id("cockpit-expand-tl")
                    .text_size(px(11.0))
                    .text_color(T::accent())
                    .cursor_pointer()
                    .child("All 6 Sims ↗")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.workspace = ActiveWorkspace::Timeline;
                        cx.notify();
                    })),
            ),
        tl_list,
    );

    // --- CARD 6: COMPANION APPS & SYSTEM / NETWORK TELEMETRY ---
    let mut app_chips = div().flex().flex_wrap().gap(px(6.0));
    for (idx, a) in snap.system.apps.iter().enumerate() {
        let p = a.launch_path.clone();
        let a_clone = a.clone();
        let is_healthy = a.is_healthy();
        let is_degraded = a.health == system_health::AppRunHealth::Degraded;
        let can_click = (!a.running || is_degraded) && !p.is_empty();
        let detail_s = if is_degraded && !a.status_detail.is_empty() {
            format!(" · {} (click ↻)", a.status_detail)
        } else if is_healthy && !a.status_detail.is_empty() {
            format!(" · {} · {}M", a.status_detail, a.memory_mb)
        } else if a.running && a.memory_mb > 0 {
            format!(" · {}M", a.memory_mb)
        } else {
            String::new()
        };
        app_chips = app_chips.child(
            div()
                .id(SharedString::from(format!("cockpit-app-{idx}")))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(5.0))
                .bg(if is_degraded { T::warn_bg() } else { T::elevated() })
                .border_1()
                .border_color(if is_healthy {
                    T::border()
                } else if is_degraded || a.enabled {
                    T::warn()
                } else {
                    T::border()
                })
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(11.0))
                .cursor(if can_click { CursorStyle::PointingHand } else { CursorStyle::Arrow })
                .child(
                    div()
                        .text_color(if is_healthy {
                            T::ok()
                        } else if is_degraded {
                            T::warn()
                        } else if a.enabled {
                            T::err()
                        } else {
                            T::muted()
                        })
                        .child(if is_healthy {
                            "●"
                        } else if is_degraded {
                            "▲"
                        } else {
                            "○"
                        }),
                )
                .child(format!("{}{}", a.name, detail_s))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if can_click {
                        let res = if is_degraded {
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

    let mut ping_strip = div().flex().items_center().gap(px(10.0)).text_size(px(11.0));
    for p in &snap.system.pings {
        let ms_txt = p
            .latency_ms
            .map(|ms| format!("{ms}ms"))
            .unwrap_or_else(|| "—".into());
        ping_strip = ping_strip.child(
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(div().text_color(T::muted()).child(p.label.clone()))
                .child(
                    div()
                        .text_color(if p.latency_ms.is_some() { T::ok() } else { T::warn() })
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(ms_txt),
                ),
        );
    }

    let system_card = modular_card(
        "Companion Apps & System Health",
        edit,
        ping_strip,
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(app_chips)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .text_size(px(11.0))
                    .text_color(T::text_sec())
                    .child(format!("CPU {:.1}%", snap.system.cpu_pct))
                    .child(format!(
                        "RAM {:.1} / {:.0} GB",
                        snap.system.ram_used_gb, snap.system.ram_total_gb
                    ))
                    .child(format!("C: {:.0} GB Free", snap.system.disk_free_gb)),
            ),
    );

    // --- CARD: SIM GAME LAUNCHER SHORTCUTS (ALL SUPPORTED & INSTALLED SIMS WITH GAME ICONS) ---
    let sets_for_launcher = shell.backend.settings.read().clone();
    let installed_count = snap.watchdog.sims.iter().filter(|s| s.installed).count();
    let total_sims = snap.watchdog.sims.len();
    let mut sim_launcher_grid = div().w_full().flex().flex_row().gap(px(8.0));

    for sim in &snap.watchdog.sims {
        let accent = rgb(sim.accent_hex);
        let accent_bg = rgba((sim.accent_hex << 8) | 0x1A);
        let accent_bd = rgba((sim.accent_hex << 8) | 0x66);
        let icon = sim_icon_image(&sim.id);
        let active_prof = sets_for_launcher
            .game_profiles
            .get(&sim.id)
            .cloned()
            .unwrap_or_else(|| {
                crate::backend::iracing_quickrace::GameProfileConfig::default_for(&sim.id)
            });
        let is_vr = active_prof.display_mode == DisplayOutputMode::Vr;
        let slot_lbl = slot_index_to_label(active_prof.default_dd2_slot);
        let installed = sim.installed;
        let sim_for_launch = sim.clone();
        let sim_id_vr = sim.id.clone();
        let sim_id_prof = sim.id.clone();

        sim_launcher_grid = sim_launcher_grid.child(
            div()
                .flex_1()
                .min_w_0()
                .p(px(9.0))
                .rounded(px(9.0))
                .bg(if installed { T::elevated() } else { T::well() })
                .border_1()
                .border_color(if installed { T::border_strong() } else { T::border() })
                .opacity(if installed { 1.0 } else { 0.58 })
                .flex()
                .flex_col()
                .gap(px(7.0))
                // Top row: Game Icon + Name + Installed / Profile metadata
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(34.0))
                                .h(px(34.0))
                                .rounded(px(7.0))
                                .bg(if installed { accent_bg } else { T::surface() })
                                .border_1()
                                .border_color(if installed { accent_bd } else { T::border() })
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .flex_shrink_0()
                                .child(if let Some(ic) = icon {
                                    img(ic)
                                        .w(px(28.0))
                                        .h(px(28.0))
                                        .rounded(px(5.0))
                                        .object_fit(ObjectFit::Contain)
                                        .into_any_element()
                                } else {
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(11.0))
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
                                .gap(px(1.5))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .w(px(6.5))
                                                .h(px(6.5))
                                                .rounded_full()
                                                .flex_shrink_0()
                                                .bg(if installed { T::ok() } else { T::muted() }),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(T::text())
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(sim.name.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(9.5))
                                        .text_color(T::text_sec())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(if installed {
                                            format!(
                                                "{} · {}",
                                                if is_vr { "VR" } else { "Flat" },
                                                slot_lbl
                                            )
                                        } else {
                                            "Not Installed".into()
                                        }),
                                ),
                        ),
                )
                // Bottom action bar: Primary Launch button + VR/Flat quick toggle + Profile gear
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            div()
                                .id(SharedString::from(format!("cockpit-launch-sim-{}", sim.id)))
                                .flex_1()
                                .py(px(4.5))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .bg({
                                    let active_sim = snap.watchdog.phase.active_sim_name();
                                    let is_this_running = active_sim == Some(sim.name.as_str());
                                    let other_running = active_sim.is_some() && !is_this_running;
                                    if is_this_running {
                                        T::ok_bg()
                                    } else if other_running {
                                        T::warn_bg()
                                    } else if installed {
                                        accent_bg
                                    } else {
                                        T::surface()
                                    }
                                })
                                .border_1()
                                .border_color({
                                    let active_sim = snap.watchdog.phase.active_sim_name();
                                    let is_this_running = active_sim == Some(sim.name.as_str());
                                    let other_running = active_sim.is_some() && !is_this_running;
                                    if is_this_running {
                                        T::ok()
                                    } else if other_running {
                                        T::warn()
                                    } else if installed {
                                        accent_bd
                                    } else {
                                        T::border()
                                    }
                                })
                                .when(installed && snap.watchdog.phase.active_sim_name().is_none(), |d| {
                                    d.hover(move |s| s.bg(accent).text_color(rgb(0x06090F)))
                                })
                                .cursor(if installed && snap.watchdog.phase.active_sim_name().is_none() {
                                    CursorStyle::PointingHand
                                } else {
                                    CursorStyle::Arrow
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color({
                                    let active_sim = snap.watchdog.phase.active_sim_name();
                                    if active_sim == Some(sim.name.as_str()) {
                                        T::ok()
                                    } else if active_sim.is_some() {
                                        T::warn()
                                    } else if installed {
                                        T::text()
                                    } else {
                                        T::muted()
                                    }
                                })
                                .child({
                                    let active_sim = snap.watchdog.phase.active_sim_name();
                                    if active_sim == Some(sim.name.as_str()) {
                                        "● RUNNING"
                                    } else if active_sim.is_some() {
                                        "🔒 Sim Active"
                                    } else if !installed {
                                        "Missing"
                                    } else if is_vr {
                                        "🥽 Launch VR"
                                    } else {
                                        "▶ Launch"
                                    }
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
                                    .id(SharedString::from(format!(
                                        "cockpit-sim-vr-toggle-{}",
                                        sim.id
                                    )))
                                    .px(px(6.0))
                                    .py(px(4.5))
                                    .rounded(px(6.0))
                                    .bg(if is_vr { rgba(0x38BDF824) } else { T::surface() })
                                    .border_1()
                                    .border_color(if is_vr { T::cyan() } else { T::border() })
                                    .hover(|s| s.bg(T::hover()).border_color(T::cyan()))
                                    .cursor_pointer()
                                    .text_size(px(10.0))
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
                                            "Switched {} → {} ({})",
                                            sim_id_vr.to_uppercase(),
                                            pname,
                                            mode.label()
                                        ));
                                        cx.notify();
                                    })),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("cockpit-sim-prof-{}", sim.id)))
                                .px(px(6.0))
                                .py(px(4.5))
                                .rounded(px(6.0))
                                .bg(T::surface())
                                .border_1()
                                .border_color(T::border())
                                .hover(|s| s.bg(T::hover()).border_color(T::accent()))
                                .cursor_pointer()
                                .text_size(px(10.0))
                                .text_color(T::text_sec())
                                .child("⚙")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.gp_sim_filter = sim_id_prof.clone();
                                    let pid = this
                                        .backend
                                        .settings
                                        .read()
                                        .game_profiles
                                        .get(&sim_id_prof)
                                        .map(|p| p.profile_id.clone());
                                    if let Some(pid) = pid {
                                        this.select_game_profile(&pid, window, cx);
                                    }
                                    this.workspace = ActiveWorkspace::GameProfiles;
                                    cx.notify();
                                })),
                        ),
                ),
        );
    }

    let sim_launcher_card = modular_card(
        "Sim Game Launcher",
        edit,
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .font_family("Consolas")
                    .text_size(px(10.5))
                    .text_color(T::ok())
                    .child(format!("● {installed_count}/{total_sims} installed")),
            )
            .child(
                pill_btn("cockpit-open-profiles", "◈ Profiles ↗", false).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.workspace = ActiveWorkspace::GameProfiles;
                        cx.notify();
                    }),
                ),
            )
            .child(
                pill_btn("cockpit-open-bigscreen", "⛶ Big Screen ↗", true).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.set_big_screen(true, cx);
                    }),
                ),
            ),
        sim_launcher_grid,
    );

    // Prominent Big "Fix All" Pitwall Action Banner at top of Cockpit
    let active_sim_banner = snap.watchdog.phase.active_sim_name().map(|s| s.to_string());
    let cockpit_fix_all_banner = div()
        .px(px(14.0))
        .py(px(10.0))
        .rounded(px(10.0))
        .bg(if drifts > 0 { T::warn_bg() } else { T::surface() })
        .border_1()
        .border_color(if drifts > 0 { T::warn() } else { T::border() })
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if drifts > 0 { T::warn() } else { T::ok() })
                                .child(if drifts > 0 {
                                    format!("▲ {drifts} Rig Compliance Issue(s) Detected")
                                } else {
                                    "● All Rig Systems Compliant & Ready to Race".into()
                                }),
                        )
                        .when_some(active_sim_banner.clone(), |d, sim_n| {
                            d.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(T::ok_bg())
                                    .border_1()
                                    .border_color(T::ok())
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::ok())
                                    .child(format!("🔒 ACTIVE SIM: {sim_n} (Other launches locked)")),
                            )
                        })
                        .when(snap.watchdog.windows_dnd_active, |d| {
                            d.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(T::elevated())
                                    .border_1()
                                    .border_color(T::border_strong())
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .text_color(T::cyan())
                                    .child(format!("🌙 {}", snap.watchdog.windows_dnd_reason)),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(T::text_sec())
                        .child(if drifts > 0 {
                            "One click repairs stopped global apps, audio routing, monitor layout compliance, and drifted configs."
                        } else {
                            "Displays, Audio Sonar, Global Companion Apps, SimHub Shakers, Marvin FFB, and Sim Configs all pass."
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    pill_btn("cockpit-cfg-global-apps", "⚙ Configure App Checks", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.workspace = ActiveWorkspace::Installer;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    div()
                        .id("cockpit-big-fix-all-btn")
                        .px(px(22.0))
                        .py(px(10.0))
                        .rounded(px(9.0))
                        .bg(if drifts > 0 { T::accent_cta() } else { T::ok_bg() })
                        .border_1()
                        .border_color(if drifts > 0 { T::accent() } else { T::ok() })
                        .hover(|s| s.bg(T::accent()).text_color(T::cta_text()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .text_size(px(13.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if drifts > 0 { T::cta_text() } else { T::ok() })
                        .child(if drifts > 0 {
                            format!("⚡ FIX ALL ({drifts})")
                        } else {
                            "✓ FIX ALL · RE-VERIFY".into()
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_fix_all();
                            cx.notify();
                        })),
                ),
        );

    // Concept C Modular Pitwall Bento Grid (full-height scalable layout)
    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .when(edit, |d| {
            d.child(
                div()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(T::accent_bg())
                    .border_1()
                    .border_color(T::accent_border())
                    .text_size(px(11.5))
                    .text_color(T::accent())
                    .child("Edit Layout Mode Active — Arke Modular Pitwall cards highlighted. Click 'Done Editing' in the ribbon to lock layout."),
            )
        })
        // Prominent Cockpit Big "Fix All" Command Banner
        .child(cockpit_fix_all_banner)
        // Full-width Quick-Launch Racing Sims dock with game icons
        .child(sim_launcher_card)
        // Top 2-column row (6 + 6, scales vertically)
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(health_card))
                .child(div().flex_1().child(surround_card)),
        )
        // Middle 3-column row (4 + 4 + 4, scales vertically)
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(audio_card))
                .child(div().flex_1().child(hardware_card))
                .child(div().flex_1().child(timeline_card)),
        )
        // Bottom full-width Companion Apps & System Telemetry strip
        .child(system_card)
}

fn metric_well(label: &str, val: &str, color: Rgba) -> Div {
    div()
        .flex_1()
        .p(px(6.0))
        .rounded(px(5.0))
        .bg(T::elevated())
        .border_1()
        .border_color(T::border())
        .flex()
        .flex_col()
        .items_center()
        .child(div().text_size(px(9.5)).text_color(T::muted()).child(label.to_string()))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(val.to_string()),
        )
}

use crate::backend::fov_calculator::{self, FovCalculation, FovRigConfig};
use crate::backend::nvidia_surround::{self, short_dev};
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, sim_badge, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_displays(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let report = shell.backend.snapshot.read().displays.clone();
    let fov_cfg = shell.backend.settings.read().fov.clone();
    let fov = fov_calculator::calculate_fov(&fov_cfg);
    let active_profile = report
        .active_profile_name
        .as_deref()
        .and_then(|n| report.saved_profiles.iter().find(|p| p.name == n))
        .or_else(|| report.saved_profiles.first())
        .cloned();

    // ===================== 1. AUTO-SCALING MONITOR SETUP VISUALIZATION =====================
    let disp_count = report.live_displays.len().max(1);
    let mut topology_row = div()
        .w_full()
        .flex()
        .items_stretch()
        .justify_center()
        .gap(px(14.0));

    for (idx, d) in report.live_displays.iter().enumerate() {
        let conn = if d.connector.is_empty() {
            "Digital"
        } else {
            d.connector.as_str()
        };
        let aspect_lbl = fov_calculator::format_aspect_label(d.width, d.height);
        let bezel_h = if disp_count == 1 { 172.0 } else { 150.0 };
        topology_row = topology_row.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.0))
                // Full-width auto-scaling realistic monitor bezel
                .child(
                    div()
                        .w_full()
                        .h(px(bezel_h))
                        .p(px(16.0))
                        .rounded(px(12.0))
                        .bg(if d.is_surround_span { T::accent_bg() } else { T::ok_bg() })
                        .border_2()
                        .border_color(if d.is_surround_span { T::accent() } else { T::ok() })
                        .flex()
                        .flex_col()
                        .justify_between()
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
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(T::text())
                                                .child(format!(
                                                    "D{} · {} {}",
                                                    idx + 1,
                                                    short_dev(&d.device_name),
                                                    if d.is_primary { "★ Primary" } else { "" }
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(T::text_sec())
                                                .child(d.friendly_name.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(2.5))
                                        .rounded(px(999.0))
                                        .bg(T::surface())
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if d.is_surround_span { T::accent() } else { T::cyan() })
                                        .child(if d.is_surround_span {
                                            format!("NVIDIA SURROUND · {conn}")
                                        } else {
                                            format!("{aspect_lbl} · {conn}")
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(if disp_count == 1 { 30.0 } else { 20.0 }))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::text())
                                        .child(format!("{} × {}  @  {} Hz", d.width, d.height, d.refresh_hz)),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(T::text_sec())
                                        .child(format!("Adapter: {} · {}-bit · {}°", d.adapter_name, d.bits_per_pel, d.orientation_deg)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .font_family("Consolas")
                                .text_size(px(10.0))
                                .text_color(T::text_sec())
                                .child(format!("Desktop Pos: ({}, {})", d.x, d.y))
                                .child(if d.is_surround_span {
                                    "Mode: NVIDIA Surround Span"
                                } else if disp_count > 1 {
                                    "Mode: Extended Multi-Monitor"
                                } else {
                                    "Mode: Single Display"
                                }),
                        ),
                )
                // Monitor stand neck + base
                .child(div().w(px(26.0)).h(px(6.0)).bg(T::border_strong()))
                .child(div().w(px(96.0)).h(px(4.0)).rounded(px(2.0)).bg(T::border_strong())),
        );
    }

    // ===================== 2. VISUAL & EXPLANATORY SIM-RIG FOV CALCULATOR =====================
    let live_first_res = report
        .live_displays
        .first()
        .map(|d| (d.width, d.height))
        .unwrap_or((3440, 1440));
    let live_count_guess: u8 = if report.live_displays.len() >= 3 || report.surround_active {
        3
    } else {
        1
    };

    let diag_presets: [f32; 8] = [27.0, 32.0, 34.0, 38.0, 45.0, 49.0, 55.0, 57.0];
    let mut diag_pills = div().flex().flex_wrap().items_center().gap(px(4.0));
    for &inch in &diag_presets {
        let on = (fov_cfg.diagonal_inches - inch).abs() < 0.25;
        diag_pills = diag_pills.child(
            div()
                .id(SharedString::from(format!("fov-diag-{}", inch as u32)))
                .px(px(7.0))
                .py(px(3.0))
                .rounded(px(5.0))
                .bg(if on { T::accent_cta() } else { T::well() })
                .border_1()
                .border_color(if on { T::accent() } else { T::border() })
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(if on { T::cta_text() } else { T::text_sec() })
                .cursor_pointer()
                .child(format!("{inch:.0}\""))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.fov.diagonal_inches = inch;
                    s.save();
                    cx.notify();
                })),
        );
    }

    let curve_presets: [(u32, &str); 5] = [
        (0, "Flat (∞)"),
        (1800, "1800R"),
        (1500, "1500R"),
        (1000, "1000R"),
        (800, "800R"),
    ];
    let mut curve_pills = div().flex().flex_wrap().items_center().gap(px(4.0));
    for &(r_mm, lbl) in &curve_presets {
        let on = fov_cfg.curvature_r_mm == r_mm;
        curve_pills = curve_pills.child(
            div()
                .id(SharedString::from(format!("fov-curve-{r_mm}")))
                .px(px(8.0))
                .py(px(3.5))
                .rounded(px(5.0))
                .bg(if on { T::accent_cta() } else { T::well() })
                .border_1()
                .border_color(if on { T::accent() } else { T::border() })
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(if on { T::cta_text() } else { T::text_sec() })
                .cursor_pointer()
                .child(lbl)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.fov.curvature_r_mm = r_mm;
                    s.save();
                    cx.notify();
                })),
        );
    }

    let res_presets: [(u32, u32, &str); 6] = [
        (2560, 1440, "16:9 (2560×1440)"),
        (3440, 1440, "21:9 (3440×1440)"),
        (5120, 2160, "21:9 5K2K (5120×2160)"),
        (5120, 1440, "32:9 (5120×1440)"),
        (3840, 2160, "16:9 4K (3840×2160)"),
        (7680, 2160, "32:9 DUHD (7680×2160)"),
    ];
    let mut res_pills = div().flex().flex_wrap().items_center().gap(px(4.0));
    for (idx, &(rw, rh, lbl)) in res_presets.iter().enumerate() {
        let on = fov_cfg.width_px == rw && fov_cfg.height_px == rh;
        res_pills = res_pills.child(
            div()
                .id(SharedString::from(format!("fov-res-{idx}")))
                .px(px(7.0))
                .py(px(3.0))
                .rounded(px(5.0))
                .bg(if on { T::accent_bg() } else { T::well() })
                .border_1()
                .border_color(if on { T::accent() } else { T::border() })
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if on { T::accent() } else { T::text_sec() })
                .cursor_pointer()
                .child(lbl)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.fov.width_px = rw;
                    s.fov.height_px = rh;
                    s.save();
                    cx.notify();
                })),
        );
    }

    // Per-Sim Ready-to-Enter FOV Grid
    let mut sim_fov_row = div().flex().gap(px(6.0));
    for rec in &fov.per_sim {
        sim_fov_row = sim_fov_row.child(
            div()
                .flex_1()
                .min_w_0()
                .p(px(9.0))
                .rounded(px(8.0))
                .bg(T::well())
                .border_1()
                .border_color(T::sim_border(rec.sim))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(sim_badge(rec.sim))
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(T::muted())
                                .child(rec.setting_name),
                        ),
                )
                .child(
                    div()
                        .font_family("Consolas")
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text())
                        .child(rec.primary_value.clone()),
                )
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(T::text_sec())
                        .child(rec.extra_note.clone()),
                ),
        );
    }

    // Explanatory Optical Summary Banner
    let explanation_text = if fov_cfg.screen_count >= 3 {
        format!(
            "Triple {:.0}\" ({}) setup at {:.0} cm eye distance: angle your left & right side screens inward by {:.1}° so each panel sits perpendicular to your eyes. Total horizontal FOV is {:.1}° (3 × {:.1}°) with a physical span of {:.0} cm; vertical FOV stays {:.1}°.",
            fov_cfg.diagonal_inches,
            fov.aspect_label,
            fov_cfg.eye_distance_cm,
            fov.triple_side_angle_deg,
            fov.total_hfov_deg,
            fov.single_hfov_deg,
            fov.total_rig_width_cm,
            fov.vfov_deg,
        )
    } else if fov_cfg.curvature_r_mm > 0 {
        format!(
            "Single {:.0}\" {} with {}R curvature at {:.0} cm eye distance: the curve pulls screen edges {:.1} cm closer to your eyes (effective edge distance {:.1} cm), expanding natural horizontal FOV from {:.1}° (flat) to {:.1}° (+{:.1}° curve gain) while vertical FOV is {:.1}°.",
            fov_cfg.diagonal_inches,
            fov.aspect_label,
            fov_cfg.curvature_r_mm,
            fov_cfg.eye_distance_cm,
            fov.curve_depth_cm,
            fov.effective_edge_distance_cm,
            fov.flat_hfov_deg,
            fov.total_hfov_deg,
            fov.curve_gain_deg,
            fov.vfov_deg,
        )
    } else {
        format!(
            "Single flat {:.0}\" {} ({:.1} × {:.1} cm) at {:.0} cm eye distance gives {:.1}° true horizontal FOV and {:.1}° vertical FOV. Moving 10 cm closer or adding curvature widens your natural peripheral vision for better apex & mirror awareness.",
            fov_cfg.diagonal_inches,
            fov.aspect_label,
            fov.screen_arc_width_cm,
            fov.screen_height_cm,
            fov_cfg.eye_distance_cm,
            fov.total_hfov_deg,
            fov.vfov_deg,
        )
    };

    let fov_card = modular_card(
        "Sim-Rig Optical FOV Calculator — Visual Geometry & Per-Sim Values",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .px(px(8.0))
                    .py(px(2.5))
                    .rounded(px(999.0))
                    .bg(T::accent_bg())
                    .font_family("Consolas")
                    .text_size(px(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(T::accent())
                    .child(format!("hFOV {:.1}°  ·  vFOV {:.1}°", fov.total_hfov_deg, fov.vfov_deg)),
            )
            .child(
                pill_btn("fov-sync-live", "⌖ Sync From Live Monitor", false).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let (w, h) = live_first_res;
                        let per_w = if live_count_guess == 3 && w > 5000 { w / 3 } else { w };
                        {
                            let mut s = this.backend.settings.write();
                            s.fov.width_px = per_w;
                            s.fov.height_px = h;
                            s.fov.screen_count = live_count_guess;
                            s.save();
                        }
                        this.backend.set_toast(format!(
                            "Synced FOV calculator to live display ({per_w}×{h}, {} screen)",
                            live_count_guess
                        ));
                        cx.notify();
                    },
                )),
            ),
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            // Controls row (2 clean rows of interactive pills & steppers)
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            // Screen Count
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(T::text_sec()).child("Screens:"))
                                    .child(pill_btn("fov-cnt-1", "1 Screen (Single)", fov_cfg.screen_count == 1).on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write(); s.fov.screen_count = 1; s.save(); cx.notify();
                                    })))
                                    .child(pill_btn("fov-cnt-3", "3 Screens (Triples)", fov_cfg.screen_count >= 3).on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write(); s.fov.screen_count = 3; s.save(); cx.notify();
                                    }))),
                            )
                            // Curvature Radius
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(T::text_sec()).child("Curve:"))
                                    .child(curve_pills),
                            )
                            // Eye-to-Screen Distance
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(T::text_sec()).child("Eye Distance:"))
                                    .child(pill_btn("fov-d-m5", "−5", false).on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write(); s.fov.eye_distance_cm = (s.fov.eye_distance_cm - 5.0).max(35.0); s.save(); cx.notify();
                                    })))
                                    .child(pill_btn("fov-d-m1", "−1", false).on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write(); s.fov.eye_distance_cm = (s.fov.eye_distance_cm - 1.0).max(35.0); s.save(); cx.notify();
                                    })))
                                    .child(
                                        div()
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(5.0))
                                            .bg(T::well())
                                            .border_1()
                                            .border_color(T::accent())
                                            .font_family("Consolas")
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::accent())
                                            .child(format!("{:.0} cm", fov_cfg.eye_distance_cm)),
                                    )
                                    .child(pill_btn("fov-d-p1", "+1", false).on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write(); s.fov.eye_distance_cm = (s.fov.eye_distance_cm + 1.0).min(160.0); s.save(); cx.notify();
                                    })))
                                    .child(pill_btn("fov-d-p5", "+5", false).on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write(); s.fov.eye_distance_cm = (s.fov.eye_distance_cm + 5.0).min(160.0); s.save(); cx.notify();
                                    }))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            // Diagonal Size
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(T::text_sec()).child("Size:"))
                                    .child(pill_btn("fov-sz-dn", "−", false).on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write(); s.fov.diagonal_inches = (s.fov.diagonal_inches - 1.0).max(20.0); s.save(); cx.notify();
                                    })))
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child(format!("{:.0}\"", fov_cfg.diagonal_inches)),
                                    )
                                    .child(pill_btn("fov-sz-up", "+", false).on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write(); s.fov.diagonal_inches = (s.fov.diagonal_inches + 1.0).min(77.0); s.save(); cx.notify();
                                    })))
                                    .child(diag_pills),
                            )
                            // Resolution / Aspect
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(T::text_sec()).child("Aspect:"))
                                    .child(res_pills),
                            )
                            // Bezel (for Triples)
                            .when(fov_cfg.screen_count >= 3, |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .child(div().text_size(px(10.5)).text_color(T::text_sec()).child("Bezel:"))
                                        .child(pill_btn("fov-bz-dn", "−", false).on_click(cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write(); s.fov.bezel_mm = (s.fov.bezel_mm - 2.0).max(0.0); s.save(); cx.notify();
                                        })))
                                        .child(div().font_family("Consolas").text_size(px(10.5)).text_color(T::text()).child(format!("{:.0}mm", fov_cfg.bezel_mm)))
                                        .child(pill_btn("fov-bz-up", "+", false).on_click(cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write(); s.fov.bezel_mm = (s.fov.bezel_mm + 2.0).min(30.0); s.save(); cx.notify();
                                        }))),
                                )
                            }),
                    ),
            )
            // Side-by-Side Live Vector Diagrams (Top-Down hFOV + Side-View vFOV)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(10.0))
                    // Left: Top-Down Cockpit Geometry
                    .child(
                        div()
                            .flex_1()
                            .p(px(12.0))
                            .rounded(px(9.0))
                            .bg(T::well())
                            .border_1()
                            .border_color(T::border())
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child("TOP-DOWN COCKPIT VIEW · HORIZONTAL FOV"),
                                    )
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::accent())
                                            .child(format!("{:.1}° hFOV", fov.total_hfov_deg)),
                                    ),
                            )
                            .child(render_topdown_fov_canvas(&fov_cfg, &fov))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .text_color(T::text_sec())
                                    .child(format!("Panel Width: {:.1} cm", fov.screen_chord_width_cm))
                                    .child(if fov_cfg.curvature_r_mm > 0 {
                                        format!("Curve Depth: {:.1} cm (+{:.1}°)", fov.curve_depth_cm, fov.curve_gain_deg)
                                    } else {
                                        "Curve Depth: Flat (0 cm)".into()
                                    })
                                    .child(if fov_cfg.screen_count >= 3 {
                                        format!("Side Angle: {:.1}° · Span {:.0} cm", fov.triple_side_angle_deg, fov.total_rig_width_cm)
                                    } else {
                                        format!("Eye → Edge: {:.1} cm", fov.effective_edge_distance_cm)
                                    }),
                            ),
                    )
                    // Right: Side-View Vertical FOV
                    .child(
                        div()
                            .w(px(410.0))
                            .p(px(12.0))
                            .rounded(px(9.0))
                            .bg(T::well())
                            .border_1()
                            .border_color(T::border())
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child("SIDE VIEW · VERTICAL FOV"),
                                    )
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::ok())
                                            .child(format!("{:.1}° vFOV", fov.vfov_deg)),
                                    ),
                            )
                            .child(render_sideview_fov_canvas(&fov_cfg, &fov))
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .text_color(T::text_sec())
                                    .child(format!("Screen Height: {:.1} cm", fov.screen_height_cm))
                                    .child(format!("Eye Dist: {:.0} cm", fov_cfg.eye_distance_cm)),
                            ),
                    ),
            )
            // Plain-English Explanatory Guide
            .child(
                div()
                    .px(px(11.0))
                    .py(px(8.0))
                    .rounded(px(7.0))
                    .bg(T::accent_bg())
                    .border_1()
                    .border_color(T::accent_border())
                    .text_size(px(11.0))
                    .text_color(T::text())
                    .child(explanation_text),
            )
            // 6-Sim Ready-to-Enter Values
            .child(sim_fov_row),
    );

    // ===================== LEFT: SAVED DISPLAY & SURROUND PROFILES (FULL RESTORE SPECS) =====================
    let total_profiles = report.saved_profiles.len();
    let mut profiles_col = div().flex().flex_col().gap(px(10.0));
    for (idx, p) in report.saved_profiles.iter().enumerate() {
        let p_apply = p.clone();
        let p_name = p.name.clone();
        let p_upd = p.name.clone();
        let p_del = p.name.clone();
        let is_active = report.active_profile_name.as_deref() == Some(p.name.as_str());

        // Per-display specs stored inside this saved profile so the user knows EXACTLY what Apply restores
        let mut stored_rows = div().flex().flex_col().gap(px(4.0));
        for (d_idx, exp) in p.expected_displays.iter().enumerate() {
            let conn = if exp.connector.is_empty() {
                String::new()
            } else {
                format!(" · {}", exp.connector)
            };
            stored_rows = stored_rows.child(
                div()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(5.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .text_size(px(10.5))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child(format!(
                                                "D{} · {}{}",
                                                d_idx + 1,
                                                short_dev(&exp.device_name),
                                                if exp.is_primary { " ★" } else { "" }
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_color(T::text_sec())
                                            .child(format!("{}{conn}", exp.friendly_name)),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(T::muted())
                                    .child(format!(
                                        "Adapter: {} · Pos ({}, {}) · {}-bit · {}°",
                                        exp.adapter_name,
                                        exp.x,
                                        exp.y,
                                        exp.bits_per_pel,
                                        exp.orientation_deg
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(4.0))
                            .bg(T::surface())
                            .border_1()
                            .border_color(T::border())
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::cyan())
                            .flex_shrink_0()
                            .child(format!("{}×{} @ {} Hz", exp.width, exp.height, exp.refresh_hz)),
                    ),
            );
        }

        profiles_col = profiles_col.child(
            div()
                .p(px(10.0))
                .rounded(px(7.0))
                .bg(if is_active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if is_active { T::accent() } else { T::border() })
                .flex()
                .flex_col()
                .gap(px(8.0))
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
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(T::text())
                                                .child(p.name.clone()),
                                        )
                                        .when(is_active, |d| {
                                            d.child(
                                                div()
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(4.0))
                                                    .bg(T::ok_bg())
                                                    .text_size(px(9.5))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(T::ok())
                                                    .child("★ COMPLIANT BASELINE"),
                                            )
                                        })
                                        .child(
                                            div()
                                                .px(px(6.0))
                                                .py(px(1.5))
                                                .rounded(px(4.0))
                                                .bg(T::surface())
                                                .text_size(px(9.5))
                                                .text_color(if p.expect_surround { T::accent() } else { T::text_sec() })
                                                .child(if p.expect_surround {
                                                    "NVIDIA SURROUND"
                                                } else {
                                                    "STANDARD / EXTENDED"
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(T::text_sec())
                                        .child(format!(
                                            "{} monitor(s) stored · Saved {}",
                                            p.expected_displays.len(),
                                            p.saved_at
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .flex_shrink_0()
                                .when(!is_active, |d| {
                                    d.child(
                                        pill_btn(
                                            SharedString::from(format!("disp-sel-{idx}")),
                                            "★ Set Baseline",
                                            false,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            {
                                                let mut s = this.backend.settings.write();
                                                s.active_display_profile = Some(p_name.clone());
                                                s.save();
                                            }
                                            this.backend.set_toast(format!("Set '{p_name}' as compliant display baseline"));
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        })),
                                    )
                                })
                                .child(
                                    pill_btn(
                                        SharedString::from(format!("disp-upd-{idx}")),
                                        "↻ Update",
                                        false,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match nvidia_surround::save_current_as_profile(&p_upd) {
                                            Ok(prof) => this.backend.set_toast(format!(
                                                "Updated '{}' with current live displays",
                                                prof.name
                                            )),
                                            Err(e) => this.backend.set_toast(e),
                                        }
                                        this.backend.force_refresh_slow();
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    pill_btn(
                                        SharedString::from(format!("disp-apply-{idx}")),
                                        "▶ Restore",
                                        true,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match nvidia_surround::apply_display_profile(&p_apply) {
                                            Ok(m) => this.backend.set_toast(m),
                                            Err(e) => this.backend.set_toast(e),
                                        }
                                        this.backend.force_refresh_slow();
                                        cx.notify();
                                    })),
                                )
                                .when(total_profiles > 1, |d| {
                                    d.child(
                                        pill_btn(SharedString::from(format!("disp-del-{idx}")), "✕", false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                match nvidia_surround::delete_display_profile(&p_del) {
                                                    Ok(m) => this.backend.set_toast(m),
                                                    Err(e) => this.backend.set_toast(e),
                                                }
                                                this.backend.force_refresh_slow();
                                                cx.notify();
                                            })),
                                    )
                                }),
                        ),
                )
                .child(stored_rows),
        );
    }

    // ===================== RIGHT: EXPECTED BASELINE vs LIVE COMPLIANCE MATRIX =====================
    let mut matrix_col = div().flex().flex_col().gap(px(6.0));

    if let Some(ref prof) = active_profile {
        let p_acc_name = prof.name.clone();
        let p_apply_ref = prof.clone();
        matrix_col = matrix_col.child(
            div()
                .px(px(9.0))
                .py(px(7.0))
                .rounded(px(6.0))
                .bg(if report.compliant { T::ok_bg() } else { T::warn_bg() })
                .border_1()
                .border_color(if report.compliant { T::ok() } else { T::warn() })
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
                                .text_color(if report.compliant { T::ok() } else { T::warn() })
                                .child(if report.compliant {
                                    format!("✓ Compliant with '{}'", prof.name)
                                } else {
                                    format!("▲ {} drift(s) vs '{}'", report.issues.len(), prof.name)
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(T::text_sec())
                                .child(format!(
                                    "Baseline saved {} · {} check(s) evaluated",
                                    prof.saved_at,
                                    report.checks.len()
                                )),
                        ),
                )
                .when(!report.compliant, |d| {
                    d.child(
                        div()
                            .flex()
                            .gap(px(5.0))
                            .child(
                                pill_btn("disp-accept-live", "✓ Accept Live as Baseline", false).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        match nvidia_surround::save_current_as_profile(&p_acc_name) {
                                            Ok(p) => this.backend.set_toast(format!(
                                                "Accepted live display config as '{}' baseline ✓",
                                                p.name
                                            )),
                                            Err(e) => this.backend.set_toast(e),
                                        }
                                        this.backend.force_refresh_slow();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn("disp-restore-comp", "↺ Restore Baseline", true).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        match nvidia_surround::apply_display_profile(&p_apply_ref) {
                                            Ok(m) => this.backend.set_toast(m),
                                            Err(e) => this.backend.set_toast(e),
                                        }
                                        this.backend.force_refresh_slow();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                }),
        );
    }

    // Structured table header
    matrix_col = matrix_col.child(
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(4.0))
            .bg(T::surface())
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(9.5))
            .font_weight(FontWeight::BOLD)
            .text_color(T::muted())
            .child(div().flex_1().child("VALIDATION CHECK"))
            .child(div().w(px(155.0)).child("EXPECTED (BASELINE)"))
            .child(div().w(px(155.0)).child("LIVE DETECTED"))
            .child(div().w(px(58.0)).child("STATUS")),
    );

    for chk in &report.checks {
        matrix_col = matrix_col.child(
            div()
                .px(px(8.0))
                .py(px(5.0))
                .rounded(px(5.0))
                .bg(T::well())
                .border_1()
                .border_color(if chk.passed { T::border() } else { T::warn() })
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(10.5))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(T::text())
                        .child(chk.label.clone()),
                )
                .child(
                    div()
                        .w(px(155.0))
                        .text_color(T::text_sec())
                        .child(chk.expected.clone()),
                )
                .child(
                    div()
                        .w(px(155.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if chk.passed { T::ok() } else { T::warn() })
                        .child(chk.actual.clone()),
                )
                .child(
                    div()
                        .w(px(58.0))
                        .child(status_pill(chk.passed, "OK", "DRIFT")),
                ),
        );
    }

    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(modular_card(
            format!(
                "Monitor Setup — {} ({})",
                report.gpu_name,
                if report.surround_active {
                    "NVIDIA Surround Active"
                } else if report.nvapi_present {
                    "NVIDIA Surround Supported"
                } else {
                    "Standard Display Config"
                }
            ),
            shell.edit_layout,
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(status_pill(report.compliant, "COMPLIANT", "DRIFT"))
                .child(
                    pill_btn("disp-save-surround", "Save as Surround Profile", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            match nvidia_surround::save_current_as_profile("Triple Surround") {
                                Ok(p) => this.backend.set_toast(format!("Saved '{}' profile", p.name)),
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    pill_btn("disp-save-desktop", "Save as Monitor Profile", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            match nvidia_surround::save_current_as_profile("Monitor Profile") {
                                Ok(p) => this.backend.set_toast(format!("Saved '{}' profile", p.name)),
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        }),
                    ),
                ),
            div()
                .p(px(14.0))
                .rounded(px(8.0))
                .bg(T::well())
                .border_1()
                .border_color(T::border())
                .child(topology_row),
        ))
        .child(fov_card)
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(modular_card(
                    format!("Saved Monitor & Surround Profiles ({total_profiles})"),
                    shell.edit_layout,
                    div()
                        .text_size(px(10.5))
                        .text_color(T::muted())
                        .child("Exact Restore Specs"),
                    profiles_col,
                )))
                .child(div().flex_1().child(modular_card(
                    "Compliance Validation (Expected Baseline vs Live)",
                    shell.edit_layout,
                    status_pill(report.compliant, "PASS", "FAIL"),
                    matrix_col,
                ))),
        )
}

/// Top-down optical cockpit diagram painted natively with GPUI `canvas()` + `PathBuilder`.
/// Shows driver eye point, shaded horizontal FOV cone, exact curved arc (800R/1000R/1500R/1800R)
/// or angled triple screens, and perpendicular viewing distance axis.
fn render_topdown_fov_canvas(cfg: &FovRigConfig, calc: &FovCalculation) -> impl IntoElement {
    let screens = cfg.screen_count;
    let curve_r_cm = if cfg.curvature_r_mm >= 400 {
        cfg.curvature_r_mm as f32 / 10.0
    } else {
        0.0
    };
    let eye_cm = cfg.eye_distance_cm.clamp(30.0, 180.0);
    let chord_cm = calc.screen_chord_width_cm;
    let arc_cm = calc.screen_arc_width_cm;
    let depth_cm = calc.curve_depth_cm;
    let side_ang_rad = calc.triple_side_angle_deg.to_radians();

    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();

            // Map physical cm coordinates (x = left/right from center, y = forward from eyes) into canvas pixels
            let span_x_cm = if screens >= 3 {
                (chord_cm * 2.55).max(160.0)
            } else {
                (chord_cm * 1.45).max(100.0)
            };
            let span_y_cm = (eye_cm + 22.0).max(85.0);
            let scale = ((w - 40.0) / span_x_cm).min((h - 36.0) / span_y_cm);

            let eye_px = point(px(ox + w * 0.5), px(oy + h - 18.0));
            let to_px = |x_cm: f32, y_cm: f32| -> Point<Pixels> {
                point(
                    px(ox + w * 0.5 + x_cm * scale),
                    px(oy + h - 18.0 - y_cm * scale),
                )
            };

            // Build center screen curve points (from left edge to right edge)
            let mut screen_pts: Vec<Point<Pixels>> = Vec::new();
            let mut left_edge = to_px(-chord_cm * 0.5, eye_cm - depth_cm);
            let mut right_edge = to_px(chord_cm * 0.5, eye_cm - depth_cm);

            if screens >= 3 {
                // Left angled screen -> Center screen -> Right angled screen
                let half_c = chord_cm * 0.5;
                let lx_outer = -half_c - chord_cm * side_ang_rad.cos();
                let ly_outer = (eye_cm - depth_cm) - chord_cm * side_ang_rad.sin();
                let rx_outer = half_c + chord_cm * side_ang_rad.cos();
                let ry_outer = (eye_cm - depth_cm) - chord_cm * side_ang_rad.sin();

                left_edge = to_px(lx_outer, ly_outer);
                right_edge = to_px(rx_outer, ry_outer);

                screen_pts.push(left_edge);
                screen_pts.push(to_px(-half_c, eye_cm - depth_cm));
                if curve_r_cm > 0.0 {
                    let steps = 12;
                    let half_th = (arc_cm / (2.0 * curve_r_cm)).min(1.4);
                    for i in 1..steps {
                        let t = -half_th + (2.0 * half_th) * (i as f32 / steps as f32);
                        let sx = curve_r_cm * t.sin();
                        let sy = eye_cm - curve_r_cm * (1.0 - t.cos());
                        screen_pts.push(to_px(sx, sy));
                    }
                }
                screen_pts.push(to_px(half_c, eye_cm - depth_cm));
                screen_pts.push(right_edge);
            } else if curve_r_cm > 0.0 {
                let steps = 28;
                let half_th = (arc_cm / (2.0 * curve_r_cm)).min(1.45);
                for i in 0..=steps {
                    let t = -half_th + (2.0 * half_th) * (i as f32 / steps as f32);
                    let sx = curve_r_cm * t.sin();
                    let sy = eye_cm - curve_r_cm * (1.0 - t.cos());
                    screen_pts.push(to_px(sx, sy));
                }
                if let (Some(&l), Some(&r)) = (screen_pts.first(), screen_pts.last()) {
                    left_edge = l;
                    right_edge = r;
                }
            } else {
                screen_pts.push(left_edge);
                screen_pts.push(right_edge);
            }

            // 1. Shaded Horizontal FOV Sightline Cone
            {
                let mut pb = PathBuilder::fill();
                pb.move_to(eye_px);
                for &pt in &screen_pts {
                    pb.line_to(pt);
                }
                pb.line_to(eye_px);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::accent_bg());
                }
            }

            // 2. Outer Sightline Rays (Eyes -> Left/Right Screen Edges)
            for edge in [left_edge, right_edge] {
                let mut pb = PathBuilder::stroke(px(1.5));
                pb.move_to(eye_px);
                pb.line_to(edge);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::accent_border());
                }
            }

            // 3. Center Viewing Distance Reference Axis (Eyes -> Screen Center)
            {
                let center_pt = to_px(0.0, eye_cm);
                let mut pb = PathBuilder::stroke(px(1.2));
                pb.move_to(eye_px);
                pb.line_to(center_pt);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::border_strong());
                }
            }

            // 4. Flat reference chord line when curved (visually demonstrates curve wrap-around!)
            if curve_r_cm > 0.0 && screens == 1 {
                let mut pb = PathBuilder::stroke(px(1.0));
                pb.move_to(to_px(-arc_cm * 0.5, eye_cm));
                pb.line_to(to_px(arc_cm * 0.5, eye_cm));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::muted());
                }
            }

            // 5. Screen Panel Arc / Triple Monitor Bezel Stroke
            if screen_pts.len() >= 2 {
                let mut pb = PathBuilder::stroke(px(5.0));
                pb.move_to(screen_pts[0]);
                for &pt in &screen_pts[1..] {
                    pb.line_to(pt);
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::accent());
                }
            }

            // 6. Driver Head / Eyes Marker
            {
                let mut pb = PathBuilder::stroke(px(4.5));
                let r = 7.0f32;
                let segs = 20;
                let ex: f32 = eye_px.x.into();
                let ey: f32 = eye_px.y.into();
                for i in 0..=segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let pt = point(px(ex + a.cos() * r), px(ey + a.sin() * r));
                    if i == 0 {
                        pb.move_to(pt);
                    } else {
                        pb.line_to(pt);
                    }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::ok());
                }
            }
        },
    )
    .w_full()
    .h(px(164.0))
}

/// Side-view optical diagram painted natively with GPUI `canvas()` + `PathBuilder`.
/// Illustrates eye-level sightlines to top & bottom of screen (Vertical FOV).
fn render_sideview_fov_canvas(cfg: &FovRigConfig, calc: &FovCalculation) -> impl IntoElement {
    let eye_cm = cfg.eye_distance_cm.clamp(30.0, 180.0);
    let scr_h_cm = calc.screen_height_cm;

    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            let ox: f32 = bounds.origin.x.into();
            let oy: f32 = bounds.origin.y.into();

            let pad_x = 34.0;
            let eye_pt = point(px(ox + pad_x), px(oy + h * 0.52));
            let scale_x = (w - pad_x * 2.0) / (eye_cm.max(50.0));
            let scale_y = (h - 38.0) / (scr_h_cm * 1.45).max(40.0);
            let scale = scale_x.min(scale_y);

            let dist_px = (eye_cm * scale).clamp(90.0, w - pad_x * 2.2);
            let half_h_px = (scr_h_cm * 0.5 * scale).clamp(24.0, h * 0.40);
            let scr_x = ox + pad_x + dist_px;
            let mid_y = oy + h * 0.52;
            let top_pt = point(px(scr_x), px(mid_y - half_h_px));
            let bot_pt = point(px(scr_x), px(mid_y + half_h_px));
            let mid_pt = point(px(scr_x), px(mid_y));

            // 1. Shaded Vertical FOV Cone
            {
                let mut pb = PathBuilder::fill();
                pb.move_to(eye_pt);
                pb.line_to(top_pt);
                pb.line_to(bot_pt);
                pb.line_to(eye_pt);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::ok_bg());
                }
            }

            // 2. Top & Bottom Sightlines
            for target in [top_pt, bot_pt] {
                let mut pb = PathBuilder::stroke(px(1.5));
                pb.move_to(eye_pt);
                pb.line_to(target);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::ok());
                }
            }

            // 3. Horizontal Eye-Level Centerline
            {
                let mut pb = PathBuilder::stroke(px(1.1));
                pb.move_to(eye_pt);
                pb.line_to(mid_pt);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::border_strong());
                }
            }

            // 4. Vertical Screen Cross-Section Bar
            {
                let mut pb = PathBuilder::stroke(px(5.5));
                pb.move_to(top_pt);
                pb.line_to(bot_pt);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::accent());
                }
            }

            // 5. Driver Eye Marker
            {
                let mut pb = PathBuilder::stroke(px(4.5));
                let r = 6.5f32;
                let segs = 20;
                let ex: f32 = eye_pt.x.into();
                let ey: f32 = eye_pt.y.into();
                for i in 0..=segs {
                    let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                    let pt = point(px(ex + a.cos() * r), px(ey + a.sin() * r));
                    if i == 0 {
                        pb.move_to(pt);
                    } else {
                        pb.line_to(pt);
                    }
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, T::ok());
                }
            }
        },
    )
    .w_full()
    .h(px(164.0))
}

//! Motorsport GPUI Canvas Telemetry Widgets for the 6 Approved Mockup Overview Layouts:
//! - Circular DD2 Peak Torque Arc Gauge (Mockups #8, #13, #14)
//! - Circular Steering-Angle Wheel Dial with Live Needle (Mockups #8, #15)
//! - Live 7.1 Surround Speaker Radar Ring (Mockup #13 Red Bull Wall)
//! - Live Scrolling Oscilloscope / Telemetry Waveform Traces (Mockups #6, #11, #14, #15)
//! - Horizontal & Vertical Segmented Sonar Audio Meters (Mockups #6, #8)

use crate::backend::audio_meter::amp_to_frac;
use crate::state::TelemetrySample;
use crate::theme::PitwallTheme as T;
use gpui_kit::*;
use std::collections::VecDeque;

/// Circular motorsport arc gauge for Fanatec DD2 torque / FFB % (Mockups #8, #13, #14).
pub fn render_torque_arc_gauge(
    max_nm: f32,
    ff_pct: u8,
    childsafe_on: bool,
    size_px: f32,
    accent: Rgba,
) -> Div {
    let eff_nm = (max_nm.max(5.0) * (ff_pct as f32 / 100.0)).max(0.0);
    let frac = (ff_pct as f32 / 100.0).clamp(0.0, 1.0);
    let track_col = T::border_strong();
    let fill_col = if childsafe_on { T::warn() } else { accent };
    let val_str = format!("{eff_nm:.1} Nm");
    let sub_str = if childsafe_on {
        format!("SAFE {ff_pct}%")
    } else {
        format!("FF {ff_pct}% / {:.0}", max_nm.max(5.0))
    };

    div()
        .w(px(size_px))
        .h(px(size_px))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .child(
            canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
                    let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
                    let r = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.42;
                    let start_deg = 135.0f32;
                    let sweep_deg = 270.0f32;

                    // Background arc track
                    let mut bg_path = PathBuilder::stroke(px(7.0));
                    for i in 0..=42 {
                        let a = (start_deg + sweep_deg * (i as f32 / 42.0)).to_radians();
                        let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                        if i == 0 {
                            bg_path.move_to(pt);
                        } else {
                            bg_path.line_to(pt);
                        }
                    }
                    if let Ok(p) = bg_path.build() {
                        window.paint_path(p, track_col);
                    }

                    // Active torque fill arc
                    let steps = ((42.0 * frac).round() as usize).max(2);
                    let mut fg_path = PathBuilder::stroke(px(7.0));
                    for i in 0..=steps {
                        let t = (i as f32 / steps as f32) * frac;
                        let a = (start_deg + sweep_deg * t).to_radians();
                        let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                        if i == 0 {
                            fg_path.move_to(pt);
                        } else {
                            fg_path.line_to(pt);
                        }
                    }
                    if let Ok(p) = fg_path.build() {
                        window.paint_path(p, fill_col);
                    }

                    // Crisp outer tick marks
                    for tick in 0..=8 {
                        let a = (start_deg + sweep_deg * (tick as f32 / 8.0)).to_radians();
                        let mut tp = PathBuilder::stroke(px(1.2));
                        tp.move_to(point(px(cx + (r - 8.0) * a.cos()), px(cy + (r - 8.0) * a.sin())));
                        tp.line_to(point(px(cx + (r - 4.0) * a.cos()), px(cy + (r - 4.0) * a.sin())));
                        if let Ok(p) = tp.build() {
                            window.paint_path(p, track_col);
                        }
                    }
                },
            )
            .size_full()
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .font_family(T::mono_font())
                        .text_size(px((size_px * 0.165).clamp(11.0, 18.0)))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text())
                        .child(val_str),
                )
                .child(
                    div()
                        .font_family(T::mono_font())
                        .text_size(px((size_px * 0.095).clamp(8.5, 10.5)))
                        .text_color(if childsafe_on { T::warn() } else { T::text_sec() })
                        .child(sub_str),
                ),
        )
}

/// Circular live steering-wheel angle dial with rotating pointer (Mockups #8, #15).
pub fn render_steering_dial(steer_deg: f32, size_px: f32, accent: Rgba) -> Div {
    let ring_col = T::border_strong();
    let deg_str = format!("{steer_deg:+.1}°");
    div()
        .w(px(size_px))
        .h(px(size_px))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .child(
            canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
                    let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
                    let r = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.43;

                    // Outer compass ring
                    let mut ring = PathBuilder::stroke(px(2.0));
                    for i in 0..=48 {
                        let a = (i as f32 / 48.0) * std::f32::consts::TAU;
                        let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                        if i == 0 {
                            ring.move_to(pt);
                        } else {
                            ring.line_to(pt);
                        }
                    }
                    if let Ok(p) = ring.build() {
                        window.paint_path(p, ring_col);
                    }

                    // 12 clock ticks
                    for t in 0..12 {
                        let a = (t as f32 * 30.0 - 90.0).to_radians();
                        let inner = if t % 3 == 0 { r - 7.0 } else { r - 4.0 };
                        let mut tp = PathBuilder::stroke(px(if t % 3 == 0 { 1.6 } else { 1.0 }));
                        tp.move_to(point(px(cx + inner * a.cos()), px(cy + inner * a.sin())));
                        tp.line_to(point(px(cx + r * a.cos()), px(cy + r * a.sin())));
                        if let Ok(p) = tp.build() {
                            window.paint_path(p, ring_col);
                        }
                    }

                    // Active steering sweep arc from top-dead-center (-90 deg)
                    let clamped_deg = steer_deg.clamp(-180.0, 180.0);
                    let sweep_steps = 20;
                    let mut sweep = PathBuilder::stroke(px(4.0));
                    for i in 0..=sweep_steps {
                        let a = (-90.0 + clamped_deg * (i as f32 / sweep_steps as f32)).to_radians();
                        let pt = point(px(cx + (r - 1.5) * a.cos()), px(cy + (r - 1.5) * a.sin()));
                        if i == 0 {
                            sweep.move_to(pt);
                        } else {
                            sweep.line_to(pt);
                        }
                    }
                    if let Ok(p) = sweep.build() {
                        window.paint_path(p, accent);
                    }

                    // Top pointer marker along wheel rim
                    let needle_a = (-90.0 + clamped_deg).to_radians();
                    let mut nd = PathBuilder::stroke(px(2.5));
                    nd.move_to(point(
                        px(cx + (r * 0.56) * needle_a.cos()),
                        px(cy + (r * 0.56) * needle_a.sin()),
                    ));
                    nd.line_to(point(
                        px(cx + (r + 1.0) * needle_a.cos()),
                        px(cy + (r + 1.0) * needle_a.sin()),
                    ));
                    if let Ok(p) = nd.build() {
                        window.paint_path(p, accent);
                    }
                },
            )
            .size_full()
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .font_family(T::mono_font())
                .text_size(px((size_px * 0.16).clamp(10.0, 14.0)))
                .font_weight(FontWeight::BOLD)
                .text_color(accent)
                .child(deg_str),
        )
}

/// Live 7.1 Surround Speaker Radar Ring (signature centerpiece of Mockup #13 Red Bull Wall!).
pub fn render_surround_radar_71(peaks: &[f32], size_px: f32, accent: Rgba) -> Div {
    let peaks_vec: Vec<f32> = (0..8)
        .map(|i| amp_to_frac(peaks.get(i).copied().unwrap_or(0.0)))
        .collect();
    let grid_col = T::border_strong();
    let ok_col = T::ok();
    let warn_col = T::warn();
    let well_col = T::well();

    div()
        .w(px(size_px))
        .h(px(size_px))
        .relative()
        .child(
            canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
                    let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
                    let r_max = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.42;

                    // 3 concentric radar rings
                    for ring_f in [0.34f32, 0.67, 1.0] {
                        let rr = r_max * ring_f;
                        let mut p = PathBuilder::stroke(px(1.0));
                        for i in 0..=40 {
                            let a = (i as f32 / 40.0) * std::f32::consts::TAU;
                            let pt = point(px(cx + rr * a.cos()), px(cy + rr * a.sin()));
                            if i == 0 {
                                p.move_to(pt);
                            } else {
                                p.line_to(pt);
                            }
                        }
                        if let Ok(built) = p.build() {
                            window.paint_path(built, grid_col);
                        }
                    }

                    // Crosshair axes
                    for ang in [0.0f32, 45.0, 90.0, 135.0] {
                        let rad = ang.to_radians();
                        let mut p = PathBuilder::stroke(px(1.0));
                        p.move_to(point(px(cx - r_max * rad.cos()), px(cy - r_max * rad.sin())));
                        p.line_to(point(px(cx + r_max * rad.cos()), px(cy + r_max * rad.sin())));
                        if let Ok(built) = p.build() {
                            window.paint_path(built, grid_col);
                        }
                    }

                    // 8 surround speaker positions around driver:
                    // 0=FL(-130°), 1=FR(-50°), 2=C(-90°), 3=LFE(-110° inner), 4=RL(135°), 5=RR(45°), 6=SL(180°), 7=SR(0°)
                    let angles_deg: [(f32, f32); 8] = [
                        (-130.0, 0.96), // FL
                        (-50.0, 0.96),  // FR
                        (-90.0, 1.00),  // C
                        (-90.0, 0.45),  // LFE sub
                        (135.0, 0.96),  // RL
                        (45.0, 0.96),   // RR
                        (180.0, 0.96),  // SL
                        (0.0, 0.96),    // SR
                    ];

                    // Paint active surround energy rays + glowing speaker nodes
                    for (idx, &(deg, dist)) in angles_deg.iter().enumerate() {
                        let lvl = peaks_vec.get(idx).copied().unwrap_or(0.0);
                        let a = deg.to_radians();
                        let sx = cx + r_max * dist * a.cos();
                        let sy = cy + r_max * dist * a.sin();

                        if lvl > 0.04 {
                            let mut ray = PathBuilder::stroke(px(2.5 + lvl * 3.5));
                            ray.move_to(point(px(cx), px(cy)));
                            ray.line_to(point(
                                px(cx + r_max * dist * (0.25 + 0.75 * lvl) * a.cos()),
                                px(cy + r_max * dist * (0.25 + 0.75 * lvl) * a.sin()),
                            ));
                            if let Ok(built) = ray.build() {
                                window.paint_path(built, if lvl > 0.75 { warn_col } else { ok_col });
                            }
                        }

                        // Speaker diamond node
                        let nr = if lvl > 0.05 { 6.5 } else { 5.0 };
                        let mut node = PathBuilder::fill();
                        node.move_to(point(px(sx), px(sy - nr)));
                        node.line_to(point(px(sx + nr), px(sy)));
                        node.line_to(point(px(sx), px(sy + nr)));
                        node.line_to(point(px(sx - nr), px(sy)));
                        node.close();
                        if let Ok(built) = node.build() {
                            let col = if lvl > 0.7 {
                                warn_col
                            } else if lvl > 0.05 {
                                accent
                            } else {
                                well_col
                            };
                            window.paint_path(built, col);
                        }
                        let mut node_bd = PathBuilder::stroke(px(1.3));
                        node_bd.move_to(point(px(sx), px(sy - nr)));
                        node_bd.line_to(point(px(sx + nr), px(sy)));
                        node_bd.line_to(point(px(sx), px(sy + nr)));
                        node_bd.line_to(point(px(sx - nr), px(sy)));
                        node_bd.close();
                        if let Ok(built) = node_bd.build() {
                            window.paint_path(built, if lvl > 0.05 { accent } else { grid_col });
                        }
                    }
                },
            )
            .size_full(),
        )
}

/// Live scrolling multi-trace oscilloscope waveform canvas (Mockups #6, #11, #14, #15).
pub fn render_live_telemetry_waveform(
    history: &VecDeque<TelemetrySample>,
    height_px: f32,
    separate_lanes: bool,
) -> Div {
    let samples: Vec<TelemetrySample> = history.iter().copied().collect();
    let grid_col = T::border();
    let c_thr = T::ok();
    let c_brk = T::err();
    let c_str = T::cyan();
    let c_ffb = T::accent();

    div()
        .w_full()
        .h(px(height_px))
        .rounded(px(T::badge_radius().max(3.0)))
        .bg(T::well())
        .border_1()
        .border_color(T::border())
        .overflow_hidden()
        .child(
            canvas(
                move |_, _, _| {},
                move |bounds, _, window, _| {
                    let ox = f32::from(bounds.origin.x) + 4.0;
                    let oy = f32::from(bounds.origin.y) + 4.0;
                    let w = (f32::from(bounds.size.width) - 8.0).max(16.0);
                    let h = (f32::from(bounds.size.height) - 8.0).max(16.0);

                    // Subtle telemetry gridlines (horizontal + vertical)
                    for i in 1..4 {
                        let y = oy + h * (i as f32 / 4.0);
                        let mut gp = PathBuilder::stroke(px(1.0));
                        gp.move_to(point(px(ox), px(y)));
                        gp.line_to(point(px(ox + w), px(y)));
                        if let Ok(b) = gp.build() {
                            window.paint_path(b, grid_col);
                        }
                    }
                    for i in 1..8 {
                        let x = ox + w * (i as f32 / 8.0);
                        let mut gp = PathBuilder::stroke(px(1.0));
                        gp.move_to(point(px(x), px(oy)));
                        gp.line_to(point(px(x), px(oy + h)));
                        if let Ok(b) = gp.build() {
                            window.paint_path(b, grid_col);
                        }
                    }

                    let n = samples.len();
                    if n < 2 {
                        // Flat idle baseline across center
                        let mut p = PathBuilder::stroke(px(1.6));
                        p.move_to(point(px(ox), px(oy + h * 0.5)));
                        p.line_to(point(px(ox + w), px(oy + h * 0.5)));
                        if let Ok(b) = p.build() {
                            window.paint_path(b, c_str);
                        }
                        return;
                    }

                    let paint_trace = |vals: Vec<f32>, y_top: f32, lane_h: f32, col: Rgba, width: f32, win: &mut Window| {
                        let mut path = PathBuilder::stroke(px(width));
                        let denom = (vals.len().saturating_sub(1)).max(1) as f32;
                        for (i, v) in vals.into_iter().enumerate() {
                            let x = ox + w * (i as f32 / denom);
                            let y = y_top + lane_h * (1.0 - v.clamp(0.0, 1.0));
                            let pt = point(px(x), px(y));
                            if i == 0 {
                                path.move_to(pt);
                            } else {
                                path.line_to(pt);
                            }
                        }
                        if let Ok(b) = path.build() {
                            win.paint_path(b, col);
                        }
                    };

                    if separate_lanes {
                        let lh = h / 3.0;
                        paint_trace(
                            samples.iter().map(|s| s.ffb_load).collect(),
                            oy + 2.0,
                            lh - 4.0,
                            c_ffb,
                            1.8,
                            window,
                        );
                        paint_trace(
                            samples.iter().map(|s| 0.5 + 0.48 * s.steer_norm).collect(),
                            oy + lh + 2.0,
                            lh - 4.0,
                            c_str,
                            1.8,
                            window,
                        );
                        paint_trace(
                            samples.iter().map(|s| s.throttle).collect(),
                            oy + lh * 2.0 + 2.0,
                            lh - 4.0,
                            c_thr,
                            1.8,
                            window,
                        );
                        paint_trace(
                            samples.iter().map(|s| s.brake).collect(),
                            oy + lh * 2.0 + 2.0,
                            lh - 4.0,
                            c_brk,
                            1.6,
                            window,
                        );
                    } else {
                        paint_trace(
                            samples.iter().map(|s| 0.5 + 0.46 * s.steer_norm).collect(),
                            oy + 2.0,
                            h - 4.0,
                            c_str,
                            1.8,
                            window,
                        );
                        paint_trace(
                            samples.iter().map(|s| s.throttle).collect(),
                            oy + 2.0,
                            h - 4.0,
                            c_thr,
                            1.8,
                            window,
                        );
                        paint_trace(
                            samples.iter().map(|s| s.brake).collect(),
                            oy + 2.0,
                            h - 4.0,
                            c_brk,
                            1.8,
                            window,
                        );
                    }
                },
            )
            .size_full(),
        )
}

/// Horizontal segmented Sonar channel level bars (signature of Mockup #6 FIA Telemetry Canvas!).
pub fn render_horizontal_sonar_bars(
    channels: &[(String, f32, String, bool)],
) -> Div {
    let mut list = div().flex().flex_col().gap(px(6.0)).w_full();
    let segs = 22usize;
    for (label, frac, right_txt, ok) in channels {
        let lit = ((*frac).clamp(0.0, 1.0) * segs as f32).round() as usize;
        let mut bar = div().flex_1().flex().flex_row().items_center().gap(px(2.0));
        for s in 0..segs {
            let sf = s as f32 / segs as f32;
            let on = s < lit;
            let col = if sf >= 0.85 {
                if on { rgb(T::LED_RED) } else { rgb(T::LED_RED_DIM) }
            } else if sf >= 0.65 {
                if on { rgb(T::LED_AMBER) } else { rgb(T::LED_AMBER_DIM) }
            } else if on {
                rgb(T::LED_GREEN)
            } else {
                rgb(T::LED_GREEN_DIM)
            };
            bar = bar.child(div().flex_1().h(px(11.0)).rounded(px(1.5)).bg(col));
        }
        list = list.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(44.0))
                        .font_family(T::mono_font())
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if *ok { T::text_sec() } else { T::warn() })
                        .child(label.clone()),
                )
                .child(bar)
                .child(
                    div()
                        .w(px(44.0))
                        .font_family(T::mono_font())
                        .text_size(px(10.0))
                        .text_color(if *ok { T::text_sec() } else { T::warn() })
                        .child(right_txt.clone()),
                ),
        );
    }
    list
}

/// Vertical pedal bar gauge (THR / BRK / CLU) with percentage header (Mockups #8, #14).
pub fn render_vertical_pedal_bar(label: &str, pct: f32, color: Rgba, height_px: f32) -> Div {
    let frac = (pct / 100.0).clamp(0.0, 1.0);
    let fill_h = (height_px * frac).max(if pct > 1.0 { 3.0 } else { 0.0 });
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(3.0))
        .child(
            div()
                .font_family(T::mono_font())
                .text_size(px(9.5))
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(format!("{pct:.0}%")),
        )
        .child(
            div()
                .w(px(26.0))
                .h(px(height_px))
                .rounded(px(3.0))
                .bg(T::well())
                .border_1()
                .border_color(T::border())
                .flex()
                .flex_col()
                .justify_end()
                .overflow_hidden()
                .child(div().w_full().h(px(fill_h)).bg(color)),
        )
        .child(
            div()
                .font_family(T::mono_font())
                .text_size(px(9.0))
                .text_color(T::muted())
                .child(label.to_string()),
        )
}

/// Horizontal pedal load-cell bar (Mockups #11 AF Corse, #15 Stealth OLED).
pub fn render_horizontal_pedal_bar(label: &str, pct: f32, color: Rgba) -> Div {
    let frac = (pct / 100.0).clamp(0.0, 1.0);
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(58.0))
                .font_family(T::mono_font())
                .text_size(px(9.5))
                .font_weight(FontWeight::BOLD)
                .text_color(T::text_sec())
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .h(px(9.0))
                .rounded(px(2.0))
                .bg(T::well())
                .border_1()
                .border_color(T::border())
                .overflow_hidden()
                .child(div().h_full().w(relative(frac)).bg(color)),
        )
        .child(
            div()
                .w(px(34.0))
                .font_family(T::mono_font())
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(format!("{pct:.0}%")),
        )
}

use crate::backend::fov_calculator::{self, FovCalculation, FovRigConfig};
use crate::backend::nvidia_surround::{self, short_dev};
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::{PendingConfirm, RigmasterShell};
use crate::ui::{modular_card, pill_btn, sim_badge, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_displays(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let report = shell.backend.snapshot.read().displays.clone();
    let (fov_cfg, displays_locked) = {
        let s = shell.backend.settings.read();
        (s.fov.clone(), s.displays_locked)
    };
    let fov = fov_calculator::calculate_fov(&fov_cfg);
    let active_profile = report
        .active_profile_name
        .as_deref()
        .and_then(|n| report.saved_profiles.iter().find(|p| p.name == n))
        .or_else(|| report.saved_profiles.first())
        .cloned();

    // ===================== 1. TRUE-ASPECT-RATIO INTERACTIVE MONITOR STAGE =====================
    let displays: &[nvidia_surround::DisplayInfo] = if !shell.display_draft.is_empty() {
        &shell.display_draft
    } else {
        &report.live_displays
    };
    let disp_count = displays.len().max(1);
    let sel_idx = shell.selected_display_idx.min(displays.len().saturating_sub(1));
    let step_px = shell.display_move_step_px.max(1);

    // Compute exact virtual desktop bounding box so EVERY monitor keeps its true pixel aspect ratio!
    let (min_x, min_y, max_x, max_y) = displays.iter().fold(
        (i32::MAX, i32::MAX, i32::MIN, i32::MIN),
        |(mnx, mny, mxx, mxy), d| {
            (
                mnx.min(d.x),
                mny.min(d.y),
                mxx.max(d.x + d.width as i32),
                mxy.max(d.y + d.height as i32),
            )
        },
    );
    let (min_x, min_y, span_w, span_h) = if displays.is_empty() {
        (0, 0, 3440.0f32, 1440.0f32)
    } else {
        (
            min_x,
            min_y,
            (max_x - min_x).max(640) as f32,
            (max_y - min_y).max(480) as f32,
        )
    };

    // Uniform scale factor on X and Y preserves exact aspect ratio (never stretches full-width!)
    let stage_inner_w = 1040.0f32;
    let stage_inner_h = 228.0f32;
    let scale = (stage_inner_w / span_w)
        .min(stage_inner_h / span_h)
        .min(0.135);
    let group_w = (span_w * scale).max(160.0);
    let group_h = (span_h * scale).max(96.0);

    let mut stage_group = div()
        .relative()
        .w(px(group_w))
        .h(px(group_h));

    for (idx, d) in displays.iter().enumerate() {
        let is_sel = idx == sel_idx;
        let conn = if d.connector.is_empty() {
            "Digital"
        } else {
            d.connector.as_str()
        };
        let aspect_lbl = fov_calculator::format_aspect_label(d.width, d.height);
        let box_x = (d.x - min_x) as f32 * scale;
        let box_y = (d.y - min_y) as f32 * scale;
        let box_w = (d.width as f32 * scale).max(88.0);
        let box_h = (d.height as f32 * scale).max(62.0);
        let compact_tile = box_w < 190.0 || box_h < 108.0;

        let border_col = if is_sel {
            T::accent()
        } else if d.mirrored {
            T::warn()
        } else if d.is_surround_span {
            T::cyan()
        } else {
            T::ok()
        };
        let fill_col = if is_sel {
            T::accent_bg()
        } else if d.mirrored {
            T::warn_bg()
        } else {
            T::ok_bg()
        };

        stage_group = stage_group.child(
            div()
                .id(SharedString::from(format!("disp-tile-{idx}")))
                .absolute()
                .left(px(box_x))
                .top(px(box_y))
                .w(px(box_w))
                .h(px(box_h))
                .p(px(if compact_tile { 6.0 } else { 11.0 }))
                .rounded(px(9.0))
                .bg(fill_col)
                .border_2()
                .border_color(border_col)
                .cursor(if displays_locked {
                    CursorStyle::PointingHand
                } else {
                    CursorStyle::OpenHand
                })
                .flex()
                .flex_col()
                .justify_between()
                .overflow_hidden()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        this.selected_display_idx = idx;
                        this.ensure_display_draft();
                        if !this.backend.settings.read().displays_locked {
                            if let Some(cur) = this.display_draft.get(idx) {
                                let mx: f32 = ev.position.x.into();
                                let my: f32 = ev.position.y.into();
                                this.display_drag_state =
                                    Some((idx, mx, my, cur.x, cur.y, scale));
                            }
                        }
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .rounded(px(5.0))
                                        .bg(if is_sel { T::accent_cta() } else { T::surface() })
                                        .font_family("Consolas")
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if is_sel { T::cta_text() } else { T::text() })
                                        .child(format!("{}", idx + 1)),
                                )
                                .when(!compact_tile, |el| {
                                    el.child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text())
                                            .child(d.friendly_name.clone()),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded(px(999.0))
                                .bg(T::surface())
                                .font_family("Consolas")
                                .text_size(px(9.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if d.mirrored {
                                    T::warn()
                                } else if d.is_primary {
                                    T::ok()
                                } else {
                                    T::text_sec()
                                })
                                .child(if d.mirrored {
                                    "⧉ MIRROR".into()
                                } else if d.is_surround_span {
                                    "SURROUND".into()
                                } else if d.is_primary {
                                    format!("★ {conn}")
                                } else {
                                    conn.to_string()
                                }),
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
                                .text_size(px(if compact_tile { 12.5 } else { 19.0 }))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::text())
                                .child(format!("{} × {}", d.width, d.height)),
                        )
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(if compact_tile { 9.5 } else { 10.5 }))
                                .text_color(T::cyan())
                                .child(format!(
                                    "{} Hz · {}° · {}",
                                    d.refresh_hz, d.orientation_deg, aspect_lbl
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .font_family("Consolas")
                        .text_size(px(9.0))
                        .text_color(T::text_sec())
                        .child(format!("({}, {})", d.x, d.y))
                        .child(short_dev(&d.device_name).to_string()),
                ),
        );
    }

    let interactive_stage = div()
        .id("disp-layout-stage")
        .w_full()
        .min_h(px(252.0))
        .p(px(14.0))
        .rounded(px(8.0))
        .bg(T::well())
        .border_1()
        .border_color(if displays_locked {
            T::border()
        } else {
            T::border_strong()
        })
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
            if let Some((idx, sx, sy, ox, oy, sc)) = this.display_drag_state {
                if !this.backend.settings.read().displays_locked && sc > 0.001 {
                    let mx: f32 = ev.position.x.into();
                    let my: f32 = ev.position.y.into();
                    let step = this.display_move_step_px.max(1);
                    let raw_x = ox + ((mx - sx) / sc).round() as i32;
                    let raw_y = oy + ((my - sy) / sc).round() as i32;
                    let snapped_x = (raw_x / step) * step;
                    let snapped_y = (raw_y / step) * step;
                    if let Some(d) = this.display_draft.get_mut(idx) {
                        if d.x != snapped_x || d.y != snapped_y {
                            d.x = snapped_x;
                            d.y = snapped_y;
                            this.display_draft_dirty = true;
                            cx.notify();
                        }
                    }
                }
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.display_drag_state.take().is_some() {
                    cx.notify();
                }
            }),
        )
        .child(stage_group)
        .child(
            div()
                .font_family("Consolas")
                .text_size(px(9.5))
                .text_color(T::muted())
                .child(if displays_locked {
                    "🔒 Screen positions locked — unlock to drag or fine-nudge monitors · True pixel aspect ratio shown".into()
                } else if disp_count > 1 {
                    format!("Click to select · Drag monitors or use fine-nudge ({step_px}px) below · True pixel aspect ratio shown")
                } else {
                    "True pixel aspect ratio preview (never stretched) · Connect additional screens to arrange multi-monitor layout".into()
                }),
        );

    // Selected Monitor Inspector & Layout Controls
    let sel_disp = displays.get(sel_idx).cloned();
    let sel_modes: Vec<nvidia_surround::SupportedDisplayMode> = sel_disp
        .as_ref()
        .and_then(|d| shell.display_modes_cache.get(&d.device_name))
        .cloned()
        .unwrap_or_default();

    // Separate unique hardware-supported Resolutions from hardware-validated Refresh Rates (Hz)
    let distinct_res = nvidia_surround::distinct_resolutions(&sel_modes);
    let sel_is_portrait = sel_disp
        .as_ref()
        .map(|d| d.orientation_deg % 360 == 90 || d.orientation_deg % 360 == 270)
        .unwrap_or(false);
    let supported_hz: Vec<u32> = sel_disp
        .as_ref()
        .map(|d| {
            nvidia_surround::supported_refresh_rates_for_resolution(
                &sel_modes,
                d.width,
                d.height,
                d.orientation_deg,
            )
        })
        .unwrap_or_default();
    let mode_validation = sel_disp
        .as_ref()
        .map(|d| {
            nvidia_surround::validate_display_mode(
                &sel_modes,
                d.width,
                d.height,
                d.refresh_hz,
                d.orientation_deg,
            )
        })
        .unwrap_or(Ok(()));

    let mut step_pills = div().flex().items_center().gap(px(3.0));
    for st in [1i32, 10, 50, 100] {
        let on = step_px == st;
        step_pills = step_pills.child(
            pill_btn(
                SharedString::from(format!("disp-step-{st}")),
                format!("{st}px"),
                on,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.display_move_step_px = st;
                cx.notify();
            })),
        );
    }

    let mut orient_pills = div().flex().items_center().gap(px(4.0));
    let cur_orient = sel_disp.as_ref().map(|d| d.orientation_deg).unwrap_or(0);
    for deg in [0u32, 90, 180, 270] {
        let on = cur_orient == deg;
        orient_pills = orient_pills.child(
            pill_btn(
                SharedString::from(format!("disp-rot-{deg}")),
                format!("{deg}°"),
                on,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ensure_display_draft();
                let idx = this
                    .selected_display_idx
                    .min(this.display_draft.len().saturating_sub(1));
                if let Some(d) = this.display_draft.get_mut(idx) {
                    nvidia_surround::rotate_display(d, deg);
                    this.display_draft_dirty = true;
                    this.backend.set_toast(format!(
                        "Rotated D{} → {deg}° ({}×{}) — click Apply Live to commit",
                        idx + 1,
                        d.width,
                        d.height
                    ));
                }
                cx.notify();
            })),
        );
    }

    // Dedicated Resolution pills (unique resolutions only — refresh rate chosen separately below)
    let mut res_pills = div().flex().flex_wrap().items_center().gap(px(4.0));
    for (r_idx, &(raw_w, raw_h)) in distinct_res.iter().take(10).enumerate() {
        let (disp_w, disp_h) = if sel_is_portrait {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };
        let is_cur = sel_disp
            .as_ref()
            .map(|d| d.width == disp_w && d.height == disp_h)
            .unwrap_or(false);
        res_pills = res_pills.child(
            pill_btn(
                SharedString::from(format!("disp-res-{r_idx}")),
                format!("{disp_w}×{disp_h}"),
                is_cur,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ensure_display_draft();
                let idx = this
                    .selected_display_idx
                    .min(this.display_draft.len().saturating_sub(1));
                let dev_name = this
                    .display_draft
                    .get(idx)
                    .map(|d| d.device_name.clone())
                    .unwrap_or_default();
                let cached_modes = this
                    .display_modes_cache
                    .get(&dev_name)
                    .cloned()
                    .unwrap_or_default();
                if let Some(d) = this.display_draft.get_mut(idx) {
                    let prev_hz = d.refresh_hz;
                    d.width = disp_w;
                    d.height = disp_h;
                    // Validate current refresh rate against what this screen actually supports at the new resolution
                    let msg = if let Some(valid_hz) =
                        nvidia_surround::pick_best_refresh_for_resolution(
                            &cached_modes,
                            disp_w,
                            disp_h,
                            prev_hz,
                            d.orientation_deg,
                        )
                    {
                        d.refresh_hz = valid_hz;
                        if valid_hz == prev_hz {
                            format!(
                                "Staged D{} → {disp_w}×{disp_h} (kept validated {valid_hz} Hz ✓)",
                                idx + 1
                            )
                        } else {
                            format!(
                                "Staged D{} → {disp_w}×{disp_h} (frequency auto-adjusted {prev_hz} Hz → {valid_hz} Hz — max supported)",
                                idx + 1
                            )
                        }
                    } else {
                        format!("Staged D{} → {disp_w}×{disp_h}", idx + 1)
                    };
                    this.display_draft_dirty = true;
                    this.backend.set_toast(msg);
                }
                cx.notify();
            })),
        );
    }

    // Dedicated Frequency (Refresh Rate) pills — strictly filtered to what the screen supports at the selected resolution!
    let mut hz_pills = div().flex().flex_wrap().items_center().gap(px(4.0));
    if supported_hz.is_empty() {
        hz_pills = hz_pills.child(
            div()
                .font_family("Consolas")
                .text_size(px(10.0))
                .text_color(T::muted())
                .child("No hardware refresh modes reported for this resolution"),
        );
    } else {
        for (h_idx, &hz) in supported_hz.iter().enumerate() {
            let is_cur = sel_disp.as_ref().map(|d| d.refresh_hz == hz).unwrap_or(false);
            hz_pills = hz_pills.child(
                pill_btn(
                    SharedString::from(format!("disp-hz-{h_idx}")),
                    format!("{hz} Hz"),
                    is_cur,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ensure_display_draft();
                    let idx = this
                        .selected_display_idx
                        .min(this.display_draft.len().saturating_sub(1));
                    if let Some(d) = this.display_draft.get_mut(idx) {
                        d.refresh_hz = hz;
                        this.display_draft_dirty = true;
                        this.backend.set_toast(format!(
                            "Staged D{} frequency → {hz} Hz (validated for {}×{} ✓) — click Apply Live",
                            idx + 1,
                            d.width,
                            d.height
                        ));
                    }
                    cx.notify();
                })),
            );
        }
    }

    let hz_validation_badge = match &mode_validation {
        Ok(()) => {
            let res_txt = sel_disp
                .as_ref()
                .map(|d| format!("{}×{}", d.width, d.height))
                .unwrap_or_default();
            div()
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(999.0))
                .bg(T::ok_bg())
                .border_1()
                .border_color(T::ok())
                .font_family("Consolas")
                .text_size(px(9.5))
                .font_weight(FontWeight::BOLD)
                .text_color(T::ok())
                .child(format!(
                    "✓ Verified for {res_txt} ({} rate{})",
                    supported_hz.len(),
                    if supported_hz.len() == 1 { "" } else { "s" }
                ))
        }
        Err(err) => div()
            .px(px(7.0))
            .py(px(2.0))
            .rounded(px(999.0))
            .bg(T::warn_bg())
            .border_1()
            .border_color(T::warn())
            .font_family("Consolas")
            .text_size(px(9.5))
            .font_weight(FontWeight::BOLD)
            .text_color(T::warn())
            .child(format!("⚠ {err}")),
    };

    let layout_controls = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        // Row A: Monitor IDs, Lock Positions, Align & Centering, Extend/Mirror, NVIDIA Surround
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .p(px(8.0))
                .rounded(px(7.0))
                .bg(T::elevated())
                .border_1()
                .border_color(T::border())
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            pill_btn(
                                "disp-toggle-ids",
                                if shell.show_monitor_ids {
                                    "● Hide Monitor IDs"
                                } else {
                                    "# Show Monitor IDs"
                                },
                                shell.show_monitor_ids,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_monitor_ids(cx);
                            })),
                        )
                        .child(
                            pill_btn(
                                "disp-toggle-lock",
                                if displays_locked {
                                    "🔒 Positions Locked"
                                } else {
                                    "🔓 Lock Positions"
                                },
                                displays_locked,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                let locked = {
                                    let mut s = this.backend.settings.write();
                                    s.displays_locked = !s.displays_locked;
                                    s.save();
                                    s.displays_locked
                                };
                                this.display_drag_state = None;
                                this.backend.set_toast(if locked {
                                    "Monitor positions locked (saved to config)"
                                } else {
                                    "Monitor positions unlocked for dragging & fine-movement"
                                });
                                cx.notify();
                            })),
                        )
                        .child(
                            pill_btn("disp-center-pri", "⌖ Center", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    if this.backend.settings.read().displays_locked {
                                        this.backend.set_toast("Unlock positions first to align screens");
                                        cx.notify();
                                        return;
                                    }
                                    this.ensure_display_draft();
                                    nvidia_surround::center_primary_layout(&mut this.display_draft);
                                    this.display_draft_dirty = true;
                                    this.backend.set_toast("Centered primary monitor at (0, 0)");
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            pill_btn("disp-align-top", "⤒ Tops", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    if this.backend.settings.read().displays_locked {
                                        this.backend.set_toast("Unlock positions first to align screens");
                                        cx.notify();
                                        return;
                                    }
                                    this.ensure_display_draft();
                                    nvidia_surround::align_displays_top(&mut this.display_draft);
                                    this.display_draft_dirty = true;
                                    this.backend.set_toast("Aligned monitor top edges");
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            pill_btn("disp-align-mid", "⇕ Centers", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    if this.backend.settings.read().displays_locked {
                                        this.backend.set_toast("Unlock positions first to align screens");
                                        cx.notify();
                                        return;
                                    }
                                    this.ensure_display_draft();
                                    nvidia_surround::align_displays_vcenter(&mut this.display_draft);
                                    this.display_draft_dirty = true;
                                    this.backend.set_toast("Aligned monitor vertical centers");
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            pill_btn("disp-align-bot", "⤓ Bottoms", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    if this.backend.settings.read().displays_locked {
                                        this.backend.set_toast("Unlock positions first to align screens");
                                        cx.notify();
                                        return;
                                    }
                                    this.ensure_display_draft();
                                    nvidia_surround::align_displays_bottom(&mut this.display_draft);
                                    this.display_draft_dirty = true;
                                    this.backend.set_toast("Aligned monitor bottom edges");
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            pill_btn("disp-snap-row", "⊞ Snap Seamless", false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    if this.backend.settings.read().displays_locked {
                                        this.backend.set_toast("Unlock positions first to snap screens");
                                        cx.notify();
                                        return;
                                    }
                                    this.ensure_display_draft();
                                    nvidia_surround::snap_displays_horizontal(&mut this.display_draft);
                                    this.display_draft_dirty = true;
                                    this.backend.set_toast("Snapped monitors side-by-side (zero gaps)");
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            pill_btn("disp-topo-extend", "◫ Extend", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    match nvidia_surround::set_windows_topology_clone(false) {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    this.display_draft_dirty = false;
                                    this.backend.force_refresh_slow();
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            pill_btn("disp-topo-mirror", "⧉ Mirror / Clone", false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    match nvidia_surround::set_windows_topology_clone(true) {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    this.display_draft_dirty = false;
                                    this.backend.force_refresh_slow();
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            pill_btn("disp-nv-surround", "⊞ NVIDIA Surround Setup", false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    match nvidia_surround::open_nvidia_surround_setup() {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    cx.notify();
                                }),
                            ),
                        ),
                ),
        )
        // Row B: Selected Monitor Fine Movement, Rotation (0/90/180/270°), Mirror, Resolution & Commit
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .p(px(9.0))
                .rounded(px(7.0))
                .bg(T::elevated())
                .border_1()
                .border_color(if shell.display_draft_dirty {
                    T::accent_border()
                } else {
                    T::border()
                })
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::accent())
                                        .child(match &sel_disp {
                                            Some(d) => format!(
                                                "Selected: D{} · {} ({}, {})",
                                                sel_idx + 1,
                                                d.friendly_name,
                                                d.x,
                                                d.y
                                            ),
                                            None => "No monitor selected".into(),
                                        }),
                                )
                                // Fine-Movement Nudge Controls
                                .child(step_pills)
                                .child(
                                    pill_btn("disp-nudge-l", "◀", false).on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if this.backend.settings.read().displays_locked {
                                                this.backend.set_toast("Unlock positions to nudge");
                                                cx.notify();
                                                return;
                                            }
                                            this.ensure_display_draft();
                                            let st = this.display_move_step_px.max(1);
                                            let i = this.selected_display_idx.min(this.display_draft.len().saturating_sub(1));
                                            if let Some(d) = this.display_draft.get_mut(i) {
                                                d.x -= st;
                                                this.display_draft_dirty = true;
                                            }
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    pill_btn("disp-nudge-r", "▶", false).on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if this.backend.settings.read().displays_locked {
                                                this.backend.set_toast("Unlock positions to nudge");
                                                cx.notify();
                                                return;
                                            }
                                            this.ensure_display_draft();
                                            let st = this.display_move_step_px.max(1);
                                            let i = this.selected_display_idx.min(this.display_draft.len().saturating_sub(1));
                                            if let Some(d) = this.display_draft.get_mut(i) {
                                                d.x += st;
                                                this.display_draft_dirty = true;
                                            }
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    pill_btn("disp-nudge-u", "▲", false).on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if this.backend.settings.read().displays_locked {
                                                this.backend.set_toast("Unlock positions to nudge");
                                                cx.notify();
                                                return;
                                            }
                                            this.ensure_display_draft();
                                            let st = this.display_move_step_px.max(1);
                                            let i = this.selected_display_idx.min(this.display_draft.len().saturating_sub(1));
                                            if let Some(d) = this.display_draft.get_mut(i) {
                                                d.y -= st;
                                                this.display_draft_dirty = true;
                                            }
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    pill_btn("disp-nudge-d", "▼", false).on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if this.backend.settings.read().displays_locked {
                                                this.backend.set_toast("Unlock positions to nudge");
                                                cx.notify();
                                                return;
                                            }
                                            this.ensure_display_draft();
                                            let st = this.display_move_step_px.max(1);
                                            let i = this.selected_display_idx.min(this.display_draft.len().saturating_sub(1));
                                            if let Some(d) = this.display_draft.get_mut(i) {
                                                d.y += st;
                                                this.display_draft_dirty = true;
                                            }
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(T::muted())
                                        .child("Rotate:"),
                                )
                                .child(orient_pills)
                                .child(
                                    pill_btn(
                                        "disp-sel-mirror",
                                        if sel_disp.as_ref().map(|d| d.mirrored).unwrap_or(false) {
                                            "⧉ Mirrored ON"
                                        } else {
                                            "⧉ Mirror"
                                        },
                                        sel_disp.as_ref().map(|d| d.mirrored).unwrap_or(false),
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ensure_display_draft();
                                        let i = this.selected_display_idx.min(this.display_draft.len().saturating_sub(1));
                                        if let Some(d) = this.display_draft.get_mut(i) {
                                            d.mirrored = !d.mirrored;
                                            this.display_draft_dirty = true;
                                        }
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    pill_btn("disp-set-primary", "★ Set Primary", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.ensure_display_draft();
                                            let i = this.selected_display_idx.min(this.display_draft.len().saturating_sub(1));
                                            for (idx, d) in this.display_draft.iter_mut().enumerate() {
                                                d.is_primary = idx == i;
                                            }
                                            nvidia_surround::center_primary_layout(&mut this.display_draft);
                                            this.display_draft_dirty = true;
                                            this.backend.set_toast(format!("Set D{} as Primary (0, 0)", i + 1));
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        ),
                )
                // Row B2: Dedicated Resolution Selector (hardware-reported resolutions only)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(74.0))
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text_sec())
                                .child("Resolution:"),
                        )
                        .child(res_pills),
                )
                // Row B3: Separate Hardware-Validated Refresh Rate (Frequency) Selector + Apply/Save Actions
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .w(px(74.0))
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::text_sec())
                                        .child("Frequency:"),
                                )
                                .child(hz_pills)
                                .child(hz_validation_badge),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .when(shell.display_draft_dirty, |el| {
                                    el.child(
                                        pill_btn("disp-draft-reset", "↺ Reset", false).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.display_draft_dirty = false;
                                                this.ensure_display_draft();
                                                this.backend.set_toast("Reset monitor layout to live Windows state");
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                })
                                .child(
                                    pill_btn("disp-draft-save", "💾 Save to Config", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.ensure_display_draft();
                                            for d in &this.display_draft {
                                                let modes = this
                                                    .display_modes_cache
                                                    .get(&d.device_name)
                                                    .cloned()
                                                    .unwrap_or_default();
                                                if let Err(err) = nvidia_surround::validate_display_mode(
                                                    &modes,
                                                    d.width,
                                                    d.height,
                                                    d.refresh_hz,
                                                    d.orientation_deg,
                                                ) {
                                                    this.backend.set_toast(format!(
                                                        "Cannot save — {}: {err}",
                                                        short_dev(&d.device_name)
                                                    ));
                                                    cx.notify();
                                                    return;
                                                }
                                            }
                                            let locked = this.backend.settings.read().displays_locked;
                                            let surround = this.display_draft.iter().any(|d| d.is_surround_span);
                                            match nvidia_surround::save_layout_as_profile(
                                                "Monitor Profile",
                                                &this.display_draft,
                                                surround,
                                                locked,
                                            ) {
                                                Ok(p) => this.backend.set_toast(format!(
                                                    "Saved '{}' ({} monitor(s)) to config ✓",
                                                    p.name,
                                                    p.expected_displays.len()
                                                )),
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    pill_btn("disp-draft-apply", "✓ Apply Live to Windows", true)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.ensure_display_draft();
                                            match nvidia_surround::apply_display_layout(&this.display_draft) {
                                                Ok(m) => {
                                                    this.display_draft_dirty = false;
                                                    this.backend.set_toast(m);
                                                }
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        })),
                                ),
                        ),
                ),
        );

    let topology_row = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(interactive_stage)
        .child(layout_controls);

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
                                    let is_confirming = matches!(
                                        &shell.pending_confirm,
                                        Some(PendingConfirm::DeleteDisplayProfile { name }) if name == &p_del
                                    );
                                    let p_ask = p_del.clone();
                                    let p_yes = p_del.clone();
                                    if is_confirming {
                                        d.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(4.0))
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "disp-del-yes-{idx}"
                                                        )))
                                                        .px(px(8.0))
                                                        .py(px(3.0))
                                                        .rounded(px(5.0))
                                                        .bg(T::err())
                                                        .text_size(px(10.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(rgb(0xFFFFFF))
                                                        .cursor_pointer()
                                                        .child("Confirm Delete")
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.pending_confirm = None;
                                                                match nvidia_surround::delete_display_profile(&p_yes) {
                                                                    Ok(m) => this.backend.set_toast(m),
                                                                    Err(e) => this.backend.set_toast(e),
                                                                }
                                                                this.backend.force_refresh_slow();
                                                                cx.notify();
                                                            },
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "disp-del-no-{idx}"
                                                        )))
                                                        .px(px(7.0))
                                                        .py(px(3.0))
                                                        .rounded(px(5.0))
                                                        .bg(T::surface())
                                                        .border_1()
                                                        .border_color(T::border())
                                                        .text_size(px(10.0))
                                                        .text_color(T::text_sec())
                                                        .cursor_pointer()
                                                        .child("Cancel")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pending_confirm = None;
                                                            cx.notify();
                                                        })),
                                                ),
                                        )
                                    } else {
                                        d.child(
                                            pill_btn(
                                                SharedString::from(format!("disp-del-{idx}")),
                                                "✕ Remove",
                                                false,
                                            )
                                            .on_click(cx.listener(
                                                move |this, _, _, cx| {
                                                    this.pending_confirm = Some(
                                                        PendingConfirm::DeleteDisplayProfile {
                                                            name: p_ask.clone(),
                                                        },
                                                    );
                                                    cx.notify();
                                                },
                                            )),
                                        )
                                    }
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
            div().child(topology_row),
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
/// Automatically computes the exact bounding box of all 1 or 3 screens (including curved 800R–1800R
/// side panels that wrap behind the driver's eye line!) plus the driver's eye/head position so the
/// preview always renders large, centered, and 100% inside its frame with zero clipping.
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

    div()
        .w_full()
        .h(px(300.0))
        .rounded(px(6.0))
        .bg(T::surface())
        .border_1()
        .border_color(T::border())
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let w: f32 = bounds.size.width.into();
                    let h: f32 = bounds.size.height.into();
                    let ox: f32 = bounds.origin.x.into();
                    let oy: f32 = bounds.origin.y.into();
                    if w < 20.0 || h < 20.0 {
                        return;
                    }

                    // Helper: generates local panel arc points from left edge (-chord/2, 0) to right edge (+chord/2, 0)
                    // with center bowing outward (+y = depth_cm away from driver, concave toward eyes).
                    let make_panel_arc = |steps: usize| -> Vec<(f32, f32)> {
                        let mut pts = Vec::with_capacity(steps + 1);
                        if curve_r_cm > 0.0 && depth_cm > 0.01 {
                            let half_th = (arc_cm / (2.0 * curve_r_cm)).min(1.42);
                            for i in 0..=steps {
                                let t = -half_th + (2.0 * half_th) * (i as f32 / steps as f32);
                                let lx = curve_r_cm * t.sin();
                                let ly = depth_cm - curve_r_cm * (1.0 - t.cos());
                                pts.push((lx, ly));
                            }
                        } else {
                            pts.push((-chord_cm * 0.5, 0.0));
                            pts.push((chord_cm * 0.5, 0.0));
                        }
                        pts
                    };

                    // Build world-space (cm) coordinates for all screens (eye is at (0, 0), +y is forward)
                    let mut center_world: Vec<(f32, f32)> = Vec::new();
                    let mut left_world: Vec<(f32, f32)> = Vec::new();
                    let mut right_world: Vec<(f32, f32)> = Vec::new();

                    let base_y = eye_cm - depth_cm;
                    let half_c = chord_cm * 0.5;
                    let center_local = make_panel_arc(24);
                    for &(lx, ly) in &center_local {
                        center_world.push((lx, base_y + ly));
                    }

                    let left_joint_w = (-half_c, base_y);
                    let right_joint_w = (half_c, base_y);

                    if screens >= 3 {
                        let cos_a = side_ang_rad.cos();
                        let sin_a = side_ang_rad.sin();
                        let wing_local = make_panel_arc(18);

                        // Left wing hinged at left_joint_w: shift local right edge (+half_c, 0) to origin, rotate CCW by +side_ang_rad
                        for &(px_l, py_l) in &wing_local {
                            let dx = px_l - half_c; // in [-chord_cm, 0]
                            let dy = py_l;          // >= 0 outward bow
                            let wx = left_joint_w.0 + dx * cos_a - dy * sin_a;
                            let wy = left_joint_w.1 + dx * sin_a + dy * cos_a;
                            left_world.push((wx, wy));
                        }

                        // Right wing hinged at right_joint_w: shift local left edge (-half_c, 0) to origin, rotate CW by -side_ang_rad
                        for &(px_r, py_r) in &wing_local {
                            let dx = px_r + half_c; // in [0, +chord_cm]
                            let dy = py_r;          // >= 0 outward bow
                            let wx = right_joint_w.0 + dx * cos_a + dy * sin_a;
                            let wy = right_joint_w.1 - dx * sin_a + dy * cos_a;
                            right_world.push((wx, wy));
                        }
                    }

                    // Combined ordered polyline of all screen points (leftmost -> rightmost)
                    let mut all_world: Vec<(f32, f32)> = Vec::new();
                    if screens >= 3 {
                        all_world.extend_from_slice(&left_world);
                        all_world.extend_from_slice(&center_world[1..]);
                        all_world.extend_from_slice(&right_world[1..]);
                    } else {
                        all_world.extend_from_slice(&center_world);
                    }

                    // Compute exact bounding box across ALL screen points + driver head/shoulders marker
                    let mut min_x = -16.0f32;
                    let mut max_x = 16.0f32;
                    let mut min_y = -14.0f32; // room below eye for driver shoulders marker
                    let mut max_y = eye_cm.max(20.0);
                    for &(x, y) in &all_world {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }

                    // Auto-fit uniform scale with generous clean padding so diagram is large & NEVER clips!
                    let pad_x = 32.0f32;
                    let pad_y = 22.0f32;
                    let world_w = (max_x - min_x).max(40.0);
                    let world_h = (max_y - min_y).max(40.0);
                    let scale = ((w - pad_x * 2.0) / world_w).min((h - pad_y * 2.0) / world_h);
                    let mid_x = (min_x + max_x) * 0.5;
                    let mid_y = (min_y + max_y) * 0.5;

                    let to_px = |x_cm: f32, y_cm: f32| -> Point<Pixels> {
                        point(
                            px(ox + w * 0.5 + (x_cm - mid_x) * scale),
                            px(oy + h * 0.5 - (y_cm - mid_y) * scale),
                        )
                    };

                    let eye_px = to_px(0.0, 0.0);
                    let screen_pts: Vec<Point<Pixels>> =
                        all_world.iter().map(|&(x, y)| to_px(x, y)).collect();
                    let left_edge = screen_pts.first().copied().unwrap_or(eye_px);
                    let right_edge = screen_pts.last().copied().unwrap_or(eye_px);

                    // 0. Subtle range arcs centered on driver eyes (every 30cm up to eye distance)
                    for r_cm in [30.0f32, 60.0, 90.0, 120.0] {
                        if r_cm > eye_cm + 10.0 {
                            break;
                        }
                        let mut pb = PathBuilder::stroke(px(1.0));
                        let segs = 36;
                        for i in 0..=segs {
                            let a = -std::f32::consts::FRAC_PI_2
                                + std::f32::consts::PI * (i as f32 / segs as f32);
                            let pt = to_px(r_cm * a.sin(), r_cm * a.cos());
                            if i == 0 {
                                pb.move_to(pt);
                            } else {
                                pb.line_to(pt);
                            }
                        }
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, rgba(0xFFFFFF0D));
                        }
                    }

                    // 1. Shaded Horizontal FOV Sightline Cone
                    if screen_pts.len() >= 2 {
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

                    // 2. Outer Sightline Rays (Eyes -> Outer Left & Right Screen Edges)
                    for edge in [left_edge, right_edge] {
                        let mut pb = PathBuilder::stroke(px(1.8));
                        pb.move_to(eye_px);
                        pb.line_to(edge);
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, T::accent_border());
                        }
                    }

                    // 2b. For triples, subtle inner sector rays from eyes to L/C and C/R bezel joints
                    if screens >= 3 {
                        for joint in [to_px(left_joint_w.0, left_joint_w.1), to_px(right_joint_w.0, right_joint_w.1)] {
                            let mut pb = PathBuilder::stroke(px(1.1));
                            pb.move_to(eye_px);
                            pb.line_to(joint);
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, rgba(0x38BDF844));
                            }
                        }
                    }

                    // 3. Center Viewing Distance Reference Axis (Eyes -> Center Screen Apex)
                    {
                        let center_pt = to_px(0.0, eye_cm);
                        let mut pb = PathBuilder::stroke(px(1.3));
                        pb.move_to(eye_px);
                        pb.line_to(center_pt);
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, T::border_strong());
                        }
                    }

                    // 4. Flat reference chord line when single curved (visually demonstrates curve wrap-around!)
                    if curve_r_cm > 0.0 && screens == 1 {
                        let mut pb = PathBuilder::stroke(px(1.1));
                        pb.move_to(to_px(-arc_cm * 0.5, eye_cm));
                        pb.line_to(to_px(arc_cm * 0.5, eye_cm));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, T::muted());
                        }
                    }

                    // 5. Screen Panels (thick crisp strokes; distinct accent glow for L/C/R panels)
                    {
                        let mut paint_polyline = |pts_w: &[(f32, f32)], stroke_w: f32, col: Rgba| {
                            if pts_w.len() < 2 {
                                return;
                            }
                            let mut pb = PathBuilder::stroke(px(stroke_w));
                            pb.move_to(to_px(pts_w[0].0, pts_w[0].1));
                            for &(x, y) in &pts_w[1..] {
                                pb.line_to(to_px(x, y));
                            }
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, col);
                            }
                        };

                        if screens >= 3 {
                            paint_polyline(&left_world, 5.5, T::cyan());
                            paint_polyline(&center_world, 6.0, T::accent());
                            paint_polyline(&right_world, 5.5, T::cyan());
                        } else {
                            paint_polyline(&center_world, 6.0, T::accent());
                        }
                    }

                    // Crisp bezel hinge joint dots between L/C and C/R
                    if screens >= 3 {
                        for j in [left_joint_w, right_joint_w] {
                            let jp = to_px(j.0, j.1);
                            let jx: f32 = jp.x.into();
                            let jy: f32 = jp.y.into();
                            let mut pb = PathBuilder::fill();
                            let r = 4.2f32;
                            for i in 0..=14 {
                                let a = (i as f32 / 14.0) * std::f32::consts::TAU;
                                let pt = point(px(jx + a.cos() * r), px(jy + a.sin() * r));
                                if i == 0 { pb.move_to(pt); } else { pb.line_to(pt); }
                            }
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, T::warn());
                            }
                        }
                    }

                    // 6. Subtle Steering Wheel Reference Arc in front of Driver (~28cm in front of eyes)
                    if eye_cm >= 40.0 {
                        let wheel_y = (eye_cm * 0.42).min(30.0);
                        let wheel_half_w = 15.0f32; // ~30cm steering wheel rim
                        let mut pb = PathBuilder::stroke(px(3.0));
                        pb.move_to(to_px(-wheel_half_w, wheel_y));
                        pb.line_to(to_px(wheel_half_w, wheel_y));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, rgba(0x94A3B866));
                        }
                    }

                    // 7. Driver Shoulders + Head / Eyes Marker
                    {
                        // Subtle bucket-seat shoulder arc behind eyes
                        let mut pb = PathBuilder::stroke(px(2.5));
                        let segs = 16;
                        for i in 0..=segs {
                            let t = -1.0 + 2.0 * (i as f32 / segs as f32);
                            let sx = t * 14.0;
                            let sy = -5.5 - (1.0 - t * t) * 4.5;
                            let pt = to_px(sx, sy);
                            if i == 0 { pb.move_to(pt); } else { pb.line_to(pt); }
                        }
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, rgba(0x22C55E55));
                        }

                        // Driver Head / Eye Point Ring
                        let mut pb = PathBuilder::stroke(px(4.5));
                        let r = 8.0f32;
                        let segs = 22;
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
            .size_full(),
        )
}

/// Side-view optical diagram painted natively with GPUI `canvas()` + `PathBuilder`.
/// Illustrates eye-level sightlines to top & bottom of screen (Vertical FOV).
fn render_sideview_fov_canvas(cfg: &FovRigConfig, calc: &FovCalculation) -> impl IntoElement {
    let eye_cm = cfg.eye_distance_cm.clamp(30.0, 180.0);
    let scr_h_cm = calc.screen_height_cm;

    div()
        .w_full()
        .h(px(300.0))
        .rounded(px(6.0))
        .bg(T::surface())
        .border_1()
        .border_color(T::border())
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let w: f32 = bounds.size.width.into();
                    let h: f32 = bounds.size.height.into();
                    let ox: f32 = bounds.origin.x.into();
                    let oy: f32 = bounds.origin.y.into();
                    if w < 20.0 || h < 20.0 {
                        return;
                    }

                    let pad_x = 38.0;
                    let pad_y = 28.0;
                    let scale_x = (w - pad_x * 2.0) / (eye_cm.max(40.0));
                    let scale_y = (h - pad_y * 2.0) / (scr_h_cm.max(25.0));
                    let scale = scale_x.min(scale_y);

                    let dist_px = (eye_cm * scale).clamp(80.0, w - pad_x * 2.0);
                    let half_h_px = (scr_h_cm * 0.5 * scale).clamp(24.0, h * 0.42);
                    let total_draw_w = dist_px;
                    let start_x = ox + (w - total_draw_w) * 0.5;
                    let mid_y = oy + h * 0.5;

                    let eye_pt = point(px(start_x), px(mid_y));
                    let scr_x = start_x + dist_px;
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
                        let mut pb = PathBuilder::stroke(px(1.8));
                        pb.move_to(eye_pt);
                        pb.line_to(target);
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, T::ok());
                        }
                    }

                    // 3. Horizontal Eye-Level Centerline
                    {
                        let mut pb = PathBuilder::stroke(px(1.3));
                        pb.move_to(eye_pt);
                        pb.line_to(mid_pt);
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, T::border_strong());
                        }
                    }

                    // 4. Vertical Screen Cross-Section Bar
                    {
                        let mut pb = PathBuilder::stroke(px(6.0));
                        pb.move_to(top_pt);
                        pb.line_to(bot_pt);
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, T::accent());
                        }
                    }

                    // 5. Driver Eye Marker
                    {
                        let mut pb = PathBuilder::stroke(px(4.5));
                        let r = 7.5f32;
                        let segs = 22;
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
            .size_full(),
        )
}

use crate::backend::{config_timeline, nvidia_surround, system_health};
use crate::state::{ActiveWorkspace, CockpitCardLayout, CockpitGridConfig};
use crate::theme::{self, OverviewLayoutPreset, PitwallTheme as T, ThemePreset};
use crate::ui::app_shell::RigmasterShell;
use crate::ui::hardware_assets::sim_icon_image;
use crate::ui::{
    modular_card_with_accent, overview_variants, pill_btn, sim_badge, status_pill, theme_studio,
    vendor_icon_el,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

#[derive(Clone, Debug)]
struct DraggedCockpitCard {
    id: String,
    title: String,
}

struct DragGhostView {
    title: String,
}

impl Render for DragGhostView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(12.0))
            .py(px(6.0))
            .rounded(px(T::radius().min(8.0)))
            .bg(T::elevated())
            .border_2()
            .border_color(T::accent())
            .text_size(px(11.5))
            .font_weight(FontWeight::BOLD)
            .text_color(T::accent())
            .child(format!("⋮⋮ Moving: {} — drop onto any card", self.title))
    }
}

fn card_sector_accent(preset: ThemePreset, card_id: &str) -> Option<Rgba> {
    if preset != ThemePreset::FiaTelemetryCanvas {
        return None;
    }
    // FIA Timing Tower F1 sector colors per card (Mockup #6 signature!)
    Some(match card_id {
        "sims" => rgb(0xA855F7),      // Sector Purple
        "hardware" => rgb(0x22E58B),  // Sector Emerald
        "audio" => rgb(0x38BDF8),     // Pitwall Cyan
        "apps" => rgb(0xF59E0B),      // Pit Amber
        "telemetry" => rgb(0xA855F7), // Telemetry Purple
        "surround" => rgb(0x38BDF8),  // Display Cyan
        "health" => rgb(0x22E58B),    // Compliance Green
        "batteries" => rgb(0xF59E0B), // Battery Amber
        "timeline" => rgb(0xA855F7),  // History Purple
        _ => T::accent(),
    })
}

fn wrap_draggable_grid_card(
    cfg: &CockpitCardLayout,
    title: &'static str,
    edit: bool,
    inner: Div,
    cx: &mut Context<RigmasterShell>,
) -> Stateful<Div> {
    let cid = cfg.id.clone();
    let cid_drop = cid.clone();
    let cid_l = cid.clone();
    let cid_r = cid.clone();
    let cid_w_dec = cid.clone();
    let cid_w_inc = cid.clone();
    let cid_h_dec = cid.clone();
    let cid_h_inc = cid.clone();
    let cid_lock = cid.clone();
    let cid_hide = cid.clone();
    let cid_corner = cid.clone();
    let locked = cfg.locked;
    let col_span = cfg.col_span;
    let row_span = cfg.row_span;
    let min_h = match row_span {
        1 => 150.0,
        2 => 230.0,
        _ => 320.0,
    };

    let drag_payload = DraggedCockpitCard {
        id: cid.clone(),
        title: title.to_string(),
    };

    div()
        .id(SharedString::from(format!("cockpit-tile-{cid}")))
        .w_full()
        .h_full()
        .min_h(px(min_h))
        .relative()
        .flex()
        .flex_col()
        .rounded(px(T::radius()))
        .when(edit && !locked, |d| {
            d.cursor(CursorStyle::OpenHand).on_drag(drag_payload, |dragged, _, _, cx| {
                let t = dragged.title.clone();
                cx.new(move |_| DragGhostView { title: t })
            })
        })
        .drag_over::<DraggedCockpitCard>(|style, _, _, _| {
            style
                .border_2()
                .border_color(T::accent())
                .bg(T::accent_bg())
        })
        .on_drop::<DraggedCockpitCard>(cx.listener(move |this, dragged: &DraggedCockpitCard, _, cx| {
            let moved = {
                let mut s = this.backend.settings.write();
                let ok = s.cockpit_grid.move_card_to(&dragged.id, &cid_drop);
                if ok {
                    s.save();
                }
                ok
            };
            if moved {
                this.backend
                    .set_toast(format!("Moved {} into new grid slot ✓", dragged.title));
                cx.notify();
            }
        }))
        .when(edit, |d| {
            d.child(
                div()
                    .px(px(8.0))
                    .py(px(3.5))
                    .mb(px(3.0))
                    .rounded(px(T::badge_radius().max(3.0)))
                    .bg(if locked { T::warn_bg() } else { T::accent_bg() })
                    .border_1()
                    .border_color(if locked { T::warn() } else { T::accent_border() })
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
                                    .font_family(T::mono_font())
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if locked { T::warn() } else { T::accent() })
                                    .child(if locked {
                                        format!("🔒 LOCKED · {col_span}×{row_span}")
                                    } else {
                                        format!("⋮⋮ DRAG · {col_span}×{row_span}")
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .child(grid_mini_btn(
                                format!("gm-prev-{cid}"),
                                "◀",
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if s.cockpit_grid.nudge_card(&cid_l, -1) {
                                        s.save();
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(grid_mini_btn(
                                format!("gm-next-{cid}"),
                                "▶",
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if s.cockpit_grid.nudge_card(&cid_r, 1) {
                                        s.save();
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(grid_mini_btn(
                                format!("gm-wdec-{cid}"),
                                "−W",
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if s.cockpit_grid.step_col_span(&cid_w_dec, -1) {
                                        s.save();
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(grid_mini_btn(
                                format!("gm-winc-{cid}"),
                                "+W",
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if s.cockpit_grid.step_col_span(&cid_w_inc, 1) {
                                        s.save();
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(grid_mini_btn(
                                format!("gm-hdec-{cid}"),
                                "−H",
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if s.cockpit_grid.step_row_span(&cid_h_dec, -1) {
                                        s.save();
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(grid_mini_btn(
                                format!("gm-hinc-{cid}"),
                                "+H",
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if s.cockpit_grid.step_row_span(&cid_h_inc, 1) {
                                        s.save();
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(grid_mini_btn(
                                format!("gm-lock-{cid}"),
                                if locked { "🔒" } else { "🔓" },
                                locked,
                                cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.cockpit_grid.toggle_lock(&cid_lock);
                                    s.save();
                                    cx.notify();
                                }),
                            ))
                            .child(grid_mini_btn(
                                format!("gm-hide-{cid}"),
                                "✕",
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.cockpit_grid.toggle_visible(&cid_hide);
                                    s.save();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
        })
        .child(div().flex_1().w_full().min_h_0().child(inner))
        .when(edit && !locked, |d| {
            // Interactive bottom-right corner resize grip (⤢ cycles width 4→6→8→12→4)
            d.child(
                div()
                    .id(SharedString::from(format!("gm-corner-resize-{cid_corner}")))
                    .absolute()
                    .right(px(4.0))
                    .bottom(px(4.0))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(T::accent())
                    .text_color(T::cta_text())
                    .font_family(T::mono_font())
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .cursor(CursorStyle::ResizeUpLeftDownRight)
                    .child("⤢")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut s = this.backend.settings.write();
                        let next = match s
                            .cockpit_grid
                            .cards
                            .iter()
                            .find(|c| c.id == cid_corner)
                            .map(|c| c.col_span)
                            .unwrap_or(4)
                        {
                            3 => 4,
                            4 => 6,
                            6 => 8,
                            8 => 12,
                            _ => 4,
                        };
                        if let Some(c) = s.cockpit_grid.cards.iter_mut().find(|c| c.id == cid_corner) {
                            c.col_span = next;
                        }
                        s.save();
                        cx.notify();
                    })),
            )
        })
}

fn grid_mini_btn(
    id: String,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .px(px(5.0))
        .py(px(1.5))
        .rounded(px(3.0))
        .bg(if active { T::warn() } else { T::surface() })
        .border_1()
        .border_color(if active { T::warn() } else { T::border_strong() })
        .hover(|s| s.bg(T::hover()).border_color(T::accent()))
        .cursor_pointer()
        .font_family(T::mono_font())
        .text_size(px(9.5))
        .font_weight(FontWeight::BOLD)
        .text_color(if active { rgb(0x06090F) } else { T::text() })
        .child(label)
        .on_click(on_click)
}

pub fn render_cockpit(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let snap = shell.backend.snapshot.read().clone();
    let settings = shell.backend.settings.read().clone();
    let active_preset = settings.brand.preset;
    let active_layout = settings.brand.layout_preset;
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
                .rounded(px(T::badge_radius().max(3.0)))
                .bg(T::elevated())
                .border_1()
                .border_color(bd)
                .flex()
                .items_center()
                .gap(px(4.0))
                .text_size(px(10.5))
                .text_color(fg)
                .cursor_pointer()
                .when_some(sim_icon_image(sim), |d, ic| {
                    d.child(img(ic).w(px(12.0)).h(px(12.0)).rounded(px(2.0)).object_fit(ObjectFit::Contain))
                })
                .child(format!("{sim} {mark}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.timeline_filter = sim.to_string();
                    this.workspace = ActiveWorkspace::Timeline;
                    cx.notify();
                })),
        );
    }

    let health_card = modular_card_with_accent(
        "Rig Health & Compliance",
        edit,
        card_sector_accent(active_preset, "health"),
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

    let surround_card = modular_card_with_accent(
        "Monitor Setup",
        edit,
        card_sector_accent(active_preset, "surround"),
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .when_some(vendor_icon_el("nvidia", 15.0), |d, ic| d.child(ic))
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

    // --- CARD 3: 7.1 AUDIO & SONAR (Layout-Aware: Horizontal Bars in #6, Live 7.1 Radar in #13, 8-ch LEDs elsewhere!) ---
    let audio_title = match active_layout {
        OverviewLayoutPreset::RedBullWall => "7.1 Audio Radar",
        OverviewLayoutPreset::McLarenPapayaGrid => "7.1 WASAPI Audio & Sonar",
        _ => "7.1 Audio & Sonar",
    };
    let audio_card = modular_card_with_accent(
        audio_title,
        edit,
        card_sector_accent(active_preset, "audio"),
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .when_some(vendor_icon_el("steelseries", 15.0), |d, ic| d.child(ic))
            .child(
                div()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(T::badge_radius().max(3.0)))
                    .bg(if snap.audio_meter.format.active_channels_count > 0 {
                        T::ok_bg()
                    } else {
                        T::elevated()
                    })
                    .border_1()
                    .border_color(if snap.audio_meter.format.active_channels_count > 0 {
                        T::ok()
                    } else {
                        T::border()
                    })
                    .font_family(T::mono_font())
                    .text_size(px(9.5))
                    .text_color(if snap.audio_meter.format.active_channels_count > 0 {
                        T::ok()
                    } else {
                        T::muted()
                    })
                    .child(snap.audio_meter.format.live_playing_badge()),
            )
            .child(
                div()
                    .id("cockpit-pop-hud")
                    .text_size(px(11.0))
                    .text_color(T::accent())
                    .cursor_pointer()
                    .child("Pop Out ◰")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_sound_overlay(cx);
                    })),
            ),
        overview_variants::render_audio_card_body(active_layout, &snap, cx),
    );

    // --- CARD 4: HARDWARE & FFB TELEMETRY (Layout-Aware across all 6 approved mockups!) ---
    let hw_title = match active_layout {
        OverviewLayoutPreset::FiaTelemetryCanvas => "Hardware & Rig",
        OverviewLayoutPreset::McLarenPapayaGrid => "Hardware & Inputs",
        OverviewLayoutPreset::AfCorseStrip => "Hardware Ecosystem",
        OverviewLayoutPreset::RedBullWall => "Fanatec DD2",
        OverviewLayoutPreset::WeissachStudio => "DD2 Telemetry",
        OverviewLayoutPreset::StealthOledGrid => "Hardware & FFB Telemetry",
    };
    let hardware_card = modular_card_with_accent(
        hw_title,
        edit,
        card_sector_accent(active_preset, "hardware"),
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .when_some(vendor_icon_el("fanatec", 16.0), |d, ic| d.child(ic))
            .when_some(vendor_icon_el("moza", 16.0), |d, ic| d.child(ic))
            .when(settings.childsafe.enabled, |d| {
                d.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(T::badge_radius().max(3.0)))
                        .bg(T::warn_bg())
                        .border_1()
                        .border_color(T::warn())
                        .font_family(T::mono_font())
                        .text_size(px(9.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::warn())
                        .child(format!("🛡 ≤{:.0}Nm", settings.childsafe.max_nm)),
                )
            })
            .child(
                div()
                    .id("cockpit-expand-hw")
                    .text_size(px(11.0))
                    .text_color(T::accent())
                    .cursor_pointer()
                    .child("Telemetry ↗")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.workspace = ActiveWorkspace::Hardware;
                        cx.notify();
                    })),
            ),
        overview_variants::render_hardware_card_body(active_layout, &snap, &settings),
    );

    // --- CARD 4B: LIVE FFB & INPUT OSCILLOSCOPE TELEMETRY ---
    let telem_title = match active_layout {
        OverviewLayoutPreset::AfCorseStrip => "Live Pitwall Telemetry",
        OverviewLayoutPreset::StealthOledGrid => "FFB & Input Live Curve",
        _ => "Live FFB & Telemetry",
    };
    let telemetry_card = modular_card_with_accent(
        telem_title,
        edit,
        card_sector_accent(active_preset, "telemetry"),
        div()
            .font_family(T::mono_font())
            .text_size(px(9.5))
            .text_color(T::ok())
            .child(format!("LIVE · 50 Hz · {} HID", snap.hardware.joysticks.len())),
        overview_variants::render_telemetry_card_body(active_layout, &snap, &settings),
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

    let timeline_card = modular_card_with_accent(
        "Config Drift & History",
        edit,
        card_sector_accent(active_preset, "timeline"),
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

    // --- CARD 6: COMPANION APPS & VENDORS (Layout-Aware: 5x2 Matrix in #13, Vertical Rows in #6/#8, Icon Chips elsewhere!) ---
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

    let apps_title = match active_layout {
        OverviewLayoutPreset::RedBullWall => "Vendor & App Compliance",
        OverviewLayoutPreset::AfCorseStrip => "Companion Suite & Diagnostics",
        OverviewLayoutPreset::StealthOledGrid => "Pitwall Companions & Apps",
        _ => "Companion Apps & Vendors",
    };
    let system_card = modular_card_with_accent(
        apps_title,
        edit,
        card_sector_accent(active_preset, "apps"),
        ping_strip,
        overview_variants::render_apps_card_body(active_layout, &snap, cx),
    );

    // --- CARD 7: WIRELESS BATTERIES (KEYBOARDS, MICE, CONTROLLERS & HEADSET) ---
    let hb = &snap.headset_battery;
    let pb = &snap.peripherals_battery;
    let low_thresh = settings.peripheral_low_battery_pct.clamp(5, 50);
    let headset_low = hb.detected
        && hb.headset_online
        && !hb.headset_charging
        && hb.headset_pct.map(|p| p <= low_thresh).unwrap_or(false);
    let total_low_batt = pb.low_count() + usize::from(headset_low);

    let mut batt_rows = div().flex().flex_col().gap(px(6.0));
    // Headset row (SteelSeries Arctis Nova Pro Wireless)
    if hb.detected {
        let hs_pct_txt = if hb.headset_online {
            hb.headset_pct
                .map(|p| if hb.headset_charging { format!("⚡ {p}%") } else { format!("{p}%") })
                .unwrap_or_else(|| "Online".into())
        } else {
            "Standby".into()
        };
        let dock_txt = hb
            .dock_battery_pct
            .map(|p| format!("Dock Spare {p}%"))
            .unwrap_or_else(|| "Dock —".into());
        batt_rows = batt_rows.child(
            div()
                .px(px(8.0))
                .py(px(5.5))
                .rounded(px(T::badge_radius().max(4.0)))
                .bg(if headset_low { T::warn_bg() } else { T::elevated() })
                .border_1()
                .border_color(if headset_low { T::warn() } else { T::border() })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .when_some(vendor_icon_el("steelseries", 17.0), |d, ic| d.child(ic))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::text())
                                        .child(hb.model.clone()),
                                )
                                .child(
                                    div()
                                        .font_family(T::mono_font())
                                        .text_size(px(9.5))
                                        .text_color(T::text_sec())
                                        .child(dock_txt),
                                ),
                        ),
                )
                .child(
                    div()
                        .font_family(T::mono_font())
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if headset_low {
                            T::warn()
                        } else if hb.headset_online {
                            T::ok()
                        } else {
                            T::text_sec()
                        })
                        .child(hs_pct_txt),
                ),
        );
    }

    // Wireless Keyboards, Mice & Controllers (Logitech HID++, Bluetooth LE, 2.4G)
    if pb.devices.is_empty() {
        batt_rows = batt_rows.child(
            div()
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(4.0))
                .bg(T::well())
                .text_size(px(10.5))
                .text_color(T::muted())
                .child("No wireless keyboards or mice detected yet — polling Logitech HID++, Bluetooth LE & 2.4G…"),
        );
    } else {
        for dev in &pb.devices {
            let is_low = dev.online
                && !dev.charging
                && dev.battery_pct.map(|p| p <= low_thresh).unwrap_or(false);
            let icon_k = if dev.vendor.eq_ignore_ascii_case("Logitech") {
                "logitech"
            } else {
                dev.kind.icon_key()
            };
            batt_rows = batt_rows.child(
                div()
                    .px(px(8.0))
                    .py(px(5.5))
                    .rounded(px(T::badge_radius().max(4.0)))
                    .bg(if is_low { T::warn_bg() } else { T::elevated() })
                    .border_1()
                    .border_color(if is_low { T::warn() } else { T::border() })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when_some(vendor_icon_el(icon_k, 17.0), |d, ic| d.child(ic))
                            .when_some(vendor_icon_el(dev.kind.icon_key(), 14.0), |d, ic| {
                                if icon_k != dev.kind.icon_key() {
                                    d.child(ic)
                                } else {
                                    d
                                }
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text())
                                            .child(dev.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .font_family(T::mono_font())
                                            .text_size(px(9.5))
                                            .text_color(T::muted())
                                            .child(format!("{} · {}", dev.kind.label(), dev.transport)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .font_family(T::mono_font())
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if is_low {
                                T::warn()
                            } else if dev.battery_pct.is_some() {
                                T::ok()
                            } else {
                                T::text_sec()
                            })
                            .child(dev.status_text.clone()),
                    ),
            );
        }
    }

    let batteries_card = modular_card_with_accent(
        "Wireless Batteries (KB · Mouse · Headset)",
        edit,
        card_sector_accent(active_preset, "batteries"),
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(status_pill(
                total_low_batt == 0,
                "BATTERIES OK",
                &format!("{total_low_batt} LOW ≤{low_thresh}%"),
            ))
            .child(
                div()
                    .id("cockpit-batt-thresh-cycle")
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(T::border())
                    .hover(|s| s.border_color(T::accent()))
                    .cursor_pointer()
                    .font_family(T::mono_font())
                    .text_size(px(9.5))
                    .text_color(T::text_sec())
                    .child(format!("Alert ≤{low_thresh}%"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = {
                            let mut s = this.backend.settings.write();
                            s.peripheral_low_battery_pct = match s.peripheral_low_battery_pct {
                                15 => 20,
                                20 => 30,
                                _ => 15,
                            };
                            s.save();
                            s.peripheral_low_battery_pct
                        };
                        this.backend
                            .set_toast(format!("Wireless low-battery alert threshold → ≤{next}%"));
                        cx.notify();
                    })),
            ),
        batt_rows,
    );

    // --- CARD: SIM GAME LAUNCHER (Layout-Aware: Key-Art Posters in #14, Sync Rows in #8, Responsive Tiles elsewhere!) ---
    let installed_count = snap.watchdog.sims.iter().filter(|s| s.installed).count();
    let total_sims = snap.watchdog.sims.len();
    let sims_title = match active_layout {
        OverviewLayoutPreset::McLarenPapayaGrid => "Sim Profiles & Sync",
        OverviewLayoutPreset::StealthOledGrid => "Sim Launcher & Profiles",
        OverviewLayoutPreset::RedBullWall => "6-Sim Launcher",
        _ => "Sim Game Launcher",
    };
    let sim_launcher_card = modular_card_with_accent(
        sims_title,
        edit,
        card_sector_accent(active_preset, "sims"),
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .font_family(T::mono_font())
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
        overview_variants::render_sim_launcher_body(active_layout, &snap, &settings, cx),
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

    // Quick 6 Approved Mockup Layout + Theme Switcher Strip
    let mut preset_strip = div().flex().flex_wrap().items_center().gap(px(4.0));
    for &lp in OverviewLayoutPreset::all() {
        let active = settings.brand.layout_preset == lp;
        preset_strip = preset_strip.child(
            div()
                .id(SharedString::from(format!("cockpit-preset-{lp:?}")))
                .px(px(8.0))
                .py(px(3.5))
                .rounded(px(T::badge_radius().max(3.0)))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .hover(|s| s.bg(T::hover()).border_color(T::accent_border()))
                .cursor_pointer()
                .font_family(T::mono_font())
                .text_size(px(10.0))
                .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                .text_color(if active { T::accent() } else { T::text_sec() })
                .child(lp.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let tp = lp.matching_theme();
                    {
                        let mut s = this.backend.settings.write();
                        s.brand.layout_preset = lp;
                        s.brand.preset = tp;
                        s.brand.clear_overrides();
                        s.cockpit_grid = CockpitGridConfig::for_preset(lp);
                        theme::apply_brand_theme(&s.brand);
                        s.save_with_note(&format!("Switched overview preset to {}", lp.label()));
                    }
                    this.backend
                        .set_toast(format!("Applied {} layout & theme ✓", lp.label()));
                    cx.notify();
                })),
        );
    }

    // Build dynamic 12-column Drag-and-Drop + Resizable Modular Grid rows from `settings.cockpit_grid`!
    let mut card_map: std::collections::HashMap<String, (&'static str, Div)> =
        std::collections::HashMap::new();
    card_map.insert("sims".into(), (sims_title, sim_launcher_card));
    card_map.insert("hardware".into(), (hw_title, hardware_card));
    card_map.insert("audio".into(), (audio_title, audio_card));
    card_map.insert("apps".into(), (apps_title, system_card));
    card_map.insert("telemetry".into(), (telem_title, telemetry_card));
    card_map.insert("surround".into(), ("Monitor Setup", surround_card));
    card_map.insert("health".into(), ("Rig Health & Compliance", health_card));
    card_map.insert("batteries".into(), ("Wireless Batteries", batteries_card));
    card_map.insert("timeline".into(), ("Config Drift & History", timeline_card));

    let mut grid_rows: Vec<Vec<CockpitCardLayout>> = Vec::new();
    let mut cur_row: Vec<CockpitCardLayout> = Vec::new();
    let mut cur_cols: u8 = 0;
    for card_cfg in &settings.cockpit_grid.cards {
        if !card_cfg.visible || !card_map.contains_key(&card_cfg.id) {
            continue;
        }
        let span = card_cfg.col_span.clamp(3, 12);
        if cur_cols + span > 12 && !cur_row.is_empty() {
            grid_rows.push(cur_row);
            cur_row = Vec::new();
            cur_cols = 0;
        }
        cur_row.push(card_cfg.clone());
        cur_cols += span;
        if cur_cols >= 12 {
            grid_rows.push(cur_row);
            cur_row = Vec::new();
            cur_cols = 0;
        }
    }
    if !cur_row.is_empty() {
        grid_rows.push(cur_row);
    }

    let mut grid_canvas = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .when(edit, |d| {
            d.child(
                div()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(T::radius().min(8.0)))
                    .bg(T::accent_bg())
                    .border_1()
                    .border_color(T::accent())
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(T::accent())
                            .child("⊞ DRAG & RESIZE MODE — Drag any card onto another card to move it · Use −W/+W, −H/+H or the bottom-right ⤢ grip to resize · 🔒 to lock"),
                    )
                    .child(
                        pill_btn("cockpit-grid-reset", "↺ Reset Preset Grid", false).on_click(
                            cx.listener(|this, _, _, cx| {
                                {
                                    let mut s = this.backend.settings.write();
                                    let lp = s.brand.layout_preset;
                                    let docked = s.cockpit_grid.studio_docked;
                                    s.cockpit_grid = CockpitGridConfig::for_preset(lp);
                                    s.cockpit_grid.studio_docked = docked;
                                    s.save();
                                }
                                this.backend.set_toast("Reset Cockpit grid to layout preset defaults");
                                cx.notify();
                            }),
                        ),
                    ),
            )
        })
        // Prominent Cockpit Big "Fix All" Command Banner
        .child(cockpit_fix_all_banner)
        // Quick 6 Approved Mockup Layout + Theme Switcher Bar
        .child(
            div()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(T::radius().min(8.0)))
                .bg(T::surface())
                .border_1()
                .border_color(T::border())
                .flex()
                .flex_wrap()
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
                                .font_family(T::mono_font())
                                .text_size(px(10.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::muted())
                                .child("OVERVIEW PRESETS:"),
                        )
                        .child(preset_strip),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            pill_btn(
                                "cockpit-open-studio-btn",
                                if settings.cockpit_grid.studio_docked {
                                    "🎨 Hide Studio"
                                } else {
                                    "🎨 Theme Studio"
                                },
                                settings.cockpit_grid.studio_docked,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                {
                                    let mut s = this.backend.settings.write();
                                    s.cockpit_grid.studio_docked = !s.cockpit_grid.studio_docked;
                                    s.save();
                                }
                                cx.notify();
                            })),
                        )
                        .child(
                            pill_btn(
                                "cockpit-edit-grid-btn",
                                if edit { "✓ Lock Grid" } else { "⊞ Drag & Resize" },
                                edit,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.edit_layout = !this.edit_layout;
                                cx.notify();
                            })),
                        ),
                ),
        );

    for row_cards in grid_rows {
        let total_span: f32 = row_cards.iter().map(|c| c.col_span.clamp(3, 12) as f32).sum::<f32>().max(1.0);
        let mut row_el = div()
            .w_full()
            .flex()
            .flex_row()
            .items_stretch()
            .gap(px(10.0));
        for card_cfg in row_cards {
            if let Some((title, card_el)) = card_map.remove(&card_cfg.id) {
                let weight = card_cfg.col_span.clamp(3, 12) as f32 / total_span;
                let wrapped = wrap_draggable_grid_card(&card_cfg, title, edit, card_el, cx);
                row_el = row_el.child(
                    div()
                        .w(relative(weight))
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .child(wrapped),
                );
            }
        }
        grid_canvas = grid_canvas.child(row_el);
    }

    // Wrap with optional Docked Right-Hand Live Theme & Layout Studio (Mockup #14 Weissach Studio!)
    if settings.cockpit_grid.studio_docked {
        div()
            .flex_1()
            .min_h_full()
            .w_full()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(12.0))
            .child(grid_canvas)
            .child(theme_studio::render_docked_theme_studio(shell, cx))
    } else {
        grid_canvas
    }
}

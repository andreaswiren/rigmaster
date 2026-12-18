use crate::backend::nvidia_surround::{self, short_dev};
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_displays(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let report = shell.backend.snapshot.read().displays.clone();
    let active_profile = report
        .active_profile_name
        .as_deref()
        .and_then(|n| report.saved_profiles.iter().find(|p| p.name == n))
        .or_else(|| report.saved_profiles.first())
        .cloned();

    // ===================== TOP: LIVE MONITOR TOPOLOGY VISUALIZATION =====================
    let mut topology_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap(px(12.0));

    for (idx, d) in report.live_displays.iter().enumerate() {
        let w = if d.is_surround_span { 340.0 } else { 240.0 };
        let conn = if d.connector.is_empty() {
            "Digital"
        } else {
            d.connector.as_str()
        };
        topology_row = topology_row.child(
            div()
                .w(px(w))
                .p(px(12.0))
                .rounded(px(8.0))
                .bg(if d.is_surround_span { T::accent_bg() } else { T::ok_bg() })
                .border_1()
                .border_color(if d.is_surround_span { T::accent() } else { T::ok() })
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .child(format!(
                            "D{} · {} {}",
                            idx + 1,
                            short_dev(&d.device_name),
                            if d.is_primary { "★ Primary" } else { "" }
                        ))
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded(px(4.0))
                                .bg(T::surface())
                                .text_size(px(9.5))
                                .text_color(if d.is_surround_span { T::accent() } else { T::cyan() })
                                .child(if d.is_surround_span {
                                    format!("SURROUND · {conn}")
                                } else {
                                    conn.to_string()
                                }),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(T::text_sec())
                        .child(d.friendly_name.clone()),
                )
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text())
                        .child(format!("{} × {} @ {} Hz", d.width, d.height, d.refresh_hz)),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(10.0))
                        .text_color(T::text_sec())
                        .child(format!("{}-bit · {}°", d.bits_per_pel, d.orientation_deg))
                        .child(format!("Pos ({}, {})", d.x, d.y)),
                ),
        );
    }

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
                "NVIDIA Display & Surround Topology — {} (NVAPI: {})",
                report.gpu_name,
                if report.nvapi_present { "Loaded" } else { "Fallback" }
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
                    pill_btn("disp-save-desktop", "Save as Desktop Profile", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            match nvidia_surround::save_current_as_profile("Desktop Extended") {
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
                .rounded(px(6.0))
                .bg(T::well())
                .border_1()
                .border_color(T::border())
                .child(topology_row),
        ))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(modular_card(
                    format!("Saved Display & Surround Profiles ({total_profiles})"),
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

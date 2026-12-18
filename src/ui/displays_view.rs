use crate::backend::nvidia_surround;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, status_pill};
use gpui_kit::*;

pub fn render_displays(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let report = shell.backend.snapshot.read().displays.clone();

    // Scaled monitor topology visualization
    let mut topology_row = div().flex().flex_wrap().items_center().justify_center().gap(px(10.0));
    for (idx, d) in report.live_displays.iter().enumerate() {
        let w = if d.is_surround_span { 300.0 } else { 170.0 };
        topology_row = topology_row.child(
            div()
                .w(px(w))
                .h(px(92.0))
                .p(px(10.0))
                .rounded(px(7.0))
                .bg(if d.is_surround_span { T::accent_bg() } else { T::ok_bg() })
                .border_1()
                .border_color(if d.is_surround_span { T::accent() } else { T::ok() })
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .child(format!(
                            "Display {} {}",
                            idx + 1,
                            if d.is_primary { "★ Primary" } else { "" }
                        ))
                        .child(if d.is_surround_span { "SURROUND" } else { "STD" }),
                )
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text())
                        .child(format!("{} × {}", d.width, d.height)),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(10.5))
                        .text_color(T::text_sec())
                        .child(format!("{} Hz", d.refresh_hz))
                        .child(format!("({}, {})", d.x, d.y)),
                ),
        );
    }

    let mut profiles_col = div().flex().flex_col().gap(px(8.0));
    for (idx, p) in report.saved_profiles.iter().enumerate() {
        let p_apply = p.clone();
        let p_name = p.name.clone();
        let is_active = report.active_profile_name.as_deref() == Some(p.name.as_str());
        profiles_col = profiles_col.child(
            div()
                .p(px(9.0))
                .rounded(px(6.0))
                .bg(T::elevated())
                .border_1()
                .border_color(if is_active { T::accent() } else { T::border() })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(p.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(T::text_sec())
                                .child(format!(
                                    "{} display(s) · {} · Saved {}",
                                    p.expected_displays.len(),
                                    if p.expect_surround { "Surround" } else { "Extended" },
                                    p.saved_at
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            pill_btn(SharedString::from(format!("disp-sel-{idx}")), if is_active { "Active" } else { "Expect" }, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    {
                                        let mut s = this.backend.settings.write();
                                        s.active_display_profile = Some(p_name.clone());
                                        s.save();
                                    }
                                    this.backend.force_refresh_slow();
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn(SharedString::from(format!("disp-apply-{idx}")), "Apply", true)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    match nvidia_surround::apply_display_profile(&p_apply) {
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

    let mut issues_col = div().flex().flex_col().gap(px(6.0));
    if report.issues.is_empty() {
        issues_col = issues_col.child(
            div()
                .p(px(10.0))
                .rounded(px(6.0))
                .bg(T::ok_bg())
                .text_color(T::ok())
                .text_size(px(12.0))
                .child("✓ All detected monitors match expected resolution, refresh rate, and Surround topology."),
        );
    } else {
        for iss in &report.issues {
            issues_col = issues_col.child(
                div()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(T::warn_bg())
                    .text_color(T::warn())
                    .text_size(px(11.5))
                    .child(format!("▲ {iss}")),
            );
        }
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
                .p(px(16.0))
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
                    "Saved Display & Surround Profiles",
                    shell.edit_layout,
                    div().text_size(px(10.5)).text_color(T::muted()).child("Quick Switch"),
                    profiles_col,
                )))
                .child(div().flex_1().child(modular_card(
                    "Compliance Validation",
                    shell.edit_layout,
                    status_pill(report.compliant, "PASS", "FAIL"),
                    issues_col,
                ))),
        )
}

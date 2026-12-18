use crate::backend::config_timeline;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, sim_badge, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_timeline(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let tl = shell.backend.snapshot.read().timeline.clone();
    let filter = shell.timeline_filter.clone();

    let filters = ["ALL", "iRacing", "LMU", "R3E", "ACE", "ACR", "AMS2", "SimHub", "Marvin"];
    let mut filter_bar = div().flex().flex_wrap().gap(px(5.0));
    for f in filters {
        let active = filter == f;
        let count = if f == "ALL" {
            tl.targets.len()
        } else {
            tl.targets.iter().filter(|t| t.sim == f).count()
        };
        filter_bar = filter_bar.child(
            div()
                .id(SharedString::from(format!("tl-filter-{f}")))
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(5.0))
                .bg(if active { T::accent_bg() } else { T::surface() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .text_size(px(11.0))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .cursor_pointer()
                .child(format!("{f} ({count})"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.timeline_filter = f.to_string();
                    cx.notify();
                })),
        );
    }

    // Tracked files matrix (left)
    let mut target_rows = div().flex().flex_col().gap(px(6.0));
    for (idx, t) in tl
        .targets
        .iter()
        .filter(|t| filter == "ALL" || t.sim == filter)
        .enumerate()
    {
        let p_rev = t.full_path.to_string_lossy().to_string();
        let p_pin = p_rev.clone();
        target_rows = target_rows.child(
            div()
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(T::elevated())
                .border_1()
                .border_color(if t.drifted { T::warn() } else { T::border() })
                .border_l_2()
                .border_color(rgb(T::sim_color(&t.sim)))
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
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t.file_label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.0))
                                .text_color(T::muted())
                                .child(format!("SHA {}", t.current_hash)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(status_pill(!t.drifted, "CLEAN", "DRIFT"))
                        .child(
                            pill_btn(SharedString::from(format!("tl-pin-{idx}")), "Pin ★", false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    match config_timeline::pin_current_as_baseline(&p_pin) {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    this.backend.force_refresh_slow();
                                    cx.notify();
                                })),
                        )
                        .when(t.drifted, |d| {
                            d.child(
                                pill_btn(SharedString::from(format!("tl-rev-{idx}")), "Revert ↺", true)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match config_timeline::revert_to_baseline(&p_rev) {
                                            Ok(m) => this.backend.set_toast(m),
                                            Err(e) => this.backend.set_toast(e),
                                        }
                                        this.backend.force_refresh_slow();
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
        );
    }

    // Chronological event history (right)
    let mut events_col = div().flex().flex_col().gap(px(6.0));
    for ev in tl
        .events
        .iter()
        .filter(|e| filter == "ALL" || e.sim == filter)
        .take(20)
    {
        let ev_id = ev.id;
        let mut diff_chips = div().flex().flex_wrap().gap(px(4.0));
        for d in ev.diffs.iter().take(4) {
            diff_chips = diff_chips.child(
                div()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(4.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .text_size(px(10.0))
                    .text_color(T::warn())
                    .child(format!("{}: {} → {}", d.key, d.old_val, d.new_val)),
            );
        }

        events_col = events_col.child(
            div()
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(T::elevated())
                .border_1()
                .border_color(T::border())
                .border_l_2()
                .border_color(rgb(T::sim_color(&ev.sim)))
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
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(T::muted())
                                        .child(ev.timestamp.clone()),
                                )
                                .child(sim_badge(&ev.sim))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(ev.file_label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(T::text_sec())
                                        .child(ev.origin.clone()),
                                )
                                .child(
                                    pill_btn(SharedString::from(format!("tl-restore-{ev_id}")), "Restore", false)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            match config_timeline::restore_event_snapshot(ev_id) {
                                                Ok(m) => this.backend.set_toast(m),
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .when(!ev.diffs.is_empty(), |d| d.child(diff_chips)),
        );
    }

    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(filter_bar)
                .child(
                    pill_btn("tl-rescan", "↻ Rescan All Configs", true).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.backend.force_refresh_slow();
                            this.backend.set_toast("Rescanned all 6 sims + SimHub + Marvin configs");
                            cx.notify();
                        },
                    )),
                ),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(modular_card(
                    format!("Tracked Config Files ({})", tl.targets.len()),
                    shell.edit_layout,
                    status_pill(tl.drifted_count() == 0, "ALL CLEAN", &format!("{} DRIFT", tl.drifted_count())),
                    target_rows,
                )))
                .child(div().flex_1().child(modular_card(
                    "Chronological Config Change Timeline",
                    shell.edit_layout,
                    div()
                        .text_size(px(10.5))
                        .text_color(T::muted())
                        .child(format!("{} events", tl.events.len())),
                    events_col,
                ))),
        )
}

use crate::backend::config_timeline::{self, DiffLineKind, FullFileDiff};
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, sim_badge, status_pill};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_timeline(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let tl = shell.backend.snapshot.read().timeline.clone();
    let filter = shell.timeline_filter.clone();
    let drifted_total = tl.drifted_count();

    let filters = ["ALL", "iRacing", "LMU", "R3E", "ACE", "ACR", "AMS2", "SimHub", "Marvin"];
    let mut filter_bar = div().flex().flex_wrap().gap(px(5.0));
    for f in filters {
        let active = filter == f;
        let count = if f == "ALL" {
            tl.targets.len()
        } else {
            tl.targets.iter().filter(|t| t.sim == f).count()
        };
        let sim_drifts = if f == "ALL" {
            drifted_total
        } else {
            tl.targets.iter().filter(|t| t.sim == f && t.drifted).count()
        };
        filter_bar = filter_bar.child(
            div()
                .id(SharedString::from(format!("tl-filter-{f}")))
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(5.0))
                .bg(if active { T::accent_bg() } else { T::surface() })
                .border_1()
                .border_color(if sim_drifts > 0 && !active {
                    T::warn()
                } else if active {
                    T::accent()
                } else {
                    T::border()
                })
                .text_size(px(11.0))
                .text_color(if active {
                    T::accent()
                } else if sim_drifts > 0 {
                    T::warn()
                } else {
                    T::text_sec()
                })
                .cursor_pointer()
                .child(if sim_drifts > 0 {
                    format!("{f} ({count} · {sim_drifts} Δ)")
                } else {
                    format!("{f} ({count})")
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.timeline_filter = f.to_string();
                    cx.notify();
                })),
        );
    }

    // Determine active inspection subject (selected event > selected file > first drifted file > first visible file)
    let visible_targets: Vec<_> = tl
        .targets
        .iter()
        .filter(|t| filter == "ALL" || t.sim == filter)
        .collect();

    let active_event_id = shell.selected_diff_event;
    let active_target_path = if active_event_id.is_some() {
        None
    } else {
        shell
            .selected_diff_target
            .clone()
            .filter(|p| visible_targets.iter().any(|t| t.full_path.to_string_lossy() == p.as_str()))
            .or_else(|| {
                visible_targets
                    .iter()
                    .find(|t| t.drifted)
                    .or_else(|| visible_targets.first())
                    .map(|t| t.full_path.to_string_lossy().to_string())
            })
    };

    let inspected_diff: Option<FullFileDiff> = if let Some(ev_id) = active_event_id {
        config_timeline::load_event_diff(ev_id).ok()
    } else if let Some(ref path) = active_target_path {
        config_timeline::load_target_diff(path).ok()
    } else {
        None
    };

    // ===================== LEFT COLUMN: TRACKED CONFIG FILES =====================
    let mut target_rows = div().flex().flex_col().gap(px(6.0));
    for (idx, t) in visible_targets.iter().enumerate() {
        let p_str = t.full_path.to_string_lossy().to_string();
        let p_sel = p_str.clone();
        let p_rev = p_str.clone();
        let p_acc = p_str.clone();
        let is_selected = active_target_path.as_deref() == Some(p_str.as_str());

        let mut inline_diffs = div().flex().flex_wrap().gap(px(4.0)).pt(px(3.0));
        for d in t.drift_diffs.iter().take(3) {
            inline_diffs = inline_diffs.child(
                div()
                    .px(px(5.0))
                    .py(px(1.5))
                    .rounded(px(4.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::warn())
                    .text_size(px(9.5))
                    .text_color(T::warn())
                    .child(format!("{}: {} → {}", d.key, d.old_val, d.new_val)),
            );
        }

        target_rows = target_rows.child(
            div()
                .id(SharedString::from(format!("tl-target-row-{idx}")))
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(if is_selected { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if is_selected {
                    T::accent()
                } else if t.drifted {
                    T::warn()
                } else {
                    T::border()
                })
                .border_l_2()
                .border_color(rgb(T::sim_color(&t.sim)))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_diff_event = None;
                    this.selected_diff_target = Some(p_sel.clone());
                    cx.notify();
                }))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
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
                                                .text_color(T::text())
                                                .child(t.file_label.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(T::muted())
                                        .child(format!(
                                            "SHA {} · {:.1} KB · {} saved {}",
                                            t.current_hash,
                                            (t.current_size_bytes as f32) / 1024.0,
                                            t.snapshot_count,
                                            if t.snapshot_count == 1 { "copy" } else { "copies" }
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .flex_shrink_0()
                                .child(status_pill(
                                    !t.drifted,
                                    "CLEAN",
                                    &format!("{} Δ", t.drift_diffs.len().max(1)),
                                ))
                                .when(t.drifted, |d| {
                                    d.child(
                                        pill_btn(
                                            SharedString::from(format!("tl-acc-{idx}")),
                                            "✓ Accept",
                                            false,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            match config_timeline::pin_current_as_baseline(&p_acc) {
                                                Ok(m) => this.backend.set_toast(m),
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        pill_btn(
                                            SharedString::from(format!("tl-rev-{idx}")),
                                            "↺ Revert",
                                            true,
                                        )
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
                )
                .when(t.drifted && !t.drift_diffs.is_empty(), |d| d.child(inline_diffs)),
        );
    }

    // ===================== TOP RIGHT: FULL CONFIG DIFF & BASELINE INSPECTOR =====================
    let inspector_card = if let Some(diff) = inspected_diff {
        let p_acc = diff.full_path.clone();
        let p_rev = diff.full_path.clone();

        // Key-value comparison table (Previous Value vs New/Current Value)
        let mut kv_table = div().flex().flex_col().gap(px(3.0));
        if !diff.key_diffs.is_empty() {
            kv_table = kv_table.child(
                div()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(4.0))
                    .bg(T::surface())
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(T::muted())
                    .child(div().flex_1().child("SETTING KEY"))
                    .child(div().w(px(170.0)).child("PREVIOUS VALUE"))
                    .child(div().w(px(170.0)).child("NEW / CURRENT VALUE")),
            );
            for d in diff.key_diffs.iter().take(24) {
                kv_table = kv_table.child(
                    div()
                        .px(px(8.0))
                        .py(px(4.0))
                        .rounded(px(4.0))
                        .bg(T::well())
                        .border_1()
                        .border_color(T::border())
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
                                .child(d.key.clone()),
                        )
                        .child(
                            div()
                                .w(px(170.0))
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded(px(4.0))
                                .bg(rgba(0xEF444422))
                                .text_color(T::err())
                                .child(format!("− {}", d.old_val)),
                        )
                        .child(
                            div()
                                .w(px(170.0))
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded(px(4.0))
                                .bg(rgba(0x22C55E22))
                                .text_color(T::ok())
                                .child(format!("+ {}", d.new_val)),
                        ),
                );
            }
        }

        // Unified line-by-line diff (or archived baseline full-file preview when identical)
        let mut lines_box = div()
            .p(px(8.0))
            .rounded(px(6.0))
            .bg(T::well())
            .border_1()
            .border_color(T::border())
            .flex()
            .flex_col()
            .gap(px(2.0))
            .text_size(px(10.0));

        if !diff.identical && !diff.line_diffs.is_empty() {
            lines_box = lines_box.child(
                div()
                    .pb(px(4.0))
                    .mb(px(2.0))
                    .border_b_1()
                    .border_color(T::border())
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(T::text_sec())
                    .child(format!(
                        "Full-File Line Diff ({} line change(s) from archived snapshot)",
                        diff.line_diffs
                            .iter()
                            .filter(|l| l.kind != DiffLineKind::Context)
                            .count()
                    )),
            );
            for dl in diff.line_diffs.iter().take(48) {
                let (prefix, bg, fg) = match dl.kind {
                    DiffLineKind::Removed => ("−", rgba(0xEF444424), T::err()),
                    DiffLineKind::Added => ("+", rgba(0x22C55E24), T::ok()),
                    DiffLineKind::Context => (" ", T::well(), T::muted()),
                };
                let ln = match (dl.old_line, dl.new_line) {
                    (Some(o), Some(n)) => format!("{o:>4} {n:>4}"),
                    (Some(o), None) => format!("{o:>4}     "),
                    (None, Some(n)) => format!("     {n:>4}"),
                    _ => "         ".into(),
                };
                lines_box = lines_box.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded(px(3.0))
                        .bg(bg)
                        .flex()
                        .gap(px(8.0))
                        .child(div().text_color(T::muted()).child(ln))
                        .child(div().font_weight(FontWeight::BOLD).text_color(fg).child(prefix))
                        .child(div().flex_1().min_w_0().text_color(fg).child(dl.text.clone())),
                );
            }
        } else {
            lines_box = lines_box.child(
                div()
                    .pb(px(4.0))
                    .mb(px(2.0))
                    .border_b_1()
                    .border_color(T::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(T::ok())
                            .child("✓ File matches archived full baseline copy — showing saved snapshot preview:"),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(T::muted())
                            .child(diff.old_snapshot_file.clone()),
                    ),
            );
            for (ln, text) in diff.preview_lines.iter().take(18) {
                lines_box = lines_box.child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(div().w(px(32.0)).text_color(T::muted()).child(format!("{ln:>4}")))
                        .child(div().flex_1().min_w_0().text_color(T::text_sec()).child(text.clone())),
                );
            }
        }

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .when_some(active_event_id, |d, ev_id| {
                d.child(
                    pill_btn("diff-ack-ev", "✓ Accept Snapshot as Baseline", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            match config_timeline::acknowledge_event_as_baseline(ev_id) {
                                Ok(m) => this.backend.set_toast(m),
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    pill_btn("diff-rest-ev", "↺ Restore This Snapshot", true).on_click(cx.listener(
                        move |this, _, _, cx| {
                            match config_timeline::restore_event_snapshot(ev_id) {
                                Ok(m) => this.backend.set_toast(m),
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        },
                    )),
                )
            })
            .when(active_event_id.is_none(), |d| {
                let p_acc2 = p_acc.clone();
                let p_rev2 = p_rev.clone();
                d.child(
                    pill_btn("diff-accept-base", "✓ Accept Current as Baseline", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            match config_timeline::pin_current_as_baseline(&p_acc2) {
                                Ok(m) => this.backend.set_toast(m),
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        }),
                    ),
                )
                .when(!diff.identical, |d2| {
                    d2.child(
                        pill_btn("diff-revert-base", "↺ Revert to Baseline", true).on_click(
                            cx.listener(move |this, _, _, cx| {
                                match config_timeline::revert_to_baseline(&p_rev2) {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                this.backend.force_refresh_slow();
                                cx.notify();
                            }),
                        ),
                    )
                })
            });

        modular_card(
            format!("Full Config Diff Inspector — {}", diff.title),
            shell.edit_layout,
            header_actions,
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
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
                        .text_size(px(10.0))
                        .child(
                            div()
                                .text_color(T::text_sec())
                                .child(format!(
                                    "{} ({:.1} KB)  →  {} ({:.1} KB)",
                                    diff.old_label,
                                    (diff.old_size_bytes as f32) / 1024.0,
                                    diff.new_label,
                                    (diff.new_size_bytes as f32) / 1024.0
                                )),
                        )
                        .child(
                            div()
                                .text_color(T::muted())
                                .child(diff.full_path.clone()),
                        ),
                )
                .when(!diff.key_diffs.is_empty(), |d| d.child(kv_table))
                .child(lines_box),
        )
    } else {
        modular_card(
            "Full Config Diff Inspector",
            shell.edit_layout,
            status_pill(true, "READY", ""),
            div()
                .p(px(12.0))
                .text_size(px(11.5))
                .text_color(T::muted())
                .child("Click any tracked config file or timeline event to inspect its archived snapshot copy, previous values, and full line-by-line diff."),
        )
    };

    // ===================== BOTTOM RIGHT: CHRONOLOGICAL CHANGE TIMELINE =====================
    let mut events_col = div().flex().flex_col().gap(px(6.0));
    for ev in tl
        .events
        .iter()
        .filter(|e| filter == "ALL" || e.sim == filter)
        .take(24)
    {
        let ev_id = ev.id;
        let is_selected = active_event_id == Some(ev_id);
        let mut diff_chips = div().flex().flex_wrap().gap(px(4.0));
        for d in ev.diffs.iter().take(5) {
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

        let needs_ack = !ev.acknowledged
            && !ev.origin.contains("Baseline")
            && !ev.origin.contains("Revert");
        events_col = events_col.child(
            div()
                .id(SharedString::from(format!("tl-ev-row-{ev_id}")))
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(if is_selected { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if is_selected { T::accent() } else { T::border() })
                .border_l_2()
                .border_color(rgb(T::sim_color(&ev.sim)))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_diff_event = Some(ev_id);
                    cx.notify();
                }))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(T::muted())
                                        .child(ev.timestamp.clone()),
                                )
                                .child(sim_badge(&ev.sim))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(ev.file_label.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(if needs_ack { T::warn() } else { T::text_sec() })
                                        .child(ev.origin.clone()),
                                )
                                .when(needs_ack, |d| {
                                    d.child(
                                        pill_btn(
                                            SharedString::from(format!("tl-ack-{ev_id}")),
                                            "✓ Accept",
                                            false,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            match config_timeline::acknowledge_event_as_baseline(ev_id) {
                                                Ok(m) => this.backend.set_toast(m),
                                                Err(e) => this.backend.set_toast(e),
                                            }
                                            this.backend.force_refresh_slow();
                                            cx.notify();
                                        })),
                                    )
                                })
                                .child(
                                    pill_btn(
                                        SharedString::from(format!("tl-restore-{ev_id}")),
                                        "↺ Restore",
                                        false,
                                    )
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
                .gap(px(8.0))
                .child(filter_bar)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .flex_shrink_0()
                        .when(drifted_total > 0, |d| {
                            d.child(
                                pill_btn(
                                    "tl-accept-all",
                                    format!("✓ Accept All Drifts ({drifted_total})"),
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    match config_timeline::accept_all_drifted_baselines() {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    this.backend.force_refresh_slow();
                                    cx.notify();
                                })),
                            )
                        })
                        .child(
                            pill_btn("tl-open-snaps", "📁 Snapshots", false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    match config_timeline::open_snapshots_folder() {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            pill_btn("tl-rescan", "↻ Rescan", true).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.backend.force_refresh_slow();
                                    this.backend.set_toast("Rescanned all 6 sims + SimHub + Marvin configs");
                                    cx.notify();
                                },
                            )),
                        ),
                ),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(10.0))
                .child(div().w(px(450.0)).flex_shrink_0().child(modular_card(
                    format!("Tracked Config Files ({})", visible_targets.len()),
                    shell.edit_layout,
                    status_pill(
                        drifted_total == 0,
                        "ALL CLEAN",
                        &format!("{drifted_total} DRIFT"),
                    ),
                    target_rows,
                )))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(inspector_card)
                        .child(modular_card(
                            "Chronological Config Change Timeline (Click any event to diff)",
                            shell.edit_layout,
                            div()
                                .text_size(px(10.5))
                                .text_color(T::muted())
                                .child(format!("{} events", tl.events.len())),
                            events_col,
                        )),
                ),
        )
}

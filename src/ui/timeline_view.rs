use crate::backend::app_snapshots::{
    self, AppSnapshotDiff, MAX_DAILY_REVISIONS, SemanticKind, SnapshotKind,
};
use crate::backend::config_timeline::{self, DiffLineKind, FullFileDiff};
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::{PendingConfirm, RigmasterShell};
use crate::ui::{modular_card, pill_btn, sim_badge, status_pill};
use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Editor, Input};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

const CONSOLE_FONT: &str = "Consolas";

pub fn render_timeline(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let snap_read = shell.backend.snapshot.read();
    let tl = snap_read.timeline.clone();
    let app_snaps = snap_read.app_snapshots.clone();
    drop(snap_read);

    let mode_bar = div()
        .p(px(6.0))
        .rounded(px(9.0))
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
                .gap(px(6.0))
                .child(
                    pill_btn(
                        "tl-mode-sims",
                        format!("🎮 Game & Sim Configs ({})", tl.targets.len()),
                        shell.timeline_mode == 0,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.timeline_mode = 0;
                        cx.notify();
                    })),
                )
                .child(
                    pill_btn(
                        "tl-mode-app",
                        format!(
                            "🗄 Rigmaster App Snapshots ({} · {}/{} Daily)",
                            app_snaps.entries.len(),
                            app_snaps.daily_count,
                            MAX_DAILY_REVISIONS
                        ),
                        shell.timeline_mode == 1,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.timeline_mode = 1;
                        cx.notify();
                    })),
                ),
        )
        .child(
            div()
                .font_family(CONSOLE_FONT)
                .text_size(px(10.0))
                .text_color(T::muted())
                .child(format!(
                    "App Backups: {}",
                    app_snaps.root_dir.to_string_lossy()
                )),
        );

    if shell.timeline_mode == 1 {
        return div()
            .flex_1()
            .min_h_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(mode_bar)
            .child(render_app_snapshots_view(shell, &app_snaps, cx));
    }

    let filter = shell.timeline_filter.clone();
    let drifted_total = tl.drifted_count();
    let search_raw = shell.config_search_input.read(cx).value().to_string();
    let search_q = search_raw.trim().to_lowercase();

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

    // Active inspection subject (selected event > selected file > first drifted file > first visible file)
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

        let mut inline_diffs = div()
            .flex()
            .flex_wrap()
            .gap(px(4.0))
            .pt(px(3.0))
            .font_family(CONSOLE_FONT);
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
                    this.config_edit_mode = false;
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
                                        .font_family(CONSOLE_FONT)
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

    // ===================== TOP RIGHT: TERMINAL DIFF INSPECTOR & LIVE CONFIG EDITOR =====================
    let inspector_card = if let Some(diff) = inspected_diff {
        let p_acc = diff.full_path.clone();
        let p_rev = diff.full_path.clone();
        let p_edit = diff.full_path.clone();
        let live_text_for_edit = diff.live_text.clone();
        let in_edit_mode = shell.config_edit_mode
            && shell.editing_config_path.as_deref() == Some(diff.full_path.as_str());

        let header_actions = div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .when(!in_edit_mode, |d| {
                let p_edit2 = p_edit.clone();
                let txt2 = live_text_for_edit.clone();
                d.child(
                    pill_btn("diff-edit-open", "✎ Edit File", false).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.open_config_in_editor(&p_edit2, &txt2, window, cx);
                        },
                    )),
                )
            })
            .when(in_edit_mode, |d| {
                let p_save = diff.full_path.clone();
                let p_save_acc = diff.full_path.clone();
                d.child(
                    pill_btn("diff-save-file", "💾 Save File", true).on_click(cx.listener(
                        move |this, _, _, cx| {
                            let content = this.config_editor.read(cx).value().to_string();
                            match config_timeline::save_edited_config(&p_save, &content, false) {
                                Ok(m) => {
                                    this.config_edit_mode = false;
                                    this.selected_diff_event = None;
                                    this.selected_diff_target = Some(p_save.clone());
                                    this.backend.set_toast(m);
                                }
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        },
                    )),
                )
                .child(
                    pill_btn("diff-save-accept", "✓ Save & Accept Baseline", false).on_click(
                        cx.listener(move |this, _, _, cx| {
                            let content = this.config_editor.read(cx).value().to_string();
                            match config_timeline::save_edited_config(&p_save_acc, &content, true) {
                                Ok(m) => {
                                    this.config_edit_mode = false;
                                    this.selected_diff_event = None;
                                    this.selected_diff_target = Some(p_save_acc.clone());
                                    this.backend.set_toast(m);
                                }
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    pill_btn("diff-edit-cancel", "✕ Cancel", false).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.config_edit_mode = false;
                            cx.notify();
                        },
                    )),
                )
            })
            .when(!in_edit_mode && active_event_id.is_some(), |d| {
                let ev_id = active_event_id.unwrap_or(0);
                d.child(
                    pill_btn("diff-ack-ev", "✓ Accept as Baseline", false).on_click(cx.listener(
                        move |this, _, _, cx| {
                            match config_timeline::acknowledge_event_as_baseline(ev_id) {
                                Ok(m) => this.backend.set_toast(m),
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        },
                    )),
                )
                .child(
                    pill_btn("diff-rest-ev", "↺ Restore Snapshot", true).on_click(cx.listener(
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
            .when(!in_edit_mode && active_event_id.is_none(), |d| {
                let p_acc2 = p_acc.clone();
                let p_rev2 = p_rev.clone();
                d.child(
                    pill_btn("diff-accept-base", "✓ Accept Baseline", false).on_click(cx.listener(
                        move |this, _, _, cx| {
                            match config_timeline::pin_current_as_baseline(&p_acc2) {
                                Ok(m) => this.backend.set_toast(m),
                                Err(e) => this.backend.set_toast(e),
                            }
                            this.backend.force_refresh_slow();
                            cx.notify();
                        },
                    )),
                )
                .when(!diff.identical, |d2| {
                    d2.child(
                        pill_btn("diff-revert-base", "↺ Revert", true).on_click(cx.listener(
                            move |this, _, _, cx| {
                                match config_timeline::revert_to_baseline(&p_rev2) {
                                    Ok(m) => this.backend.set_toast(m),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                this.backend.force_refresh_slow();
                                cx.notify();
                            },
                        )),
                    )
                })
            });

        let body = if in_edit_mode {
            // LIVE EDITABLE TERMINAL CONFIG EDITOR (Consolas / Mono + Line Numbers + Ctrl+F Search/Replace)
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .bg(T::accent_bg())
                        .border_1()
                        .border_color(T::accent())
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.5))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::accent())
                                .child(format!(
                                    "✎ Editing live file: {}  (Ctrl+F to Find & Replace · Ctrl+Z Undo)",
                                    diff.file_label
                                )),
                        )
                        .child(
                            div()
                                .font_family(CONSOLE_FONT)
                                .text_size(px(9.5))
                                .text_color(T::text_sec())
                                .child(diff.full_path.clone()),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .rounded(px(6.0))
                        .bg(T::well())
                        .border_1()
                        .border_color(T::border())
                        .font_family(CONSOLE_FONT)
                        .text_size(px(11.5))
                        .child(Editor::new(&shell.config_editor).h(px(360.0)).bordered(false)),
                )
        } else {
            // TERMINAL-FONT SEARCHABLE DIFF VIEWER
            let filtered_kv: Vec<_> = diff
                .key_diffs
                .iter()
                .filter(|d| {
                    search_q.is_empty()
                        || d.key.to_lowercase().contains(&search_q)
                        || d.old_val.to_lowercase().contains(&search_q)
                        || d.new_val.to_lowercase().contains(&search_q)
                })
                .collect();

            let filtered_line_diffs: Vec<_> = diff
                .line_diffs
                .iter()
                .filter(|dl| search_q.is_empty() || dl.text.to_lowercase().contains(&search_q))
                .collect();

            let filtered_preview: Vec<_> = diff
                .preview_lines
                .iter()
                .filter(|(_, text)| search_q.is_empty() || text.to_lowercase().contains(&search_q))
                .collect();

            let match_badge = if !search_q.is_empty() {
                if !diff.identical {
                    format!(
                        "{} key(s) · {} diff line(s)",
                        filtered_kv.len(),
                        filtered_line_diffs.len()
                    )
                } else {
                    format!(
                        "{} / {} line(s) matched",
                        filtered_preview.len(),
                        diff.preview_lines.len()
                    )
                }
            } else {
                format!("{} total lines", diff.preview_lines.len())
            };

            let search_row = div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .font_family(CONSOLE_FONT)
                        .text_size(px(11.0))
                        .child(Input::new(&shell.config_search_input)),
                )
                .child(
                    div()
                        .px(px(7.0))
                        .py(px(4.0))
                        .rounded(px(4.0))
                        .bg(T::surface())
                        .border_1()
                        .border_color(T::border())
                        .font_family(CONSOLE_FONT)
                        .text_size(px(10.0))
                        .text_color(if !search_q.is_empty() { T::cyan() } else { T::muted() })
                        .child(match_badge),
                )
                .when(!search_q.is_empty(), |d| {
                    d.child(
                        pill_btn("diff-clear-search", "✕ Clear", false).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.config_search_input.update(cx, |inp, cx| {
                                    inp.set_value("", window, cx);
                                });
                                cx.notify();
                            },
                        )),
                    )
                });

            // Structured key-value comparison table in terminal monospace font
            let mut kv_table = div().flex().flex_col().gap(px(3.0)).font_family(CONSOLE_FONT);
            if !filtered_kv.is_empty() {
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
                        .child(div().w(px(175.0)).child("PREVIOUS VALUE"))
                        .child(div().w(px(175.0)).child("NEW / CURRENT VALUE")),
                );
                for d in filtered_kv.iter().take(32) {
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
                                    .w(px(175.0))
                                    .px(px(6.0))
                                    .py(px(1.5))
                                    .rounded(px(4.0))
                                    .bg(rgba(0xEF444422))
                                    .text_color(T::err())
                                    .child(format!("− {}", d.old_val)),
                            )
                            .child(
                                div()
                                    .w(px(175.0))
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

            // Terminal-font unified diff or searchable file preview
            let mut lines_box = div()
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(T::well())
                .border_1()
                .border_color(T::border())
                .font_family(CONSOLE_FONT)
                .flex()
                .flex_col()
                .gap(px(2.0))
                .text_size(px(10.5));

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
                            "Unified Console Diff ({} matching line(s) · Consolas)",
                            filtered_line_diffs.len()
                        )),
                );
                if filtered_line_diffs.is_empty() {
                    lines_box = lines_box.child(
                        div()
                            .py(px(8.0))
                            .text_color(T::muted())
                            .child(format!("No diff lines match \"{}\"", search_raw.trim())),
                    );
                } else {
                    for dl in filtered_line_diffs.iter().take(60) {
                        let (prefix, bg, fg) = match dl.kind {
                            DiffLineKind::Removed => ("-", rgba(0xEF444424), T::err()),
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
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::ok())
                                .child(if search_q.is_empty() {
                                    "✓ Matches archived baseline copy (search above or click ✎ Edit File):".into()
                                } else {
                                    format!(
                                        "🔍 Showing {} matching line(s) in {}:",
                                        filtered_preview.len(),
                                        diff.file_label
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(T::muted())
                                .child(diff.old_snapshot_file.clone()),
                        ),
                );
                if filtered_preview.is_empty() {
                    lines_box = lines_box.child(
                        div()
                            .py(px(8.0))
                            .text_color(T::muted())
                            .child(format!("No config lines match \"{}\"", search_raw.trim())),
                    );
                } else {
                    for (ln, text) in filtered_preview.iter().take(28) {
                        lines_box = lines_box.child(
                            div()
                                .px(px(4.0))
                                .py(px(1.0))
                                .rounded(px(3.0))
                                .bg(if !search_q.is_empty() { rgba(0x38BDF818) } else { T::well() })
                                .flex()
                                .gap(px(8.0))
                                .child(div().w(px(36.0)).text_color(T::muted()).child(format!("{ln:>4}")))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(if !search_q.is_empty() { T::text() } else { T::text_sec() })
                                        .child(text.clone()),
                                ),
                        );
                    }
                }
            }

            div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(search_row)
                .when(!filtered_kv.is_empty(), |d| d.child(kv_table))
                .child(lines_box)
        };

        modular_card(
            format!("Config Diff & Console Editor — {}", diff.title),
            shell.edit_layout,
            header_actions,
            div()
                .flex()
                .flex_col()
                .gap(px(7.0))
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border())
                        .font_family(CONSOLE_FONT)
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.0))
                        .child(
                            div()
                                .text_color(T::text_sec())
                                .child(format!(
                                    "{} ({:.1} KB)  ->  {} ({:.1} KB)",
                                    diff.old_label,
                                    (diff.old_size_bytes as f32) / 1024.0,
                                    diff.new_label,
                                    (diff.new_size_bytes as f32) / 1024.0
                                )),
                        )
                        .child(div().text_color(T::muted()).child(diff.full_path.clone())),
                )
                .child(body),
        )
    } else {
        modular_card(
            "Config Diff & Console Editor",
            shell.edit_layout,
            status_pill(true, "READY", ""),
            div()
                .p(px(12.0))
                .text_size(px(11.5))
                .text_color(T::muted())
                .child("Click any tracked config file or timeline event to search, diff, edit, and save."),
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
        let needs_ack = !ev.acknowledged
            && !ev.origin.contains("Baseline")
            && !ev.origin.contains("Revert");
        let mut diff_chips = div().flex().flex_wrap().gap(px(4.0)).font_family(CONSOLE_FONT);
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
                    .child(format!("{}: {} -> {}", d.key, d.old_val, d.new_val)),
            );
        }

        events_col = events_col.child(
            div()
                .id(SharedString::from(format!("tl-ev-row-{ev_id}")))
                .p(px(8.0))
                .rounded(px(6.0))
                .bg(if is_selected { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if is_selected {
                    T::accent()
                } else if needs_ack {
                    T::warn()
                } else {
                    T::border()
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_diff_event = Some(ev_id);
                    this.config_edit_mode = false;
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
                                        .font_family(CONSOLE_FONT)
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
        .child(mode_bar)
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
                .child(div().w(px(430.0)).flex_shrink_0().child(modular_card(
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

fn render_app_snapshots_view(
    shell: &RigmasterShell,
    inv: &app_snapshots::AppSnapshotInventory,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let filter = shell.app_snap_filter.as_str();
    let search_q = shell
        .config_search_input
        .read(cx)
        .value()
        .trim()
        .to_lowercase();

    let visible: Vec<&app_snapshots::AppSnapshotEntry> = inv
        .entries
        .iter()
        .filter(|e| match filter {
            "DAILY" => e.kind == SnapshotKind::Daily,
            "CHANGE" => e.kind == SnapshotKind::Change,
            "MANUAL" => e.kind == SnapshotKind::Manual,
            _ => true,
        })
        .collect();

    let selected_id = shell
        .selected_app_snap_id
        .clone()
        .filter(|id| visible.iter().any(|e| &e.id == id))
        .or_else(|| visible.first().map(|e| e.id.clone()));

    let mut filter_pills = div().flex().flex_wrap().gap(px(5.0));
    for (fk, flbl) in [
        ("ALL", format!("All ({})", inv.entries.len())),
        (
            "DAILY",
            format!("Daily ({}/{MAX_DAILY_REVISIONS})", inv.daily_count),
        ),
        ("CHANGE", format!("On-Change ({})", inv.change_count)),
        ("MANUAL", format!("Manual ({})", inv.manual_count)),
    ] {
        let on = filter == fk;
        let fk_s = fk.to_string();
        filter_pills = filter_pills.child(
            pill_btn(SharedString::from(format!("asnap-flt-{fk}")), flbl, on).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.app_snap_filter = fk_s.clone();
                    cx.notify();
                }),
            ),
        );
    }

    // Build chronological snapshot timeline cards (left column)
    let mut list_col = div().flex().flex_col().gap(px(6.0));
    if visible.is_empty() {
        list_col = list_col.child(
            div()
                .p(px(14.0))
                .rounded(px(8.0))
                .bg(T::elevated())
                .border_1()
                .border_color(T::border())
                .text_size(px(11.5))
                .text_color(T::muted())
                .child("No Rigmaster snapshots in this category yet. Click 'Snapshot Now' or change any setting."),
        );
    }
    for (idx, e) in visible.iter().enumerate() {
        let is_sel = selected_id.as_deref() == Some(e.id.as_str());
        let is_confirm_del = matches!(
            &shell.pending_confirm,
            Some(PendingConfirm::DeleteAppSnapshot { id, .. }) if id == &e.id
        );
        let is_confirm_res = matches!(
            &shell.pending_confirm,
            Some(PendingConfirm::RestoreAppSnapshot { id, .. }) if id == &e.id
        );
        let badge_col = match e.kind {
            SnapshotKind::Daily => T::cyan(),
            SnapshotKind::Change => T::warn(),
            SnapshotKind::Manual => T::ok(),
        };
        let id_sel = e.id.clone();
        let id_ask_res = e.id.clone();
        let lbl_ask_res = format!("{} ({})", e.created_at, e.kind.label());
        let id_yes_res = e.id.clone();
        let id_ask_del = e.id.clone();
        let lbl_ask_del = e.id.clone();
        let id_yes_del = e.id.clone();
        let kb = (e.size_bytes as f64 / 1024.0).max(0.1);

        list_col = list_col.child(
            div()
                .id(SharedString::from(format!("asnap-row-{idx}")))
                .p(px(9.0))
                .rounded(px(8.0))
                .bg(if is_confirm_del {
                    T::err_bg()
                } else if is_sel {
                    T::accent_bg()
                } else {
                    T::elevated()
                })
                .border_1()
                .border_color(if is_confirm_del {
                    T::err()
                } else if is_confirm_res {
                    T::warn()
                } else if is_sel {
                    T::accent()
                } else {
                    T::border()
                })
                .hover(|s| s.bg(if is_sel { T::accent_bg() } else { T::hover() }))
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.selected_app_snap_id = Some(id_sel.clone());
                    cx.notify();
                }))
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
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .rounded(px(4.0))
                                        .bg(T::surface())
                                        .border_1()
                                        .border_color(badge_col)
                                        .font_family(CONSOLE_FONT)
                                        .text_size(px(9.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(badge_col)
                                        .child(e.kind.label()),
                                )
                                .child(
                                    div()
                                        .font_family(CONSOLE_FONT)
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::text())
                                        .child(e.created_at.clone()),
                                ),
                        )
                        .child(
                            div()
                                .font_family(CONSOLE_FONT)
                                .text_size(px(9.5))
                                .text_color(T::muted())
                                .child(format!("v{} · {:.1} KB", e.app_version, kb)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(T::text_sec())
                        .child(e.summary.clone()),
                )
                .when(!is_confirm_del && !is_confirm_res, |d| {
                    d.child(
                        div()
                            .pt(px(2.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .font_family(CONSOLE_FONT)
                                    .text_size(px(9.0))
                                    .text_color(T::muted())
                                    .child(format!(
                                        "#{}",
                                        &e.fingerprint[..e.fingerprint.len().min(8)]
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("asnap-res-ask-{idx}")))
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .bg(T::surface())
                                            .border_1()
                                            .border_color(T::accent_border())
                                            .hover(|s| s.bg(T::accent_bg()))
                                            .font_family(CONSOLE_FONT)
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::accent())
                                            .cursor_pointer()
                                            .child("↺ Restore")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.pending_confirm =
                                                    Some(PendingConfirm::RestoreAppSnapshot {
                                                        id: id_ask_res.clone(),
                                                        label: lbl_ask_res.clone(),
                                                    });
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("asnap-del-ask-{idx}")))
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .bg(T::surface())
                                            .border_1()
                                            .border_color(T::border())
                                            .hover(|s| {
                                                s.bg(T::err_bg())
                                                    .border_color(T::err())
                                                    .text_color(T::err())
                                            })
                                            .font_family(CONSOLE_FONT)
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text_sec())
                                            .cursor_pointer()
                                            .child("✕ Remove")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.pending_confirm =
                                                    Some(PendingConfirm::DeleteAppSnapshot {
                                                        id: id_ask_del.clone(),
                                                        label: lbl_ask_del.clone(),
                                                    });
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                })
                // 2-step confirmation for Full Snapshot Restore
                .when(is_confirm_res, |d| {
                    d.child(
                        div()
                            .mt(px(4.0))
                            .pt(px(6.0))
                            .border_t_1()
                            .border_color(T::warn())
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::warn())
                                    .child("Restore full Rigmaster config? (A safety backup of live settings is saved first)"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("asnap-res-yes-{idx}")))
                                            .px(px(9.0))
                                            .py(px(3.0))
                                            .rounded(px(5.0))
                                            .bg(T::accent_cta())
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::cta_text())
                                            .cursor_pointer()
                                            .child("Confirm Full Restore")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.pending_confirm = None;
                                                this.backend.restore_app_snapshot(&id_yes_res);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("asnap-res-no-{idx}")))
                                            .px(px(8.0))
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
                                                cx.stop_propagation();
                                                this.pending_confirm = None;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                })
                // 2-step confirmation for Delete Snapshot
                .when(is_confirm_del, |d| {
                    d.child(
                        div()
                            .mt(px(4.0))
                            .pt(px(6.0))
                            .border_t_1()
                            .border_color(T::err())
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::err())
                                    .child(format!("Confirm permanently delete {}?", e.id)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("asnap-del-yes-{idx}")))
                                            .px(px(9.0))
                                            .py(px(3.0))
                                            .rounded(px(5.0))
                                            .bg(T::err())
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xFFFFFF))
                                            .cursor_pointer()
                                            .child("Confirm Delete")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.pending_confirm = None;
                                                this.backend.delete_app_snapshot(&id_yes_del);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("asnap-del-no-{idx}")))
                                            .px(px(8.0))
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
                                                cx.stop_propagation();
                                                this.pending_confirm = None;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                }),
        );
    }

    // Build right-side Diff Viewer (Diff vs Previous Snapshot OR Diff vs Current Live Config)
    let diff_opt: Option<AppSnapshotDiff> = selected_id.as_deref().and_then(|sel_id| {
        let sel_rec = app_snapshots::load_snapshot_by_id(sel_id).ok()?;
        if shell.app_snap_diff_vs_live {
            let live_val = serde_json::to_value(&*shell.backend.settings.read()).ok()?;
            Some(app_snapshots::compute_snapshot_diff(
                &format!("Snapshot {} ({})", sel_rec.created_at, sel_rec.kind.label()),
                &sel_rec.settings,
                "Current Live Rigmaster Config",
                &live_val,
            ))
        } else {
            // Find the next older entry in `inv.entries` (which is sorted newest-first)
            let pos = inv.entries.iter().position(|x| x.id == sel_id)?;
            if let Some(prev_entry) = inv.entries.get(pos + 1) {
                let prev_rec = app_snapshots::load_snapshot_by_id(&prev_entry.id).ok()?;
                Some(app_snapshots::compute_snapshot_diff(
                    &format!("Previous {} ({})", prev_rec.created_at, prev_rec.kind.label()),
                    &prev_rec.settings,
                    &format!("Selected {} ({})", sel_rec.created_at, sel_rec.kind.label()),
                    &sel_rec.settings,
                ))
            } else {
                // Oldest snapshot: compare against empty object to show full baseline contents
                Some(app_snapshots::compute_snapshot_diff(
                    "Initial Empty Baseline",
                    &serde_json::json!({}),
                    &format!("Baseline {} ({})", sel_rec.created_at, sel_rec.kind.label()),
                    &sel_rec.settings,
                ))
            }
        }
    });

    let diff_panel = if let Some(diff) = diff_opt {
        let mut sem_col = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .font_family(CONSOLE_FONT);
        let filtered_sem: Vec<_> = diff
            .semantic
            .iter()
            .filter(|s| {
                search_q.is_empty()
                    || s.path.to_lowercase().contains(&search_q)
                    || s.before.to_lowercase().contains(&search_q)
                    || s.after.to_lowercase().contains(&search_q)
            })
            .collect();

        if filtered_sem.is_empty() {
            sem_col = sem_col.child(
                div()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(T::ok_bg())
                    .text_size(px(11.0))
                    .text_color(T::ok())
                    .child(if diff.semantic.is_empty() {
                        "✓ Identical — 0 configuration differences between these revisions."
                    } else {
                        "No changed keys match the current search filter."
                    }),
            );
        } else {
            for s in filtered_sem.iter().take(60) {
                let (sym, bg, fg, detail) = match s.kind {
                    SemanticKind::Added => (
                        "+",
                        rgba(0x10B98122),
                        T::ok(),
                        format!("{} = {}", s.path, s.after),
                    ),
                    SemanticKind::Removed => (
                        "-",
                        rgba(0xEF444422),
                        T::err(),
                        format!("{} (was {})", s.path, s.before),
                    ),
                    SemanticKind::Modified => (
                        "~",
                        rgba(0xF59E0B22),
                        T::warn(),
                        format!("{}: {}  →  {}", s.path, s.before, s.after),
                    ),
                };
                sem_col = sem_col.child(
                    div()
                        .px(px(8.0))
                        .py(px(3.5))
                        .rounded(px(4.0))
                        .bg(bg)
                        .flex()
                        .items_start()
                        .gap(px(8.0))
                        .text_size(px(10.5))
                        .child(div().font_weight(FontWeight::BOLD).text_color(fg).child(sym))
                        .child(div().flex_1().min_w_0().text_color(T::text()).child(detail)),
                );
            }
        }

        // Console line-by-line unified diff (only showing changed + matching lines when huge, or all if small)
        let mut lines_col = div()
            .p(px(8.0))
            .rounded(px(6.0))
            .bg(T::well())
            .border_1()
            .border_color(T::border())
            .flex()
            .flex_col()
            .gap(px(1.0))
            .font_family(CONSOLE_FONT);

        let mut shown = 0usize;
        for ln in &diff.lines {
            let matches_search =
                search_q.is_empty() || ln.text.to_lowercase().contains(&search_q);
            if !matches_search {
                continue;
            }
            if search_q.is_empty() && ln.kind == DiffLineKind::Context && diff.lines.len() > 260 {
                continue;
            }
            if shown >= 240 {
                lines_col = lines_col.child(
                    div()
                        .pt(px(4.0))
                        .text_size(px(10.0))
                        .text_color(T::muted())
                        .child("… (use Search above to filter specific JSON keys or lines)"),
                );
                break;
            }
            let (prefix, bg, fg) = match ln.kind {
                DiffLineKind::Added => ("+", rgba(0x10B98120), T::ok()),
                DiffLineKind::Removed => ("-", rgba(0xEF444420), T::err()),
                DiffLineKind::Context => (" ", rgba(0x00000000), T::text_sec()),
            };
            let ln_no = ln
                .new_line
                .or(ln.old_line)
                .map(|n| format!("{n:>4}"))
                .unwrap_or_else(|| "    ".into());
            lines_col = lines_col.child(
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(3.0))
                    .bg(bg)
                    .flex()
                    .gap(px(8.0))
                    .text_size(px(10.5))
                    .child(div().text_color(T::muted()).child(ln_no))
                    .child(div().font_weight(FontWeight::BOLD).text_color(fg).child(prefix))
                    .child(div().flex_1().min_w_0().text_color(fg).child(ln.text.clone())),
            );
            shown += 1;
        }
        if shown == 0 {
            lines_col = lines_col.child(
                div()
                    .text_size(px(10.5))
                    .text_color(T::muted())
                    .child("No changed JSON lines to display."),
            );
        }

        modular_card(
            format!(
                "Snapshot Diff: {}  ⇄  {}",
                diff.left_label, diff.right_label
            ),
            shell.edit_layout,
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(
                    pill_btn(
                        "asnap-diff-prev",
                        "⇄ vs Previous",
                        !shell.app_snap_diff_vs_live,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.app_snap_diff_vs_live = false;
                        cx.notify();
                    })),
                )
                .child(
                    pill_btn(
                        "asnap-diff-live",
                        "⇄ vs Live Config",
                        shell.app_snap_diff_vs_live,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.app_snap_diff_vs_live = true;
                        cx.notify();
                    })),
                ),
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(div().flex_1().child(Input::new(&shell.config_search_input).small()))
                        .child(
                            div()
                                .font_family(CONSOLE_FONT)
                                .text_size(px(10.5))
                                .text_color(T::text_sec())
                                .child(format!(
                                    "{} key(s) · +{} / -{} lines",
                                    diff.semantic.len(),
                                    diff.added_lines,
                                    diff.removed_lines
                                )),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text_sec())
                        .child("Semantic Key Changes"),
                )
                .child(sem_col)
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text_sec())
                        .child("Unified JSON Line Diff (Consolas)"),
                )
                .child(lines_col),
        )
    } else {
        modular_card(
            "Snapshot Diff Viewer",
            shell.edit_layout,
            div(),
            div()
                .text_size(px(11.5))
                .text_color(T::muted())
                .child("Select any snapshot on the left to inspect key changes, diff against live settings, or restore."),
        )
    };

    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(filter_pills)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            pill_btn("asnap-take-now", "📸 Take Snapshot Now", true).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.backend.take_manual_app_snapshot(None);
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            pill_btn("asnap-open-dir", "📂 Open Documents\\RigMaster", false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.backend.open_app_snapshots_folder();
                                    cx.notify();
                                })),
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
                    format!(
                        "Rigmaster Full Config Timeline ({} revisions)",
                        visible.len()
                    ),
                    shell.edit_layout,
                    status_pill(
                        inv.daily_count > 0,
                        &format!("{}/{} DAILY", inv.daily_count, MAX_DAILY_REVISIONS),
                        "PENDING",
                    ),
                    list_col,
                )))
                .child(div().flex_1().min_w_0().child(diff_panel)),
        )
}

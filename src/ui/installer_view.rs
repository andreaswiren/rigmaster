use crate::backend::app_installer::{
    self, AppCategory, AppInstallState, CatalogApp, InstallMethod,
};
use crate::backend::system_health;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::{modular_card, pill_btn, status_pill};
use gpui_kit::*;

pub fn render_installer(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let inst = shell.backend.installer.read().clone();
    let snap = shell.backend.snapshot.read().clone();
    let global_checks = shell.backend.settings.read().global_app_checks.clone();
    let total_count = inst.apps.len();
    let installed_count = inst.apps.iter().filter(|a| a.installed).count();
    let missing_apps: Vec<CatalogApp> = inst.apps.iter().filter(|a| !a.installed).cloned().collect();
    let missing_count = missing_apps.len();
    let missing_ids: Vec<String> = missing_apps.iter().map(|a| a.id.clone()).collect();

    let selected_ids: Vec<String> = inst
        .apps
        .iter()
        .filter(|a| shell.installer_selected.contains(&a.id))
        .map(|a| a.id.clone())
        .collect();
    let selected_count = selected_ids.len();

    // Filter tabs: 0=All, 1=Missing, 2=SimCore, 3=Hardware, 4=Utilities
    let filters: [(u8, String); 5] = [
        (0, format!("All ({total_count})")),
        (1, format!("Missing ({missing_count})")),
        (2, "Sim Core".into()),
        (3, "Hardware".into()),
        (4, "Utilities".into()),
    ];
    let mut filter_bar = div().flex().flex_wrap().items_center().gap(px(5.0));
    for (idx, label) in filters {
        let active = shell.installer_filter == idx;
        filter_bar = filter_bar.child(
            div()
                .id(SharedString::from(format!("inst-flt-{idx}")))
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(5.0))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .hover(|s| s.bg(T::hover()))
                .text_size(px(11.0))
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                .text_color(if active { T::accent() } else { T::text_sec() })
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.installer_filter = idx;
                    cx.notify();
                })),
        );
    }

    let sel_missing_ids = missing_ids.clone();
    let install_missing_ids = missing_ids.clone();
    let install_selected_ids = selected_ids.clone();
    let busy = inst.busy;

    let action_bar = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(
            pill_btn(
                "inst-sel-missing",
                format!("☑ Select Missing ({missing_count})"),
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.installer_selected.clear();
                for id in &sel_missing_ids {
                    this.installer_selected.insert(id.clone());
                }
                cx.notify();
            })),
        )
        .child(
            pill_btn("inst-sel-clear", "Clear", false).on_click(cx.listener(|this, _, _, cx| {
                this.installer_selected.clear();
                cx.notify();
            })),
        )
        .child(
            pill_btn("inst-rescan", "↻ Rescan", false).on_click(cx.listener(|this, _, _, cx| {
                this.backend.rescan_installer();
                this.backend.set_toast("Rescanning installed sim-racing applications…");
                cx.notify();
            })),
        )
        .child(if selected_count > 0 {
            pill_btn(
                "inst-run-selected",
                if busy {
                    "⏳ Installing…".to_string()
                } else {
                    format!("⬇ Install Selected ({selected_count})")
                },
                true,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.backend.installer.read().busy {
                    this.backend.install_catalog_apps(install_selected_ids.clone());
                    cx.notify();
                }
            }))
        } else {
            pill_btn(
                "inst-run-missing",
                if busy {
                    "⏳ Installing…".to_string()
                } else {
                    format!("⬇ Install All Missing ({missing_count})")
                },
                true,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.backend.installer.read().busy {
                    this.backend.install_catalog_apps(install_missing_ids.clone());
                    cx.notify();
                }
            }))
        });

    // Filtered catalog cards arranged in crisp 2-column rows
    let visible_apps: Vec<CatalogApp> = inst
        .apps
        .iter()
        .filter(|a| match shell.installer_filter {
            1 => !a.installed,
            2 => a.category == AppCategory::SimCore,
            3 => a.category == AppCategory::Hardware,
            4 => a.category == AppCategory::Utilities,
            _ => true,
        })
        .cloned()
        .collect();

    let mut rows = div().flex().flex_col().gap(px(8.0));
    for chunk in visible_apps.chunks(2) {
        let mut row = div().flex().flex_row().items_stretch().gap(px(8.0));
        for app in chunk {
            let selected = shell.installer_selected.contains(&app.id);
            row = row.child(div().flex_1().min_w_0().child(render_app_card(app, selected, busy, cx)));
        }
        if chunk.len() == 1 {
            row = row.child(div().flex_1());
        }
        rows = rows.child(row);
    }

    if visible_apps.is_empty() {
        rows = rows.child(
            div()
                .p(px(24.0))
                .rounded(px(7.0))
                .bg(T::elevated())
                .border_1()
                .border_color(T::border())
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.5))
                .text_color(T::ok())
                .child("✓ All apps in this category are already installed!"),
        );
    }

    // Live installer terminal output log
    let log_card = modular_card(
        "Installer Console & Activity Log",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(status_pill(inst.winget_available, "WINGET READY", "WINGET MISSING"))
            .child(
                div()
                    .font_family("Consolas")
                    .text_size(px(10.0))
                    .text_color(T::text_sec())
                    .child(format!("{installed_count}/{total_count} installed")),
            ),
        {
            let mut log_box = div()
                .font_family("Consolas")
                .text_size(px(10.5))
                .p(px(8.0))
                .rounded(px(5.0))
                .bg(T::well())
                .border_1()
                .border_color(T::border())
                .flex()
                .flex_col()
                .gap(px(2.0));
            if inst.log_lines.is_empty() {
                log_box = log_box.child(
                    div().text_color(T::muted()).child(
                        "Select apps above and click Install — winget & GitHub apps auto-install; vendor portals open directly in your browser.",
                    ),
                );
            } else {
                for line in inst.log_lines.iter().rev().take(6).rev() {
                    let col = if line.contains("✓") {
                        T::ok()
                    } else if line.contains("✕") {
                        T::err()
                    } else if line.contains("⚠") {
                        T::warn()
                    } else if line.contains("▶") || line.contains("🌐") {
                        T::cyan()
                    } else {
                        T::text_sec()
                    };
                    log_box = log_box.child(div().text_color(col).child(line.clone()));
                }
            }
            log_box
        },
    );

    // ===================== GLOBAL HEALTH CHECKS — REQUIRED RUNNING APPS =====================
    let monitored_apps = snap.system.apps.clone();
    let checked_count = monitored_apps
        .iter()
        .filter(|a| {
            global_checks
                .get(&a.name)
                .copied()
                .unwrap_or(a.enabled)
        })
        .count();

    let mut global_app_rows = div().flex().flex_wrap().gap(px(6.0));
    for (a_idx, app) in monitored_apps.iter().enumerate() {
        let is_checked = global_checks
            .get(&app.name)
            .copied()
            .unwrap_or(app.enabled);
        let aname_toggle = app.name.clone();
        let app_start = app.clone();
        let app_stop = app.clone();
        let (st_lbl, st_col) = if app.is_healthy() {
            ("● RUNNING", T::ok())
        } else if app.running {
            ("▲ DEGRADED", T::warn())
        } else {
            ("○ STOPPED", T::muted())
        };
        global_app_rows = global_app_rows.child(
            div()
                .w(px(330.0))
                .p(px(8.0))
                .rounded(px(7.0))
                .bg(T::elevated())
                .border_1()
                .border_color(if is_checked && !app.is_healthy() {
                    T::warn()
                } else if is_checked {
                    T::accent_border()
                } else {
                    T::border()
                })
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::text())
                                .child(app.name.clone()),
                        )
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(9.5))
                                .text_color(st_col)
                                .child(format!("{st_lbl} · {}", app.process_name)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .flex_shrink_0()
                        .child(
                            pill_btn(
                                SharedString::from(format!("gchk-tog-{a_idx}")),
                                if is_checked { "✓ Global Check" } else { "○ Ignored" },
                                is_checked,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.backend
                                    .set_global_app_check(&aname_toggle, !is_checked);
                                cx.notify();
                            })),
                        )
                        .child(if app.running {
                            pill_btn(SharedString::from(format!("gchk-stop-{a_idx}")), "■", false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    match system_health::stop_app(&app_stop) {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    cx.notify();
                                }))
                        } else {
                            pill_btn(SharedString::from(format!("gchk-start-{a_idx}")), "▶", false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    match system_health::launch_app_minimized(
                                        &app_start.launch_path,
                                        &app_start.launch_args,
                                        &app_start.kill_match,
                                    ) {
                                        Ok(m) => this.backend.set_toast(m),
                                        Err(e) => this.backend.set_toast(e),
                                    }
                                    cx.notify();
                                }))
                        }),
                ),
        );
    }

    let global_checks_card = modular_card(
        "Global App Checks — Select Which Companion Processes Must Be Running",
        shell.edit_layout,
        status_pill(
            true,
            &format!("{checked_count}/{} CHECKED GLOBALLY", monitored_apps.len()),
            "",
        ),
        div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(T::text_sec())
                    .child("Disable global check on optional apps (e.g. Marvin AIRA) so they don't trigger Cockpit drifts or global Fix All — you can still require or force-stop them per game inside Game Profiles!"),
            )
            .child(global_app_rows),
    );

    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        // Global App Check configuration card
        .child(global_checks_card)
        // Header + bulk actions card
        .child(
            div()
                .p(px(10.0))
                .rounded(px(9.0))
                .bg(T::surface())
                .border_1()
                .border_color(T::border())
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(filter_bar)
                .child(action_bar),
        )
        // Catalog grid
        .child(rows)
        // Activity console
        .child(log_card)
}

fn render_app_card(
    app: &CatalogApp,
    selected: bool,
    busy: bool,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let app_id_chk = app.id.clone();
    let app_id_inst = app.id.clone();
    let url_open = app.download_url.clone();
    let app_name_url = app.name.clone();

    let short_url = app
        .download_url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .trim_end_matches('/')
        .to_string();

    let (status_text, status_fg, status_bg) = match &app.state {
        AppInstallState::Queued => ("◷ QUEUED".to_string(), T::warn(), T::warn_bg()),
        AppInstallState::Installing(msg) => (format!("⏳ {msg}"), T::cyan(), T::accent_bg()),
        AppInstallState::Done(_) => ("✓ DONE".to_string(), T::ok(), T::ok_bg()),
        AppInstallState::OpenedPage => ("🌐 PAGE OPENED".to_string(), T::cyan(), T::accent_bg()),
        AppInstallState::Failed(e) => (
            format!("✕ {}", e.chars().take(28).collect::<String>()),
            T::err(),
            T::err_bg(),
        ),
        AppInstallState::Idle => {
            if app.installed {
                let lbl = match &app.detected_version {
                    Some(v) if !v.is_empty() => format!("● INSTALLED · v{v}"),
                    _ => "● INSTALLED".into(),
                };
                (lbl, T::ok(), T::ok_bg())
            } else {
                ("○ MISSING".into(), T::warn(), T::warn_bg())
            }
        }
    };

    let install_btn_label = match (&app.installed, &app.method) {
        (false, InstallMethod::Winget { .. }) => "⬇ Install",
        (false, InstallMethod::GitHubLatest { .. }) => "⬇ Download & Install",
        (false, InstallMethod::DownloadPage) => "⬇ Get Installer",
        (true, InstallMethod::Winget { .. }) => "↻ Update",
        (true, InstallMethod::GitHubLatest { .. }) => "↻ Latest",
        (true, InstallMethod::DownloadPage) => "↻ Download",
    };

    let method_color = if app.method.is_automated() {
        T::cyan()
    } else {
        T::text_sec()
    };

    div()
        .h_full()
        .p(px(10.0))
        .rounded(px(8.0))
        .bg(T::surface())
        .border_1()
        .border_color(if selected {
            T::accent()
        } else if !app.installed {
            rgba(0xF59E0B44)
        } else {
            T::border()
        })
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(7.0))
        // Top row: checkbox + name + category + status pill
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
                        .child(
                            div()
                                .id(SharedString::from(format!("inst-chk-{}", app.id)))
                                .w(px(18.0))
                                .h(px(18.0))
                                .rounded(px(4.0))
                                .bg(if selected { T::accent_cta() } else { T::well() })
                                .border_1()
                                .border_color(if selected { T::accent() } else { T::border_strong() })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .child(if selected { "✓" } else { "" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.installer_selected.contains(&app_id_chk) {
                                        this.installer_selected.remove(&app_id_chk);
                                    } else {
                                        this.installer_selected.insert(app_id_chk.clone());
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text())
                                .child(app.name.clone()),
                        )
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(3.5))
                                .bg(T::elevated())
                                .text_size(px(9.5))
                                .text_color(T::muted())
                                .child(app.category.label()),
                        ),
                )
                .child(
                    div()
                        .px(px(6.5))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(status_bg)
                        .text_size(px(9.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(status_fg)
                        .child(status_text),
                ),
        )
        // Middle: description + clickable URL link text
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(T::text_sec())
                        .child(app.description.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(10.0))
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_color(method_color)
                                .child(app.method.badge()),
                        )
                        .child(div().text_color(T::muted()).child("·"))
                        .child(
                            div()
                                .id(SharedString::from(format!("inst-url-{}", app.id)))
                                .font_family("Consolas")
                                .text_color(T::cyan())
                                .hover(|s| s.text_color(T::accent()))
                                .cursor_pointer()
                                .child(format!("{short_url} ↗"))
                                .on_click(cx.listener({
                                    let u = url_open.clone();
                                    let nm = app_name_url.clone();
                                    move |this, _, _, cx| {
                                        match app_installer::open_download_url(&u) {
                                            Ok(_) => this
                                                .backend
                                                .set_toast(format!("Opened {nm} download page")),
                                            Err(e) => this.backend.set_toast(e),
                                        }
                                        cx.notify();
                                    }
                                })),
                        ),
                ),
        )
        // Footer buttons: Install/Update + Download Page
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .pt(px(2.0))
                .child(
                    div()
                        .font_family("Consolas")
                        .text_size(px(9.5))
                        .text_color(T::muted())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(
                            app.detected_path
                                .clone()
                                .unwrap_or_else(|| "Not detected on disk".into()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            pill_btn(
                                SharedString::from(format!("inst-link-{}", app.id)),
                                "🌐 Download Page",
                                false,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                match app_installer::open_download_url(&url_open) {
                                    Ok(_) => this
                                        .backend
                                        .set_toast(format!("Opened {app_name_url} download page")),
                                    Err(e) => this.backend.set_toast(e),
                                }
                                cx.notify();
                            })),
                        )
                        .child(
                            pill_btn(
                                SharedString::from(format!("inst-go-{}", app.id)),
                                install_btn_label,
                                !app.installed,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !busy && !this.backend.installer.read().busy {
                                    this.backend.install_catalog_apps(vec![app_id_inst.clone()]);
                                    cx.notify();
                                }
                            })),
                        ),
                ),
        )
}

use crate::backend::{autostart, paths, tray};
use crate::state::OsdPosition;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::osd_popup;
use crate::ui::{modular_card, pill_btn, status_pill};
use gpui_kit::*;

pub fn render_settings(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let sets = shell.backend.settings.read().clone();
    let snap = shell.backend.snapshot.read().clone();
    let autostart_on = autostart::is_autostart_enabled();
    let reg_cmd = autostart::autostart_command(sets.start_minimized);

    let startup_card = modular_card(
        "Windows Startup & System Tray",
        shell.edit_layout,
        status_pill(autostart_on, "AUTOSTART ON", "MANUAL"),
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(setting_toggle_row(
                "set-autostart",
                "Start Rigmaster with Windows",
                "Registers HKCU\\...\\CurrentVersion\\Run\\Rigmaster",
                autostart_on,
                cx.listener(move |this, _, _, cx| {
                    let min = this.backend.settings.read().start_minimized;
                    match autostart::set_autostart(!autostart_on, min) {
                        Ok(m) => this.backend.set_toast(m),
                        Err(e) => this.backend.set_toast(e),
                    }
                    cx.notify();
                }),
            ))
            .child(setting_toggle_row(
                "set-start-min",
                "Launch minimized to system tray",
                "Passes --minimized at Windows login so Rigmaster starts quietly in the tray",
                sets.start_minimized,
                cx.listener(move |this, _, _, cx| {
                    let new_min = {
                        let mut s = this.backend.settings.write();
                        s.start_minimized = !s.start_minimized;
                        s.save();
                        s.start_minimized
                    };
                    if autostart::is_autostart_enabled() {
                        let _ = autostart::set_autostart(true, new_min);
                    }
                    this.backend.set_toast(if new_min {
                        "Autostart will launch minimized to tray (--minimized)"
                    } else {
                        "Autostart will open full window"
                    });
                    cx.notify();
                }),
            ))
            .child(setting_toggle_row(
                "set-close-tray",
                "Close button (✕) minimizes to tray",
                "Keeps monitoring & Sound Overlay active in background; exit from tray menu or below",
                sets.close_to_tray,
                cx.listener(|this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.close_to_tray = !s.close_to_tray;
                    s.save();
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .p(px(8.0))
                    .rounded(px(5.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().text_size(px(10.0)).text_color(T::muted()).child("Windows Run Command"))
                    .child(div().text_size(px(10.5)).text_color(T::cyan()).child(reg_cmd)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .pt(px(4.0))
                    .child(
                        pill_btn("set-hide-tray", "Hide to System Tray Now", false).on_click(|_, _, _| {
                            tray::hide_main_window();
                        }),
                    )
                    .child(
                        pill_btn("set-quit-app", "Quit Rigmaster Completely", true).on_click(|_, _, _| {
                            std::process::exit(0);
                        }),
                    ),
            ),
    );

    let overlay_card = modular_card(
        "7.1 Transparent Sound Overlay Defaults",
        shell.edit_layout,
        status_pill(shell.has_overlay(), "HUD OPEN", "STANDBY"),
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(setting_toggle_row(
                "set-ov-compact",
                "Start Overlay in Compact Borderless Mode",
                "Shows only channel LED bars & device name (drag anywhere, double-click to expand)",
                sets.overlay.compact_mode,
                cx.listener(|this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.overlay.compact_mode = !s.overlay.compact_mode;
                    s.save();
                    cx.notify();
                }),
            ))
            .child(setting_toggle_row(
                "set-ov-db",
                "Display dBFS Readout (instead of %)",
                "Shows logarithmic -60..0 dBFS peak levels above each channel bar",
                sets.overlay.db_mode,
                cx.listener(|this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.overlay.db_mode = !s.overlay.db_mode;
                    s.save();
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .p(px(9.0))
                    .rounded(px(6.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child("Overlay Transparency / Opacity"))
                            .child(div().text_size(px(10.5)).text_color(T::text_sec()).child(format!(
                                "Current opacity: {}%",
                                (sets.overlay.opacity * 100.0).round() as i32
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(pill_btn("set-op-dn", "−10%", false).on_click(cx.listener(|this, _, _, cx| {
                                let mut s = this.backend.settings.write();
                                s.overlay.opacity = (s.overlay.opacity - 0.1).max(0.35);
                                s.save();
                                cx.notify();
                            })))
                            .child(pill_btn("set-op-up", "+10%", false).on_click(cx.listener(|this, _, _, cx| {
                                let mut s = this.backend.settings.write();
                                s.overlay.opacity = (s.overlay.opacity + 0.1).min(1.0);
                                s.save();
                                cx.notify();
                            }))),
                    ),
            )
            .child(
                pill_btn("set-toggle-hud", "◰ Toggle 7.1 Sound Overlay", true).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.toggle_sound_overlay(cx);
                    },
                )),
            ),
    );

    // Enumerate live connected displays for the OSD Target Screen selector
    let screen_choices = osd_popup::enumerate_screen_choices(&snap.displays.live_displays, cx);

    // Interactive 3x3 visual screen anchor grid (click any zone to place & preview live)
    let grid_rows: [[OsdPosition; 3]; 3] = [
        [OsdPosition::TopLeft, OsdPosition::TopCenter, OsdPosition::TopRight],
        [OsdPosition::MiddleLeft, OsdPosition::Center, OsdPosition::MiddleRight],
        [OsdPosition::BottomLeft, OsdPosition::BottomCenter, OsdPosition::BottomRight],
    ];
    let mut pos_grid = div()
        .w(px(210.0))
        .p(px(5.0))
        .rounded(px(7.0))
        .bg(T::well())
        .border_1()
        .border_color(T::border_strong())
        .flex()
        .flex_col()
        .gap(px(4.0));
    for (r_idx, row) in grid_rows.iter().enumerate() {
        let mut row_el = div().flex().gap(px(4.0));
        for (c_idx, &pos) in row.iter().enumerate() {
            let active = sets.osd.position == pos;
            row_el = row_el.child(
                div()
                    .id(SharedString::from(format!("set-osd-grid-{r_idx}-{c_idx}")))
                    .flex_1()
                    .h(px(24.0))
                    .rounded(px(4.0))
                    .bg(if active { T::accent_cta() } else { T::elevated() })
                    .border_1()
                    .border_color(if active { T::accent() } else { T::border() })
                    .hover(|s| s.bg(if active { rgb(0xF97316) } else { T::hover() }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                    .text_color(if active { rgb(0xFFFFFF) } else { T::text_sec() })
                    .cursor_pointer()
                    .child(pos.short_label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        {
                            let mut s = this.backend.settings.write();
                            s.osd.position = pos;
                            s.save();
                        }
                        this.backend.trigger_test_volume_osd();
                        cx.notify();
                    })),
            );
        }
        pos_grid = pos_grid.child(row_el);
    }

    // Target Display / Monitor picker pills
    let auto_selected = sets.osd.monitor_key.is_none();
    let mut screen_pills = div().flex().flex_wrap().gap(px(5.0)).child(
        div()
            .id("set-osd-mon-auto")
            .px(px(8.0))
            .py(px(5.0))
            .rounded(px(5.0))
            .bg(if auto_selected { T::accent_bg() } else { T::elevated() })
            .border_1()
            .border_color(if auto_selected { T::accent() } else { T::border() })
            .hover(|s| s.bg(T::hover()))
            .cursor_pointer()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if auto_selected { T::accent() } else { T::text() })
                    .child("★ Primary (Auto)"),
            )
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(T::muted())
                    .child("Follows Windows main screen"),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                {
                    let mut s = this.backend.settings.write();
                    s.osd.monitor_key = None;
                    s.save();
                }
                this.backend.trigger_test_volume_osd();
                cx.notify();
            })),
    );

    for (idx, sc) in screen_choices.iter().enumerate() {
        let selected = sets.osd.monitor_key.as_deref() == Some(sc.key.as_str());
        let key_clone = sc.key.clone();
        screen_pills = screen_pills.child(
            div()
                .id(SharedString::from(format!("set-osd-mon-{idx}")))
                .px(px(8.0))
                .py(px(5.0))
                .rounded(px(5.0))
                .bg(if selected { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if selected { T::accent() } else { T::border() })
                .hover(|s| s.bg(T::hover()))
                .cursor_pointer()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if selected { T::accent() } else { T::text() })
                        .child(sc.label.clone()),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(T::muted())
                        .child(sc.sub_label.clone()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.osd.monitor_key = Some(key_clone.clone());
                        s.save();
                    }
                    this.backend.trigger_test_volume_osd();
                    cx.notify();
                })),
        );
    }

    let osd_card = modular_card(
        "Live Change Notification Popup (OSD Overlay)",
        shell.edit_layout,
        status_pill(sets.osd.enabled, "OSD ACTIVE", "DISABLED"),
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            // Row 1: 3 compact toggles (Master, Fanatec, Volume)
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(div().flex_1().child(setting_toggle_row(
                        "set-osd-enabled",
                        "Enable OSD Popup",
                        "Click-through & non-focus-stealing",
                        sets.osd.enabled,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.osd.enabled = !s.osd.enabled;
                            s.save();
                            cx.notify();
                        }),
                    )))
                    .child(div().flex_1().child(setting_toggle_row(
                        "set-osd-fanatec",
                        "Fanatec Tuning",
                        "FF, BRF, NDP, SEN, slots & all 20 params",
                        sets.osd.show_fanatec,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.osd.show_fanatec = !s.osd.show_fanatec;
                            s.save();
                            cx.notify();
                        }),
                    )))
                    .child(div().flex_1().child(setting_toggle_row(
                        "set-osd-volume",
                        "Volume & Devices",
                        "Shows exact Windows / Sonar device & %",
                        sets.osd.show_volume,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.osd.show_volume = !s.osd.show_volume;
                            s.save();
                            cx.notify();
                        }),
                    ))),
            )
            // Row 2: Visual 3x3 Screen Position Grid + Target Screen / Monitor Picker
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .items_stretch()
                    // Left: 3x3 Screen Position Grid + Margin & Hold
                    .child(
                        div()
                            .p(px(9.0))
                            .rounded(px(6.0))
                            .bg(T::elevated())
                            .border_1()
                            .border_color(T::border())
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(pos_grid)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text())
                                            .child(format!("Anchor: {}", sets.osd.position.label())),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(T::text_sec())
                                            .child("Click any zone to place & preview"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .pt(px(2.0))
                                            .child(
                                                pill_btn("set-osd-m-dn", "Margin −", false).on_click(
                                                    cx.listener(|this, _, _, cx| {
                                                        {
                                                            let mut s = this.backend.settings.write();
                                                            s.osd.margin_px = s.osd.margin_px.saturating_sub(16).max(12);
                                                            s.save();
                                                        }
                                                        this.backend.trigger_test_volume_osd();
                                                        cx.notify();
                                                    }),
                                                ),
                                            )
                                            .child(
                                                div()
                                                    .font_family("Consolas")
                                                    .text_size(px(10.5))
                                                    .text_color(T::cyan())
                                                    .child(format!("{}px", sets.osd.margin_px)),
                                            )
                                            .child(
                                                pill_btn("set-osd-m-up", "+", false).on_click(
                                                    cx.listener(|this, _, _, cx| {
                                                        {
                                                            let mut s = this.backend.settings.write();
                                                            s.osd.margin_px = (s.osd.margin_px + 16).min(240);
                                                            s.save();
                                                        }
                                                        this.backend.trigger_test_volume_osd();
                                                        cx.notify();
                                                    }),
                                                ),
                                            )
                                            .child(
                                                pill_btn(
                                                    "set-osd-dur",
                                                    format!("Hold: {:.1}s", sets.osd.duration_ms as f32 / 1000.0),
                                                    false,
                                                )
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let mut s = this.backend.settings.write();
                                                    s.osd.duration_ms = match s.osd.duration_ms {
                                                        d if d < 2000 => 2400,
                                                        d if d < 3500 => 4000,
                                                        _ => 1500,
                                                    };
                                                    s.save();
                                                    cx.notify();
                                                })),
                                            ),
                                    ),
                            ),
                    )
                    // Right: Target Display Selector + Preview Buttons
                    .child(
                        div()
                            .flex_1()
                            .p(px(9.0))
                            .rounded(px(6.0))
                            .bg(T::elevated())
                            .border_1()
                            .border_color(T::border())
                            .flex()
                            .flex_col()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(T::text())
                                                    .child(format!(
                                                        "Target Screen ({} detected)",
                                                        screen_choices.len()
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .gap(px(5.0))
                                                    .child(
                                                        pill_btn("set-osd-test-fan", "◎ Test Fanatec", false)
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.backend.trigger_test_fanatec_osd();
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        pill_btn("set-osd-test-vol", "♪ Test Volume", true)
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.backend.trigger_test_volume_osd();
                                                                cx.notify();
                                                            })),
                                                    ),
                                            ),
                                    )
                                    .child(screen_pills),
                            ),
                    ),
            ),
    );

    let data_dir = paths::app_data_dir().to_string_lossy().to_string();
    let marvin_path = snap
        .marvin
        .settings_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "Not found".into());
    let shaker_info = snap
        .simhub
        .shaker_device_name
        .clone()
        .unwrap_or_else(|| "Not detected".into());

    let paths_card = modular_card(
        "Detected Paths, Storage & Diagnostics",
        shell.edit_layout,
        div().text_size(px(10.5)).text_color(T::muted()).child("v2.11.0 · Rust GPUI"),
        div()
            .flex()
            .flex_col()
            .gap(px(7.0))
            .text_size(px(11.0))
            .child(path_row("Rigmaster Config & Snapshots", &data_dir))
            .child(path_row("Marvin's AIRA Settings.xml", &marvin_path))
            .child(path_row("SimHub ShakeIt Shaker Output", &shaker_info))
            .child(path_row(
                "Tracked Config Files",
                &format!("{} files across iRacing, LMU, R3E, ACE, ACR, AMS2, SimHub & Marvin", snap.timeline.targets.len()),
            ))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .pt(px(4.0))
                    .child(pill_btn("set-open-data", "Open %APPDATA%\\Rigmaster", false).on_click(
                        move |_, _, _| {
                            let _ = std::process::Command::new("explorer").arg(&data_dir).spawn();
                        },
                    ))
                    .child(pill_btn("set-rezero-hw", "⌖ Zero Rest Hardware Axes", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.backend.request_recalibrate_hw();
                            cx.notify();
                        }),
                    ))
                    .child(pill_btn("set-rescan", "↻ Rescan Everything", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.backend.force_refresh_slow();
                            this.backend.set_toast("Triggered full health, display & config rescan");
                            cx.notify();
                        }),
                    )),
            ),
    );

    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_stretch()
                .gap(px(10.0))
                .child(div().flex_1().child(startup_card))
                .child(div().flex_1().child(overlay_card)),
        )
        .child(osd_card)
        .child(paths_card)
}

fn setting_toggle_row(
    id: &'static str,
    title: &str,
    desc: &str,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .p(px(9.0))
        .rounded(px(6.0))
        .bg(T::elevated())
        .border_1()
        .border_color(if enabled { T::accent_border() } else { T::border() })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(T::text())
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(T::text_sec())
                        .child(desc.to_string()),
                ),
        )
        .child(
            div()
                .id(id)
                .px(px(12.0))
                .py(px(5.0))
                .rounded(px(5.0))
                .bg(if enabled { T::accent_cta() } else { T::surface() })
                .border_1()
                .border_color(if enabled { T::accent() } else { T::border_strong() })
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .text_color(if enabled { rgb(0xFFFFFF) } else { T::text_sec() })
                .cursor_pointer()
                .child(if enabled { "ON" } else { "OFF" })
                .on_click(on_click),
        )
}

fn path_row(label: &str, val: &str) -> Div {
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
        .gap(px(12.0))
        .child(div().text_color(T::text_sec()).child(label.to_string()))
        .child(div().text_color(T::text()).child(val.to_string()))
}

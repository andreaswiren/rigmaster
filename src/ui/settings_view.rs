use crate::backend::autostart::{self, StartupMode};
use crate::backend::fanatec_hid_tuning::slot_index_to_label;
use crate::backend::iracing_quickrace::{
    GameProfileConfig, detect_iracing_ui_exe, scan_iracing_ai_presets,
};
use crate::backend::rig_controller::{BigScreenMinimizeAction, RigControllerConfig, vk_name};
use crate::backend::social_status::{DiscordStatus, SteamStatus};
use crate::backend::{paths, tray};
use crate::state::OsdPosition;
use crate::theme::{PitwallTheme as T, ThemePreset};
use crate::ui::app_shell::RigmasterShell;
use crate::ui::osd_popup;
use crate::ui::{modular_card, pill_btn, status_pill};
use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub fn render_settings(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let sets = shell.backend.settings.read().clone();
    let snap = shell.backend.snapshot.read().clone();
    let autostart_on = autostart::is_autostart_enabled();
    let reg_cmd = autostart::autostart_command_for_mode(sets.startup_mode);

    let mut startup_mode_pills = div().flex().flex_wrap().gap(px(5.0));
    for &mode in StartupMode::all() {
        let active = sets.startup_mode == mode;
        startup_mode_pills = startup_mode_pills.child(
            div()
                .id(SharedString::from(format!("set-smode-{:?}", mode)))
                .px(px(9.0))
                .py(px(5.0))
                .rounded(px(7.0))
                .bg(if active { T::accent_cta() } else { T::surface() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border_strong() })
                .text_size(px(10.5))
                .font_weight(FontWeight::BOLD)
                .text_color(if active { T::cta_text() } else { T::text_sec() })
                .cursor_pointer()
                .child(mode.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.startup_mode = mode;
                        s.start_minimized = mode == StartupMode::MinimizedToTray;
                        s.save();
                    }
                    if autostart::is_autostart_enabled() {
                        match autostart::set_autostart_mode(true, mode) {
                            Ok(m) => this.backend.set_toast(m),
                            Err(e) => this.backend.set_toast(e),
                        }
                    } else {
                        this.backend.set_toast(format!("Startup mode set to {}", mode.label()));
                    }
                    cx.notify();
                })),
        );
    }

    let startup_card = modular_card(
        "Windows Startup, Autostart Mode & System Tray",
        shell.edit_layout,
        status_pill(autostart_on, "AUTOSTART ON", "MANUAL"),
        div()
            .flex()
            .flex_col()
            .gap(px(9.0))
            .child(setting_toggle_row(
                "set-autostart",
                "Start Rigmaster with Windows",
                "Registers HKCU\\...\\CurrentVersion\\Run\\Rigmaster using the startup mode below",
                autostart_on,
                cx.listener(move |this, _, _, cx| {
                    let mode = this.backend.settings.read().startup_mode;
                    match autostart::set_autostart_mode(!autostart_on, mode) {
                        Ok(m) => this.backend.set_toast(m),
                        Err(e) => this.backend.set_toast(e),
                    }
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .p(px(9.0))
                    .rounded(px(7.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(T::text())
                            .child("Windows Login Startup Mode (Supports Fullscreen Big Screen)"),
                    )
                    .child(startup_mode_pills),
            )
            .child(setting_toggle_row(
                "set-close-tray",
                "Close button (✕) minimizes to tray",
                "Keeps monitoring, Watchdog & Pitwall HUD active in background",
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
                    .rounded(px(6.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().text_size(px(10.0)).text_color(T::muted()).child("Windows Run Command"))
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(10.0))
                            .text_color(T::cyan())
                            .child(reg_cmd),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .pt(px(2.0))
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
                        "Volume & Mute",
                        "Shows exact Windows / Sonar device & %",
                        sets.osd.show_volume,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.osd.show_volume = !s.osd.show_volume;
                            s.save();
                            cx.notify();
                        }),
                    )))
                    .child(div().flex_1().child(setting_toggle_row(
                        "set-osd-audio-dev",
                        "Audio Devices",
                        "Default output/mic, Sonar routing & plug/unplug",
                        sets.osd.show_audio_device,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.osd.show_audio_device = !s.osd.show_audio_device;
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
                                                        pill_btn("set-osd-test-vol", "♪ Test Volume", false)
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.backend.trigger_test_volume_osd();
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        pill_btn("set-osd-test-dev", "⇄ Test Device", true)
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.backend.trigger_test_audio_device_osd();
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

    // ===================== BRANDING & THEME ENGINE STUDIO CARD (10 MODERN THEMES) =====================
    let all_presets = ThemePreset::all();
    let mut theme_rows = div().flex().flex_col().gap(px(6.0));
    for chunk in all_presets.chunks(5) {
        let mut row = div().flex().gap(px(6.0));
        for &preset in chunk {
            let active = sets.brand.preset == preset && sets.brand.custom_accent_hex.is_none();
            let pal = preset.palette();
            row = row.child(
                div()
                    .id(SharedString::from(format!("set-theme-{:?}", preset)))
                    .flex_1()
                    .min_w_0()
                    .px(px(9.0))
                    .py(px(7.0))
                    .rounded(px(9.0))
                    .bg(if active { T::accent_bg() } else { T::elevated() })
                    .border_1()
                    .border_color(if active { T::accent() } else { T::border() })
                    .hover(|s| s.bg(T::hover()).border_color(T::accent_border()))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if active { T::accent() } else { T::text() })
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(preset.label()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.5))
                                    .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(rgb(pal.bg)).border_1().border_color(T::border_strong()))
                                    .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(rgb(pal.surface)).border_1().border_color(T::border_strong()))
                                    .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(rgb(pal.accent)))
                                    .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(rgb(pal.ok))),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(9.5))
                            .text_color(T::muted())
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(preset.subtitle()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut b = this.backend.settings.read().brand.clone();
                        b.preset = preset;
                        b.custom_accent_hex = None;
                        b.custom_cta_hex = None;
                        this.backend.apply_and_save_brand(b);
                        this.backend.set_toast(format!("Applied theme: {}", preset.label()));
                        cx.notify();
                    })),
            );
        }
        theme_rows = theme_rows.child(row);
    }

    let swatches: [(&str, Option<u32>); 7] = [
        ("Theme Default", None),
        ("Taycan Cyan", Some(0x38BDF8)),
        ("Porsche Orange", Some(0xFF5500)),
        ("GT7 Gold", Some(0xE5B869)),
        ("F1 Lime", Some(0xC4F82A)),
        ("Scuderia Red", Some(0xEF4444)),
        ("AMR Emerald", Some(0x10B981)),
    ];
    let mut swatch_row = div().flex().flex_wrap().items_center().gap(px(5.0));
    for (idx, (lbl, hex_opt)) in swatches.iter().enumerate() {
        let active = sets.brand.custom_accent_hex == *hex_opt;
        let hex_val = *hex_opt;
        swatch_row = swatch_row.child(
            div()
                .id(SharedString::from(format!("set-swatch-{idx}")))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(999.0))
                .bg(if active { T::accent_bg() } else { T::well() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(10.0))
                .text_color(T::text())
                .child(
                    div()
                        .w(px(8.0))
                        .h(px(8.0))
                        .rounded_full()
                        .bg(rgb(hex_val.unwrap_or_else(|| sets.brand.preset.palette().accent))),
                )
                .child(*lbl)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut b = this.backend.settings.read().brand.clone();
                    b.custom_accent_hex = hex_val;
                    b.custom_cta_hex = hex_val;
                    this.backend.apply_and_save_brand(b);
                    cx.notify();
                })),
        );
    }

    let brand_card = modular_card(
        "White-Label Branding & Live Theme Engine (10 Modern Themes + Custom Pack)",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(pill_btn("set-theme-export", "Export Theme JSON", false).on_click(cx.listener(
                |this, _, _, cx| {
                    match this.backend.export_theme_pack() {
                        Ok(m) => this.backend.set_toast(m),
                        Err(e) => this.backend.set_toast(e),
                    }
                    cx.notify();
                },
            )))
            .child(pill_btn("set-theme-import", "Import Theme JSON", false).on_click(cx.listener(
                |this, _, _, cx| {
                    match this.backend.import_theme_pack() {
                        Ok(m) => this.backend.set_toast(m),
                        Err(e) => this.backend.set_toast(e),
                    }
                    cx.notify();
                },
            ))),
        div()
            .flex()
            .flex_col()
            .gap(px(9.0))
            .child(theme_rows)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(220.0))
                            .child(Input::new(&shell.brand_name_input).small()),
                    )
                    .child(
                        div()
                            .w(px(260.0))
                            .child(Input::new(&shell.brand_tagline_input).small()),
                    )
                    .child(pill_btn("set-brand-apply", "✓ Apply Brand Name & Tagline", true).on_click(
                        cx.listener(|this, _, _, cx| {
                            let nm = this.brand_name_input.read(cx).value().trim().to_string();
                            let tg = this.brand_tagline_input.read(cx).value().trim().to_string();
                            let mut b = this.backend.settings.read().brand.clone();
                            if !nm.is_empty() {
                                b.brand_monogram = nm.chars().next().unwrap_or('R').to_uppercase().to_string();
                                b.brand_name = nm;
                            }
                            if !tg.is_empty() {
                                b.brand_tagline = tg;
                            }
                            this.backend.apply_and_save_brand(b);
                            this.backend.set_toast("Updated custom cockpit branding ✓");
                            cx.notify();
                        }),
                    )),
            )
            .child(swatch_row),
    );

    // ===================== GAME PROFILES, NATIVE iRACING LAUNCHER & QUICK AI RACE CARD =====================
    let gp_card = {
        let sel_sim = shell.selected_game_profile.clone();
        let prof = sets
            .game_profiles
            .get(&sel_sim)
            .cloned()
            .unwrap_or_else(|| GameProfileConfig::default_for(&sel_sim));
        let learn_qr_hid = shell.qr_watcher.is_learning_hid(&sel_sim);
        let learn_qr_key = shell.qr_watcher.is_learning_key(&sel_sim);
        let qr_hid_lbl = prof
            .quick_race_hid
            .as_ref()
            .map(|b| b.short_label())
            .unwrap_or_else(|| "Unbound".into());
        let qr_vk_lbl = prof
            .quick_race_vk
            .map(vk_name)
            .unwrap_or_else(|| "Unbound".into());
        let detected_iracing = detect_iracing_ui_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "Not found".into());
        let is_iracing = sel_sim == "iracing";
        let overlay_open = shell.launcher_overlay_window.is_some();

        let sim_tabs_list: &[(&str, &str)] = &[
            ("iracing", "iRacing"),
            ("lmu", "Le Mans Ultimate"),
            ("r3e", "RaceRoom"),
            ("ace", "Assetto Corsa Evo"),
            ("acr", "Assetto Corsa Rally"),
            ("ams2", "Automobilista 2"),
        ];
        let mut sim_tabs = div().flex().flex_wrap().gap(px(5.0));
        for &(sid, sname) in sim_tabs_list {
            let active = sel_sim == sid;
            let sid_owned = sid.to_string();
            sim_tabs = sim_tabs.child(
                pill_btn(SharedString::from(format!("gp-tab-{sid}")), sname, active).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.selected_game_profile = sid_owned.clone();
                        this.qr_watcher.cancel_learn();
                        cx.notify();
                    }),
                ),
            );
        }

        let mut dd2_slot_pills = div().flex().flex_wrap().gap(px(4.0));
        for s_idx in 1u8..=6 {
            let active = prof.default_dd2_slot == s_idx;
            let s_lbl = slot_index_to_label(s_idx);
            let sid = sel_sim.clone();
            dd2_slot_pills = dd2_slot_pills.child(
                pill_btn(
                    SharedString::from(format!("gp-slot-{s_idx}")),
                    s_lbl,
                    active,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    if let Some(p) = s.game_profiles.get_mut(&sid) {
                        p.default_dd2_slot = s_idx;
                    }
                    s.save();
                    cx.notify();
                })),
            );
        }

        let mut qr_quick_keys = div().flex().items_center().gap(px(4.0));
        for (vk, lbl) in [(0x74u32, "F5"), (0x75, "F6"), (0x76, "F7"), (0x77, "F8")] {
            let active = prof.quick_race_vk == Some(vk);
            let sid = sel_sim.clone();
            qr_quick_keys = qr_quick_keys.child(
                pill_btn(SharedString::from(format!("gp-qr-vk-{vk}")), lbl, active).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.qr_watcher.cancel_learn();
                        let mut s = this.backend.settings.write();
                        if let Some(p) = s.game_profiles.get_mut(&sid) {
                            p.quick_race_vk = Some(vk);
                        }
                        s.save();
                        this.backend
                            .set_toast(format!("Bound {sid} Quick AI Race hotkey → {lbl}"));
                        cx.notify();
                    }),
                ),
            );
        }

        let mut ai_preset_pills = div().flex().flex_wrap().gap(px(4.0));
        for (idx, preset) in shell.cached_iracing_ai_presets.iter().take(10).enumerate() {
            let active = prof.ai_preset_name == *preset;
            let pname = preset.clone();
            let sid = sel_sim.clone();
            ai_preset_pills = ai_preset_pills.child(
                pill_btn(
                    SharedString::from(format!("gp-ai-pre-{idx}")),
                    pname.clone(),
                    active,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    if let Some(p) = s.game_profiles.get_mut(&sid) {
                        p.ai_preset_name = pname.clone();
                    }
                    s.save();
                    cx.notify();
                })),
            );
        }

        let sid_ov = sel_sim.clone();
        let sid_bind_hid = sel_sim.clone();
        let sid_clr_hid = sel_sim.clone();
        let sid_bind_key = sel_sim.clone();
        let sid_clr_key = sel_sim.clone();
        let sid_rec_step = sel_sim.clone();
        let sid_add_step = sel_sim.clone();
        let sid_test_step = sel_sim.clone();
        let sid_clr_step = sel_sim.clone();
        let sid_launch = sel_sim.clone();
        let step_count = prof.custom_click_steps.len();
        let qr_rec = shell.backend.quick_race_record.read().clone();
        let is_rec_this = qr_rec.recording && qr_rec.sim_id == sel_sim;

        let mut recorded_steps_row = div().flex().flex_wrap().items_center().gap(px(5.0));
        if prof.custom_click_steps.is_empty() {
            recorded_steps_row = recorded_steps_row.child(
                div()
                    .font_family("Consolas")
                    .text_size(px(10.0))
                    .text_color(if is_rec_this { T::warn() } else { T::muted() })
                    .child(if is_rec_this {
                        "● Waiting for your 1st click inside iRacing UI… (click buttons in order, press Esc or ■ Stop when done)"
                    } else {
                        "No custom click steps recorded yet — currently using Auto UI Automation. Click ● Record Sequence to capture all clicks in one go."
                    }),
            );
        } else {
            for (idx, step) in prof.custom_click_steps.iter().enumerate() {
                if idx > 0 {
                    recorded_steps_row = recorded_steps_row.child(
                        div()
                            .text_size(px(10.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::muted())
                            .child("→"),
                    );
                }
                let sid_del = sel_sim.clone();
                let is_newest = is_rec_this && idx + 1 == step_count;
                let delay_s = step.delay_ms as f32 / 1000.0;
                recorded_steps_row = recorded_steps_row.child(
                    div()
                        .px(px(7.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(if is_newest {
                            T::accent_bg()
                        } else {
                            T::surface()
                        })
                        .border_1()
                        .border_color(if is_newest {
                            T::accent()
                        } else {
                            T::border_strong()
                        })
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(999.0))
                                .bg(if is_newest {
                                    T::accent_cta()
                                } else {
                                    T::elevated()
                                })
                                .font_family("Consolas")
                                .text_size(px(9.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if is_newest {
                                    T::cta_text()
                                } else {
                                    T::cyan()
                                })
                                .child(format!("#{}", idx + 1)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::text())
                                        .child(step.label.clone()),
                                )
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(9.0))
                                        .text_color(T::muted())
                                        .child(format!(
                                            "({:.0}%, {:.0}%) · wait {:.1}s",
                                            step.rel_x * 100.0,
                                            step.rel_y * 100.0,
                                            delay_s
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("gp-step-del-{idx}")))
                                .px(px(4.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .hover(|s| s.bg(rgba(0xEF4444AA)).text_color(rgb(0xFFFFFF)))
                                .text_size(px(10.5))
                                .text_color(T::muted())
                                .cursor_pointer()
                                .child("×")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if let Some(p) = s.game_profiles.get_mut(&sid_del) {
                                        if idx < p.custom_click_steps.len() {
                                            p.custom_click_steps.remove(idx);
                                        }
                                    }
                                    s.save();
                                    this.backend
                                        .set_toast(format!("Removed Quick Race step #{}", idx + 1));
                                    cx.notify();
                                })),
                        ),
                );
            }
        }

        modular_card(
            "Game Profiles, Native iRacing Launcher & Quick AI Race Bindings",
            shell.edit_layout,
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    pill_btn(
                        "gp-preview-overlay",
                        if overlay_open {
                            "✕ Hide Launcher Overlay"
                        } else {
                            "◰ Preview Launcher Overlay"
                        },
                        overlay_open,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_launcher_overlay_preview(cx);
                    })),
                )
                .child(
                    pill_btn(
                        "gp-launch-now",
                        if is_iracing {
                            "▶ Launch iRacing UI (No Steam)"
                        } else {
                            "▶ Launch Selected Sim"
                        },
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let sim_opt = this
                            .backend
                            .snapshot
                            .read()
                            .watchdog
                            .sims
                            .iter()
                            .find(|s| s.id == sid_launch)
                            .cloned();
                        if let Some(sim) = sim_opt {
                            this.backend.launch_sim_entry(&sim);
                        }
                        cx.notify();
                    })),
                ),
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(sim_tabs)
                // Launcher mode + DD2 setup row
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if is_iracing { T::ok() } else { T::text() })
                                        .child(if is_iracing {
                                            "✓ Native iRacing Launcher (iRacingUI.exe · Never Steam)"
                                        } else {
                                            "Launcher & Auto-Selected Fanatec Setup"
                                        }),
                                )
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(9.5))
                                        .text_color(T::muted())
                                        .child(if is_iracing {
                                            prof.custom_launcher_path
                                                .clone()
                                                .unwrap_or(detected_iracing)
                                        } else {
                                            "Launches via Steam / configured launcher".into()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(T::text_sec())
                                        .child("DD2 Setup:"),
                                )
                                .child(dd2_slot_pills),
                        ),
                )
                // Game Launcher Overlay toggle + AI Preset selector
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border())
                        .child(setting_toggle_row(
                            "gp-show-launcher-ov",
                            "Show Floating \"Game Launcher Overlay\" when Launcher is Open",
                            "Displays a compact Quick AI Race overlay while iRacing UI is open and auto-hides when entering track",
                            prof.show_launcher_overlay,
                            cx.listener(move |this, _, _, cx| {
                                let mut s = this.backend.settings.write();
                                if let Some(p) = s.game_profiles.get_mut(&sid_ov) {
                                    p.show_launcher_overlay = !p.show_launcher_overlay;
                                }
                                s.save();
                                cx.notify();
                            }),
                        ))
                        .child(
                            div()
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
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(T::text_sec())
                                                .child(format!(
                                                    "Quick AI Race Preset (Selected: {})",
                                                    if prof.ai_preset_name.is_empty() {
                                                        "Single Race"
                                                    } else {
                                                        &prof.ai_preset_name
                                                    }
                                                )),
                                        )
                                        .child(
                                            pill_btn("gp-rescan-ai", "↻ Rescan AI Seasons", false)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.cached_iracing_ai_presets =
                                                        scan_iracing_ai_presets();
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(ai_preset_pills),
                        ),
                )
                // Quick Race Wheel/Rig Button & Keyboard Binding rows
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(if learn_qr_hid { T::warn() } else { T::border() })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::text_sec())
                                        .child("Quick Race Wheel / Rig Button:"),
                                )
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(3.0))
                                        .rounded(px(999.0))
                                        .bg(if learn_qr_hid {
                                            T::warn_bg()
                                        } else if prof.quick_race_hid.is_some() {
                                            T::accent_bg()
                                        } else {
                                            T::surface()
                                        })
                                        .border_1()
                                        .border_color(if learn_qr_hid {
                                            T::warn()
                                        } else if prof.quick_race_hid.is_some() {
                                            T::accent_border()
                                        } else {
                                            T::border()
                                        })
                                        .font_family("Consolas")
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if learn_qr_hid {
                                            T::warn()
                                        } else if prof.quick_race_hid.is_some() {
                                            T::accent()
                                        } else {
                                            T::muted()
                                        })
                                        .child(if learn_qr_hid {
                                            "● Listening… Press any wheel / rig button (Esc cancels)"
                                                .into()
                                        } else {
                                            format!("🎮 {qr_hid_lbl}")
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    pill_btn(
                                        "gp-qr-bind-hid",
                                        if learn_qr_hid {
                                            "✕ Cancel"
                                        } else {
                                            "🎯 Bind Quick Race Button"
                                        },
                                        !learn_qr_hid,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.qr_watcher.is_learning_hid(&sid_bind_hid) {
                                            this.qr_watcher.cancel_learn();
                                        } else {
                                            let hw = this.backend.snapshot.read().hardware.clone();
                                            this.qr_watcher.start_learn_hid(&sid_bind_hid, &hw);
                                            this.backend.set_toast(
                                                "Press any wheel, shifter, or button-box button for Quick AI Race…",
                                            );
                                        }
                                        cx.notify();
                                    })),
                                )
                                .child(pill_btn("gp-qr-clear-hid", "Clear", false).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.qr_watcher.cancel_learn();
                                        let mut s = this.backend.settings.write();
                                        if let Some(p) = s.game_profiles.get_mut(&sid_clr_hid) {
                                            p.quick_race_hid = None;
                                        }
                                        s.save();
                                        cx.notify();
                                    }),
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(if learn_qr_key { T::warn() } else { T::border() })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::text_sec())
                                        .child("Quick Race Keyboard Key:"),
                                )
                                .child(
                                    div()
                                        .px(px(9.0))
                                        .py(px(3.0))
                                        .rounded(px(999.0))
                                        .bg(if learn_qr_key {
                                            T::warn_bg()
                                        } else if prof.quick_race_vk.is_some() {
                                            T::accent_bg()
                                        } else {
                                            T::surface()
                                        })
                                        .border_1()
                                        .border_color(if learn_qr_key {
                                            T::warn()
                                        } else if prof.quick_race_vk.is_some() {
                                            T::accent_border()
                                        } else {
                                            T::border()
                                        })
                                        .font_family("Consolas")
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if learn_qr_key {
                                            T::warn()
                                        } else if prof.quick_race_vk.is_some() {
                                            T::accent()
                                        } else {
                                            T::muted()
                                        })
                                        .child(if learn_qr_key {
                                            "● Listening… Press any key (Esc cancels)".into()
                                        } else {
                                            format!("⌨ {qr_vk_lbl}")
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(5.0))
                                .child(qr_quick_keys)
                                .child(
                                    pill_btn(
                                        "gp-qr-bind-key",
                                        if learn_qr_key { "✕ Cancel" } else { "⌨ Bind Key" },
                                        false,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.qr_watcher.is_learning_key(&sid_bind_key) {
                                            this.qr_watcher.cancel_learn();
                                        } else {
                                            this.qr_watcher.start_learn_key(&sid_bind_key);
                                            this.backend
                                                .set_toast("Press any key for Quick AI Race…");
                                        }
                                        cx.notify();
                                    })),
                                )
                                .child(pill_btn("gp-qr-clear-key", "Clear", false).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.qr_watcher.cancel_learn();
                                        let mut s = this.backend.settings.write();
                                        if let Some(p) = s.game_profiles.get_mut(&sid_clr_key) {
                                            p.quick_race_vk = None;
                                        }
                                        s.save();
                                        cx.notify();
                                    }),
                                )),
                        ),
                )
                // Continuous One-Go Recorded Quick Race Click Sequence (visible in Settings + Launcher Overlay)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .p(px(9.0))
                        .rounded(px(7.0))
                        .bg(T::well())
                        .border_1()
                        .border_color(if is_rec_this {
                            rgb(0xEF4444)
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
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(if is_rec_this {
                                                            rgb(0xFCA5A5)
                                                        } else {
                                                            T::text()
                                                        })
                                                        .child(if is_rec_this {
                                                            format!(
                                                                "● RECORDING QUICK RACE SEQUENCE ({step_count} step(s) captured)"
                                                            )
                                                        } else if step_count == 0 {
                                                            "Quick AI Race Click Sequence (Auto UI Automation)".into()
                                                        } else {
                                                            format!(
                                                                "Quick AI Race Click Sequence ({step_count} recorded step(s))"
                                                            )
                                                        }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .font_family("Consolas")
                                                .text_size(px(9.5))
                                                .text_color(if is_rec_this {
                                                    T::ok()
                                                } else {
                                                    T::text_sec()
                                                })
                                                .child(if let Some(reg) = &qr_rec.last_registered {
                                                    if is_rec_this || qr_rec.sim_id == sel_sim {
                                                        reg.clone()
                                                    } else {
                                                        "Click ● Record Sequence, then click each button in iRacing UI in order — every press shows up live here & in the Launcher Overlay.".into()
                                                    }
                                                } else {
                                                    "Click ● Record Sequence, then click each button in iRacing UI in order — every press shows up live here & in the Launcher Overlay.".into()
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(
                                            pill_btn(
                                                "gp-rec-step",
                                                if is_rec_this {
                                                    "■ Stop Recording (Esc)"
                                                } else {
                                                    "● Record Sequence"
                                                },
                                                true,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this.backend.quick_race_record.read().recording {
                                                    this.backend.stop_quick_race_recording();
                                                } else {
                                                    this.backend.start_quick_race_recording(
                                                        &sid_rec_step,
                                                        true,
                                                    );
                                                }
                                                cx.notify();
                                            })),
                                        )
                                        .when(!is_rec_this && step_count > 0, |d| {
                                            d.child(
                                                pill_btn("gp-add-step", "+ Append Clicks", false)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.backend
                                                                .start_quick_race_recording(
                                                                    &sid_add_step,
                                                                    false,
                                                                );
                                                            cx.notify();
                                                        },
                                                    )),
                                            )
                                            .child(
                                                pill_btn("gp-test-steps", "▶ Test Steps", false)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            this.backend.trigger_quick_ai_race(
                                                                &sid_test_step,
                                                                Some("Settings Test"),
                                                            );
                                                            cx.notify();
                                                        },
                                                    )),
                                            )
                                        })
                                        .child(
                                            pill_btn("gp-clear-steps", "Clear (Auto UI)", false)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.backend.stop_quick_race_recording();
                                                    let mut s = this.backend.settings.write();
                                                    if let Some(p) =
                                                        s.game_profiles.get_mut(&sid_clr_step)
                                                    {
                                                        p.custom_click_steps.clear();
                                                    }
                                                    s.save();
                                                    this.backend
                                                        .quick_race_record
                                                        .write()
                                                        .last_registered = None;
                                                    this.backend.set_toast(
                                                        "Cleared custom click steps (using Auto UI Automation)",
                                                    );
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .child(recorded_steps_row),
                ),
        )
    };

    // ===================== BIG SCREEN COCKPIT & RECOMMENDED RIG CONTROLLER CARD =====================
    let rig = &sets.rig_controller;
    let bigscreen_card = modular_card(
        "Big Screen Cockpit Mode, Game Watchdog & Recommended Driving Rig Layout",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                pill_btn("set-rig-rec", "↺ Apply Recommended Rig Layout", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        let mut s = this.backend.settings.write();
                        let prev_hid = s.rig_controller.bigscreen_toggle_hid.clone();
                        let prev_vk = s.rig_controller.bigscreen_toggle_vk;
                        let prev_act = s.rig_controller.bigscreen_minimize_action;
                        let prev_ig = s.rig_controller.bigscreen_toggle_ignore_in_game;
                        s.rig_controller = RigControllerConfig::recommended();
                        s.rig_controller.bigscreen_toggle_hid = prev_hid;
                        s.rig_controller.bigscreen_toggle_vk = prev_vk;
                        s.rig_controller.bigscreen_minimize_action = prev_act;
                        s.rig_controller.bigscreen_toggle_ignore_in_game = prev_ig;
                        s.save();
                        this.backend.set_toast("Applied Recommended Driving Rig Layout (preserved Big Screen toggle binding)");
                        cx.notify();
                    },
                )),
            )
            .child(pill_btn("set-enter-bs", "⤢ Launch Big Screen Now", true).on_click(cx.listener(
                |this, _, _, cx| {
                    this.set_big_screen(true, cx);
                },
            ))),
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(div().flex_1().child(setting_toggle_row(
                        "set-bs-topmost",
                        "Always-On-Top in Big Screen",
                        "Keeps Big Screen above companion popups until a racing game launches",
                        sets.bigscreen_always_on_top,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.bigscreen_always_on_top = !s.bigscreen_always_on_top;
                            s.save();
                            cx.notify();
                        }),
                    )))
                    .child(div().flex_1().child(setting_toggle_row(
                        "set-bs-pause",
                        "Auto-Pause Compliance Checks on Sim Launch",
                        "Pauses fixable compliance checks & heavy polling while racing — keeps live OSD popups (Fanatec FFB, Volume & Audio Devices) active",
                        sets.bigscreen_pause_on_game,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.bigscreen_pause_on_game = !s.bigscreen_pause_on_game;
                            s.save();
                            cx.notify();
                        }),
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(rig_map_chip("DD2 Wheel Steer (±20°)", "Browse Sims L/R", rig.use_wheel_steer, "set-rm-steer", cx.listener(|this, _, _, cx| {
                        let mut s = this.backend.settings.write(); s.rig_controller.use_wheel_steer = !s.rig_controller.use_wheel_steer; s.save(); cx.notify();
                    })))
                    .child(rig_map_chip("V3 Throttle Hold (>70%)", "Launch Selected Sim", rig.use_throttle_launch, "set-rm-gas", cx.listener(|this, _, _, cx| {
                        let mut s = this.backend.settings.write(); s.rig_controller.use_throttle_launch = !s.rig_controller.use_throttle_launch; s.save(); cx.notify();
                    })))
                    .child(rig_map_chip("V3 Brake (>35%)", "Back / Cancel", rig.use_brake_back, "set-rm-brk", cx.listener(|this, _, _, cx| {
                        let mut s = this.backend.settings.write(); s.rig_controller.use_brake_back = !s.rig_controller.use_brake_back; s.save(); cx.notify();
                    })))
                    .child(rig_map_chip("Moza HBP Handbrake (>55%)", "Pitwall Fixes Drawer / Fix All", rig.use_handbrake_drawer, "set-rm-hb", cx.listener(|this, _, _, cx| {
                        let mut s = this.backend.settings.write(); s.rig_controller.use_handbrake_drawer = !s.rig_controller.use_handbrake_drawer; s.save(); cx.notify();
                    })))
                    .child(rig_map_chip("Moza SGP Shifter (▲▼)", "Switch Row (Sims ↔ Pitwall)", rig.use_shifter_rows, "set-rm-sgp", cx.listener(|this, _, _, cx| {
                        let mut s = this.backend.settings.write(); s.rig_controller.use_shifter_rows = !s.rig_controller.use_shifter_rows; s.save(); cx.notify();
                    })))
                    .child(rig_map_chip("V3 Clutch (>55%)", "Toggle Pitwall HUD", rig.use_clutch_hud, "set-rm-clu", cx.listener(|this, _, _, cx| {
                        let mut s = this.backend.settings.write(); s.rig_controller.use_clutch_hud = !s.rig_controller.use_clutch_hud; s.save(); cx.notify();
                    })))
                    .child(rig_map_chip("PBME Paddles (B5 / B6)", "Cycle DD2 Setup 1–5 / Auto", rig.enabled, "set-rm-all", cx.listener(|this, _, _, cx| {
                        let mut s = this.backend.settings.write(); s.rig_controller.enabled = !s.rig_controller.enabled; s.save(); cx.notify();
                    }))),
            )
            // Global Big Screen Open / Minimize Button & Hotkey Binding Panel
            .child({
                let learn_hid = shell.bs_toggle_watcher.is_learning_hid();
                let learn_key = shell.bs_toggle_watcher.is_learning_key();
                let hid_label = rig
                    .bigscreen_toggle_hid
                    .as_ref()
                    .map(|b| b.short_label())
                    .unwrap_or_else(|| "Unbound".into());
                let key_label = rig
                    .bigscreen_toggle_vk
                    .map(vk_name)
                    .unwrap_or_else(|| "Unbound".into());
                let min_action = rig.bigscreen_minimize_action;

                let mut min_action_pills = div().flex().flex_wrap().gap(px(5.0));
                for &act in BigScreenMinimizeAction::all() {
                    let active = min_action == act;
                    min_action_pills = min_action_pills.child(
                        pill_btn(
                            SharedString::from(format!("set-bs-minact-{:?}", act)),
                            act.label(),
                            active,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.rig_controller.bigscreen_minimize_action = act;
                            s.save();
                            this.backend.set_toast(format!(
                                "Big Screen toggle when open → {}",
                                act.label()
                            ));
                            cx.notify();
                        })),
                    );
                }

                let mut quick_keys = div().flex().items_center().gap(px(4.0));
                for (vk, lbl) in [(0x78u32, "F9"), (0x79, "F10"), (0x7A, "F11"), (0x7B, "F12")] {
                    let active = rig.bigscreen_toggle_vk == Some(vk);
                    quick_keys = quick_keys.child(
                        pill_btn(SharedString::from(format!("set-bs-vk-{vk}")), lbl, active)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.bs_toggle_watcher.cancel_learn();
                                let mut s = this.backend.settings.write();
                                s.rig_controller.bigscreen_toggle_vk = Some(vk);
                                s.save();
                                this.backend.set_toast(format!(
                                    "Bound Big Screen Open/Minimize hotkey → {lbl}"
                                ));
                                cx.notify();
                            })),
                    );
                }

                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(if learn_hid || learn_key {
                        T::warn()
                    } else {
                        T::border_strong()
                    })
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
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child("Open & Minimize Big Screen — Global Button / Hotkey Binding"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(T::muted())
                                            .child("Press your bound steering wheel button, shifter/button-box input, or keyboard key anytime (even minimized) to open or minimize Big Screen."),
                                    ),
                            )
                            .child(
                                pill_btn("set-bs-test-toggle", "⤢ Test Toggle", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.toggle_big_screen_open_or_minimize(
                                            Some("Manual Test"),
                                            cx,
                                        );
                                    }),
                                ),
                            ),
                    )
                    // Row 1: Wheel / Rig HID Button Binding
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .p(px(8.0))
                            .rounded(px(6.0))
                            .bg(T::surface())
                            .border_1()
                            .border_color(if learn_hid { T::warn() } else { T::border() })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text_sec())
                                            .child("Wheel / Rig Button:"),
                                    )
                                    .child(
                                        div()
                                            .px(px(9.0))
                                            .py(px(3.0))
                                            .rounded(px(999.0))
                                            .bg(if learn_hid {
                                                T::warn_bg()
                                            } else if rig.bigscreen_toggle_hid.is_some() {
                                                T::accent_bg()
                                            } else {
                                                T::elevated()
                                            })
                                            .border_1()
                                            .border_color(if learn_hid {
                                                T::warn()
                                            } else if rig.bigscreen_toggle_hid.is_some() {
                                                T::accent_border()
                                            } else {
                                                T::border()
                                            })
                                            .font_family("Consolas")
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if learn_hid {
                                                T::warn()
                                            } else if rig.bigscreen_toggle_hid.is_some() {
                                                T::accent()
                                            } else {
                                                T::muted()
                                            })
                                            .child(if learn_hid {
                                                "● Listening… Press any wheel / rig button (Esc cancels)".into()
                                            } else {
                                                format!("🎮 {hid_label}")
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        pill_btn(
                                            "set-bs-bind-hid",
                                            if learn_hid {
                                                "✕ Cancel Listen"
                                            } else {
                                                "🎯 Bind Wheel / Rig Button"
                                            },
                                            !learn_hid,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.bs_toggle_watcher.is_learning_hid() {
                                                this.bs_toggle_watcher.cancel_learn();
                                                this.backend.set_toast("Button bind cancelled");
                                            } else {
                                                let hw = this.backend.snapshot.read().hardware.clone();
                                                this.bs_toggle_watcher.start_learn_hid(&hw);
                                                this.backend.set_toast(
                                                    "Press any steering wheel, shifter, or button-box button now…",
                                                );
                                            }
                                            cx.notify();
                                        })),
                                    )
                                    .child(pill_btn("set-bs-clear-hid", "Clear", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.bs_toggle_watcher.cancel_learn();
                                            let mut s = this.backend.settings.write();
                                            s.rig_controller.bigscreen_toggle_hid = None;
                                            s.save();
                                            this.backend
                                                .set_toast("Cleared Big Screen wheel/rig button");
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    )
                    // Row 2: Global Keyboard Hotkey Binding (optional)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .p(px(8.0))
                            .rounded(px(6.0))
                            .bg(T::surface())
                            .border_1()
                            .border_color(if learn_key { T::warn() } else { T::border() })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text_sec())
                                            .child("Global Keyboard Key:"),
                                    )
                                    .child(
                                        div()
                                            .px(px(9.0))
                                            .py(px(3.0))
                                            .rounded(px(999.0))
                                            .bg(if learn_key {
                                                T::warn_bg()
                                            } else if rig.bigscreen_toggle_vk.is_some() {
                                                T::accent_bg()
                                            } else {
                                                T::elevated()
                                            })
                                            .border_1()
                                            .border_color(if learn_key {
                                                T::warn()
                                            } else if rig.bigscreen_toggle_vk.is_some() {
                                                T::accent_border()
                                            } else {
                                                T::border()
                                            })
                                            .font_family("Consolas")
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if learn_key {
                                                T::warn()
                                            } else if rig.bigscreen_toggle_vk.is_some() {
                                                T::accent()
                                            } else {
                                                T::muted()
                                            })
                                            .child(if learn_key {
                                                "● Listening… Press any key (Esc cancels)".into()
                                            } else {
                                                format!("⌨ {key_label}")
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(quick_keys)
                                    .child(
                                        pill_btn(
                                            "set-bs-bind-key",
                                            if learn_key {
                                                "✕ Cancel"
                                            } else {
                                                "⌨ Bind Any Key"
                                            },
                                            false,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.bs_toggle_watcher.is_learning_key() {
                                                this.bs_toggle_watcher.cancel_learn();
                                                this.backend.set_toast("Hotkey bind cancelled");
                                            } else {
                                                this.bs_toggle_watcher.start_learn_key();
                                                this.backend.set_toast(
                                                    "Press any keyboard key to bind (Esc cancels)…",
                                                );
                                            }
                                            cx.notify();
                                        })),
                                    )
                                    .child(pill_btn("set-bs-clear-key", "Clear", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.bs_toggle_watcher.cancel_learn();
                                            let mut s = this.backend.settings.write();
                                            s.rig_controller.bigscreen_toggle_vk = None;
                                            s.save();
                                            this.backend
                                                .set_toast("Cleared Big Screen keyboard hotkey");
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    )
                    // Row 3: Minimize behavior + In-game safety toggle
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
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text_sec())
                                            .child("When Big Screen is open:"),
                                    )
                                    .child(min_action_pills),
                            )
                            .child(
                                pill_btn(
                                    "set-bs-ignore-ingame",
                                    if rig.bigscreen_toggle_ignore_in_game {
                                        "✓ Safe In-Game (Ignored while sim runs)"
                                    } else {
                                        "⚠ Active In-Game"
                                    },
                                    rig.bigscreen_toggle_ignore_in_game,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.rig_controller.bigscreen_toggle_ignore_in_game =
                                        !s.rig_controller.bigscreen_toggle_ignore_in_game;
                                    s.save();
                                    cx.notify();
                                })),
                            ),
                    )
            }),
    );

    // ===================== STEAM & DISCORD STATUS CONTROL CARD =====================
    let social = &snap.social;
    let mut steam_row = div().flex().gap(px(5.0));
    for &st in SteamStatus::all() {
        let active = social.steam_status == st;
        steam_row = steam_row.child(
            pill_btn(SharedString::from(format!("set-steam-{:?}", st)), st.label(), active).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.backend.set_steam_status(st);
                    cx.notify();
                }),
            ),
        );
    }
    let mut discord_row = div().flex().gap(px(5.0));
    for &st in DiscordStatus::all() {
        let active = social.discord_status == st;
        discord_row = discord_row.child(
            pill_btn(SharedString::from(format!("set-disc-{:?}", st)), st.label(), active).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.backend.set_discord_status(st);
                    cx.notify();
                }),
            ),
        );
    }

    let social_card = modular_card(
        "Steam & Discord Presence Control (Go Offline / Stealth Race Mode)",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(status_pill(
                !social.stealth_active,
                &format!("Steam: {} · Discord: {}", social.steam_status.label(), social.discord_status.label()),
                "STEALTH RACE MODE",
            ))
            .child(
                pill_btn(
                    "set-stealth-toggle",
                    if social.stealth_active {
                        "● Go Online (Restore Both)"
                    } else {
                        "🕶 Go Stealth (Steam Invisible + Discord Offline)"
                    },
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.backend.toggle_stealth_mode();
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
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .p(px(9.0))
                            .rounded(px(7.0))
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
                                    .child(div().text_size(px(11.5)).font_weight(FontWeight::SEMIBOLD).child("Steam Friends & Chat Status"))
                                    .child(div().text_size(px(9.5)).text_color(T::muted()).child("Uses native steam://friends/status/<mode>")),
                            )
                            .child(steam_row),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p(px(9.0))
                            .rounded(px(7.0))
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
                                    .child(div().text_size(px(11.5)).font_weight(FontWeight::SEMIBOLD).child("Discord Status & Availability"))
                                    .child(div().text_size(px(9.5)).text_color(T::muted()).child("Offline closes cleanly; Online launches minimized")),
                            )
                            .child(discord_row),
                    ),
            )
            .child(setting_toggle_row(
                "set-auto-stealth",
                "Auto-Stealth when launching a racing sim",
                "Automatically switches Steam → Invisible & Discord → Offline while racing, and restores Online on exit",
                sets.auto_stealth_on_game,
                cx.listener(|this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.auto_stealth_on_game = !s.auto_stealth_on_game;
                    s.save();
                    cx.notify();
                }),
            )),
    );

    let paths_card = modular_card(
        "Detected Paths, Storage & Diagnostics",
        shell.edit_layout,
        div()
            .text_size(px(10.5))
            .text_color(T::muted())
            .child(concat!("v", env!("CARGO_PKG_VERSION"), " · Sim-Rig Control & FOV Suite")),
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
        .child(brand_card)
        .child(gp_card)
        .child(bigscreen_card)
        .child(social_card)
        .child(osd_card)
        .child(paths_card)
}

fn rig_map_chip(
    control: &str,
    action: &str,
    enabled: bool,
    id: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .px(px(9.0))
        .py(px(6.0))
        .rounded(px(7.0))
        .bg(if enabled { T::accent_bg() } else { T::well() })
        .border_1()
        .border_color(if enabled { T::accent() } else { T::border() })
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap(px(1.5))
        .child(
            div()
                .font_family("Consolas")
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(if enabled { T::accent() } else { T::muted() })
                .child(format!("{} {control}", if enabled { "✓" } else { "○" })),
        )
        .child(
            div()
                .text_size(px(10.0))
                .text_color(T::text_sec())
                .child(action.to_string()),
        )
        .on_click(on_click)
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

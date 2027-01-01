use crate::backend::app_snapshots::{SnapshotStorageConfig, SnapshotStorageMode};
use crate::backend::autostart::{self, StartupMode};
use crate::backend::rig_controller::{BigScreenMinimizeAction, RigControllerConfig, vk_name};
use crate::backend::screen_power::{ExtraScreenMode, FocusedLayoutMode, ScreenIdlePhase};
use crate::backend::social_status::{DiscordStatus, SteamStatus};
use crate::backend::{paths, tray};
use crate::state::{ActiveWorkspace, OsdPosition};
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
                        b.clear_overrides();
                        if let Some(lp) = preset.default_layout() {
                            b.layout_preset = lp;
                            let mut s = this.backend.settings.write();
                            s.cockpit_grid = crate::state::CockpitGridConfig::for_preset(lp);
                        }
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

    // ===================== 6 APPROVED MOCKUP OVERVIEW LAYOUT GALLERY (WITH MINI WIREFRAME SCHEMATICS) =====================
    let layout_specs: [(crate::theme::OverviewLayoutPreset, &str, &[&[u8]]); 6] = [
        (
            crate::theme::OverviewLayoutPreset::FiaTelemetryCanvas,
            "Full-width 6-Sim strip · Horizontal Sonar bars · 3-lane Live FFB Oscilloscope",
            &[&[12], &[4, 4, 4], &[8, 4]],
        ),
        (
            crate::theme::OverviewLayoutPreset::McLarenPapayaGrid,
            "Wide Monitor Topology · Steering Dial + Vertical Pedals + Gear Box · Sim Sync List",
            &[&[8, 4], &[4, 4, 4], &[6, 6]],
        ),
        (
            crate::theme::OverviewLayoutPreset::AfCorseStrip,
            "Full-width Live Telemetry Banner · 3×2 Vendor Ecosystem · Companion Suite",
            &[&[12], &[4, 4, 4], &[8, 4]],
        ),
        (
            crate::theme::OverviewLayoutPreset::RedBullWall,
            "Monitor + Circular DD2 Torque Gauge + Live 7.1 Surround Radar · 5×2 Vendor Matrix",
            &[&[6, 3, 3], &[6, 6]],
        ),
        (
            crate::theme::OverviewLayoutPreset::WeissachStudio,
            "Cover-Art Poster Sim Cards · DD2 Dial + Curve + Pedals · Docked Right Theme Studio",
            &[&[5, 5, 2], &[5, 5, 2]],
        ),
        (
            crate::theme::OverviewLayoutPreset::StealthOledGrid,
            "Pure #000 OLED 3-Col Dock · 5-Vendor Strip + Steering Dial + Dual-Trace Live Curve",
            &[&[4, 4, 4], &[4, 4, 4]],
        ),
    ];

    let mut layout_gallery = div().flex().flex_wrap().gap(px(8.0));
    for (lp, desc, wire_rows) in layout_specs {
        let active = sets.brand.layout_preset == lp;
        let pal = lp.matching_theme().palette();
        let mut schematic = div()
            .w_full()
            .h(px(48.0))
            .p(px(4.0))
            .rounded(px(4.0))
            .bg(rgb(pal.canvas))
            .border_1()
            .border_color(rgb(pal.border))
            .flex()
            .flex_col()
            .gap(px(3.0));
        for row_spans in wire_rows {
            let total: f32 = row_spans.iter().map(|&v| v as f32).sum::<f32>().max(1.0);
            let mut wr = div().flex_1().flex().flex_row().gap(px(3.0));
            for &sp in *row_spans {
                wr = wr.child(
                    div()
                        .w(relative(sp as f32 / total))
                        .h_full()
                        .rounded(px(2.0))
                        .bg(rgb(pal.surface))
                        .border_1()
                        .border_color(rgb(pal.accent)),
                );
            }
            schematic = schematic.child(wr);
        }
        layout_gallery = layout_gallery.child(
            div()
                .flex_1()
                .min_w(px(260.0))
                .p(px(9.0))
                .rounded(px(T::radius().min(9.0)))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border_strong() })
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
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if active { T::accent() } else { T::text() })
                                .child(lp.label()),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(3.0))
                                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(2.0)).bg(rgb(pal.accent)))
                                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(2.0)).bg(rgb(pal.accent_secondary))),
                        ),
                )
                .child(schematic)
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(T::text_sec())
                        .child(desc),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            pill_btn(
                                SharedString::from(format!("set-lp-both-{lp:?}")),
                                "✓ Layout + Theme",
                                active,
                            )
                            .flex_1()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let tp = lp.matching_theme();
                                {
                                    let mut s = this.backend.settings.write();
                                    s.brand.layout_preset = lp;
                                    s.brand.preset = tp;
                                    s.brand.clear_overrides();
                                    s.cockpit_grid = crate::state::CockpitGridConfig::for_preset(lp);
                                    crate::theme::apply_brand_theme(&s.brand);
                                    s.save_with_note(&format!("Applied {} layout & theme", lp.label()));
                                }
                                this.workspace = crate::state::ActiveWorkspace::Cockpit;
                                this.backend.set_toast(format!("Applied {} layout & theme ✓", lp.label()));
                                cx.notify();
                            })),
                        )
                        .child(
                            pill_btn(
                                SharedString::from(format!("set-lp-only-{lp:?}")),
                                "Layout Only",
                                false,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                {
                                    let mut s = this.backend.settings.write();
                                    s.brand.layout_preset = lp;
                                    s.cockpit_grid = crate::state::CockpitGridConfig::for_preset(lp);
                                    s.save_with_note(&format!("Applied {} overview layout", lp.label()));
                                }
                                this.workspace = crate::state::ActiveWorkspace::Cockpit;
                                this.backend.set_toast(format!("Applied {} layout (kept current theme) ✓", lp.label()));
                                cx.notify();
                            })),
                        ),
                ),
        );
    }

    let brand_card = modular_card(
        "Overview Layouts (6 Approved Mockups), 20 Themes & Deep Theme Studio",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(pill_btn("set-open-live-studio", "🎨 Open Live Theme Studio", true).on_click(
                cx.listener(|this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.cockpit_grid.studio_docked = true;
                        s.save();
                    }
                    this.workspace = crate::state::ActiveWorkspace::Cockpit;
                    cx.notify();
                }),
            ))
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
            .gap(px(10.0))
            .child(
                div()
                    .font_family(T::mono_font())
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(T::accent())
                    .child("1. OVERVIEW LAYOUT ARCHITECTURES (6 APPROVED MOCKUPS — MIX & MATCH WITH ANY THEME)"),
            )
            .child(layout_gallery)
            .child(
                div()
                    .pt(px(4.0))
                    .font_family(T::mono_font())
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(T::accent())
                    .child("2. ALL 20 COLOR & STYLE THEMES (10 NEW PITWALL THEMES + 10 CLASSIC THEMES)"),
            )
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
                    .child(rig_map_chip(
                        &format!("DD2 Wheel Steer (±{:.0}°)", rig.steer_deadzone_deg),
                        if rig.steer_hold_repeat {
                            "Browse Sims L/R (Hold Repeat)"
                        } else {
                            "Browse Sims L/R (Return-to-Center)"
                        },
                        rig.use_wheel_steer,
                        "set-rm-steer",
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.rig_controller.use_wheel_steer = !s.rig_controller.use_wheel_steer;
                            s.save();
                            cx.notify();
                        }),
                    ))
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
            // Steering Wheel Flick Sensitivity & Return-to-Center Fine-Tuning Panel
            .child({
                let live_deg = snap.hardware.steer_deg;
                let trig_deg = rig.steer_deadzone_deg.clamp(8.0, 90.0);
                let reset_deg = rig.steer_reset_deg.clamp(4.0, (trig_deg - 4.0).max(4.0));
                let in_center = live_deg.abs() < reset_deg;
                let past_trig = live_deg.abs() >= trig_deg;

                let mut trig_presets = div().flex().flex_wrap().items_center().gap(px(4.0));
                for &ang in &[15.0f32, 20.0, 25.0, 35.0, 45.0, 60.0] {
                    let on = (trig_deg - ang).abs() < 0.6;
                    trig_presets = trig_presets.child(
                        pill_btn(
                            SharedString::from(format!("set-steer-trig-{}", ang as u32)),
                            format!("±{}°", ang as u32),
                            on,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.rig_controller.steer_deadzone_deg = ang;
                            if s.rig_controller.steer_reset_deg > ang - 4.0 {
                                s.rig_controller.steer_reset_deg = (ang - 4.0).max(4.0);
                            }
                            s.save();
                            cx.notify();
                        })),
                    );
                }

                let mut reset_presets = div().flex().flex_wrap().items_center().gap(px(4.0));
                for &ang in &[6.0f32, 10.0, 15.0, 20.0] {
                    let on = (reset_deg - ang).abs() < 0.6;
                    reset_presets = reset_presets.child(
                        pill_btn(
                            SharedString::from(format!("set-steer-rst-{}", ang as u32)),
                            format!("±{}°", ang as u32),
                            on,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            let max_r = (s.rig_controller.steer_deadzone_deg - 4.0).max(4.0);
                            s.rig_controller.steer_reset_deg = ang.min(max_r);
                            s.save();
                            cx.notify();
                        })),
                    );
                }

                let mut rep_spd_pills = div().flex().flex_wrap().items_center().gap(px(4.0));
                for &(ms, lbl) in &[(300u64, "Fast (300ms)"), (420, "Medium (420ms)"), (650, "Slow (650ms)")] {
                    let on = rig.steer_repeat_ms == ms;
                    rep_spd_pills = rep_spd_pills.child(
                        pill_btn(SharedString::from(format!("set-steer-repms-{ms}")), lbl, on)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let mut s = this.backend.settings.write();
                                s.rig_controller.steer_repeat_ms = ms;
                                s.save();
                                cx.notify();
                            })),
                    );
                }

                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(T::border_strong())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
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
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .child("Steering Wheel Flick Sensitivity & Return-to-Center Tuning"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(T::muted())
                                            .child("Fine-tune how far you turn the wheel to flick Left/Right in Big Screen, and require returning to center before the next flick."),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(9.0))
                                    .py(px(3.5))
                                    .rounded(px(999.0))
                                    .bg(if past_trig {
                                        T::accent_bg()
                                    } else if in_center {
                                        T::ok_bg()
                                    } else {
                                        T::surface()
                                    })
                                    .border_1()
                                    .border_color(if past_trig {
                                        T::accent()
                                    } else if in_center {
                                        T::ok()
                                    } else {
                                        T::border()
                                    })
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if past_trig {
                                        T::accent()
                                    } else if in_center {
                                        T::ok()
                                    } else {
                                        T::text_sec()
                                    })
                                    .child(format!(
                                        "Live: {:+.1}° · {}",
                                        live_deg,
                                        if past_trig {
                                            "FLICK TRIGGERED"
                                        } else if in_center {
                                            "CENTER (ARMED)"
                                        } else {
                                            "TRANSITION"
                                        }
                                    )),
                            ),
                    )
                    // Flick Repeat Mode Row
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(T::text_sec())
                                    .child("Wheel Flick Behavior:"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(5.0))
                                    .child(
                                        pill_btn(
                                            "set-steer-mode-single",
                                            "● Return-to-Center (Single Flick — Recommended)",
                                            !rig.steer_hold_repeat,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write();
                                            s.rig_controller.steer_hold_repeat = false;
                                            s.save();
                                            this.backend.set_toast(
                                                "Wheel flick set to Return-to-Center (single flick per turn) ✓",
                                            );
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        pill_btn(
                                            "set-steer-mode-repeat",
                                            "Hold-to-Repeat",
                                            rig.steer_hold_repeat,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write();
                                            s.rig_controller.steer_hold_repeat = true;
                                            s.save();
                                            cx.notify();
                                        })),
                                    ),
                            ),
                    )
                    // Trigger Angle Row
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
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text_sec())
                                            .child(format!("Flick Trigger Angle: ±{:.0}°", trig_deg)),
                                    )
                                    .child(pill_btn("set-steer-trig-dec", "−5°", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write();
                                            let next = (s.rig_controller.steer_deadzone_deg - 5.0)
                                                .clamp(10.0, 90.0);
                                            s.rig_controller.steer_deadzone_deg = next;
                                            if s.rig_controller.steer_reset_deg > next - 4.0 {
                                                s.rig_controller.steer_reset_deg =
                                                    (next - 4.0).max(4.0);
                                            }
                                            s.save();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(pill_btn("set-steer-trig-inc", "+5°", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write();
                                            s.rig_controller.steer_deadzone_deg =
                                                (s.rig_controller.steer_deadzone_deg + 5.0)
                                                    .clamp(10.0, 90.0);
                                            s.save();
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(trig_presets),
                    )
                    // Center Re-Arm Zone Row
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
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(T::text_sec())
                                            .child(format!("Center Re-Arm Zone: ±{:.0}°", reset_deg)),
                                    )
                                    .child(pill_btn("set-steer-rst-dec", "−2°", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write();
                                            s.rig_controller.steer_reset_deg =
                                                (s.rig_controller.steer_reset_deg - 2.0)
                                                    .clamp(4.0, 40.0);
                                            s.save();
                                            cx.notify();
                                        }),
                                    ))
                                    .child(pill_btn("set-steer-rst-inc", "+2°", false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write();
                                            let max_r =
                                                (s.rig_controller.steer_deadzone_deg - 4.0).max(4.0);
                                            s.rig_controller.steer_reset_deg =
                                                (s.rig_controller.steer_reset_deg + 2.0)
                                                    .clamp(4.0, max_r);
                                            s.save();
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(reset_presets),
                    )
                    .when(rig.steer_hold_repeat, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(T::text_sec())
                                        .child(format!(
                                            "Hold-Repeat Speed (past ±{:.0}°):",
                                            rig.steer_repeat_deg.max(trig_deg + 15.0)
                                        )),
                                )
                                .child(rep_spd_pills),
                        )
                    })
            })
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

    // ===================== SURROUND / ULTRAWIDE, EXTRA SCREEN, IDLE DIMMING & POWER =====================
    let bsd = &sets.bigscreen_display;
    let sp = &snap.screen_power;
    let extra_open = shell.extra_screen_window.is_some();

    let mut focus_mode_pills = div().flex().flex_wrap().gap(px(5.0));
    for &fm in FocusedLayoutMode::all() {
        let active = bsd.focused_layout_mode == fm;
        focus_mode_pills = focus_mode_pills.child(
            pill_btn(
                SharedString::from(format!("set-bs-focus-{:?}", fm)),
                fm.label(),
                active,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut s = this.backend.settings.write();
                s.bigscreen_display.focused_layout_mode = fm;
                s.save();
                this.backend
                    .set_toast(format!("Big Screen focus width → {}", fm.label()));
                cx.notify();
            })),
        );
    }

    let mut art_cycle_pills = div().flex().flex_wrap().gap(px(4.0));
    for &(secs, lbl) in &[(0u32, "Manual"), (15, "15s"), (25, "25s"), (45, "45s"), (60, "60s")] {
        let active = bsd.art_cycle_secs == secs;
        art_cycle_pills = art_cycle_pills.child(
            pill_btn(
                SharedString::from(format!("set-bs-artcyc-{secs}")),
                lbl,
                active,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut s = this.backend.settings.write();
                s.bigscreen_display.art_cycle_secs = secs;
                s.save();
                cx.notify();
            })),
        );
    }

    let mut extra_mode_pills = div().flex().flex_wrap().gap(px(5.0));
    for &em in ExtraScreenMode::all() {
        let active = bsd.extra_screen_mode == em;
        extra_mode_pills = extra_mode_pills.child(
            pill_btn(
                SharedString::from(format!("set-extra-mode-{:?}", em)),
                em.label(),
                active,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut s = this.backend.settings.write();
                s.bigscreen_display.extra_screen_mode = em;
                s.save();
                this.backend
                    .set_toast(format!("Extra Screen mode → {}", em.label()));
                cx.notify();
            })),
        );
    }

    let mut extra_mon_pills = div().flex().flex_wrap().gap(px(4.0));
    for (idx, d) in snap.displays.live_displays.iter().enumerate() {
        let active = bsd.extra_screen_monitor_idx == idx;
        let lbl = format!("Display {} ({}×{})", idx + 1, d.width, d.height);
        extra_mon_pills = extra_mon_pills.child(
            pill_btn(SharedString::from(format!("set-extra-mon-{idx}")), lbl, active).on_click(
                cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.bigscreen_display.extra_screen_monitor_idx = idx;
                    s.save();
                    cx.notify();
                }),
            ),
        );
    }

    let mut dim_preset_pills = div().flex().flex_wrap().gap(px(4.0));
    for &(mins, lbl) in &[(5u32, "5m"), (15, "15m"), (30, "30m"), (45, "45m"), (60, "60m")] {
        let active = bsd.idle_dim_minutes == mins;
        dim_preset_pills = dim_preset_pills.child(
            pill_btn(SharedString::from(format!("set-dim-min-{mins}")), lbl, active).on_click(
                cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.bigscreen_display.idle_dim_minutes = mins;
                    s.bigscreen_display.idle_dim_enabled = true;
                    s.save();
                    cx.notify();
                }),
            ),
        );
    }

    let mut black_preset_pills = div().flex().flex_wrap().gap(px(4.0));
    for &(mins, lbl) in &[
        (30u32, "30m"),
        (60, "1h"),
        (90, "1.5h"),
        (120, "2h"),
        (180, "3h"),
        (240, "4h"),
    ] {
        let active = bsd.idle_blackout_minutes == mins;
        black_preset_pills = black_preset_pills.child(
            pill_btn(SharedString::from(format!("set-blk-min-{mins}")), lbl, active).on_click(
                cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    s.bigscreen_display.idle_blackout_minutes = mins;
                    s.bigscreen_display.idle_blackout_enabled = true;
                    s.save();
                    cx.notify();
                }),
            ),
        );
    }

    let power_status_text = format!(
        "State: {} · Idle {}s · Dim after {}m · Off after {}m{}",
        sp.phase.label(),
        sp.idle_secs,
        bsd.idle_dim_minutes,
        bsd.idle_blackout_minutes,
        if bsd.keep_pc_unlocked { " · 🔓 PC Unlocked" } else { "" }
    );

    let bigscreen_power_extra_card = modular_card(
        "Big Screen Layout (Ultrawide / Surround), Extra Screen & Idle Dimming / Screen Power",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                pill_btn(
                    "set-extra-toggle",
                    if extra_open {
                        "🖥 Close Extra Screen"
                    } else {
                        "🖥 Open / Preview Extra Screen"
                    },
                    extra_open,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_extra_screen(cx);
                })),
            )
            .child(
                pill_btn("set-test-dim", "🌙 Test Dim Now", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.backend
                            .trigger_manual_screen_phase(ScreenIdlePhase::Dimmed, false);
                        this.backend.set_toast(
                            "Triggered Big Screen Dimming — move mouse/wheel or click to wake",
                        );
                        cx.notify();
                    },
                )),
            )
            .child(
                pill_btn("set-test-mon-off", "⏻ Test Monitor Off", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.backend
                            .trigger_manual_screen_phase(ScreenIdlePhase::Blackout, true);
                        this.backend.set_toast(
                            "Sending monitor power-off (DPMS) — move mouse/wheel to wake",
                        );
                        cx.notify();
                    },
                )),
            ),
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            // Section 1: Surround / Ultrawide Focus & 5K2K Multi-Art Cycling
            .child(
                div()
                    .p(px(9.0))
                    .rounded(px(7.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child("Ultrawide / NVIDIA Surround Coverage & 5K2K (5120×2160) Key Art"),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .text_color(T::ok())
                                    .child("30 × 5120×2160 Art Pack Ready"),
                            ),
                    )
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
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(T::text_sec())
                                            .child("Focused Cockpit Width:"),
                                    )
                                    .child(focus_mode_pills),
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
                                            .child("5K Art Cycle:"),
                                    )
                                    .child(art_cycle_pills),
                            ),
                    )
                    .child(setting_toggle_row(
                        "set-bs-cover-sides",
                        "Expand Vertically & Cover Side-Screens (Surround / Multi-Screen)",
                        "Fills side displays with the 5K2K backdrop & ambient Pitwall Clock / Rig Status wings while keeping controls focused in the center monitor",
                        bsd.cover_side_screens,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.bigscreen_display.cover_side_screens =
                                !s.bigscreen_display.cover_side_screens;
                            s.save();
                            cx.notify();
                        }),
                    )),
            )
            // Section 2: Extra Screen Companion (Clock & Slideshow)
            .child(
                div()
                    .p(px(9.0))
                    .rounded(px(7.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child("Extra Screen Companion (Pitwall Clock & 5K2K Slideshow)"),
                            )
                            .child(status_pill(extra_open, "OPEN", "STANDBY")),
                    )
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
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(T::text_sec())
                                            .child("Display Mode:"),
                                    )
                                    .child(extra_mode_pills),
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
                                            .child("Target Screen:"),
                                    )
                                    .child(extra_mon_pills),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&shell.extra_folder_input).small()),
                            )
                            .child(
                                pill_btn("set-extra-folder-save", "✓ Save Folder", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        let folder =
                                            this.extra_folder_input.read(cx).value().trim().to_string();
                                        {
                                            let mut s = this.backend.settings.write();
                                            s.bigscreen_display.extra_screen_custom_folder =
                                                folder.clone();
                                            s.save();
                                        }
                                        this.backend.set_toast(if folder.is_empty() {
                                            "Extra Screen slideshow using all 30 5K2K sim artworks"
                                                .into()
                                        } else {
                                            format!("Extra Screen slideshow folder → {folder}")
                                        });
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(setting_toggle_row(
                        "set-extra-auto",
                        "Auto-Open Extra Screen When Entering Big Screen",
                        "Automatically launches the Clock / Slideshow companion on your secondary screen whenever Big Screen activates",
                        bsd.extra_screen_auto_open,
                        cx.listener(|this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.bigscreen_display.extra_screen_auto_open =
                                !s.bigscreen_display.extra_screen_auto_open;
                            s.save();
                            cx.notify();
                        }),
                    )),
            )
            // Section 3: Idle Dimming, Physical Monitor Power-Off & Keep PC Unlocked
            .child(
                div()
                    .p(px(9.0))
                    .rounded(px(7.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child("Big Screen Idle Dimming, Monitor Power-Off (DPMS) & Keep PC Unlocked"),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .text_color(T::accent())
                                    .child(power_status_text),
                            ),
                    )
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
                                    .gap(px(6.0))
                                    .child(
                                        pill_btn(
                                            "set-dim-enable",
                                            if bsd.idle_dim_enabled {
                                                format!("✓ Stage 1 Dim: {}m", bsd.idle_dim_minutes)
                                            } else {
                                                "Stage 1 Dim: OFF".into()
                                            },
                                            bsd.idle_dim_enabled,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write();
                                            s.bigscreen_display.idle_dim_enabled =
                                                !s.bigscreen_display.idle_dim_enabled;
                                            s.save();
                                            cx.notify();
                                        })),
                                    )
                                    .child(dim_preset_pills),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        pill_btn(
                                            "set-blk-enable",
                                            if bsd.idle_blackout_enabled {
                                                format!(
                                                    "✓ Stage 2 Screen Off: {}m",
                                                    bsd.idle_blackout_minutes
                                                )
                                            } else {
                                                "Stage 2 Screen Off: OFF".into()
                                            },
                                            bsd.idle_blackout_enabled,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let mut s = this.backend.settings.write();
                                            s.bigscreen_display.idle_blackout_enabled =
                                                !s.bigscreen_display.idle_blackout_enabled;
                                            s.save();
                                            cx.notify();
                                        })),
                                    )
                                    .child(black_preset_pills),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(setting_toggle_row(
                                "set-dpms-poweroff",
                                "Turn Physical Monitors Off on Blackout (DPMS)",
                                "Sends Windows SC_MONITORPOWER off signal at Stage 2 so OLED/LCD displays physically power down; waking on mouse, key, wheel, or pedal",
                                bsd.power_off_monitors_on_blackout,
                                cx.listener(|this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    s.bigscreen_display.power_off_monitors_on_blackout =
                                        !s.bigscreen_display.power_off_monitors_on_blackout;
                                    s.save();
                                    cx.notify();
                                }),
                            ))
                            .child(setting_toggle_row(
                                "set-keep-unlocked",
                                "Keep Computer Unlocked (Prevent Windows Lock Screen)",
                                "Keeps Windows awake & prevents lock-screen timeout while still allowing Rigmaster's own 30m Dim & 2h Monitor Off timers to run cleanly",
                                bsd.keep_pc_unlocked,
                                cx.listener(|this, _, _, cx| {
                                    let next = {
                                        let mut s = this.backend.settings.write();
                                        s.bigscreen_display.keep_pc_unlocked =
                                            !s.bigscreen_display.keep_pc_unlocked;
                                        s.save();
                                        s.bigscreen_display.keep_pc_unlocked
                                    };
                                    this.backend.set_toast(if next {
                                        "Keep PC Unlocked ENABLED (Windows lock-screen suppressed; Big Screen Dim/Monitor-Off still active)"
                                    } else {
                                        "Keep PC Unlocked disabled (normal Windows lock-screen policy)"
                                    });
                                    cx.notify();
                                }),
                            )),
                    ),
            ),
    );

    let app_snaps = &snap.app_snapshots;
    let snap_storage = sets.snapshot_storage.clone();
    let mut storage_mode_pills = div().flex().flex_wrap().items_center().gap(px(5.0));
    for &sm in SnapshotStorageMode::all() {
        let on = snap_storage.mode == sm;
        storage_mode_pills = storage_mode_pills.child(
            pill_btn(SharedString::from(format!("set-snap-loc-{:?}", sm)), sm.label(), on)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let custom = this
                        .snapshot_custom_dir_input
                        .read(cx)
                        .value()
                        .trim()
                        .to_string();
                    this.backend.set_snapshot_storage(SnapshotStorageConfig {
                        mode: sm,
                        custom_dir: custom,
                    });
                    cx.notify();
                })),
        );
    }

    let backups_card = modular_card(
        "Rigmaster Data & Snapshot Storage Folder (Daily 30-Rev + On-Change Timeline)",
        shell.edit_layout,
        status_pill(
            app_snaps.daily_count > 0,
            &format!(
                "{}/30 DAILY · {} CHANGES",
                app_snaps.daily_count, app_snaps.change_count
            ),
            "INITIALIZING",
        ),
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(T::text_sec())
                    .child("Automatically saves daily full Rigmaster configuration backups (up to 30 rolling days) plus a snapshot on every change. Choose Documents\\RigMaster, AppData\\Rigmaster, or any custom folder."),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(storage_mode_pills)
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(10.0))
                            .text_color(T::cyan())
                            .child(format!(
                                "Active: {}",
                                app_snaps.root_dir.to_string_lossy()
                            )),
                    ),
            )
            .when(snap_storage.mode == SnapshotStorageMode::Custom, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().flex_1().child(Input::new(&shell.snapshot_custom_dir_input).small()))
                        .child(pill_btn("set-snap-save-custom", "💾 Save Custom Path", true).on_click(
                            cx.listener(|this, _, _, cx| {
                                let custom = this
                                    .snapshot_custom_dir_input
                                    .read(cx)
                                    .value()
                                    .trim()
                                    .to_string();
                                if custom.is_empty() {
                                    this.backend
                                        .set_toast("Enter a folder path first (e.g. D:\\SimBackups\\RigMaster)");
                                } else {
                                    this.backend.set_snapshot_storage(SnapshotStorageConfig {
                                        mode: SnapshotStorageMode::Custom,
                                        custom_dir: custom,
                                    });
                                }
                                cx.notify();
                            }),
                        )),
                )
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
                            .font_family("Consolas")
                            .text_size(px(10.5))
                            .text_color(T::text_sec())
                            .child(format!(
                                "{} total revisions · Pre-launch quiet check: {}",
                                app_snaps.entries.len(),
                                if snap.watchdog.windows_dnd_active {
                                    snap.watchdog.windows_dnd_reason.as_str()
                                } else {
                                    "Windows Normal (DND/Game-Mode Aware ✓)"
                                }
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                pill_btn("set-snap-now", "📸 Snapshot Now", true).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend.take_manual_app_snapshot(None);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                pill_btn("set-snap-timeline", "📜 View Timeline & Diffs", false)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.timeline_mode = 1;
                                        this.workspace = ActiveWorkspace::Timeline;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                pill_btn("set-snap-folder", "📂 Open Folder", false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.backend.open_app_snapshots_folder();
                                        cx.notify();
                                    }),
                                ),
                            ),
                    ),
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
        .child(bigscreen_card)
        .child(bigscreen_power_extra_card)
        .child(backups_card)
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
                .flex_1()
                .min_w_0()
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
                .flex_shrink_0()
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

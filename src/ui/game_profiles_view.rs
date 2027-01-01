use crate::backend::fanatec_hid_tuning::slot_index_to_label;
use crate::backend::iracing_quickrace::{
    AppProfilePolicy, DeviceAssignment, GameLaunchMode, GameProfileConfig, QuickRaceClickStep,
    RIG_VENDORS, detect_iracing_ui_exe, scan_iracing_ai_presets, scan_iracing_ui_controls,
    sim_display_name, suggested_models_for, suggested_profiles_for,
};
use crate::backend::rig_controller::vk_name;
use crate::backend::vr_runtime::{DisplayOutputMode, VrRuntimePref};
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::{PendingConfirm, RigmasterShell};
use crate::ui::{modular_card, pill_btn, sim_badge};
use gpui_kit::component::Sizable;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

const SIM_FILTERS: &[(&str, &str)] = &[
    ("all", "All Sims"),
    ("iracing", "iRacing"),
    ("lmu", "LMU"),
    ("r3e", "RaceRoom"),
    ("ace", "AC Evo"),
    ("acr", "AC Rally"),
    ("ams2", "AMS2"),
];

pub fn render_game_profiles(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let sets = shell.backend.settings.read().clone();
    let snap = shell.backend.snapshot.read().clone();
    let vr = &snap.vr;
    let sim_filter = shell.gp_sim_filter.as_str();

    // Ensure a valid selected profile ID
    let visible_profiles: Vec<GameProfileConfig> = sets
        .game_profiles
        .profiles
        .iter()
        .filter(|p| sim_filter == "all" || p.sim_id == sim_filter)
        .cloned()
        .collect();

    let sel_prof = sets
        .game_profiles
        .get_by_id(&shell.selected_game_profile_id)
        .cloned()
        .or_else(|| visible_profiles.first().cloned())
        .or_else(|| sets.game_profiles.profiles.first().cloned())
        .unwrap_or_else(|| GameProfileConfig::default_for("iracing"));

    let sel_pid = sel_prof.profile_id.clone();
    let sel_sim = sel_prof.sim_id.clone();
    let is_active_for_sim = sets.game_profiles.is_active_profile(&sel_pid);
    let is_iracing = sel_sim == "iracing";
    let overlay_open = shell.launcher_overlay_window.is_some();

    // ===================== 1. INFORMATIONAL VR HEADSET & RUNTIME STATUS BAR (NO CHECK+FIX!) =====================
    let vr_bar = div()
        .p(px(10.0))
        .rounded(px(10.0))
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
                .flex_wrap()
                .items_center()
                .gap(px(7.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text())
                        .child("🥽 VR Status (Info Only)"),
                )
                .child(vr_info_pill(
                    "Headset",
                    &vr.headset_name
                        .as_deref()
                        .map(|n| format!("{n} ({})", vr.headset_source))
                        .unwrap_or_else(|| "Not Connected".into()),
                    vr.headset_connected,
                ))
                .child(vr_info_pill(
                    "OpenXR",
                    if vr.openxr_available {
                        &vr.openxr_runtime_name
                    } else {
                        "Not Available"
                    },
                    vr.openxr_available,
                ))
                .child(vr_info_pill(
                    "OpenVR",
                    if vr.openvr_available {
                        "Available"
                    } else {
                        "Not Available"
                    },
                    vr.openvr_available,
                ))
                .child(vr_info_pill(
                    "SteamVR",
                    if vr.steamvr_running {
                        "Running"
                    } else if vr.steamvr_available {
                        "Installed"
                    } else {
                        "Not Installed"
                    },
                    vr.steamvr_available || vr.steamvr_running,
                )),
        )
        .child(
            pill_btn("gp-rescan-vr", "↻ Rescan VR", false).on_click(cx.listener(|this, _, _, cx| {
                this.backend.rescan_vr_environment();
                cx.notify();
            })),
        );

    // ===================== 2. LEFT COLUMN: SIM FILTER + MULTI-PROFILE LIST =====================
    let mut filter_chips = div().flex().flex_wrap().gap(px(4.0));
    for &(fid, flbl) in SIM_FILTERS {
        let on = sim_filter == fid;
        let fid_s = fid.to_string();
        filter_chips = filter_chips.child(
            pill_btn(SharedString::from(format!("gp-flt-{fid}")), flbl, on).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.gp_sim_filter = fid_s.clone();
                    let first_id = this
                        .backend
                        .settings
                        .read()
                        .game_profiles
                        .profiles
                        .iter()
                        .find(|p| fid_s == "all" || p.sim_id == fid_s)
                        .map(|p| p.profile_id.clone());
                    if let Some(pid) = first_id {
                        this.select_game_profile(&pid, window, cx);
                    }
                    cx.notify();
                },
            )),
        );
    }

    let mut profile_list = div().flex().flex_col().gap(px(6.0));
    for (idx, p) in visible_profiles.iter().enumerate() {
        let is_sel = p.profile_id == sel_pid;
        let is_act = sets.game_profiles.is_active_profile(&p.profile_id);
        let sim_profile_count = sets
            .game_profiles
            .profiles
            .iter()
            .filter(|x| x.sim_id == p.sim_id)
            .count();
        let can_remove = sim_profile_count > 1;
        let is_confirming_del = matches!(
            &shell.pending_confirm,
            Some(PendingConfirm::DeleteGameProfile { profile_id, .. }) if profile_id == &p.profile_id
        );
        let pid_click = p.profile_id.clone();
        let pid_ask_del = p.profile_id.clone();
        let pname_ask_del = p.profile_name.clone();
        let pid_confirm_del = p.profile_id.clone();
        let hw_summary = format!(
            "{} · Brake: {}",
            p.rig_hardware.wheel_and_base.vendor, p.rig_hardware.brake.vendor
        );
        profile_list = profile_list.child(
            div()
                .id(SharedString::from(format!("gp-item-{idx}")))
                .p(px(9.0))
                .rounded(px(8.0))
                .bg(if is_confirming_del {
                    T::err_bg()
                } else if is_sel {
                    T::accent_bg()
                } else {
                    T::elevated()
                })
                .border_1()
                .border_color(if is_confirming_del {
                    T::err()
                } else if is_sel {
                    T::accent()
                } else if is_act {
                    T::border_strong()
                } else {
                    T::border()
                })
                .hover(|s| {
                    s.bg(if is_confirming_del {
                        T::err_bg()
                    } else if is_sel {
                        T::accent_bg()
                    } else {
                        T::hover()
                    })
                })
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_game_profile(&pid_click, window, cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(sim_badge(sim_short_badge(&p.sim_id)))
                                .child(
                                    div()
                                        .px(px(5.0))
                                        .py(px(1.0))
                                        .rounded(px(4.0))
                                        .bg(if p.display_mode == DisplayOutputMode::Vr {
                                            rgba(0x38BDF824)
                                        } else {
                                            T::surface()
                                        })
                                        .font_family("Consolas")
                                        .text_size(px(9.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if p.display_mode == DisplayOutputMode::Vr {
                                            T::cyan()
                                        } else {
                                            T::text_sec()
                                        })
                                        .child(p.display_mode.short_label()),
                                ),
                        )
                        .when(is_act, |d| {
                            d.child(
                                div()
                                    .px(px(5.5))
                                    .py(px(1.0))
                                    .rounded(px(999.0))
                                    .bg(T::ok_bg())
                                    .font_family("Consolas")
                                    .text_size(px(8.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::ok())
                                    .child("★ ACTIVE"),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text())
                        .child(p.profile_name.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_family("Consolas")
                                .text_size(px(9.5))
                                .text_color(T::muted())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(hw_summary),
                        )
                        .when(can_remove && !is_confirming_del, |d| {
                            d.child(
                                div()
                                    .id(SharedString::from(format!("gp-rm-ask-{idx}")))
                                    .px(px(6.0))
                                    .py(px(1.5))
                                    .rounded(px(4.0))
                                    .bg(T::surface())
                                    .border_1()
                                    .border_color(T::border())
                                    .hover(|s| {
                                        s.bg(T::err_bg())
                                            .border_color(T::err())
                                            .text_color(T::err())
                                    })
                                    .font_family("Consolas")
                                    .text_size(px(9.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text_sec())
                                    .cursor_pointer()
                                    .flex_shrink_0()
                                    .child("✕ Remove")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.pending_confirm =
                                            Some(PendingConfirm::DeleteGameProfile {
                                                profile_id: pid_ask_del.clone(),
                                                name: pname_ask_del.clone(),
                                            });
                                        cx.notify();
                                    })),
                            )
                        }),
                )
                // Second confirmation bar right on the target profile card!
                .when(is_confirming_del, |d| {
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
                                    .child(format!("Confirm delete \"{}\"?", p.profile_name)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("gp-rm-yes-{idx}")))
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .rounded(px(5.0))
                                            .bg(T::err())
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xFFFFFF))
                                            .cursor_pointer()
                                            .child("Confirm Delete")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.pending_confirm = None;
                                                let res = {
                                                    let mut s = this.backend.settings.write();
                                                    let r = s
                                                        .game_profiles
                                                        .delete_profile(&pid_confirm_del);
                                                    if r.is_ok() {
                                                        s.save();
                                                    }
                                                    r
                                                };
                                                match res {
                                                    Ok(msg) => {
                                                        this.backend.set_toast(msg);
                                                        if this.selected_game_profile_id
                                                            == pid_confirm_del
                                                        {
                                                            let first = this
                                                                .backend
                                                                .settings
                                                                .read()
                                                                .game_profiles
                                                                .profiles
                                                                .first()
                                                                .map(|x| x.profile_id.clone());
                                                            if let Some(first) = first {
                                                                this.select_game_profile(
                                                                    &first, window, cx,
                                                                );
                                                            }
                                                        }
                                                    }
                                                    Err(e) => this.backend.set_toast(e),
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("gp-rm-no-{idx}")))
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

    let dup_pid = sel_pid.clone();
    let default_add_sim = if sim_filter == "all" {
        sel_sim.clone()
    } else {
        sim_filter.to_string()
    };

    // Dedicated inline "+ Add Profile" creator panel (replaces confusing quick-add & orphan X buttons)
    let add_panel = if shell.gp_add_open {
        let mut game_pills = div().flex().flex_wrap().gap(px(4.0));
        for &(gid, glbl) in &SIM_FILTERS[1..] {
            let on = shell.gp_new_sim == gid;
            let gid_s = gid.to_string();
            game_pills = game_pills.child(
                pill_btn(SharedString::from(format!("gp-new-sim-{gid}")), glbl, on).on_click(
                    cx.listener(move |this, _, window, cx| {
                        this.gp_new_sim = gid_s.clone();
                        let mode_lbl = if this.gp_new_vr { "VR Mode" } else { "Normal Display" };
                        let suggested = format!("{} · {mode_lbl}", sim_display_name(&gid_s));
                        this.gp_new_name_input.update(cx, |st, cx| {
                            st.set_value(suggested, window, cx);
                        });
                        cx.notify();
                    }),
                ),
            );
        }

        Some(
            div()
                .p(px(10.0))
                .rounded(px(9.0))
                .bg(T::elevated())
                .border_1()
                .border_color(T::accent())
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
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::accent())
                                .child("Create New Game Profile"),
                        )
                        .child(
                            div()
                                .id("gp-add-close")
                                .text_size(px(10.5))
                                .text_color(T::muted())
                                .cursor_pointer()
                                .child("✕")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.gp_add_open = false;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(T::text_sec())
                        .child("1. Choose Game:"),
                )
                .child(game_pills)
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(T::text_sec())
                        .child("2. Display Output:"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(5.0))
                        .child(
                            pill_btn("gp-new-mode-flat", "🖥 Normal Display", !shell.gp_new_vr)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.gp_new_vr = false;
                                    let suggested = format!(
                                        "{} · Normal Display",
                                        sim_display_name(&this.gp_new_sim)
                                    );
                                    this.gp_new_name_input.update(cx, |st, cx| {
                                        st.set_value(suggested, window, cx);
                                    });
                                    cx.notify();
                                })),
                        )
                        .child(
                            pill_btn("gp-new-mode-vr", "🥽 VR Mode", shell.gp_new_vr).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.gp_new_vr = true;
                                    let suggested = format!(
                                        "{} · VR Mode",
                                        sim_display_name(&this.gp_new_sim)
                                    );
                                    this.gp_new_name_input.update(cx, |st, cx| {
                                        st.set_value(suggested, window, cx);
                                    });
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(T::text_sec())
                        .child("3. Profile Name:"),
                )
                .child(Input::new(&shell.gp_new_name_input).small())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .pt(px(2.0))
                        .child(
                            pill_btn("gp-new-confirm", "✓ Create Profile", true).on_click(
                                cx.listener(|this, _, window, cx| {
                                    let sim_id = this.gp_new_sim.clone();
                                    let mode = if this.gp_new_vr {
                                        DisplayOutputMode::Vr
                                    } else {
                                        DisplayOutputMode::FlatScreen
                                    };
                                    let typed = this
                                        .gp_new_name_input
                                        .read(cx)
                                        .value()
                                        .trim()
                                        .to_string();
                                    let new_id = {
                                        let mut s = this.backend.settings.write();
                                        let cnt = s
                                            .game_profiles
                                            .profiles
                                            .iter()
                                            .filter(|p| p.sim_id == sim_id)
                                            .count()
                                            + 1;
                                        let nm = if typed.is_empty() {
                                            format!(
                                                "{} · {} #{cnt}",
                                                sim_display_name(&sim_id),
                                                mode.short_label()
                                            )
                                        } else {
                                            typed
                                        };
                                        let id = s.game_profiles.add_profile(&sim_id, &nm, mode);
                                        s.save();
                                        id
                                    };
                                    this.gp_add_open = false;
                                    if this.gp_sim_filter != "all" && this.gp_sim_filter != sim_id {
                                        this.gp_sim_filter = "all".into();
                                    }
                                    this.select_game_profile(&new_id, window, cx);
                                    this.backend.set_toast("Created new game profile ✓");
                                }),
                            ),
                        )
                        .child(pill_btn("gp-new-cancel", "Cancel", false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.gp_add_open = false;
                                cx.notify();
                            }),
                        )),
                ),
        )
    } else {
        None
    };

    let left_col = div().w(px(310.0)).flex_shrink_0().child(modular_card(
        format!("Game Profiles ({})", sets.game_profiles.profiles.len()),
        shell.edit_layout,
        div()
            .font_family("Consolas")
            .text_size(px(9.5))
            .text_color(T::muted())
            .child("Multi-Profile"),
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(filter_chips)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        pill_btn(
                            "gp-open-add",
                            if shell.gp_add_open {
                                "− Close Add Form"
                            } else {
                                "+ Add Profile"
                            },
                            true,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.gp_add_open = !this.gp_add_open;
                            if this.gp_add_open {
                                this.gp_new_sim = default_add_sim.clone();
                                this.gp_new_vr = false;
                                let suggested = format!(
                                    "{} · Custom",
                                    sim_display_name(&default_add_sim)
                                );
                                this.gp_new_name_input.update(cx, |st, cx| {
                                    st.set_value(suggested, window, cx);
                                });
                            }
                            cx.notify();
                        })),
                    )
                    .child(pill_btn("gp-dup-prof", "⧉ Duplicate", false).on_click(cx.listener(
                        move |this, _, window, cx| {
                            let new_id = {
                                let mut s = this.backend.settings.write();
                                let id = s.game_profiles.duplicate_profile(&dup_pid);
                                if id.is_some() {
                                    s.save();
                                }
                                id
                            };
                            if let Some(id) = new_id {
                                this.select_game_profile(&id, window, cx);
                                this.backend.set_toast("Duplicated selected game profile ✓");
                            }
                        },
                    ))),
            )
            .when_some(add_panel, |d, panel| d.child(panel))
            .child(profile_list),
    ));

    // ===================== 3. RIGHT COLUMN: SELECTED PROFILE EDITOR =====================
    // 3A. Profile Identity, Display/VR Mode, Launch Mode & CLI Args Card
    let pid_save_meta = sel_pid.clone();
    let pid_set_act = sel_pid.clone();
    let sim_set_act = sel_sim.clone();
    let pid_launch_flat = sel_pid.clone();
    let pid_launch_vr = sel_pid.clone();
    let pid_mode_flat = sel_pid.clone();
    let pid_mode_vr = sel_pid.clone();
    let pid_ov_toggle = sel_pid.clone();
    let detected_iracing = detect_iracing_ui_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "Not found".into());

    let mut vr_rt_pills = div().flex().flex_wrap().items_center().gap(px(4.0));
    for &rt in VrRuntimePref::all() {
        let on = sel_prof.vr_runtime == rt;
        let pid_rt = sel_pid.clone();
        vr_rt_pills = vr_rt_pills.child(
            pill_btn(
                SharedString::from(format!("gp-vrrt-{:?}", rt)),
                rt.label(),
                on,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut s = this.backend.settings.write();
                if let Some(p) = s.game_profiles.get_by_id_mut(&pid_rt) {
                    p.vr_runtime = rt;
                }
                s.save();
                cx.notify();
            })),
        );
    }

    let mut launch_mode_pills = div().flex().flex_wrap().items_center().gap(px(4.0));
    for &lm in GameLaunchMode::all() {
        let on = sel_prof.launch_mode == lm;
        let pid_lm = sel_pid.clone();
        launch_mode_pills = launch_mode_pills.child(
            pill_btn(
                SharedString::from(format!("gp-lmode-{:?}", lm)),
                lm.label(),
                on,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut s = this.backend.settings.write();
                if let Some(p) = s.game_profiles.get_by_id_mut(&pid_lm) {
                    p.launch_mode = lm;
                }
                s.save();
                cx.notify();
            })),
        );
    }

    let profile_launch_card = modular_card(
        format!(
            "{} — Profile, VR / Display Mode & Launch Command",
            sel_prof.profile_name
        ),
        shell.edit_layout,
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.0))
            .when(!is_active_for_sim, |d| {
                d.child(
                    pill_btn("gp-make-active", "★ Set Active", false).on_click(cx.listener(
                        move |this, _, _, cx| {
                            let mut s = this.backend.settings.write();
                            s.game_profiles.set_active_profile(&sim_set_act, &pid_set_act);
                            s.save();
                            this.backend.set_toast("Set as active Game Profile ✓");
                            cx.notify();
                        },
                    )),
                )
            })
            .child({
                let active_sim = snap.watchdog.phase.active_sim_name().map(|s| s.to_string());
                let lbl = if let Some(ref running) = active_sim {
                    format!("🔒 {running} Active")
                } else {
                    "▶ Launch Flat".into()
                };
                pill_btn(
                    "gp-launch-flat",
                    lbl,
                    active_sim.is_none() && sel_prof.display_mode == DisplayOutputMode::FlatScreen,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.backend.launch_sim_profile(&pid_launch_flat, Some(false));
                    cx.notify();
                }))
            })
            .child({
                let active_sim = snap.watchdog.phase.active_sim_name().map(|s| s.to_string());
                let lbl: String = if active_sim.is_some() {
                    "🔒 Locked (Sim Running)".into()
                } else {
                    "🥽 Launch VR".into()
                };
                pill_btn(
                    "gp-launch-vr",
                    lbl,
                    active_sim.is_none() && sel_prof.display_mode == DisplayOutputMode::Vr,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.backend.launch_sim_profile(&pid_launch_vr, Some(true));
                    cx.notify();
                }))
            }),
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            // Name + CLI Launch Args inputs
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .w(px(230.0))
                            .child(Input::new(&shell.gp_name_input).small()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(220.0))
                            .child(Input::new(&shell.gp_cli_args_input).small()),
                    )
                    .child(
                        pill_btn("gp-save-inputs", "💾 Save Name & CLI Args", true).on_click(
                            cx.listener(move |this, _, _, cx| {
                                let nm = this.gp_name_input.read(cx).value().trim().to_string();
                                let cli = this.gp_cli_args_input.read(cx).value().trim().to_string();
                                let mut s = this.backend.settings.write();
                                if let Some(p) = s.game_profiles.get_by_id_mut(&pid_save_meta) {
                                    if !nm.is_empty() {
                                        p.profile_name = nm;
                                    }
                                    p.cli_launch_args = cli;
                                }
                                s.save();
                                this.backend.set_toast("Saved Game Profile name & CLI launch arguments ✓");
                                cx.notify();
                            }),
                        ),
                    ),
            )
            // Display Mode (Normal Display vs VR Mode) + VR Runtime selector
            .child(
                div()
                    .p(px(8.0))
                    .rounded(px(7.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(if sel_prof.display_mode == DisplayOutputMode::Vr {
                        T::cyan()
                    } else {
                        T::border()
                    })
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(T::text_sec())
                                    .child("Output Mode:"),
                            )
                            .child(
                                pill_btn(
                                    "gp-mode-flat",
                                    "🖥 Normal Display",
                                    sel_prof.display_mode == DisplayOutputMode::FlatScreen,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if let Some(p) = s.game_profiles.get_by_id_mut(&pid_mode_flat) {
                                        p.display_mode = DisplayOutputMode::FlatScreen;
                                    }
                                    s.save();
                                    cx.notify();
                                })),
                            )
                            .child(
                                pill_btn(
                                    "gp-mode-vr",
                                    "🥽 VR Mode",
                                    sel_prof.display_mode == DisplayOutputMode::Vr,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if let Some(p) = s.game_profiles.get_by_id_mut(&pid_mode_vr) {
                                        p.display_mode = DisplayOutputMode::Vr;
                                    }
                                    s.save();
                                    cx.notify();
                                })),
                            ),
                    )
                    .when(sel_prof.display_mode == DisplayOutputMode::Vr, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(T::text_sec())
                                        .child("VR Runtime:"),
                                )
                                .child(vr_rt_pills),
                        )
                    }),
            )
            // Launch Mode + iRacing Native Launcher note + Overlay toggle
            .child(
                div()
                    .p(px(8.0))
                    .rounded(px(7.0))
                    .bg(T::elevated())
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
                            .flex_wrap()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(T::text_sec())
                                    .child("Launch Function:"),
                            )
                            .child(launch_mode_pills),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                pill_btn(
                                    "gp-toggle-ov-en",
                                    if sel_prof.show_launcher_overlay {
                                        "◰ Launcher Overlay: ON"
                                    } else {
                                        "◰ Launcher Overlay: OFF"
                                    },
                                    sel_prof.show_launcher_overlay,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if let Some(p) = s.game_profiles.get_by_id_mut(&pid_ov_toggle) {
                                        p.show_launcher_overlay = !p.show_launcher_overlay;
                                    }
                                    s.save();
                                    cx.notify();
                                })),
                            )
                            .child(
                                pill_btn(
                                    "gp-preview-ov",
                                    if overlay_open {
                                        "✕ Hide Overlay"
                                    } else {
                                        "Preview Overlay"
                                    },
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_launcher_overlay_preview(cx);
                                })),
                            ),
                    ),
            )
            .when(is_iracing, |d| {
                d.child(
                    div()
                        .font_family("Consolas")
                        .text_size(px(9.5))
                        .text_color(T::ok())
                        .child(format!(
                            "✓ Native iRacing Launcher (Never Steam): {}",
                            sel_prof
                                .custom_launcher_path
                                .clone()
                                .unwrap_or(detected_iracing)
                        )),
                )
            }),
    );

    // 3B. Multi-Vendor Per-Function Hardware Matrix Card (Base+Wheel, Brake, Throttle, Clutch, Handbrake, Shifter)
    let hw_roles: &[(&str, &str, &DeviceAssignment)] = &[
        (
            "wheel_and_base",
            "Wheel Base & Steering Wheel",
            &sel_prof.rig_hardware.wheel_and_base,
        ),
        ("brake", "Brake Pedal", &sel_prof.rig_hardware.brake),
        ("throttle", "Throttle Pedal", &sel_prof.rig_hardware.throttle),
        ("clutch", "Clutch Pedal", &sel_prof.rig_hardware.clutch),
        ("handbrake", "Handbrake", &sel_prof.rig_hardware.handbrake),
        ("shifter", "Shifter", &sel_prof.rig_hardware.shifter),
    ];

    let mut hw_rows = div().flex().flex_col().gap(px(6.0));
    for (r_idx, &(role_key, role_title, assign)) in hw_roles.iter().enumerate() {
        let models = suggested_models_for(role_key, &assign.vendor);
        let profs = suggested_profiles_for(role_key, &assign.vendor);

        let mut vendor_pills = div().flex().flex_wrap().gap(px(3.0));
        for (v_idx, &vname) in RIG_VENDORS.iter().enumerate() {
            let active = assign.vendor.eq_ignore_ascii_case(vname);
            let pid_v = sel_pid.clone();
            let rk = role_key.to_string();
            let vn = vname.to_string();
            vendor_pills = vendor_pills.child(
                div()
                    .id(SharedString::from(format!("gp-hw-{r_idx}-v-{v_idx}")))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(if active { T::accent_cta() } else { T::surface() })
                    .border_1()
                    .border_color(if active { T::accent() } else { T::border() })
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(9.5))
                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                    .text_color(if active { T::cta_text() } else { T::text_sec() })
                    .cursor_pointer()
                    .when_some(crate::ui::vendor_icon_el(vname, 13.0), |d, ic| d.child(ic))
                    .child(vname)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut s = this.backend.settings.write();
                        if let Some(p) = s.game_profiles.get_by_id_mut(&pid_v) {
                            let target = match_role_mut(&mut p.rig_hardware, &rk);
                            target.vendor = vn.clone();
                            if let Some(&m0) = suggested_models_for(&rk, &vn).first() {
                                target.device_model = m0.into();
                            }
                            if let Some(&p0) = suggested_profiles_for(&rk, &vn).first() {
                                target.profile_slot = p0.into();
                            }
                        }
                        s.save();
                        cx.notify();
                    })),
            );
        }

        let mut model_pills = div().flex().flex_wrap().gap(px(3.0));
        for (m_idx, &mname) in models.iter().enumerate() {
            let active = assign.device_model == mname;
            let pid_m = sel_pid.clone();
            let rk = role_key.to_string();
            let mn = mname.to_string();
            model_pills = model_pills.child(
                div()
                    .id(SharedString::from(format!("gp-hw-{r_idx}-m-{m_idx}")))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(if active { T::accent_bg() } else { T::well() })
                    .border_1()
                    .border_color(if active { T::accent() } else { T::border() })
                    .text_size(px(9.5))
                    .text_color(if active { T::accent() } else { T::text_sec() })
                    .cursor_pointer()
                    .child(mname)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut s = this.backend.settings.write();
                        if let Some(p) = s.game_profiles.get_by_id_mut(&pid_m) {
                            match_role_mut(&mut p.rig_hardware, &rk).device_model = mn.clone();
                        }
                        s.save();
                        cx.notify();
                    })),
            );
        }

        let mut slot_pills = div().flex().flex_wrap().gap(px(3.0));
        for (p_idx, &pname) in profs.iter().enumerate() {
            let active = if role_key == "wheel_and_base"
                && assign.vendor.eq_ignore_ascii_case("Fanatec")
            {
                slot_index_to_label(sel_prof.default_dd2_slot) == pname
            } else {
                assign.profile_slot == pname
            };
            let pid_p = sel_pid.clone();
            let rk = role_key.to_string();
            let pn = pname.to_string();
            slot_pills = slot_pills.child(
                div()
                    .id(SharedString::from(format!("gp-hw-{r_idx}-p-{p_idx}")))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(if active { T::ok_bg() } else { T::well() })
                    .border_1()
                    .border_color(if active { T::ok() } else { T::border() })
                    .font_family("Consolas")
                    .text_size(px(9.5))
                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::NORMAL })
                    .text_color(if active { T::ok() } else { T::text_sec() })
                    .cursor_pointer()
                    .child(pname)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut s = this.backend.settings.write();
                        if let Some(p) = s.game_profiles.get_by_id_mut(&pid_p) {
                            match_role_mut(&mut p.rig_hardware, &rk).profile_slot = pn.clone();
                            if rk == "wheel_and_base"
                                && p.rig_hardware
                                    .wheel_and_base
                                    .vendor
                                    .eq_ignore_ascii_case("Fanatec")
                            {
                                p.default_dd2_slot = match p_idx {
                                    0 => 1,
                                    1 => 2,
                                    2 => 3,
                                    3 => 4,
                                    4 => 5,
                                    _ => 6,
                                };
                            }
                        }
                        s.save();
                        cx.notify();
                    })),
            );
        }

        hw_rows = hw_rows.child(
            div()
                .p(px(8.0))
                .rounded(px(7.0))
                .bg(T::elevated())
                .border_1()
                .border_color(T::border())
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::text())
                                .child(role_title),
                        )
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(9.5))
                                .text_color(T::cyan())
                                .child(format!(
                                    "{} · {} · {}",
                                    assign.vendor, assign.device_model, assign.profile_slot
                                )),
                        ),
                )
                .child(vendor_pills)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .child(model_pills)
                        .child(slot_pills),
                ),
        );
    }

    let hardware_card = modular_card(
        "Per-Function Multi-Vendor Rig Hardware Assignment",
        shell.edit_layout,
        div()
            .font_family("Consolas")
            .text_size(px(9.5))
            .text_color(T::muted())
            .child("Mix vendors freely per function (e.g. Simucube Brake + Fanatec Throttle/Clutch + Moza HB/Shifter)"),
        hw_rows,
    );

    // 3C. Quick AI Race Sequence, Live UIA Control Scanner & Bindings Card
    let learn_qr_hid = shell.qr_watcher.is_learning_hid(&sel_pid);
    let learn_qr_key = shell.qr_watcher.is_learning_key(&sel_pid);
    let qr_hid_lbl = sel_prof
        .quick_race_hid
        .as_ref()
        .map(|b| b.short_label())
        .unwrap_or_else(|| "Unbound".into());
    let qr_vk_lbl = sel_prof
        .quick_race_vk
        .map(vk_name)
        .unwrap_or_else(|| "Unbound".into());
    let qr_rec = shell.backend.quick_race_record.read().clone();
    let is_rec_this = qr_rec.recording && qr_rec.profile_id == sel_pid;
    let step_count = sel_prof.custom_click_steps.len();

    let mut ai_preset_pills = div().flex().flex_wrap().gap(px(4.0));
    for (idx, preset) in shell.cached_iracing_ai_presets.iter().take(10).enumerate() {
        let active = sel_prof.ai_preset_name == *preset;
        let pname = preset.clone();
        let pid_pre = sel_pid.clone();
        ai_preset_pills = ai_preset_pills.child(
            pill_btn(
                SharedString::from(format!("gp-ai-pre-{idx}")),
                pname.clone(),
                active,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let mut s = this.backend.settings.write();
                if let Some(p) = s.game_profiles.get_by_id_mut(&pid_pre) {
                    p.ai_preset_name = pname.clone();
                }
                s.save();
                cx.notify();
            })),
        );
    }

    let mut qr_quick_keys = div().flex().items_center().gap(px(4.0));
    for (vk, lbl) in [(0x74u32, "F5"), (0x75, "F6"), (0x76, "F7"), (0x77, "F8")] {
        let active = sel_prof.quick_race_vk == Some(vk);
        let pid_k = sel_pid.clone();
        qr_quick_keys = qr_quick_keys.child(
            pill_btn(SharedString::from(format!("gp-qr-vk-{vk}")), lbl, active).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.qr_watcher.cancel_learn();
                    let mut s = this.backend.settings.write();
                    if let Some(p) = s.game_profiles.get_by_id_mut(&pid_k) {
                        p.quick_race_vk = Some(vk);
                    }
                    s.save();
                    cx.notify();
                }),
            ),
        );
    }

    // Visible recorded steps with real UIA ControlType + Label badges
    let mut recorded_steps_row = div().flex().flex_wrap().items_center().gap(px(5.0));
    if sel_prof.custom_click_steps.is_empty() {
        recorded_steps_row = recorded_steps_row.child(
            div()
                .font_family("Consolas")
                .text_size(px(10.0))
                .text_color(if is_rec_this { T::warn() } else { T::muted() })
                .child(if is_rec_this {
                    "● Click controls in iRacing UI — each button label & type registers live in <2ms (Esc stops)"
                } else {
                    "No recorded steps — using Auto UI Automation. Click ● Record Sequence OR 🔍 Scan iRacing UI Controls below."
                }),
        );
    } else {
        for (idx, step) in sel_prof.custom_click_steps.iter().enumerate() {
            if idx > 0 {
                recorded_steps_row = recorded_steps_row.child(
                    div()
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::muted())
                        .child("→"),
                );
            }
            let pid_del = sel_pid.clone();
            let is_newest = is_rec_this && idx + 1 == step_count;
            let delay_s = step.delay_ms as f32 / 1000.0;
            let ct_tag = if step.control_type.is_empty() {
                String::new()
            } else {
                format!("[{}] ", step.control_type)
            };
            recorded_steps_row = recorded_steps_row.child(
                div()
                    .px(px(7.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(if is_newest { T::accent_bg() } else { T::surface() })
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
                            .bg(T::elevated())
                            .font_family("Consolas")
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::cyan())
                            .child(format!("#{}", idx + 1)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::text())
                                    .child(format!("{ct_tag}{}", step.label)),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(8.5))
                                    .text_color(T::muted())
                                    .child(format!(
                                        "({:.0}%, {:.0}%) · wait {:.1}s",
                                        step.rel_x * 100.0,
                                        step.rel_y * 100.0,
                                        delay_s
                                    )),
                            ),
                    )
                    .child({
                        let confirming_step = matches!(
                            &shell.pending_confirm,
                            Some(PendingConfirm::DeleteQuickRaceStep { profile_id, step_idx })
                                if profile_id == &pid_del && *step_idx == idx
                        );
                        let pid_ask = pid_del.clone();
                        let pid_yes = pid_del.clone();
                        if confirming_step {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("gp-step-yes-{idx}")))
                                        .px(px(6.0))
                                        .py(px(1.5))
                                        .rounded(px(4.0))
                                        .bg(T::err())
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .cursor_pointer()
                                        .child("Confirm")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.pending_confirm = None;
                                            let mut s = this.backend.settings.write();
                                            if let Some(p) =
                                                s.game_profiles.get_by_id_mut(&pid_yes)
                                            {
                                                if idx < p.custom_click_steps.len() {
                                                    p.custom_click_steps.remove(idx);
                                                }
                                            }
                                            s.save();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("gp-step-no-{idx}")))
                                        .px(px(5.0))
                                        .py(px(1.5))
                                        .rounded(px(4.0))
                                        .bg(T::surface())
                                        .border_1()
                                        .border_color(T::border())
                                        .text_size(px(9.5))
                                        .text_color(T::text_sec())
                                        .cursor_pointer()
                                        .child("Cancel")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.pending_confirm = None;
                                            cx.notify();
                                        })),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .id(SharedString::from(format!("gp-step-del-{idx}")))
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .hover(|s| s.bg(rgba(0xEF4444AA)).text_color(rgb(0xFFFFFF)))
                                .text_size(px(10.0))
                                .text_color(T::muted())
                                .cursor_pointer()
                                .child("✕")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.pending_confirm =
                                        Some(PendingConfirm::DeleteQuickRaceStep {
                                            profile_id: pid_ask.clone(),
                                            step_idx: idx,
                                        });
                                    cx.notify();
                                }))
                                .into_any_element()
                        }
                    }),
            );
        }
    }

    // Live Scanned iRacing UI Controls Picker (click any discovered button to append it by Label!)
    let mut scanned_chips = div().flex().flex_wrap().gap(px(4.0));
    for (s_idx, ctrl) in shell.scanned_iracing_controls.iter().take(30).enumerate() {
        let c = ctrl.clone();
        let pid_addc = sel_pid.clone();
        scanned_chips = scanned_chips.child(
            div()
                .id(SharedString::from(format!("gp-scan-c-{s_idx}")))
                .px(px(7.0))
                .py(px(3.0))
                .rounded(px(5.0))
                .bg(T::surface())
                .border_1()
                .border_color(T::border_strong())
                .hover(|s| s.bg(T::accent_bg()).border_color(T::accent()))
                .cursor_pointer()
                .font_family("Consolas")
                .text_size(px(9.5))
                .text_color(T::text())
                .child(format!("+ [{}] {}", c.control_type, c.label))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut s = this.backend.settings.write();
                    if let Some(p) = s.game_profiles.get_by_id_mut(&pid_addc) {
                        p.custom_click_steps.push(QuickRaceClickStep {
                            label: c.label.clone(),
                            control_type: c.control_type.clone(),
                            automation_id: c.automation_id.clone(),
                            rel_x: c.rel_x,
                            rel_y: c.rel_y,
                            delay_ms: 900,
                        });
                    }
                    s.save();
                    this.backend.set_toast(format!("Added [{}] \"{}\" to Quick Race sequence ✓", c.control_type, c.label));
                    cx.notify();
                })),
        );
    }

    let pid_bind_hid = sel_pid.clone();
    let pid_clr_hid = sel_pid.clone();
    let pid_bind_key = sel_pid.clone();
    let pid_clr_key = sel_pid.clone();
    let pid_rec = sel_pid.clone();
    let sim_rec = sel_sim.clone();
    let pid_add = sel_pid.clone();
    let sim_add = sel_sim.clone();
    let pid_test = sel_pid.clone();
    let pid_clr_steps = sel_pid.clone();

    let quickrace_card = modular_card(
        "Quick AI Race Automation, Label-Matched Steps & Rig Bindings",
        shell.edit_layout,
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(
                pill_btn("gp-scan-uia", "🔍 Scan iRacing UI Controls", false).on_click(
                    cx.listener(|this, _, _, cx| {
                        match scan_iracing_ui_controls() {
                            Ok(list) => {
                                let n = list.len();
                                this.scanned_iracing_controls = list;
                                this.backend.set_toast(format!(
                                    "Scanned {n} labeled clickable control(s) inside iRacing UI ✓"
                                ));
                            }
                            Err(e) => this.backend.set_toast(e),
                        }
                        cx.notify();
                    }),
                ),
            )
            .child(
                pill_btn(
                    "gp-rec-seq",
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
                        this.backend.start_quick_race_recording_for_profile(
                            &sim_rec,
                            Some(pid_rec.clone()),
                            true,
                        );
                    }
                    cx.notify();
                })),
            ),
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            // AI Presets row
            .when(is_iracing, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .p(px(8.0))
                        .rounded(px(7.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border())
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
                                            "AI Season / Preset (Selected: {})",
                                            if sel_prof.ai_preset_name.is_empty() {
                                                "Single Race"
                                            } else {
                                                &sel_prof.ai_preset_name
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
                )
            })
            // Quick Race Wheel/Rig Button & Keyboard Binding
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .p(px(8.0))
                    .rounded(px(7.0))
                    .bg(T::elevated())
                    .border_1()
                    .border_color(if learn_qr_hid || learn_qr_key {
                        T::warn()
                    } else {
                        T::border()
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(T::text_sec())
                                    .child(format!("Rig Button: 🎮 {qr_hid_lbl}")),
                            )
                            .child(
                                pill_btn(
                                    "gp-bind-hid",
                                    if learn_qr_hid { "✕ Cancel" } else { "🎯 Bind Button" },
                                    learn_qr_hid,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.qr_watcher.is_learning_hid(&pid_bind_hid) {
                                        this.qr_watcher.cancel_learn();
                                    } else {
                                        let hw = this.backend.snapshot.read().hardware.clone();
                                        this.qr_watcher.start_learn_hid(&pid_bind_hid, &hw);
                                        this.backend.set_toast(
                                            "Press any wheel / shifter / button-box button for Quick Race…",
                                        );
                                    }
                                    cx.notify();
                                })),
                            )
                            .child(pill_btn("gp-clr-hid", "Clear", false).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if let Some(p) = s.game_profiles.get_by_id_mut(&pid_clr_hid) {
                                        p.quick_race_hid = None;
                                    }
                                    s.save();
                                    cx.notify();
                                },
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(T::text_sec())
                                    .child(format!("Key: ⌨ {qr_vk_lbl}")),
                            )
                            .child(qr_quick_keys)
                            .child(
                                pill_btn(
                                    "gp-bind-key",
                                    if learn_qr_key { "✕ Cancel" } else { "Bind Key" },
                                    learn_qr_key,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.qr_watcher.is_learning_key(&pid_bind_key) {
                                        this.qr_watcher.cancel_learn();
                                    } else {
                                        this.qr_watcher.start_learn_key(&pid_bind_key);
                                    }
                                    cx.notify();
                                })),
                            )
                            .child(pill_btn("gp-clr-key", "Clear", false).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let mut s = this.backend.settings.write();
                                    if let Some(p) = s.game_profiles.get_by_id_mut(&pid_clr_key) {
                                        p.quick_race_vk = None;
                                    }
                                    s.save();
                                    cx.notify();
                                },
                            ))),
                    ),
            )
            // Recorded Steps Sequence Box
            .child(
                div()
                    .p(px(9.0))
                    .rounded(px(7.0))
                    .bg(T::well())
                    .border_1()
                    .border_color(if is_rec_this {
                        rgb(0xEF4444)
                    } else {
                        T::border()
                    })
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if is_rec_this { T::ok() } else { T::text_sec() })
                                    .child(if let Some(reg) = &qr_rec.last_registered {
                                        if is_rec_this || qr_rec.profile_id == sel_pid {
                                            reg.clone()
                                        } else {
                                            format!("Recorded Steps ({step_count}) · Matched by UIA Label first (keeps iRacing maximized)")
                                        }
                                    } else {
                                        format!("Recorded Steps ({step_count}) · Matched by UIA Label first (keeps iRacing maximized)")
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .when(!is_rec_this && step_count > 0, |d| {
                                        d.child(
                                            pill_btn("gp-append-seq", "+ Append Clicks", false)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.backend
                                                        .start_quick_race_recording_for_profile(
                                                            &sim_add,
                                                            Some(pid_add.clone()),
                                                            false,
                                                        );
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            pill_btn("gp-test-seq", "▶ Test Sequence", false)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.backend.trigger_quick_ai_race_for_profile(
                                                        &pid_test,
                                                        Some("Game Profiles Test"),
                                                    );
                                                    cx.notify();
                                                })),
                                        )
                                    })
                                    .child(pill_btn("gp-clr-seq", "Clear (Auto UI)", false).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.backend.stop_quick_race_recording();
                                            let mut s = this.backend.settings.write();
                                            if let Some(p) =
                                                s.game_profiles.get_by_id_mut(&pid_clr_steps)
                                            {
                                                p.custom_click_steps.clear();
                                            }
                                            s.save();
                                            this.backend.quick_race_record.write().last_registered =
                                                None;
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    )
                    .child(recorded_steps_row),
            )
            // Discovered Live iRacing UI Controls (click any to add by exact UIA label!)
            .when(!shell.scanned_iracing_controls.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(8.0))
                        .rounded(px(7.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::accent_border())
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::accent())
                                .child(format!(
                                    "Live iRacing UI Controls Found ({}) — click any button to add to sequence:",
                                    shell.scanned_iracing_controls.len()
                                )),
                        )
                        .child(scanned_chips),
                )
            }),
    );

    // ===================== 3B-2. PER-GAME COMPANION APPS & PROCESS POLICY CARD =====================
    let monitored_apps = snap.system.apps.clone();
    let prof_for_apply = sel_prof.clone();
    let mut app_policy_rows = div().flex().flex_col().gap(px(5.0));
    for (idx, app) in monitored_apps.iter().enumerate() {
        let cur_pol = sel_prof
            .app_policies
            .get(&app.name)
            .copied()
            .unwrap_or(AppProfilePolicy::UseGlobal);
        let global_on = sets
            .global_app_checks
            .get(&app.name)
            .copied()
            .unwrap_or(app.enabled);
        let mut pol_pills = div().flex().items_center().gap(px(4.0));
        for &pol in AppProfilePolicy::all() {
            let active = cur_pol == pol;
            let pid_pol = sel_pid.clone();
            let aname_pol = app.name.clone();
            let (bg, bd, fg) = if active {
                match pol {
                    AppProfilePolicy::RequireRunning => (T::ok_bg(), T::ok(), T::ok()),
                    AppProfilePolicy::MustBeStopped => (T::err_bg(), T::err(), T::err()),
                    AppProfilePolicy::UseGlobal => (T::accent_bg(), T::accent(), T::accent()),
                    AppProfilePolicy::Ignore => (T::surface(), T::border_strong(), T::text()),
                }
            } else {
                (T::surface(), T::border(), T::text_sec())
            };
            pol_pills = pol_pills.child(
                div()
                    .id(SharedString::from(format!("gp-app-pol-{idx}-{:?}", pol)))
                    .px(px(7.0))
                    .py(px(2.5))
                    .rounded(px(5.0))
                    .bg(bg)
                    .border_1()
                    .border_color(bd)
                    .hover(|s| s.bg(T::hover()))
                    .font_family("Consolas")
                    .text_size(px(9.5))
                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                    .text_color(fg)
                    .cursor_pointer()
                    .child(pol.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut s = this.backend.settings.write();
                        if let Some(p) = s.game_profiles.get_by_id_mut(&pid_pol) {
                            if pol == AppProfilePolicy::UseGlobal {
                                p.app_policies.remove(&aname_pol);
                            } else {
                                p.app_policies.insert(aname_pol.clone(), pol);
                            }
                        }
                        s.save();
                        cx.notify();
                    })),
            );
        }

        app_policy_rows = app_policy_rows.child(
            div()
                .px(px(9.0))
                .py(px(5.5))
                .rounded(px(6.0))
                .bg(T::elevated())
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
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .bg(if app.is_healthy() { T::ok() } else { T::muted() }),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text())
                                .child(app.name.clone()),
                        )
                        .child(
                            div()
                                .font_family("Consolas")
                                .text_size(px(9.5))
                                .text_color(T::muted())
                                .child(if global_on {
                                    "(Global: Checked)"
                                } else {
                                    "(Global: Ignored)"
                                }),
                        ),
                )
                .child(pol_pills),
        );
    }

    let app_policy_card = modular_card(
        format!(
            "Per-Game Companion Apps & Process Policy — {}",
            sel_prof.profile_name
        ),
        shell.edit_layout,
        pill_btn("gp-apply-app-pol-now", "⚡ Apply Policy Now", true).on_click(cx.listener(
            move |this, _, _, cx| {
                let notes = this.backend.apply_game_profile_app_policies(&prof_for_apply);
                this.backend.set_toast(if notes.is_empty() {
                    "All companion apps already match this profile's policy ✓".into()
                } else {
                    format!("Applied policy: {}", notes.join(" · "))
                });
                cx.notify();
            },
        )),
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(T::text_sec())
                    .child("Automatically enforced on game launch: 'Require ON' starts the app minimized, 'Force OFF' terminates it (e.g. close Marvin AIRA before launching LMU/ACE/AMS2), 'Global' inherits Apps & Installer checks."),
            )
            .child(app_policy_rows),
    );

    let right_col = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(profile_launch_card)
        .child(app_policy_card)
        .child(hardware_card)
        .child(quickrace_card);

    div()
        .flex_1()
        .min_h_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(vr_bar)
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_start()
                .gap(px(10.0))
                .child(left_col)
                .child(right_col),
        )
}

fn match_role_mut<'a>(
    hw: &'a mut crate::backend::iracing_quickrace::RigHardwareProfile,
    role_key: &str,
) -> &'a mut DeviceAssignment {
    match role_key {
        "wheel_and_base" => &mut hw.wheel_and_base,
        "brake" => &mut hw.brake,
        "throttle" => &mut hw.throttle,
        "clutch" => &mut hw.clutch,
        "handbrake" => &mut hw.handbrake,
        _ => &mut hw.shifter,
    }
}

fn sim_short_badge(sim_id: &str) -> &'static str {
    match sim_id {
        "iracing" => "iRacing",
        "lmu" => "LMU",
        "r3e" => "R3E",
        "ace" => "ACE",
        "acr" => "ACR",
        "ams2" => "AMS2",
        _ => "SIM",
    }
}

fn vr_info_pill(label: &str, value: &str, available: bool) -> Div {
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .bg(if available { T::ok_bg() } else { T::well() })
        .border_1()
        .border_color(if available { T::ok() } else { T::border() })
        .flex()
        .items_center()
        .gap(px(5.0))
        .font_family("Consolas")
        .text_size(px(10.0))
        .child(
            div()
                .text_color(if available { T::ok() } else { T::muted() })
                .font_weight(FontWeight::BOLD)
                .child(if available { "●" } else { "○" }),
        )
        .child(div().text_color(T::text_sec()).child(format!("{label}:")))
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_color(if available { T::text() } else { T::muted() })
                .child(value.to_string()),
        )
}

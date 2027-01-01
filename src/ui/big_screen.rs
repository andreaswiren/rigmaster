use crate::backend::fanatec_hid_tuning::slot_index_to_label;
use crate::backend::screen_power::{FocusedLayoutMode, ScreenIdlePhase};
use crate::backend::social_status::{DiscordStatus, SteamStatus};
use crate::backend::system_health;
use crate::theme::PitwallTheme as T;
use crate::ui::app_shell::RigmasterShell;
use crate::ui::hardware_assets::{sim_hero_image, sim_hero_image_variant, sim_icon_image};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// Fullscreen 10-Foot "Apex Glass" Big Screen Cockpit Mode.
/// Renders full-bleed 5K2K (5120×2160) motorsport artwork edge-to-edge on 21:9/5K2K displays
/// (zero top logo clipping!) and spans side-screens cleanly on NVIDIA Surround while keeping
/// interactive controls in a focused center zone, plus OLED Idle Dimming & Monitor Power-Off.
pub fn render_big_screen(shell: &RigmasterShell, cx: &mut Context<RigmasterShell>) -> Div {
    let snap = shell.backend.snapshot.read().clone();
    let sets = shell.backend.settings.read().clone();
    let bs_cfg = &sets.bigscreen_display;
    let power = &snap.screen_power;

    // Stage 2 Blackout: 100% pure OLED black (click anywhere to wake immediately)
    if power.phase == ScreenIdlePhase::Blackout {
        return div().size_full().bg(rgb(0x000000)).child(
            div()
                .id("bs-blackout-screen")
                .size_full()
                .bg(rgb(0x000000))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.backend.wake_screen_now();
                    cx.notify();
                })),
        );
    }

    let brand = &sets.brand;
    let hw = &snap.hardware;
    let f = &hw.fanatec;
    let batt = &snap.headset_battery;
    let disp = &snap.displays;
    let social = &snap.social;
    let sims = &snap.watchdog.sims;
    let extra_open = shell.extra_screen_window.is_some();

    let sim_idx = if sims.is_empty() {
        0
    } else {
        shell.bs_sim_idx % sims.len()
    };
    let active_sim = sims.get(sim_idx);

    let sim_accent_hex = active_sim.map(|s| s.accent_hex).unwrap_or(0x38BDF8);
    let sim_accent = rgb(sim_accent_hex);
    let sim_glow_border = rgba((sim_accent_hex << 8) | 0x7A);

    let total_drifts = snap.total_drifts();
    let stopped_req = snap
        .system
        .apps
        .iter()
        .filter(|a| a.enabled && !a.running)
        .count();
    let ready = total_drifts == 0;

    let active_slot_lbl = slot_index_to_label(f.setup_index.clamp(1, 6));
    let disp_summary = disp
        .live_displays
        .first()
        .map(|d| format!("{}×{} @ {}Hz", d.width, d.height, d.refresh_hz))
        .unwrap_or_else(|| "Display".into());
    let clock_str = chrono::Local::now().format("%H:%M").to_string();

    let hs_str = match (batt.headset_online, batt.headset_pct, batt.dock_battery_pct) {
        (true, Some(p), Some(d)) => format!("🎧 {p}% · Dock {d}%"),
        (false, _, Some(d)) => format!("🎧 Standby · Dock {d}%"),
        _ => "🎧 --".into(),
    };

    let ig_pct = (shell.rig_visual.throttle_ignition_01 * 100.0).round() as u32;
    let waiting_neutral = shell.rig_visual.waiting_neutral_pedals;
    let paused_by_bg_sim = shell.rig_visual.paused_by_bg_sim;
    let hud_open = shell.has_overlay();

    // ===================== 1. FLOATING VISIONOS TOP CAPSULE BAR =====================
    let top_bar = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        // Left Brand + Readiness Capsule
        .child(
            div()
                .px(px(16.0))
                .py(px(9.0))
                .rounded(px(999.0))
                .bg(T::surface())
                .border_1()
                .border_color(T::border_strong())
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded(px(7.0))
                        .overflow_hidden()
                        .flex_shrink_0()
                        .child(
                            img(crate::ui::hardware_assets::app_wheel_icon())
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::text())
                                .child(brand.brand_name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(T::muted())
                                .child(brand.brand_tagline.clone()),
                        ),
                )
                .child(div().w(px(1.0)).h(px(20.0)).bg(T::border()))
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(3.5))
                        .rounded(px(999.0))
                        .bg(if ready { T::ok_bg() } else { T::warn_bg() })
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if ready { T::ok() } else { T::warn() })
                        .child(if ready {
                            "● ALL SYSTEMS NOMINAL".into()
                        } else {
                            format!("▲ {total_drifts} DRIFT(S) — PULL HANDBRAKE TO FIX")
                        }),
                ),
        )
        // Right Telemetry + Social Privacy + Exit Capsule
        .child(
            div()
                .px(px(14.0))
                .py(px(7.0))
                .rounded(px(999.0))
                .bg(T::surface())
                .border_1()
                .border_color(T::border_strong())
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(11.5))
                .child(
                    div()
                        .font_family("Consolas")
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::accent())
                        .child(format!("DD2 {active_slot_lbl} · FF {}% · BRF {}%", f.ff, f.brf)),
                )
                .child({
                    let cs_on = shell.backend.settings.read().childsafe.enabled;
                    div()
                        .id("bs-childsafe-btn")
                        .px(px(9.0))
                        .py(px(3.5))
                        .rounded(px(999.0))
                        .bg(if cs_on { T::warn_bg() } else { T::elevated() })
                        .border_1()
                        .border_color(if cs_on { T::warn() } else { T::border() })
                        .hover(|s| s.bg(T::hover()))
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if cs_on { T::warn() } else { T::text_sec() })
                        .cursor_pointer()
                        .child(if cs_on { "🛡 1Nm LOCKED" } else { "🛡 Childsafe" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            let is_on = this.backend.settings.read().childsafe.enabled;
                            if is_on {
                                if this.childsafe_unlock_armed {
                                    this.childsafe_unlock_armed = false;
                                    this.backend.disable_childsafe_lock();
                                } else {
                                    this.childsafe_unlock_armed = true;
                                    this.backend.set_toast("Click '🛡 1Nm LOCKED' again to confirm unlocking 25 Nm");
                                }
                            } else {
                                this.childsafe_unlock_armed = false;
                                this.backend.enable_childsafe_lock();
                            }
                            cx.notify();
                        }))
                })
                .child(div().w(px(1.0)).h(px(16.0)).bg(T::border()))
                .child(
                    div()
                        .font_family("Consolas")
                        .text_color(T::text_sec())
                        .child(disp_summary),
                )
                .child(div().w(px(1.0)).h(px(16.0)).bg(T::border()))
                .child(
                    div()
                        .font_family("Consolas")
                        .text_color(T::cyan())
                        .child(hs_str),
                )
                .child(div().w(px(1.0)).h(px(16.0)).bg(T::border()))
                // One-Click Stealth (Steam Invisible + Discord Offline)
                .child(
                    div()
                        .id("bs-stealth-btn")
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(999.0))
                        .bg(if social.stealth_active {
                            T::warn_bg()
                        } else {
                            T::elevated()
                        })
                        .border_1()
                        .border_color(if social.stealth_active {
                            T::warn()
                        } else {
                            T::border()
                        })
                        .hover(|s| s.bg(T::hover()))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if social.stealth_active {
                            T::warn()
                        } else {
                            T::text_sec()
                        })
                        .cursor_pointer()
                        .child(if social.stealth_active {
                            "🕶 STEALTH ON"
                        } else {
                            "● ONLINE"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.backend.toggle_stealth_mode();
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .font_family("Consolas")
                        .font_weight(FontWeight::BOLD)
                        .text_color(T::text())
                        .child(clock_str.clone()),
                )
                .when(bs_cfg.keep_pc_unlocked, |d| {
                    d.child(
                        div()
                            .px(px(7.0))
                            .py(px(2.5))
                            .rounded(px(999.0))
                            .bg(T::ok_bg())
                            .font_family("Consolas")
                            .text_size(px(9.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::ok())
                            .child("🔓 UNLOCKED"),
                    )
                })
                .child(
                    div()
                        .id("bs-extra-screen-btn")
                        .px(px(10.0))
                        .py(px(4.5))
                        .rounded(px(999.0))
                        .bg(if extra_open { T::accent_bg() } else { T::elevated() })
                        .border_1()
                        .border_color(if extra_open { T::accent() } else { T::border_strong() })
                        .hover(|s| s.bg(T::hover()).border_color(T::accent()))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if extra_open { T::accent() } else { T::text() })
                        .cursor_pointer()
                        .child(if extra_open { "🖥 Extra: ON" } else { "🖥 Extra Screen" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_extra_screen(cx);
                        })),
                )
                .child(
                    div()
                        .id("bs-dim-now-btn")
                        .px(px(9.0))
                        .py(px(4.5))
                        .rounded(px(999.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border_strong())
                        .hover(|s| s.bg(T::hover()).border_color(T::accent()))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(T::text_sec())
                        .cursor_pointer()
                        .child("🌙 Dim")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.backend
                                .trigger_manual_screen_phase(ScreenIdlePhase::Dimmed, false);
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id("bs-minimize-btn")
                        .px(px(11.0))
                        .py(px(4.5))
                        .rounded(px(999.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border_strong())
                        .hover(|s| s.bg(T::hover()).border_color(T::accent()))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(T::text())
                        .cursor_pointer()
                        .child("— Minimize")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.minimize_big_screen(cx);
                        })),
                )
                .child(
                    div()
                        .id("bs-exit-desktop")
                        .px(px(11.0))
                        .py(px(4.5))
                        .rounded(px(999.0))
                        .bg(T::elevated())
                        .border_1()
                        .border_color(T::border_strong())
                        .hover(|s| s.bg(T::hover()).border_color(T::accent()))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(T::text())
                        .cursor_pointer()
                        .child("⤡ Desktop")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_big_screen(false, cx);
                        })),
                ),
        );

    // ===================== 2. PANORAMIC APEX GLASS HERO STAGE =====================
    let sim_id = active_sim
        .map(|s| s.id.clone())
        .unwrap_or_else(|| "iracing".into());
    let sim_name = active_sim
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "iRacing".into());
    let active_prof = sets
        .game_profiles
        .get(&sim_id)
        .cloned()
        .unwrap_or_else(|| crate::backend::iracing_quickrace::GameProfileConfig::default_for(&sim_id));
    let sim_profiles: Vec<crate::backend::iracing_quickrace::GameProfileConfig> = sets
        .game_profiles
        .profiles
        .iter()
        .filter(|p| p.sim_id == sim_id)
        .cloned()
        .collect();
    let wheel_bound_badge = active_prof.wheel_bound_badge();
    let prof_hw_summary = active_prof.hardware_summary_line();
    let sim_is_vr = active_prof.display_mode == crate::backend::vr_runtime::DisplayOutputMode::Vr;
    let sim_id_vr_toggle = sim_id.clone();
    let vr_headset_connected = snap.vr.headset_connected;
    let sim_uses_native_launcher = active_sim
        .map(|s| s.id == "iracing" || s.native_launcher_exe.is_some())
        .unwrap_or(false);
    // Live companion app policy summary built directly from this Game Profile + Global App Checks
    let sim_apps_str = {
        use crate::backend::iracing_quickrace::AppProfilePolicy;
        let mut req_apps = Vec::new();
        let mut stop_apps = Vec::new();
        for a in &snap.system.apps {
            let global_on = sets
                .global_app_checks
                .get(&a.name)
                .copied()
                .unwrap_or(a.enabled);
            match active_prof.effective_app_policy(&a.name, global_on) {
                AppProfilePolicy::RequireRunning => req_apps.push(a.name.clone()),
                AppProfilePolicy::MustBeStopped => stop_apps.push(a.name.clone()),
                _ => {}
            }
        }
        let mut segs = Vec::new();
        if !req_apps.is_empty() {
            segs.push(format!("Apps: {}", req_apps.join(" · ")));
        }
        if !stop_apps.is_empty() {
            segs.push(format!("Force OFF: {}", stop_apps.join(", ")));
        }
        if segs.is_empty() {
            active_sim
                .map(|s| format!("Stack: {}", s.companion_apps.join(" · ")))
                .unwrap_or_default()
        } else {
            segs.join("  ·  ")
        }
    };
    let sim_installed = active_sim.map(|s| s.installed).unwrap_or(false);
    let sim_to_launch = active_sim.cloned();
    let (hero_art_label, hero_art_total, hero_art) =
        match sim_hero_image_variant(&sim_id, shell.bs_art_offset) {
            Some((lbl, tot, img)) => (lbl, tot, Some(img)),
            None => ("5K2K".into(), 1, sim_hero_image(&sim_id)),
        };
    let hero_art_cur_num = (shell.bs_art_offset % hero_art_total.max(1)) + 1;
    let hero_icon = sim_icon_image(&sim_id);
    let sim_short_for_icon = active_sim
        .map(|s| s.short_name.clone())
        .unwrap_or_else(|| "iR".into());

    // Transparent panoramic Hero Stage — sits directly over the full-bleed 5K2K (5120×2160)
    // edge-to-edge backdrop so the upper-right game logotype & hero cars are NEVER clipped!
    let hero_stage = div()
        .flex_1()
        .min_h(px(290.0))
        .flex()
        .flex_col()
        .justify_end()
        .child(
            div()
                .w_full()
                .px(px(6.0))
                .pb(px(10.0))
                .flex()
                .flex_row()
                .items_end()
                .justify_between()
                .gap(px(28.0))
                // Left Hero Info & Giant CTAs
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(10.0))
                                        .py(px(3.5))
                                        .rounded(px(999.0))
                                        .bg(rgba(0x090E18CC))
                                        .border_1()
                                        .border_color(rgba(0xFFFFFF2E))
                                        .font_family("Consolas")
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(sim_accent)
                                        .child(wheel_bound_badge),
                                )
                                // Active Game Profile badge / live 1-click multi-profile switcher
                                .child({
                                    if sim_profiles.len() <= 1 {
                                        div()
                                            .px(px(10.0))
                                            .py(px(3.5))
                                            .rounded(px(999.0))
                                            .bg(rgba(0x090E18CC))
                                            .border_1()
                                            .border_color(rgba(0xFFFFFF2E))
                                            .font_family("Consolas")
                                            .text_size(px(10.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xE2E8F0))
                                            .child(format!("◈ {}", active_prof.profile_name))
                                    } else {
                                        let mut prof_row = div()
                                            .px(px(4.0))
                                            .py(px(2.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(0x090E18CC))
                                            .border_1()
                                            .border_color(rgba(0xFFFFFF2E))
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0));
                                        for (p_idx, p) in sim_profiles.iter().enumerate() {
                                            let is_cur = p.profile_id == active_prof.profile_id;
                                            let sim_k = p.sim_id.clone();
                                            let pid_k = p.profile_id.clone();
                                            let pname_k = p.profile_name.clone();
                                            let short_lbl = p
                                                .profile_name
                                                .split(" · ")
                                                .nth(1)
                                                .unwrap_or(&p.profile_name)
                                                .to_string();
                                            let slot_short = p.wheel_setup_label();
                                            prof_row = prof_row.child(
                                                div()
                                                    .id(SharedString::from(format!("bs-prof-pick-{p_idx}")))
                                                    .px(px(8.0))
                                                    .py(px(2.0))
                                                    .rounded(px(999.0))
                                                    .bg(if is_cur { T::accent_cta() } else { rgba(0xFFFFFF0A) })
                                                    .font_family("Consolas")
                                                    .text_size(px(10.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(if is_cur { T::cta_text() } else { rgb(0xCBD5E1) })
                                                    .cursor_pointer()
                                                    .child(format!("◈ {short_lbl} ({slot_short})"))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        {
                                                            let mut s = this.backend.settings.write();
                                                            s.game_profiles.set_active_profile(&sim_k, &pid_k);
                                                            s.save();
                                                        }
                                                        this.backend.set_toast(format!(
                                                            "Active Game Profile → {pname_k}"
                                                        ));
                                                        cx.notify();
                                                    })),
                                            );
                                        }
                                        prof_row
                                    }
                                })
                                // Live 5K2K Multi-Artwork Switcher (cycles all 5 dark & vivid daylight scenes)
                                .when(hero_art_total > 1, |d| {
                                    d.child(
                                        div()
                                            .px(px(8.0))
                                            .py(px(2.5))
                                            .rounded(px(999.0))
                                            .bg(rgba(0x090E18CC))
                                            .border_1()
                                            .border_color(rgba(0xFFFFFF2E))
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .font_family("Consolas")
                                            .text_size(px(10.5))
                                            .child(
                                                div()
                                                    .id("bs-art-prev")
                                                    .px(px(4.0))
                                                    .cursor_pointer()
                                                    .text_color(T::accent())
                                                    .child("◀")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.bs_art_offset =
                                                            this.bs_art_offset.wrapping_sub(1);
                                                        this.bs_last_art_cycle =
                                                            std::time::Instant::now();
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .text_color(rgb(0xE2E8F0))
                                                    .child(format!(
                                                        "5K2K {hero_art_cur_num}/{hero_art_total} · {hero_art_label}"
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id("bs-art-next")
                                                    .px(px(4.0))
                                                    .cursor_pointer()
                                                    .text_color(T::accent())
                                                    .child("▶")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.bs_art_offset =
                                                            this.bs_art_offset.wrapping_add(1);
                                                        this.bs_last_art_cycle =
                                                            std::time::Instant::now();
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                })
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(3.5))
                                                .rounded(px(999.0))
                                                .bg(rgba(0x090E18CC))
                                                .border_1()
                                                .border_color(if sim_installed { T::ok() } else { T::warn() })
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if sim_installed { T::ok() } else { T::warn() })
                                                .child(if sim_installed && sim_uses_native_launcher {
                                                    "● NATIVE LAUNCHER (NO STEAM)"
                                                } else if sim_installed {
                                                    "● STEAM INSTALLED"
                                                } else {
                                                    "○ NOT DETECTED"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(3.5))
                                                .rounded(px(999.0))
                                                .bg(rgba(0x090E18CC))
                                                .border_1()
                                                .border_color(if ready { T::ok() } else { T::warn() })
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if ready { T::ok() } else { T::warn() })
                                                .child(if ready {
                                                    "✓ READY TO RACE".into()
                                                } else {
                                                    format!("▲ {total_drifts} DRIFTS ({stopped_req} APP STOPPED)")
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(14.0))
                                        .child(
                                            div()
                                                .w(px(52.0))
                                                .h(px(52.0))
                                                .rounded(px(12.0))
                                                .bg(rgba(0x090E18DD))
                                                .border_1()
                                                .border_color(sim_glow_border)
                                                .overflow_hidden()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .flex_shrink_0()
                                                .child(if let Some(icon) = hero_icon {
                                                    img(icon)
                                                        .w(px(44.0))
                                                        .h(px(44.0))
                                                        .rounded(px(8.0))
                                                        .object_fit(ObjectFit::Contain)
                                                        .into_any_element()
                                                } else {
                                                    div()
                                                        .font_family("Consolas")
                                                        .text_size(px(17.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(sim_accent)
                                                        .child(sim_short_for_icon)
                                                        .into_any_element()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(48.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(0xF8FAFC))
                                                .child(sim_name.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .text_color(rgba(0xE2E8F0E6))
                                        .child(format!("{prof_hw_summary}  ·  {sim_apps_str}")),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(12.0))
                                        .pt(px(8.0))
                                        // Primary Launch Pill (locked automatically if any racing sim is already active!)
                                        .child({
                                            let active_sim_running = snap.watchdog.phase.active_sim_name().map(|s| s.to_string());
                                            let locked_by_active = active_sim_running.is_some();
                                            div()
                                                .id("bs-hero-launch")
                                                .px(px(24.0))
                                                .py(px(13.0))
                                                .rounded(px(999.0))
                                                .bg(if locked_by_active {
                                                    T::warn_bg()
                                                } else if ig_pct > 0 {
                                                    T::ok()
                                                } else {
                                                    T::accent_cta()
                                                })
                                                .when(locked_by_active, |d| d.border_1().border_color(T::warn()))
                                                .when(!locked_by_active, |d| d.hover(|s| s.bg(T::accent())))
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if locked_by_active {
                                                    T::warn()
                                                } else {
                                                    T::cta_text()
                                                })
                                                .cursor(if locked_by_active {
                                                    CursorStyle::Arrow
                                                } else {
                                                    CursorStyle::PointingHand
                                                })
                                                .child(if let Some(ref running) = active_sim_running {
                                                    format!("🔒 {running} IS RUNNING — EXIT ACTIVE SIM FIRST")
                                                } else if ig_pct > 0 {
                                                    format!("▶ IGNITION {ig_pct}% — HOLD THROTTLE…")
                                                } else if sim_is_vr {
                                                    format!("🥽 LAUNCH {} IN VR (OR HOLD THROTTLE)", sim_name.to_uppercase())
                                                } else {
                                                    format!("▶ LAUNCH {} (OR HOLD THROTTLE)", sim_name.to_uppercase())
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(ref s) = sim_to_launch {
                                                        this.backend.launch_sim_entry(s);
                                                        cx.notify();
                                                    }
                                                }))
                                        })
                                // 1-Click VR / Normal Display Mode Toggle for active sim
                                .child(
                                    div()
                                        .id("bs-hero-vr-toggle")
                                        .px(px(18.0))
                                        .py(px(13.0))
                                        .rounded(px(999.0))
                                        .bg(if sim_is_vr {
                                            rgba(0x38BDF82C)
                                        } else {
                                            T::elevated()
                                        })
                                        .border_1()
                                        .border_color(if sim_is_vr {
                                            T::cyan()
                                        } else {
                                            T::border_strong()
                                        })
                                        .hover(|s| s.bg(T::hover()))
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if sim_is_vr { T::cyan() } else { T::text() })
                                        .cursor_pointer()
                                        .child(if sim_is_vr {
                                            format!(
                                                "🥽 VR MODE ({}){}",
                                                active_prof.vr_runtime.label(),
                                                if vr_headset_connected { " ●" } else { "" }
                                            )
                                        } else {
                                            "🖥 NORMAL DISPLAY (Click for VR)".into()
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let (mode, pname) = {
                                                let mut s = this.backend.settings.write();
                                                let res = s.game_profiles.toggle_vr_for_sim(&sim_id_vr_toggle);
                                                s.save();
                                                res
                                            };
                                            this.backend.set_toast(format!(
                                                "Switched to {} ({})",
                                                pname,
                                                mode.label()
                                            ));
                                            cx.notify();
                                        })),
                                )
                                // Handbrake Fixes Pill
                                .child(
                                    div()
                                        .id("bs-hero-fixes")
                                        .px(px(20.0))
                                        .py(px(13.0))
                                        .rounded(px(999.0))
                                        .bg(if ready { T::elevated() } else { T::warn_bg() })
                                        .border_1()
                                        .border_color(if ready { T::border_strong() } else { T::warn() })
                                        .hover(|s| s.bg(T::hover()))
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if ready { T::text() } else { T::warn() })
                                        .cursor_pointer()
                                        .child(if ready {
                                            "⚡ Pitwall Fixes & Apps (Pull HBP)".into()
                                        } else {
                                            format!("⚡ Fix {total_drifts} Issue(s) · Pull Handbrake")
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.bs_drawer_open = !this.bs_drawer_open;
                                            cx.notify();
                                        })),
                                )
                                // Pitwall HUD Armed Toggle
                                .child(
                                    div()
                                        .id("bs-hero-hud")
                                        .px(px(16.0))
                                        .py(px(13.0))
                                        .rounded(px(999.0))
                                        .bg(if hud_open { T::accent_bg() } else { T::elevated() })
                                        .border_1()
                                        .border_color(if hud_open { T::accent() } else { T::border_strong() })
                                        .hover(|s| s.bg(T::hover()))
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if hud_open { T::accent() } else { T::text_sec() })
                                        .cursor_pointer()
                                        .child(if hud_open {
                                            "◰ Pitwall HUD: ACTIVE"
                                        } else {
                                            "◰ Pitwall HUD: OFF (0% CPU in game)"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_sound_overlay(cx);
                                        })),
                                ),
                        ),
                )
                // Right Liquid Ignition & Live Driving-Rig Telemetry Pod (dark frosted glass over hero art)
                .child(
                    div()
                        .w(px(330.0))
                        .p(px(18.0))
                        .rounded(px(18.0))
                        .bg(rgba(0x070B14CC))
                        .border_1()
                        .border_color(rgba(0xFFFFFF2A))
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(T::text_sec())
                                        .child("THROTTLE IGNITION & RIG LIVE"),
                                )
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if paused_by_bg_sim {
                                            T::warn()
                                        } else if waiting_neutral {
                                            T::accent()
                                        } else {
                                            T::ok()
                                        })
                                        .child(if paused_by_bg_sim {
                                            "SIM IN BG · CLICK"
                                        } else if waiting_neutral {
                                            "STEER READY · ARMING"
                                        } else if ig_pct > 0 {
                                            "IGNITING"
                                        } else {
                                            "● ARMED"
                                        }),
                                ),
                        )
                        // Liquid Ignition Progress Bar
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .flex()
                                        .justify_between()
                                        .font_family("Consolas")
                                        .text_size(px(11.5))
                                        .child(div().text_color(T::text_sec()).child("Launch Ignition (Hold Gas >70%)"))
                                        .child(
                                            div()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(if ig_pct > 0 { T::ok() } else { T::accent() })
                                                .child(format!("{ig_pct}%")),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(10.0))
                                        .rounded(px(999.0))
                                        .bg(T::elevated())
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative((ig_pct as f32 / 100.0).max(0.03)))
                                                .rounded(px(999.0))
                                                .bg(if ig_pct > 75 { T::ok() } else { T::accent() }),
                                        ),
                                ),
                        )
                        // Live Axis Bars (Steer, Gas, Brake, Clutch, Handbrake)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .font_family("Consolas")
                                .text_size(px(11.0))
                                .child(rig_mini_bar(
                                    "STEER",
                                    &format!("{:+.1}°", hw.steer_deg),
                                    ((hw.steer_deg + 90.0) / 180.0).clamp(0.0, 1.0),
                                    T::accent(),
                                ))
                                .child(rig_mini_bar(
                                    "GAS",
                                    &format!("{:.0}%", hw.throttle_pct),
                                    (hw.throttle_pct / 100.0).clamp(0.0, 1.0),
                                    T::ok(),
                                ))
                                .child(rig_mini_bar(
                                    "BRAKE",
                                    &format!("{:.0}%", hw.brake_pct),
                                    (hw.brake_pct / 100.0).clamp(0.0, 1.0),
                                    T::err(),
                                ))
                                .child(rig_mini_bar(
                                    "CLUTCH",
                                    &format!("{:.0}%", hw.clutch_pct),
                                    (hw.clutch_pct / 100.0).clamp(0.0, 1.0),
                                    T::cyan(),
                                ))
                                .child(rig_mini_bar(
                                    "HBP",
                                    &format!("{:.0}%", hw.moza_hb_out * 100.0),
                                    hw.moza_hb_out.clamp(0.0, 1.0),
                                    T::warn(),
                                )),
                        )
                        .when_some(shell.rig_visual.last_input_hint.clone(), |d, hint| {
                            d.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(3.5))
                                    .rounded(px(6.0))
                                    .bg(T::accent_bg())
                                    .font_family("Consolas")
                                    .text_size(px(10.0))
                                    .text_color(T::accent())
                                    .child(format!("Last Rig Input: {hint}")),
                            )
                        }),
                ),
        );

    // ===================== 3. BOTTOM 2-ROW DOCK (SIMS OR PITWALL SERVICE DECK) =====================
    let row_header = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id("bs-row-sims")
                        .px(px(12.0))
                        .py(px(4.0))
                        .rounded(px(999.0))
                        .bg(if shell.bs_row_idx == 0 { T::accent_bg() } else { T::surface() })
                        .border_1()
                        .border_color(if shell.bs_row_idx == 0 { T::accent() } else { T::border() })
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if shell.bs_row_idx == 0 { T::accent() } else { T::text_sec() })
                        .cursor_pointer()
                        .child("ROW 1 · RACING SIMS (6)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.bs_row_idx = 0;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id("bs-row-pitwall")
                        .px(px(12.0))
                        .py(px(4.0))
                        .rounded(px(999.0))
                        .bg(if shell.bs_row_idx == 1 { T::accent_bg() } else { T::surface() })
                        .border_1()
                        .border_color(if shell.bs_row_idx == 1 { T::accent() } else { T::border() })
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if shell.bs_row_idx == 1 { T::accent() } else { T::text_sec() })
                        .cursor_pointer()
                        .child("ROW 2 · PITWALL APPS, DD2 SLOTS & STEAM/DISCORD")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.bs_row_idx = 1;
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .font_family("Consolas")
                .text_size(px(10.5))
                .text_color(T::muted())
                .child("MOZA SGP SHIFTER ▲▼ TO SWITCH ROW"),
        );

    let dock_content = if shell.bs_row_idx == 0 {
        // Full-width edge-to-edge 21:9 carousel strip (zero dead space on left/right!)
        let mut sim_row = div()
            .w_full()
            .flex()
            .gap(px(10.0));
        for (idx, sim) in sims.iter().enumerate() {
            let selected = idx == sim_idx;
            let accent = rgb(sim.accent_hex);
            let card_prof = sets
                .game_profiles
                .get(&sim.id)
                .cloned()
                .unwrap_or_else(|| crate::backend::iracing_quickrace::GameProfileConfig::default_for(&sim.id));
            let card_prof_count = sets
                .game_profiles
                .profiles
                .iter()
                .filter(|p| p.sim_id == sim.id)
                .count();
            let card_mode_tag = if card_prof.display_mode == crate::backend::vr_runtime::DisplayOutputMode::Vr {
                "VR"
            } else {
                "Flat"
            };
            let card_slot = card_prof.wheel_setup_label();
            let slot_s = if card_prof_count > 1 {
                let sub = card_prof
                    .profile_name
                    .split(" · ")
                    .nth(1)
                    .unwrap_or(&card_prof.profile_name);
                format!("{sub} · {card_slot} ({card_prof_count})")
            } else {
                format!("{card_mode_tag} · {card_slot}")
            };
            let card_art = sim_hero_image(&sim.id);
            let card_icon = sim_icon_image(&sim.id);
            sim_row = sim_row.child(
                div()
                    .id(SharedString::from(format!("bs-sim-card-{idx}")))
                    .flex_1()
                    .min_w_0()
                    .rounded(px(14.0))
                    .bg(if selected { T::elevated() } else { T::surface() })
                    .when(selected, |d| d.border_2().border_color(accent))
                    .when(!selected, |d| d.border_1().border_color(rgba(0xFFFFFF22)))
                    .hover(|s| s.bg(T::hover()).border_color(accent))
                    .opacity(if selected { 1.0 } else { 0.88 })
                    .overflow_hidden()
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    // Full 21:9 aspect-matched cover-art stage (edge-to-edge fill, crisp rounded top)
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(138.0))
                            .rounded_t(px(12.0))
                            .bg(rgb(0x050811))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when_some(card_art, |d, art| {
                                d.child(
                                    img(art)
                                        .size_full()
                                        .rounded_t(px(12.0))
                                        .object_fit(ObjectFit::Cover),
                                )
                            })
                            .child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(36.0))
                                    .bg(linear_gradient(
                                        0.0,
                                        linear_color_stop(rgba(0x060A14CC), 0.0),
                                        linear_color_stop(rgba(0x060A1400), 1.0),
                                    )),
                            ),
                    )
                    // Crisp game icon + title + bound DD2 slot + status indicator strip (unobstructed art above!)
                    .child(
                        div()
                            .px(px(11.0))
                            .py(px(9.0))
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(
                                div()
                                    .w(px(30.0))
                                    .h(px(30.0))
                                    .rounded(px(7.0))
                                    .bg(T::well())
                                    .border_1()
                                    .border_color(if selected { accent } else { T::border() })
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .child(if let Some(icon) = card_icon {
                                        img(icon)
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .rounded(px(5.0))
                                            .object_fit(ObjectFit::Contain)
                                            .into_any_element()
                                    } else {
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(accent)
                                            .child(sim.short_name.clone())
                                            .into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.5))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(T::text())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(sim.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(10.0))
                                            .text_color(if selected { accent } else { T::text_sec() })
                                            .child(slot_s),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.5))
                                            .rounded(px(5.0))
                                            .bg(T::well())
                                            .border_1()
                                            .border_color(if selected { accent } else { T::border() })
                                            .font_family("Consolas")
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(accent)
                                            .child(sim.short_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .w(px(8.0))
                                            .h(px(8.0))
                                            .rounded_full()
                                            .bg(if sim.installed { T::ok() } else { T::muted() }),
                                    ),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.bs_sim_idx = idx;
                        this.bs_last_art_cycle = std::time::Instant::now();
                        cx.notify();
                    })),
            );
        }
        sim_row
    } else {
        // Row 2: Pitwall Service Lane (Fix All + DD2 Slots + Steam/Discord Status + Companion Apps)
        let mut slot_btns = div().flex().gap(px(5.0));
        for s_idx in 1u8..=6 {
            let lbl = slot_index_to_label(s_idx);
            let active = f.setup_index == s_idx;
            slot_btns = slot_btns.child(
                div()
                    .id(SharedString::from(format!("bs-slot-{s_idx}")))
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(if active { T::accent_cta() } else { T::well() })
                    .border_1()
                    .border_color(if active { T::accent() } else { T::border() })
                    .text_size(px(11.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if active { rgb(0x06090F) } else { T::text() })
                    .cursor_pointer()
                    .child(lbl)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.backend.request_fanatec_select_slot(s_idx);
                        cx.notify();
                    })),
            );
        }

        let mut steam_btns = div().flex().gap(px(4.0));
        for &st in SteamStatus::all() {
            let active = social.steam_status == st;
            steam_btns = steam_btns.child(
                div()
                    .id(SharedString::from(format!("bs-steam-{:?}", st)))
                    .px(px(9.0))
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .bg(if active { T::accent_cta() } else { T::well() })
                    .border_1()
                    .border_color(if active { T::accent() } else { T::border() })
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if active { rgb(0x06090F) } else { T::text_sec() })
                    .cursor_pointer()
                    .child(st.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.backend.set_steam_status(st);
                        cx.notify();
                    })),
            );
        }

        let mut disc_btns = div().flex().gap(px(4.0));
        for &st in DiscordStatus::all() {
            let active = social.discord_status == st;
            disc_btns = disc_btns.child(
                div()
                    .id(SharedString::from(format!("bs-disc-{:?}", st)))
                    .px(px(9.0))
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .bg(if active { T::accent_cta() } else { T::well() })
                    .border_1()
                    .border_color(if active { T::accent() } else { T::border() })
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if active { rgb(0x06090F) } else { T::text_sec() })
                    .cursor_pointer()
                    .child(st.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.backend.set_discord_status(st);
                        cx.notify();
                    })),
            );
        }

        div()
            .flex()
            .gap(px(10.0))
            .child(
                div()
                    .id("bs-row2-fixall")
                    .w(px(230.0))
                    .p(px(14.0))
                    .rounded(px(16.0))
                    .bg(if ready { T::surface() } else { T::warn_bg() })
                    .border_1()
                    .border_color(if ready { T::border() } else { T::warn() })
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if ready { T::ok() } else { T::warn() })
                            .child(format!("⚡ FIX ALL ({total_drifts})")),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(T::text_sec())
                            .child("Start missing apps & sync profiles"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.run_fix_all();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(14.0))
                    .rounded(px(16.0))
                    .bg(T::surface())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::text())
                            .child("◎ Fanatec DD2 Active Slot"),
                    )
                    .child(slot_btns),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(14.0))
                    .rounded(px(16.0))
                    .bg(T::surface())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::text())
                            .child("Steam Status"),
                    )
                    .child(steam_btns),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(14.0))
                    .rounded(px(16.0))
                    .bg(T::surface())
                    .border_1()
                    .border_color(T::border())
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::text())
                            .child("Discord Status"),
                    )
                    .child(disc_btns),
            )
    };

    // ===================== 4. HANDBRAKE PITWALL FIXES & APPS DRAWER =====================
    let mut drawer_apps = div().flex().flex_wrap().gap(px(8.0));
    for (idx, app) in snap.system.apps.iter().enumerate() {
        let app_clone = app.clone();
        let is_run = app.running;
        drawer_apps = drawer_apps.child(
            div()
                .id(SharedString::from(format!("bs-drw-app-{idx}")))
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .bg(if is_run { T::ok_bg() } else { T::warn_bg() })
                .border_1()
                .border_color(if is_run { T::ok() } else { T::warn() })
                .hover(|s| s.bg(T::hover()))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(T::text())
                .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(if is_run { T::ok() } else { T::warn() }))
                .child(app.name.clone())
                .child(
                    div()
                        .font_family("Consolas")
                        .text_size(px(10.5))
                        .text_color(if is_run { T::accent() } else { T::ok() })
                        .child(if is_run { "↻ Restart" } else { "▶ Launch" }),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let res = if app_clone.running {
                        system_health::restart_app_minimized(&app_clone)
                    } else {
                        system_health::launch_app_minimized(
                            &app_clone.launch_path,
                            &app_clone.launch_args,
                            &app_clone.kill_match,
                        )
                    };
                    match res {
                        Ok(m) => this.backend.set_toast(m),
                        Err(e) => this.backend.set_toast(e),
                    }
                    this.backend.force_refresh_slow();
                    cx.notify();
                })),
        );
    }

    let handbrake_drawer = div()
        .p(px(16.0))
        .rounded(px(18.0))
        .bg(T::elevated())
        .border_1()
        .border_color(T::accent())
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.5))
                                .rounded(px(999.0))
                                .bg(T::warn_bg())
                                .text_size(px(10.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::warn())
                                .child("MOZA HBP HANDBRAKE DRAWER"),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::text())
                                .child("Pitwall Quick Fixes, Companion Apps & Stealth Privacy"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("bs-drw-fixall")
                                .px(px(14.0))
                                .py(px(6.0))
                                .rounded(px(999.0))
                                .bg(T::accent_cta())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::cta_text())
                                .cursor_pointer()
                                .child(format!("⚡ FIX ALL ({total_drifts})"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_fix_all();
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("bs-drw-close")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(999.0))
                                .bg(T::surface())
                                .border_1()
                                .border_color(T::border_strong())
                                .text_size(px(11.0))
                                .text_color(T::text())
                                .cursor_pointer()
                                .child("Brake / Close")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.bs_drawer_open = false;
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(drawer_apps);

    // ===================== 5. RECOMMENDED RIG CONTROLLER FOOTER LEGEND =====================
    let toggle_hint = shell
        .backend
        .settings
        .read()
        .rig_controller
        .bigscreen_toggle_hint()
        .map(|h| format!("   ·   {h}: Open/Min"))
        .unwrap_or_default();
    let footer_legend = div()
        .px(px(14.0))
        .py(px(8.0))
        .rounded(px(999.0))
        .bg(T::surface())
        .border_1()
        .border_color(T::border())
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .font_family("Consolas")
        .text_size(px(10.5))
        .text_color(T::text_sec())
        .child(format!(
            "◄► STEER (±{:.0}°{}) / FUNKYSWITCH / ARROWS: Select Sim   ·   GAS (>70%) / ENTER: Launch   ·   BRAKE / ESC: Back",
            sets.rig_controller.steer_deadzone_deg,
            if sets.rig_controller.steer_hold_repeat { " Repeat" } else { " Center-Flick" }
        ))
        .child(format!(
            "HBP HANDBRAKE: Pitwall Fixes   ·   SGP ▲▼: Row   ·   PADDLES: DD2 Slot   ·   CLUTCH: HUD{toggle_hint}"
        ));

    // Compute Surround / Ultrawide focused center width (while outer 5K2K canvas always covers 100% full-bleed!)
    let total_display_w: u32 = disp.live_displays.iter().map(|d| d.width).sum();
    let is_surround_span = disp.surround_active || total_display_w > 4600;
    let focused_max_w: Option<f32> = match bs_cfg.focused_layout_mode {
        FocusedLayoutMode::Auto => {
            if is_surround_span {
                Some(2560.0)
            } else {
                None // Full edge-to-edge on 16:9 / 21:9 / 5K2K single displays
            }
        }
        FocusedLayoutMode::Center1920 => Some(1920.0),
        FocusedLayoutMode::Ultrawide2560 => Some(2560.0),
        FocusedLayoutMode::FullEdgeToEdge => None,
    };

    let dim_alpha = ((bs_cfg.idle_dim_opacity_pct.clamp(40, 92) as u32) * 255 / 100) as u32;
    let full_clock_str = chrono::Local::now().format("%H:%M:%S").to_string();
    let full_date_str = chrono::Local::now().format("%A, %d %B").to_string();

    let _sim_ambient_glow = rgba((sim_accent_hex << 8) | 0x1E);

    // Transparent Foreground Hero Stage sitting directly over the full-bleed 5K2K backdrop:
    // Leaves 100% of the 5K2K artwork edge-to-edge from x=0 to x=width with ZERO black pillarboxes!
    let unobstructed_hero_viewport = div()
        .relative()
        .flex_1()
        .min_h(px(360.0))
        .w_full()
        .flex()
        .flex_col()
        .justify_end()
        .px(px(6.0))
        .pb(px(6.0))
        .child(hero_stage);

    // Outer FULL-BLEED 5K2K Apex Glass Shell:
    // - Slim dedicated Top Bar ABOVE the 5K2K hero canvas (100% of every game logo unobstructed!)
    // - True edge-to-edge 5K2K (5120×2160) motorsport artwork filling 100% of screen width (zero left/right gaps!)
    // - Full-width Bottom Pitwall Launcher Dock floating smoothly over bottom gradient
    div()
        .relative()
        .size_full()
        .bg(rgb(0x050811))
        .overflow_hidden()
        .flex()
        .flex_col()
        // Dedicated Slim Top Bar ABOVE Hero Canvas (zero overlap with top-right game logos!)
        .child(
            div()
                .flex_shrink_0()
                .w_full()
                .px(px(16.0))
                .py(px(7.0))
                .bg(rgb(0x050811))
                .border_b_1()
                .border_color(rgba(0xFFFFFF14))
                .child(top_bar),
        )
        // Full-Bleed Edge-to-Edge 5K2K Stage + Floating Foreground Controls & Bottom Dock
        .child(
            div()
                .relative()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .flex()
                .flex_col()
                .items_center()
                // FULL-BLEED EDGE-TO-EDGE 5K2K (5120×2160) HERO BACKDROP (pixel 0 to pixel width, zero pillarboxes!)
                .when_some(hero_art, |d, art| {
                    d.child(
                        div()
                            .absolute()
                            .inset_0()
                            .overflow_hidden()
                            .child(
                                img(art)
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            ),
                    )
                })
                // Soft left-edge readability scrim behind hero title/buttons (center & right cars/logos stay 100% vivid!)
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(rgba(0x050812B0), 0.0),
                            linear_color_stop(rgba(0x05081200), 0.34),
                        )),
                )
                // Subtle bottom-edge atmospheric fade behind the floating bottom dock
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(340.0))
                        .bg(linear_gradient(
                            0.0,
                            linear_color_stop(rgba(0x04070DF0), 0.0),
                            linear_color_stop(rgba(0x04070D00), 1.0),
                        )),
                )
                // Main Focused Cockpit Layer (expands 100% vertically, respects focused width, optional Surround side wings)
                .child(
                    div()
                        .relative()
                        .size_full()
                        .px(px(16.0))
                        .py(px(10.0))
                        .flex()
                        .flex_row()
                        .items_stretch()
                        .justify_center()
                        .gap(px(16.0))
                // Left Surround Side-Wing (visible automatically on Surround / wide multi-screen spans)
                .when(is_surround_span && bs_cfg.cover_side_screens && focused_max_w.is_some(), |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w(px(220.0))
                            .p(px(24.0))
                            .rounded(px(22.0))
                            .bg(rgba(0x080D18DD))
                            .border_1()
                            .border_color(rgba(0xFFFFFF1C))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::accent())
                                    .child("LEFT WING · PITWALL CLOCK"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(58.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xF8FAFC))
                                            .child(full_clock_str.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(16.0))
                                            .text_color(rgba(0xE2E8F0CC))
                                            .child(full_date_str.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(11.0))
                                    .text_color(T::text_sec())
                                    .child(format!("Surround Span · {} active display(s)", disp.live_displays.len())),
                            ),
                    )
                })
                // Focused Center Interactive Cockpit (Top Bar + Unobstructed 5K2K Stage + Separated Bottom Launcher Dock)
                .child(
                    div()
                        .w_full()
                        .when_some(focused_max_w, |d, mw| d.max_w(px(mw)))
                        .h_full()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(9.0))
                        .child(unobstructed_hero_viewport)
                        .when(shell.bs_drawer_open, |d| d.child(handbrake_drawer))
                        // Separated Bottom Pitwall Dock (NEVER covers the hero cars above!)
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(12.0))
                                .py(px(9.0))
                                .rounded(px(16.0))
                                .bg(rgba(0x070B15EE))
                                .border_1()
                                .border_color(rgba(0xFFFFFF18))
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(row_header)
                                .child(dock_content)
                                .child(footer_legend),
                        ),
                )
                // Right Surround Side-Wing (live telemetry & system status on right monitor)
                .when(is_surround_span && bs_cfg.cover_side_screens && focused_max_w.is_some(), |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w(px(220.0))
                            .p(px(24.0))
                            .rounded(px(22.0))
                            .bg(rgba(0x050812AA))
                            .border_1()
                            .border_color(rgba(0xFFFFFF1C))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(T::accent())
                                    .child("RIGHT WING · RIG STATUS"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .font_family("Consolas")
                                    .text_size(px(13.0))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if ready { T::ok() } else { T::warn() })
                                            .child(if ready {
                                                "● ALL SYSTEMS READY".into()
                                            } else {
                                                format!("▲ {total_drifts} DRIFT(S)")
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_color(T::text())
                                            .child(format!("DD2 {active_slot_lbl} · FF {}% · BRF {}%", f.ff, f.brf)),
                                    )
                                    .child(
                                        div()
                                            .text_color(T::text_sec())
                                            .child(format!("CPU {:.0}% · RAM {:.1}G", snap.system.cpu_pct, snap.system.ram_used_gb)),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(10.5))
                                    .text_color(T::muted())
                                    .child(format!("5K2K Art · {hero_art_label}")),
                            ),
                    )
                }),
            ),
        )
        // Stage 1 OLED Idle Dimming Veil (click anywhere or move wheel/pedal/mouse to wake!)
        .when(power.phase == ScreenIdlePhase::Dimmed, |d| {
            d.child(
                div()
                    .id("bs-dim-veil")
                    .absolute()
                    .inset_0()
                    .bg(rgba(dim_alpha))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(72.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgba(0xF8FAFC66))
                            .child(full_clock_str.clone()),
                    )
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(13.0))
                            .text_color(rgba(0x94A3B877))
                            .child("BIG SCREEN DIMMED · Move wheel, pedal, mouse, or click to wake"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.backend.wake_screen_now();
                        cx.notify();
                    })),
            )
        })
}

fn rig_mini_bar(label: &str, val_str: &str, frac: f32, color: Rgba) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(div().w(px(46.0)).text_color(T::muted()).child(label.to_string()))
        .child(
            div()
                .flex_1()
                .h(px(6.0))
                .rounded(px(999.0))
                .bg(T::elevated())
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(frac.clamp(0.0, 1.0)))
                        .rounded(px(999.0))
                        .bg(color),
                ),
        )
        .child(
            div()
                .w(px(44.0))
                .text_color(color)
                .child(val_str.to_string()),
        )
}

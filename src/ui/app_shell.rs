use crate::backend::{
    autostart, config_timeline,
    iracing_quickrace::{
        QuickRaceBindEvent, QuickRaceBindingWatcher, ScannedUiControl, scan_iracing_ai_presets,
    },
    marvin_ffb,
    nvidia_surround::{self, DisplayInfo, SupportedDisplayMode},
    rig_controller::{
        BigScreenMinimizeAction, BigScreenToggleEvent, BigScreenToggleWatcher,
        RigControllerEngine, RigControllerVisualState, RigNavAction, vk_name,
    },
    system_health, tray,
};
use crate::state::{ActiveWorkspace, AppBackend, OsdPosition};
use crate::theme::PitwallTheme as T;
use crate::ui::extra_screen_window::ExtraScreenView;
use crate::ui::launcher_overlay::GameLauncherOverlayView;
use crate::ui::monitor_id_overlay::MonitorIdBadgeView;
use crate::ui::osd_popup::OsdPopupView;
use crate::ui::sound_overlay::SoundOverlayView;
use crate::ui::{
    audio_view, big_screen, compliance_view, dashboard, displays_view, game_profiles_view,
    hardware_view, installer_view, pill_btn, render_led_meters, settings_view, timeline_view,
};
use gpui_kit::component::input::{EditorState, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// Concept C — "Modular Pitwall" GPUI Application Shell
/// Slim 52px icon rail + 38px Workspace Ribbon with [Edit Layout] + modular bento viewport + 44px persistent live telemetry strip.
/// Two-step confirmation state required before any destructive delete or full snapshot restore.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingConfirm {
    DeleteGameProfile { profile_id: String, name: String },
    DeleteQuickRaceStep { profile_id: String, step_idx: usize },
    DeleteDisplayProfile { name: String },
    DeleteAppSnapshot { id: String, label: String },
    RestoreAppSnapshot { id: String, label: String },
    DeleteCustomAppCheck { id: String, name: String },
}

pub struct RigmasterShell {
    pub backend: AppBackend,
    pub workspace: ActiveWorkspace,
    pub edit_layout: bool,
    pub timeline_filter: String,
    pub selected_diff_target: Option<String>,
    pub selected_diff_event: Option<u64>,
    pub config_search_input: Entity<InputState>,
    pub config_editor: Entity<EditorState>,
    pub brand_name_input: Entity<InputState>,
    pub brand_tagline_input: Entity<InputState>,
    pub config_edit_mode: bool,
    pub editing_config_path: Option<String>,
    pub selected_marvin_idx: usize,
    pub hardware_tab: u8, // 0 = Live Inputs & HID, 1 = 5-Brand Catalog & Profiles
    pub catalog_brand_idx: usize,
    pub selected_fanatec_slot: Option<u8>, // None = follow active base slot, Some(1..=6) = inspect S_1..S_5 / A_S
    pub installer_filter: u8, // 0 = All, 1 = Missing, 2 = SimCore, 3 = Hardware, 4 = Utilities
    pub installer_selected: HashSet<String>,
    // Custom App Running Checks inline creator (e.g. Crew Chief)
    pub custom_app_add_open: bool,
    pub custom_app_name_input: Entity<InputState>,
    pub custom_app_proc_input: Entity<InputState>,
    pub custom_app_path_input: Entity<InputState>,
    // Two-step confirmation state before unlocking Childsafe 1 Nm FFB cap
    pub childsafe_unlock_armed: bool,
    // Temporary SimHub Bass Shaker test state (ephemeral — always resets safely to 20% direct)
    pub shaker_direct_mode: bool,
    pub shaker_direct_level_pct: u8,
    // Fullscreen Big Screen Cockpit Mode & Driving-Rig Navigation State
    pub big_screen_mode: bool,
    pub bs_sim_idx: usize,
    pub bs_row_idx: u8,
    pub bs_drawer_open: bool,
    pub bs_art_offset: usize,
    pub bs_last_art_cycle: std::time::Instant,
    bs_needs_window_sync: bool,
    pub extra_screen_window: Option<WindowHandle<ExtraScreenView>>,
    pub extra_folder_input: Entity<InputState>,
    pub rig_engine: RigControllerEngine,
    pub rig_visual: RigControllerVisualState,
    pub bs_toggle_watcher: BigScreenToggleWatcher,
    pub qr_watcher: QuickRaceBindingWatcher,
    pub selected_game_profile: String,
    pub selected_game_profile_id: String,
    pub gp_sim_filter: String,
    pub gp_name_input: Entity<InputState>,
    pub gp_cli_args_input: Entity<InputState>,
    // Dedicated "+ Add Profile" inline creation form state
    pub gp_add_open: bool,
    pub gp_new_sim: String,
    pub gp_new_vr: bool,
    pub gp_new_name_input: Entity<InputState>,
    // Universal two-step confirmation for all destructive deletes & full config rollbacks
    pub pending_confirm: Option<PendingConfirm>,
    // Configs workspace mode: 0 = Game & Sim Configs, 1 = Rigmaster Full App Snapshots
    pub timeline_mode: usize,
    pub app_snap_filter: String,
    pub selected_app_snap_id: Option<String>,
    pub app_snap_diff_vs_live: bool,
    pub snapshot_custom_dir_input: Entity<InputState>,
    pub scanned_iracing_controls: Vec<ScannedUiControl>,
    pub cached_iracing_ai_presets: Vec<String>,
    pub launcher_overlay_window: Option<AnyWindowHandle>,
    pub launcher_overlay_opening: bool,
    pub launcher_overlay_manual_preview: bool,
    // Interactive Monitor Setup Layout Editor & Physical Monitor ID Badges
    pub display_draft: Vec<DisplayInfo>,
    pub display_draft_dirty: bool,
    pub selected_display_idx: usize,
    pub display_move_step_px: i32,
    pub display_modes_cache: HashMap<String, Vec<SupportedDisplayMode>>,
    pub display_drag_state: Option<(usize, f32, f32, i32, i32, f32)>,
    pub show_monitor_ids: bool,
    pub monitor_id_windows: Vec<AnyWindowHandle>,
    last_watchdog_running: bool,
    overlay_window: Option<AnyWindowHandle>,
    osd_window: Option<AnyWindowHandle>,
    osd_opening: bool,
    osd_last_placement: Option<(OsdPosition, Option<String>, u32)>,
    osd_last_id: Option<u64>,
}

impl RigmasterShell {
    pub fn has_overlay(&self) -> bool {
        self.overlay_window.is_some()
    }

    pub fn select_game_profile(
        &mut self,
        profile_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self
            .backend
            .settings
            .read()
            .game_profiles
            .get_by_id(profile_id)
            .cloned();
        if let Some(p) = found {
            self.selected_game_profile_id = p.profile_id.clone();
            self.selected_game_profile = p.sim_id.clone();
            self.qr_watcher.cancel_learn();
            let nm = p.profile_name.clone();
            let cli = p.cli_launch_args.clone();
            self.gp_name_input.update(cx, |st, cx| {
                st.set_value(nm, window, cx);
            });
            self.gp_cli_args_input.update(cx, |st, cx| {
                st.set_value(cli, window, cx);
            });
        }
        cx.notify();
    }

    pub fn open_config_in_editor(
        &mut self,
        full_path: &str,
        content: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = content.to_string();
        self.config_editor.update(cx, |ed, cx| {
            ed.set_value(text, window, cx);
        });
        self.editing_config_path = Some(full_path.to_string());
        self.config_edit_mode = true;
        cx.notify();
    }

    pub fn new(
        backend: AppBackend,
        tray_rx: mpsc::Receiver<tray::TrayCommand>,
        start_bigscreen: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let config_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search keys, values, or config lines…")
        });
        let config_editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .searchable(true)
        });
        let (init_brand_name, init_brand_tag) = {
            let b = &backend.settings.read().brand;
            (b.brand_name.clone(), b.brand_tagline.clone())
        };
        let brand_name_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("Brand Name (e.g. RIGMASTER)");
            st.set_value(init_brand_name, window, cx);
            st
        });
        let brand_tagline_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("Tagline (e.g. APEX GLASS PITWALL)");
            st.set_value(init_brand_tag, window, cx);
            st
        });
        let (init_gp_id, init_gp_sim, init_gp_name, init_gp_cli) = {
            let s = backend.settings.read();
            let p = s
                .game_profiles
                .get("iracing")
                .or_else(|| s.game_profiles.profiles.first())
                .cloned()
                .unwrap_or_else(|| {
                    crate::backend::iracing_quickrace::GameProfileConfig::default_for("iracing")
                });
            (p.profile_id, p.sim_id, p.profile_name, p.cli_launch_args)
        };
        let gp_name_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("Profile Name (e.g. iRacing · VR OpenXR)");
            st.set_value(init_gp_name, window, cx);
            st
        });
        let gp_cli_args_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("CLI Launch Args (e.g. -openxr -vr)");
            st.set_value(init_gp_cli, window, cx);
            st
        });
        let gp_new_name_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("Profile Name (e.g. iRacing · VR OpenXR)");
            st.set_value("iRacing · Custom".to_string(), window, cx);
            st
        });
        let init_extra_folder = backend
            .settings
            .read()
            .bigscreen_display
            .extra_screen_custom_folder
            .clone();
        let extra_folder_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx)
                .placeholder("Optional custom slideshow folder (leave blank for all 30 5K2K sim artworks)");
            st.set_value(init_extra_folder, window, cx);
            st
        });
        let init_snap_dir = backend
            .settings
            .read()
            .snapshot_storage
            .custom_dir
            .clone();
        let snapshot_custom_dir_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx)
                .placeholder(r"Custom folder path (e.g. D:\SimBackups\RigMaster)");
            st.set_value(init_snap_dir, window, cx);
            st
        });
        let custom_app_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("App Name (e.g. Crew Chief)")
        });
        let custom_app_proc_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Process Name (e.g. CrewChiefV4.exe)")
        });
        let custom_app_path_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(r"Executable Path (e.g. C:\Program Files (x86)\...\CrewChiefV4.exe)")
        });
        if start_bigscreen {
            backend.set_big_screen_active(true);
        }
        let rx = Arc::new(Mutex::new(tray_rx));
        // 30Hz UI repaint + tray command pump + game-aware watchdog + Big Screen rig controller
        cx.spawn(async move |this, cx| {
            let mut ui_ticks = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_millis(33)).await;
                ui_ticks = ui_ticks.wrapping_add(1);
                let mut cmds = Vec::new();
                if let Ok(guard) = rx.lock() {
                    while let Ok(cmd) = guard.try_recv() {
                        cmds.push(cmd);
                    }
                }
                let ok = this
                    .update(cx, |shell, cx| {
                        for cmd in cmds {
                            match cmd {
                                tray::TrayCommand::ToggleWindow => tray::toggle_main_window_visibility(),
                                tray::TrayCommand::ToggleBigScreen => {
                                    let next = !shell.big_screen_mode;
                                    shell.set_big_screen(next, cx);
                                }
                                tray::TrayCommand::ToggleOverlay => shell.toggle_sound_overlay(cx),
                                tray::TrayCommand::FixAll => shell.run_fix_all(),
                                tray::TrayCommand::ToggleAutostart => {
                                    let cur = autostart::is_autostart_enabled();
                                    let mode = shell.backend.settings.read().startup_mode;
                                    match autostart::set_autostart_mode(!cur, mode) {
                                        Ok(m) => shell.backend.set_toast(m),
                                        Err(e) => shell.backend.set_toast(e),
                                    }
                                }
                                tray::TrayCommand::Quit => std::process::exit(0),
                            }
                        }
                        shell.backend.hud_open_flag.store(shell.overlay_window.is_some(), Ordering::Relaxed);
                        // Auto-cycle 5K2K artwork variants in Big Screen when enabled
                        if shell.big_screen_mode {
                            let cycle_s = shell
                                .backend
                                .settings
                                .read()
                                .bigscreen_display
                                .art_cycle_secs;
                            if cycle_s > 0
                                && shell.bs_last_art_cycle.elapsed()
                                    >= Duration::from_secs(cycle_s as u64)
                            {
                                shell.bs_art_offset = shell.bs_art_offset.wrapping_add(1);
                                shell.bs_last_art_cycle = std::time::Instant::now();
                            }
                        }
                        shell.pump_watchdog_and_rig(cx);
                        shell.sync_osd_popup(cx);
                        // Full 30Hz UI repaint whenever Big Screen / desktop window is visibly open
                        if !shell.backend.game_paused_flag.load(Ordering::Relaxed)
                            || tray::is_main_window_visible_and_open()
                        {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !ok {
                    break;
                }
            }
        })
        .detach();

        Self {
            backend,
            workspace: ActiveWorkspace::Cockpit,
            edit_layout: false,
            timeline_filter: "ALL".into(),
            selected_diff_target: None,
            selected_diff_event: None,
            config_search_input,
            config_editor,
            brand_name_input,
            brand_tagline_input,
            config_edit_mode: false,
            editing_config_path: None,
            selected_marvin_idx: 0,
            hardware_tab: 0,
            catalog_brand_idx: 0,
            selected_fanatec_slot: None,
            installer_filter: 0,
            installer_selected: HashSet::new(),
            custom_app_add_open: false,
            custom_app_name_input,
            custom_app_proc_input,
            custom_app_path_input,
            childsafe_unlock_armed: false,
            shaker_direct_mode: false,
            shaker_direct_level_pct: 20,
            big_screen_mode: start_bigscreen,
            bs_sim_idx: 0,
            bs_row_idx: 0,
            bs_drawer_open: false,
            bs_art_offset: 0,
            bs_last_art_cycle: std::time::Instant::now(),
            bs_needs_window_sync: start_bigscreen,
            extra_screen_window: None,
            extra_folder_input,
            rig_engine: RigControllerEngine::new(),
            rig_visual: RigControllerVisualState::default(),
            bs_toggle_watcher: BigScreenToggleWatcher::new(),
            qr_watcher: QuickRaceBindingWatcher::new(),
            selected_game_profile: init_gp_sim,
            selected_game_profile_id: init_gp_id,
            gp_sim_filter: "all".into(),
            gp_name_input,
            gp_cli_args_input,
            gp_add_open: false,
            gp_new_sim: "iracing".into(),
            gp_new_vr: false,
            gp_new_name_input,
            pending_confirm: None,
            timeline_mode: 0,
            app_snap_filter: "ALL".into(),
            selected_app_snap_id: None,
            app_snap_diff_vs_live: false,
            snapshot_custom_dir_input,
            scanned_iracing_controls: Vec::new(),
            cached_iracing_ai_presets: scan_iracing_ai_presets(),
            launcher_overlay_window: None,
            launcher_overlay_opening: false,
            launcher_overlay_manual_preview: false,
            display_draft: Vec::new(),
            display_draft_dirty: false,
            selected_display_idx: 0,
            display_move_step_px: 10,
            display_modes_cache: HashMap::new(),
            display_drag_state: None,
            show_monitor_ids: false,
            monitor_id_windows: Vec::new(),
            last_watchdog_running: false,
            overlay_window: None,
            osd_window: None,
            osd_opening: false,
            osd_last_placement: None,
            osd_last_id: None,
        }
    }

    /// Schedules `tray::set_bigscreen_window_mode_ex` on the UI foreground executor AFTER the
    /// current `on_click` / `render` callback releases GPUI's `AppCell` borrow!
    /// Calling `SetWindowPos` synchronously while `AppCell` is borrowed causes GPUI's `on_resize`
    /// callback (`handle.update -> window.bounds_changed`) to fail its borrow and leave
    /// `Window.viewport_size` stuck at the smaller pre-BigScreen window size (e.g. 1480×900).
    fn defer_bigscreen_window_apply(
        &self,
        enter: bool,
        topmost: bool,
        cover_sides: bool,
        cx: &mut Context<Self>,
    ) {
        let weak = cx.weak_entity();
        let mut async_cx = cx.to_async();
        cx.foreground_executor()
            .spawn(async move {
                tray::set_bigscreen_window_mode_ex(enter, topmost, cover_sides);
                let _ = weak.update(&mut async_cx, |_, cx| {
                    cx.notify();
                });
            })
            .detach();
    }

    pub fn set_big_screen(&mut self, enable: bool, cx: &mut Context<Self>) {
        self.big_screen_mode = enable;
        self.bs_drawer_open = false;
        self.bs_needs_window_sync = false;
        self.backend.set_big_screen_active(enable);
        let (topmost, cover_sides, extra_auto) = {
            let s = self.backend.settings.read();
            (
                s.bigscreen_always_on_top,
                s.bigscreen_display.cover_side_screens,
                s.bigscreen_display.extra_screen_auto_open,
            )
        };
        if enable {
            self.rig_engine.reset_safety_gate();
            self.bs_last_art_cycle = std::time::Instant::now();
            self.defer_bigscreen_window_apply(true, topmost, cover_sides, cx);
            if extra_auto && self.extra_screen_window.is_none() {
                self.open_extra_screen(cx);
            }
            self.backend.set_toast("Entered Big Screen Cockpit (5K2K Fullscreen)");
        } else {
            self.defer_bigscreen_window_apply(false, false, false, cx);
            if extra_auto {
                self.close_extra_screen(cx);
            }
            self.backend.set_toast("Returned to Desktop Pitwall");
        }
        cx.notify();
    }

    pub fn open_extra_screen(&mut self, cx: &mut Context<Self>) {
        if self.extra_screen_window.is_some() {
            return;
        }
        let backend = self.backend.clone();
        let task = ExtraScreenView::open_window(backend, cx);
        cx.spawn(async move |this, cx| {
            if let Ok(handle) = task.await {
                let _ = this.update(cx, |shell, cx| {
                    shell.extra_screen_window = Some(handle);
                    shell.backend.set_toast("Extra Screen companion opened");
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn close_extra_screen(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.extra_screen_window.take() {
            let _ = handle.update(cx, |_, window, _| {
                window.remove_window();
            });
            cx.notify();
        }
    }

    pub fn toggle_extra_screen(&mut self, cx: &mut Context<Self>) {
        if self.extra_screen_window.is_some() {
            self.close_extra_screen(cx);
            self.backend.set_toast("Extra Screen companion closed");
        } else {
            self.open_extra_screen(cx);
        }
    }

    pub fn minimize_big_screen(&mut self, cx: &mut Context<Self>) {
        let action = self.backend.settings.read().rig_controller.bigscreen_minimize_action;
        match action {
            BigScreenMinimizeAction::MinimizeToTaskbar => {
                tray::minimize_main_window();
                self.backend.set_toast("Big Screen minimized to taskbar");
            }
            BigScreenMinimizeAction::HideToTray => {
                tray::set_main_window_topmost(false);
                tray::hide_main_window();
                self.backend.set_toast("Big Screen hidden to system tray");
            }
            BigScreenMinimizeAction::ExitToDesktop => {
                self.set_big_screen(false, cx);
                return;
            }
        }
        cx.notify();
    }

    pub fn toggle_big_screen_open_or_minimize(
        &mut self,
        source: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let currently_open_bs = self.big_screen_mode && tray::is_main_window_visible_and_open();
        if currently_open_bs {
            self.minimize_big_screen(cx);
            if let Some(src) = source {
                self.backend.set_toast(format!("Big Screen minimized ({src})"));
            }
        } else {
            self.set_big_screen(true, cx);
            if let Some(src) = source {
                self.backend.set_toast(format!("Big Screen opened ({src})"));
            }
        }
    }

    fn pump_watchdog_and_rig(&mut self, cx: &mut Context<Self>) {
        let (wd_running, active_launcher_sim, hw, sims_len, active_slot) = {
            let snap = self.backend.snapshot.read();
            (
                snap.watchdog.phase.is_game_running(),
                snap.watchdog.active_launcher_sim.clone(),
                snap.hardware.clone(),
                snap.watchdog.sims.len(),
                snap.hardware.fanatec.setup_index.clamp(1, 6),
            )
        };
        let (bs_topmost, pause_on_game, rig_cfg, game_profiles) = {
            let s = self.backend.settings.read();
            (
                s.bigscreen_always_on_top,
                s.bigscreen_pause_on_game,
                s.rig_controller.clone(),
                s.game_profiles.clone(),
            )
        };

        // Sync compact floating Game Launcher Overlay automatically when iRacing UI (or preview) is active
        self.sync_launcher_overlay(active_launcher_sim.as_deref(), cx);

        // Quick Race Button / Hotkey Binding Learn Mode & Live Trigger inside active Game Launcher
        let qr_sim_active = if self.launcher_overlay_manual_preview {
            Some(self.selected_game_profile.as_str())
        } else {
            active_launcher_sim.as_deref()
        };
        match self.qr_watcher.poll(&hw, &game_profiles, qr_sim_active) {
            QuickRaceBindEvent::None => {}
            QuickRaceBindEvent::BoundHid { profile_id, binding } => {
                let lbl = binding.short_label();
                let pname = {
                    let mut s = self.backend.settings.write();
                    let nm = if let Some(p) = s.game_profiles.get_by_id_mut(&profile_id) {
                        p.quick_race_hid = Some(binding);
                        p.profile_name.clone()
                    } else {
                        profile_id.clone()
                    };
                    s.save();
                    nm
                };
                self.backend
                    .set_toast(format!("Bound {pname} Quick Race button → {lbl}"));
                cx.notify();
            }
            QuickRaceBindEvent::BoundKey { profile_id, vk } => {
                let kn = vk_name(vk);
                let pname = {
                    let mut s = self.backend.settings.write();
                    let nm = if let Some(p) = s.game_profiles.get_by_id_mut(&profile_id) {
                        p.quick_race_vk = Some(vk);
                        p.profile_name.clone()
                    } else {
                        profile_id.clone()
                    };
                    s.save();
                    nm
                };
                self.backend
                    .set_toast(format!("Bound {pname} Quick Race hotkey → {kn}"));
                cx.notify();
            }
            QuickRaceBindEvent::LearnTimedOut => {
                self.backend
                    .set_toast("Quick Race button bind timed out");
                cx.notify();
            }
            QuickRaceBindEvent::LearnCancelled => {
                self.backend.set_toast("Quick Race button bind cancelled");
                cx.notify();
            }
            QuickRaceBindEvent::TriggerQuickRace {
                sim_id,
                source_label,
            } => {
                self.backend
                    .trigger_quick_ai_race(&sim_id, Some(&source_label));
                cx.notify();
            }
        }

        // Game-Aware Always-On-Top & Pause transitions
        if wd_running && !self.last_watchdog_running {
            if self.big_screen_mode && pause_on_game {
                tray::set_main_window_topmost(false);
                tray::hide_main_window();
            }
        } else if !wd_running && self.last_watchdog_running {
            if self.big_screen_mode && pause_on_game {
                self.rig_engine.reset_safety_gate();
                let cover_sides = self.backend.settings.read().bigscreen_display.cover_side_screens;
                self.defer_bigscreen_window_apply(true, bs_topmost, cover_sides, cx);
                self.backend.force_refresh_slow();
                self.backend.set_toast("Sim exited · Big Screen Cockpit restored");
            }
        }
        self.last_watchdog_running = wd_running;

        // Global Big Screen Open / Minimize Toggle Button & Learn Mode (active even when minimized / on desktop!)
        match self.bs_toggle_watcher.poll(&hw, &rig_cfg, wd_running) {
            BigScreenToggleEvent::None => {}
            BigScreenToggleEvent::BoundHid(binding) => {
                let label = binding.short_label();
                {
                    let mut s = self.backend.settings.write();
                    s.rig_controller.bigscreen_toggle_hid = Some(binding);
                    s.save();
                }
                self.backend
                    .set_toast(format!("Bound Big Screen Open/Minimize → {label}"));
                cx.notify();
            }
            BigScreenToggleEvent::BoundKey(vk) => {
                let kname = vk_name(vk);
                {
                    let mut s = self.backend.settings.write();
                    s.rig_controller.bigscreen_toggle_vk = Some(vk);
                    s.save();
                }
                self.backend
                    .set_toast(format!("Bound Big Screen Open/Minimize hotkey → {kname}"));
                cx.notify();
            }
            BigScreenToggleEvent::LearnTimedOut => {
                self.backend
                    .set_toast("Button bind timed out (no input pressed)");
                cx.notify();
            }
            BigScreenToggleEvent::LearnCancelled => {
                self.backend.set_toast("Button bind cancelled");
                cx.notify();
            }
            BigScreenToggleEvent::ToggleBigScreen { source_label } => {
                self.toggle_big_screen_open_or_minimize(Some(&source_label), cx);
                return;
            }
        }

        // Driving-Rig Controller Navigation:
        // Active whenever Big Screen is visibly open on screen! (When a sim starts, Big Screen
        // auto-hides via tray::hide_main_window(), making is_main_window_visible_and_open() false
        // so zero inputs are ever intercepted while racing; and if the user manually opens Big Screen
        // over a paused sim, steering wheel & pedal navigation works immediately without needing a click!)
        let bs_visible = tray::is_main_window_visible_and_open();
        let rig_nav_active = self.big_screen_mode && bs_visible;
        let actions = self.rig_engine.update(&hw, &rig_cfg, rig_nav_active);
        self.rig_engine.visual.paused_by_bg_sim = false;
        self.rig_visual = self.rig_engine.visual.clone();

        let had_actions = !actions.is_empty();
        for act in actions {
            match act {
                RigNavAction::Left => {
                    if sims_len > 0 {
                        self.bs_sim_idx = (self.bs_sim_idx + sims_len - 1) % sims_len;
                        self.bs_last_art_cycle = std::time::Instant::now();
                    }
                }
                RigNavAction::Right => {
                    if sims_len > 0 {
                        self.bs_sim_idx = (self.bs_sim_idx + 1) % sims_len;
                        self.bs_last_art_cycle = std::time::Instant::now();
                    }
                }
                RigNavAction::RowUp => {
                    self.bs_row_idx = 0;
                }
                RigNavAction::RowDown => {
                    self.bs_row_idx = 1;
                }
                RigNavAction::TogglePitwallDrawer => {
                    if self.bs_drawer_open {
                        // Pulling Handbrake again inside Drawer triggers 1-click Fix All!
                        self.run_fix_all();
                        self.bs_drawer_open = false;
                    } else {
                        self.bs_drawer_open = true;
                    }
                }
                RigNavAction::BackOrCancel => {
                    if self.bs_drawer_open {
                        self.bs_drawer_open = false;
                    } else if self.bs_row_idx == 1 {
                        self.bs_row_idx = 0;
                    }
                }
                RigNavAction::TriggerFixAll => {
                    self.run_fix_all();
                }
                RigNavAction::Confirm | RigNavAction::LaunchSelectedSim => {
                    let sim_opt = {
                        let snap = self.backend.snapshot.read();
                        snap.watchdog.sims.get(self.bs_sim_idx % sims_len.max(1)).cloned()
                    };
                    if let Some(sim) = sim_opt {
                        self.backend.launch_sim_entry(&sim);
                    }
                }
                RigNavAction::CycleSlotPrev => {
                    let prev = if active_slot <= 1 { 6 } else { active_slot - 1 };
                    self.backend.request_fanatec_select_slot(prev);
                }
                RigNavAction::CycleSlotNext => {
                    let next = if active_slot >= 6 { 1 } else { active_slot + 1 };
                    self.backend.request_fanatec_select_slot(next);
                }
                RigNavAction::TogglePitwallHud => {
                    self.toggle_sound_overlay(cx);
                }
            }
        }
        if had_actions {
            cx.notify();
        }
    }

    pub fn ensure_display_draft(&mut self) {
        if !self.display_draft_dirty {
            let live = self.backend.snapshot.read().displays.live_displays.clone();
            if !live.is_empty() {
                self.display_draft = live;
            }
        }
        if self.selected_display_idx >= self.display_draft.len() && !self.display_draft.is_empty() {
            self.selected_display_idx = 0;
        }
        if let Some(sel) = self.display_draft.get(self.selected_display_idx) {
            let dev = sel.device_name.clone();
            if !dev.is_empty() && !self.display_modes_cache.contains_key(&dev) {
                let modes = nvidia_surround::enumerate_supported_modes(&dev);
                self.display_modes_cache.insert(dev, modes);
            }
        }
    }

    pub fn toggle_monitor_ids(&mut self, cx: &mut Context<Self>) {
        if self.show_monitor_ids || !self.monitor_id_windows.is_empty() {
            self.show_monitor_ids = false;
            for h in self.monitor_id_windows.drain(..) {
                let _ = h.update(cx, |_, window, _| {
                    window.remove_window();
                });
            }
            self.backend.set_toast("Monitor ID overlays hidden");
            cx.notify();
            return;
        }

        self.show_monitor_ids = true;
        let live = self.backend.snapshot.read().displays.live_displays.clone();
        let tasks = MonitorIdBadgeView::open_all_badges(&live, cx);
        let count = tasks.len();
        for task in tasks {
            cx.spawn(async move |this, cx| {
                if let Ok(handle) = task.await {
                    let _ = this.update(cx, |shell, cx| {
                        if shell.show_monitor_ids {
                            shell.monitor_id_windows.push(handle);
                        } else {
                            let _ = handle.update(cx, |_, window, _| {
                                window.remove_window();
                            });
                        }
                    });
                }
            })
            .detach();
        }
        self.backend
            .set_toast(format!("Showing Monitor ID numbers on {count} physical screen(s)"));
        cx.notify();
    }

    pub fn toggle_launcher_overlay_preview(&mut self, cx: &mut Context<Self>) {
        if self.launcher_overlay_manual_preview || self.launcher_overlay_window.is_some() {
            self.launcher_overlay_manual_preview = false;
            if let Some(handle) = self.launcher_overlay_window.take() {
                let _ = handle.update(cx, |_, window, _| {
                    window.remove_window();
                });
            }
            self.backend.set_toast("Game Launcher Overlay closed");
        } else {
            self.launcher_overlay_manual_preview = true;
            self.backend
                .launcher_overlay_dismissed
                .store(false, Ordering::Relaxed);
            self.backend.set_toast("Opened Game Launcher Overlay preview");
        }
        cx.notify();
    }

    pub fn sync_launcher_overlay(
        &mut self,
        active_launcher_sim: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if active_launcher_sim.is_none() && !self.launcher_overlay_manual_preview {
            self.backend
                .launcher_overlay_dismissed
                .store(false, Ordering::Relaxed);
        }

        let dismissed = self
            .backend
            .launcher_overlay_dismissed
            .load(Ordering::Relaxed);

        let want_sim: Option<String> = if self.launcher_overlay_manual_preview && !dismissed {
            Some(self.selected_game_profile.clone())
        } else if let Some(sim_id) = active_launcher_sim {
            let enabled = self
                .backend
                .settings
                .read()
                .game_profiles
                .get(sim_id)
                .map(|p| p.show_launcher_overlay)
                .unwrap_or(false);
            if enabled && !dismissed {
                Some(sim_id.to_string())
            } else {
                None
            }
        } else {
            None
        };

        if let Some(sim_id) = want_sim {
            if self.launcher_overlay_window.is_none() && !self.launcher_overlay_opening {
                self.launcher_overlay_opening = true;
                let backend = self.backend.clone();
                let task = GameLauncherOverlayView::open_window(backend, sim_id, cx);
                cx.spawn(async move |this, cx| {
                    let res = task.await;
                    let _ = this.update(cx, |shell, _| {
                        shell.launcher_overlay_opening = false;
                        if let Ok(handle) = res {
                            shell.launcher_overlay_window = Some(handle);
                        }
                    });
                })
                .detach();
            }
        } else {
            if dismissed {
                self.launcher_overlay_manual_preview = false;
            }
            if let Some(handle) = self.launcher_overlay_window.take() {
                let _ = handle.update(cx, |_, window, _| {
                    window.remove_window();
                });
            }
        }
    }

    pub fn sync_osd_popup(&mut self, cx: &mut Context<Self>) {
        let active_id = self.backend.active_osd().map(|(n, _)| n.id);
        let active = active_id.is_some();
        let cur_placement = {
            let osd = &self.backend.settings.read().osd;
            (osd.position, osd.monitor_key.clone(), osd.margin_px)
        };

        // If placement (screen, 9-zone anchor, or edge margin) changed while open, recreate at new spot!
        if active && self.osd_window.is_some() && self.osd_last_placement.as_ref() != Some(&cur_placement) {
            if let Some(handle) = self.osd_window.take() {
                crate::ui::osd_popup::clear_osd_hwnd();
                let _ = handle.update(cx, |_, window, _| {
                    window.remove_window();
                });
            }
        }

        if active {
            if self.osd_window.is_none() && !self.osd_opening {
                self.osd_opening = true;
                self.osd_last_placement = Some(cur_placement);
                self.osd_last_id = active_id;
                let backend = self.backend.clone();
                let task = OsdPopupView::open_window(backend, cx);
                cx.spawn(async move |this, cx| {
                    let res = task.await;
                    let _ = this.update(cx, |shell, cx| {
                        shell.osd_opening = false;
                        if let Ok(handle) = res {
                            // If it already expired while opening, close immediately
                            if shell.backend.active_osd().is_some() {
                                shell.osd_window = Some(handle);
                            } else {
                                crate::ui::osd_popup::clear_osd_hwnd();
                                let _ = handle.update(cx, |_, window, _| {
                                    window.remove_window();
                                });
                            }
                        }
                    });
                })
                .detach();
            } else if self.osd_window.is_some() && self.osd_last_id != active_id {
                // New notification arrived while OSD is open -> punch cleanly back to HWND_TOPMOST over borderless games
                self.osd_last_id = active_id;
                crate::ui::osd_popup::reassert_osd_topmost();
            }
        } else if let Some(handle) = self.osd_window.take() {
            crate::ui::osd_popup::clear_osd_hwnd();
            let _ = handle.update(cx, |_, window, _| {
                window.remove_window();
            });
            self.osd_last_placement = None;
            self.osd_last_id = None;
        }
    }

    pub fn toggle_sound_overlay(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.overlay_window.take() {
            let _ = handle.update(cx, |_, window, _| {
                window.remove_window();
            });
            self.backend.set_toast("Sound Overlay closed");
            cx.notify();
            return;
        }

        let backend = self.backend.clone();
        let task = SoundOverlayView::open_window(backend, cx);
        cx.spawn(async move |this, cx| {
            if let Ok(handle) = task.await {
                let _ = this.update(cx, |shell, cx| {
                    shell.overlay_window = Some(handle);
                    shell.backend.set_toast("7.1 Transparent Sound Overlay opened");
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn run_fix_all(&mut self) {
        let snap = self.backend.snapshot.read().clone();
        let mut actions = 0usize;

        // 1. Re-apply active display profile if non-compliant
        if !snap.displays.compliant {
            if let Some(prof) = snap.displays.saved_profiles.first() {
                if nvidia_surround::apply_display_profile(prof).is_ok() {
                    actions += 1;
                }
            }
        }
        // 2. Revert drifted config files to baseline
        for t in &snap.timeline.targets {
            if t.drifted {
                if config_timeline::revert_to_baseline(&t.full_path.to_string_lossy()).is_ok() {
                    actions += 1;
                }
            }
        }
        // 3. Restore drifted Marvin contexts
        for key in &snap.marvin.drifted_contexts {
            if let Some(base) = snap.marvin.baselines.get(key) {
                if marvin_ffb::write_marvin_context(base).is_ok() {
                    actions += 1;
                }
            }
        }
        // 4. Launch stopped enabled companion apps, or restart degraded/hung ones (e.g. Racelab)
        for app in &snap.system.apps {
            if app.enabled && !app.launch_path.is_empty() {
                if app.health == system_health::AppRunHealth::Degraded {
                    if system_health::restart_app_minimized(app).is_ok() {
                        actions += 1;
                    }
                } else if !app.running {
                    if system_health::launch_app(&app.launch_path).is_ok() {
                        actions += 1;
                    }
                }
            }
        }
        // 5. Fix SteelSeries Sonar channel devices (Gaming/Chat/Media/Aux) & volume compliance
        if snap.sonar.gg_installed && snap.sonar.healthy() && !snap.sonar.channels_compliant() {
            let sonar_cfg = self.backend.settings.read().sonar_auto_route.clone();
            if let Ok((fresh, sonar_acts)) = crate::backend::audio_sonar::apply_sonar_compliance(
                &sonar_cfg,
                snap.headset_battery.detected,
                snap.headset_battery.headset_online,
            ) {
                actions += sonar_acts.len().max(1);
                self.backend.snapshot.write().sonar = fresh;
            }
        }

        self.backend.set_toast(format!("Fix All executed ({actions} remediation(s) applied)"));
        self.backend.force_refresh_slow();
    }
}

impl Render for RigmasterShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Deferred startup sync for `--bigscreen` launches (never calls SetWindowPos while AppCell is borrowed!)
        if self.bs_needs_window_sync {
            self.bs_needs_window_sync = false;
            if self.big_screen_mode {
                let (topmost, cover_sides) = {
                    let s = self.backend.settings.read();
                    (
                        s.bigscreen_always_on_top,
                        s.bigscreen_display.cover_side_screens,
                    )
                };
                self.defer_bigscreen_window_apply(true, topmost, cover_sides, cx);
            } else {
                self.defer_bigscreen_window_apply(false, false, false, cx);
            }
        }

        if self.big_screen_mode {
            return big_screen::render_big_screen(self, cx);
        }

        let snap = self.backend.snapshot.read().clone();
        let (brand, childsafe, studio_docked) = {
            let s = self.backend.settings.read();
            (s.brand.clone(), s.childsafe.clone(), s.cockpit_grid.studio_docked)
        };
        let drifts = snap.total_drifts();
        let cs_cap_ff = childsafe.max_ff_pct_for_base(snap.hardware.fanatec.max_torque_nm);
        let wheel_icon = crate::ui::hardware_assets::app_wheel_icon();

        // Top 38px Pitwall frameless titlebar with pixel-centered Rigmaster steering-wheel icon
        let titlebar = div()
            .h(px(38.0))
            .px(px(12.0))
            .bg(T::bg())
            .border_b_1()
            .border_color(T::border())
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded(px(6.0))
                            .overflow_hidden()
                            .flex_shrink_0()
                            .child(img(wheel_icon).w_full().h_full().object_fit(ObjectFit::Contain)),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::text())
                            .child(brand.brand_name.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .px(px(9.0))
                            .py(px(2.5))
                            .rounded(px(T::badge_radius().max(3.0)))
                            .bg(T::surface())
                            .border_1()
                            .border_color(T::border())
                            .font_family(T::mono_font())
                            .text_size(px(10.5))
                            .text_color(T::text_sec())
                            .child(format!(
                                "CPU {:.0}% · RAM {:.1}/{:.0}G · C: {:.0}G",
                                snap.system.cpu_pct,
                                snap.system.ram_used_gb,
                                snap.system.ram_total_gb,
                                snap.system.disk_free_gb
                            )),
                    )
                    // Childsafe FFB Lock (<= 1.0 Nm) button with 2-step unlock confirmation
                    .child(if childsafe.enabled {
                        if self.childsafe_unlock_armed {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .id("title-cs-confirm-unlock")
                                        .px(px(9.0))
                                        .py(px(3.5))
                                        .rounded(px(T::btn_radius().min(999.0)))
                                        .bg(T::err())
                                        .text_color(rgb(0xFFFFFF))
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(px(10.5))
                                        .cursor_pointer()
                                        .child(format!(
                                            "⚠ Confirm Unlock ({:.0} Nm)",
                                            snap.hardware.fanatec.max_torque_nm.max(25.0)
                                        ))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.childsafe_unlock_armed = false;
                                            this.backend.disable_childsafe_lock();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("title-cs-cancel-unlock")
                                        .px(px(7.0))
                                        .py(px(3.5))
                                        .rounded(px(T::btn_radius().min(999.0)))
                                        .bg(T::elevated())
                                        .border_1()
                                        .border_color(T::border_strong())
                                        .text_color(T::text())
                                        .text_size(px(10.5))
                                        .cursor_pointer()
                                        .child("Keep Locked")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.childsafe_unlock_armed = false;
                                            cx.notify();
                                        })),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .id("title-childsafe-on")
                                .px(px(9.0))
                                .py(px(3.5))
                                .rounded(px(T::btn_radius().min(999.0)))
                                .bg(T::warn_bg())
                                .border_1()
                                .border_color(T::warn())
                                .hover(|s| s.bg(T::warn()).text_color(rgb(0x06090F)))
                                .text_size(px(10.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(T::warn())
                                .cursor_pointer()
                                .child(format!("🛡 CHILDSAFE ≤{:.0}Nm ({cs_cap_ff}%)", childsafe.max_nm))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.childsafe_unlock_armed = true;
                                    cx.notify();
                                }))
                                .into_any_element()
                        }
                    } else {
                        pill_btn("title-childsafe-off", "🛡 Childsafe 1Nm", false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.childsafe_unlock_armed = false;
                                this.backend.enable_childsafe_lock();
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .child(
                        pill_btn(
                            "title-stealth-btn",
                            if snap.social.stealth_active {
                                "🕶 Stealth ON"
                            } else {
                                "● Social Online"
                            },
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.backend.toggle_stealth_mode();
                            cx.notify();
                        })),
                    )
                    .child(
                        pill_btn("title-bigscreen-btn", "⤢ Big Screen", true).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.set_big_screen(true, cx);
                            },
                        )),
                    )
                    .child(
                        pill_btn(
                            "title-overlay-btn",
                            if self.overlay_window.is_some() {
                                "● Pitwall HUD ON"
                            } else {
                                "◰ Pitwall HUD"
                            },
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_sound_overlay(cx);
                        })),
                    )
                    .child(
                        pill_btn(
                            "title-fix-all",
                            if drifts > 0 {
                                format!("Fix All ({drifts})")
                            } else {
                                "✓ Ready".into()
                            },
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_fix_all();
                            cx.notify();
                        })),
                    )
                    // Custom Win11 / Arke window controls (crisp geometric icons, generous hit targets)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .pl(px(8.0))
                            .ml(px(4.0))
                            .border_l_1()
                            .border_color(T::border())
                            .child(
                                div()
                                    .id("win-min")
                                    .w(px(36.0))
                                    .h(px(28.0))
                                    .rounded(px(5.0))
                                    .hover(|s| s.bg(T::hover()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w(px(12.0))
                                            .h(px(2.0))
                                            .rounded(px(1.0))
                                            .bg(T::text()),
                                    )
                                    .on_click(|_, window, _| window.minimize_window()),
                            )
                            .child(
                                div()
                                    .id("win-max")
                                    .w(px(36.0))
                                    .h(px(28.0))
                                    .rounded(px(5.0))
                                    .hover(|s| s.bg(T::hover()))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w(px(11.0))
                                            .h(px(11.0))
                                            .rounded(px(2.0))
                                            .border_2()
                                            .border_color(T::text()),
                                    )
                                    .on_click(|_, window, _| window.zoom_window()),
                            )
                            .child(
                                div()
                                    .id("win-close")
                                    .w(px(36.0))
                                    .h(px(28.0))
                                    .rounded(px(5.0))
                                    .hover(|s| s.bg(rgba(0xEF4444CC)).text_color(rgb(0xFFFFFF)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(T::text())
                                    .cursor_pointer()
                                    .child("✕")
                                    .on_click(cx.listener(|this, _, window, _| {
                                        if this.backend.settings.read().close_to_tray {
                                            tray::hide_main_window();
                                        } else {
                                            window.remove_window();
                                            std::process::exit(0);
                                        }
                                    })),
                            ),
                    ),
            );

        // Concept C 38px Workspace Ribbon
        let mut ribbon_tabs = div().flex().items_center().gap(px(2.0));
        for ws in ActiveWorkspace::all() {
            let active = self.workspace == *ws;
            let w = *ws;
            ribbon_tabs = ribbon_tabs.child(
                div()
                    .id(SharedString::from(format!("rib-tab-{:?}", w)))
                    .h(px(38.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .border_b_2()
                    .border_color(if active { T::accent() } else { rgba(0x00000000) })
                    .text_size(px(12.0))
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_color(if active { T::text() } else { T::text_sec() })
                    .hover(|s| s.text_color(T::text()))
                    .cursor_pointer()
                    .child(w.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.workspace = w;
                        cx.notify();
                    })),
            );
        }

        let ribbon = div()
            .h(px(38.0))
            .px(px(12.0))
            .bg(T::rail())
            .border_b_1()
            .border_color(T::border())
            .flex()
            .items_center()
            .justify_between()
            .child(ribbon_tabs)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .when_some(snap.last_toast.clone(), |d, msg| {
                        d.child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .bg(T::accent_bg())
                                .text_size(px(10.5))
                                .text_color(T::accent())
                                .child(msg),
                        )
                    })
                    .child(
                        pill_btn(
                            "ribbon-theme-studio",
                            if studio_docked { "🎨 Theme Studio ON" } else { "🎨 Theme Studio" },
                            studio_docked,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            {
                                let mut s = this.backend.settings.write();
                                s.cockpit_grid.studio_docked = !s.cockpit_grid.studio_docked;
                                s.save();
                            }
                            this.workspace = ActiveWorkspace::Cockpit;
                            cx.notify();
                        })),
                    )
                    .child(
                        pill_btn(
                            "ribbon-edit-layout",
                            if self.edit_layout { "✓ Lock Grid" } else { "⊞ Edit Grid" },
                            self.edit_layout,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.edit_layout = !this.edit_layout;
                            if this.edit_layout {
                                this.workspace = ActiveWorkspace::Cockpit;
                            }
                            cx.notify();
                        })),
                    ),
            );

        // Slim 52px Left Icon Rail
        let mut rail_icons = div().flex().flex_col().items_center().gap(px(4.0)).p(px(6.0));
        for ws in ActiveWorkspace::all() {
            let active = self.workspace == *ws;
            let w = *ws;
            rail_icons = rail_icons.child(
                div()
                    .id(SharedString::from(format!("rail-btn-{:?}", w)))
                    .w(px(38.0))
                    .h(px(36.0))
                    .rounded(px(6.0))
                    .bg(if active { T::active() } else { rgba(0x00000000) })
                    .border_1()
                    .border_color(if active { T::accent_border() } else { rgba(0x00000000) })
                    .hover(|s| s.bg(T::hover()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(15.0))
                    .text_color(if active { T::accent() } else { T::text_sec() })
                    .cursor_pointer()
                    .child(w.short_icon())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.workspace = w;
                        cx.notify();
                    })),
            );
        }

        let left_rail = div()
            .w(px(52.0))
            .bg(T::rail())
            .border_r_1()
            .border_color(T::border())
            .flex()
            .flex_col()
            .justify_between()
            .child(rail_icons)
            .child(
                div()
                    .p(px(8.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w(px(10.0))
                            .h(px(10.0))
                            .rounded_full()
                            .bg(if drifts == 0 { T::ok() } else { T::warn() }),
                    ),
            );

        // Active Workspace Body
        let content = match self.workspace {
            ActiveWorkspace::Cockpit => dashboard::render_cockpit(self, cx),
            ActiveWorkspace::GameProfiles => game_profiles_view::render_game_profiles(self, cx),
            ActiveWorkspace::Displays => {
                self.ensure_display_draft();
                displays_view::render_displays(self, cx)
            }
            ActiveWorkspace::Audio => audio_view::render_audio(self, cx),
            ActiveWorkspace::Hardware => hardware_view::render_hardware(self, cx),
            ActiveWorkspace::Compliance => compliance_view::render_compliance(self, cx),
            ActiveWorkspace::Timeline => timeline_view::render_timeline(self, cx),
            ActiveWorkspace::Installer => installer_view::render_installer(self, cx),
            ActiveWorkspace::Settings => settings_view::render_settings(self, cx),
        };

        // Persistent 44px Live Telemetry & 7.1 Audio Footer Strip (Concept C signature)
        let hw = &snap.hardware;
        let audio = &snap.audio_meter;
        let footer = div()
            .h(px(44.0))
            .px(px(12.0))
            .bg(T::rail())
            .border_t_1()
            .border_color(T::border())
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .text_size(px(11.0))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(T::ok_bg())
                            .text_color(T::ok())
                            .font_weight(FontWeight::BOLD)
                            .child("LIVE"),
                    )
                    .child(format!("Steer {:+.1}°", hw.steer_deg))
                    .child(div().text_color(T::ok()).child(format!("T {:.0}%", hw.throttle_pct)))
                    .child(div().text_color(T::err()).child(format!("B {:.0}%", hw.brake_pct)))
                    .child(div().text_color(T::cyan()).child(format!("C {:.0}%", hw.clutch_pct)))
                    .child(div().text_color(T::warn()).child(format!("HB {:.0}%", hw.moza_hb_out * 100.0)))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.5))
                            .rounded(px(4.0))
                            .bg(T::surface())
                            .border_1()
                            .border_color(T::border())
                            .text_color(T::accent())
                            .child(format!("Gear {}", hw.moza_shifter_gear)),
                    )
                    .child(
                        div()
                            .w(px(124.0))
                            .child(render_led_meters(
                                &audio.channel_labels,
                                &audio.peaks,
                                &audio.peak_holds,
                                6,
                                22.0,
                                true,
                                true,
                                false,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        pill_btn(
                            "footer-pop-hud",
                            if self.overlay_window.is_some() { "Hide 7.1 HUD" } else { "◰ Pop 7.1 HUD" },
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_sound_overlay(cx);
                        })),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(999.0))
                            .bg(T::surface())
                            .border_1()
                            .border_color(T::border())
                            .font_family("Consolas")
                            .text_size(px(10.5))
                            .text_color(T::muted())
                            .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                    ),
            );

        div()
            .size_full()
            .font_family(T::ui_font())
            .bg(T::bg())
            .text_color(T::text())
            .flex()
            .flex_col()
            .child(titlebar)
            .child(ribbon)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_row()
                    .child(left_rail)
                    .child(
                        div()
                            .id("main-scroll-canvas")
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .bg(T::canvas())
                            .p(px(12.0))
                            .overflow_y_scroll()
                            .child(
                                div()
                                    .w_full()
                                    .min_h_full()
                                    .flex()
                                    .flex_col()
                                    .child(content),
                            ),
                    ),
            )
            .child(footer)
    }
}

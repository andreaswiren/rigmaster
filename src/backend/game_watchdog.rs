use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Instant;
use sysinfo::System;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimGameEntry {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub steam_app_id: Option<u32>,
    /// Native launcher executable path (used instead of Steam — e.g. `iRacingUI.exe`)
    #[serde(default)]
    pub native_launcher_exe: Option<String>,
    /// Launcher process names that trigger the compact Game Launcher Overlay (e.g. `iracingui`)
    #[serde(default)]
    pub launcher_process_names: Vec<String>,
    pub process_names: Vec<String>,
    pub default_slot: u8, // 1..=5 = Setup 1..5
    pub ffb_summary: String,
    pub companion_apps: Vec<String>,
    pub installed: bool,
    pub accent_hex: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchdogPhase {
    Idle,
    Launching { sim_name: String },
    LauncherOpen { sim_id: String, sim_name: String },
    GameRunningPaused { sim_name: String },
    GameRunningHudOnly { sim_name: String },
    PostRaceDebounce { sim_name: String },
}

impl Default for WatchdogPhase {
    fn default() -> Self {
        Self::Idle
    }
}

impl WatchdogPhase {
    pub fn is_game_running(&self) -> bool {
        matches!(
            self,
            Self::Launching { .. }
                | Self::LauncherOpen { .. }
                | Self::GameRunningPaused { .. }
                | Self::GameRunningHudOnly { .. }
                | Self::PostRaceDebounce { .. }
        )
    }

    pub fn is_paused(&self) -> bool {
        matches!(self, Self::GameRunningPaused { .. })
    }

    pub fn active_launcher_sim_id(&self) -> Option<&str> {
        match self {
            Self::LauncherOpen { sim_id, .. } => Some(sim_id.as_str()),
            _ => None,
        }
    }

    pub fn active_sim_name(&self) -> Option<&str> {
        match self {
            Self::Idle => None,
            Self::Launching { sim_name }
            | Self::LauncherOpen { sim_name, .. }
            | Self::GameRunningPaused { sim_name }
            | Self::GameRunningHudOnly { sim_name }
            | Self::PostRaceDebounce { sim_name } => Some(sim_name.as_str()),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GameWatchdogSnapshot {
    pub sims: Vec<SimGameEntry>,
    pub phase: WatchdogPhase,
    pub running_process: Option<String>,
    pub active_launcher_sim: Option<String>,
    /// Live Windows Focus Assist / Do Not Disturb / Fullscreen D3D Game Mode status
    pub windows_dnd_active: bool,
    pub windows_dnd_reason: String,
}

/// Result of Rigmaster's pre-window quiet startup check (runs while window is still hidden).
#[derive(Clone, Debug, Default)]
pub struct QuietLaunchCheck {
    pub active_sim: Option<String>,
    pub windows_dnd_active: bool,
    pub windows_dnd_reason: String,
}

impl QuietLaunchCheck {
    pub fn should_stay_hidden(&self) -> bool {
        self.active_sim.is_some() || self.windows_dnd_active
    }

    pub fn summary(&self) -> String {
        if let Some(ref sim) = self.active_sim {
            format!("Active sim detected ({sim})")
        } else if self.windows_dnd_active {
            self.windows_dnd_reason.clone()
        } else {
            "Ready".into()
        }
    }
}

/// Fast synchronous scan checking whether any supported racing sim (or launcher) is currently active.
pub fn detect_running_sim_now() -> Option<String> {
    let sims = build_sim_library();
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let running: HashSet<String> = sys
        .processes()
        .values()
        .map(|p| {
            let n = p.name().to_string_lossy().to_lowercase();
            n.strip_suffix(".exe").unwrap_or(&n).to_string()
        })
        .collect();

    for sim in &sims {
        if sim
            .process_names
            .iter()
            .any(|pn| running.contains(&pn.to_lowercase()))
        {
            return Some(sim.name.clone());
        }
    }
    for sim in &sims {
        if sim
            .launcher_process_names
            .iter()
            .any(|pn| running.contains(&pn.to_lowercase()))
        {
            return Some(sim.name.clone());
        }
    }
    None
}

/// Queries Windows Shell Notification State (`SHQueryUserNotificationState`) to detect:
/// - Fullscreen 3D Game Mode (`QUNS_RUNNING_D3D_FULL_SCREEN`)
/// - Fullscreen Busy App (`QUNS_BUSY`)
/// - Presentation / Do Not Disturb (`QUNS_PRESENTATION_MODE`)
/// - Windows Focus Assist / Quiet Hours (`QUNS_QUIET_TIME`)
pub fn check_windows_dnd_or_game_mode() -> (bool, String) {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{
            QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
            SHQueryUserNotificationState,
        };
        if let Ok(state) = unsafe { SHQueryUserNotificationState() } {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                return (true, "Windows Fullscreen 3D Game Mode active".into());
            }
            if state == QUNS_QUIET_TIME {
                return (true, "Windows Focus Assist / Do Not Disturb active".into());
            }
            if state == QUNS_PRESENTATION_MODE {
                return (true, "Windows Presentation / DND Mode active".into());
            }
            if state == QUNS_BUSY {
                return (true, "Windows Fullscreen / Busy App active".into());
            }
        }
    }
    (false, "Normal".into())
}

/// Runs both pre-launch quiet checks (active racing sim + Windows DND/Game Mode) before showing UI.
pub fn check_quiet_launch_state() -> QuietLaunchCheck {
    let active_sim = detect_running_sim_now();
    let (windows_dnd_active, windows_dnd_reason) = check_windows_dnd_or_game_mode();
    QuietLaunchCheck {
        active_sim,
        windows_dnd_active,
        windows_dnd_reason,
    }
}

/// Scans Steam `libraryfolders.vdf` to detect which Steam App IDs are installed locally.
fn detect_installed_steam_app_ids() -> HashSet<u32> {
    let mut ids = HashSet::new();
    let vdf_paths = [
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf"),
        PathBuf::from(r"C:\Program Files\Steam\steamapps\libraryfolders.vdf"),
    ];
    for p in vdf_paths {
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        let mut in_apps = false;
        for raw in text.lines() {
            let line = raw.trim();
            if line.starts_with("\"apps\"") {
                in_apps = true;
                continue;
            }
            if in_apps {
                if line == "}" {
                    in_apps = false;
                    continue;
                }
                if let Some(first_q) = line.find('"') {
                    let rest = &line[first_q + 1..];
                    if let Some(end_q) = rest.find('"') {
                        if let Ok(app_id) = rest[..end_q].parse::<u32>() {
                            ids.insert(app_id);
                        }
                    }
                }
            }
        }
    }
    ids
}

pub fn build_sim_library() -> Vec<SimGameEntry> {
    let steam_ids = detect_installed_steam_app_ids();
    let iracing_ui_path = crate::backend::iracing_quickrace::detect_iracing_ui_exe();
    let iracing_local = iracing_ui_path.is_some();

    let mut sims = vec![
        SimGameEntry {
            id: "iracing".into(),
            name: "iRacing".into(),
            short_name: "iR".into(),
            // NEVER launch iRacing via Steam — always use the native iRacing Launcher (`iRacingUI.exe`)!
            steam_app_id: None,
            native_launcher_exe: iracing_ui_path.map(|p| p.to_string_lossy().to_string()),
            launcher_process_names: vec!["iracingui".into()],
            process_names: vec![
                "iracingsim64dx11".into(),
                "iracingsim64".into(),
            ],
            default_slot: 1,
            ffb_summary: "Marvin AIRA 360Hz · DD2 Setup 1".into(),
            companion_apps: vec![
                "SimHub".into(),
                "Marvin AIRA".into(),
                "Racelab".into(),
                "Garage 61".into(),
            ],
            installed: iracing_local,
            accent_hex: 0x2D7FF9,
        },
        SimGameEntry {
            id: "lmu".into(),
            name: "Le Mans Ultimate".into(),
            short_name: "LMU".into(),
            steam_app_id: Some(2399420),
            native_launcher_exe: None,
            launcher_process_names: Vec::new(),
            process_names: vec!["le mans ultimate".into(), "lemansultimate".into()],
            default_slot: 2,
            ffb_summary: "DD2 Native 25 Nm · Setup 2".into(),
            companion_apps: vec!["SimHub".into(), "Racelab".into(), "Discord".into()],
            installed: steam_ids.contains(&2399420),
            accent_hex: 0xE11D48,
        },
        SimGameEntry {
            id: "r3e".into(),
            name: "RaceRoom".into(),
            short_name: "R3E".into(),
            steam_app_id: Some(211500),
            native_launcher_exe: None,
            launcher_process_names: Vec::new(),
            process_names: vec!["rrre64".into(), "rrre.exe".into()],
            default_slot: 3,
            ffb_summary: "DD2 Linear · Setup 3".into(),
            companion_apps: vec!["SimHub".into(), "Garage 61".into()],
            installed: steam_ids.contains(&211500),
            accent_hex: 0xF97316,
        },
        SimGameEntry {
            id: "ace".into(),
            name: "Assetto Corsa Evo".into(),
            short_name: "ACE".into(),
            steam_app_id: Some(3058630),
            native_launcher_exe: None,
            launcher_process_names: Vec::new(),
            process_names: vec!["assettocorsaevo".into()],
            default_slot: 4,
            ffb_summary: "DD2 Peak · Setup 4".into(),
            companion_apps: vec!["SimHub".into(), "Racelab".into()],
            installed: steam_ids.contains(&3058630),
            accent_hex: 0xEF4444,
        },
        SimGameEntry {
            id: "acr".into(),
            name: "Assetto Corsa Rally".into(),
            short_name: "ACR".into(),
            steam_app_id: Some(3917090),
            native_launcher_exe: None,
            launcher_process_names: Vec::new(),
            process_names: vec!["assettocorsarally".into(), "acrally".into(), "acr.exe".into()],
            default_slot: 5,
            ffb_summary: "DD2 Rally · HBP Handbrake · Setup 5".into(),
            companion_apps: vec!["SimHub".into(), "MOZA Pit House".into()],
            installed: steam_ids.contains(&3917090),
            accent_hex: 0xF59E0B,
        },
        SimGameEntry {
            id: "ams2".into(),
            name: "Automobilista 2".into(),
            short_name: "AMS2".into(),
            steam_app_id: Some(1066890),
            native_launcher_exe: None,
            launcher_process_names: Vec::new(),
            process_names: vec!["ams2avx".into(), "ams2.exe".into()],
            default_slot: 1,
            ffb_summary: "DD2 Default+ · Setup 1".into(),
            companion_apps: vec!["SimHub".into(), "Racelab".into()],
            installed: steam_ids.contains(&1066890),
            accent_hex: 0x10B981,
        },
    ];
    let _ = &mut sims;
    sims
}

/// Launches the chosen racing simulator:
/// - **iRacing ALWAYS launches via the native `iRacingUI.exe` launcher (NEVER Steam!)**
/// - Other sims use custom launcher path if configured, otherwise their Steam URI.
pub fn launch_sim_game(
    sim: &SimGameEntry,
    custom_launcher_override: Option<&str>,
) -> Result<String, String> {
    launch_sim_game_with_args(sim, custom_launcher_override, None)
}

pub fn launch_sim_game_with_args(
    sim: &SimGameEntry,
    custom_launcher_override: Option<&str>,
    launch_args: Option<&str>,
) -> Result<String, String> {
    let args_clean = launch_args.map(|s| s.trim()).filter(|s| !s.is_empty());

    // 1. iRacing strictly uses native iRacingUI.exe (never Steam!)
    if sim.id == "iracing" {
        let exe_path = custom_launcher_override
            .filter(|s| !s.trim().is_empty() && PathBuf::from(s.trim()).exists())
            .map(PathBuf::from)
            .or_else(|| {
                sim.native_launcher_exe
                    .as_deref()
                    .map(PathBuf::from)
                    .filter(|p| p.exists())
            })
            .or_else(crate::backend::iracing_quickrace::detect_iracing_ui_exe)
            .ok_or_else(|| {
                "iRacing Launcher (iRacingUI.exe) not found — set path in Game Profiles".to_string()
            })?;

        let exe_str = exe_path.to_string_lossy().to_string();
        let work_dir = exe_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default();

        #[cfg(windows)]
        {
            let exe_bg = exe_str.clone();
            let dir_bg = work_dir.to_string_lossy().to_string();
            let args_bg = args_clean.map(|s| s.to_string()).unwrap_or_default();
            std::thread::spawn(move || {
                use windows::Win32::System::Com::{
                    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
                    CoUninitialize,
                };
                use windows::Win32::UI::Shell::ShellExecuteW;
                use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
                use windows::core::PCWSTR;

                let op: Vec<u16> = "open\0".encode_utf16().collect();
                let wfile: Vec<u16> = exe_bg.encode_utf16().chain(std::iter::once(0)).collect();
                let wargs: Vec<u16> = args_bg.encode_utf16().chain(std::iter::once(0)).collect();
                let wdir: Vec<u16> = dir_bg.encode_utf16().chain(std::iter::once(0)).collect();
                unsafe {
                    let com_ok = CoInitializeEx(
                        None,
                        COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
                    )
                    .is_ok();
                    let _ = ShellExecuteW(
                        None,
                        PCWSTR(op.as_ptr()),
                        PCWSTR(wfile.as_ptr()),
                        if args_bg.is_empty() {
                            PCWSTR::null()
                        } else {
                            PCWSTR(wargs.as_ptr())
                        },
                        if dir_bg.is_empty() {
                            PCWSTR::null()
                        } else {
                            PCWSTR(wdir.as_ptr())
                        },
                        SW_SHOWNORMAL,
                    );
                    if com_ok {
                        CoUninitialize();
                    }
                }
            });
        }
        return Ok("Launching iRacing Launcher (iRacingUI.exe · direct, no Steam)…".into());
    }

    // 2. Other sims: custom EXE override if set, else Steam protocol URI (with optional VR / CLI args)
    let (target, exec_args) =
        if let Some(custom) = custom_launcher_override.filter(|s| !s.trim().is_empty()) {
            (
                custom.trim().to_string(),
                args_clean.map(|s| s.to_string()).unwrap_or_default(),
            )
        } else if let Some(app_id) = sim.steam_app_id {
            if let Some(a) = args_clean {
                let enc = a.replace(' ', "%20");
                (format!("steam://run/{app_id}//{enc}/"), String::new())
            } else {
                (format!("steam://rungameid/{app_id}"), String::new())
            }
        } else {
            return Err(format!("No launcher configured for {}", sim.name));
        };

    #[cfg(windows)]
    {
        let target_bg = target.clone();
        let args_bg = exec_args.clone();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            };
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            use windows::core::PCWSTR;

            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let wtarget: Vec<u16> = target_bg.encode_utf16().chain(std::iter::once(0)).collect();
            let wargs: Vec<u16> = args_bg.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let com_ok =
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
                let _ = ShellExecuteW(
                    None,
                    PCWSTR(op.as_ptr()),
                    PCWSTR(wtarget.as_ptr()),
                    if args_bg.is_empty() {
                        PCWSTR::null()
                    } else {
                        PCWSTR(wargs.as_ptr())
                    },
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
                if com_ok {
                    CoUninitialize();
                }
            }
        });
        Ok(format!("Launching {} ({target})…", sim.name))
    }
    #[cfg(not(windows))]
    {
        Ok(format!("Launching {} ({target})", sim.name))
    }
}

/// Game-Aware Always-On-Top & Auto-Pause Watchdog Engine.
pub struct GameWatchdog {
    sys: System,
    sims: Vec<SimGameEntry>,
    phase: WatchdogPhase,
    launch_started_at: Option<Instant>,
    debounce_started_at: Option<Instant>,
}

impl GameWatchdog {
    pub fn new() -> Self {
        Self {
            sys: System::new(),
            sims: build_sim_library(),
            phase: WatchdogPhase::Idle,
            launch_started_at: None,
            debounce_started_at: None,
        }
    }

    pub fn notify_launching(&mut self, sim_name: String) {
        self.phase = WatchdogPhase::Launching { sim_name };
        self.launch_started_at = Some(Instant::now());
        self.debounce_started_at = None;
    }

    pub fn poll(&mut self, hud_open: bool) -> GameWatchdogSnapshot {
        self.sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

        let mut running_sim: Option<(String, String)> = None;
        let mut open_launcher: Option<(String, String, String)> = None;
        for proc_ in self.sys.processes().values() {
            let pname = proc_.name().to_string_lossy().to_lowercase();
            for sim in &self.sims {
                if sim.process_names.iter().any(|needle| pname.contains(needle)) {
                    running_sim = Some((sim.name.clone(), proc_.name().to_string_lossy().to_string()));
                    break;
                }
                if open_launcher.is_none()
                    && sim
                        .launcher_process_names
                        .iter()
                        .any(|needle| pname.contains(needle))
                {
                    open_launcher = Some((
                        sim.id.clone(),
                        sim.name.clone(),
                        proc_.name().to_string_lossy().to_string(),
                    ));
                }
            }
            if running_sim.is_some() {
                break;
            }
        }

        match (&self.phase, running_sim, open_launcher) {
            // Active 3D sim on track -> enter GameRunningPaused or GameRunningHudOnly (closes Launcher Overlay)
            (_, Some((sim_name, proc_name)), _) => {
                self.debounce_started_at = None;
                self.launch_started_at = None;
                self.phase = if hud_open {
                    WatchdogPhase::GameRunningHudOnly { sim_name }
                } else {
                    WatchdogPhase::GameRunningPaused { sim_name }
                };
                let (dnd_on, dnd_reason) = check_windows_dnd_or_game_mode();
                return GameWatchdogSnapshot {
                    sims: self.sims.clone(),
                    phase: self.phase.clone(),
                    running_process: Some(proc_name),
                    active_launcher_sim: None,
                    windows_dnd_active: dnd_on,
                    windows_dnd_reason: dnd_reason,
                };
            }
            // Game Launcher open (e.g. iRacingUI.exe) -> show Game Launcher Overlay & keep HID active!
            (_, None, Some((sim_id, sim_name, proc_name))) => {
                self.debounce_started_at = None;
                self.launch_started_at = None;
                self.phase = WatchdogPhase::LauncherOpen {
                    sim_id: sim_id.clone(),
                    sim_name,
                };
                let (dnd_on, dnd_reason) = check_windows_dnd_or_game_mode();
                return GameWatchdogSnapshot {
                    sims: self.sims.clone(),
                    phase: self.phase.clone(),
                    running_process: Some(proc_name),
                    active_launcher_sim: Some(sim_id),
                    windows_dnd_active: dnd_on,
                    windows_dnd_reason: dnd_reason,
                };
            }
            // Still launching (up to 25s grace period while launcher/sim spawns)
            (WatchdogPhase::Launching { .. }, None, None) => {
                if self
                    .launch_started_at
                    .map(|t| t.elapsed().as_secs() >= 25)
                    .unwrap_or(true)
                {
                    self.phase = WatchdogPhase::Idle;
                    self.launch_started_at = None;
                }
            }
            // Sim or Launcher just exited -> 2.0s post-race debounce before returning Big Screen topmost
            (
                WatchdogPhase::LauncherOpen { sim_name, .. }
                | WatchdogPhase::GameRunningPaused { sim_name }
                | WatchdogPhase::GameRunningHudOnly { sim_name },
                None,
                None,
            ) => {
                self.phase = WatchdogPhase::PostRaceDebounce {
                    sim_name: sim_name.clone(),
                };
                self.debounce_started_at = Some(Instant::now());
            }
            (WatchdogPhase::PostRaceDebounce { .. }, None, None) => {
                if self
                    .debounce_started_at
                    .map(|t| t.elapsed().as_millis() >= 2000)
                    .unwrap_or(true)
                {
                    self.phase = WatchdogPhase::Idle;
                    self.debounce_started_at = None;
                }
            }
            (WatchdogPhase::Idle, None, None) => {}
        }

        let (dnd_on, dnd_reason) = check_windows_dnd_or_game_mode();
        GameWatchdogSnapshot {
            sims: self.sims.clone(),
            phase: self.phase.clone(),
            running_process: None,
            active_launcher_sim: None,
            windows_dnd_active: dnd_on,
            windows_dnd_reason: dnd_reason,
        }
    }
}

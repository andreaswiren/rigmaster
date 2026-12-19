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
    pub process_names: Vec<String>,
    pub default_slot: u8, // 1..=5 = S_1..S_5
    pub ffb_summary: String,
    pub companion_apps: Vec<String>,
    pub installed: bool,
    pub accent_hex: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchdogPhase {
    Idle,
    Launching { sim_name: String },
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
                | Self::GameRunningPaused { .. }
                | Self::GameRunningHudOnly { .. }
                | Self::PostRaceDebounce { .. }
        )
    }

    pub fn is_paused(&self) -> bool {
        matches!(self, Self::GameRunningPaused { .. })
    }

    pub fn active_sim_name(&self) -> Option<&str> {
        match self {
            Self::Idle => None,
            Self::Launching { sim_name }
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
    let iracing_local = PathBuf::from(r"C:\Program Files (x86)\iRacing\ui\iRacingUI.exe").exists()
        || PathBuf::from(r"C:\Program Files (x86)\iRacing\iRacingUI.exe").exists();

    let mut sims = vec![
        SimGameEntry {
            id: "iracing".into(),
            name: "iRacing".into(),
            short_name: "iR".into(),
            steam_app_id: Some(266410),
            process_names: vec![
                "iracingsim64dx11".into(),
                "iracingsim64".into(),
                "iracingui".into(),
            ],
            default_slot: 1,
            ffb_summary: "Marvin AIRA 360Hz · DD2 Setup 1".into(),
            companion_apps: vec![
                "SimHub".into(),
                "Marvin AIRA".into(),
                "Racelab".into(),
                "Garage 61".into(),
            ],
            installed: iracing_local || steam_ids.contains(&266410),
            accent_hex: 0x2D7FF9,
        },
        SimGameEntry {
            id: "lmu".into(),
            name: "Le Mans Ultimate".into(),
            short_name: "LMU".into(),
            steam_app_id: Some(2399420),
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
            process_names: vec!["assettocorsarally".into(), "acrally".into()],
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
            process_names: vec!["ams2avx".into(), "ams2.exe".into()],
            default_slot: 1,
            ffb_summary: "DD2 Default+ · Setup 1".into(),
            companion_apps: vec!["SimHub".into(), "Racelab".into()],
            installed: steam_ids.contains(&1066890),
            accent_hex: 0x10B981,
        },
    ];
    // Preserve logical order (iRacing first)
    let _ = &mut sims;
    sims
}

/// Launches the chosen racing simulator via Steam protocol URI (or direct local executable).
pub fn launch_sim_game(sim: &SimGameEntry) -> Result<String, String> {
    let target = if let Some(app_id) = sim.steam_app_id {
        format!("steam://rungameid/{app_id}")
    } else {
        return Err(format!("No launcher URI configured for {}", sim.name));
    };

    #[cfg(windows)]
    {
        let target_bg = target.clone();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            };
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            use windows::core::PCWSTR;

            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let wtarget: Vec<u16> = target_bg.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let com_ok =
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
                let _ = ShellExecuteW(
                    None,
                    PCWSTR(op.as_ptr()),
                    PCWSTR(wtarget.as_ptr()),
                    PCWSTR::null(),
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
        'outer: for proc_ in self.sys.processes().values() {
            let pname = proc_.name().to_string_lossy().to_lowercase();
            for sim in &self.sims {
                if sim.process_names.iter().any(|needle| pname.contains(needle)) {
                    running_sim = Some((sim.name.clone(), proc_.name().to_string_lossy().to_string()));
                    break 'outer;
                }
            }
        }

        match (&self.phase, running_sim) {
            // Game detected running -> enter GameRunningPaused or GameRunningHudOnly
            (_, Some((sim_name, proc_name))) => {
                self.debounce_started_at = None;
                self.launch_started_at = None;
                self.phase = if hud_open {
                    WatchdogPhase::GameRunningHudOnly { sim_name }
                } else {
                    WatchdogPhase::GameRunningPaused { sim_name }
                };
                return GameWatchdogSnapshot {
                    sims: self.sims.clone(),
                    phase: self.phase.clone(),
                    running_process: Some(proc_name),
                };
            }
            // Still launching (up to 25s grace period while Steam spawns the sim EXE)
            (WatchdogPhase::Launching { .. }, None) => {
                if self
                    .launch_started_at
                    .map(|t| t.elapsed().as_secs() >= 25)
                    .unwrap_or(true)
                {
                    self.phase = WatchdogPhase::Idle;
                    self.launch_started_at = None;
                }
            }
            // Game just exited -> 2.0s post-race debounce before returning Big Screen topmost
            (
                WatchdogPhase::GameRunningPaused { sim_name }
                | WatchdogPhase::GameRunningHudOnly { sim_name },
                None,
            ) => {
                self.phase = WatchdogPhase::PostRaceDebounce {
                    sim_name: sim_name.clone(),
                };
                self.debounce_started_at = Some(Instant::now());
            }
            (WatchdogPhase::PostRaceDebounce { .. }, None) => {
                if self
                    .debounce_started_at
                    .map(|t| t.elapsed().as_millis() >= 2000)
                    .unwrap_or(true)
                {
                    self.phase = WatchdogPhase::Idle;
                    self.debounce_started_at = None;
                }
            }
            (WatchdogPhase::Idle, None) => {}
        }

        GameWatchdogSnapshot {
            sims: self.sims.clone(),
            phase: self.phase.clone(),
            running_process: None,
        }
    }
}

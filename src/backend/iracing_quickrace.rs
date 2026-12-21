use crate::backend::hardware_inputs::HardwareTelemetrySnapshot;
use crate::backend::rig_controller::{ButtonBinding, is_vk_down, scan_pressed_vks, vk_name};
use crate::backend::vr_runtime::{DisplayOutputMode, VrRuntimePref};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

fn default_true() -> bool {
    true
}

fn default_slot_1() -> u8 {
    1
}

/// Per-game companion app policy — allows each Game Profile to override Global App Checks,
/// e.g. requiring Marvin AIRA ON for iRacing while automatically stopping it for LMU / AC Evo / AMS2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppProfilePolicy {
    #[default]
    UseGlobal,
    RequireRunning,
    MustBeStopped,
    Ignore,
}

impl AppProfilePolicy {
    pub fn all() -> &'static [Self] {
        &[
            Self::UseGlobal,
            Self::RequireRunning,
            Self::MustBeStopped,
            Self::Ignore,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::UseGlobal => "Global",
            Self::RequireRunning => "Require ON",
            Self::MustBeStopped => "Force OFF",
            Self::Ignore => "Ignore",
        }
    }
}

/// How a Game Profile launches its sim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GameLaunchMode {
    #[default]
    Launcher,
    QuickAiRace,
    CommandLine,
}

impl GameLaunchMode {
    pub fn all() -> &'static [GameLaunchMode] {
        &[Self::Launcher, Self::QuickAiRace, Self::CommandLine]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Launcher => "Standard Launcher",
            Self::QuickAiRace => "Quick AI Race",
            Self::CommandLine => "Direct CLI Launch",
        }
    }
}

/// Independent vendor + device + profile assignment for a single rig hardware role.
/// Allows mixing vendors freely (e.g. Fanatec base+wheel, Simucube brake, Fanatec throttle/clutch, Moza handbrake/shifter).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceAssignment {
    #[serde(default)]
    pub vendor: String,
    #[serde(default)]
    pub device_model: String,
    #[serde(default)]
    pub profile_slot: String,
}

impl DeviceAssignment {
    pub fn new(vendor: &str, device_model: &str, profile_slot: &str) -> Self {
        Self {
            vendor: vendor.into(),
            device_model: device_model.into(),
            profile_slot: profile_slot.into(),
        }
    }
}

impl Default for DeviceAssignment {
    fn default() -> Self {
        Self::new("None", "Not Assigned", "Default")
    }
}

/// Complete multi-vendor per-function rig hardware profile attached to a Game Profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RigHardwareProfile {
    #[serde(default = "default_wheel_base")]
    pub wheel_and_base: DeviceAssignment,
    #[serde(default = "default_brake")]
    pub brake: DeviceAssignment,
    #[serde(default = "default_throttle")]
    pub throttle: DeviceAssignment,
    #[serde(default = "default_clutch")]
    pub clutch: DeviceAssignment,
    #[serde(default = "default_handbrake")]
    pub handbrake: DeviceAssignment,
    #[serde(default = "default_shifter")]
    pub shifter: DeviceAssignment,
}

fn default_wheel_base() -> DeviceAssignment {
    DeviceAssignment::new("Fanatec", "Podium DD2 + PBME", "Setup 1")
}
fn default_brake() -> DeviceAssignment {
    DeviceAssignment::new("Fanatec", "ClubSport V3 Brake", "BRF 50%")
}
fn default_throttle() -> DeviceAssignment {
    DeviceAssignment::new("Fanatec", "ClubSport V3 Throttle", "Linear")
}
fn default_clutch() -> DeviceAssignment {
    DeviceAssignment::new("Fanatec", "ClubSport V3 Clutch", "Bite Point")
}
fn default_handbrake() -> DeviceAssignment {
    DeviceAssignment::new("Moza", "Moza HBP Handbrake", "Progressive")
}
fn default_shifter() -> DeviceAssignment {
    DeviceAssignment::new("Moza", "Moza SGP Sequential", "Sequential")
}

impl Default for RigHardwareProfile {
    fn default() -> Self {
        Self {
            wheel_and_base: default_wheel_base(),
            brake: default_brake(),
            throttle: default_throttle(),
            clutch: default_clutch(),
            handbrake: default_handbrake(),
            shifter: default_shifter(),
        }
    }
}

/// Vendors selectable independently for each hardware function.
pub const RIG_VENDORS: &[&str] = &[
    "Fanatec",
    "Simucube",
    "Simagic",
    "Moza",
    "Heusinkveld",
    "VRS",
    "Asetek",
    "Logitech",
    "Other",
    "None",
];

pub fn suggested_models_for(role: &str, vendor: &str) -> &'static [&'static str] {
    match (role, vendor) {
        ("wheel_and_base", "Fanatec") => &[
            "Podium DD2 + PBME",
            "Podium DD2 + Formula V2.5",
            "Podium DD1 + BMW M4 GT3",
            "ClubSport DD+ + ClubSport RS",
            "CSL DD + McLaren GT3 V2",
        ],
        ("wheel_and_base", "Simucube") => &[
            "Simucube 2 Pro + Cube Controls",
            "Simucube 2 Ultimate + Tahko GT-21",
            "Simucube 2 Sport + Ascher F28",
        ],
        ("wheel_and_base", "Simagic") => &[
            "Alpha Ultimate + GT Neo",
            "Alpha + FX Pro",
            "Alpha Mini + GTS",
        ],
        ("wheel_and_base", "Moza") => &[
            "Moza R16 + GS V2P",
            "Moza R12 + KS",
            "Moza R9 + RS V2",
        ],
        ("wheel_and_base", "Logitech") => &["G PRO Racing Wheel", "G923 TrueForce"],
        ("wheel_and_base", "Asetek") => &["Invicta + Forte Formula", "Forte + La Prima"],
        ("wheel_and_base", "VRS") => &["DirectForce Pro + R295"],
        ("brake", "Simucube") => &["ActivePedal Pro (Brake)", "ActivePedal Ultimate (Brake)"],
        ("brake", "Fanatec") => &["ClubSport V3 Brake", "CSL Elite V2 Load Cell"],
        ("brake", "Heusinkveld") => &["Sprint Brake", "Ultimate+ Brake"],
        ("brake", "Simagic") => &["P1000 Hydraulic Brake", "P2000 Brake"],
        ("brake", "Moza") => &["CRP2 Load Cell Brake", "SR-P Brake"],
        ("brake", "VRS") => &["DirectForce Pro Brake"],
        ("brake", "Asetek") => &["Invicta Hydraulic Brake", "Forte Brake"],
        ("throttle", "Fanatec") => &["ClubSport V3 Throttle", "CSL Elite V2 Throttle"],
        ("throttle", "Simucube") => &["ActivePedal Throttle", "Passive Throttle"],
        ("throttle", "Heusinkveld") => &["Sprint Throttle", "Ultimate+ Throttle"],
        ("throttle", "Simagic") => &["P1000 Throttle", "P2000 Throttle"],
        ("throttle", "Moza") => &["CRP2 Throttle", "SR-P Throttle"],
        ("clutch", "Fanatec") => &["ClubSport V3 Clutch", "Podium Dual Clutch Paddles"],
        ("clutch", "Heusinkveld") => &["Sprint Clutch", "Ultimate+ Clutch"],
        ("clutch", "Simagic") => &["P1000 Clutch", "P2000 Clutch"],
        ("clutch", "Moza") => &["CRP2 Clutch"],
        ("handbrake", "Moza") => &["Moza HBP Handbrake"],
        ("handbrake", "Fanatec") => &["ClubSport Handbrake V1.5", "ClubSport Handbrake V2"],
        ("handbrake", "Simagic") => &["TB-1 Handbrake", "TB-RS Hydraulic"],
        ("handbrake", "Heusinkveld") => &["Heusinkveld Handbrake V2"],
        ("shifter", "Moza") => &["Moza SGP Sequential", "Moza HGP H-Pattern"],
        ("shifter", "Fanatec") => &["ClubSport Shifter SQ V1.5"],
        ("shifter", "Simagic") => &["DS-8X Shifter", "Q1S Sequential"],
        (_, "None") => &["Disabled / Not Used"],
        _ => &["Custom Device"],
    }
}

pub fn suggested_profiles_for(role: &str, vendor: &str) -> &'static [&'static str] {
    match (role, vendor) {
        ("wheel_and_base", "Fanatec") => &[
            "Setup 1",
            "Setup 2",
            "Setup 3",
            "Setup 4",
            "Setup 5",
            "Auto Setup",
        ],
        ("wheel_and_base", _) => &["GT3 / Endurance", "Formula / High Force", "Rally / Drift", "Road / Default"],
        ("brake", "Simucube") => &["GT3 65kg + ABS", "Formula 85kg Stiff", "Rally 45kg Soft", "Wet Low-Lock"],
        ("brake", _) => &["BRF 50% Linear", "BRF 70% Stiff", "BRF 35% Soft", "Progressive"],
        ("throttle", _) => &["Linear", "Wet Progressive", "Quick Response"],
        ("clutch", _) => &["Bite Point 42%", "Linear", "Dual-Clutch Launch", "Off / Auto"],
        ("handbrake", _) => &["Progressive", "Linear", "S-Curve", "Rally Bite"],
        ("shifter", _) => &["Sequential", "H-Pattern", "Wheel Paddles Only"],
        _ => &["Default"],
    }
}

/// Recorded click step inside a game's launcher window — stores BOTH UI Automation label/control metadata
/// (used first during playback for layout-independent clicking!) AND relative `(rel_x, rel_y)` fallback.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuickRaceClickStep {
    pub label: String,
    #[serde(default)]
    pub control_type: String,
    #[serde(default)]
    pub automation_id: String,
    pub rel_x: f32,
    pub rel_y: f32,
    pub delay_ms: u64,
}

/// Live interactive UI control discovered inside `iRacingUI.exe` via Windows UI Automation.
#[derive(Clone, Debug)]
pub struct ScannedUiControl {
    pub label: String,
    pub control_type: String,
    pub automation_id: String,
    pub rel_x: f32,
    pub rel_y: f32,
}

/// A named, reusable Game Profile (supports multiple profiles per sim, e.g. Flat Screen vs. VR,
/// GT3 vs. Rally, different multi-vendor hardware profiles, Quick AI Race sequences, and CLI args).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameProfileConfig {
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub profile_name: String,
    pub sim_id: String,
    #[serde(default)]
    pub display_mode: DisplayOutputMode,
    #[serde(default)]
    pub vr_runtime: VrRuntimePref,
    #[serde(default)]
    pub launch_mode: GameLaunchMode,
    #[serde(default)]
    pub cli_launch_args: String,
    #[serde(default)]
    pub display_profile_name: String,
    #[serde(default)]
    pub marvin_profile_name: String,
    #[serde(default)]
    pub simhub_profile_name: String,
    #[serde(default)]
    pub rig_hardware: RigHardwareProfile,
    #[serde(default = "default_slot_1")]
    pub default_dd2_slot: u8,
    /// Explicit native launcher executable path (for iRacing: `iRacingUI.exe`, NEVER Steam!)
    #[serde(default)]
    pub custom_launcher_path: Option<String>,
    /// Enables the compact floating "Game Launcher Overlay" when this sim's launcher is open
    #[serde(default = "default_true")]
    pub show_launcher_overlay: bool,
    /// Selected AI Race / Season preset name (e.g. "GT3 Series" from Documents\iRacing\aiseasons)
    #[serde(default)]
    pub ai_preset_name: String,
    /// Wheel / shifter / button-box button bound to trigger Quick AI Race
    #[serde(default)]
    pub quick_race_hid: Option<ButtonBinding>,
    /// Global keyboard key bound to trigger Quick AI Race (Win32 VK code, e.g. F8 = 0x77)
    #[serde(default)]
    pub quick_race_vk: Option<u32>,
    /// Recorded UIA-labeled + coordinate-fallback Quick Race click sequence
    #[serde(default)]
    pub custom_click_steps: Vec<QuickRaceClickStep>,
    /// Per-game companion app policies (e.g. `Marvin AIRA` -> `MustBeStopped` for LMU/ACE/AMS2, `RequireRunning` for iRacing)
    #[serde(default)]
    pub app_policies: HashMap<String, AppProfilePolicy>,
}

pub fn sim_display_name(sim_id: &str) -> &'static str {
    match sim_id {
        "iracing" => "iRacing",
        "lmu" => "Le Mans Ultimate",
        "r3e" => "RaceRoom",
        "ace" => "Assetto Corsa Evo",
        "acr" => "Assetto Corsa Rally",
        "ams2" => "Automobilista 2",
        _ => "Racing Sim",
    }
}

impl GameProfileConfig {
    pub fn default_for(sim_id: &str) -> Self {
        Self::new_profile(
            sim_id,
            &format!("{sim_id}-flat-default"),
            &format!("{} · Normal Display", sim_display_name(sim_id)),
            DisplayOutputMode::FlatScreen,
        )
    }

    pub fn new_profile(
        sim_id: &str,
        profile_id: &str,
        profile_name: &str,
        display_mode: DisplayOutputMode,
    ) -> Self {
        let mut hw = RigHardwareProfile::default();
        let dd2_slot = match sim_id {
            "iracing" => 1,
            "lmu" => 2,
            "r3e" => 3,
            "ace" => 4,
            "acr" => 5,
            _ => 1,
        };
        hw.wheel_and_base.profile_slot = format!("Setup {dd2_slot}");
        if sim_id == "acr" {
            hw.handbrake.profile_slot = "Rally Bite".into();
        }
        let is_iracing = sim_id == "iracing";
        let cli_args = if display_mode == DisplayOutputMode::Vr {
            default_vr_cli_for_sim(sim_id, VrRuntimePref::OpenXr)
        } else {
            String::new()
        };

        let mut app_policies = HashMap::new();
        app_policies.insert("SimHub".into(), AppProfilePolicy::RequireRunning);
        if is_iracing {
            app_policies.insert("Marvin AIRA".into(), AppProfilePolicy::RequireRunning);
            app_policies.insert("Garage 61".into(), AppProfilePolicy::RequireRunning);
        } else {
            // Marvin AIRA is iRacing-only; stop it automatically when launching non-iRacing sims!
            app_policies.insert("Marvin AIRA".into(), AppProfilePolicy::MustBeStopped);
        }

        Self {
            profile_id: profile_id.to_string(),
            profile_name: profile_name.to_string(),
            sim_id: sim_id.to_string(),
            display_mode,
            vr_runtime: if display_mode == DisplayOutputMode::Vr {
                VrRuntimePref::OpenXr
            } else {
                VrRuntimePref::Auto
            },
            launch_mode: GameLaunchMode::Launcher,
            cli_launch_args: cli_args,
            display_profile_name: String::new(),
            marvin_profile_name: String::new(),
            simhub_profile_name: String::new(),
            rig_hardware: hw,
            default_dd2_slot: dd2_slot,
            custom_launcher_path: if is_iracing {
                detect_iracing_ui_exe().map(|p| p.to_string_lossy().to_string())
            } else {
                None
            },
            show_launcher_overlay: is_iracing,
            ai_preset_name: if is_iracing {
                scan_iracing_ai_presets()
                    .into_iter()
                    .find(|n| n.eq_ignore_ascii_case("GT3 Series"))
                    .or_else(|| scan_iracing_ai_presets().into_iter().next())
                    .unwrap_or_else(|| "GT3 Series".into())
            } else {
                String::new()
            },
            quick_race_hid: None,
            quick_race_vk: if is_iracing { Some(0x77) } else { None },
            custom_click_steps: Vec::new(),
            app_policies,
        }
    }

    /// Resolves effective app policy for a given monitored app name, falling back to Global check state.
    pub fn effective_app_policy(&self, app_name: &str, global_enabled: bool) -> AppProfilePolicy {
        match self
            .app_policies
            .get(app_name)
            .copied()
            .unwrap_or(AppProfilePolicy::UseGlobal)
        {
            AppProfilePolicy::UseGlobal => {
                if global_enabled {
                    AppProfilePolicy::RequireRunning
                } else {
                    AppProfilePolicy::Ignore
                }
            }
            other => other,
        }
    }

    pub fn binding_badge(&self) -> Option<String> {
        match (&self.quick_race_hid, self.quick_race_vk) {
            (Some(h), Some(vk)) => Some(format!("{} / {}", h.compact_badge(), vk_name(vk))),
            (Some(h), None) => Some(h.compact_badge()),
            (None, Some(vk)) => Some(vk_name(vk)),
            (None, None) => None,
        }
    }

    /// Returns the active wheel/base setup label from this Game Profile (Fanatec Setup 1..5 / Auto Setup,
    /// or the selected profile slot for non-Fanatec wheel bases).
    pub fn wheel_setup_label(&self) -> String {
        let wb = &self.rig_hardware.wheel_and_base;
        if wb.vendor.eq_ignore_ascii_case("None") {
            return "No Wheel".into();
        }
        if wb.vendor.eq_ignore_ascii_case("Fanatec") {
            crate::backend::fanatec_hid_tuning::slot_index_to_label(self.default_dd2_slot)
                .to_string()
        } else if !wb.profile_slot.trim().is_empty() {
            wb.profile_slot.clone()
        } else {
            wb.device_model.clone()
        }
    }

    /// Compact badge text for the bound wheel base & setup slot (e.g. `BOUND DD2: Setup 1`).
    pub fn wheel_bound_badge(&self) -> String {
        let wb = &self.rig_hardware.wheel_and_base;
        if wb.vendor.eq_ignore_ascii_case("None") {
            "WHEEL: NONE".into()
        } else if wb.vendor.eq_ignore_ascii_case("Fanatec") {
            format!("BOUND DD2: {}", self.wheel_setup_label())
        } else {
            format!(
                "{}: {}",
                wb.vendor.to_uppercase(),
                self.wheel_setup_label()
            )
        }
    }

    /// Concise live hardware summary built directly from this Game Profile's multi-vendor assignments.
    pub fn hardware_summary_line(&self) -> String {
        let hw = &self.rig_hardware;
        let mut parts: Vec<String> = Vec::new();
        if !hw.wheel_and_base.vendor.eq_ignore_ascii_case("None") {
            let model = if hw.wheel_and_base.device_model.is_empty() {
                hw.wheel_and_base.vendor.as_str()
            } else {
                hw.wheel_and_base.device_model.as_str()
            };
            parts.push(format!("{model} ({})", self.wheel_setup_label()));
        }
        if !hw.brake.vendor.eq_ignore_ascii_case("None") {
            let b = if !hw.brake.profile_slot.is_empty() {
                format!("Brake: {} ({})", hw.brake.vendor, hw.brake.profile_slot)
            } else {
                format!("Brake: {}", hw.brake.device_model)
            };
            parts.push(b);
        }
        if !hw.handbrake.vendor.eq_ignore_ascii_case("None") {
            let hb = if !hw.handbrake.profile_slot.is_empty() {
                format!("HB: {}", hw.handbrake.profile_slot)
            } else {
                format!("HB: {}", hw.handbrake.vendor)
            };
            parts.push(hb);
        }
        if !hw.shifter.vendor.eq_ignore_ascii_case("None") {
            let sh = if !hw.shifter.profile_slot.is_empty() {
                format!("Shifter: {}", hw.shifter.profile_slot)
            } else {
                format!("Shifter: {}", hw.shifter.vendor)
            };
            parts.push(sh);
        }
        if parts.is_empty() {
            "Default Rig Hardware".into()
        } else {
            parts.join(" · ")
        }
    }

    /// Resolves final launch command-line arguments combining VR runtime flags + user CLI args.
    pub fn effective_launch_args(&self, force_vr: Option<bool>) -> String {
        let want_vr = force_vr.unwrap_or(self.display_mode == DisplayOutputMode::Vr);
        let user_args = self.cli_launch_args.trim();
        if !want_vr {
            return user_args.to_string();
        }
        let vr_flag = default_vr_cli_for_sim(&self.sim_id, self.vr_runtime);
        if user_args.is_empty() {
            vr_flag
        } else if vr_flag.is_empty() || user_args.to_lowercase().contains(&vr_flag.to_lowercase()) {
            user_args.to_string()
        } else {
            format!("{vr_flag} {user_args}")
        }
    }
}

pub fn default_vr_cli_for_sim(sim_id: &str, rt: VrRuntimePref) -> String {
    match sim_id {
        "ams2" => match rt {
            VrRuntimePref::Oculus => "-vr -oculus".into(),
            VrRuntimePref::OpenVr | VrRuntimePref::SteamVr => "-vr -openvr".into(),
            VrRuntimePref::OpenXr | VrRuntimePref::Auto => "-vr".into(),
        },
        "lmu" | "r3e" | "ace" | "acr" => match rt {
            VrRuntimePref::OpenXr => "-openxr -vr".into(),
            VrRuntimePref::OpenVr | VrRuntimePref::SteamVr => "-openvr -vr".into(),
            VrRuntimePref::Oculus => "-oculus -vr".into(),
            VrRuntimePref::Auto => "-vr".into(),
        },
        // iRacing uses native iRacingUI.exe + rendererDX11OpenXR.ini / OpenVR settings
        _ => String::new(),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameProfilesConfig {
    pub profiles: Vec<GameProfileConfig>,
    #[serde(default)]
    pub active_profile_by_sim: HashMap<String, String>,
}

impl Default for GameProfilesConfig {
    fn default() -> Self {
        let mut cfg = Self {
            profiles: vec![
                GameProfileConfig::new_profile(
                    "iracing",
                    "iracing-flat-default",
                    "iRacing · Normal Display",
                    DisplayOutputMode::FlatScreen,
                ),
                GameProfileConfig::new_profile(
                    "iracing",
                    "iracing-vr-default",
                    "iRacing · VR OpenXR",
                    DisplayOutputMode::Vr,
                ),
                GameProfileConfig::default_for("lmu"),
                GameProfileConfig::default_for("r3e"),
                GameProfileConfig::default_for("ace"),
                GameProfileConfig::default_for("acr"),
                GameProfileConfig::default_for("ams2"),
            ],
            active_profile_by_sim: HashMap::new(),
        };
        cfg.normalize();
        cfg
    }
}

impl GameProfilesConfig {
    /// Migrates legacy single-per-sim profiles cleanly, fills empty IDs/names, and ensures every sim has an active profile.
    pub fn normalize(&mut self) {
        for (idx, p) in self.profiles.iter_mut().enumerate() {
            if p.profile_id.trim().is_empty() {
                p.profile_id = format!("{}-profile-{}", p.sim_id, idx + 1);
            }
            if p.profile_name.trim().is_empty() {
                p.profile_name = format!(
                    "{} · {}",
                    sim_display_name(&p.sim_id),
                    p.display_mode.label()
                );
            }
        }
        self.ensure_all_sims();
        for sim_id in ["iracing", "lmu", "r3e", "ace", "acr", "ams2"] {
            let valid = self
                .active_profile_by_sim
                .get(sim_id)
                .map(|id| self.profiles.iter().any(|p| p.profile_id == *id && p.sim_id == sim_id))
                .unwrap_or(false);
            if !valid {
                if let Some(first) = self.profiles.iter().find(|p| p.sim_id == sim_id) {
                    self.active_profile_by_sim
                        .insert(sim_id.to_string(), first.profile_id.clone());
                }
            }
        }
    }

    pub fn ensure_all_sims(&mut self) {
        for sim_id in ["iracing", "lmu", "r3e", "ace", "acr", "ams2"] {
            if !self.profiles.iter().any(|p| p.sim_id == sim_id) {
                self.profiles.push(GameProfileConfig::default_for(sim_id));
            }
        }
    }

    /// Returns the currently active profile for `sim_id`.
    pub fn get(&self, sim_id: &str) -> Option<&GameProfileConfig> {
        if let Some(active_id) = self.active_profile_by_sim.get(sim_id) {
            if let Some(p) = self.profiles.iter().find(|p| p.profile_id == *active_id) {
                return Some(p);
            }
        }
        self.profiles.iter().find(|p| p.sim_id == sim_id)
    }

    /// Returns mutable reference to the currently active profile for `sim_id`.
    pub fn get_mut(&mut self, sim_id: &str) -> Option<&mut GameProfileConfig> {
        self.normalize();
        let active_id = self.active_profile_by_sim.get(sim_id).cloned();
        if let Some(aid) = active_id {
            if let Some(pos) = self.profiles.iter().position(|p| p.profile_id == aid) {
                return self.profiles.get_mut(pos);
            }
        }
        self.profiles.iter_mut().find(|p| p.sim_id == sim_id)
    }

    pub fn get_by_id(&self, profile_id: &str) -> Option<&GameProfileConfig> {
        self.profiles.iter().find(|p| p.profile_id == profile_id)
    }

    pub fn get_by_id_mut(&mut self, profile_id: &str) -> Option<&mut GameProfileConfig> {
        self.profiles.iter_mut().find(|p| p.profile_id == profile_id)
    }

    pub fn is_active_profile(&self, profile_id: &str) -> bool {
        self.get_by_id(profile_id)
            .and_then(|p| self.active_profile_by_sim.get(&p.sim_id))
            .map(|id| id == profile_id)
            .unwrap_or(false)
    }

    pub fn set_active_profile(&mut self, sim_id: &str, profile_id: &str) {
        if self
            .profiles
            .iter()
            .any(|p| p.profile_id == profile_id && p.sim_id == sim_id)
        {
            self.active_profile_by_sim
                .insert(sim_id.to_string(), profile_id.to_string());
        }
    }

    pub fn add_profile(
        &mut self,
        sim_id: &str,
        name: &str,
        display_mode: DisplayOutputMode,
    ) -> String {
        let ts = chrono::Local::now().timestamp_millis();
        let id = format!("{sim_id}-{ts}-{}", self.profiles.len() + 1);
        let prof = GameProfileConfig::new_profile(sim_id, &id, name, display_mode);
        self.profiles.push(prof);
        id
    }

    pub fn duplicate_profile(&mut self, profile_id: &str) -> Option<String> {
        let mut cloned = self.get_by_id(profile_id)?.clone();
        let ts = chrono::Local::now().timestamp_millis();
        let new_id = format!("{}-{ts}-{}", cloned.sim_id, self.profiles.len() + 1);
        cloned.profile_id = new_id.clone();
        cloned.profile_name = format!("{} (Copy)", cloned.profile_name);
        self.profiles.push(cloned);
        Some(new_id)
    }

    pub fn delete_profile(&mut self, profile_id: &str) -> Result<String, String> {
        let Some(prof) = self.get_by_id(profile_id).cloned() else {
            return Err("Profile not found".into());
        };
        let same_sim_count = self
            .profiles
            .iter()
            .filter(|p| p.sim_id == prof.sim_id)
            .count();
        if same_sim_count <= 1 {
            return Err(format!(
                "Cannot delete the last remaining profile for {}",
                sim_display_name(&prof.sim_id)
            ));
        }
        self.profiles.retain(|p| p.profile_id != profile_id);
        self.normalize();
        Ok(format!("Deleted profile '{}'", prof.profile_name))
    }

    /// Switches the active profile for `sim_id` to a matching Flat/VR profile if one exists,
    /// otherwise toggles `display_mode` on the active profile.
    pub fn toggle_vr_for_sim(&mut self, sim_id: &str) -> (DisplayOutputMode, String) {
        self.normalize();
        let cur_mode = self
            .get(sim_id)
            .map(|p| p.display_mode)
            .unwrap_or(DisplayOutputMode::FlatScreen);
        let want_mode = match cur_mode {
            DisplayOutputMode::FlatScreen => DisplayOutputMode::Vr,
            DisplayOutputMode::Vr => DisplayOutputMode::FlatScreen,
        };
        if let Some(matching) = self
            .profiles
            .iter()
            .find(|p| p.sim_id == sim_id && p.display_mode == want_mode)
            .cloned()
        {
            self.set_active_profile(sim_id, &matching.profile_id);
            return (want_mode, matching.profile_name);
        }
        if let Some(active) = self.get_mut(sim_id) {
            active.display_mode = want_mode;
            return (want_mode, active.profile_name.clone());
        }
        (want_mode, sim_display_name(sim_id).into())
    }
}

/// Discovers the native iRacing Launcher (`iRacingUI.exe`) directly on disk across standalone
/// installs, Registry, and all Steam library folders — NEVER falls back to Steam URI!
pub fn detect_iracing_ui_exe() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\Program Files (x86)\iRacing\ui\iRacingUI.exe"),
        PathBuf::from(r"C:\Program Files (x86)\iRacing\iRacingUI.exe"),
        PathBuf::from(r"C:\Program Files\iRacing\ui\iRacingUI.exe"),
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\iRacing\ui\iRacingUI.exe"),
        PathBuf::from(r"C:\Program Files\Steam\steamapps\common\iRacing\ui\iRacingUI.exe"),
    ];

    for vdf in [
        r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf",
        r"C:\Program Files\Steam\steamapps\libraryfolders.vdf",
    ] {
        if let Ok(text) = std::fs::read_to_string(vdf) {
            for line in text.lines() {
                let t = line.trim();
                if t.starts_with("\"path\"") {
                    let parts: Vec<&str> = t.split('"').collect();
                    if parts.len() >= 4 {
                        let lib = parts[3].replace("\\\\", "\\");
                        candidates.push(
                            PathBuf::from(&lib)
                                .join("steamapps")
                                .join("common")
                                .join("iRacing")
                                .join("ui")
                                .join("iRacingUI.exe"),
                        );
                    }
                }
            }
        }
    }

    #[cfg(windows)]
    {
        use windows::Win32::System::Registry::{
            HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW, RegOpenKeyExW,
        };
        use windows::core::PCWSTR;
        let sub: Vec<u16> = "SOFTWARE\\WOW6432Node\\iRacing.com\\iRacing\0"
            .encode_utf16()
            .collect();
        let val: Vec<u16> = "InstallPath\0".encode_utf16().collect();
        unsafe {
            let mut hkey = Default::default();
            if RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(sub.as_ptr()),
                Some(0),
                KEY_READ,
                &mut hkey,
            )
            .is_ok()
            {
                let mut buf = [0u16; 512];
                let mut cb = (buf.len() * 2) as u32;
                if RegGetValueW(
                    hkey,
                    PCWSTR::null(),
                    PCWSTR(val.as_ptr()),
                    RRF_RT_REG_SZ,
                    None,
                    Some(buf.as_mut_ptr() as *mut _),
                    Some(&mut cb),
                )
                .is_ok()
                {
                    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                    let dir = String::from_utf16_lossy(&buf[..end]);
                    if !dir.is_empty() {
                        candidates.push(PathBuf::from(&dir).join("ui").join("iRacingUI.exe"));
                        candidates.push(PathBuf::from(&dir).join("iRacingUI.exe"));
                    }
                }
                let _ = RegCloseKey(hkey);
            }
        }
    }

    candidates.into_iter().find(|p| p.exists())
}

/// Scans `Documents\iRacing\aiseasons\*.json` for saved iRacing AI Race / Season presets.
pub fn scan_iracing_ai_presets() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(profile) = std::env::var("USERPROFILE") else {
        return out;
    };
    let dir = PathBuf::from(profile)
        .join("Documents")
        .join("iRacing")
        .join("aiseasons");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.extension()
            .and_then(|s| s.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("json"))
            .unwrap_or(false)
        {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                if !stem.trim().is_empty() {
                    out.push(stem.trim().to_string());
                }
            }
        }
    }
    out.sort();
    out
}

/// Live status of an active Quick AI Race launch sequence (shown inside Game Launcher Overlay).
#[derive(Clone, Debug, Default)]
pub struct QuickRaceStatus {
    pub running: bool,
    pub message: String,
}

/// Live state of continuous one-go Quick Race click sequence recording.
#[derive(Clone, Debug, Default)]
pub struct QuickRaceRecordState {
    pub recording: bool,
    pub sim_id: String,
    pub profile_id: String,
    pub last_registered: Option<String>,
    pub recorded_count: usize,
}

/// Starts continuous one-go recording of left-clicks inside the `iRacingUI` window.
/// Uses native Rust Windows UI Automation (`IUIAutomation::ElementFromPoint`, <2ms!) right at the
/// instant of each click — before Electron navigates away — so EVERY click captures its true
/// accessible button/tab/menu **Label**, **ControlType**, and **AutomationId**!
pub fn start_continuous_click_recording(
    sim_id: String,
    profile_id: Option<String>,
    clear_existing: bool,
    settings: Arc<RwLock<crate::state::PersistedSettings>>,
    record_state: Arc<RwLock<QuickRaceRecordState>>,
    stop_flag: Arc<AtomicBool>,
    toast_snap: Arc<RwLock<crate::state::SharedSnapshot>>,
) {
    stop_flag.store(false, Ordering::Relaxed);
    let resolved_pid = {
        let mut s = settings.write();
        s.game_profiles.normalize();
        let pid = profile_id.unwrap_or_else(|| {
            s.game_profiles
                .get(&sim_id)
                .map(|p| p.profile_id.clone())
                .unwrap_or_default()
        });
        if clear_existing {
            if let Some(p) = s.game_profiles.get_by_id_mut(&pid) {
                p.custom_click_steps.clear();
            }
            s.save();
        }
        pid
    };
    let start_count = settings
        .read()
        .game_profiles
        .get_by_id(&resolved_pid)
        .map(|p| p.custom_click_steps.len())
        .unwrap_or(0);
    {
        let mut rs = record_state.write();
        rs.recording = true;
        rs.sim_id = sim_id.clone();
        rs.profile_id = resolved_pid.clone();
        rs.recorded_count = start_count;
        rs.last_registered =
            Some("Listening… Click buttons inside iRacing UI (Esc to stop)".into());
    }

    std::thread::spawn(move || {
        run_continuous_recorder_worker(
            &resolved_pid,
            &settings,
            &record_state,
            &stop_flag,
            &toast_snap,
        );
        let final_cnt = settings
            .read()
            .game_profiles
            .get_by_id(&resolved_pid)
            .map(|p| p.custom_click_steps.len())
            .unwrap_or(0);
        {
            let mut rs = record_state.write();
            rs.recording = false;
            rs.recorded_count = final_cnt;
            if final_cnt > 0 {
                rs.last_registered = Some(format!("Saved {final_cnt} labeled Quick Race step(s) ✓"));
            }
        }
        toast_snap.write().last_toast = Some(format!(
            "Quick Race recording finished ({final_cnt} step(s) saved)"
        ));
    });
}

#[cfg(windows)]
fn run_continuous_recorder_worker(
    profile_id: &str,
    settings: &Arc<RwLock<crate::state::PersistedSettings>>,
    record_state: &Arc<RwLock<QuickRaceRecordState>>,
    stop_flag: &Arc<AtomicBool>,
    toast_snap: &Arc<RwLock<crate::state::SharedSnapshot>>,
) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowThreadProcessId, WindowFromPoint,
    };

    let com_ok = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok()
    };

    let my_pid = unsafe { GetCurrentProcessId() };
    let mut prev_lbtn = unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 };
    let mut last_click_at: Option<Instant> = None;
    let started_at = Instant::now();

    // Small 250ms grace so the initial click on "● Record" never registers
    std::thread::sleep(std::time::Duration::from_millis(250));

    while !stop_flag.load(Ordering::Relaxed) && started_at.elapsed().as_secs() < 120 {
        let esc_down = unsafe { (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000) != 0 };
        if esc_down {
            break;
        }

        let lbtn_down = unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 };
        let rising = lbtn_down && !prev_lbtn;
        prev_lbtn = lbtn_down;

        if rising {
            let mut pt = POINT::default();
            let got_pt = unsafe { GetCursorPos(&mut pt).is_ok() };
            if got_pt {
                let under_hwnd = unsafe { WindowFromPoint(pt) };
                let mut hit_pid = 0u32;
                if !under_hwnd.0.is_null() {
                    unsafe {
                        GetWindowThreadProcessId(under_hwnd, Some(&mut hit_pid));
                    }
                }
                if hit_pid != my_pid {
                    if let Some((left, top, w, h, _)) = find_iracing_ui_window_rect() {
                        if pt.x >= left && pt.x <= left + w && pt.y >= top && pt.y <= top + h {
                            let rx = ((pt.x - left) as f32 / w.max(1) as f32).clamp(0.0, 1.0);
                            let ry = ((pt.y - top) as f32 / h.max(1) as f32).clamp(0.0, 1.0);

                            // Synchronous <2ms native COM UIA lookup at the EXACT moment of click!
                            let uia_info = inspect_uia_element_at_point_com(pt.x, pt.y);

                            let now = Instant::now();
                            let measured_ms = last_click_at.map(|prev| {
                                (now.duration_since(prev).as_millis() as u64).clamp(450, 4500)
                            });
                            last_click_at = Some(now);

                            let (step_num, step_label, step_ct) = {
                                let mut s = settings.write();
                                if let Some(p) = s.game_profiles.get_by_id_mut(profile_id) {
                                    if let (Some(prev_step), Some(ms)) =
                                        (p.custom_click_steps.last_mut(), measured_ms)
                                    {
                                        prev_step.delay_ms = ms;
                                    }
                                    let idx = p.custom_click_steps.len() + 1;
                                    let (lbl, ct, aid) = match uia_info {
                                        Some((n, ct, aid)) => (truncate_step_label(&n), ct, aid),
                                        None => (format!("Click #{idx}"), String::new(), String::new()),
                                    };
                                    p.custom_click_steps.push(QuickRaceClickStep {
                                        label: lbl.clone(),
                                        control_type: ct.clone(),
                                        automation_id: aid,
                                        rel_x: rx,
                                        rel_y: ry,
                                        delay_ms: 900,
                                    });
                                    s.save();
                                    (idx, lbl, ct)
                                } else {
                                    (0, String::new(), String::new())
                                }
                            };

                            if step_num > 0 {
                                let reg_msg = if step_ct.is_empty() {
                                    format!(
                                        "✓ #{step_num}: \"{step_label}\" ({:.0}%, {:.0}%)",
                                        rx * 100.0,
                                        ry * 100.0
                                    )
                                } else {
                                    format!(
                                        "✓ #{step_num} [{step_ct}]: \"{step_label}\" ({:.0}%, {:.0}%)",
                                        rx * 100.0,
                                        ry * 100.0
                                    )
                                };
                                {
                                    let mut rs = record_state.write();
                                    rs.recorded_count = step_num;
                                    rs.last_registered = Some(reg_msg.clone());
                                }
                                toast_snap.write().last_toast = Some(reg_msg);
                            }
                        }
                    }
                }
            }
        }

        std::thread::sleep(std::time::Duration::from_millis(16));
    }

    if com_ok {
        unsafe {
            CoUninitialize();
        }
    }
}

#[cfg(not(windows))]
fn run_continuous_recorder_worker(
    _profile_id: &str,
    _settings: &Arc<RwLock<crate::state::PersistedSettings>>,
    _record_state: &Arc<RwLock<QuickRaceRecordState>>,
    _stop_flag: &Arc<AtomicBool>,
    _toast_snap: &Arc<RwLock<crate::state::SharedSnapshot>>,
) {
}

fn truncate_step_label(raw: &str) -> String {
    let cleaned: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.chars().count() > 28 {
        let mut s: String = cleaned.chars().take(27).collect();
        s.push('…');
        s
    } else {
        cleaned
    }
}

#[cfg(windows)]
fn uia_control_type_label(ct: windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID) -> &'static str {
    use windows::Win32::UI::Accessibility::*;
    match ct {
        UIA_ButtonControlTypeId => "Button",
        UIA_TabItemControlTypeId => "Tab",
        UIA_MenuItemControlTypeId => "Menu",
        UIA_ListItemControlTypeId => "ListItem",
        UIA_HyperlinkControlTypeId => "Link",
        UIA_CheckBoxControlTypeId => "CheckBox",
        UIA_RadioButtonControlTypeId => "Radio",
        UIA_ComboBoxControlTypeId => "Dropdown",
        UIA_EditControlTypeId => "Input",
        UIA_TextControlTypeId => "Text",
        UIA_ImageControlTypeId => "Icon",
        UIA_GroupControlTypeId => "Group",
        UIA_DataItemControlTypeId => "Row",
        UIA_TreeItemControlTypeId => "TreeItem",
        _ => "Control",
    }
}

#[cfg(windows)]
fn is_interactive_control_type(ct: windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID) -> bool {
    use windows::Win32::UI::Accessibility::*;
    matches!(
        ct,
        UIA_ButtonControlTypeId
            | UIA_TabItemControlTypeId
            | UIA_MenuItemControlTypeId
            | UIA_ListItemControlTypeId
            | UIA_HyperlinkControlTypeId
            | UIA_CheckBoxControlTypeId
            | UIA_RadioButtonControlTypeId
            | UIA_ComboBoxControlTypeId
            | UIA_DataItemControlTypeId
            | UIA_TreeItemControlTypeId
    )
}

#[cfg(windows)]
fn is_ignored_window_label(s: &str) -> bool {
    let t = s.trim();
    t.is_empty()
        || t.eq_ignore_ascii_case("iracing ui")
        || t.eq_ignore_ascii_case("iracing")
        || t.eq_ignore_ascii_case("chrome legacy window")
}

/// Fast native COM UIA lookup (<2ms) at `(x, y)` that walks up to the nearest interactive
/// ancestor (Button/Tab/ListItem/Link/MenuItem) AND inspects direct child text nodes if needed.
#[cfg(windows)]
fn inspect_uia_element_at_point_com(x: i32, y: i32) -> Option<(String, String, String)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationElement};

    unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let start = uia.ElementFromPoint(POINT { x, y }).ok()?;
        let walker = uia.ControlViewWalker().ok()?;

        let mut best_any: Option<(String, String, String)> = None;
        let mut cur: Option<IUIAutomationElement> = Some(start);

        for _ in 0..7 {
            let Some(el) = cur else { break };
            let ct = el.CurrentControlType().unwrap_or_default();
            let ct_lbl = uia_control_type_label(ct).to_string();
            let raw_name = el
                .CurrentName()
                .ok()
                .map(|b| b.to_string())
                .unwrap_or_default();
            let aid = el
                .CurrentAutomationId()
                .ok()
                .map(|b| b.to_string())
                .unwrap_or_default();

            let mut name = if !is_ignored_window_label(&raw_name) {
                raw_name.trim().to_string()
            } else {
                String::new()
            };

            // If an interactive button wraps child Text/Image nodes with empty parent Name, gather first child text!
            if name.is_empty() && is_interactive_control_type(ct) {
                if let Ok(mut child) = walker.GetFirstChildElement(&el) {
                    for _ in 0..6 {
                        if let Ok(cn) = child.CurrentName() {
                            let s = cn.to_string();
                            if !is_ignored_window_label(&s) {
                                name = s.trim().to_string();
                                break;
                            }
                        }
                        match walker.GetNextSiblingElement(&child) {
                            Ok(next) => child = next,
                            Err(_) => break,
                        }
                    }
                }
            }

            if !name.is_empty() {
                if is_interactive_control_type(ct) {
                    return Some((name, ct_lbl, aid));
                }
                if best_any.is_none() {
                    best_any = Some((name, ct_lbl, aid));
                }
            } else if !aid.is_empty() && is_interactive_control_type(ct) && best_any.is_none() {
                best_any = Some((aid.clone(), ct_lbl, aid));
            }

            cur = walker.GetParentElement(&el).ok();
        }
        best_any
    }
}

/// Scans all live visible clickable controls inside the running `iRacingUI.exe` window via native
/// Windows UI Automation so the user can inspect labels & add deterministic steps in 1 click!
#[cfg(windows)]
pub fn scan_iracing_ui_controls() -> Result<Vec<ScannedUiControl>, String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
        CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};

    let Some((win_l, win_t, win_w, win_h, hwnd_raw)) = find_iracing_ui_window_rect() else {
        return Err("iRacing UI window not found — open iRacing UI first".into());
    };

    unsafe {
        let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let res = (|| -> Result<Vec<ScannedUiControl>, String> {
            let uia: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("UI Automation init failed: {e}"))?;
            let root = uia
                .ElementFromHandle(HWND(hwnd_raw as *mut _))
                .map_err(|e| format!("Cannot inspect iRacing UI window: {e}"))?;
            let cond = uia
                .CreateTrueCondition()
                .map_err(|e| format!("UIA condition error: {e}"))?;
            let all = root
                .FindAll(TreeScope_Descendants, &cond)
                .map_err(|e| format!("UIA scan error: {e}"))?;

            let count = all.Length().unwrap_or(0).min(1200);
            let mut seen = HashSet::new();
            let mut out = Vec::new();
            for i in 0..count {
                let Ok(el) = all.GetElement(i) else { continue };
                let ct = el.CurrentControlType().unwrap_or_default();
                if !is_interactive_control_type(ct) {
                    continue;
                }
                let raw_name = el
                    .CurrentName()
                    .ok()
                    .map(|b| b.to_string())
                    .unwrap_or_default();
                if is_ignored_window_label(&raw_name) {
                    continue;
                }
                let Ok(rect) = el.CurrentBoundingRectangle() else {
                    continue;
                };
                let bw = rect.right - rect.left;
                let bh = rect.bottom - rect.top;
                if bw < 6 || bh < 6 {
                    continue;
                }
                let cx = rect.left + bw / 2;
                let cy = rect.top + bh / 2;
                if cx < win_l || cx > win_l + win_w || cy < win_t || cy > win_t + win_h {
                    continue;
                }
                let label = truncate_step_label(&raw_name);
                let ct_lbl = uia_control_type_label(ct).to_string();
                let aid = el
                    .CurrentAutomationId()
                    .ok()
                    .map(|b| b.to_string())
                    .unwrap_or_default();
                let key = format!("{}:{}:{}", ct_lbl, label.to_lowercase(), aid);
                if seen.insert(key) {
                    let rx = ((cx - win_l) as f32 / win_w.max(1) as f32).clamp(0.0, 1.0);
                    let ry = ((cy - win_t) as f32 / win_h.max(1) as f32).clamp(0.0, 1.0);
                    out.push(ScannedUiControl {
                        label,
                        control_type: ct_lbl,
                        automation_id: aid,
                        rel_x: rx,
                        rel_y: ry,
                    });
                    if out.len() >= 60 {
                        break;
                    }
                }
            }
            Ok(out)
        })();
        if com_ok {
            CoUninitialize();
        }
        res
    }
}

#[cfg(not(windows))]
pub fn scan_iracing_ui_controls() -> Result<Vec<ScannedUiControl>, String> {
    Err("Windows only".into())
}

/// Finds a live UI element inside `hwnd_raw` by AutomationId or Label (+ optional ControlType)
/// and returns its live screen center `(x, y)` for resilient label-based clicking!
#[cfg(windows)]
fn find_uia_control_center(
    hwnd_raw: isize,
    want_label: &str,
    want_ct: &str,
    want_aid: &str,
) -> Option<(i32, i32)> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};

    let want_lbl_lc = want_label.trim().trim_end_matches('…').to_lowercase();
    let is_generic = want_lbl_lc.is_empty()
        || want_lbl_lc.starts_with("step #")
        || want_lbl_lc.starts_with("click #");
    if is_generic && want_aid.trim().is_empty() {
        return None;
    }

    unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = uia.ElementFromHandle(HWND(hwnd_raw as *mut _)).ok()?;
        let cond = uia.CreateTrueCondition().ok()?;
        let all = root.FindAll(TreeScope_Descendants, &cond).ok()?;
        let count = all.Length().unwrap_or(0).min(1500);

        let mut best_partial: Option<(i32, i32)> = None;
        for i in 0..count {
            let Ok(el) = all.GetElement(i) else { continue };
            let ct = el.CurrentControlType().unwrap_or_default();
            let ct_lbl = uia_control_type_label(ct);
            let aid = el
                .CurrentAutomationId()
                .ok()
                .map(|b| b.to_string())
                .unwrap_or_default();
            let name = el
                .CurrentName()
                .ok()
                .map(|b| b.to_string())
                .unwrap_or_default();
            let name_lc = name.trim().to_lowercase();

            let exact_aid = !want_aid.is_empty() && aid == want_aid;
            let exact_name = !is_generic && !name_lc.is_empty() && name_lc == want_lbl_lc;
            let prefix_name =
                !is_generic && !name_lc.is_empty() && (name_lc.starts_with(&want_lbl_lc) || name_lc.contains(&want_lbl_lc));

            if !(exact_aid || exact_name || prefix_name) {
                continue;
            }
            let Ok(rect) = el.CurrentBoundingRectangle() else {
                continue;
            };
            let bw = rect.right - rect.left;
            let bh = rect.bottom - rect.top;
            if bw < 4 || bh < 4 {
                continue;
            }
            let center = (rect.left + bw / 2, rect.top + bh / 2);

            let ct_matches = want_ct.is_empty() || ct_lbl.eq_ignore_ascii_case(want_ct);
            if (exact_aid || exact_name) && ct_matches && is_interactive_control_type(ct) {
                return Some(center);
            }
            if best_partial.is_none() && (exact_name || exact_aid || is_interactive_control_type(ct)) {
                best_partial = Some(center);
            }
        }
        best_partial
    }
}

/// Executes an iRacing Quick AI Race inside the running `iRacingUI.exe` window on a background
/// worker thread (NEVER blocking GPUI, NEVER un-maximizing `iRacingUI.exe`!).
/// - For recorded `custom_click_steps`: matches each step FIRST by its live UIA **label / automation_id**
///   and falls back cleanly to `(rel_x, rel_y)` only if not exposed in UIA.
/// - Otherwise runs native Rust UI Automation on `iRacingUI.exe` to navigate to **AI Racing / Single Race**
///   and launch the selected preset.
pub fn trigger_iracing_quick_ai_race(
    profile: GameProfileConfig,
    status_slot: Arc<RwLock<QuickRaceStatus>>,
    cancel_flag: Arc<AtomicBool>,
) {
    cancel_flag.store(false, Ordering::Relaxed);
    {
        let mut st = status_slot.write();
        st.running = true;
        st.message = format!(
            "Starting Quick AI Race ({})…",
            if profile.ai_preset_name.is_empty() {
                "Single Race"
            } else {
                &profile.ai_preset_name
            }
        );
    }

    std::thread::spawn(move || {
        let result = run_iracing_quick_race_worker(&profile, &status_slot, &cancel_flag);
        let mut st = status_slot.write();
        st.running = false;
        st.message = match result {
            Ok(msg) => msg,
            Err(err) => err,
        };
    });
}

#[cfg(windows)]
fn run_iracing_quick_race_worker(
    profile: &GameProfileConfig,
    status_slot: &Arc<RwLock<QuickRaceStatus>>,
    cancel_flag: &Arc<AtomicBool>,
) -> Result<String, String> {
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };

    let com_ok = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok()
    };

    let res = (|| -> Result<String, String> {
        let Some((_, _, _, _, hwnd)) = find_iracing_ui_window_rect() else {
            return Err("iRacing Launcher window not found — open iRacing UI first".into());
        };
        // Focus iRacing UI WITHOUT ever un-maximizing it!
        bring_hwnd_to_front(hwnd);
        std::thread::sleep(std::time::Duration::from_millis(240));

        // 1. Custom Recorded Sequence (UIA label-first match + relative coordinate fallback!)
        if !profile.custom_click_steps.is_empty() {
            let total = profile.custom_click_steps.len();
            for (idx, step) in profile.custom_click_steps.iter().enumerate() {
                if cancel_flag.load(Ordering::Relaxed) {
                    return Ok("Quick AI Race cancelled".into());
                }
                // Re-query current window rect in case iRacing resized or shifted
                let (left, top, width, height, cur_hwnd) =
                    find_iracing_ui_window_rect().unwrap_or((0, 0, 1920, 1080, hwnd));

                // Try matching the recorded control by its real UIA label/AutomationId first (with quick retry while Electron renders)
                let mut matched_pt = None;
                let has_real_label = !step.label.trim().is_empty()
                    && !step.label.to_lowercase().starts_with("step #")
                    && !step.label.to_lowercase().starts_with("click #");
                if has_real_label || !step.automation_id.is_empty() {
                    for _ in 0..3 {
                        if let Some(pt) = find_uia_control_center(
                            cur_hwnd,
                            &step.label,
                            &step.control_type,
                            &step.automation_id,
                        ) {
                            matched_pt = Some(pt);
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(160));
                    }
                }

                if let Some((cx, cy)) = matched_pt {
                    status_slot.write().message = format!(
                        "Step {}/{total}: \"{}\" (UIA matched ✓)",
                        idx + 1,
                        step.label
                    );
                    click_screen_point(cx, cy);
                } else {
                    status_slot.write().message = format!(
                        "Step {}/{total}: \"{}\" ({:.0}%, {:.0}%)",
                        idx + 1,
                        step.label,
                        step.rel_x * 100.0,
                        step.rel_y * 100.0
                    );
                    let x = left + ((width as f32) * step.rel_x.clamp(0.0, 1.0)).round() as i32;
                    let y = top + ((height as f32) * step.rel_y.clamp(0.0, 1.0)).round() as i32;
                    click_screen_point(x, y);
                }

                let wait = step.delay_ms.clamp(250, 6000);
                std::thread::sleep(std::time::Duration::from_millis(wait));
            }
            return Ok("Quick AI Race sequence completed ✓".into());
        }

        // 2. Auto UI Automation (native Rust COM — zero PowerShell overhead!)
        status_slot.write().message = "Step 1/3: Finding AI Racing in iRacing UI…".into();
        for candidate in ["AI Single Race", "AI Racing", "AI Single Player", "Single Race"] {
            if let Some((cx, cy)) = find_uia_control_center(hwnd, candidate, "", "") {
                click_screen_point(cx, cy);
                std::thread::sleep(std::time::Duration::from_millis(900));
                break;
            }
        }

        if cancel_flag.load(Ordering::Relaxed) {
            return Ok("Quick AI Race cancelled".into());
        }

        status_slot.write().message = "Step 2/3: Selecting AI preset…".into();
        if !profile.ai_preset_name.trim().is_empty() {
            if let Some((cx, cy)) =
                find_uia_control_center(hwnd, profile.ai_preset_name.trim(), "", "")
            {
                click_screen_point(cx, cy);
                std::thread::sleep(std::time::Duration::from_millis(850));
            }
        }

        if cancel_flag.load(Ordering::Relaxed) {
            return Ok("Quick AI Race cancelled".into());
        }

        status_slot.write().message = "Step 3/3: Clicking Launch / Race…".into();
        let mut clicked = false;
        for _ in 0..3 {
            let mut hit = false;
            for label in ["Launch Session", "Start Race", "Go Racing", "Race Now", "Continue", "Race"]
            {
                if let Some((cx, cy)) = find_uia_control_center(hwnd, label, "Button", "") {
                    click_screen_point(cx, cy);
                    clicked = true;
                    hit = true;
                    std::thread::sleep(std::time::Duration::from_millis(850));
                    break;
                }
            }
            if !hit {
                break;
            }
        }

        if clicked {
            Ok("Quick AI Race triggered in iRacing UI ✓".into())
        } else {
            Ok("Tip: Use 'Scan iRacing UI Controls' or '● Record' in Game Profiles to capture exact buttons".into())
        }
    })();

    if com_ok {
        unsafe {
            CoUninitialize();
        }
    }
    res
}

#[cfg(not(windows))]
fn run_iracing_quick_race_worker(
    _profile: &GameProfileConfig,
    _status_slot: &Arc<RwLock<QuickRaceStatus>>,
    _cancel_flag: &Arc<AtomicBool>,
) -> Result<String, String> {
    Err("Quick AI Race is Windows-only".into())
}

#[cfg(windows)]
pub fn find_iracing_ui_window_rect() -> Option<(i32, i32, i32, i32, isize)> {
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowRect, GetWindowTextW, IsWindowVisible,
    };
    use windows::core::BOOL;

    struct Ctx {
        found: Option<(i32, i32, i32, i32, isize)>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len <= 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
            if title.contains("iracing ui") || title == "iracing" {
                let mut r = RECT::default();
                if GetWindowRect(hwnd, &mut r).is_ok() {
                    let w = r.right - r.left;
                    let h = r.bottom - r.top;
                    if w > 600 && h > 400 {
                        ctx.found = Some((r.left, r.top, w, h, hwnd.0 as isize));
                        return BOOL(0);
                    }
                }
            }
        }
        BOOL(1)
    }

    let mut ctx = Ctx { found: None };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.found
}

/// Brings `hwnd_raw` to foreground WITHOUT ever un-maximizing an already-maximized window!
#[cfg(windows)]
fn bring_hwnd_to_front(hwnd_raw: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, IsZoomed, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else if !IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

#[cfg(windows)]
fn click_screen_point(x: i32, y: i32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
        SendInput,
    };
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;
    unsafe {
        let _ = SetCursorPos(x, y);
        std::thread::sleep(std::time::Duration::from_millis(60));
        let down = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: MOUSEEVENTF_LEFTDOWN,
                    ..Default::default()
                },
            },
        };
        let up = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: MOUSEEVENTF_LEFTUP,
                    ..Default::default()
                },
            },
        };
        let _ = SendInput(&[down], std::mem::size_of::<INPUT>() as i32);
        std::thread::sleep(std::time::Duration::from_millis(45));
        let _ = SendInput(&[up], std::mem::size_of::<INPUT>() as i32);
    }
}

// ===================== QUICK RACE BINDING WATCHER (LEARN + GLOBAL TRIGGER) =====================

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickRaceBindEvent {
    None,
    BoundHid { profile_id: String, binding: ButtonBinding },
    BoundKey { profile_id: String, vk: u32 },
    LearnTimedOut,
    LearnCancelled,
    TriggerQuickRace { sim_id: String, source_label: String },
}

/// Non-blocking 30Hz watcher handling:
/// 1. Interactive "Bind Quick Race Wheel/Rig Button" & "Bind Key" capture for any Game Profile
/// 2. Live rising-edge trigger whenever the active launcher's Quick Race button/key is pressed!
pub struct QuickRaceBindingWatcher {
    learning_hid_pid: Option<String>,
    learning_key_pid: Option<String>,
    learn_started: Option<Instant>,
    baseline_hid: HashSet<(u16, u16, u32)>,
    baseline_vks: HashSet<u32>,
    prev_hid_down: bool,
    prev_vk_down: bool,
    last_trigger: Option<Instant>,
}

impl QuickRaceBindingWatcher {
    pub fn new() -> Self {
        Self {
            learning_hid_pid: None,
            learning_key_pid: None,
            learn_started: None,
            baseline_hid: HashSet::new(),
            baseline_vks: HashSet::new(),
            prev_hid_down: false,
            prev_vk_down: false,
            last_trigger: None,
        }
    }

    pub fn is_learning_hid(&self, profile_id: &str) -> bool {
        self.learning_hid_pid.as_deref() == Some(profile_id)
    }

    pub fn is_learning_key(&self, profile_id: &str) -> bool {
        self.learning_key_pid.as_deref() == Some(profile_id)
    }

    pub fn start_learn_hid(&mut self, profile_id: &str, hw: &HardwareTelemetrySnapshot) {
        self.learning_hid_pid = Some(profile_id.to_string());
        self.learning_key_pid = None;
        self.learn_started = Some(Instant::now());
        self.baseline_hid = collect_hid_buttons(hw)
            .into_iter()
            .map(|(v, p, _, b)| (v, p, b))
            .collect();
    }

    pub fn start_learn_key(&mut self, profile_id: &str) {
        self.learning_key_pid = Some(profile_id.to_string());
        self.learning_hid_pid = None;
        self.learn_started = Some(Instant::now());
        self.baseline_vks = scan_pressed_vks().into_iter().collect();
    }

    pub fn cancel_learn(&mut self) {
        self.learning_hid_pid = None;
        self.learning_key_pid = None;
        self.learn_started = None;
    }

    pub fn poll(
        &mut self,
        hw: &HardwareTelemetrySnapshot,
        profiles: &GameProfilesConfig,
        active_launcher_sim: Option<&str>,
    ) -> QuickRaceBindEvent {
        // 1. Learn HID Button mode
        if let Some(profile_id) = self.learning_hid_pid.clone() {
            if self
                .learn_started
                .map(|t| t.elapsed().as_secs() >= 12)
                .unwrap_or(false)
            {
                self.cancel_learn();
                return QuickRaceBindEvent::LearnTimedOut;
            }
            if is_vk_down(0x1B) {
                self.cancel_learn();
                return QuickRaceBindEvent::LearnCancelled;
            }
            let cur = collect_hid_buttons(hw);
            let cur_set: HashSet<(u16, u16, u32)> =
                cur.iter().map(|(v, p, _, b)| (*v, *p, *b)).collect();
            self.baseline_hid.retain(|k| cur_set.contains(k));
            for (vid, pid, name, btn) in cur {
                if !self.baseline_hid.contains(&(vid, pid, btn)) {
                    self.cancel_learn();
                    self.prev_hid_down = true;
                    self.last_trigger = Some(Instant::now());
                    return QuickRaceBindEvent::BoundHid {
                        profile_id,
                        binding: ButtonBinding {
                            device_vid: vid,
                            device_pid: pid,
                            device_name: name,
                            button_id: btn,
                        },
                    };
                }
            }
            return QuickRaceBindEvent::None;
        }

        // 2. Learn Keyboard Key mode
        if let Some(profile_id) = self.learning_key_pid.clone() {
            if self
                .learn_started
                .map(|t| t.elapsed().as_secs() >= 12)
                .unwrap_or(false)
            {
                self.cancel_learn();
                return QuickRaceBindEvent::LearnTimedOut;
            }
            let pressed = scan_pressed_vks();
            let cur_set: HashSet<u32> = pressed.iter().copied().collect();
            self.baseline_vks.retain(|k| cur_set.contains(k));
            for vk in pressed {
                if !self.baseline_vks.contains(&vk) {
                    self.cancel_learn();
                    if vk == 0x1B {
                        return QuickRaceBindEvent::LearnCancelled;
                    }
                    self.prev_vk_down = true;
                    self.last_trigger = Some(Instant::now());
                    return QuickRaceBindEvent::BoundKey { profile_id, vk };
                }
            }
            return QuickRaceBindEvent::None;
        }

        // 3. Active Launcher Quick-Race Trigger (ONLY active when that game's launcher is open!)
        let Some(sim_id) = active_launcher_sim else {
            self.prev_hid_down = false;
            self.prev_vk_down = false;
            return QuickRaceBindEvent::None;
        };
        let Some(prof) = profiles.get(sim_id) else {
            return QuickRaceBindEvent::None;
        };

        let hid_down = prof
            .quick_race_hid
            .as_ref()
            .map(|b| is_hid_down(hw, b))
            .unwrap_or(false);
        let vk_down = prof.quick_race_vk.map(is_vk_down).unwrap_or(false);

        let hid_rising = hid_down && !self.prev_hid_down;
        let vk_rising = vk_down && !self.prev_vk_down;
        self.prev_hid_down = hid_down;
        self.prev_vk_down = vk_down;

        let cooldown_ok = self
            .last_trigger
            .map(|t| t.elapsed().as_millis() >= 800)
            .unwrap_or(true);
        if !cooldown_ok {
            return QuickRaceBindEvent::None;
        }

        if hid_rising {
            self.last_trigger = Some(Instant::now());
            let lbl = prof
                .quick_race_hid
                .as_ref()
                .map(|b| b.short_label())
                .unwrap_or_else(|| "Rig Button".into());
            return QuickRaceBindEvent::TriggerQuickRace {
                sim_id: sim_id.to_string(),
                source_label: lbl,
            };
        }
        if vk_rising {
            self.last_trigger = Some(Instant::now());
            let lbl = prof
                .quick_race_vk
                .map(vk_name)
                .unwrap_or_else(|| "Hotkey".into());
            return QuickRaceBindEvent::TriggerQuickRace {
                sim_id: sim_id.to_string(),
                source_label: lbl,
            };
        }

        QuickRaceBindEvent::None
    }
}

fn collect_hid_buttons(hw: &HardwareTelemetrySnapshot) -> Vec<(u16, u16, String, u32)> {
    let mut out = Vec::new();
    for j in &hw.joysticks {
        for &btn in &j.active_buttons {
            out.push((j.vid, j.pid, j.name.clone(), btn));
        }
    }
    if out.is_empty() && !hw.wheel_buttons.is_empty() {
        for &btn in &hw.wheel_buttons {
            out.push((0, 0, "Steering Wheel".into(), btn));
        }
    }
    out
}

fn is_hid_down(hw: &HardwareTelemetrySnapshot, b: &ButtonBinding) -> bool {
    if b.device_vid == 0 && b.device_pid == 0 {
        return hw.wheel_buttons.contains(&b.button_id);
    }
    for j in &hw.joysticks {
        if j.vid == b.device_vid && j.pid == b.device_pid && j.active_buttons.contains(&b.button_id)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::hardware_inputs::DetectedJoystick;

    #[test]
    fn test_quickrace_watcher_only_fires_in_launcher() {
        let mut w = QuickRaceBindingWatcher::new();
        let mut profiles = GameProfilesConfig::default();
        if let Some(p) = profiles.get_mut("iracing") {
            p.quick_race_hid = Some(ButtonBinding {
                device_vid: 0x0EB7,
                device_pid: 0x0007,
                device_name: "DD2".into(),
                button_id: 9,
            });
            p.quick_race_vk = None;
        }
        let mut hw = HardwareTelemetrySnapshot::default();
        hw.joysticks.push(DetectedJoystick {
            id: 0,
            name: "DD2".into(),
            vid: 0x0EB7,
            pid: 0x0007,
            num_axes: 4,
            num_buttons: 32,
            x: 0.5,
            y: 0.5,
            z: 0.5,
            rx: 0.5,
            ry: 0.5,
            rz: 0.5,
            s0: 0.0,
            s1: 0.0,
            pov_deg: None,
            buttons_mask: 0,
            active_buttons: vec![9],
        });

        assert_eq!(w.poll(&hw, &profiles, None), QuickRaceBindEvent::None);

        match w.poll(&hw, &profiles, Some("iracing")) {
            QuickRaceBindEvent::TriggerQuickRace {
                sim_id,
                source_label,
            } => {
                assert_eq!(sim_id, "iracing");
                assert!(source_label.contains("B9"));
            }
            other => panic!("expected TriggerQuickRace, got {other:?}"),
        }
    }

    #[test]
    fn test_multiple_profiles_per_sim_and_vr_toggle() {
        let mut cfg = GameProfilesConfig::default();
        assert!(cfg.profiles.iter().filter(|p| p.sim_id == "iracing").count() >= 2);
        assert_eq!(
            cfg.get("iracing").unwrap().display_mode,
            DisplayOutputMode::FlatScreen
        );

        // Toggle VR switches cleanly to the VR profile for iRacing
        let (mode, name) = cfg.toggle_vr_for_sim("iracing");
        assert_eq!(mode, DisplayOutputMode::Vr);
        assert!(name.contains("VR"));
        assert_eq!(cfg.get("iracing").unwrap().display_mode, DisplayOutputMode::Vr);

        // Mixed-vendor rig hardware per role
        let p = cfg.get_mut("iracing").unwrap();
        p.rig_hardware.wheel_and_base = DeviceAssignment::new("Fanatec", "Podium DD2 + PBME", "Setup 1");
        p.rig_hardware.brake = DeviceAssignment::new("Simucube", "ActivePedal Pro (Brake)", "GT3 65kg + ABS");
        p.rig_hardware.throttle = DeviceAssignment::new("Fanatec", "ClubSport V3 Throttle", "Linear");
        p.rig_hardware.clutch = DeviceAssignment::new("Fanatec", "ClubSport V3 Clutch", "Bite Point 42%");
        assert_ne!(p.rig_hardware.brake.vendor, p.rig_hardware.throttle.vendor);
    }
}

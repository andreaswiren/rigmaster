use crate::backend::{
    app_installer::{self, InstallerSnapshot},
    app_snapshots::{self, AppSnapshotInventory, SnapshotStorageConfig},
    audio_meter::AudioMeterSnapshot,
    audio_sonar::{SonarAutoRouteConfig, SonarStatus},
    autostart::StartupMode,
    config_timeline::ConfigTimelineSnapshot,
    fanatec_hid_tuning::{RevLedPreviewState, RevLedTestPattern},
    fov_calculator::FovRigConfig,
    game_watchdog::{GameWatchdogSnapshot, SimGameEntry},
    hardware_inputs::{FanatecWriteCmd, HardwareTelemetrySnapshot, MozaHandbrakeConfig, WheelMouseConfig},
    headset_battery::HeadsetBatterySnapshot,
    iracing_quickrace::{GameProfilesConfig, QuickRaceRecordState, QuickRaceStatus},
    marvin_ffb::MarvinComplianceSnapshot,
    nvidia_surround::DisplayComplianceReport,
    osd_watcher::OsdNotification,
    paths,
    peripherals_battery::{self, PeripheralsBatterySnapshot},
    rig_controller::RigControllerConfig,
    screen_power::{
        BigScreenDisplayConfig, ScreenIdlePhase, ScreenPowerManager, ScreenPowerSnapshot,
    },
    simhub::SimHubComplianceSnapshot,
    social_status::{self, DiscordStatus, SocialStatusSnapshot, SteamStatus},
    system_health::{CustomAppCheck, SystemHealthSnapshot},
    vr_runtime::{DisplayOutputMode, VrEnvironmentSnapshot},
};
use crate::theme::{BrandThemeConfig, OverviewLayoutPreset};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActiveWorkspace {
    Cockpit,
    GameProfiles,
    Displays,
    Audio,
    Hardware,
    Compliance,
    Timeline,
    Installer,
    Settings,
}

impl ActiveWorkspace {
    pub fn all() -> &'static [ActiveWorkspace] {
        &[
            Self::Cockpit,
            Self::GameProfiles,
            Self::Displays,
            Self::Audio,
            Self::Hardware,
            Self::Compliance,
            Self::Timeline,
            Self::Installer,
            Self::Settings,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Cockpit => "Cockpit",
            Self::GameProfiles => "Game Profiles",
            Self::Displays => "Monitor Setup",
            Self::Audio => "Audio & Overlay",
            Self::Hardware => "Hardware Live",
            Self::Compliance => "Marvin & SimHub",
            Self::Timeline => "Config Timeline",
            Self::Installer => "Apps & Installer",
            Self::Settings => "Settings",
        }
    }

    pub fn short_icon(&self) -> &'static str {
        match self {
            Self::Cockpit => "⌂",
            Self::GameProfiles => "◈",
            Self::Displays => "▣",
            Self::Audio => "♪",
            Self::Hardware => "◎",
            Self::Compliance => "⚡",
            Self::Timeline => "◷",
            Self::Installer => "⬇",
            Self::Settings => "⚙",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OverlaySettings {
    pub preferred_device: Option<String>,
    pub db_mode: bool,
    pub compact_mode: bool,
    pub always_on_top: bool,
    pub opacity: f32, // 0.35..1.0
    #[serde(default = "default_true")]
    pub show_audio: bool,
    #[serde(default = "default_true")]
    pub show_battery: bool,
    #[serde(default = "default_true")]
    pub show_fanatec: bool,
    #[serde(default = "default_true")]
    pub show_nvidia: bool,
    #[serde(default = "default_true")]
    pub show_apps: bool,
    #[serde(default)]
    pub show_health: bool,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            preferred_device: None,
            db_mode: true,
            compact_mode: false,
            always_on_top: true,
            opacity: 0.88,
            show_audio: true,
            show_battery: true,
            show_fanatec: true,
            show_nvidia: true,
            show_apps: true,
            show_health: false,
        }
    }
}

impl OverlaySettings {
    pub fn preferred_height(&self) -> f32 {
        if self.compact_mode {
            return 132.0;
        }
        // Measured chrome at 100% DPI: header (34) + module bar (32) + scroll pad (16) + footer (26) + 4px cushion
        let mut h: f32 = 112.0;
        let mut count = 0usize;
        if self.show_audio {
            h += 186.0;
            count += 1;
        }
        if self.show_battery {
            h += 66.0;
            count += 1;
        }
        if self.show_fanatec {
            h += 109.0;
            count += 1;
        }
        if self.show_nvidia {
            h += 65.0;
            count += 1;
        }
        if self.show_apps {
            h += 124.0;
            count += 1;
        }
        if self.show_health {
            h += 32.0;
            count += 1;
        }
        if count > 1 {
            h += ((count - 1) as f32) * 8.0;
        }
        h.clamp(160.0, 900.0)
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OsdPosition {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl OsdPosition {
    pub fn all_grid() -> &'static [OsdPosition] {
        &[
            Self::TopLeft,
            Self::TopCenter,
            Self::TopRight,
            Self::MiddleLeft,
            Self::Center,
            Self::MiddleRight,
            Self::BottomLeft,
            Self::BottomCenter,
            Self::BottomRight,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::TopLeft => "Top Left",
            Self::TopCenter => "Top Center",
            Self::TopRight => "Top Right",
            Self::MiddleLeft => "Mid Left",
            Self::Center => "Center",
            Self::MiddleRight => "Mid Right",
            Self::BottomLeft => "Bottom Left",
            Self::BottomCenter => "Bottom Center",
            Self::BottomRight => "Bottom Right",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::TopLeft => "TL",
            Self::TopCenter => "TC",
            Self::TopRight => "TR",
            Self::MiddleLeft => "ML",
            Self::Center => "C",
            Self::MiddleRight => "MR",
            Self::BottomLeft => "BL",
            Self::BottomCenter => "BC",
            Self::BottomRight => "BR",
        }
    }

    pub fn next(&self) -> Self {
        let all = Self::all_grid();
        let idx = all.iter().position(|p| p == self).unwrap_or(1);
        all[(idx + 1) % all.len()]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OsdSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub show_fanatec: bool,
    #[serde(default = "default_true")]
    pub show_volume: bool,
    #[serde(default = "default_true")]
    pub show_audio_device: bool,
    #[serde(default = "default_osd_pos")]
    pub position: OsdPosition,
    /// `None` = Windows Primary Display (Auto); `Some(key)` = specific monitor device/index key
    #[serde(default)]
    pub monitor_key: Option<String>,
    /// Edge padding in logical pixels from monitor border (default 44px)
    #[serde(default = "default_osd_margin")]
    pub margin_px: u32,
    #[serde(default = "default_osd_duration")]
    pub duration_ms: u64,
    #[serde(default = "default_osd_opacity")]
    pub opacity: f32,
}

fn default_osd_pos() -> OsdPosition {
    OsdPosition::TopCenter
}

fn default_osd_margin() -> u32 {
    44
}

fn default_osd_duration() -> u64 {
    2400
}

fn default_osd_opacity() -> f32 {
    0.86
}

impl Default for OsdSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            show_fanatec: true,
            show_volume: true,
            show_audio_device: true,
            position: OsdPosition::TopCenter,
            monitor_key: None,
            margin_px: 44,
            duration_ms: 2400,
            opacity: 0.86,
        }
    }
}

#[derive(Clone, Default)]
pub struct OsdState {
    pub seq: u64,
    pub current: Option<OsdNotification>,
}

/// Childsafe FFB Torque Lock — caps Fanatec wheelbase force feedback to <= 1.0 Nm (4% on 25 Nm DD2)
/// and actively re-enforces the cap in the background even if wheel slots or buttons change.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChildsafeLockConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_childsafe_max_nm")]
    pub max_nm: f32,
    #[serde(default)]
    pub saved_ff: Option<u8>,
}

fn default_childsafe_max_nm() -> f32 {
    1.0
}

impl Default for ChildsafeLockConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            max_nm: 1.0,
            saved_ff: None,
        }
    }
}

impl ChildsafeLockConfig {
    /// Computes the maximum safe `FF` percentage (`1..=100`) that keeps torque at or below `self.max_nm`.
    /// Example: 25 Nm Podium DD2 with `1.0 Nm` cap => `4%` (`1.00 Nm`).
    pub fn max_ff_pct_for_base(&self, base_max_nm: f32) -> u8 {
        let base = if base_max_nm >= 4.0 { base_max_nm } else { 25.0 };
        let pct = ((self.max_nm.clamp(0.5, 5.0) / base) * 100.0).floor() as i32;
        pct.clamp(1, 100) as u8
    }
}

/// One draggable & resizable widget tile on the 12-column Cockpit Overview Grid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CockpitCardLayout {
    pub id: String,
    /// Column span in the 12-column grid (`3`, `4`, `6`, `8`, or `12`).
    pub col_span: u8,
    /// Visual row-height tier (`1` = compact, `2` = standard, `3` = tall).
    pub row_span: u8,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_true")]
    pub visible: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CockpitGridConfig {
    pub cards: Vec<CockpitCardLayout>,
    #[serde(default)]
    pub studio_docked: bool,
}

impl Default for CockpitGridConfig {
    fn default() -> Self {
        Self::for_preset(OverviewLayoutPreset::FiaTelemetryCanvas)
    }
}

impl CockpitGridConfig {
    fn card(id: &str, col_span: u8, row_span: u8) -> CockpitCardLayout {
        CockpitCardLayout {
            id: id.into(),
            col_span,
            row_span,
            locked: false,
            visible: true,
        }
    }

    pub fn for_preset(preset: OverviewLayoutPreset) -> Self {
        match preset {
            // Mockup #6 — FIA Telemetry Canvas: 6-Sim Strip + Hardware/Sonar/Apps + Live Waveform/Health
            OverviewLayoutPreset::FiaTelemetryCanvas => Self {
                studio_docked: false,
                cards: vec![
                    Self::card("sims", 12, 1),
                    Self::card("hardware", 4, 2),
                    Self::card("audio", 4, 2),
                    Self::card("apps", 4, 2),
                    Self::card("telemetry", 8, 2),
                    Self::card("health", 4, 2),
                    Self::card("surround", 6, 1),
                    Self::card("batteries", 6, 1),
                    Self::card("timeline", 12, 1),
                ],
            },
            // Mockup #8 — McLaren Papaya Pitwall: Wide Monitor + Dial Hardware top, Audio/Apps/Sim-List below
            OverviewLayoutPreset::McLarenPapayaGrid => Self {
                studio_docked: false,
                cards: vec![
                    Self::card("surround", 8, 2),
                    Self::card("hardware", 4, 2),
                    Self::card("audio", 4, 2),
                    Self::card("apps", 4, 2),
                    Self::card("sims", 4, 2),
                    Self::card("telemetry", 6, 1),
                    Self::card("batteries", 6, 1),
                    Self::card("health", 6, 1),
                    Self::card("timeline", 6, 1),
                ],
            },
            // Mockup #11 — Ferrari AF Corse Pitwall: Full-width Live Telemetry Banner + Sims/Ecosystem/Monitor + Apps/Batteries
            OverviewLayoutPreset::AfCorseStrip => Self {
                studio_docked: false,
                cards: vec![
                    Self::card("telemetry", 12, 1),
                    Self::card("sims", 4, 2),
                    Self::card("hardware", 4, 2),
                    Self::card("surround", 4, 2),
                    Self::card("apps", 8, 1),
                    Self::card("batteries", 4, 1),
                    Self::card("audio", 6, 1),
                    Self::card("health", 6, 1),
                    Self::card("timeline", 12, 1),
                ],
            },
            // Mockup #13 — Red Bull Telemetry Wall: Monitor + Torque Gauge + 7.1 Radar top, 6-Sim + 5x2 Vendor Matrix bottom
            OverviewLayoutPreset::RedBullWall => Self {
                studio_docked: false,
                cards: vec![
                    Self::card("surround", 6, 2),
                    Self::card("hardware", 3, 2),
                    Self::card("audio", 3, 2),
                    Self::card("sims", 6, 2),
                    Self::card("apps", 6, 2),
                    Self::card("telemetry", 4, 1),
                    Self::card("batteries", 4, 1),
                    Self::card("health", 4, 1),
                    Self::card("timeline", 12, 1),
                ],
            },
            // Mockup #14 — Porsche Weissach Studio: Poster Sim Launcher + Dial/Curve DD2 + Docked Theme Studio
            OverviewLayoutPreset::WeissachStudio => Self {
                studio_docked: true,
                cards: vec![
                    Self::card("sims", 6, 2),
                    Self::card("hardware", 6, 2),
                    Self::card("surround", 6, 2),
                    Self::card("audio", 6, 2),
                    Self::card("apps", 6, 1),
                    Self::card("batteries", 6, 1),
                    Self::card("telemetry", 6, 1),
                    Self::card("health", 6, 1),
                    Self::card("timeline", 12, 1),
                ],
            },
            // Mockup #15 — Stealth OLED Pitwall: Pure #000 3-Col Dock (Sims/Hardware/Apps + Pedals/Curve/Batteries)
            OverviewLayoutPreset::StealthOledGrid => Self {
                studio_docked: false,
                cards: vec![
                    Self::card("sims", 4, 2),
                    Self::card("hardware", 4, 2),
                    Self::card("apps", 4, 2),
                    Self::card("audio", 4, 2),
                    Self::card("telemetry", 4, 2),
                    Self::card("batteries", 4, 2),
                    Self::card("surround", 6, 1),
                    Self::card("health", 6, 1),
                    Self::card("timeline", 12, 1),
                ],
            },
        }
    }

    pub fn ensure_all_cards(&mut self) {
        let required = [
            ("sims", 12, 1),
            ("hardware", 4, 2),
            ("audio", 4, 2),
            ("apps", 4, 2),
            ("telemetry", 8, 2),
            ("surround", 6, 1),
            ("health", 4, 2),
            ("batteries", 6, 1),
            ("timeline", 6, 1),
        ];
        for (id, cols, rows) in required {
            if !self.cards.iter().any(|c| c.id == id) {
                self.cards.push(Self::card(id, cols, rows));
            }
        }
    }

    pub fn move_card_to(&mut self, from_id: &str, target_id: &str) -> bool {
        if from_id == target_id {
            return false;
        }
        let Some(from_idx) = self.cards.iter().position(|c| c.id == from_id) else {
            return false;
        };
        if self.cards[from_idx].locked {
            return false;
        }
        let Some(to_idx) = self.cards.iter().position(|c| c.id == target_id) else {
            return false;
        };
        let item = self.cards.remove(from_idx);
        let insert_idx = to_idx.min(self.cards.len());
        self.cards.insert(insert_idx, item);
        true
    }

    pub fn nudge_card(&mut self, id: &str, dir: isize) -> bool {
        let Some(idx) = self.cards.iter().position(|c| c.id == id) else {
            return false;
        };
        if self.cards[idx].locked {
            return false;
        }
        let next = (idx as isize + dir).clamp(0, (self.cards.len().saturating_sub(1)) as isize) as usize;
        if next == idx {
            return false;
        }
        self.cards.swap(idx, next);
        true
    }

    pub fn step_col_span(&mut self, id: &str, delta: i8) -> bool {
        let steps = [3u8, 4, 6, 8, 12];
        if let Some(c) = self.cards.iter_mut().find(|c| c.id == id) {
            if c.locked {
                return false;
            }
            let pos = steps
                .iter()
                .position(|&s| s >= c.col_span)
                .unwrap_or(steps.len() - 1) as i8;
            let next_pos = (pos + delta).clamp(0, (steps.len() - 1) as i8) as usize;
            c.col_span = steps[next_pos];
            return true;
        }
        false
    }

    pub fn step_row_span(&mut self, id: &str, delta: i8) -> bool {
        if let Some(c) = self.cards.iter_mut().find(|c| c.id == id) {
            if c.locked {
                return false;
            }
            c.row_span = (c.row_span as i8 + delta).clamp(1, 3) as u8;
            return true;
        }
        false
    }

    pub fn toggle_lock(&mut self, id: &str) {
        if let Some(c) = self.cards.iter_mut().find(|c| c.id == id) {
            c.locked = !c.locked;
        }
    }

    pub fn toggle_visible(&mut self, id: &str) {
        if let Some(c) = self.cards.iter_mut().find(|c| c.id == id) {
            c.visible = !c.visible;
        }
    }
}

fn default_low_battery_pct() -> u8 {
    20
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedSettings {
    pub active_display_profile: Option<String>,
    pub handbrake: MozaHandbrakeConfig,
    #[serde(default)]
    pub wheel_mouse: WheelMouseConfig,
    pub overlay: OverlaySettings,
    #[serde(default)]
    pub osd: OsdSettings,
    #[serde(default)]
    pub sonar_auto_route: SonarAutoRouteConfig,
    #[serde(default)]
    pub brand: BrandThemeConfig,
    #[serde(default)]
    pub rig_controller: RigControllerConfig,
    #[serde(default)]
    pub fov: FovRigConfig,
    #[serde(default)]
    pub game_profiles: GameProfilesConfig,
    #[serde(default)]
    pub displays_locked: bool,
    #[serde(default = "default_true")]
    pub fanatec_kill_leds_idle: bool,
    #[serde(default)]
    pub startup_mode: StartupMode,
    #[serde(default = "default_true")]
    pub bigscreen_always_on_top: bool,
    #[serde(default = "default_true")]
    pub bigscreen_pause_on_game: bool,
    #[serde(default)]
    pub bigscreen_display: BigScreenDisplayConfig,
    #[serde(default)]
    pub auto_stealth_on_game: bool,
    pub cockpit_cards_visible: Vec<String>,
    #[serde(default = "default_true")]
    pub start_minimized: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub autostart_initialized: bool,
    /// Per-app Global Health Check toggles (`app.name -> bool`). When `false`, app is ignored by
    /// global drift counts and `Fix All` (while per-game policies can still require or stop it!).
    #[serde(default)]
    pub global_app_checks: std::collections::HashMap<String, bool>,
    /// Configurable Rigmaster snapshot & backup root folder (`Documents\RigMaster`, `AppData`, or Custom)
    #[serde(default)]
    pub snapshot_storage: SnapshotStorageConfig,
    /// User-defined custom companion app checks (e.g. Crew Chief, Trading Paints, iOverlay)
    #[serde(default)]
    pub custom_apps: Vec<CustomAppCheck>,
    /// Childsafe FFB torque limit lock (<= 1.0 Nm)
    #[serde(default)]
    pub childsafe: ChildsafeLockConfig,
    /// Low-battery alert threshold (%) for wireless keyboards, mice, controllers, and headset
    #[serde(default = "default_low_battery_pct")]
    pub peripheral_low_battery_pct: u8,
    /// Whether to actively check wireless keyboard/mouse/headset battery levels
    #[serde(default = "default_true")]
    pub check_peripheral_batteries: bool,
    /// Draggable & resizable 12-column Cockpit Overview grid layout
    #[serde(default)]
    pub cockpit_grid: CockpitGridConfig,
}

impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            active_display_profile: None,
            handbrake: MozaHandbrakeConfig::default(),
            wheel_mouse: WheelMouseConfig::default(),
            overlay: OverlaySettings::default(),
            osd: OsdSettings::default(),
            sonar_auto_route: SonarAutoRouteConfig::default(),
            brand: BrandThemeConfig::default(),
            rig_controller: RigControllerConfig::recommended(),
            fov: FovRigConfig::default(),
            game_profiles: GameProfilesConfig::default(),
            displays_locked: false,
            fanatec_kill_leds_idle: true,
            startup_mode: StartupMode::MinimizedToTray,
            bigscreen_always_on_top: true,
            bigscreen_pause_on_game: true,
            bigscreen_display: BigScreenDisplayConfig::default(),
            auto_stealth_on_game: false,
            cockpit_cards_visible: vec![
                "sims".into(),
                "hardware".into(),
                "audio".into(),
                "apps".into(),
                "surround".into(),
                "health".into(),
                "batteries".into(),
                "timeline".into(),
            ],
            start_minimized: true,
            close_to_tray: true,
            autostart_initialized: false,
            global_app_checks: std::collections::HashMap::new(),
            snapshot_storage: SnapshotStorageConfig::default(),
            custom_apps: Vec::new(),
            childsafe: ChildsafeLockConfig::default(),
            peripheral_low_battery_pct: 20,
            check_peripheral_batteries: true,
            cockpit_grid: CockpitGridConfig::default(),
        }
    }
}

impl PersistedSettings {
    pub fn load() -> Self {
        let p = paths::app_data_dir().join("rigmaster-v2.json");
        let mut s: Self = std::fs::read_to_string(p)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        s.game_profiles.normalize();
        s.sonar_auto_route.ensure_all_channels();
        s.cockpit_grid.ensure_all_cards();
        app_snapshots::set_snapshot_storage_config(&s.snapshot_storage);
        s
    }

    pub fn save(&self) {
        let p = paths::app_data_dir().join("rigmaster-v2.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, json);
        }
        if let Ok(val) = serde_json::to_value(self) {
            let _ = app_snapshots::record_change_snapshot(&val, None);
        }
    }

    pub fn save_with_note(&self, note: &str) {
        let p = paths::app_data_dir().join("rigmaster-v2.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, json);
        }
        if let Ok(val) = serde_json::to_value(self) {
            let _ = app_snapshots::record_change_snapshot(&val, Some(note));
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TelemetrySample {
    /// Normalized steering angle (-1.0..=1.0)
    pub steer_norm: f32,
    /// Throttle 0.0..=1.0
    pub throttle: f32,
    /// Brake 0.0..=1.0
    pub brake: f32,
    /// Clutch 0.0..=1.0
    pub clutch: f32,
    /// Estimated FFB / torque load proxy (0.0..=1.0)
    pub ffb_load: f32,
}

#[derive(Clone, Default)]
pub struct SharedSnapshot {
    pub system: SystemHealthSnapshot,
    pub audio_meter: AudioMeterSnapshot,
    pub headset_battery: HeadsetBatterySnapshot,
    pub peripherals_battery: PeripheralsBatterySnapshot,
    pub sonar: SonarStatus,
    pub displays: DisplayComplianceReport,
    pub hardware: HardwareTelemetrySnapshot,
    pub telemetry_history: std::collections::VecDeque<TelemetrySample>,
    pub timeline: ConfigTimelineSnapshot,
    pub marvin: MarvinComplianceSnapshot,
    pub simhub: SimHubComplianceSnapshot,
    pub social: SocialStatusSnapshot,
    pub watchdog: GameWatchdogSnapshot,
    /// Purely informational VR headset & OpenXR/OpenVR/SteamVR availability (never counted as drift!)
    pub vr: VrEnvironmentSnapshot,
    /// Live Big Screen idle dimming, monitor power-off (DPMS) & keep-unlocked state
    pub screen_power: ScreenPowerSnapshot,
    /// Full Rigmaster config snapshot inventory (`Documents\RigMaster\{daily,changes,manual}`)
    pub app_snapshots: AppSnapshotInventory,
    pub last_toast: Option<String>,
}

impl SharedSnapshot {
    pub fn total_drifts(&self) -> usize {
        let mut n = 0;
        if !self.displays.compliant {
            n += self.displays.issues.len().max(1);
        }
        if self.sonar.gg_installed {
            if !self.sonar.healthy() {
                n += 1;
            } else {
                n += self.sonar.drifted_channel_count();
            }
        }
        n += self.timeline.drifted_count();
        n += self.marvin.drifted_contexts.len();
        n += self.system.apps.iter().filter(|a| a.enabled && !a.is_healthy()).count();
        n
    }
}

#[derive(Clone)]
pub struct AppBackend {
    pub snapshot: Arc<RwLock<SharedSnapshot>>,
    pub settings: Arc<RwLock<PersistedSettings>>,
    pub osd_state: Arc<RwLock<OsdState>>,
    pub installer: Arc<RwLock<InstallerSnapshot>>,
    pub audio_device_request: Arc<RwLock<Option<Option<String>>>>,
    pub recalibrate_hw_flag: Arc<RwLock<bool>>,
    pub reset_tested_btns_flag: Arc<RwLock<bool>>,
    pub fanatec_write_queue: Arc<RwLock<Vec<FanatecWriteCmd>>>,
    pub mouse_learn_target: Arc<RwLock<Option<u8>>>, // 1 = Left Click, 2 = Right Click
    pub hud_open_flag: Arc<AtomicBool>,
    pub game_paused_flag: Arc<AtomicBool>,
    pub pending_launch_sim: Arc<RwLock<Option<String>>>,
    /// Remembers headset_online state when user manually overrides to speakers/headset,
    /// so auto-routing won't fight manual choice until headset power toggles.
    pub sonar_override_state: Arc<RwLock<Option<bool>>>,
    /// Live Quick AI Race worker status & cancel flag
    pub quick_race_status: Arc<RwLock<QuickRaceStatus>>,
    pub quick_race_cancel: Arc<AtomicBool>,
    /// Live continuous one-go Quick Race click sequence recorder state & stop flag
    pub quick_race_record: Arc<RwLock<QuickRaceRecordState>>,
    pub quick_race_record_stop: Arc<AtomicBool>,
    /// User-dismissed flag for current launcher session (clears automatically when launcher closes)
    pub launcher_overlay_dismissed: Arc<AtomicBool>,
    /// Live Fanatec RevLED & FlagLED test preview + stop flag
    pub rev_led_preview: Arc<RwLock<RevLedPreviewState>>,
    pub rev_led_test_stop: Arc<AtomicBool>,
    /// Tracks whether Big Screen mode is currently active (for 30m Dim & 2h Blackout/Monitor-Off)
    pub big_screen_active_flag: Arc<AtomicBool>,
    /// Manual power-phase trigger (`Some((phase, power_off))`) for Test Dim / Test Screen Off / Wake
    pub manual_screen_power_cmd: Arc<RwLock<Option<(ScreenIdlePhase, bool)>>>,
}

impl AppBackend {
    pub fn start() -> Self {
        let mut loaded = PersistedSettings::load();
        crate::theme::apply_brand_theme(&loaded.brand);
        if !loaded.autostart_initialized {
            let _ = crate::backend::autostart::set_autostart_mode(true, loaded.startup_mode);
            loaded.autostart_initialized = true;
            loaded.save();
        }
        let settings = Arc::new(RwLock::new(loaded));
        let mut init_snap = SharedSnapshot::default();
        init_snap.watchdog.sims = crate::backend::game_watchdog::build_sim_library();
        if let Some(st) = social_status::detect_steam_status_hint() {
            init_snap.social.steam_status = st;
        }
        let snapshot = Arc::new(RwLock::new(init_snap));
        let osd_state = Arc::new(RwLock::new(OsdState::default()));
        let installer = Arc::new(RwLock::new(InstallerSnapshot::default()));
        let audio_device_request = Arc::new(RwLock::new(None));
        let recalibrate_hw_flag = Arc::new(RwLock::new(false));
        let reset_tested_btns_flag = Arc::new(RwLock::new(false));
        let fanatec_write_queue = Arc::new(RwLock::new(Vec::<FanatecWriteCmd>::new()));
        let mouse_learn_target = Arc::new(RwLock::new(None));
        let hud_open_flag = Arc::new(AtomicBool::new(false));
        let game_paused_flag = Arc::new(AtomicBool::new(false));
        let pending_launch_sim = Arc::new(RwLock::new(None));
        let sonar_override_state: Arc<RwLock<Option<bool>>> = Arc::new(RwLock::new(None));
        let quick_race_status = Arc::new(RwLock::new(QuickRaceStatus::default()));
        let quick_race_cancel = Arc::new(AtomicBool::new(false));
        let quick_race_record = Arc::new(RwLock::new(QuickRaceRecordState::default()));
        let quick_race_record_stop = Arc::new(AtomicBool::new(false));
        let launcher_overlay_dismissed = Arc::new(AtomicBool::new(false));
        let rev_led_preview = Arc::new(RwLock::new(RevLedPreviewState::default()));
        let rev_led_test_stop = Arc::new(AtomicBool::new(false));
        let big_screen_active_flag = Arc::new(AtomicBool::new(false));
        let manual_screen_power_cmd = Arc::new(RwLock::new(None));

        let backend = Self {
            snapshot: snapshot.clone(),
            settings: settings.clone(),
            osd_state: osd_state.clone(),
            installer: installer.clone(),
            audio_device_request: audio_device_request.clone(),
            recalibrate_hw_flag: recalibrate_hw_flag.clone(),
            reset_tested_btns_flag: reset_tested_btns_flag.clone(),
            fanatec_write_queue: fanatec_write_queue.clone(),
            mouse_learn_target: mouse_learn_target.clone(),
            hud_open_flag: hud_open_flag.clone(),
            game_paused_flag: game_paused_flag.clone(),
            pending_launch_sim: pending_launch_sim.clone(),
            sonar_override_state: sonar_override_state.clone(),
            quick_race_status: quick_race_status.clone(),
            quick_race_cancel: quick_race_cancel.clone(),
            quick_race_record: quick_race_record.clone(),
            quick_race_record_stop: quick_race_record_stop.clone(),
            launcher_overlay_dismissed: launcher_overlay_dismissed.clone(),
            rev_led_preview: rev_led_preview.clone(),
            rev_led_test_stop: rev_led_test_stop.clone(),
            big_screen_active_flag: big_screen_active_flag.clone(),
            manual_screen_power_cmd: manual_screen_power_cmd.clone(),
        };

        // Initial background catalog scan for Apps & Installer
        {
            let inst = installer.clone();
            std::thread::spawn(move || {
                let scanned = app_installer::scan_catalog(None);
                *inst.write() = scanned;
            });
        }

        // Fast 30Hz polling thread: WASAPI per-channel audio meter + Hardware HID/Joystick inputs
        {
            let snap = snapshot.clone();
            let sets = settings.clone();
            let osd_st = osd_state.clone();
            let dev_req = audio_device_request.clone();
            let recal_flag = recalibrate_hw_flag.clone();
            let reset_btns = reset_tested_btns_flag.clone();
            let f_writes = fanatec_write_queue.clone();
            let learn_tgt = mouse_learn_target.clone();
            let paused_flg = game_paused_flag.clone();
            let hud_flg = hud_open_flag.clone();
            std::thread::spawn(move || {
                #[cfg(windows)]
                let mut meter = {
                    let pref = sets.read().overlay.preferred_device.clone();
                    crate::backend::audio_meter::WasapiAudioMeter::new(pref)
                };
                let fanatec_bridge = crate::backend::hardware_inputs::FanatecBridge::try_load();
                #[cfg(windows)]
                let mut fanatec_hid = crate::backend::fanatec_hid_tuning::FanatecHidTuning::new();
                let mut hw_poller = crate::backend::hardware_inputs::LiveHardwarePoller::new();
                let mut last_meter_poll = std::time::Instant::now() - std::time::Duration::from_secs(1);
                let mut last_fanatec_fast = std::time::Instant::now() - std::time::Duration::from_secs(1);
                let mut last_fanatec_full = std::time::Instant::now() - std::time::Duration::from_secs(5);
                let mut last_hw_publish = std::time::Instant::now() - std::time::Duration::from_secs(1);
                let mut did_initial_hw = false;
                let mut cached_fanatec = fanatec_bridge
                    .as_ref()
                    .map(|b| b.snapshot())
                    .unwrap_or_default();
                #[cfg(windows)]
                if let Some(active_slot) = fanatec_hid.read_active_slot() {
                    cached_fanatec.apply_hid_slot(&active_slot, fanatec_hid.slots_cache.clone());
                }

                loop {
                    let now_loop = std::time::Instant::now();
                    let in_game_paused = paused_flg.load(Ordering::Relaxed)
                        && !hud_flg.load(Ordering::Relaxed)
                        && !crate::backend::tray::is_main_window_visible_and_open();

                    // Heavy 30Hz WASAPI peak meter runs only when Pitwall HUD or desktop UI is active
                    #[cfg(windows)]
                    if !in_game_paused
                        && now_loop.duration_since(last_meter_poll)
                            >= std::time::Duration::from_millis(33)
                    {
                        last_meter_poll = now_loop;
                        if let Some(req) = dev_req.write().take() {
                            meter.select_device(req);
                        }
                        let audio = meter.poll();
                        snap.write().audio_meter = audio;
                    }

                    // ALWAYS monitor Fanatec tuning / FFB changes & writes even while in-game
                    // so FFB / BRF / NDP / SEN / Setup OSD notifications appear live on track!
                    let pending_writes: Vec<FanatecWriteCmd> = {
                        let mut q = f_writes.write();
                        std::mem::take(&mut *q)
                    };
                    let prev_fanatec = cached_fanatec.clone();
                    let mut fanatec_updated = false;
                    let mut suppress_osd = false;
                    if !pending_writes.is_empty() {
                        let mut last_msg: Option<String> = None;
                        for cmd in pending_writes {
                            match &cmd {
                                FanatecWriteCmd::SelectSlot { slot_index } => {
                                    #[cfg(windows)]
                                    match fanatec_hid.select_slot(*slot_index) {
                                        Ok(slot) => {
                                            last_msg = Some(format!(
                                                "Switched Fanatec base to {} (FF {}% · BRF {}% · NDP {}%) ✓",
                                                slot.label, slot.ff, slot.brf, slot.ndp
                                            ));
                                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                                            fanatec_updated = true;
                                        }
                                        Err(e) => last_msg = Some(e),
                                    }
                                }
                                FanatecWriteCmd::ScanAllSlots => {
                                    suppress_osd = true;
                                    #[cfg(windows)]
                                    match fanatec_hid.scan_all_slots() {
                                        Ok(active) => {
                                            cached_fanatec.apply_hid_slot(&active, fanatec_hid.slots_cache.clone());
                                            last_msg = Some(format!(
                                                "Scanned all 6 Fanatec setups (Setup 1..Setup 5 & Auto Setup) — active: {} ✓",
                                                active.label
                                            ));
                                            fanatec_updated = true;
                                        }
                                        Err(e) => last_msg = Some(e),
                                    }
                                }
                                FanatecWriteCmd::SetSlotParam { slot_index, offset, value, label, .. } => {
                                    #[cfg(windows)]
                                    let hid_res = if fanatec_hid.is_available() {
                                        Some(fanatec_hid.write_slot_param(*slot_index, *offset, *value, label))
                                    } else {
                                        None
                                    };
                                    #[cfg(not(windows))]
                                    let hid_res: Option<Result<crate::backend::fanatec_hid_tuning::FanatecSlotTuning, String>> = None;

                                    match hid_res {
                                        Some(Ok(slot)) => {
                                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                                            last_msg = Some(format!("Fanatec {} · {label} saved ✓", slot.label));
                                            fanatec_updated = true;
                                        }
                                        _ => {
                                            if let Some(b) = &fanatec_bridge {
                                                match b.apply_write(&cmd) {
                                                    Ok(m) => last_msg = Some(m),
                                                    Err(e) => last_msg = Some(e),
                                                }
                                                let saved_slots = cached_fanatec.slots.clone();
                                                cached_fanatec = b.snapshot();
                                                cached_fanatec.slots = saved_slots;
                                                fanatec_updated = true;
                                            }
                                        }
                                    }
                                }
                                FanatecWriteCmd::CopySlot { from_slot, to_slot } => {
                                    #[cfg(windows)]
                                    match fanatec_hid.copy_slot(*from_slot, *to_slot) {
                                        Ok(slot) => {
                                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                                            last_msg = Some(format!(
                                                "Copied {} → {} (FF {}% · BRF {}% · NDP {}%) ✓",
                                                crate::backend::fanatec_hid_tuning::slot_index_to_label(*from_slot),
                                                slot.label,
                                                slot.ff,
                                                slot.brf,
                                                slot.ndp
                                            ));
                                            fanatec_updated = true;
                                        }
                                        Err(e) => last_msg = Some(e),
                                    }
                                }
                                FanatecWriteCmd::SetParam { offset, value, label, .. } => {
                                    #[cfg(windows)]
                                    let hid_res = if fanatec_hid.is_available() {
                                        let cur_idx = cached_fanatec.setup_index.clamp(1, 6);
                                        Some(fanatec_hid.write_slot_param(cur_idx, *offset, *value, label))
                                    } else {
                                        None
                                    };
                                    #[cfg(not(windows))]
                                    let hid_res: Option<Result<crate::backend::fanatec_hid_tuning::FanatecSlotTuning, String>> = None;

                                    match hid_res {
                                        Some(Ok(slot)) => {
                                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                                            last_msg = Some(format!("Fanatec {} · {label} updated ✓", slot.label));
                                            fanatec_updated = true;
                                        }
                                        _ => {
                                            if let Some(b) = &fanatec_bridge {
                                                match b.apply_write(&cmd) {
                                                    Ok(m) => last_msg = Some(m),
                                                    Err(e) => last_msg = Some(e),
                                                }
                                                let saved_slots = cached_fanatec.slots.clone();
                                                cached_fanatec = b.snapshot();
                                                cached_fanatec.slots = saved_slots;
                                                fanatec_updated = true;
                                            }
                                        }
                                    }
                                }
                                FanatecWriteCmd::SetRawByte { offset, value, label } => {
                                    #[cfg(windows)]
                                    let hid_res = if fanatec_hid.is_available() {
                                        let cur_idx = cached_fanatec.setup_index.clamp(1, 6);
                                        Some(fanatec_hid.write_slot_param(cur_idx, *offset, *value as i32, label))
                                    } else {
                                        None
                                    };
                                    #[cfg(not(windows))]
                                    let hid_res: Option<Result<crate::backend::fanatec_hid_tuning::FanatecSlotTuning, String>> = None;

                                    match hid_res {
                                        Some(Ok(slot)) => {
                                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                                            last_msg = Some(format!("Fanatec {} · {label} → {value} ✓", slot.label));
                                            fanatec_updated = true;
                                        }
                                        _ => {
                                            if let Some(b) = &fanatec_bridge {
                                                match b.apply_write(&cmd) {
                                                    Ok(m) => last_msg = Some(m),
                                                    Err(e) => last_msg = Some(e),
                                                }
                                                let saved_slots = cached_fanatec.slots.clone();
                                                cached_fanatec = b.snapshot();
                                                cached_fanatec.slots = saved_slots;
                                                fanatec_updated = true;
                                            }
                                        }
                                    }
                                }
                                FanatecWriteCmd::ResetDefaults => {
                                    if let Some(b) = &fanatec_bridge {
                                        match b.apply_write(&cmd) {
                                            Ok(m) => last_msg = Some(m),
                                            Err(e) => last_msg = Some(e),
                                        }
                                        cached_fanatec = b.snapshot();
                                        #[cfg(windows)]
                                        if let Some(slot) = fanatec_hid.read_active_slot() {
                                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                                        }
                                        fanatec_updated = true;
                                    } else {
                                        last_msg = Some("Fanatec SDK DLL not loaded".into());
                                    }
                                }
                            }
                        }
                        if let Some(msg) = last_msg {
                            snap.write().last_toast = Some(msg);
                        }
                    } else if in_game_paused
                        && now_loop.duration_since(last_fanatec_fast)
                            >= std::time::Duration::from_millis(190)
                    {
                        last_fanatec_fast = now_loop;
                        // Lightweight ~5Hz Fanatec HID tuning check while in-game (~0.0% CPU, live FFB OSD!)
                        #[cfg(windows)]
                        if let Some(slot) = fanatec_hid.read_active_slot() {
                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                            fanatec_updated = true;
                        } else if let Some(b) = &fanatec_bridge {
                            if b.poll_tuning_into(&mut cached_fanatec) {
                                fanatec_updated = true;
                            }
                        }
                        #[cfg(not(windows))]
                        if let Some(b) = &fanatec_bridge {
                            if b.poll_tuning_into(&mut cached_fanatec) {
                                fanatec_updated = true;
                            }
                        }
                    } else if !in_game_paused
                        && now_loop.duration_since(last_fanatec_full)
                            >= std::time::Duration::from_secs(2)
                    {
                        last_fanatec_full = now_loop;
                        last_fanatec_fast = now_loop;
                        if let Some(b) = &fanatec_bridge {
                            cached_fanatec = b.snapshot();
                        }
                        #[cfg(windows)]
                        if let Some(slot) = fanatec_hid.read_active_slot() {
                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                        }
                        fanatec_updated = true;
                    } else if !in_game_paused
                        && now_loop.duration_since(last_fanatec_fast)
                            >= std::time::Duration::from_millis(190)
                    {
                        last_fanatec_fast = now_loop;
                        #[cfg(windows)]
                        if let Some(slot) = fanatec_hid.read_active_slot() {
                            cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                            fanatec_updated = true;
                        } else if let Some(b) = &fanatec_bridge {
                            if b.poll_tuning_into(&mut cached_fanatec) {
                                fanatec_updated = true;
                            }
                        }
                    }

                    // Active Childsafe FFB Lock enforcement (<= 1.0 Nm):
                    // Even if someone switches Fanatec slots or turns wheel tuning dials in-game,
                    // immediately clamp FF back to <= cap_ff (e.g. 4% on 25 Nm DD2 = 1.0 Nm)!
                    {
                        let cs = sets.read().childsafe.clone();
                        if cs.enabled && cached_fanatec.connected {
                            let cap_ff = cs.max_ff_pct_for_base(cached_fanatec.max_torque_nm);
                            if cached_fanatec.ff > cap_ff {
                                let cur_idx = cached_fanatec.setup_index.clamp(1, 6);
                                #[cfg(windows)]
                                let clamped = if fanatec_hid.is_available() {
                                    fanatec_hid
                                        .write_slot_param(cur_idx, 2, cap_ff as i32, "FF (Childsafe)")
                                        .ok()
                                } else {
                                    None
                                };
                                #[cfg(not(windows))]
                                let clamped: Option<crate::backend::fanatec_hid_tuning::FanatecSlotTuning> = None;

                                if let Some(slot) = clamped {
                                    cached_fanatec.apply_hid_slot(&slot, fanatec_hid.slots_cache.clone());
                                } else if let Some(b) = &fanatec_bridge {
                                    let _ = b.apply_write(&FanatecWriteCmd::SetParam {
                                        param_id: 0x02,
                                        offset: 2,
                                        value: cap_ff as i32,
                                        label: "FF (Childsafe)".into(),
                                    });
                                    cached_fanatec.ff = cap_ff;
                                }
                                fanatec_updated = true;
                                suppress_osd = true;
                                let osd_cfg = sets.read().osd.clone();
                                if osd_cfg.enabled {
                                    let mut st = osd_st.write();
                                    st.seq = st.seq.wrapping_add(1);
                                    st.current = Some(OsdNotification {
                                        id: st.seq,
                                        category: crate::backend::osd_watcher::OsdCategory::Fanatec,
                                        badge: "CHILDSAFE LOCK".into(),
                                        title: format!("FFB Clamped ≤ {:.1} Nm", cs.max_nm),
                                        value_text: format!("{cap_ff}%"),
                                        delta_text: Some("Safe torque guard enforced".into()),
                                        progress: Some(cap_ff as f32 / 100.0),
                                        muted: false,
                                        created_at: std::time::Instant::now(),
                                        duration_ms: osd_cfg.duration_ms,
                                    });
                                }
                            }
                        }
                    }

                    if fanatec_updated && !suppress_osd {
                        let osd_cfg = sets.read().osd.clone();
                        if osd_cfg.enabled && osd_cfg.show_fanatec {
                            if let Some(mut notif) = crate::backend::osd_watcher::diff_fanatec_tuning(
                                &prev_fanatec,
                                &cached_fanatec,
                                osd_cfg.duration_ms,
                            ) {
                                let mut st = osd_st.write();
                                st.seq = st.seq.wrapping_add(1);
                                notif.id = st.seq;
                                st.current = Some(notif);
                            }
                        }
                    }

                    let (hb_cfg, mouse_cfg) = {
                        let s = sets.read();
                        (s.handbrake.clone(), s.wheel_mouse.clone())
                    };

                    if in_game_paused && !mouse_cfg.enabled && did_initial_hw {
                        // Keep snapshot's Fanatec tuning fresh without polling DirectInput8 axes
                        if fanatec_updated {
                            snap.write().hardware.fanatec = cached_fanatec.clone();
                        }
                        std::thread::sleep(std::time::Duration::from_millis(180));
                        continue;
                    }
                    did_initial_hw = true;

                    let do_recal = *recal_flag.read();
                    if do_recal {
                        *recal_flag.write() = false;
                        hw_poller.recalibrate_rest();
                    }
                    let do_reset_btns = *reset_btns.read();
                    if do_reset_btns {
                        *reset_btns.write() = false;
                        hw_poller.reset_tested_buttons();
                    }

                    let hw = hw_poller.poll(&hb_cfg, &mouse_cfg, cached_fanatec.clone());

                    // Extract learn_target BEFORE if-let so RwLockReadGuard is dropped before write()!
                    let learn_opt: Option<u8> = *learn_tgt.read();
                    if let Some(target) = learn_opt {
                        if let Some(&btn) = hw.wheel_buttons.first() {
                            *learn_tgt.write() = None;
                            {
                                let mut s = sets.write();
                                if target == 1 {
                                    s.wheel_mouse.left_click_btn = btn;
                                } else {
                                    s.wheel_mouse.right_click_btn = btn;
                                }
                                s.save();
                            }
                            snap.write().last_toast = Some(format!(
                                "Bound Fanatec Wheel Button B{btn} to Mouse {}",
                                if target == 1 { "Left Click" } else { "Right Click" }
                            ));
                        }
                    }

                    // Publish UI hardware snapshot at ~50Hz (or immediately on Fanatec update / button learn)
                    if fanatec_updated
                        || learn_opt.is_some()
                        || now_loop.duration_since(last_hw_publish)
                            >= std::time::Duration::from_millis(20)
                    {
                        last_hw_publish = now_loop;
                        let sample = TelemetrySample {
                            steer_norm: (hw.steer_deg / 180.0).clamp(-1.0, 1.0),
                            throttle: (hw.throttle_pct / 100.0).clamp(0.0, 1.0),
                            brake: (hw.brake_pct / 100.0).clamp(0.0, 1.0),
                            clutch: (hw.clutch_pct / 100.0).clamp(0.0, 1.0),
                            ffb_load: ((hw.fanatec.ff as f32 / 100.0)
                                * (0.28 + 0.72 * (hw.steer_deg.abs() / 90.0).min(1.0)))
                            .clamp(0.0, 1.0),
                        };
                        let mut w = snap.write();
                        w.hardware = hw;
                        if w.telemetry_history.len() >= 96 {
                            w.telemetry_history.pop_front();
                        }
                        w.telemetry_history.push_back(sample);
                    }

                    // Run at 4ms (~240Hz!) when Rigmaster wheel mouse emulation is active for silky
                    // 240Hz cursor glide; otherwise 25ms (~40Hz) for crisp hardware telemetry.
                    std::thread::sleep(std::time::Duration::from_millis(if mouse_cfg.enabled {
                        4
                    } else {
                        25
                    }));
                }
            });
        }

        // Compliance checks thread (Displays, Config Timeline, SimHub, Marvin, Companion Apps):
        // Pauses cleanly during in-game sessions once initial scan is done, and resumes immediately on exit!
        {
            let snap = snapshot.clone();
            let sets = settings.clone();
            let paused_flg = game_paused_flag.clone();
            std::thread::spawn(move || {
                let mut did_initial_scan = false;
                let mut was_paused = false;
                loop {
                    let is_paused = paused_flg.load(Ordering::Relaxed);
                    if did_initial_scan && is_paused {
                        was_paused = true;
                        std::thread::sleep(std::time::Duration::from_millis(600));
                        continue;
                    }
                    if was_paused && !is_paused {
                        was_paused = false;
                    }

                    let disp_prof = sets.read().active_display_profile.clone();
                    let displays = crate::backend::nvidia_surround::build_compliance_report(disp_prof.as_deref());
                    snap.write().displays = displays;

                    let timeline = crate::backend::config_timeline::scan_and_update_timeline();
                    let simhub = crate::backend::simhub::load_simhub_snapshot(&timeline);
                    {
                        let mut w = snap.write();
                        w.timeline = timeline;
                        w.simhub = simhub;
                    }

                    let marvin = crate::backend::marvin_ffb::load_marvin_snapshot();
                    let vr = crate::backend::vr_runtime::scan_vr_environment();
                    {
                        let mut w = snap.write();
                        w.marvin = marvin;
                        w.vr = vr;
                    }

                    did_initial_scan = true;
                    std::thread::sleep(std::time::Duration::from_secs(3));
                }
            });
        }

        // Always-on lightweight Audio / Headset / SteelSeries Sonar monitor (runs in-game for live OSD & auto-fallback!):
        // Only pauses TCP server pings while in-game.
        {
            let snap = snapshot.clone();
            let sets = settings.clone();
            let osd_st = osd_state.clone();
            let override_st = sonar_override_state.clone();
            let paused_flg = game_paused_flag.clone();
            std::thread::spawn(move || {
                let mut sys_mon = crate::backend::system_health::SystemHealthMonitor::new();
                let mut prev_sonar_routes: Vec<(String, String, bool)> = Vec::new();
                let mut prev_headset_online: Option<bool> = None;
                let mut alerted_low_periph: std::collections::HashSet<String> =
                    std::collections::HashSet::new();
                let mut tick: u64 = 0;
                loop {
                    let osd_cfg = sets.read().osd.clone();
                    let headset_batt = crate::backend::headset_battery::poll_headset_battery();
                    if headset_batt.detected {
                        if osd_cfg.enabled && osd_cfg.show_audio_device {
                            if let Some(mut notif) =
                                crate::backend::osd_watcher::diff_headset_connection(
                                    prev_headset_online,
                                    headset_batt.headset_online,
                                    &headset_batt.model,
                                    headset_batt.headset_pct,
                                    osd_cfg.duration_ms,
                                )
                            {
                                let mut st = osd_st.write();
                                st.seq = st.seq.wrapping_add(1);
                                notif.id = st.seq;
                                st.current = Some(notif);
                            }
                        }
                        prev_headset_online = Some(headset_batt.headset_online);
                    }
                    snap.write().headset_battery = headset_batt;

                    let mut sonar = crate::backend::audio_sonar::check_sonar_status();

                    // Safely auto-seed initial baseline volumes on first run so Aux & Media volume
                    // compliance starts active immediately without ever blasting current volumes.
                    if sonar.healthy() && !sonar.channels.is_empty() {
                        let need_init = !sets.read().sonar_auto_route.volumes_initialized;
                        if need_init {
                            let mut s = sets.write();
                            s.sonar_auto_route.ensure_all_channels();
                            for ch in &sonar.channels {
                                if let Some(pct) = ch.volume_pct {
                                    let pol = s.sonar_auto_route.policy_mut(&ch.id);
                                    if pol.target_volume_pct.is_none() {
                                        pol.target_volume_pct = Some(pct);
                                        pol.target_muted = ch.muted.unwrap_or(false);
                                    }
                                }
                            }
                            s.sonar_auto_route.volumes_initialized = true;
                            s.save();
                        }
                    }

                    // Evaluate per-channel device & volume compliance across Gaming, Chat, Media, Aux
                    let (auto_cfg, osd_cfg) = {
                        let s = sets.read();
                        (s.sonar_auto_route.clone(), s.osd.clone())
                    };
                    let hb = snap.read().headset_battery.clone();
                    crate::backend::audio_sonar::evaluate_sonar_compliance(
                        &mut sonar,
                        &auto_cfg,
                        hb.detected,
                        hb.headset_online,
                    );

                    // Auto-Fix Sound Devices & Volumes (Takes Over SteelSeries GG Backup Switching!)
                    if auto_cfg.enabled && sonar.healthy() && !sonar.channels_compliant() {
                        let override_active = if auto_cfg.override_gg_backup_switch {
                            // In full GG Backup-Switch Takeover mode, honor temporary manual button clicks
                            // only until headset power state changes
                            let mut ov = override_st.write();
                            if let Some(ov_online) = *ov {
                                if ov_online != hb.headset_online {
                                    *ov = None;
                                    false
                                } else {
                                    true
                                }
                            } else {
                                false
                            }
                        } else {
                            false
                        };

                        if !override_active {
                            if let Ok((fresh_sonar, actions)) =
                                crate::backend::audio_sonar::apply_sonar_compliance(
                                    &auto_cfg,
                                    hb.detected,
                                    hb.headset_online,
                                )
                            {
                                sonar = fresh_sonar;
                                if !actions.is_empty() {
                                    let summary = actions.join(" · ");
                                    snap.write().last_toast = Some(format!("Sonar Auto-Fix: {summary}"));
                                    if osd_cfg.enabled && osd_cfg.show_audio_device {
                                        let mut st = osd_st.write();
                                        st.seq = st.seq.wrapping_add(1);
                                        let badge = if hb.detected && hb.headset_online {
                                            "SONAR · AUTO HEADSET"
                                        } else {
                                            "SONAR · LOCKED FALLBACK"
                                        };
                                        let title = sonar
                                            .active_game_device_name
                                            .clone()
                                            .unwrap_or_else(|| sonar.expected_route_summary.clone());
                                        let val_txt = if hb.detected && hb.headset_online {
                                            hb.headset_pct
                                                .map(|p| format!("{p}%"))
                                                .unwrap_or_else(|| "HEADSET".into())
                                        } else {
                                            "FIXED".into()
                                        };
                                        st.current = Some(OsdNotification {
                                            id: st.seq,
                                            category: crate::backend::osd_watcher::OsdCategory::AudioDevice,
                                            badge: badge.into(),
                                            title,
                                            value_text: val_txt,
                                            delta_text: Some(summary),
                                            progress: if hb.detected && hb.headset_online {
                                                hb.headset_pct.map(|p| (p as f32 / 100.0).clamp(0.0, 1.0))
                                            } else {
                                                None
                                            },
                                            muted: false,
                                            created_at: std::time::Instant::now(),
                                            duration_ms: osd_cfg.duration_ms,
                                        });
                                    }
                                    prev_sonar_routes = sonar.routing_summary.clone();
                                }
                            }
                        }
                    }

                    if !sonar.routing_summary.is_empty() {
                        if osd_cfg.enabled && osd_cfg.show_audio_device {
                            if let Some(mut notif) = crate::backend::osd_watcher::diff_sonar_routing(
                                &prev_sonar_routes,
                                &sonar.routing_summary,
                                osd_cfg.duration_ms,
                            ) {
                                let mut st = osd_st.write();
                                st.seq = st.seq.wrapping_add(1);
                                notif.id = st.seq;
                                st.current = Some(notif);
                            }
                        }
                        prev_sonar_routes = sonar.routing_summary.clone();
                    }
                    snap.write().sonar = sonar;

                    // Poll wireless keyboard, mouse, and controller battery levels every ~10s (tick % 5 == 0)
                    if tick % 5 == 0 {
                        let (check_batt, low_thresh, osd_cfg_b) = {
                            let s = sets.read();
                            (s.check_peripheral_batteries, s.peripheral_low_battery_pct, s.osd.clone())
                        };
                        let periph = peripherals_battery::poll_peripheral_batteries(low_thresh);
                        if check_batt && osd_cfg_b.enabled {
                            for low_dev in periph.low_devices() {
                                if alerted_low_periph.insert(low_dev.id.clone()) {
                                    let pct = low_dev.battery_pct.unwrap_or(0);
                                    let mut st = osd_st.write();
                                    st.seq = st.seq.wrapping_add(1);
                                    st.current = Some(OsdNotification {
                                        id: st.seq,
                                        category: crate::backend::osd_watcher::OsdCategory::AudioDevice,
                                        badge: "LOW BATTERY".into(),
                                        title: low_dev.name.clone(),
                                        value_text: format!("{pct}%"),
                                        delta_text: Some(format!("{} ≤ {}% threshold", low_dev.kind.label(), low_thresh)),
                                        progress: Some(pct as f32 / 100.0),
                                        muted: false,
                                        created_at: std::time::Instant::now(),
                                        duration_ms: osd_cfg_b.duration_ms.max(3500),
                                    });
                                }
                            }
                        }
                        snap.write().peripherals_battery = periph;
                    }

                    // Keep companion app liveness (Racelab :8080/hung, SimHub, Marvin, custom apps like Crew Chief) fresh
                    // even while in-game, while pausing TCP server pings during races.
                    if tick % 2 == 0 {
                        let include_pings = tick % 6 == 0 && !paused_flg.load(Ordering::Relaxed);
                        let (global_checks, custom_apps) = {
                            let s = sets.read();
                            (s.global_app_checks.clone(), s.custom_apps.clone())
                        };
                        let mut sys_snap = sys_mon.poll(include_pings, &global_checks, &custom_apps);
                        let mut w = snap.write();
                        if !include_pings {
                            sys_snap.pings = w.system.pings.clone();
                        }
                        w.system = sys_snap;
                    }
                    tick = tick.wrapping_add(1);

                    std::thread::sleep(std::time::Duration::from_secs(2));
                }
            });
        }

        // Game-Aware Always-On-Top & Auto-Pause Watchdog thread (2.0s lightweight PID scan)
        {
            let snap = snapshot.clone();
            let sets = settings.clone();
            let hud_flg = hud_open_flag.clone();
            let paused_flg = game_paused_flag.clone();
            let launch_req = pending_launch_sim.clone();
            let led_preview = rev_led_preview.clone();
            std::thread::spawn(move || {
                let mut wd = crate::backend::game_watchdog::GameWatchdog::new();
                let mut was_running = false;
                let mut idle_led_ticks = 0u32;
                loop {
                    if let Some(sim_name) = launch_req.write().take() {
                        wd.notify_launching(sim_name);
                    }
                    let hud_open = hud_flg.load(Ordering::Relaxed);
                    let wd_snap = wd.poll(hud_open);
                    let pause_enabled = sets.read().bigscreen_pause_on_game;
                    let is_paused = pause_enabled && wd_snap.phase.is_paused();
                    paused_flg.store(is_paused, Ordering::Relaxed);

                    let now_running = wd_snap.phase.is_game_running();
                    if now_running && !was_running {
                        idle_led_ticks = 0;
                        // Optional Auto-Stealth when a sim launches
                        if sets.read().auto_stealth_on_game {
                            let _ = social_status::set_steam_status(SteamStatus::Invisible);
                            let _ = social_status::set_discord_status(DiscordStatus::Offline);
                            let mut w = snap.write();
                            w.social.steam_status = SteamStatus::Invisible;
                            w.social.discord_status = DiscordStatus::Offline;
                            w.social.stealth_active = true;
                        }
                    } else if !now_running && was_running {
                        idle_led_ticks = 0;
                        if sets.read().auto_stealth_on_game {
                            let _ = social_status::set_steam_status(SteamStatus::Online);
                            let _ = social_status::set_discord_status(DiscordStatus::Online);
                            let mut w = snap.write();
                            w.social.steam_status = SteamStatus::Online;
                            w.social.discord_status = DiscordStatus::Online;
                            w.social.stealth_active = false;
                        }
                        // Immediately kill any stuck/lingering Fanatec RevLEDs & FlagLEDs on game exit
                        if sets.read().fanatec_kill_leds_idle && !led_preview.read().test_running {
                            let lp = led_preview.clone();
                            std::thread::spawn(move || {
                                let _ = crate::backend::fanatec_hid_tuning::unfreeze_reset_fanatec_leds(&lp);
                                std::thread::sleep(std::time::Duration::from_millis(1400));
                                if !lp.read().test_running {
                                    let _ = crate::backend::fanatec_hid_tuning::clear_all_fanatec_leds();
                                }
                            });
                        }
                    } else if !now_running {
                        // Gentle periodic idle LED kill so frozen Fanatec App / SimHub LEDs stay off when not racing
                        if sets.read().fanatec_kill_leds_idle && !led_preview.read().test_running {
                            if idle_led_ticks % 4 == 0 {
                                std::thread::spawn(|| {
                                    let _ = crate::backend::fanatec_hid_tuning::clear_all_fanatec_leds();
                                });
                            }
                            idle_led_ticks = idle_led_ticks.wrapping_add(1);
                        }
                    }
                    was_running = now_running;

                    snap.write().watchdog = wd_snap;
                    std::thread::sleep(std::time::Duration::from_millis(if now_running { 2500 } else { 1500 }));
                }
            });
        }

        // Dedicated 100ms Windows Core Audio volume & device switch OSD watcher
        #[cfg(windows)]
        {
            let sets = settings.clone();
            let osd_st = osd_state.clone();
            std::thread::spawn(move || {
                let mut watcher = crate::backend::osd_watcher::VolumeDeviceWatcher::new();
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    let osd_cfg = sets.read().osd.clone();
                    if let Some(mut notif) = watcher.poll(osd_cfg.duration_ms) {
                        let allowed = match notif.category {
                            crate::backend::osd_watcher::OsdCategory::AudioDevice => {
                                osd_cfg.enabled && osd_cfg.show_audio_device
                            }
                            _ => osd_cfg.enabled && osd_cfg.show_volume,
                        };
                        if allowed {
                            let mut st = osd_st.write();
                            st.seq = st.seq.wrapping_add(1);
                            notif.id = st.seq;
                            st.current = Some(notif);
                        }
                    }
                }
            });
        }

        // Dedicated 500ms Big Screen Idle Dimming, Physical Monitor DPMS Power-Off & Keep-Unlocked watcher
        // + Automatic Daily (30-day rolling) & On-Change Rigmaster Snapshot sync in `Documents\RigMaster`
        {
            let snap = snapshot.clone();
            let sets = settings.clone();
            let bs_flg = big_screen_active_flag.clone();
            let man_cmd = manual_screen_power_cmd.clone();
            std::thread::spawn(move || {
                let mut mgr = ScreenPowerManager::new();
                // Ensure today's daily snapshot and initial baseline exist immediately on startup
                if let Ok(val) = serde_json::to_value(&*sets.read()) {
                    let _ = app_snapshots::ensure_daily_snapshot(&val);
                    let _ = app_snapshots::record_change_snapshot(&val, None);
                }
                let mut last_snap_gen = 0u64;
                let mut daily_tick = 0u32;
                loop {
                    if let Some((phase, power_off)) = man_cmd.write().take() {
                        if phase == ScreenIdlePhase::Active {
                            mgr.wake_now();
                        } else {
                            mgr.trigger_manual_phase(phase, power_off);
                        }
                    }

                    // Check once per hour (7200 * 500ms) for midnight rollover daily backup
                    daily_tick = daily_tick.wrapping_add(1);
                    if daily_tick % 7200 == 0 {
                        if let Ok(val) = serde_json::to_value(&*sets.read()) {
                            let _ = app_snapshots::ensure_daily_snapshot(&val);
                        }
                    }
                    let cur_gen = app_snapshots::snapshot_generation();
                    if cur_gen != last_snap_gen {
                        last_snap_gen = cur_gen;
                        let inv = app_snapshots::scan_snapshots();
                        snap.write().app_snapshots = inv;
                    }

                    let cfg = sets.read().bigscreen_display.clone();
                    let bs_active = bs_flg.load(Ordering::Relaxed);
                    let (game_running, steer_deg, thr, brk, clu, hb, any_btn) = {
                        let s = snap.read();
                        let h = &s.hardware;
                        (
                            s.watchdog.phase.is_game_running(),
                            h.steer_deg,
                            h.throttle_pct,
                            h.brake_pct,
                            h.clutch_pct,
                            h.moza_hb_out * 100.0,
                            !h.wheel_buttons.is_empty() || !h.moza_shifter_buttons.is_empty(),
                        )
                    };

                    let power_snap =
                        mgr.poll(&cfg, bs_active, game_running, steer_deg, thr, brk, clu, hb, any_btn);
                    snap.write().screen_power = power_snap;
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            });
        }

        backend
    }

    pub fn set_big_screen_active(&self, active: bool) {
        self.big_screen_active_flag.store(active, Ordering::Relaxed);
        if active {
            self.wake_screen_now();
        }
    }

    pub fn wake_screen_now(&self) {
        *self.manual_screen_power_cmd.write() = Some((ScreenIdlePhase::Active, false));
    }

    pub fn trigger_manual_screen_phase(&self, phase: ScreenIdlePhase, power_off: bool) {
        *self.manual_screen_power_cmd.write() = Some((phase, power_off));
    }

    pub fn take_manual_app_snapshot(&self, label: Option<&str>) {
        let res = serde_json::to_value(&*self.settings.read())
            .map_err(|e| e.to_string())
            .and_then(|v| app_snapshots::create_manual_snapshot(&v, label));
        match res {
            Ok(entry) => {
                self.snapshot.write().app_snapshots = app_snapshots::scan_snapshots();
                self.set_toast(format!(
                    "Saved Rigmaster snapshot ({}) in Documents\\RigMaster ✓",
                    entry.id
                ));
            }
            Err(e) => self.set_toast(format!("Snapshot failed: {e}")),
        }
    }

    pub fn restore_app_snapshot(&self, id: &str) {
        match app_snapshots::load_snapshot_by_id(id) {
            Ok(rec) => {
                match serde_json::from_value::<PersistedSettings>(rec.settings.clone()) {
                    Ok(mut restored) => {
                        restored.game_profiles.normalize();
                        // Save pre-restore safety backup before rolling back
                        if let Ok(cur_val) = serde_json::to_value(&*self.settings.read()) {
                            let _ = app_snapshots::record_change_snapshot(
                                &cur_val,
                                Some(&format!(
                                    "Pre-restore safety backup (before rolling back to {id})"
                                )),
                            );
                        }
                        {
                            let mut w = self.settings.write();
                            *w = restored.clone();
                            w.save_with_note(&format!("Restored full Rigmaster snapshot: {id}"));
                        }
                        crate::theme::apply_brand_theme(&restored.brand);
                        self.snapshot.write().app_snapshots = app_snapshots::scan_snapshots();
                        self.force_refresh_slow();
                        self.set_toast(format!(
                            "Restored full Rigmaster config from {} ({}) ✓",
                            rec.created_at,
                            rec.kind.label()
                        ));
                    }
                    Err(e) => self.set_toast(format!("Invalid snapshot JSON: {e}")),
                }
            }
            Err(e) => self.set_toast(e),
        }
    }

    pub fn delete_app_snapshot(&self, id: &str) {
        match app_snapshots::delete_snapshot_by_id(id) {
            Ok(msg) => {
                self.snapshot.write().app_snapshots = app_snapshots::scan_snapshots();
                self.set_toast(format!("{msg} ✓"));
            }
            Err(e) => self.set_toast(e),
        }
    }

    pub fn open_app_snapshots_folder(&self) {
        let dir = app_snapshots::snapshot_root();
        let _ = std::fs::create_dir_all(&dir);
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
        }
    }

    pub fn push_osd(&self, mut notif: OsdNotification) {
        let mut st = self.osd_state.write();
        st.seq = st.seq.wrapping_add(1);
        notif.id = st.seq;
        st.current = Some(notif);
    }

    /// Returns `(notification, fade_alpha_0_to_1)` while the OSD should remain visible,
    /// or `None` once its duration + 350ms fade-out has elapsed.
    pub fn active_osd(&self) -> Option<(OsdNotification, f32)> {
        let notif = self.osd_state.read().current.clone()?;
        let elapsed_ms = notif.created_at.elapsed().as_millis() as u64;
        let hold_ms = notif.duration_ms.max(800);
        let fade_ms = 350u64;
        if elapsed_ms <= hold_ms {
            Some((notif, 1.0))
        } else if elapsed_ms < hold_ms + fade_ms {
            let rem = (hold_ms + fade_ms - elapsed_ms) as f32 / fade_ms as f32;
            Some((notif, rem.clamp(0.0, 1.0)))
        } else {
            None
        }
    }

    pub fn trigger_test_fanatec_osd(&self) {
        let dur = self.settings.read().osd.duration_ms;
        self.push_osd(OsdNotification::sample_fanatec(dur));
    }

    pub fn trigger_test_volume_osd(&self) {
        let dur = self.settings.read().osd.duration_ms;
        let dev = self.snapshot.read().audio_meter.device_name.clone();
        self.push_osd(OsdNotification::sample_volume(&dev, dur));
    }

    pub fn trigger_test_audio_device_osd(&self) {
        let dur = self.settings.read().osd.duration_ms;
        let dev = self.snapshot.read().audio_meter.device_name.clone();
        self.push_osd(OsdNotification::sample_audio_device(&dev, dur));
    }

    pub fn request_sonar_route_headset(&self) {
        let cfg = self.settings.read().sonar_auto_route.clone();
        let hb = self.snapshot.read().headset_battery.clone();
        *self.sonar_override_state.write() = None;
        let snap = self.snapshot.clone();
        std::thread::spawn(move || {
            let target = cfg
                .headset_device_id
                .clone()
                .or_else(|| cfg.headset_device_name.clone())
                .unwrap_or_else(|| cfg.primary_headset_match.clone());
            let msg = match crate::backend::audio_sonar::reroute_sonar_to_device(&target) {
                Ok(m) => m,
                Err(e) => e,
            };
            let mut sonar = crate::backend::audio_sonar::check_sonar_status();
            crate::backend::audio_sonar::evaluate_sonar_compliance(
                &mut sonar,
                &cfg,
                hb.detected,
                hb.headset_online,
            );
            let mut w = snap.write();
            w.sonar = sonar;
            w.last_toast = Some(msg);
        });
    }

    pub fn request_sonar_route_speakers(&self) {
        let cfg = self.settings.read().sonar_auto_route.clone();
        let hb = self.snapshot.read().headset_battery.clone();
        *self.sonar_override_state.write() = Some(hb.headset_online);
        let snap = self.snapshot.clone();
        std::thread::spawn(move || {
            let msg = match crate::backend::audio_sonar::reroute_sonar_to_fallback_cfg(&cfg) {
                Ok(m) => m,
                Err(e) => e,
            };
            let mut sonar = crate::backend::audio_sonar::check_sonar_status();
            crate::backend::audio_sonar::evaluate_sonar_compliance(
                &mut sonar,
                &cfg,
                hb.detected,
                hb.headset_online,
            );
            let mut w = snap.write();
            w.sonar = sonar;
            w.last_toast = Some(msg);
        });
    }

    /// Immediately enforces all checked Sonar channels (`Gaming`, `Chat`, `Media`, `Aux`) for
    /// active device (Headset ON → Headset; Headset OFF → Locked Fallback) and target volumes.
    pub fn request_sonar_apply_compliance(&self) {
        let cfg = self.settings.read().sonar_auto_route.clone();
        let hb = self.snapshot.read().headset_battery.clone();
        *self.sonar_override_state.write() = None;
        let snap = self.snapshot.clone();
        std::thread::spawn(move || {
            match crate::backend::audio_sonar::apply_sonar_compliance(
                &cfg,
                hb.detected,
                hb.headset_online,
            ) {
                Ok((fresh, actions)) => {
                    let msg = if actions.is_empty() {
                        "All checked Sonar channels already compliant ✓".into()
                    } else {
                        format!("Sonar fixed: {}", actions.join(" · "))
                    };
                    let mut w = snap.write();
                    w.sonar = fresh;
                    w.last_toast = Some(msg);
                }
                Err(e) => {
                    snap.write().last_toast = Some(e);
                }
            }
        });
    }

    /// Snapshots all 4 live Sonar channel volumes & mute states as the compliant baseline targets.
    pub fn capture_current_sonar_volumes(&self) {
        let channels = self.snapshot.read().sonar.channels.clone();
        if channels.is_empty() {
            self.set_toast("No live Sonar channels detected yet");
            return;
        }
        let mut captured = Vec::new();
        {
            let mut s = self.settings.write();
            s.sonar_auto_route.ensure_all_channels();
            for ch in &channels {
                if let Some(pct) = ch.volume_pct {
                    let pol = s.sonar_auto_route.policy_mut(&ch.id);
                    pol.target_volume_pct = Some(pct);
                    pol.target_muted = ch.muted.unwrap_or(false);
                    captured.push(format!("{} {pct}%", ch.label));
                }
            }
            s.sonar_auto_route.volumes_initialized = true;
            s.save_with_note("Captured Sonar channel volume baseline");
        }
        // Re-evaluate immediately in snapshot
        let cfg = self.settings.read().sonar_auto_route.clone();
        let hb = self.snapshot.read().headset_battery.clone();
        {
            let mut w = self.snapshot.write();
            crate::backend::audio_sonar::evaluate_sonar_compliance(
                &mut w.sonar,
                &cfg,
                hb.detected,
                hb.headset_online,
            );
            w.last_toast = Some(format!("Captured Sonar targets: {}", captured.join(" · ")));
        }
    }

    /// Re-evaluates Sonar compliance in-memory right after a settings edit (instant UI feedback!).
    pub fn reevaluate_sonar_now(&self) {
        let cfg = self.settings.read().sonar_auto_route.clone();
        let hb = self.snapshot.read().headset_battery.clone();
        let mut w = self.snapshot.write();
        crate::backend::audio_sonar::evaluate_sonar_compliance(
            &mut w.sonar,
            &cfg,
            hb.detected,
            hb.headset_online,
        );
    }

    /// Sets a single Sonar channel's live volume & mute and updates its target baseline.
    pub fn request_sonar_set_channel_volume(&self, channel_id: String, volume_pct: u8, muted: bool) {
        let cfg = {
            let mut s = self.settings.write();
            let pol = s.sonar_auto_route.policy_mut(&channel_id);
            pol.target_volume_pct = Some(volume_pct);
            pol.target_muted = muted;
            s.save();
            s.sonar_auto_route.clone()
        };
        let hb = self.snapshot.read().headset_battery.clone();
        let snap = self.snapshot.clone();
        std::thread::spawn(move || {
            let msg = match crate::backend::audio_sonar::set_sonar_channel_volume(&channel_id, volume_pct, muted) {
                Ok(m) => m,
                Err(e) => e,
            };
            let mut sonar = crate::backend::audio_sonar::check_sonar_status();
            crate::backend::audio_sonar::evaluate_sonar_compliance(
                &mut sonar,
                &cfg,
                hb.detected,
                hb.headset_online,
            );
            let mut w = snap.write();
            w.sonar = sonar;
            w.last_toast = Some(msg);
        });
    }

    pub fn rescan_installer(&self) {
        let inst = self.installer.clone();
        std::thread::spawn(move || {
            let prev = inst.read().clone();
            let scanned = app_installer::scan_catalog(Some(&prev));
            *inst.write() = scanned;
        });
    }

    pub fn install_catalog_apps(&self, app_ids: Vec<String>) {
        let backend_clone = self.clone();
        match app_installer::start_install_batch(self.installer.clone(), app_ids, move || {
            backend_clone.force_refresh_slow();
        }) {
            Ok(msg) => self.set_toast(msg),
            Err(err) => self.set_toast(err),
        }
    }

    pub fn apply_and_save_brand(&self, brand: BrandThemeConfig) {
        crate::theme::apply_brand_theme(&brand);
        let mut s = self.settings.write();
        s.brand = brand;
        s.save();
    }

    pub fn export_theme_pack(&self) -> Result<String, String> {
        let cfg = self.settings.read().brand.clone();
        let path = paths::app_data_dir().join("rigmaster-theme-pack.json");
        let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())?;
        Ok(format!("Exported theme pack → {}", path.display()))
    }

    pub fn import_theme_pack(&self) -> Result<String, String> {
        let path = paths::app_data_dir().join("rigmaster-theme-pack.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|_| format!("Place theme JSON at {} first", path.display()))?;
        let cfg: BrandThemeConfig = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let name = cfg.brand_name.clone();
        self.apply_and_save_brand(cfg);
        Ok(format!("Imported theme pack ({name}) ✓"))
    }

    pub fn set_steam_status(&self, status: SteamStatus) {
        match social_status::set_steam_status(status) {
            Ok(msg) => {
                let mut w = self.snapshot.write();
                w.social.steam_status = status;
                w.social.stealth_active =
                    w.social.steam_status == SteamStatus::Invisible && w.social.discord_status == DiscordStatus::Offline;
                w.social.last_action = Some(msg.clone());
                w.last_toast = Some(msg);
            }
            Err(e) => self.set_toast(e),
        }
    }

    pub fn set_discord_status(&self, status: DiscordStatus) {
        match social_status::set_discord_status(status) {
            Ok(msg) => {
                let mut w = self.snapshot.write();
                w.social.discord_status = status;
                w.social.stealth_active =
                    w.social.steam_status == SteamStatus::Invisible && w.social.discord_status == DiscordStatus::Offline;
                w.social.last_action = Some(msg.clone());
                w.last_toast = Some(msg);
            }
            Err(e) => self.set_toast(e),
        }
    }

    pub fn toggle_stealth_mode(&self) {
        let enable = !self.snapshot.read().social.stealth_active;
        if enable {
            let _ = social_status::set_steam_status(SteamStatus::Invisible);
            let _ = social_status::set_discord_status(DiscordStatus::Offline);
            let mut w = self.snapshot.write();
            w.social.steam_status = SteamStatus::Invisible;
            w.social.discord_status = DiscordStatus::Offline;
            w.social.stealth_active = true;
            w.last_toast = Some("Stealth Race Mode ON · Steam Invisible + Discord Offline".into());
        } else {
            let _ = social_status::set_steam_status(SteamStatus::Online);
            let _ = social_status::set_discord_status(DiscordStatus::Online);
            let mut w = self.snapshot.write();
            w.social.steam_status = SteamStatus::Online;
            w.social.discord_status = DiscordStatus::Online;
            w.social.stealth_active = false;
            w.last_toast = Some("Stealth Race Mode OFF · Steam & Discord Online".into());
        }
    }

    pub fn rescan_vr_environment(&self) {
        let snap = self.snapshot.clone();
        self.set_toast("Scanning VR headsets & OpenXR / OpenVR / SteamVR runtimes…");
        std::thread::spawn(move || {
            let vr = crate::backend::vr_runtime::scan_vr_environment();
            let msg = if let Some(h) = &vr.headset_name {
                format!(
                    "VR Scan: {h} · OpenXR: {} · OpenVR: {} · SteamVR: {}",
                    if vr.openxr_available { &vr.openxr_runtime_name } else { "No" },
                    if vr.openvr_available { "Yes" } else { "No" },
                    if vr.steamvr_available { "Yes" } else { "No" },
                )
            } else {
                format!(
                    "VR Scan: No headset detected · OpenXR: {} · OpenVR: {} · SteamVR: {}",
                    if vr.openxr_available { &vr.openxr_runtime_name } else { "No" },
                    if vr.openvr_available { "Yes" } else { "No" },
                    if vr.steamvr_available { "Yes" } else { "No" },
                )
            };
            let mut w = snap.write();
            w.vr = vr;
            w.last_toast = Some(msg);
        });
    }

    pub fn launch_sim_entry(&self, sim: &SimGameEntry) {
        self.launch_sim_entry_with_mode(sim, None);
    }

    pub fn launch_sim_entry_with_mode(&self, sim: &SimGameEntry, force_vr: Option<bool>) {
        let prof_opt = {
            let s = self.settings.read();
            s.game_profiles.get(&sim.id).cloned()
        };
        if let Some(prof) = prof_opt {
            self.launch_sim_with_profile_struct(sim, &prof, force_vr);
        } else {
            let def = crate::backend::iracing_quickrace::GameProfileConfig::default_for(&sim.id);
            self.launch_sim_with_profile_struct(sim, &def, force_vr);
        }
    }

    pub fn launch_sim_profile(&self, profile_id: &str, force_vr: Option<bool>) {
        let prof_opt = {
            let s = self.settings.read();
            s.game_profiles.get_by_id(profile_id).cloned()
        };
        let Some(prof) = prof_opt else {
            self.set_toast("Game profile not found");
            return;
        };
        let sim_opt = self
            .snapshot
            .read()
            .watchdog
            .sims
            .iter()
            .find(|s| s.id == prof.sim_id)
            .cloned();
        if let Some(sim) = sim_opt {
            self.launch_sim_with_profile_struct(&sim, &prof, force_vr);
        }
    }

    pub fn set_snapshot_storage(&self, cfg: SnapshotStorageConfig) {
        app_snapshots::set_snapshot_storage_config(&cfg);
        {
            let mut s = self.settings.write();
            s.snapshot_storage = cfg.clone();
            s.save();
        }
        if let Ok(val) = serde_json::to_value(&*self.settings.read()) {
            let _ = app_snapshots::ensure_daily_snapshot(&val);
        }
        self.snapshot.write().app_snapshots = app_snapshots::scan_snapshots();
        self.set_toast(format!(
            "Rigmaster snapshot folder → {} ✓",
            cfg.resolved_dir().to_string_lossy()
        ));
    }

    pub fn set_global_app_check(&self, app_name: &str, enabled: bool) {
        {
            let mut s = self.settings.write();
            s.global_app_checks.insert(app_name.to_string(), enabled);
            s.save();
        }
        {
            let mut snap = self.snapshot.write();
            for a in &mut snap.system.apps {
                if a.name == app_name {
                    a.enabled = enabled;
                }
            }
        }
        self.set_toast(format!(
            "Global check for {app_name}: {}",
            if enabled { "ENABLED" } else { "IGNORED" }
        ));
    }

    /// Applies a Game Profile's per-game companion app policies (starting `RequireRunning` apps
    /// minimized and stopping `MustBeStopped` apps such as Marvin AIRA for non-iRacing sims).
    pub fn apply_game_profile_app_policies(
        &self,
        prof: &crate::backend::iracing_quickrace::GameProfileConfig,
    ) -> Vec<String> {
        use crate::backend::iracing_quickrace::AppProfilePolicy;
        let global_checks = self.settings.read().global_app_checks.clone();
        let apps = self.snapshot.read().system.apps.clone();
        let mut actions = Vec::new();

        for app in &apps {
            let global_on = global_checks
                .get(&app.name)
                .copied()
                .unwrap_or(app.enabled);
            let policy = prof.effective_app_policy(&app.name, global_on);
            match policy {
                AppProfilePolicy::MustBeStopped => {
                    if app.running {
                        if let Ok(msg) = crate::backend::system_health::stop_app(app) {
                            actions.push(msg);
                        }
                    }
                }
                AppProfilePolicy::RequireRunning => {
                    if !app.is_healthy() && !app.launch_path.is_empty() {
                        let _ = crate::backend::system_health::launch_app_minimized(
                            &app.launch_path,
                            &app.launch_args,
                            &app.kill_match,
                        );
                        actions.push(format!("Started {}", app.name));
                    }
                }
                AppProfilePolicy::Ignore | AppProfilePolicy::UseGlobal => {}
            }
        }
        actions
    }

    fn launch_sim_with_profile_struct(
        &self,
        sim: &SimGameEntry,
        prof: &crate::backend::iracing_quickrace::GameProfileConfig,
        force_vr: Option<bool>,
    ) {
        // 0. Active-game launch lock: NEVER allow launching another sim while one is already active!
        let active_sim_name = self
            .snapshot
            .read()
            .watchdog
            .phase
            .active_sim_name()
            .map(|s| s.to_string())
            .or_else(crate::backend::game_watchdog::detect_running_sim_now);
        if let Some(running) = active_sim_name {
            self.set_toast(format!(
                "🔒 Launch blocked: {running} is already active — exit it before launching {}",
                sim.name
            ));
            return;
        }

        let use_vr = force_vr.unwrap_or(prof.display_mode == DisplayOutputMode::Vr);

        // 0B. Enforce Per-Game Companion App Policies (e.g. stop Marvin AIRA for LMU/ACE/AMS2, start required apps)
        let app_notes = self.apply_game_profile_app_policies(prof);

        // 1. Apply Fanatec base tuning slot when Wheel/Base vendor is Fanatec
        if prof
            .rig_hardware
            .wheel_and_base
            .vendor
            .eq_ignore_ascii_case("Fanatec")
            && (1..=6).contains(&prof.default_dd2_slot)
        {
            self.request_fanatec_select_slot(prof.default_dd2_slot);
        }

        // 2. Apply Moza Handbrake curve preset if Handbrake vendor is Moza
        if prof
            .rig_hardware
            .handbrake
            .vendor
            .eq_ignore_ascii_case("Moza")
        {
            use crate::backend::hardware_inputs::CurvePreset;
            let want = match prof.rig_hardware.handbrake.profile_slot.to_lowercase().as_str() {
                s if s.contains("linear") => Some(CurvePreset::Linear),
                s if s.contains("s-curve") => Some(CurvePreset::SCurve),
                s if s.contains("rally") => Some(CurvePreset::RallyQuickBite),
                s if s.contains("prog") => Some(CurvePreset::Progressive),
                _ => None,
            };
            if let Some(preset) = want {
                let mut s = self.settings.write();
                s.handbrake.preset = preset;
                s.save();
            }
        }

        // 3. Reset launcher overlay dismissal & notify watchdog
        self.launcher_overlay_dismissed.store(false, Ordering::Relaxed);
        *self.pending_launch_sim.write() = Some(sim.name.clone());
        crate::backend::tray::set_main_window_topmost(false);

        let args = prof.effective_launch_args(Some(use_vr));
        let mode_lbl = if use_vr {
            format!("🥽 VR ({})", prof.vr_runtime.label())
        } else {
            "🖥 Normal Display".into()
        };
        let app_suffix = if app_notes.is_empty() {
            String::new()
        } else {
            format!(" · {}", app_notes.join(", "))
        };
        match crate::backend::game_watchdog::launch_sim_game_with_args(
            sim,
            prof.custom_launcher_path.as_deref(),
            if args.is_empty() { None } else { Some(args.as_str()) },
        ) {
            Ok(msg) => self.set_toast(format!(
                "[{} · {mode_lbl}{app_suffix}] {msg}",
                prof.profile_name
            )),
            Err(e) => self.set_toast(e),
        }
    }

    pub fn trigger_quick_ai_race(&self, sim_id: &str, source: Option<&str>) {
        let profile = {
            let s = self.settings.read();
            s.game_profiles
                .get(sim_id)
                .cloned()
                .unwrap_or_else(|| {
                    crate::backend::iracing_quickrace::GameProfileConfig::default_for(sim_id)
                })
        };
        self.trigger_quick_ai_race_profile_struct(profile, source);
    }

    pub fn trigger_quick_ai_race_for_profile(&self, profile_id: &str, source: Option<&str>) {
        let profile = {
            let s = self.settings.read();
            s.game_profiles.get_by_id(profile_id).cloned()
        };
        if let Some(p) = profile {
            self.trigger_quick_ai_race_profile_struct(p, source);
        }
    }

    fn trigger_quick_ai_race_profile_struct(
        &self,
        profile: crate::backend::iracing_quickrace::GameProfileConfig,
        source: Option<&str>,
    ) {
        if let Some(src) = source {
            self.set_toast(format!(
                "Quick AI Race ({}) triggered ({src})…",
                profile.profile_name
            ));
        }
        crate::backend::iracing_quickrace::trigger_iracing_quick_ai_race(
            profile,
            self.quick_race_status.clone(),
            self.quick_race_cancel.clone(),
        );
    }

    pub fn cancel_quick_ai_race(&self) {
        self.quick_race_cancel.store(true, Ordering::Relaxed);
        let mut st = self.quick_race_status.write();
        st.running = false;
        st.message = "Quick AI Race cancelled".into();
    }

    pub fn dismiss_launcher_overlay(&self) {
        self.quick_race_record_stop.store(true, Ordering::Relaxed);
        self.launcher_overlay_dismissed.store(true, Ordering::Relaxed);
    }

    pub fn start_quick_race_recording(&self, sim_id: &str, clear_existing: bool) {
        self.start_quick_race_recording_for_profile(sim_id, None, clear_existing);
    }

    pub fn start_quick_race_recording_for_profile(
        &self,
        sim_id: &str,
        profile_id: Option<String>,
        clear_existing: bool,
    ) {
        crate::backend::iracing_quickrace::start_continuous_click_recording(
            sim_id.to_string(),
            profile_id,
            clear_existing,
            self.settings.clone(),
            self.quick_race_record.clone(),
            self.quick_race_record_stop.clone(),
            self.snapshot.clone(),
        );
    }

    pub fn stop_quick_race_recording(&self) {
        self.quick_race_record_stop.store(true, Ordering::Relaxed);
    }

    pub fn set_toast(&self, msg: impl Into<String>) {
        self.snapshot.write().last_toast = Some(msg.into());
    }

    pub fn request_recalibrate_hw(&self) {
        *self.recalibrate_hw_flag.write() = true;
        self.set_toast("Re-zeroed resting axis baselines for wheel, pedals & handbrake");
    }

    pub fn request_reset_tested_buttons(&self) {
        *self.reset_tested_btns_flag.write() = true;
        self.set_toast("Cleared wheel button press test latches");
    }

    pub fn request_fanatec_param(&self, param_id: i32, offset: usize, mut value: i32, label: &str) {
        if offset == 2 {
            let cs = self.settings.read().childsafe.clone();
            if cs.enabled {
                let base_nm = self.snapshot.read().hardware.fanatec.max_torque_nm;
                let cap = cs.max_ff_pct_for_base(base_nm) as i32;
                if value > cap {
                    value = cap;
                    self.set_toast(format!(
                        "Childsafe Lock active: FFB capped at {cap}% (≤ {:.1} Nm)",
                        cs.max_nm
                    ));
                }
            }
        }
        self.fanatec_write_queue
            .write()
            .push(FanatecWriteCmd::SetParam {
                param_id,
                offset,
                value,
                label: label.to_string(),
            });
    }

    /// Engages Childsafe FFB Lock (default <= 1.0 Nm), saving current FF% for later restore.
    pub fn enable_childsafe_lock(&self) {
        let (cur_ff, base_nm) = {
            let f = &self.snapshot.read().hardware.fanatec;
            (f.ff, f.max_torque_nm)
        };
        let (cap_ff, max_nm) = {
            let mut s = self.settings.write();
            if !s.childsafe.enabled && cur_ff > 0 {
                s.childsafe.saved_ff = Some(cur_ff);
            }
            s.childsafe.enabled = true;
            let cap = s.childsafe.max_ff_pct_for_base(base_nm);
            let nm = s.childsafe.max_nm;
            s.save_with_note("Enabled Childsafe FFB Lock (<= 1.0 Nm)");
            (cap, nm)
        };
        self.fanatec_write_queue.write().push(FanatecWriteCmd::SetParam {
            param_id: 0x02,
            offset: 2,
            value: cap_ff as i32,
            label: "FF (Childsafe 1 Nm)".into(),
        });
        self.set_toast(format!(
            "🛡 Childsafe FFB Lock ENABLED — clamped to {cap_ff}% (≤ {max_nm:.1} Nm max)"
        ));
    }

    /// Disables Childsafe FFB Lock (called after 2-step confirmation) and restores prior FF%.
    pub fn disable_childsafe_lock(&self) {
        let restore_ff = {
            let mut s = self.settings.write();
            s.childsafe.enabled = false;
            let prev = s.childsafe.saved_ff.take();
            s.save_with_note("Disabled Childsafe FFB Lock");
            prev
        };
        if let Some(ff) = restore_ff {
            self.fanatec_write_queue.write().push(FanatecWriteCmd::SetParam {
                param_id: 0x02,
                offset: 2,
                value: ff as i32,
                label: "FF (Restored)".into(),
            });
            self.set_toast(format!(
                "Childsafe Lock OFF — restored Fanatec FF to {ff}% ✓"
            ));
        } else {
            self.set_toast("Childsafe Lock OFF — full wheelbase torque unlocked");
        }
    }

    /// Adds or updates a custom companion app running check and triggers an immediate health refresh.
    pub fn add_custom_app_check(&self, app: CustomAppCheck) {
        let name = app.name.clone();
        {
            let mut s = self.settings.write();
            if let Some(existing) = s.custom_apps.iter_mut().find(|a| a.name.eq_ignore_ascii_case(&app.name)) {
                *existing = app;
            } else {
                s.custom_apps.push(app);
            }
            s.global_app_checks.insert(name.clone(), true);
            s.save_with_note(&format!("Added custom app check: {name}"));
        }
        self.set_toast(format!("Added custom app check: {name} ✓"));
    }

    /// Removes a user-defined custom app check (invoked after 2-step confirmation).
    pub fn remove_custom_app_check(&self, id: &str, name: &str) {
        {
            let mut s = self.settings.write();
            s.custom_apps.retain(|a| a.id != id && !a.name.eq_ignore_ascii_case(name));
            s.global_app_checks.remove(name);
            s.save_with_note(&format!("Removed custom app check: {name}"));
        }
        self.set_toast(format!("Removed custom app check: {name}"));
    }

    pub fn request_fanatec_raw(&self, offset: usize, value: u8, label: &str) {
        self.fanatec_write_queue
            .write()
            .push(FanatecWriteCmd::SetRawByte {
                offset,
                value,
                label: label.to_string(),
            });
    }

    pub fn request_fanatec_defaults(&self) {
        self.fanatec_write_queue
            .write()
            .push(FanatecWriteCmd::ResetDefaults);
    }

    pub fn request_fanatec_select_slot(&self, slot_index: u8) {
        self.fanatec_write_queue
            .write()
            .push(FanatecWriteCmd::SelectSlot { slot_index });
    }

    pub fn request_fanatec_scan_slots(&self) {
        self.fanatec_write_queue
            .write()
            .push(FanatecWriteCmd::ScanAllSlots);
    }

    pub fn request_fanatec_slot_param(
        &self,
        slot_index: u8,
        param_id: Option<i32>,
        offset: usize,
        mut value: i32,
        label: &str,
    ) {
        if offset == 2 {
            let cs = self.settings.read().childsafe.clone();
            if cs.enabled {
                let base_nm = self.snapshot.read().hardware.fanatec.max_torque_nm;
                let cap = cs.max_ff_pct_for_base(base_nm) as i32;
                if value > cap {
                    value = cap;
                    self.set_toast(format!(
                        "Childsafe Lock active: FFB capped at {cap}% (≤ {:.1} Nm)",
                        cs.max_nm
                    ));
                }
            }
        }
        self.fanatec_write_queue
            .write()
            .push(FanatecWriteCmd::SetSlotParam {
                slot_index,
                param_id,
                offset,
                value,
                label: label.to_string(),
            });
    }

    pub fn request_fanatec_copy_slot(&self, from_slot: u8, to_slot: u8) {
        self.fanatec_write_queue
            .write()
            .push(FanatecWriteCmd::CopySlot { from_slot, to_slot });
    }

    /// Unfreezes & resets stuck Fanatec steering wheel RevLEDs, FlagLEDs, and 7-segment display via native HID.
    pub fn trigger_fanatec_led_unfreeze(&self) {
        self.rev_led_test_stop.store(true, Ordering::Relaxed);
        let preview = self.rev_led_preview.clone();
        let snap = self.snapshot.clone();
        self.set_toast("Resetting & unfreezing Fanatec RevLEDs + FlagLEDs…");
        std::thread::spawn(move || {
            let res = crate::backend::fanatec_hid_tuning::unfreeze_reset_fanatec_leds(&preview);
            snap.write().last_toast = Some(match res {
                Ok(m) => m,
                Err(e) => e,
            });
        });
    }

    /// Hard LED unfreeze: restarts the Fanatec App minimized in the background and clears wheel LEDs.
    pub fn trigger_fanatec_led_hard_reset(&self) {
        self.rev_led_test_stop.store(true, Ordering::Relaxed);
        let preview = self.rev_led_preview.clone();
        let snap = self.snapshot.clone();
        let apps = self.snapshot.read().system.apps.clone();
        self.set_toast("Restarting Fanatec App (minimized) & unfreezing wheel LEDs…");
        std::thread::spawn(move || {
            if let Some(app) = apps
                .iter()
                .find(|a| a.name.to_lowercase().contains("fanatec"))
            {
                let _ = crate::backend::system_health::restart_app_minimized(app);
            }
            std::thread::sleep(std::time::Duration::from_millis(1200));
            let res = crate::backend::fanatec_hid_tuning::unfreeze_reset_fanatec_leds(&preview);
            snap.write().last_toast = Some(match res {
                Ok(_) => "Restarted Fanatec App & unfroze RevLEDs + FlagLEDs ✓".into(),
                Err(e) => format!("Restarted Fanatec App ({e})"),
            });
        });
    }

    /// Runs an animated RevLED / FlagLED hardware test sequence mirrored live into the UI strip.
    pub fn start_fanatec_rev_led_test(&self, pattern: RevLedTestPattern) {
        self.rev_led_test_stop.store(true, Ordering::Relaxed);
        std::thread::sleep(std::time::Duration::from_millis(25));
        crate::backend::fanatec_hid_tuning::run_rev_led_test(
            pattern,
            self.rev_led_preview.clone(),
            self.rev_led_test_stop.clone(),
            self.snapshot.clone(),
        );
    }

    /// Stops any active RevLED test and immediately turns off all wheel LEDs.
    pub fn stop_fanatec_rev_led_test(&self) {
        self.rev_led_test_stop.store(true, Ordering::Relaxed);
        let preview = self.rev_led_preview.clone();
        let snap = self.snapshot.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(35));
            let _ = crate::backend::fanatec_hid_tuning::clear_all_fanatec_leds();
            {
                let mut pr = preview.write();
                pr.test_running = false;
                pr.active_pattern.clear();
                pr.rev_rgb = [0; 9];
                pr.flag_left_rgb = [0; 3];
                pr.flag_right_rgb = [0; 3];
                pr.last_action = "All wheel LEDs turned OFF ✓".into();
            }
            snap.write().last_toast = Some("Fanatec RevLEDs & FlagLEDs turned OFF ✓".into());
        });
    }

    pub fn request_audio_device(&self, dev: Option<String>) {
        self.settings.write().overlay.preferred_device = dev.clone();
        self.settings.read().save();
        *self.audio_device_request.write() = Some(dev);
    }

    pub fn force_refresh_slow(&self) {
        let snap = self.snapshot.clone();
        let sets = self.settings.clone();
        std::thread::spawn(move || {
            let disp_prof = sets.read().active_display_profile.clone();
            let displays = crate::backend::nvidia_surround::build_compliance_report(disp_prof.as_deref());
            let timeline = crate::backend::config_timeline::scan_and_update_timeline();
            let marvin = crate::backend::marvin_ffb::load_marvin_snapshot();
            let simhub = crate::backend::simhub::load_simhub_snapshot(&timeline);
            let sonar = crate::backend::audio_sonar::check_sonar_status();
            let mut w = snap.write();
            w.displays = displays;
            w.timeline = timeline;
            w.marvin = marvin;
            w.simhub = simhub;
            w.sonar = sonar;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_childsafe_1nm_cap_and_cockpit_grid_drag_resize() {
        let cs = ChildsafeLockConfig::default();
        assert_eq!(cs.max_ff_pct_for_base(25.0), 4); // 4% of 25 Nm = 1.0 Nm
        assert_eq!(cs.max_ff_pct_for_base(20.0), 5); // 5% of 20 Nm = 1.0 Nm
        assert_eq!(cs.max_ff_pct_for_base(8.0), 12); // 12% of 8 Nm = 0.96 Nm <= 1.0 Nm

        let mut grid = CockpitGridConfig::for_preset(OverviewLayoutPreset::FiaTelemetryCanvas);
        assert_eq!(grid.cards[0].id, "sims");
        assert!(grid.move_card_to("audio", "sims"));
        assert_eq!(grid.cards[0].id, "audio");
        assert!(grid.step_col_span("audio", 1)); // 4 -> 6
        assert_eq!(grid.cards[0].col_span, 6);
        grid.toggle_lock("audio");
        assert!(!grid.step_col_span("audio", 1)); // locked card cannot resize
    }
}

use crate::backend::hardware_inputs::HardwareTelemetrySnapshot;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Instant;

fn default_true() -> bool {
    true
}

fn default_steer_reset_deg() -> f32 {
    10.0
}

fn default_steer_repeat_ms() -> u64 {
    420
}

/// What happens when pressing the bound Big Screen Toggle button while Big Screen is open & visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BigScreenMinimizeAction {
    MinimizeToTaskbar,
    HideToTray,
    ExitToDesktop,
}

impl Default for BigScreenMinimizeAction {
    fn default() -> Self {
        Self::MinimizeToTaskbar
    }
}

impl BigScreenMinimizeAction {
    pub fn all() -> &'static [Self] {
        &[Self::MinimizeToTaskbar, Self::HideToTray, Self::ExitToDesktop]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::MinimizeToTaskbar => "Minimize to Taskbar",
            Self::HideToTray => "Hide to Tray",
            Self::ExitToDesktop => "Exit to Desktop",
        }
    }
}

/// Identifies a specific hardware button on any DirectInput/HID sim-rig device
/// (steering wheel, button box, sequential shifter, gamepad, etc.).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonBinding {
    pub device_vid: u16,
    pub device_pid: u16,
    pub device_name: String,
    /// 1-based HID button number (e.g. 12 = B12)
    pub button_id: u32,
}

impl ButtonBinding {
    pub fn short_label(&self) -> String {
        let dev = if self.device_name.len() > 22 {
            format!("{}…", &self.device_name[..21])
        } else if self.device_name.is_empty() {
            format!("{:04X}:{:04X}", self.device_vid, self.device_pid)
        } else {
            self.device_name.clone()
        };
        format!("{dev} · B{}", self.button_id)
    }

    pub fn compact_badge(&self) -> String {
        format!("B{}", self.button_id)
    }
}

/// Human-readable name for a Win32 Virtual-Key code.
pub fn vk_name(vk: u32) -> String {
    match vk {
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x13 => "Pause".into(),
        0x14 => "CapsLock".into(),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x21 => "PgUp".into(),
        0x22 => "PgDn".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2C => "PrtSc".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x30..=0x39 => format!("{}", (vk as u8) as char),
        0x41..=0x5A => format!("{}", (vk as u8) as char),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => "Num*".into(),
        0x6B => "Num+".into(),
        0x6D => "Num-".into(),
        0x6E => "Num.".into(),
        0x6F => "Num/".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x90 => "NumLock".into(),
        0x91 => "ScrollLock".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => format!("VK 0x{vk:02X}"),
    }
}

/// Global Win32 async key state check (works even when Rigmaster is minimized or hidden to tray).
#[cfg(windows)]
pub fn is_vk_down(vk: u32) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
pub fn is_vk_down(_vk: u32) -> bool {
    false
}

/// Scans bindable keyboard virtual-key codes currently held down (excluding mouse buttons & bare modifiers).
pub fn scan_pressed_vks() -> Vec<u32> {
    let mut out = Vec::new();
    for vk in 0x08u32..=0xDFu32 {
        // Skip Shift/Ctrl/Alt/Win bare modifiers so users bind a concrete trigger key
        if matches!(
            vk,
            0x10..=0x12 | 0x5B..=0x5D | 0xA0..=0xA5
        ) {
            continue;
        }
        if is_vk_down(vk) {
            out.push(vk);
        }
    }
    out
}

/// Driving-Rig Controller Mapping Configuration for Fullscreen Big Screen Cockpit Mode.
/// Ships with the Recommended Driving Rig Layout (DD2 + PBME + ClubSport V3 + Moza HBP + Moza SGP),
/// and allows full customization of thresholds, deadzones, and button IDs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigControllerConfig {
    pub enabled: bool,
    pub use_wheel_steer: bool,
    pub steer_deadzone_deg: f32, // default 25° (flick trigger angle)
    /// Center re-arm zone (±°): wheel must return inside this angle before flicking the same direction again
    #[serde(default = "default_steer_reset_deg")]
    pub steer_reset_deg: f32,
    /// When false (default): Return-to-Center Single-Flick mode (must return to center before next flick; zero accidental repeats!)
    /// When true: holding wheel past `steer_repeat_deg` auto-repeats every `steer_repeat_ms`
    #[serde(default)]
    pub steer_hold_repeat: bool,
    pub steer_repeat_deg: f32, // default 55° (used only when steer_hold_repeat == true)
    #[serde(default = "default_steer_repeat_ms")]
    pub steer_repeat_ms: u64, // default 420ms (used only when steer_hold_repeat == true)
    pub use_throttle_launch: bool,
    pub throttle_threshold_pct: f32, // default 70%
    pub throttle_hold_ms: u64,       // default 1100ms
    pub use_brake_back: bool,
    pub brake_threshold_pct: f32, // default 35%
    pub use_clutch_hud: bool,
    pub clutch_threshold_pct: f32, // default 55%
    pub use_handbrake_drawer: bool,
    pub handbrake_threshold_pct: f32, // default 55%
    pub use_shifter_rows: bool,
    pub use_pov_navigation: bool,
    pub paddle_left_btn: u32,  // default 5 (Fanatec PBME left paddle)
    pub paddle_right_btn: u32, // default 6 (Fanatec PBME right paddle)
    pub confirm_btn: u32,      // default 27 (FunkySwitch press / confirm)
    pub fix_all_btn: u32,      // default 1 (Quick Fix All)
    /// Optional wheel / shifter / button-box button bound to open & minimize Big Screen globally
    #[serde(default)]
    pub bigscreen_toggle_hid: Option<ButtonBinding>,
    /// Optional global keyboard Virtual-Key bound to open & minimize Big Screen (e.g. F11 = 0x7A)
    #[serde(default)]
    pub bigscreen_toggle_vk: Option<u32>,
    /// Behavior when pressing the toggle button while Big Screen is currently visible
    #[serde(default)]
    pub bigscreen_minimize_action: BigScreenMinimizeAction,
    /// Prevent accidental Big Screen popup while a racing sim is actively running
    #[serde(default = "default_true")]
    pub bigscreen_toggle_ignore_in_game: bool,
}

impl Default for RigControllerConfig {
    fn default() -> Self {
        Self::recommended()
    }
}

impl RigControllerConfig {
    /// Recommended Driving Rig Controller Layout (DD2 + ClubSport V3 + Moza HBP + Moza SGP + PBME).
    pub fn recommended() -> Self {
        Self {
            enabled: true,
            use_wheel_steer: true,
            steer_deadzone_deg: 25.0,
            steer_reset_deg: 10.0,
            steer_hold_repeat: false,
            steer_repeat_deg: 55.0,
            steer_repeat_ms: 420,
            use_throttle_launch: true,
            throttle_threshold_pct: 70.0,
            throttle_hold_ms: 1100,
            use_brake_back: true,
            brake_threshold_pct: 35.0,
            use_clutch_hud: true,
            clutch_threshold_pct: 55.0,
            use_handbrake_drawer: true,
            handbrake_threshold_pct: 55.0,
            use_shifter_rows: true,
            use_pov_navigation: true,
            paddle_left_btn: 5,
            paddle_right_btn: 6,
            confirm_btn: 27,
            fix_all_btn: 1,
            bigscreen_toggle_hid: None,
            bigscreen_toggle_vk: None,
            bigscreen_minimize_action: BigScreenMinimizeAction::MinimizeToTaskbar,
            bigscreen_toggle_ignore_in_game: true,
        }
    }

    /// Compact summary of active Big Screen Open/Minimize bindings for HUD legends.
    pub fn bigscreen_toggle_hint(&self) -> Option<String> {
        match (&self.bigscreen_toggle_hid, self.bigscreen_toggle_vk) {
            (Some(h), Some(vk)) => Some(format!("{} / {}", h.compact_badge(), vk_name(vk))),
            (Some(h), None) => Some(h.compact_badge()),
            (None, Some(vk)) => Some(vk_name(vk)),
            (None, None) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RigNavAction {
    Left,
    Right,
    RowUp,
    RowDown,
    Confirm,
    LaunchSelectedSim,
    BackOrCancel,
    TogglePitwallDrawer,
    TriggerFixAll,
    CycleSlotPrev,
    CycleSlotNext,
    TogglePitwallHud,
}

#[derive(Clone, Debug, Default)]
pub struct RigControllerVisualState {
    /// 0.0..=1.0 live progress of the Liquid Throttle Ignition Ring
    pub throttle_ignition_01: f32,
    /// True until pedals are released below 12% after entering Big Screen or returning from a sim
    pub waiting_neutral_pedals: bool,
    /// True when a sim is running in the background and Big Screen window isn't focused yet
    pub paused_by_bg_sim: bool,
    /// Last triggered control hint for subtle feedback
    pub last_input_hint: Option<String>,
}

/// Stateful edge-detector & hysteresis processor translating raw wheel/pedal/handbrake/shifter
/// telemetry into clean, accident-proof Big Screen UI navigation events.
pub struct RigControllerEngine {
    steer_armed: bool,
    steer_last_dir: Option<bool>,
    steer_zero_deg: Option<f32>,
    steer_last_repeat: Option<Instant>,
    throttle_hold_start: Option<Instant>,
    throttle_fired: bool,
    brake_latched: bool,
    clutch_latched: bool,
    handbrake_latched: bool,
    last_shifter_gear: String,
    last_pov: Option<u32>,
    pov_last_repeat: Option<Instant>,
    last_stick_dir: Option<u8>, // 0=Up, 1=Right, 2=Down, 3=Left
    stick_last_repeat: Option<Instant>,
    last_kb_arrows: [bool; 6], // Left, Right, Up, Down, Enter, Esc
    kb_last_repeat: Option<Instant>,
    last_buttons: Vec<u32>,
    neutral_since: Option<Instant>,
    armed: bool,
    pub visual: RigControllerVisualState,
}

impl RigControllerEngine {
    pub fn new() -> Self {
        Self {
            steer_armed: true,
            steer_last_dir: None,
            steer_zero_deg: None,
            steer_last_repeat: None,
            throttle_hold_start: None,
            throttle_fired: false,
            brake_latched: false,
            clutch_latched: false,
            handbrake_latched: false,
            last_shifter_gear: "N".into(),
            last_pov: None,
            pov_last_repeat: None,
            last_stick_dir: None,
            stick_last_repeat: None,
            last_kb_arrows: [false; 6],
            kb_last_repeat: None,
            last_buttons: Vec::new(),
            neutral_since: None,
            armed: false,
            visual: RigControllerVisualState {
                throttle_ignition_01: 0.0,
                waiting_neutral_pedals: true,
                paused_by_bg_sim: false,
                last_input_hint: None,
            },
        }
    }

    /// Re-arms safety gate when entering Big Screen or returning from a racing game.
    pub fn reset_safety_gate(&mut self) {
        self.armed = false;
        self.steer_armed = true;
        self.steer_last_dir = None;
        self.steer_zero_deg = None;
        self.steer_last_repeat = None;
        self.last_pov = None;
        self.pov_last_repeat = None;
        self.last_stick_dir = None;
        self.stick_last_repeat = None;
        self.last_kb_arrows = [false; 6];
        self.kb_last_repeat = None;
        self.neutral_since = None;
        self.throttle_hold_start = None;
        self.throttle_fired = false;
        self.visual.throttle_ignition_01 = 0.0;
        self.visual.waiting_neutral_pedals = true;
        self.visual.paused_by_bg_sim = false;
    }

    /// Processes one 30Hz telemetry frame and returns any discrete navigation actions triggered.
    pub fn update(
        &mut self,
        hw: &HardwareTelemetrySnapshot,
        cfg: &RigControllerConfig,
        active: bool,
    ) -> Vec<RigNavAction> {
        let mut actions = Vec::new();
        if !active || !cfg.enabled {
            self.throttle_hold_start = None;
            self.visual.throttle_ignition_01 = 0.0;
            return actions;
        }

        let now = Instant::now();
        let hb_pct = hw.moza_hb_out * 100.0;

        // 1. Steering Wheel Turn Navigation (ALWAYS responsive immediately — turning the wheel
        //    cannot accidentally launch a sim, and works even if the wheel was parked off-center!)
        if cfg.use_wheel_steer {
            // Establish center anchor on first active frame: use 0° if near center, or parked angle
            // if the DD wheel was left rotated off-center when entering Big Screen.
            let zero = *self.steer_zero_deg.get_or_insert_with(|| {
                if hw.steer_deg.abs() <= 16.0 {
                    0.0
                } else {
                    hw.steer_deg
                }
            });
            let deg = hw.steer_deg - zero;
            let deadzone = cfg.steer_deadzone_deg.clamp(8.0, 90.0);
            let max_reset = (deadzone - 4.0).max(4.0);
            let reset_zone = cfg.steer_reset_deg.clamp(4.0, max_reset);
            let repeat_deg = cfg.steer_repeat_deg.max(deadzone + 15.0);

            // Once an off-center parked wheel is brought back near true 0°, snap anchor to 0°
            // AFTER computing `deg` so the turn back to center still registers as a clean step!
            if zero != 0.0 && hw.steer_deg.abs() < reset_zone {
                self.steer_zero_deg = Some(0.0);
            }

            if deg.abs() < reset_zone {
                self.steer_armed = true;
                self.steer_last_dir = None;
                self.steer_last_repeat = None;
            } else if deg.abs() >= deadzone {
                let dir_right = deg > 0.0;
                // Re-arm immediately if the driver turned cleanly across center to the opposite direction
                if self.steer_last_dir.is_some() && self.steer_last_dir != Some(dir_right) {
                    self.steer_armed = true;
                    self.steer_last_repeat = None;
                }
                let should_step = if self.steer_armed {
                    self.steer_armed = false;
                    self.steer_last_dir = Some(dir_right);
                    self.steer_last_repeat = Some(now);
                    true
                } else if cfg.steer_hold_repeat && deg.abs() >= repeat_deg {
                    let interval = cfg.steer_repeat_ms.clamp(180, 1200) as u128;
                    if self
                        .steer_last_repeat
                        .map(|t| t.elapsed().as_millis() >= interval)
                        .unwrap_or(true)
                    {
                        self.steer_last_repeat = Some(now);
                        true
                    } else {
                        false
                    }
                } else {
                    // Return-to-Center Single-Flick mode: NEVER repeat while held!
                    false
                };
                if should_step {
                    actions.push(if dir_right {
                        RigNavAction::Right
                    } else {
                        RigNavAction::Left
                    });
                    self.visual.last_input_hint = Some(if dir_right {
                        "DD2 Steer ►".into()
                    } else {
                        "◄ DD2 Steer".into()
                    });
                }
            }
        }

        // 1B. Fanatec FunkySwitch / D-Pad POV Hat 4-Way Navigation (with diagonal tolerance & repeat;
        //     always active immediately so foot-on-pedal never blocks directional switch browsing!)
        if cfg.use_pov_navigation {
            // Also check any joystick POV hat if wheelbase POV wasn't populated
            let active_pov = hw
                .wheel_pov_deg
                .or_else(|| hw.joysticks.iter().find_map(|j| j.pov_deg));
            if let Some(p) = active_pov {
                let quadrant = match p {
                    316..=359 | 0..=44 => Some(0u8), // Up
                    45..=135 => Some(1u8),           // Right
                    136..=224 => Some(2u8),          // Down
                    225..=315 => Some(3u8),          // Left
                    _ => None,
                };
                let prev_q = self.last_pov.and_then(|lp| match lp {
                    316..=359 | 0..=44 => Some(0u8),
                    45..=135 => Some(1u8),
                    136..=224 => Some(2u8),
                    225..=315 => Some(3u8),
                    _ => None,
                });
                let fire_pov = if quadrant != prev_q {
                    self.pov_last_repeat = Some(now);
                    true
                } else if self
                    .pov_last_repeat
                    .map(|t| t.elapsed().as_millis() >= 260)
                    .unwrap_or(false)
                {
                    self.pov_last_repeat = Some(now);
                    true
                } else {
                    false
                };
                if fire_pov {
                    match quadrant {
                        Some(0) => {
                            actions.push(RigNavAction::RowUp);
                            self.visual.last_input_hint = Some("FunkySwitch ▲".into());
                        }
                        Some(1) => {
                            actions.push(RigNavAction::Right);
                            self.visual.last_input_hint = Some("FunkySwitch ►".into());
                        }
                        Some(2) => {
                            actions.push(RigNavAction::RowDown);
                            self.visual.last_input_hint = Some("FunkySwitch ▼".into());
                        }
                        Some(3) => {
                            actions.push(RigNavAction::Left);
                            self.visual.last_input_hint = Some("◄ FunkySwitch".into());
                        }
                        _ => {}
                    }
                }
            } else {
                self.pov_last_repeat = None;
            }
            self.last_pov = active_pov;

            // 1C. Fanatec Wheel Analog Thumbstick 4-Way Navigation (when Rigmaster mouse emul isn't active)
            if !hw.mouse_emul_active {
                let sx = hw.wheel_stick_x;
                let sy = hw.wheel_stick_y;
                let stick_dir = if sx.abs() > 0.56 || sy.abs() > 0.56 {
                    if sx.abs() >= sy.abs() {
                        Some(if sx > 0.0 { 1u8 } else { 3u8 })
                    } else {
                        Some(if sy < 0.0 { 0u8 } else { 2u8 })
                    }
                } else if sx.abs() < 0.25 && sy.abs() < 0.25 {
                    None
                } else {
                    self.last_stick_dir
                };
                if let Some(sd) = stick_dir {
                    let fire_stick = if Some(sd) != self.last_stick_dir {
                        self.stick_last_repeat = Some(now);
                        true
                    } else if self
                        .stick_last_repeat
                        .map(|t| t.elapsed().as_millis() >= 280)
                        .unwrap_or(false)
                    {
                        self.stick_last_repeat = Some(now);
                        true
                    } else {
                        false
                    };
                    if fire_stick {
                        match sd {
                            0 => {
                                actions.push(RigNavAction::RowUp);
                                self.visual.last_input_hint = Some("Wheel Stick ▲".into());
                            }
                            1 => {
                                actions.push(RigNavAction::Right);
                                self.visual.last_input_hint = Some("Wheel Stick ►".into());
                            }
                            2 => {
                                actions.push(RigNavAction::RowDown);
                                self.visual.last_input_hint = Some("Wheel Stick ▼".into());
                            }
                            3 => {
                                actions.push(RigNavAction::Left);
                                self.visual.last_input_hint = Some("◄ Wheel Stick".into());
                            }
                            _ => {}
                        }
                    }
                } else {
                    self.stick_last_repeat = None;
                }
                self.last_stick_dir = stick_dir;
            }
        }

        // 1D. Keyboard Direction Arrows (← → ↑ ↓) + Enter (Launch) + Esc (Back)
        //     Works immediately whenever Big Screen is visibly open!
        {
            const KEYS: [(u32, RigNavAction, &str, bool); 6] = [
                (0x25, RigNavAction::Left, "◄ Key Left", true),
                (0x27, RigNavAction::Right, "Key Right ►", true),
                (0x26, RigNavAction::RowUp, "▲ Key Up", false),
                (0x28, RigNavAction::RowDown, "▼ Key Down", false),
                (0x0D, RigNavAction::Confirm, "Enter · Launch", false),
                (0x1B, RigNavAction::BackOrCancel, "Esc · Back", false),
            ];
            let mut any_lr_held = false;
            for (i, &(vk, act, hint, allow_repeat)) in KEYS.iter().enumerate() {
                let down = is_vk_down(vk);
                if down && allow_repeat {
                    any_lr_held = true;
                }
                let rising = down && !self.last_kb_arrows[i];
                let repeating = down
                    && allow_repeat
                    && self
                        .kb_last_repeat
                        .map(|t| t.elapsed().as_millis() >= 240)
                        .unwrap_or(false);
                if rising || repeating {
                    actions.push(act);
                    self.visual.last_input_hint = Some(hint.into());
                    if allow_repeat {
                        self.kb_last_repeat = Some(now);
                    }
                }
                self.last_kb_arrows[i] = down;
            }
            if !any_lr_held {
                self.kb_last_repeat = None;
            }
        }

        // 2. Neutral-Pedal Safety Gate (protects pedal-triggered launch/brake/handbrake actions)
        if !self.armed {
            let pedals_neutral = hw.throttle_pct < 12.0 && hw.brake_pct < 12.0 && hb_pct < 15.0;
            if pedals_neutral {
                let start = *self.neutral_since.get_or_insert(now);
                if start.elapsed().as_millis() >= 300 {
                    self.armed = true;
                    self.visual.waiting_neutral_pedals = false;
                }
            } else {
                self.neutral_since = None;
                self.visual.waiting_neutral_pedals = true;
            }
            self.last_buttons = hw.wheel_buttons.clone();
            self.last_shifter_gear = hw.moza_shifter_gear.clone();
            return actions;
        }

        // 3. Throttle Pedal Hold-to-Launch (Triple-Gate: Gas > threshold, Brake < 15%, Handbrake < 20%)
        if cfg.use_throttle_launch {
            let gas_ok =
                hw.throttle_pct >= cfg.throttle_threshold_pct && hw.brake_pct < 15.0 && hb_pct < 20.0;
            if gas_ok {
                if !self.throttle_fired {
                    let start = *self.throttle_hold_start.get_or_insert(now);
                    let elapsed = start.elapsed().as_millis() as f32;
                    let hold = (cfg.throttle_hold_ms.max(400)) as f32;
                    let prog = (elapsed / hold).clamp(0.0, 1.0);
                    self.visual.throttle_ignition_01 = prog;
                    if prog >= 1.0 {
                        self.throttle_fired = true;
                        actions.push(RigNavAction::LaunchSelectedSim);
                        self.visual.last_input_hint = Some("V3 Throttle Ignition ▶".into());
                    }
                }
            } else {
                self.throttle_hold_start = None;
                self.throttle_fired = false;
                // Smoothly decay visual bar when released early
                self.visual.throttle_ignition_01 = (self.visual.throttle_ignition_01 - 0.12).max(0.0);
            }
        }

        // 4. Load-Cell Brake = Back / Cancel
        if cfg.use_brake_back {
            if hw.brake_pct >= cfg.brake_threshold_pct {
                if !self.brake_latched {
                    self.brake_latched = true;
                    self.throttle_hold_start = None;
                    self.visual.throttle_ignition_01 = 0.0;
                    actions.push(RigNavAction::BackOrCancel);
                    self.visual.last_input_hint = Some("V3 Brake · Back".into());
                }
            } else if hw.brake_pct < (cfg.brake_threshold_pct * 0.45) {
                self.brake_latched = false;
            }
        }

        // 5. Moza HBP Handbrake Pull = Pitwall Fixes & Apps Drawer
        if cfg.use_handbrake_drawer {
            if hb_pct >= cfg.handbrake_threshold_pct {
                if !self.handbrake_latched {
                    self.handbrake_latched = true;
                    actions.push(RigNavAction::TogglePitwallDrawer);
                    self.visual.last_input_hint = Some("Moza HBP · Pitwall Drawer".into());
                }
            } else if hb_pct < (cfg.handbrake_threshold_pct * 0.4) {
                self.handbrake_latched = false;
            }
        }

        // 6. Clutch Pedal Tap = Toggle Pitwall HUD Armed
        if cfg.use_clutch_hud {
            if hw.clutch_pct >= cfg.clutch_threshold_pct {
                if !self.clutch_latched {
                    self.clutch_latched = true;
                    actions.push(RigNavAction::TogglePitwallHud);
                    self.visual.last_input_hint = Some("V3 Clutch · Pitwall HUD".into());
                }
            } else if hw.clutch_pct < (cfg.clutch_threshold_pct * 0.4) {
                self.clutch_latched = false;
            }
        }

        // 7. Moza SGP Sequential Shifter Up / Down = Switch Sections/Rows
        if cfg.use_shifter_rows && hw.moza_shifter_gear != self.last_shifter_gear {
            if hw.moza_shifter_gear.contains("UP") || hw.moza_shifter_gear == "+" {
                actions.push(RigNavAction::RowUp);
                self.visual.last_input_hint = Some("Moza SGP ▲".into());
            } else if hw.moza_shifter_gear.contains("DN")
                || hw.moza_shifter_gear.contains("DOWN")
                || hw.moza_shifter_gear == "-"
            {
                actions.push(RigNavAction::RowDown);
                self.visual.last_input_hint = Some("Moza SGP ▼".into());
            }
            self.last_shifter_gear = hw.moza_shifter_gear.clone();
        }

        // 8. Wheel Button Rising-Edge Triggers (Paddles, Confirm, Fix All)
        for &btn in &hw.wheel_buttons {
            if !self.last_buttons.contains(&btn) {
                if btn == cfg.paddle_left_btn {
                    actions.push(RigNavAction::CycleSlotPrev);
                    self.visual.last_input_hint = Some("Left Paddle · Prev Slot".into());
                } else if btn == cfg.paddle_right_btn {
                    actions.push(RigNavAction::CycleSlotNext);
                    self.visual.last_input_hint = Some("Right Paddle · Next Slot".into());
                } else if btn == cfg.confirm_btn {
                    actions.push(RigNavAction::Confirm);
                    self.visual.last_input_hint = Some(format!("B{btn} · Confirm"));
                } else if btn == cfg.fix_all_btn {
                    actions.push(RigNavAction::TriggerFixAll);
                    self.visual.last_input_hint = Some(format!("B{btn} · Fix All"));
                }
            }
        }
        self.last_buttons = hw.wheel_buttons.clone();

        actions
    }
}

/// Outcome of polling the global Big Screen Open/Minimize button watcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BigScreenToggleEvent {
    None,
    BoundHid(ButtonBinding),
    BoundKey(u32),
    LearnTimedOut,
    LearnCancelled,
    ToggleBigScreen { source_label: String },
}

/// Always-on 30Hz watcher that handles:
/// 1. Interactive non-blocking "Press any wheel/rig button..." or "Press any key..." binding capture
/// 2. Global rising-edge detection (with 350ms debounce) so the bound button works even when
///    Rigmaster is minimized to taskbar, hidden in the tray, or in Desktop mode.
pub struct BigScreenToggleWatcher {
    learning_hid: bool,
    learning_key: bool,
    learn_started: Option<Instant>,
    learn_baseline_hid: HashSet<(u16, u16, u32)>,
    learn_baseline_vks: HashSet<u32>,
    prev_hid_down: bool,
    prev_vk_down: bool,
    last_trigger: Option<Instant>,
}

impl BigScreenToggleWatcher {
    pub fn new() -> Self {
        Self {
            learning_hid: false,
            learning_key: false,
            learn_started: None,
            learn_baseline_hid: HashSet::new(),
            learn_baseline_vks: HashSet::new(),
            prev_hid_down: false,
            prev_vk_down: false,
            last_trigger: None,
        }
    }

    pub fn is_learning_hid(&self) -> bool {
        self.learning_hid
    }

    pub fn is_learning_key(&self) -> bool {
        self.learning_key
    }

    pub fn start_learn_hid(&mut self, hw: &HardwareTelemetrySnapshot) {
        self.learning_hid = true;
        self.learning_key = false;
        self.learn_started = Some(Instant::now());
        self.learn_baseline_hid = collect_all_hid_buttons(hw)
            .into_iter()
            .map(|(vid, pid, _, btn)| (vid, pid, btn))
            .collect();
    }

    pub fn start_learn_key(&mut self) {
        self.learning_key = true;
        self.learning_hid = false;
        self.learn_started = Some(Instant::now());
        self.learn_baseline_vks = scan_pressed_vks().into_iter().collect();
    }

    pub fn cancel_learn(&mut self) {
        self.learning_hid = false;
        self.learning_key = false;
        self.learn_started = None;
    }

    pub fn poll(
        &mut self,
        hw: &HardwareTelemetrySnapshot,
        cfg: &RigControllerConfig,
        game_running: bool,
    ) -> BigScreenToggleEvent {
        // 1. Non-blocking Learn Mode for Wheel / Rig HID Button
        if self.learning_hid {
            if self
                .learn_started
                .map(|t| t.elapsed().as_secs() >= 12)
                .unwrap_or(false)
            {
                self.cancel_learn();
                return BigScreenToggleEvent::LearnTimedOut;
            }
            if is_vk_down(0x1B) {
                self.cancel_learn();
                return BigScreenToggleEvent::LearnCancelled;
            }
            let current = collect_all_hid_buttons(hw);
            // Update baseline if a previously-held button was released
            let cur_keys: HashSet<(u16, u16, u32)> =
                current.iter().map(|(v, p, _, b)| (*v, *p, *b)).collect();
            self.learn_baseline_hid.retain(|k| cur_keys.contains(k));

            for (vid, pid, name, btn) in current {
                if !self.learn_baseline_hid.contains(&(vid, pid, btn)) {
                    self.cancel_learn();
                    // Latch prev_hid_down = true so releasing/holding the just-bound button doesn't fire immediately
                    self.prev_hid_down = true;
                    self.last_trigger = Some(Instant::now());
                    return BigScreenToggleEvent::BoundHid(ButtonBinding {
                        device_vid: vid,
                        device_pid: pid,
                        device_name: name,
                        button_id: btn,
                    });
                }
            }
            return BigScreenToggleEvent::None;
        }

        // 2. Non-blocking Learn Mode for Global Keyboard Key
        if self.learning_key {
            if self
                .learn_started
                .map(|t| t.elapsed().as_secs() >= 12)
                .unwrap_or(false)
            {
                self.cancel_learn();
                return BigScreenToggleEvent::LearnTimedOut;
            }
            let pressed = scan_pressed_vks();
            let cur_set: HashSet<u32> = pressed.iter().copied().collect();
            self.learn_baseline_vks.retain(|k| cur_set.contains(k));

            for vk in pressed {
                if !self.learn_baseline_vks.contains(&vk) {
                    self.cancel_learn();
                    if vk == 0x1B {
                        return BigScreenToggleEvent::LearnCancelled;
                    }
                    self.prev_vk_down = true;
                    self.last_trigger = Some(Instant::now());
                    return BigScreenToggleEvent::BoundKey(vk);
                }
            }
            return BigScreenToggleEvent::None;
        }

        // 3. Normal Global Rising-Edge Trigger Detection
        let hid_down = cfg
            .bigscreen_toggle_hid
            .as_ref()
            .map(|b| is_hid_binding_down(hw, b))
            .unwrap_or(false);
        let vk_down = cfg.bigscreen_toggle_vk.map(is_vk_down).unwrap_or(false);

        let hid_rising = hid_down && !self.prev_hid_down;
        let vk_rising = vk_down && !self.prev_vk_down;
        self.prev_hid_down = hid_down;
        self.prev_vk_down = vk_down;

        if game_running && cfg.bigscreen_toggle_ignore_in_game {
            return BigScreenToggleEvent::None;
        }

        let cooldown_ok = self
            .last_trigger
            .map(|t| t.elapsed().as_millis() >= 380)
            .unwrap_or(true);
        if !cooldown_ok {
            return BigScreenToggleEvent::None;
        }

        if hid_rising {
            self.last_trigger = Some(Instant::now());
            let lbl = cfg
                .bigscreen_toggle_hid
                .as_ref()
                .map(|b| b.short_label())
                .unwrap_or_else(|| "Rig Button".into());
            return BigScreenToggleEvent::ToggleBigScreen { source_label: lbl };
        }
        if vk_rising {
            self.last_trigger = Some(Instant::now());
            let lbl = cfg
                .bigscreen_toggle_vk
                .map(vk_name)
                .unwrap_or_else(|| "Hotkey".into());
            return BigScreenToggleEvent::ToggleBigScreen { source_label: lbl };
        }

        BigScreenToggleEvent::None
    }
}

fn collect_all_hid_buttons(hw: &HardwareTelemetrySnapshot) -> Vec<(u16, u16, String, u32)> {
    let mut out = Vec::new();
    for j in &hw.joysticks {
        for &btn in &j.active_buttons {
            out.push((j.vid, j.pid, j.name.clone(), btn));
        }
    }
    // Fallback if wheel buttons arrived outside joysticks list
    if out.is_empty() && !hw.wheel_buttons.is_empty() {
        for &btn in &hw.wheel_buttons {
            out.push((0, 0, "Steering Wheel".into(), btn));
        }
    }
    out
}

fn is_hid_binding_down(hw: &HardwareTelemetrySnapshot, binding: &ButtonBinding) -> bool {
    if binding.device_vid == 0 && binding.device_pid == 0 {
        return hw.wheel_buttons.contains(&binding.button_id);
    }
    for j in &hw.joysticks {
        if j.vid == binding.device_vid
            && j.pid == binding.device_pid
            && j.active_buttons.contains(&binding.button_id)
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

    fn mock_hw_with_btn(vid: u16, pid: u16, name: &str, btns: Vec<u32>) -> HardwareTelemetrySnapshot {
        let mut hw = HardwareTelemetrySnapshot::default();
        hw.joysticks.push(DetectedJoystick {
            id: 0,
            name: name.into(),
            vid,
            pid,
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
            active_buttons: btns.clone(),
        });
        hw.wheel_buttons = btns;
        hw
    }

    #[test]
    fn test_learn_and_rising_edge_toggle() {
        let mut watcher = BigScreenToggleWatcher::new();
        let mut cfg = RigControllerConfig::recommended();

        // Start learn while B1 is already held -> should ignore B1 and capture B12
        let hw_init = mock_hw_with_btn(0x0EB7, 0x0007, "Fanatec DD2", vec![1]);
        watcher.start_learn_hid(&hw_init);
        assert_eq!(watcher.poll(&hw_init, &cfg, false), BigScreenToggleEvent::None);

        let hw_press = mock_hw_with_btn(0x0EB7, 0x0007, "Fanatec DD2", vec![1, 12]);
        let ev = watcher.poll(&hw_press, &cfg, false);
        assert_eq!(
            ev,
            BigScreenToggleEvent::BoundHid(ButtonBinding {
                device_vid: 0x0EB7,
                device_pid: 0x0007,
                device_name: "Fanatec DD2".into(),
                button_id: 12,
            })
        );
        if let BigScreenToggleEvent::BoundHid(b) = ev {
            cfg.bigscreen_toggle_hid = Some(b);
        }

        // Still held -> no immediate re-trigger
        assert_eq!(watcher.poll(&hw_press, &cfg, false), BigScreenToggleEvent::None);

        // Release, clear cooldown, press while game is running -> suppressed when ignore_in_game = true
        let hw_rel = mock_hw_with_btn(0x0EB7, 0x0007, "Fanatec DD2", vec![]);
        assert_eq!(watcher.poll(&hw_rel, &cfg, false), BigScreenToggleEvent::None);
        watcher.last_trigger = None;
        assert_eq!(watcher.poll(&hw_press, &cfg, true), BigScreenToggleEvent::None);

        // Release and press with no game running -> fires ToggleBigScreen!
        assert_eq!(watcher.poll(&hw_rel, &cfg, false), BigScreenToggleEvent::None);
        watcher.last_trigger = None;
        match watcher.poll(&hw_press, &cfg, false) {
            BigScreenToggleEvent::ToggleBigScreen { source_label } => {
                assert!(source_label.contains("B12"));
            }
            other => panic!("expected ToggleBigScreen, got {other:?}"),
        }
    }

    #[test]
    fn test_wheel_steer_immediate_and_swift_reversal_and_offcenter_park() {
        let mut eng = RigControllerEngine::new();
        let cfg = RigControllerConfig::recommended();

        // 1. Even if parked off-center at -25°, entering Big Screen anchors there so it doesn't ghost-step
        let mut hw = HardwareTelemetrySnapshot::default();
        hw.steer_deg = -25.0;
        assert!(eng.update(&hw, &cfg, true).is_empty());

        // 2. Turning right by +27° (to +2°) steps Right immediately (no pedal wait!)
        hw.steer_deg = 2.0;
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::Right]);

        // 3. Once near 0°, anchor snaps to 0°; turning left to -26° steps Left immediately
        hw.steer_deg = -26.0;
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::Left]);

        // 4. Swift reversal straight from -26° to +28° (skipping 0° deadzone!) still steps Right!
        hw.steer_deg = 28.0;
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::Right]);

        // 5. Return-to-Center Single-Flick (default steer_hold_repeat == false):
        //    Holding or turning further (+60°, +95°) MUST NOT repeat until returned inside center zone!
        hw.steer_deg = 60.0;
        assert!(eng.update(&hw, &cfg, true).is_empty());
        hw.steer_deg = 95.0;
        assert!(eng.update(&hw, &cfg, true).is_empty());

        // 6. Returning to center (+4° < steer_reset_deg 10°) re-arms -> next right flick fires cleanly!
        hw.steer_deg = 4.0;
        assert!(eng.update(&hw, &cfg, true).is_empty());
        hw.steer_deg = 30.0;
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::Right]);
    }

    #[test]
    fn test_funkyswitch_pov_and_thumbstick_immediate_navigation() {
        let mut eng = RigControllerEngine::new();
        let cfg = RigControllerConfig::recommended();
        let mut hw = HardwareTelemetrySnapshot::default();

        // POV Hat Right (90°) and Diagonal Left (315°) fire immediately (even before pedal gate!)
        hw.wheel_pov_deg = Some(90);
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::Right]);

        hw.wheel_pov_deg = None;
        assert!(eng.update(&hw, &cfg, true).is_empty());

        hw.wheel_pov_deg = Some(315); // slightly diagonal left push on PBME FunkySwitch
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::Left]);

        hw.wheel_pov_deg = Some(180);
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::RowDown]);

        hw.wheel_pov_deg = None;
        let _ = eng.update(&hw, &cfg, true);

        // Wheel analog thumbstick Left/Right also navigates immediately
        hw.wheel_stick_x = 0.85;
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::Right]);
        hw.wheel_stick_x = 0.0;
        assert!(eng.update(&hw, &cfg, true).is_empty());
        hw.wheel_stick_x = -0.85;
        assert_eq!(eng.update(&hw, &cfg, true), vec![RigNavAction::Left]);
    }
}

use crate::backend::hardware_inputs::HardwareTelemetrySnapshot;
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Driving-Rig Controller Mapping Configuration for Fullscreen Big Screen Cockpit Mode.
/// Ships with the Recommended Driving Rig Layout (DD2 + PBME + ClubSport V3 + Moza HBP + Moza SGP),
/// and allows full customization of thresholds, deadzones, and button IDs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigControllerConfig {
    pub enabled: bool,
    pub use_wheel_steer: bool,
    pub steer_deadzone_deg: f32, // default 20°
    pub steer_repeat_deg: f32,   // default 45°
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
            steer_deadzone_deg: 20.0,
            steer_repeat_deg: 45.0,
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
    /// True until pedals are released below 10% after entering Big Screen or returning from a sim
    pub waiting_neutral_pedals: bool,
    /// Last triggered control hint for subtle feedback
    pub last_input_hint: Option<String>,
}

/// Stateful edge-detector & hysteresis processor translating raw wheel/pedal/handbrake/shifter
/// telemetry into clean, accident-proof Big Screen UI navigation events.
pub struct RigControllerEngine {
    steer_armed: bool,
    steer_last_repeat: Option<Instant>,
    throttle_hold_start: Option<Instant>,
    throttle_fired: bool,
    brake_latched: bool,
    clutch_latched: bool,
    handbrake_latched: bool,
    last_shifter_gear: String,
    last_pov: Option<u32>,
    last_buttons: Vec<u32>,
    neutral_since: Option<Instant>,
    armed: bool,
    pub visual: RigControllerVisualState,
}

impl RigControllerEngine {
    pub fn new() -> Self {
        Self {
            steer_armed: true,
            steer_last_repeat: None,
            throttle_hold_start: None,
            throttle_fired: false,
            brake_latched: false,
            clutch_latched: false,
            handbrake_latched: false,
            last_shifter_gear: "N".into(),
            last_pov: None,
            last_buttons: Vec::new(),
            neutral_since: None,
            armed: false,
            visual: RigControllerVisualState {
                throttle_ignition_01: 0.0,
                waiting_neutral_pedals: true,
                last_input_hint: None,
            },
        }
    }

    /// Re-arms safety gate when entering Big Screen or returning from a racing game.
    pub fn reset_safety_gate(&mut self) {
        self.armed = false;
        self.neutral_since = None;
        self.throttle_hold_start = None;
        self.throttle_fired = false;
        self.visual.throttle_ignition_01 = 0.0;
        self.visual.waiting_neutral_pedals = true;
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

        // 1. Neutral-Pedal Safety Gate (prevents accidental launch if foot rests on pedal when entering Big Screen)
        if !self.armed {
            let pedals_neutral = hw.throttle_pct < 12.0 && hw.brake_pct < 12.0 && hb_pct < 15.0;
            if pedals_neutral {
                let start = *self.neutral_since.get_or_insert(now);
                if start.elapsed().as_millis() >= 650 {
                    self.armed = true;
                    self.visual.waiting_neutral_pedals = false;
                }
            } else {
                self.neutral_since = None;
                self.visual.waiting_neutral_pedals = true;
            }
            self.last_buttons = hw.wheel_buttons.clone();
            self.last_pov = hw.wheel_pov_deg;
            self.last_shifter_gear = hw.moza_shifter_gear.clone();
            return actions;
        }

        // 2. Steering Wheel Turn Navigation (notch + repeat with center hysteresis)
        if cfg.use_wheel_steer {
            let deg = hw.steer_deg;
            let reset_zone = (cfg.steer_deadzone_deg * 0.55).max(8.0);
            if deg.abs() < reset_zone {
                self.steer_armed = true;
                self.steer_last_repeat = None;
            } else if deg.abs() >= cfg.steer_deadzone_deg {
                let dir_right = deg > 0.0;
                let should_step = if self.steer_armed {
                    self.steer_armed = false;
                    self.steer_last_repeat = Some(now);
                    true
                } else if deg.abs() >= cfg.steer_repeat_deg {
                    let interval = if deg.abs() >= 75.0 { 160 } else { 320 };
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

        // 8. FunkySwitch / POV Hat 4-Way Navigation
        if cfg.use_pov_navigation && hw.wheel_pov_deg != self.last_pov {
            if let Some(p) = hw.wheel_pov_deg {
                match p {
                    0 => actions.push(RigNavAction::RowUp),
                    90 => actions.push(RigNavAction::Right),
                    180 => actions.push(RigNavAction::RowDown),
                    270 => actions.push(RigNavAction::Left),
                    _ => {}
                }
            }
            self.last_pov = hw.wheel_pov_deg;
        }

        // 9. Wheel Button Rising-Edge Triggers (Paddles, Confirm, Fix All)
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

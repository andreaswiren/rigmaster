use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FocusedLayoutMode {
    #[default]
    Auto,
    Center1920,
    Ultrawide2560,
    FullEdgeToEdge,
}

impl FocusedLayoutMode {
    pub fn all() -> &'static [Self] {
        &[
            Self::Auto,
            Self::Center1920,
            Self::Ultrawide2560,
            Self::FullEdgeToEdge,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Auto => "Auto (Smart Fit)",
            Self::Center1920 => "16:9 Focus (1920px)",
            Self::Ultrawide2560 => "21:9 Focus (2560px)",
            Self::FullEdgeToEdge => "Full Edge-to-Edge",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ExtraScreenMode {
    Off,
    Clock,
    Slideshow,
    #[default]
    ClockAndSlideshow,
}

impl ExtraScreenMode {
    pub fn all() -> &'static [Self] {
        &[Self::Off, Self::Clock, Self::Slideshow, Self::ClockAndSlideshow]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Clock => "Pitwall Clock",
            Self::Slideshow => "5K Art Slideshow",
            Self::ClockAndSlideshow => "Clock + Slideshow",
        }
    }
}

fn default_true() -> bool {
    true
}
fn default_dim_minutes() -> u32 {
    30
}
fn default_dim_opacity() -> u8 {
    76
}
fn default_blackout_minutes() -> u32 {
    120
}
fn default_art_cycle_secs() -> u32 {
    25
}
fn default_extra_slideshow_secs() -> u32 {
    15
}
fn default_extra_monitor_idx() -> usize {
    1
}

/// Persisted Big Screen display, Surround/Ultrawide focus, Extra Screen, Idle Dimming,
/// Monitor Power-Off (DPMS), and Keep-PC-Unlocked configuration.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BigScreenDisplayConfig {
    /// Focused center cockpit width mode on ultrawide / NVIDIA Surround displays.
    #[serde(default)]
    pub focused_layout_mode: FocusedLayoutMode,
    /// When true on Surround / 32:9+ setups, expands Big Screen vertically & horizontally
    /// across side-screens with ambient 5K backdrop + optional side-wing companion panels.
    #[serde(default = "default_true")]
    pub cover_side_screens: bool,
    /// Auto-cycle interval (seconds) across all 5K2K artworks per sim in Big Screen (`0` = manual).
    #[serde(default = "default_art_cycle_secs")]
    pub art_cycle_secs: u32,

    /// Extra Screen companion mode (Clock, 5K Art Slideshow, or Clock + Slideshow).
    #[serde(default)]
    pub extra_screen_mode: ExtraScreenMode,
    /// Auto-open Extra Screen window (on selected secondary display) whenever Big Screen opens.
    #[serde(default)]
    pub extra_screen_auto_open: bool,
    /// Target monitor index in `live_displays` for Extra Screen (defaults to display #2 / index 1).
    #[serde(default = "default_extra_monitor_idx")]
    pub extra_screen_monitor_idx: usize,
    /// Slideshow rotation interval (seconds) for Extra Screen.
    #[serde(default = "default_extra_slideshow_secs")]
    pub extra_screen_slideshow_secs: u32,
    /// Optional custom image folder for Extra Screen slideshow (empty = all 30 5K2K sim artworks).
    #[serde(default)]
    pub extra_screen_custom_folder: String,

    /// Stage 1: Dim Big Screen & Extra Screen after `idle_dim_minutes` of inactivity.
    #[serde(default = "default_true")]
    pub idle_dim_enabled: bool,
    /// Minutes of inactivity before dimming (default 30 min).
    #[serde(default = "default_dim_minutes")]
    pub idle_dim_minutes: u32,
    /// Dimming veil opacity percentage (`40..=92`, default 76%).
    #[serde(default = "default_dim_opacity")]
    pub idle_dim_opacity_pct: u8,

    /// Stage 2: Black out screens (and optionally power off monitors) after `idle_blackout_minutes`.
    #[serde(default = "default_true")]
    pub idle_blackout_enabled: bool,
    /// Minutes of inactivity before full blackout / monitor power-off (default 120 min = 2 hours).
    #[serde(default = "default_blackout_minutes")]
    pub idle_blackout_minutes: u32,
    /// Send Win32 `SC_MONITORPOWER` DPMS power-off command when blackout triggers.
    #[serde(default = "default_true")]
    pub power_off_monitors_on_blackout: bool,

    /// User opt-in: Prevent Windows from locking the session or going to sleep while Rigmaster runs.
    /// Does NOT interfere with Rigmaster's own 30m Dim / 2h Blackout & Monitor Power-Off timers!
    #[serde(default)]
    pub keep_pc_unlocked: bool,
}

impl Default for BigScreenDisplayConfig {
    fn default() -> Self {
        Self {
            focused_layout_mode: FocusedLayoutMode::Auto,
            cover_side_screens: true,
            art_cycle_secs: default_art_cycle_secs(),
            extra_screen_mode: ExtraScreenMode::ClockAndSlideshow,
            extra_screen_auto_open: false,
            extra_screen_monitor_idx: default_extra_monitor_idx(),
            extra_screen_slideshow_secs: default_extra_slideshow_secs(),
            extra_screen_custom_folder: String::new(),
            idle_dim_enabled: true,
            idle_dim_minutes: default_dim_minutes(),
            idle_dim_opacity_pct: default_dim_opacity(),
            idle_blackout_enabled: true,
            idle_blackout_minutes: default_blackout_minutes(),
            power_off_monitors_on_blackout: true,
            keep_pc_unlocked: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ScreenIdlePhase {
    #[default]
    Active,
    Dimmed,
    Blackout,
}

impl ScreenIdlePhase {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Dimmed => "Dimmed (Idle)",
            Self::Blackout => "Screen Off / Blackout",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScreenPowerSnapshot {
    pub phase: ScreenIdlePhase,
    pub idle_secs: u64,
    pub secs_until_dim: Option<u64>,
    pub secs_until_blackout: Option<u64>,
    pub monitors_powered_off: bool,
    pub keep_unlocked_active: bool,
}

/// Evaluates pure idle phase transition logic (unit-testable without Win32 calls).
pub fn evaluate_idle_phase(
    cfg: &BigScreenDisplayConfig,
    big_screen_active: bool,
    game_running: bool,
    idle_secs: u64,
    manual_override: Option<ScreenIdlePhase>,
) -> (ScreenIdlePhase, Option<u64>, Option<u64>) {
    if game_running {
        return (ScreenIdlePhase::Active, None, None);
    }
    if let Some(ov) = manual_override {
        return (ov, None, None);
    }
    if !big_screen_active {
        return (ScreenIdlePhase::Active, None, None);
    }

    let dim_thresh = if cfg.idle_dim_enabled && cfg.idle_dim_minutes > 0 {
        Some((cfg.idle_dim_minutes as u64) * 60)
    } else {
        None
    };
    let black_thresh = if cfg.idle_blackout_enabled && cfg.idle_blackout_minutes > 0 {
        Some((cfg.idle_blackout_minutes as u64) * 60)
    } else {
        None
    };

    let phase = if let Some(bt) = black_thresh {
        if idle_secs >= bt {
            ScreenIdlePhase::Blackout
        } else if let Some(dt) = dim_thresh {
            if idle_secs >= dt {
                ScreenIdlePhase::Dimmed
            } else {
                ScreenIdlePhase::Active
            }
        } else {
            ScreenIdlePhase::Active
        }
    } else if let Some(dt) = dim_thresh {
        if idle_secs >= dt {
            ScreenIdlePhase::Dimmed
        } else {
            ScreenIdlePhase::Active
        }
    } else {
        ScreenIdlePhase::Active
    };

    let secs_until_dim = dim_thresh.and_then(|dt| dt.checked_sub(idle_secs));
    let secs_until_blackout = black_thresh.and_then(|bt| bt.checked_sub(idle_secs));
    (phase, secs_until_dim, secs_until_blackout)
}

/// Stateful real-activity tracker, OLED/screen dimming controller, physical monitor DPMS power
/// controller, and optional Windows Keep-Unlocked heartbeat manager.
pub struct ScreenPowerManager {
    last_real_activity: Instant,
    last_cursor: Option<(i32, i32)>,
    last_input_tick: Option<u32>,
    last_steer_deg: f32,
    ignore_input_until: Instant,
    last_keep_awake_pulse: Instant,
    monitors_powered_off: bool,
    last_exec_state_unlocked: bool,
    manual_override: Option<ScreenIdlePhase>,
    manual_override_set_at: Instant,
}

impl ScreenPowerManager {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            last_real_activity: now,
            last_cursor: get_cursor_pos_win(),
            last_input_tick: get_last_input_tick_win(),
            last_steer_deg: 0.0,
            ignore_input_until: now,
            last_keep_awake_pulse: now,
            monitors_powered_off: false,
            last_exec_state_unlocked: false,
            manual_override: None,
            manual_override_set_at: now,
        }
    }

    pub fn wake_now(&mut self) {
        self.last_real_activity = Instant::now();
        self.manual_override = None;
        if self.monitors_powered_off {
            self.monitors_powered_off = false;
            wake_monitors_dpms();
        }
    }

    pub fn trigger_manual_phase(&mut self, phase: ScreenIdlePhase, power_off: bool) {
        let now = Instant::now();
        self.manual_override = Some(phase);
        self.manual_override_set_at = now;
        // Brief grace period so the click that triggered Test Dim / Test Off doesn't immediately wake it
        self.ignore_input_until = now + Duration::from_millis(1400);
        self.last_cursor = get_cursor_pos_win();
        self.last_input_tick = get_last_input_tick_win();
        if phase == ScreenIdlePhase::Blackout && power_off {
            set_thread_execution_keep_awake(self.last_exec_state_unlocked, false);
            turn_monitors_off_dpms();
            self.monitors_powered_off = true;
        } else if phase == ScreenIdlePhase::Active && self.monitors_powered_off {
            self.monitors_powered_off = false;
            wake_monitors_dpms();
        }
    }

    pub fn poll(
        &mut self,
        cfg: &BigScreenDisplayConfig,
        big_screen_active: bool,
        game_running: bool,
        steer_deg: f32,
        throttle_pct: f32,
        brake_pct: f32,
        clutch_pct: f32,
        handbrake_pct: f32,
        any_rig_button_pressed: bool,
    ) -> ScreenPowerSnapshot {
        let now = Instant::now();

        // 1. Detect REAL user activity (mouse move, keyboard/mouse input outside our keep-awake window, or rig input)
        let cur_cursor = get_cursor_pos_win();
        let cur_tick = get_last_input_tick_win();

        let cursor_moved = match (self.last_cursor, cur_cursor) {
            (Some((px, py)), Some((cx, cy))) => (cx - px).abs() + (cy - py).abs() >= 3,
            _ => false,
        };
        let os_input_changed = match (self.last_input_tick, cur_tick) {
            (Some(prev), Some(curr)) => curr != prev,
            _ => false,
        };
        let rig_active = (steer_deg - self.last_steer_deg).abs() > 2.8
            || throttle_pct > 5.0
            || brake_pct > 5.0
            || clutch_pct > 5.0
            || handbrake_pct > 5.0
            || any_rig_button_pressed;

        self.last_cursor = cur_cursor;
        self.last_input_tick = cur_tick;
        if (steer_deg - self.last_steer_deg).abs() > 2.8 {
            self.last_steer_deg = steer_deg;
        }

        let in_ignore_window = now < self.ignore_input_until;
        let real_activity = if in_ignore_window {
            rig_active
        } else {
            cursor_moved || os_input_changed || rig_active
        };

        if real_activity || game_running {
            self.last_real_activity = now;
            if self.manual_override.is_some()
                && now.duration_since(self.manual_override_set_at) > Duration::from_millis(1500)
            {
                self.manual_override = None;
            }
            if self.monitors_powered_off {
                self.monitors_powered_off = false;
                wake_monitors_dpms();
            }
        }

        let idle_secs = now.duration_since(self.last_real_activity).as_secs();
        let (phase, secs_until_dim, secs_until_blackout) = evaluate_idle_phase(
            cfg,
            big_screen_active,
            game_running,
            idle_secs,
            self.manual_override,
        );

        // 2. Handle Stage 2 Monitor Power-Off (DPMS) transition
        let want_monitor_off =
            phase == ScreenIdlePhase::Blackout && cfg.power_off_monitors_on_blackout;
        if want_monitor_off && !self.monitors_powered_off {
            // Release ES_DISPLAY_REQUIRED (while keeping ES_SYSTEM_REQUIRED if keep_pc_unlocked)
            // so Windows allows the physical monitors to power off cleanly without locking the PC.
            set_thread_execution_keep_awake(cfg.keep_pc_unlocked, false);
            turn_monitors_off_dpms();
            self.monitors_powered_off = true;
            self.ignore_input_until = now + Duration::from_millis(900);
        } else if !want_monitor_off && self.monitors_powered_off {
            self.monitors_powered_off = false;
            wake_monitors_dpms();
        }

        // 3. Handle Keep-PC-Unlocked (prevent Windows lock screen & idle sleep)
        if cfg.keep_pc_unlocked {
            let keep_display_flag = !want_monitor_off;
            if !self.last_exec_state_unlocked || now.duration_since(self.last_keep_awake_pulse) >= Duration::from_secs(45) {
                set_thread_execution_keep_awake(true, keep_display_flag);
                // Only send zero-delta keep-unlocked heartbeat when monitors are NOT intentionally powered off!
                if keep_display_flag {
                    self.ignore_input_until = now + Duration::from_millis(250);
                    send_silent_keep_unlocked_pulse();
                    self.last_input_tick = get_last_input_tick_win();
                }
                self.last_keep_awake_pulse = now;
                self.last_exec_state_unlocked = true;
            }
        } else if self.last_exec_state_unlocked {
            set_thread_execution_keep_awake(false, false);
            self.last_exec_state_unlocked = false;
        }

        ScreenPowerSnapshot {
            phase,
            idle_secs,
            secs_until_dim,
            secs_until_blackout,
            monitors_powered_off: self.monitors_powered_off,
            keep_unlocked_active: cfg.keep_pc_unlocked,
        }
    }
}

#[cfg(windows)]
fn get_cursor_pos_win() -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
fn get_cursor_pos_win() -> Option<(i32, i32)> {
    None
}

#[cfg(windows)]
fn get_last_input_tick_win() -> Option<u32> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut lii = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        if GetLastInputInfo(&mut lii).as_bool() {
            Some(lii.dwTime)
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
fn get_last_input_tick_win() -> Option<u32> {
    None
}

#[cfg(windows)]
fn set_thread_execution_keep_awake(system_awake: bool, display_awake: bool) {
    use windows::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };
    unsafe {
        let mut flags = ES_CONTINUOUS;
        if system_awake {
            flags |= ES_SYSTEM_REQUIRED;
        }
        if display_awake {
            flags |= ES_DISPLAY_REQUIRED;
        }
        let _ = SetThreadExecutionState(flags);
    }
}

#[cfg(not(windows))]
fn set_thread_execution_keep_awake(_system_awake: bool, _display_awake: bool) {}

#[cfg(windows)]
fn send_silent_keep_unlocked_pulse() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
    };
    unsafe {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
fn send_silent_keep_unlocked_pulse() {}

/// Turns physical monitors off via official Win32 DPMS `SC_MONITORPOWER = 2`.
pub fn turn_monitors_off_dpms() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_BROADCAST, SC_MONITORPOWER, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SYSCOMMAND,
        };
        let mut res = 0usize;
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SYSCOMMAND,
            WPARAM(SC_MONITORPOWER as usize),
            LPARAM(2), // 2 = Power Off
            SMTO_ABORTIFHUNG,
            500,
            Some(&mut res),
        );
    }
}

/// Wakes physical monitors back on via Win32 `SC_MONITORPOWER = -1` + harmless mouse wake event.
pub fn wake_monitors_dpms() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_BROADCAST, SC_MONITORPOWER, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SYSCOMMAND,
        };
        let mut res = 0usize;
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SYSCOMMAND,
            WPARAM(SC_MONITORPOWER as usize),
            LPARAM(-1), // -1 = Power On
            SMTO_ABORTIFHUNG,
            500,
            Some(&mut res),
        );
        send_silent_keep_unlocked_pulse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bigscreen_idle_dim_and_blackout_transitions() {
        let cfg = BigScreenDisplayConfig::default();
        assert_eq!(cfg.idle_dim_minutes, 30);
        assert_eq!(cfg.idle_blackout_minutes, 120);
        assert!(cfg.power_off_monitors_on_blackout);
        assert!(!cfg.keep_pc_unlocked);

        // Active at 10m
        let (p, to_dim, to_blk) = evaluate_idle_phase(&cfg, true, false, 600, None);
        assert_eq!(p, ScreenIdlePhase::Active);
        assert_eq!(to_dim, Some(1200));
        assert_eq!(to_blk, Some(6600));

        // Dimmed at 30m (1800s)
        let (p, to_dim, to_blk) = evaluate_idle_phase(&cfg, true, false, 1800, None);
        assert_eq!(p, ScreenIdlePhase::Dimmed);
        assert_eq!(to_dim, Some(0));
        assert_eq!(to_blk, Some(5400));

        // Blackout at 2h (7200s)
        let (p, _, to_blk) = evaluate_idle_phase(&cfg, true, false, 7200, None);
        assert_eq!(p, ScreenIdlePhase::Blackout);
        assert_eq!(to_blk, Some(0));

        // Never dim or blackout while a sim game is running
        let (p, _, _) = evaluate_idle_phase(&cfg, true, true, 99999, None);
        assert_eq!(p, ScreenIdlePhase::Active);

        // Never dim when Big Screen is closed
        let (p, _, _) = evaluate_idle_phase(&cfg, false, false, 99999, None);
        assert_eq!(p, ScreenIdlePhase::Active);
    }
}

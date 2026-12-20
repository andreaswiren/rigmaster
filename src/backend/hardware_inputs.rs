use crate::backend::fanatec_hid_tuning::FanatecSlotTuning;
use crate::backend::hardware_catalog::{self, DetectedRigProfile};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CurvePreset {
    Linear,
    Progressive,
    SCurve,
    RallyQuickBite,
}

impl CurvePreset {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Progressive => "Progressive",
            Self::SCurve => "S-Curve",
            Self::RallyQuickBite => "Rally Bite",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MozaHandbrakeConfig {
    pub preset: CurvePreset,
    pub deadzone_min: f32,
    pub deadzone_max: f32,
    pub invert: bool,
}

impl Default for MozaHandbrakeConfig {
    fn default() -> Self {
        Self {
            preset: CurvePreset::Progressive,
            deadzone_min: 0.04,
            deadzone_max: 0.96,
            invert: false,
        }
    }
}

impl MozaHandbrakeConfig {
    pub fn evaluate(&self, raw_01: f32) -> f32 {
        let x = if self.invert { 1.0 - raw_01 } else { raw_01 }.clamp(0.0, 1.0);
        if x <= self.deadzone_min {
            return 0.0;
        }
        if x >= self.deadzone_max {
            return 1.0;
        }
        let span = (self.deadzone_max - self.deadzone_min).max(0.05);
        let t = ((x - self.deadzone_min) / span).clamp(0.0, 1.0);
        match self.preset {
            CurvePreset::Linear => t,
            CurvePreset::Progressive => t.powf(1.85),
            CurvePreset::SCurve => t * t * (3.0 - 2.0 * t),
            CurvePreset::RallyQuickBite => t.powf(0.55),
        }
    }
}

fn default_invert_x() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WheelMouseConfig {
    pub enabled: bool,
    pub use_analog_stick: bool,
    pub use_pov_hat: bool,
    pub speed_px: f32,
    pub deadzone: f32,
    pub left_click_btn: u32,
    pub right_click_btn: u32,
    /// Fanatec PBME / ClubSport analog thumbstick `Rx` is inverted horizontally on DirectInput8
    /// (pushing right lowers `Rx` from 0.5 -> 0.0), so `invert_x` defaults to `true`.
    #[serde(default = "default_invert_x")]
    pub invert_x: bool,
    #[serde(default)]
    pub invert_y: bool,
}

impl Default for WheelMouseConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            use_analog_stick: true,
            use_pov_hat: true,
            speed_px: 14.0,
            deadzone: 0.14,
            left_click_btn: 27,
            right_click_btn: 28,
            invert_x: true,
            invert_y: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FanatecDeviceSnapshot {
    pub sdk_dll_loaded: bool,
    pub connected: bool,
    pub name: String,
    pub product_id: u16,
    pub base_type: i32,
    pub steering_wheel_type: i32,
    pub pedals_type: i32,
    pub firmware: String,
    pub torque_level: u16,
    pub boost_kit: bool,
    pub max_torque_nm: f32,
    pub full_force_supported: bool,
    pub auto_setup_available: bool,
    pub auto_setup_active: bool,
    pub virtual_mouse_driver_ok: bool,
    pub rev_stripe: bool,
    pub combined_pedals: bool,
    pub paddles_as_sq: bool,
    // Complete 23-byte Fanatec Tuning Menu block (FS_WHEEL_TUNING_MENU_DATA)
    pub setup_index: u8, // 1..5 = S_1..S_5, 6 = A_S
    pub sen: u16,        // 0 = AUTO, else 90..2520 deg
    pub ff: u8,          // 0..100%
    pub sho: u8,         // 0..100% Vibration/Shock
    pub bli: u8,         // 0..100%, 101 = OFF
    pub ffs: u8,         // 0 = LINEAR, 1 = PEAK
    pub dri: i8,         // -5..+3, 0 = OFF
    pub for_val: u8,     // 0..120% Force Effect Strength
    pub spr: u8,         // 0..120% Spring Effect Strength
    pub dpr: u8,         // 0..120% Damper Effect Strength
    pub ndp: u8,         // 0..100% Natural Damper
    pub nfr: u8,         // 0..100% Natural Friction
    pub brf: u8,         // 0..100% Brake Force
    pub fei: u8,         // 0..100 Force Effect Intensity
    pub mps: u8,         // 0=AUTO, 1=PULSE, 2=CONST, 3=ENC
    pub apm: u8,         // 0=BITE, 1=CLU+HB, 2=BRK+THR, 3=ANALOG
    pub int_val: u8,     // 0=OFF, 1..20 Interpolation
    pub nin: u8,         // 0..100% Natural Inertia
    pub ful: u8,         // 0..100% FullForce
    pub bil: u8,         // 0=ON, 1=OFF Button Illumination
    pub rot: u8,         // 0=ON, 1=OFF Display Rotation
    pub hid_tuning_active: bool,
    pub slots: Vec<FanatecSlotTuning>,
    pub error: Option<String>,
}

impl FanatecDeviceSnapshot {
    pub fn apply_hid_slot(&mut self, active: &FanatecSlotTuning, all_slots: Vec<FanatecSlotTuning>) {
        self.hid_tuning_active = true;
        self.connected = true;
        self.setup_index = active.slot_index;
        self.sen = active.sen;
        self.ff = active.ff;
        self.sho = active.sho;
        self.bli = active.bli;
        self.ffs = active.ffs;
        self.dri = active.dri;
        self.for_val = active.for_val;
        self.spr = active.spr;
        self.dpr = active.dpr;
        self.ndp = active.ndp;
        self.nfr = active.nfr;
        self.brf = active.brf;
        self.fei = active.fei;
        self.mps = active.mps;
        self.apm = active.apm;
        self.int_val = active.int_val;
        self.nin = active.nin;
        self.ful = active.ful;
        self.bil = active.bil;
        self.rot = active.rot;
        self.slots = all_slots;
    }
}

#[derive(Clone, Debug)]
pub struct DetectedJoystick {
    pub id: u32,
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub num_axes: u32,
    pub num_buttons: u32,
    // Full 8 DirectInput8 axes normalized 0.0..1.0: [X, Y, Z, Rx, Ry, Rz, Slider0, Slider1]
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rx: f32,
    pub ry: f32,
    pub rz: f32,
    pub s0: f32,
    pub s1: f32,
    pub pov_deg: Option<u32>,
    pub buttons_mask: u64,
    pub active_buttons: Vec<u32>,
}

impl DetectedJoystick {
    pub fn axes8(&self) -> [f32; 8] {
        [self.x, self.y, self.z, self.rx, self.ry, self.rz, self.s0, self.s1]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FanatecMouseEmulDetect {
    #[default]
    Untested,
    ActiveNative,
    InactiveNative,
}

#[derive(Clone, Debug)]
pub struct HardwareTelemetrySnapshot {
    pub fanatec: FanatecDeviceSnapshot,
    pub detected_profile: DetectedRigProfile,
    pub joysticks: Vec<DetectedJoystick>,
    pub steer_deg: f32,
    pub steer_max_half_deg: f32,
    pub wheel_num_buttons: u32,
    pub wheel_buttons: Vec<u32>,
    pub wheel_tested_buttons: Vec<u32>,
    pub wheel_pov_deg: Option<u32>,
    pub wheel_stick_x: f32,
    pub wheel_stick_y: f32,
    pub fanatec_native_mouse_state: FanatecMouseEmulDetect,
    pub fanatec_native_mouse_moves: u64,
    pub mouse_emul_active: bool,
    pub mouse_emul_moving: bool,
    pub mouse_emul_cursor_moves: u64,
    pub mouse_emul_last_delta: (i32, i32),
    pub throttle_pct: f32,
    pub brake_pct: f32,
    pub clutch_pct: f32,
    pub moza_hb_connected: bool,
    pub moza_hb_name: String,
    pub moza_hb_raw: f32,
    pub moza_hb_out: f32,
    pub moza_shifter_connected: bool,
    pub moza_shifter_name: String,
    pub moza_shifter_is_sequential: bool,
    pub moza_shifter_gear: String,
    pub moza_shifter_pulse: String,
    pub moza_shifter_buttons: Vec<u32>,
    pub wheelbase_hid_connected: bool,
}

impl Default for HardwareTelemetrySnapshot {
    fn default() -> Self {
        Self {
            fanatec: FanatecDeviceSnapshot::default(),
            detected_profile: DetectedRigProfile {
                base: None,
                wheel: None,
                pedals_name: None,
                detection_source: "Scanning…".into(),
            },
            joysticks: Vec::new(),
            steer_deg: 0.0,
            steer_max_half_deg: 540.0,
            wheel_num_buttons: 32,
            wheel_buttons: Vec::new(),
            wheel_tested_buttons: Vec::new(),
            wheel_pov_deg: None,
            wheel_stick_x: 0.0,
            wheel_stick_y: 0.0,
            fanatec_native_mouse_state: FanatecMouseEmulDetect::Untested,
            fanatec_native_mouse_moves: 0,
            mouse_emul_active: false,
            mouse_emul_moving: false,
            mouse_emul_cursor_moves: 0,
            mouse_emul_last_delta: (0, 0),
            throttle_pct: 0.0,
            brake_pct: 0.0,
            clutch_pct: 0.0,
            moza_hb_connected: false,
            moza_hb_name: "Moza HBP Handbrake".into(),
            moza_hb_raw: 0.0,
            moza_hb_out: 0.0,
            moza_shifter_connected: false,
            moza_shifter_name: "Moza Shifter".into(),
            moza_shifter_is_sequential: false,
            moza_shifter_gear: "N".into(),
            moza_shifter_pulse: String::new(),
            moza_shifter_buttons: Vec::new(),
            wheelbase_hid_connected: false,
        }
    }
}

// Mirror of FsbDeviceInfo (Pack = 1) from src/Rigmaster.Fanatec.Native/FanatecBridge.cpp
#[repr(C, packed)]
struct FsbDeviceInfo {
    name: [u16; 512],
    product_id: u16,
    device_type: i32,
    wheel_type: i32,
    base_type: i32,
    steering_wheel_type: i32,
    pedals_type: i32,
    fw_major: u16,
    fw_minor: u16,
    fw_patch: u16,
    fw_rev: u16,
    torque_level: u16,
    boost_kit: i32,
    full_force: i32,
    max_torque_nm: f32,
}

#[derive(Clone, Debug)]
pub enum FanatecWriteCmd {
    SetParam {
        param_id: i32,
        offset: usize,
        value: i32,
        label: String,
    },
    SetRawByte {
        offset: usize,
        value: u8,
        label: String,
    },
    SetSlotParam {
        slot_index: u8, // 1..=5 = S_1..S_5, 6 = A_S
        param_id: Option<i32>,
        offset: usize,
        value: i32,
        label: String,
    },
    CopySlot {
        from_slot: u8,
        to_slot: u8,
    },
    SelectSlot {
        slot_index: u8, // 1..=5 = S_1..S_5, 6 = A_S
    },
    ScanAllSlots,
    ResetDefaults,
}

pub struct FanatecBridge {
    _lib: libloading::Library,
    connect: unsafe extern "C" fn() -> i32,
    disconnect: unsafe extern "C" fn(),
    is_connected: unsafe extern "C" fn() -> i32,
    get_info: unsafe extern "C" fn(*mut FsbDeviceInfo) -> i32,
    is_auto_setup: unsafe extern "C" fn() -> i32,
    is_auto_setup_active: Option<unsafe extern "C" fn() -> i32>,
    tuning_get: unsafe extern "C" fn(*mut u8) -> i32,
    tuning_set: Option<unsafe extern "C" fn(*const u8) -> i32>,
    tuning_set_param: unsafe extern "C" fn(i32, i32) -> i32,
    tuning_set_defaults: Option<unsafe extern "C" fn() -> i32>,
}

impl FanatecBridge {
    pub fn try_load() -> Option<Self> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("RigmasterFanatec.dll"));
            }
        }
        candidates.push(PathBuf::from("RigmasterFanatec.dll"));
        candidates.push(PathBuf::from(r"src\Rigmaster.Fanatec.Native\bin\x64\Release\RigmasterFanatec.dll"));
        candidates.push(PathBuf::from(r"dist\Rigmaster-1.0.0\RigmasterFanatec.dll"));

        for path in candidates {
            if !path.exists() {
                continue;
            }
            unsafe {
                if let Ok(lib) = libloading::Library::new(&path) {
                    let connect = *lib.get::<unsafe extern "C" fn() -> i32>(b"Fsb_Connect\0").ok()?;
                    let disconnect = *lib.get::<unsafe extern "C" fn()>(b"Fsb_Disconnect\0").ok()?;
                    let is_connected = *lib.get::<unsafe extern "C" fn() -> i32>(b"Fsb_IsConnected\0").ok()?;
                    let get_info = *lib.get::<unsafe extern "C" fn(*mut FsbDeviceInfo) -> i32>(b"Fsb_GetDeviceInfo\0").ok()?;
                    let is_auto_setup = *lib.get::<unsafe extern "C" fn() -> i32>(b"Fsb_IsAutoSetupAvailable\0").ok()?;
                    let is_auto_setup_active = lib
                        .get::<unsafe extern "C" fn() -> i32>(b"Fsb_IsAutoSetupActive\0")
                        .ok()
                        .map(|f| *f);
                    let tuning_get = *lib.get::<unsafe extern "C" fn(*mut u8) -> i32>(b"Fsb_TuningGet\0").ok()?;
                    let tuning_set = lib
                        .get::<unsafe extern "C" fn(*const u8) -> i32>(b"Fsb_TuningSet\0")
                        .ok()
                        .map(|f| *f);
                    let tuning_set_param = *lib.get::<unsafe extern "C" fn(i32, i32) -> i32>(b"Fsb_TuningSetParam\0").ok()?;
                    let tuning_set_defaults = lib
                        .get::<unsafe extern "C" fn() -> i32>(b"Fsb_TuningSetDefaults\0")
                        .ok()
                        .map(|f| *f);
                    return Some(Self {
                        _lib: lib,
                        connect,
                        disconnect,
                        is_connected,
                        get_info,
                        is_auto_setup,
                        is_auto_setup_active,
                        tuning_get,
                        tuning_set,
                        tuning_set_param,
                        tuning_set_defaults,
                    });
                }
            }
        }
        None
    }

    pub fn snapshot(&self) -> FanatecDeviceSnapshot {
        let mut snap = FanatecDeviceSnapshot {
            sdk_dll_loaded: true,
            virtual_mouse_driver_ok: check_fanatec_virtual_mouse_driver(),
            ..Default::default()
        };
        if let Some((rev, comb, sq)) = read_fanatec_wheel_settings_json() {
            snap.rev_stripe = rev;
            snap.combined_pedals = comb;
            snap.paddles_as_sq = sq;
        }
        unsafe {
            if (self.is_connected)() == 0 {
                let rc = (self.connect)();
                if rc != 0 {
                    snap.error = Some(format!("No Fanatec wheel base detected (rc={rc})"));
                    return snap;
                }
            }
            snap.connected = true;
            let mut info: FsbDeviceInfo = std::mem::zeroed();
            if (self.get_info)(&mut info) == 0 {
                let name_arr = info.name;
                let len = name_arr.iter().position(|&c| c == 0).unwrap_or(name_arr.len());
                snap.name = String::from_utf16_lossy(&name_arr[..len]);
                snap.product_id = info.product_id;
                snap.base_type = info.base_type;
                snap.steering_wheel_type = info.steering_wheel_type;
                snap.pedals_type = info.pedals_type;
                let maj = info.fw_major;
                let min = info.fw_minor;
                let pat = info.fw_patch;
                let rev = info.fw_rev;
                snap.firmware = if rev > 0 {
                    format!("{maj}.{min}.{pat}.{rev}")
                } else {
                    format!("{maj}.{min}.{pat}")
                };
                snap.torque_level = info.torque_level;
                snap.boost_kit = info.boost_kit != 0;
                snap.max_torque_nm = info.max_torque_nm;
                snap.full_force_supported = info.full_force != 0;
            }
            snap.auto_setup_available = (self.is_auto_setup)() != 0;
            snap.auto_setup_active = self.is_auto_setup_active.map(|f| f() != 0).unwrap_or(false);

            let mut raw = [0u8; 64];
            if (self.tuning_get)(raw.as_mut_ptr()) == 0 {
                Self::apply_raw_tuning(&mut snap, &raw);
            }
        }
        snap
    }

    /// Lightweight ~6Hz tuning-only poll (zero registry/file I/O) for instant OSD feedback
    /// when adjusting settings directly on the Fanatec steering wheel tuning menu.
    pub fn poll_tuning_into(&self, snap: &mut FanatecDeviceSnapshot) -> bool {
        if !snap.connected {
            return false;
        }
        unsafe {
            let mut raw = [0u8; 64];
            if (self.tuning_get)(raw.as_mut_ptr()) == 0 {
                Self::apply_raw_tuning(snap, &raw);
                return true;
            }
        }
        false
    }

    fn apply_raw_tuning(snap: &mut FanatecDeviceSnapshot, raw: &[u8; 64]) {
        snap.setup_index = raw[0];
        snap.sen = if raw[1] >= 253 { 0 } else { (raw[1] as u16) * 10 };
        snap.ff = raw[2];
        snap.sho = raw[3];
        snap.bli = raw[4];
        snap.ffs = raw[5];
        snap.dri = raw[7] as i8;
        snap.for_val = raw[8];
        snap.spr = raw[9];
        snap.dpr = raw[10];
        snap.ndp = raw[11];
        snap.nfr = raw[12];
        snap.brf = raw[13];
        snap.fei = raw[15];
        snap.mps = raw[16];
        snap.apm = raw[17];
        snap.int_val = raw[18];
        snap.nin = raw[19];
        snap.ful = raw[20];
        snap.bil = raw[21];
        snap.rot = raw[22];
    }

    pub fn set_param(&self, param_id: i32, value: i32) -> Result<(), String> {
        unsafe {
            let rc = (self.tuning_set_param)(param_id, value);
            if rc == 0 { Ok(()) } else { Err(format!("Fanatec SDK returned error {rc}")) }
        }
    }

    /// Applies any Fanatec tuning write (single FS_TM_PARAM or full 64-byte block write for BRF/BLI/APM)
    /// and verifies whether the wheel base accepted it.
    pub fn apply_write(&self, cmd: &FanatecWriteCmd) -> Result<String, String> {
        unsafe {
            match cmd {
                FanatecWriteCmd::SetParam {
                    param_id,
                    offset,
                    value,
                    label,
                } => {
                    let rc = (self.tuning_set_param)(*param_id, *value);
                    if rc == 0 {
                        return Ok(format!("Fanatec {label} → {value} ✓"));
                    }
                    // Fallback: read-modify-write full 64-byte block
                    if let Some(set_fn) = self.tuning_set {
                        let mut raw = [0u8; 64];
                        if (self.tuning_get)(raw.as_mut_ptr()) == 0 && *offset < 64 {
                            raw[*offset] = *value as u8;
                            let rc2 = set_fn(raw.as_ptr());
                            if rc2 == 0 {
                                return Ok(format!("Fanatec {label} → {value} ✓"));
                            }
                        }
                    }
                    Err(format!("Fanatec base rejected {label}={value} (rc={rc})"))
                }
                FanatecWriteCmd::SetRawByte { offset, value, label } => {
                    let Some(set_fn) = self.tuning_set else {
                        return Err("Fsb_TuningSet not exported by RigmasterFanatec.dll".into());
                    };
                    let mut raw = [0u8; 64];
                    let grc = (self.tuning_get)(raw.as_mut_ptr());
                    if grc != 0 {
                        return Err(format!("Failed to read tuning block (rc={grc})"));
                    }
                    if *offset >= 64 {
                        return Err("Invalid tuning byte offset".into());
                    }
                    let prev = raw[*offset];
                    raw[*offset] = *value;
                    let src = set_fn(raw.as_ptr());
                    if src != 0 {
                        return Err(format!(
                            "Fanatec SDK rejected {label}→{value} (rc={src}; Fanatec firmware restricts {label} in Auto-Setup)"
                        ));
                    }
                    // Re-read to confirm firmware accepted byte (Fanatec SDK marks BRF/BLI/APM as firmware-restricted on some bases)
                    let mut verify = [0u8; 64];
                    if (self.tuning_get)(verify.as_mut_ptr()) == 0 && verify[*offset] == prev && prev != *value {
                        return Err(format!(
                            "Sent {label}→{value}, but DD2 firmware locked {label} at {prev} (change via wheel Tuning Menu or Fanatec App)"
                        ));
                    }
                    Ok(format!("Fanatec {label} → {value} ✓"))
                }
                FanatecWriteCmd::SetSlotParam { param_id, offset, value, label, .. } => {
                    if let Some(pid) = param_id {
                        self.apply_write(&FanatecWriteCmd::SetParam {
                            param_id: *pid,
                            offset: *offset,
                            value: *value,
                            label: label.clone(),
                        })
                    } else {
                        self.apply_write(&FanatecWriteCmd::SetRawByte {
                            offset: *offset,
                            value: *value as u8,
                            label: label.clone(),
                        })
                    }
                }
                FanatecWriteCmd::CopySlot { from_slot, to_slot } => {
                    Err(format!(
                        "Copy {} → {} requires Fanatec HID interface",
                        crate::backend::fanatec_hid_tuning::slot_index_to_label(*from_slot),
                        crate::backend::fanatec_hid_tuning::slot_index_to_label(*to_slot)
                    ))
                }
                FanatecWriteCmd::SelectSlot { slot_index } => {
                    Err(format!(
                        "Switch to {} requires Fanatec HID interface",
                        crate::backend::fanatec_hid_tuning::slot_index_to_label(*slot_index)
                    ))
                }
                FanatecWriteCmd::ScanAllSlots => {
                    Err("Slot scan requires Fanatec HID interface".into())
                }
                FanatecWriteCmd::ResetDefaults => {
                    if let Some(def_fn) = self.tuning_set_defaults {
                        let rc = def_fn();
                        if rc == 0 {
                            Ok("Reset Fanatec Auto-Setup tuning to factory defaults ✓".into())
                        } else {
                            Err(format!("Fanatec Reset Defaults returned rc={rc}"))
                        }
                    } else {
                        Err("Fsb_TuningSetDefaults not available".into())
                    }
                }
            }
        }
    }
}

/// Checks if the Fanatec Wheel Virtual Mouse driver (`ROOT\FANATEC_WHEEL_VIRTUAL_MOUSE`) is registered & active.
fn check_fanatec_virtual_mouse_driver() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW};
        use windows::core::PCWSTR;
        let sub: Vec<u16> = "SYSTEM\\CurrentControlSet\\Services\\FWVirtualInputDevice\\Enum\0"
            .encode_utf16()
            .collect();
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(sub.as_ptr()), Some(0), KEY_READ, &mut hkey).is_ok() {
            let _ = RegCloseKey(hkey);
            return true;
        }
    }
    false
}

fn read_fanatec_wheel_settings_json() -> Option<(bool, bool, bool)> {
    let text = std::fs::read_to_string(r"C:\Users\Public\Fanatec\OneFanatec\settings\wheel_settings.json").ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some((
        v.get("SteeringWheelRevStripe").and_then(|x| x.as_bool()).unwrap_or(false),
        v.get("CombinedPedals").and_then(|x| x.as_bool()).unwrap_or(false),
        v.get("ShifterPaddlesAsShifterSQ").and_then(|x| x.as_bool()).unwrap_or(false),
    ))
}

impl Drop for FanatecBridge {
    fn drop(&mut self) {
        unsafe {
            (self.disconnect)();
        }
    }
}

// ===================== DIRECTINPUT 8 BACKEND (8 AXES + 128 BUTTONS) =====================
#[cfg(windows)]
struct DiDeviceEntry {
    id: u32,
    name: String,
    vid: u16,
    pid: u16,
    num_axes: u32,
    num_buttons: u32,
    dev: windows::Win32::Devices::HumanInterfaceDevice::IDirectInputDevice8W,
}

#[cfg(windows)]
struct DirectInput8Manager {
    _di: windows::Win32::Devices::HumanInterfaceDevice::IDirectInput8W,
    devices: Vec<DiDeviceEntry>,
    _data_format_storage: Box<DiJoy2DataFormat>,
}

#[cfg(windows)]
struct DiJoy2DataFormat {
    objs: Vec<windows::Win32::Devices::HumanInterfaceDevice::DIOBJECTDATAFORMAT>,
    fmt: windows::Win32::Devices::HumanInterfaceDevice::DIDATAFORMAT,
}

#[cfg(windows)]
impl DiJoy2DataFormat {
    fn new() -> Box<Self> {
        use windows::Win32::Devices::HumanInterfaceDevice::{
            DIDF_ABSAXIS, DIDATAFORMAT, DIDFT_ANYINSTANCE, DIDFT_AXIS, DIDFT_BUTTON, DIDFT_POV,
            DIJOYSTATE2, DIOBJECTDATAFORMAT,
        };
        const DIDFT_OPTIONAL: u32 = 0x8000_0000;
        use windows::core::GUID;

        // Standard DirectInput8 axis/POV GUIDs
        static GUID_X: GUID = GUID::from_u128(0xA36D02E0_C9F3_11CF_BFC7_444553540000);
        static GUID_Y: GUID = GUID::from_u128(0xA36D02E1_C9F3_11CF_BFC7_444553540000);
        static GUID_Z: GUID = GUID::from_u128(0xA36D02E2_C9F3_11CF_BFC7_444553540000);
        static GUID_RX: GUID = GUID::from_u128(0xA36D02F4_C9F3_11CF_BFC7_444553540000);
        static GUID_RY: GUID = GUID::from_u128(0xA36D02F5_C9F3_11CF_BFC7_444553540000);
        static GUID_RZ: GUID = GUID::from_u128(0xA36D02E3_C9F3_11CF_BFC7_444553540000);
        static GUID_SLIDER: GUID = GUID::from_u128(0xA36D02E4_C9F3_11CF_BFC7_444553540000);
        static GUID_POV: GUID = GUID::from_u128(0xA36D02F2_C9F3_11CF_BFC7_444553540000);

        let axis_flags = DIDFT_AXIS | DIDFT_ANYINSTANCE | DIDFT_OPTIONAL;
        let pov_flags = DIDFT_POV | DIDFT_ANYINSTANCE | DIDFT_OPTIONAL;
        let btn_flags = DIDFT_BUTTON | DIDFT_ANYINSTANCE | DIDFT_OPTIONAL;

        let mut objs = Vec::with_capacity(8 + 4 + 128);
        // 8 axes (offsets in DIJOYSTATE2: 0, 4, 8, 12, 16, 20, 24, 28)
        let axis_defs: [(&GUID, u32); 8] = [
            (&GUID_X, 0),
            (&GUID_Y, 4),
            (&GUID_Z, 8),
            (&GUID_RX, 12),
            (&GUID_RY, 16),
            (&GUID_RZ, 20),
            (&GUID_SLIDER, 24),
            (&GUID_SLIDER, 28),
        ];
        for (g, off) in axis_defs {
            objs.push(DIOBJECTDATAFORMAT {
                pguid: g as *const GUID,
                dwOfs: off,
                dwType: axis_flags,
                dwFlags: 0,
            });
        }
        // 4 POVs (offsets 32..48)
        for i in 0..4u32 {
            objs.push(DIOBJECTDATAFORMAT {
                pguid: &GUID_POV as *const GUID,
                dwOfs: 32 + i * 4,
                dwType: pov_flags,
                dwFlags: 0,
            });
        }
        // 128 buttons (offsets 48..176)
        for i in 0..128u32 {
            objs.push(DIOBJECTDATAFORMAT {
                pguid: std::ptr::null(),
                dwOfs: 48 + i,
                dwType: btn_flags,
                dwFlags: 0,
            });
        }

        let mut boxed = Box::new(Self {
            objs,
            fmt: DIDATAFORMAT::default(),
        });
        boxed.fmt = DIDATAFORMAT {
            dwSize: std::mem::size_of::<DIDATAFORMAT>() as u32,
            dwObjSize: std::mem::size_of::<DIOBJECTDATAFORMAT>() as u32,
            dwFlags: DIDF_ABSAXIS,
            dwDataSize: std::mem::size_of::<DIJOYSTATE2>() as u32,
            dwNumObjs: boxed.objs.len() as u32,
            rgodf: boxed.objs.as_mut_ptr(),
        };
        boxed
    }
}

#[cfg(windows)]
impl DirectInput8Manager {
    fn try_new() -> Option<Self> {
        use windows::Win32::Devices::HumanInterfaceDevice::{
            DI8DEVCLASS_GAMECTRL, DIDEVCAPS, DIDEVICEINSTANCEW, DIEDFL_ATTACHEDONLY,
            DISCL_BACKGROUND, DISCL_NONEXCLUSIVE, DirectInput8Create, IDirectInput8W,
            IDirectInputDevice8W,
        };
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::core::{BOOL, Interface};

        unsafe {
            let hmod = GetModuleHandleW(None).ok()?;
            let mut raw_di: *mut core::ffi::c_void = std::ptr::null_mut();
            DirectInput8Create(
                hmod.into(),
                0x0800,
                &IDirectInput8W::IID,
                &mut raw_di,
                None,
            )
            .ok()?;
            let di: IDirectInput8W = IDirectInput8W::from_raw(raw_di);

            let mut instances: Vec<DIDEVICEINSTANCEW> = Vec::new();
            unsafe extern "system" fn enum_cb(
                inst: *mut DIDEVICEINSTANCEW,
                ctx: *mut core::ffi::c_void,
            ) -> BOOL {
                if !inst.is_null() && !ctx.is_null() {
                    let list = unsafe { &mut *(ctx as *mut Vec<DIDEVICEINSTANCEW>) };
                    list.push(unsafe { *inst });
                }
                BOOL(1)
            }

            let _ = di.EnumDevices(
                DI8DEVCLASS_GAMECTRL,
                Some(enum_cb),
                &mut instances as *mut _ as *mut core::ffi::c_void,
                DIEDFL_ATTACHEDONLY,
            );

            let mut df = DiJoy2DataFormat::new();
            let mut devices = Vec::new();
            for (idx, inst) in instances.into_iter().enumerate() {
                let mut dev_opt: Option<IDirectInputDevice8W> = None;
                if di.CreateDevice(&inst.guidInstance, &mut dev_opt, None).is_err() {
                    continue;
                }
                let Some(dev) = dev_opt else { continue };
                if dev.SetDataFormat(&mut df.fmt).is_err() {
                    continue;
                }
                let _ = dev.SetCooperativeLevel(HWND::default(), DISCL_BACKGROUND | DISCL_NONEXCLUSIVE);
                let _ = dev.Acquire();

                let mut caps = DIDEVCAPS {
                    dwSize: std::mem::size_of::<DIDEVCAPS>() as u32,
                    ..Default::default()
                };
                let _ = dev.GetCapabilities(&mut caps);

                // Extract USB VID/PID from guidProduct.data1 = (PID << 16) | VID
                let d1 = inst.guidProduct.data1;
                let vid = (d1 & 0xFFFF) as u16;
                let pid = ((d1 >> 16) & 0xFFFF) as u16;

                let pname = inst.tszProductName;
                let len = pname.iter().position(|&c| c == 0).unwrap_or(pname.len());
                let name = String::from_utf16_lossy(&pname[..len]).trim().to_string();

                devices.push(DiDeviceEntry {
                    id: idx as u32,
                    name,
                    vid,
                    pid,
                    num_axes: caps.dwAxes,
                    num_buttons: caps.dwButtons,
                    dev,
                });
            }

            Some(Self {
                _di: di,
                devices,
                _data_format_storage: df,
            })
        }
    }

    fn poll_all(&self) -> Vec<DetectedJoystick> {
        use windows::Win32::Devices::HumanInterfaceDevice::DIJOYSTATE2;
        let mut out = Vec::with_capacity(self.devices.len());

        for entry in &self.devices {
            unsafe {
                let _ = entry.dev.Poll();
                let mut st = DIJOYSTATE2::default();
                let res = entry.dev.GetDeviceState(
                    std::mem::size_of::<DIJOYSTATE2>() as u32,
                    &mut st as *mut _ as *mut core::ffi::c_void,
                );
                if res.is_err() {
                    let _ = entry.dev.Acquire();
                    let _ = entry.dev.Poll();
                    if entry
                        .dev
                        .GetDeviceState(
                            std::mem::size_of::<DIJOYSTATE2>() as u32,
                            &mut st as *mut _ as *mut core::ffi::c_void,
                        )
                        .is_err()
                    {
                        continue;
                    }
                }

                let norm = |v: i32| -> f32 { (v.clamp(0, 65535) as f32) / 65535.0 };
                let mut active_buttons = Vec::new();
                let mut mask: u64 = 0;
                for (i, &b) in st.rgbButtons.iter().enumerate() {
                    if (b & 0x80) != 0 {
                        active_buttons.push((i + 1) as u32);
                        if i < 64 {
                            mask |= 1u64 << i;
                        }
                    }
                }

                // Scan all 4 DirectInput POV hats (Fanatec PBME / Universal Hub can map FunkySwitch to POV0 or POV1)
                let mut pov_deg = None;
                for &pov_raw in &st.rgdwPOV {
                    if (pov_raw & 0xFFFF) != 0xFFFF && pov_raw < 36000 {
                        pov_deg = Some((pov_raw / 100) % 360);
                        break;
                    }
                }

                out.push(DetectedJoystick {
                    id: entry.id,
                    name: entry.name.clone(),
                    vid: entry.vid,
                    pid: entry.pid,
                    num_axes: entry.num_axes,
                    num_buttons: entry.num_buttons,
                    x: norm(st.lX),
                    y: norm(st.lY),
                    z: norm(st.lZ),
                    rx: norm(st.lRx),
                    ry: norm(st.lRy),
                    rz: norm(st.lRz),
                    s0: norm(st.rglSlider[0]),
                    s1: norm(st.rglSlider[1]),
                    pov_deg,
                    buttons_mask: mask,
                    active_buttons,
                });
            }
        }
        out
    }
}

/// Stateful DirectInput8 hardware poller (with adaptive rest-axis calibration, active-HID selection
/// for dual-HID Fanatec wheelbases, tested-button LED latch, native Wheel Mouse Emulation via
/// Win32 `SendInput`, Moza HBP multi-axis reading, and SGP/HGP shifter decoding).
pub struct LiveHardwarePoller {
    #[cfg(windows)]
    di8: Option<DirectInput8Manager>,
    rest_axes: HashMap<u32, [f32; 8]>,
    warmup_ticks: u32,
    seq_gear: i32,
    prev_shifter_mask: u64,
    tested_wheel_buttons: std::collections::BTreeSet<u32>,
    prev_mouse_left: bool,
    prev_mouse_right: bool,
    mouse_cursor_moves: u64,
    prev_cursor_pos: Option<(i32, i32)>,
    native_mouse_state: FanatecMouseEmulDetect,
    native_mouse_moves: u64,
    stick_deflect_static_ticks: u32,
    // 240Hz sub-pixel fractional accumulation & velocity smoothing for buttery cursor motion
    mouse_rem_x: f32,
    mouse_rem_y: f32,
    mouse_smooth_vx: f32,
    mouse_smooth_vy: f32,
    last_mouse_tick: std::time::Instant,
}

impl LiveHardwarePoller {
    pub fn new() -> Self {
        Self {
            #[cfg(windows)]
            di8: DirectInput8Manager::try_new(),
            rest_axes: HashMap::new(),
            warmup_ticks: 0,
            seq_gear: 0,
            prev_shifter_mask: 0,
            tested_wheel_buttons: std::collections::BTreeSet::new(),
            prev_mouse_left: false,
            prev_mouse_right: false,
            mouse_cursor_moves: 0,
            prev_cursor_pos: get_cursor_pos(),
            native_mouse_state: FanatecMouseEmulDetect::Untested,
            native_mouse_moves: 0,
            stick_deflect_static_ticks: 0,
            mouse_rem_x: 0.0,
            mouse_rem_y: 0.0,
            mouse_smooth_vx: 0.0,
            mouse_smooth_vy: 0.0,
            last_mouse_tick: std::time::Instant::now(),
        }
    }

    pub fn recalibrate_rest(&mut self) {
        self.rest_axes.clear();
        self.warmup_ticks = 0;
        self.native_mouse_state = FanatecMouseEmulDetect::Untested;
        self.native_mouse_moves = 0;
        self.stick_deflect_static_ticks = 0;
        #[cfg(windows)]
        {
            self.di8 = DirectInput8Manager::try_new();
        }
    }

    pub fn reset_tested_buttons(&mut self) {
        self.tested_wheel_buttons.clear();
    }

    pub fn poll(
        &mut self,
        hb_cfg: &MozaHandbrakeConfig,
        mouse_cfg: &WheelMouseConfig,
        fanatec: FanatecDeviceSnapshot,
    ) -> HardwareTelemetrySnapshot {
        let mut snap = HardwareTelemetrySnapshot {
            fanatec: fanatec.clone(),
            ..Default::default()
        };

        #[cfg(windows)]
        let joysticks = self.di8.as_ref().map(|m| m.poll_all()).unwrap_or_default();
        #[cfg(not(windows))]
        let joysticks: Vec<DetectedJoystick> = Vec::new();

        for j in &joysticks {
            if self.warmup_ticks < 10 {
                self.rest_axes.insert(j.id, j.axes8());
            } else {
                self.rest_axes.entry(j.id).or_insert(j.axes8());
            }
        }

        // 1. Detect connected wheel base + steering wheel from 5-brand catalog
        let usb_summary: Vec<(u16, u16, String)> = joysticks
            .iter()
            .map(|j| (j.vid, j.pid, j.name.clone()))
            .collect();
        snap.detected_profile = hardware_catalog::detect_connected_profile(
            fanatec.connected,
            fanatec.base_type,
            fanatec.steering_wheel_type,
            fanatec.pedals_type,
            &usb_summary,
        );

        // 2. Pick primary wheelbase DirectInput device (active motion wins over idle secondary HID collection!)
        let is_wheelbase_dev = |j: &DetectedJoystick| -> bool {
            let nl = j.name.to_lowercase();
            let is_moza_periph = j.vid == 0x346E
                && (matches!(j.pid, 0x001F | 0x0020 | 0x0022 | 0x0023)
                    || nl.contains("handbrake")
                    || nl.contains("hbp")
                    || nl.contains("shifter")
                    || nl.contains("sgp")
                    || nl.contains("hgp"));
            if is_moza_periph {
                return false;
            }
            matches!(j.vid, 0x0EB7 | 0x0483 | 0x3670 | 0x16D0 | 0x346E | 0x046D) && j.num_axes >= 1
        };

        let best_wheel_joy = joysticks
            .iter()
            .filter(|j| is_wheelbase_dev(j))
            .max_by(|a, b| {
                let score = |j: &DetectedJoystick| -> f32 {
                    let rest = self.rest_axes.get(&j.id).copied().unwrap_or([0.5; 8]);
                    let motion = (j.x - 0.5).abs() * 3.0
                        + (j.y - rest[1]).abs() * 2.0
                        + (j.rz - rest[5]).abs() * 2.0
                        + (j.z - rest[2]).abs() * 2.0
                        + (j.s0 - rest[6]).abs() * 2.0
                        + (j.s1 - rest[7]).abs() * 2.0
                        + if j.buttons_mask != 0 { 1.0 } else { 0.0 };
                    // Prefer primary Fanatec driving collection (has inverted pedal axes resting near 1.0)
                    let pedal_bonus = if rest[1] > 0.85 || rest[5] > 0.85 || rest[6] > 0.85 || rest[7] > 0.85 {
                        5.0
                    } else {
                        0.0
                    };
                    motion * 100.0 + pedal_bonus - (j.id as f32) * 0.01
                };
                score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal)
            });

        if let Some(wj) = best_wheel_joy {
            snap.wheelbase_hid_connected = true;
            let rest = self.rest_axes.get(&wj.id).copied().unwrap_or([0.5; 8]);
            let half_deg = if fanatec.sen >= 90 {
                (fanatec.sen as f32) / 2.0
            } else {
                // Fanatec DD bases (and modern DD bases on PC) map SEN=AUTO to 1080° lock-to-lock (±540°).
                540.0
            };
            snap.steer_max_half_deg = half_deg;
            snap.steer_deg = (wj.x - 0.5) * 2.0 * half_deg;
            snap.wheel_num_buttons = joysticks
                .iter()
                .filter(|j| is_wheelbase_dev(j))
                .map(|j| j.num_buttons)
                .max()
                .unwrap_or(wj.num_buttons)
                .max(32);

            // Merge buttons and POV hat across ALL HID collections of the wheelbase!
            // Fanatec DD2 + PBME exposes 2 DirectInput collections where FunkySwitch POV or
            // upper buttons can arrive on the secondary collection while steering is on the primary.
            let mut merged_btns = wj.active_buttons.clone();
            let mut merged_pov = wj.pov_deg;
            for other in joysticks.iter().filter(|j| is_wheelbase_dev(j) && j.id != wj.id) {
                for &b in &other.active_buttons {
                    if !merged_btns.contains(&b) {
                        merged_btns.push(b);
                    }
                }
                if merged_pov.is_none() && other.pov_deg.is_some() {
                    merged_pov = other.pov_deg;
                }
            }
            snap.wheel_buttons = merged_btns;
            for &b in &snap.wheel_buttons {
                self.tested_wheel_buttons.insert(b);
            }
            snap.wheel_tested_buttons = self.tested_wheel_buttons.iter().copied().collect();
            snap.wheel_pov_deg = merged_pov;

            // Analog stick (Rx/Ry) normalized -1.0..+1.0 around learned rest position.
            // Fanatec DirectInput8 `Rx` decreases when pushing right, so `invert_x` defaults to `true`.
            let raw_sx = ((wj.rx - rest[3]) * 2.0).clamp(-1.0, 1.0);
            let raw_sy = ((wj.ry - rest[4]) * 2.0).clamp(-1.0, 1.0);
            let sx = if mouse_cfg.invert_x { -raw_sx } else { raw_sx };
            let sy = if mouse_cfg.invert_y { -raw_sy } else { raw_sy };
            snap.wheel_stick_x = if sx.abs() < 0.04 { 0.0 } else { sx };
            snap.wheel_stick_y = if sy.abs() < 0.04 { 0.0 } else { sy };

            // Live Fanatec Native Mouse Emulation detection: correlate OS cursor movement with
            // wheel stick/POV deflection when Rigmaster's own SendInput emulation is OFF.
            let cur_cursor = get_cursor_pos();
            if !mouse_cfg.enabled && self.warmup_ticks >= 12 {
                let stick_or_pov_active = sx.abs() > 0.16 || sy.abs() > 0.16 || wj.pov_deg.is_some();
                if stick_or_pov_active {
                    if let (Some((px, py)), Some((cx, cy))) = (self.prev_cursor_pos, cur_cursor) {
                        let moved = (cx - px).abs() + (cy - py).abs();
                        if moved >= 1 {
                            self.native_mouse_moves = self.native_mouse_moves.saturating_add(1);
                            self.stick_deflect_static_ticks = 0;
                            self.native_mouse_state = FanatecMouseEmulDetect::ActiveNative;
                            snap.mouse_emul_moving = true;
                            snap.mouse_emul_last_delta = (cx - px, cy - py);
                        } else {
                            self.stick_deflect_static_ticks = self.stick_deflect_static_ticks.saturating_add(1);
                            if self.stick_deflect_static_ticks >= 6 {
                                self.native_mouse_state = FanatecMouseEmulDetect::InactiveNative;
                            }
                        }
                    }
                } else {
                    self.stick_deflect_static_ticks = 0;
                }
            }
            self.prev_cursor_pos = cur_cursor;
            snap.fanatec_native_mouse_state = self.native_mouse_state;
            snap.fanatec_native_mouse_moves = self.native_mouse_moves;

            // High-Rate (~240Hz) Sub-Pixel Wheel Mouse Emulation (Win32 SendInput — smooth even on 240Hz displays!)
            let now_mouse = std::time::Instant::now();
            let dt = now_mouse
                .duration_since(self.last_mouse_tick)
                .as_secs_f32()
                .clamp(0.001, 0.05);
            self.last_mouse_tick = now_mouse;

            if mouse_cfg.enabled && self.warmup_ticks >= 12 {
                snap.mouse_emul_active = true;
                // Velocity in pixels/second (speed_px=14 -> ~840 px/s peak; responsive curve for fine & fast aim)
                let peak_pps = mouse_cfg.speed_px * 60.0;
                let mut target_vx = 0.0f32;
                let mut target_vy = 0.0f32;

                if mouse_cfg.use_analog_stick {
                    let dz = mouse_cfg.deadzone.clamp(0.05, 0.45);
                    let mag = (sx * sx + sy * sy).sqrt();
                    if mag > dz {
                        let norm_mag = ((mag - dz) / (1.0 - dz)).clamp(0.0, 1.0);
                        // Radial precision curve: gentle micro-control near center + swift traverse at full lock
                        let curve = norm_mag * norm_mag * 0.72 + norm_mag * 0.28;
                        target_vx += (sx / mag) * curve * peak_pps;
                        target_vy += (sy / mag) * curve * peak_pps;
                    }
                }
                if mouse_cfg.use_pov_hat {
                    if let Some(deg) = wj.pov_deg {
                        let rad = (deg as f32).to_radians();
                        target_vx += rad.sin() * (peak_pps * 0.72);
                        target_vy += -rad.cos() * (peak_pps * 0.72);
                    }
                }

                // Smooth exponential filter (tau ~22ms: eliminates steppy jitter while stopping crisply)
                if target_vx == 0.0 && target_vy == 0.0 {
                    self.mouse_smooth_vx = 0.0;
                    self.mouse_smooth_vy = 0.0;
                    self.mouse_rem_x = 0.0;
                    self.mouse_rem_y = 0.0;
                } else {
                    let alpha = 1.0 - (-dt * 45.0).exp();
                    self.mouse_smooth_vx += (target_vx - self.mouse_smooth_vx) * alpha;
                    self.mouse_smooth_vy += (target_vy - self.mouse_smooth_vy) * alpha;

                    self.mouse_rem_x += self.mouse_smooth_vx * dt;
                    self.mouse_rem_y += self.mouse_smooth_vy * dt;

                    let dx = self.mouse_rem_x.trunc() as i32;
                    let dy = self.mouse_rem_y.trunc() as i32;
                    if dx != 0 || dy != 0 {
                        self.mouse_rem_x -= dx as f32;
                        self.mouse_rem_y -= dy as f32;
                        send_mouse_move(dx, dy);
                        self.mouse_cursor_moves = self.mouse_cursor_moves.saturating_add(1);
                        snap.mouse_emul_moving = true;
                        snap.mouse_emul_last_delta = (dx, dy);
                    }
                }

                let left_now = mouse_cfg.left_click_btn > 0
                    && wj.active_buttons.contains(&mouse_cfg.left_click_btn);
                let right_now = mouse_cfg.right_click_btn > 0
                    && wj.active_buttons.contains(&mouse_cfg.right_click_btn);
                if left_now != self.prev_mouse_left {
                    send_mouse_button(true, left_now);
                    self.prev_mouse_left = left_now;
                }
                if right_now != self.prev_mouse_right {
                    send_mouse_button(false, right_now);
                    self.prev_mouse_right = right_now;
                }
            } else {
                self.mouse_smooth_vx = 0.0;
                self.mouse_smooth_vy = 0.0;
                self.mouse_rem_x = 0.0;
                self.mouse_rem_y = 0.0;
                if self.prev_mouse_left {
                    send_mouse_button(true, false);
                    self.prev_mouse_left = false;
                }
                if self.prev_mouse_right {
                    send_mouse_button(false, false);
                    self.prev_mouse_right = false;
                }
            }
            snap.mouse_emul_cursor_moves = self.mouse_cursor_moves;

            // Standard DirectInput8 Fanatec / DD pedal usages:
            //   Y       (0x31, idx 1) = Throttle (rests at 1.0 on Fanatec)
            //   Rz      (0x35, idx 5) = Brake    (rests at 1.0 on Fanatec)
            //   Slider0 (0x36, idx 6) = Clutch / Fanatec Handbrake (rests at 1.0 on Fanatec)
            //   Slider1 (0x37, idx 7) = Clutch   (ClubSport V3 Clutch on Fanatec DD1/DD2!)
            //   Z       (0x32, idx 2) = Clutch / PAPM analog clutch paddles
            snap.throttle_pct = adaptive_axis_travel(wj.y, rest[1]) * 100.0;
            snap.brake_pct = adaptive_axis_travel(wj.rz, rest[5]) * 100.0;
            snap.clutch_pct = adaptive_axis_travel(wj.z, rest[2])
                .max(adaptive_axis_travel(wj.s0, rest[6]))
                .max(adaptive_axis_travel(wj.s1, rest[7]))
                * 100.0;
        }

        // Also check if a standalone USB pedal set is connected (Simagic P1000/P2000, Heusinkveld, VRS, Fanatec USB Pedals)
        if let Some(ped) = joysticks.iter().find(|j| {
            let nl = j.name.to_lowercase();
            nl.contains("pedal") || nl.contains("p1000") || nl.contains("p2000") || nl.contains("heusinkveld") || nl.contains("srp") || nl.contains("crp")
        }) {
            let rest = self.rest_axes.get(&ped.id).copied().unwrap_or([0.0; 8]);
            let t = adaptive_axis_travel(ped.x, rest[0]).max(adaptive_axis_travel(ped.y, rest[1]));
            let b = adaptive_axis_travel(ped.y, rest[1]).max(adaptive_axis_travel(ped.rz, rest[5]));
            let c = adaptive_axis_travel(ped.z, rest[2]).max(adaptive_axis_travel(ped.rx, rest[3]));
            if t > 0.01 || b > 0.01 || c > 0.01 {
                snap.throttle_pct = t * 100.0;
                snap.brake_pct = b * 100.0;
                snap.clutch_pct = c * 100.0;
            }
        }

        // 3. Moza HBP Handbrake (VID 0x346E PID 0x001F/0x0022 — uses DirectInput8 Dial/Slider1/Rx/Ry!)
        if let Some(hb) = joysticks.iter().find(|j| {
            let nl = j.name.to_lowercase();
            (j.vid == 0x346E && matches!(j.pid, 0x001F | 0x0022))
                || nl.contains("handbrake")
                || nl.contains("hbp")
        }) {
            snap.moza_hb_connected = true;
            snap.moza_hb_name = hb.name.clone();
            let rest = self.rest_axes.get(&hb.id).copied().unwrap_or([0.0; 8]);
            let vals = hb.axes8();
            let raw_travel = vals
                .iter()
                .zip(rest.iter())
                .map(|(&cur, &r0)| adaptive_axis_travel(cur, r0))
                .fold(0.0f32, f32::max);
            snap.moza_hb_raw = raw_travel;
            snap.moza_hb_out = hb_cfg.evaluate(raw_travel);
        }

        // 4. Moza SGP Sequential Shifter (PID 0x0023) or HGP H-Pattern Shifter (PID 0x0020)
        if let Some(sh) = joysticks.iter().find(|j| {
            let nl = j.name.to_lowercase();
            (j.vid == 0x346E && matches!(j.pid, 0x0020 | 0x0023))
                || nl.contains("shifter")
                || nl.contains("sgp")
                || nl.contains("hgp")
        }) {
            snap.moza_shifter_connected = true;
            snap.moza_shifter_name = sh.name.clone();
            snap.moza_shifter_buttons = sh.active_buttons.clone();
            let nl = sh.name.to_lowercase();
            let is_seq = sh.pid == 0x0023 || nl.contains("sgp") || nl.contains("seq");
            snap.moza_shifter_is_sequential = is_seq;

            if is_seq {
                let rising = sh.buttons_mask & !self.prev_shifter_mask;
                self.prev_shifter_mask = sh.buttons_mask;
                let up_pressed = sh.active_buttons.iter().any(|&b| b == 1 || b == 13);
                let dn_pressed = sh.active_buttons.iter().any(|&b| b == 2 || b == 14);
                let neutral_pressed = sh.active_buttons.iter().any(|&b| b == 3 || b == 4);

                if (rising & ((1u64 << 0) | (1u64 << 12))) != 0 {
                    self.seq_gear = (self.seq_gear + 1).min(6);
                } else if (rising & ((1u64 << 1) | (1u64 << 13))) != 0 {
                    self.seq_gear = (self.seq_gear - 1).max(-1);
                } else if neutral_pressed {
                    self.seq_gear = 0;
                }

                snap.moza_shifter_pulse = if up_pressed {
                    "UP".into()
                } else if dn_pressed {
                    "DN".into()
                } else {
                    String::new()
                };
                snap.moza_shifter_gear = match self.seq_gear {
                    -1 => "R".into(),
                    0 => "N".into(),
                    g => g.to_string(),
                };
            } else {
                snap.moza_shifter_gear = match sh.active_buttons.first().copied() {
                    Some(1) => "1".into(),
                    Some(2) => "2".into(),
                    Some(3) => "3".into(),
                    Some(4) => "4".into(),
                    Some(5) => "5".into(),
                    Some(6) => "6".into(),
                    Some(7) => "7".into(),
                    Some(8) => "R".into(),
                    Some(n) => format!("B{n}"),
                    None => "N".into(),
                };
            }
        }

        self.warmup_ticks = self.warmup_ticks.saturating_add(1);
        snap.joysticks = joysticks;
        snap
    }
}

/// Converts a raw normalized axis `cur` (0..1) into travel `0..1` relative to its learned resting
/// value `rest` (handles rest at 0.0, rest at 1.0 inverted, and rest at 0.50 centered).
fn adaptive_axis_travel(cur: f32, rest: f32) -> f32 {
    let delta = (cur - rest).abs();
    if delta < 0.010 {
        return 0.0;
    }
    if rest > 0.85 {
        ((rest - cur) / rest.max(0.1)).clamp(0.0, 1.0)
    } else if rest < 0.15 {
        ((cur - rest) / (1.0 - rest).max(0.1)).clamp(0.0, 1.0)
    } else {
        (delta / 0.5).clamp(0.0, 1.0)
    }
}

fn get_cursor_pos() -> Option<(i32, i32)> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            return Some((pt.x, pt.y));
        }
    }
    None
}

fn send_mouse_move(dx: i32, dy: i32) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
        };
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
    #[cfg(not(windows))]
    let _ = (dx, dy);
}

fn send_mouse_button(left: bool, down: bool) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
            MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput,
        };
        let flags = match (left, down) {
            (true, true) => MOUSEEVENTF_LEFTDOWN,
            (true, false) => MOUSEEVENTF_LEFTUP,
            (false, true) => MOUSEEVENTF_RIGHTDOWN,
            (false, false) => MOUSEEVENTF_RIGHTUP,
        };
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
    #[cfg(not(windows))]
    let _ = (left, down);
}

/// Brings up the official Fanatec App (or Windows Game Controllers `joy.cpl` fallback) so the user
/// can enable Fanatec's native kernel Virtual Mouse driver (`Steering Wheel -> Mouse Emulation`)
/// while Rigmaster disables its own SendInput override and monitors native stick movement live.
pub fn open_fanatec_native_mouse_settings() -> Result<String, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let fanatec_candidates = [
            r"C:\Program Files\Fanatec\FanatecUI\UI\Fanatec.exe",
            r"C:\Program Files (x86)\Fanatec\FanatecUI\UI\Fanatec.exe",
            r"C:\Program Files\Fanatec\Fanatec Control Panel\FanatecControlPanel.exe",
        ];

        // First try to restore/focus an already-running Fanatec App window
        let restored = unsafe {
            use windows::core::BOOL;
            use windows::Win32::Foundation::{HWND, LPARAM};
            use windows::Win32::UI::WindowsAndMessaging::{
                EnumWindows, GetWindowTextW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
                SW_SHOW,
            };

            let mut target: HWND = HWND::default();
            unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
                let mut buf = [0u16; 128];
                let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
                if len > 0 {
                    let title = String::from_utf16_lossy(&buf[..len as usize]);
                    let tl = title.trim().to_ascii_lowercase();
                    if tl == "fanatec" || tl == "fanatec control panel" {
                        let out = lparam.0 as *mut HWND;
                        unsafe {
                            *out = hwnd;
                        }
                        return BOOL(0);
                    }
                }
                BOOL(1)
            }
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut target as *mut HWND as isize));
            if !target.0.is_null() {
                let _ = ShowWindow(target, if IsIconic(target).as_bool() { SW_RESTORE } else { SW_SHOW });
                let _ = SetForegroundWindow(target);
                true
            } else {
                false
            }
        };

        if restored {
            return Ok("Rigmaster override OFF — brought up Fanatec App (enable Steering Wheel → Mouse Emulation, then nudge stick)".into());
        }

        for path in fanatec_candidates {
            if std::path::Path::new(path).exists() {
                if std::process::Command::new(path).spawn().is_ok() {
                    return Ok("Rigmaster override OFF — opened Fanatec App (enable Steering Wheel → Mouse Emulation, then nudge stick)".into());
                }
            }
        }

        // Fallback: open Windows Game Controllers (`joy.cpl`) for legacy Fanatec driver properties
        let _ = std::process::Command::new("rundll32.exe")
            .args(["shell32.dll,Control_RunDLL", "joy.cpl"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        Ok("Rigmaster override OFF — opened Fanatec Game Controller Properties (enable Mouse Emulation)".into())
    }
    #[cfg(not(windows))]
    {
        Ok("Switched to Fanatec Native Mouse mode".into())
    }
}

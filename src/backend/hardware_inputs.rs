use serde::{Deserialize, Serialize};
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
    pub deadzone_min: f32, // 0.0..0.30
    pub deadzone_max: f32, // 0.70..1.00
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

#[derive(Clone, Debug, Default)]
pub struct FanatecDeviceSnapshot {
    pub sdk_dll_loaded: bool,
    pub connected: bool,
    pub name: String,
    pub firmware: String,
    pub max_torque_nm: f32,
    pub auto_setup_available: bool,
    pub sen: u16,
    pub ff: u8,
    pub ndp: u8,
    pub nfr: u8,
    pub nin: u8,
    pub int_val: u8,
    pub fei: u8,
    pub brf: u8,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DetectedJoystick {
    pub id: u32,
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: f32,
    pub u: f32,
    pub v: f32,
    pub buttons_mask: u32,
    pub active_buttons: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct HardwareTelemetrySnapshot {
    pub fanatec: FanatecDeviceSnapshot,
    pub joysticks: Vec<DetectedJoystick>,
    // Unified normalized live readouts for Cockpit & Hardware Live view
    pub steer_deg: f32,       // -540..+540
    pub throttle_pct: f32,    // 0..100
    pub brake_pct: f32,       // 0..100
    pub clutch_pct: f32,      // 0..100
    pub moza_hb_connected: bool,
    pub moza_hb_raw: f32,     // 0..1
    pub moza_hb_out: f32,     // 0..1 after curve
    pub moza_shifter_connected: bool,
    pub moza_shifter_gear: String, // "N", "R", "1".."7", "UP", "DN"
    pub fanatec_hid_connected: bool,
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

pub struct FanatecBridge {
    _lib: libloading::Library,
    connect: unsafe extern "C" fn() -> i32,
    disconnect: unsafe extern "C" fn(),
    is_connected: unsafe extern "C" fn() -> i32,
    get_info: unsafe extern "C" fn(*mut FsbDeviceInfo) -> i32,
    is_auto_setup: unsafe extern "C" fn() -> i32,
    tuning_get: unsafe extern "C" fn(*mut u8) -> i32,
    tuning_set_param: unsafe extern "C" fn(i32, i32) -> i32,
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
                    let tuning_get = *lib.get::<unsafe extern "C" fn(*mut u8) -> i32>(b"Fsb_TuningGet\0").ok()?;
                    let tuning_set_param = *lib.get::<unsafe extern "C" fn(i32, i32) -> i32>(b"Fsb_TuningSetParam\0").ok()?;
                    return Some(Self {
                        _lib: lib,
                        connect,
                        disconnect,
                        is_connected,
                        get_info,
                        is_auto_setup,
                        tuning_get,
                        tuning_set_param,
                    });
                }
            }
        }
        None
    }

    pub fn snapshot(&self) -> FanatecDeviceSnapshot {
        let mut snap = FanatecDeviceSnapshot {
            sdk_dll_loaded: true,
            ..Default::default()
        };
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
                let maj = info.fw_major;
                let min = info.fw_minor;
                let pat = info.fw_patch;
                snap.firmware = format!("{maj}.{min}.{pat}");
                snap.max_torque_nm = info.max_torque_nm;
            }
            snap.auto_setup_available = (self.is_auto_setup)() != 0;

            let mut raw = [0u8; 64];
            if (self.tuning_get)(raw.as_mut_ptr()) == 0 {
                // Exact FS_WHEEL_TUNING_MENU_DATA byte offsets (matching Fanatec SDK 5.17)
                snap.sen = if raw[1] >= 253 { 0 } else { (raw[1] as u16) * 10 };
                snap.ff = raw[2];
                snap.ndp = raw[11];
                snap.nfr = raw[12];
                snap.brf = raw[13];
                snap.fei = raw[15];
                snap.int_val = raw[18];
                snap.nin = raw[19];
            }
        }
        snap
    }

    pub fn set_param(&self, param_id: i32, value: i32) -> Result<(), String> {
        unsafe {
            let rc = (self.tuning_set_param)(param_id, value);
            if rc == 0 {
                Ok(())
            } else {
                Err(format!("Fanatec SDK returned error {rc}"))
            }
        }
    }
}

impl Drop for FanatecBridge {
    fn drop(&mut self) {
        unsafe {
            (self.disconnect)();
        }
    }
}

/// Polls all connected Windows HID/DirectInput game controllers (Fanatec VID 0x0EB7,
/// Moza VID 0x346E, etc.) via WinMM `joyGetDevCapsW` + `joyGetPosEx` at high frequency.
pub fn poll_joysticks(hb_cfg: &MozaHandbrakeConfig, fanatec: FanatecDeviceSnapshot) -> HardwareTelemetrySnapshot {
    let mut snap = HardwareTelemetrySnapshot {
        fanatec,
        moza_shifter_gear: "N".into(),
        ..Default::default()
    };

    #[cfg(windows)]
    unsafe {
        use windows::Win32::Media::Multimedia::{
            JOYCAPSW, JOYINFOEX, joyGetDevCapsW, joyGetNumDevs, joyGetPosEx,
        };
        const JOY_RETURNALL: u32 = 0x0000_00FF;

        let max_devs = joyGetNumDevs().min(16);
        for id in 0..max_devs {
            let mut caps = JOYCAPSW::default();
            if joyGetDevCapsW(id as usize, &mut caps, std::mem::size_of::<JOYCAPSW>() as u32) != 0 {
                continue;
            }
            let mut info = JOYINFOEX {
                dwSize: std::mem::size_of::<JOYINFOEX>() as u32,
                dwFlags: JOY_RETURNALL,
                ..Default::default()
            };
            if joyGetPosEx(id, &mut info) != 0 {
                continue;
            }

            let pname = caps.szPname;
            let len = pname.iter().position(|&c| c == 0).unwrap_or(pname.len());
            let name = String::from_utf16_lossy(&pname[..len]);
            let norm = |v: u32, lo: u32, hi: u32| -> f32 {
                if hi <= lo { 0.0 } else { ((v.saturating_sub(lo)) as f32 / (hi - lo) as f32).clamp(0.0, 1.0) }
            };

            let x = norm(info.dwXpos, caps.wXmin, caps.wXmax);
            let y = norm(info.dwYpos, caps.wYmin, caps.wYmax);
            let z = norm(info.dwZpos, caps.wZmin, caps.wZmax);
            let r = norm(info.dwRpos, caps.wRmin, caps.wRmax);
            let u = norm(info.dwUpos, caps.wUmin, caps.wUmax);
            let v = norm(info.dwVpos, caps.wVmin, caps.wVmax);

            let mut active_buttons = Vec::new();
            for b in 0..32u32 {
                if (info.dwButtons & (1 << b)) != 0 {
                    active_buttons.push(b + 1);
                }
            }

            let vid = caps.wMid;
            let pid = caps.wPid;

            // Fanatec VID = 0x0EB7
            if vid == 0x0EB7 {
                snap.fanatec_hid_connected = true;
                let max_half = if snap.fanatec.sen > 90 { (snap.fanatec.sen as f32) / 2.0 } else { 450.0 };
                snap.steer_deg = (x - 0.5) * 2.0 * max_half;
                // Fanatec base pedals invert from 1.0 (rest) -> 0.0 (pressed); if axes sit centered at ~0.5
                // (standalone USB pedals or no pedals plugged into wheelbase), treat centered 0.5 as 0%.
                let pedal_pct = |val: f32| -> f32 {
                    if (val - 0.5).abs() < 0.015 {
                        0.0
                    } else {
                        ((1.0 - val) * 100.0).clamp(0.0, 100.0)
                    }
                };
                snap.throttle_pct = pedal_pct(y);
                snap.brake_pct = pedal_pct(r.min(z));
                snap.clutch_pct = pedal_pct(u);
            }

            // Moza Racing VID = 0x346E (PID 0x001F / 0x0023 — Handbrake & HGP/SGP Shifter)
            if vid == 0x346E {
                let has_analog = caps.wNumAxes > 0 && caps.wNumButtons <= 4;
                if has_analog || pid == 0x0022 || pid == 0x001F {
                    snap.moza_hb_connected = true;
                    // Pick the primary moving axis (X or Z)
                    let raw = if caps.wXmax > caps.wXmin { x } else { z };
                    snap.moza_hb_raw = raw;
                    snap.moza_hb_out = hb_cfg.evaluate(raw);
                }
                if caps.wNumButtons >= 6 || pid == 0x0023 || pid == 0x0020 {
                    snap.moza_shifter_connected = true;
                    snap.moza_shifter_gear = match active_buttons.first().copied() {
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

            snap.joysticks.push(DetectedJoystick {
                id,
                name,
                vid,
                pid,
                x,
                y,
                z,
                r,
                u,
                v,
                buttons_mask: info.dwButtons,
                active_buttons,
            });
        }
    }

    snap
}

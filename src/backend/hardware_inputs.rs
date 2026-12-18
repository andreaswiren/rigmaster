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
    pub max_torque_nm: f32,
    pub full_force_supported: bool,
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
    pub num_axes: u32,
    pub num_buttons: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: f32,
    pub u: f32,
    pub v: f32,
    pub buttons_mask: u32,
    pub active_buttons: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct HardwareTelemetrySnapshot {
    pub fanatec: FanatecDeviceSnapshot,
    pub detected_profile: DetectedRigProfile,
    pub joysticks: Vec<DetectedJoystick>,
    // Unified normalized live readouts
    pub steer_deg: f32,
    pub steer_max_half_deg: f32,
    pub wheel_buttons: Vec<u32>,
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
    pub moza_shifter_pulse: String, // "", "UP", "DN"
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
            steer_max_half_deg: 450.0,
            wheel_buttons: Vec::new(),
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
                snap.product_id = info.product_id;
                snap.base_type = info.base_type;
                snap.steering_wheel_type = info.steering_wheel_type;
                snap.pedals_type = info.pedals_type;
                let maj = info.fw_major;
                let min = info.fw_minor;
                let pat = info.fw_patch;
                snap.firmware = format!("{maj}.{min}.{pat}");
                snap.max_torque_nm = info.max_torque_nm;
                snap.full_force_supported = info.full_force != 0;
            }
            snap.auto_setup_available = (self.is_auto_setup)() != 0;

            let mut raw = [0u8; 64];
            if (self.tuning_get)(raw.as_mut_ptr()) == 0 {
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
            if rc == 0 { Ok(()) } else { Err(format!("Fanatec SDK returned error {rc}")) }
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

/// Stateful joystick poller that caches Windows Registry OEM names, tracks resting axis baselines
/// so inverted/centered pedal & handbrake axes calibrate cleanly, avoids dual-HID overwrites
/// (e.g. Fanatec DD2 exposing two `VID_0EB7&PID_0007` collections), and decodes sequential shifter pulses.
pub struct LiveHardwarePoller {
    oem_cache: HashMap<(u16, u16), String>,
    rest_axes: HashMap<u32, [f32; 6]>,
    warmup_ticks: u32,
    seq_gear: i32, // -1 = R, 0 = N, 1..6
    prev_shifter_mask: u32,
}

impl LiveHardwarePoller {
    pub fn new() -> Self {
        Self {
            oem_cache: HashMap::new(),
            rest_axes: HashMap::new(),
            warmup_ticks: 0,
            seq_gear: 0,
            prev_shifter_mask: 0,
        }
    }

    pub fn recalibrate_rest(&mut self) {
        self.rest_axes.clear();
        self.warmup_ticks = 0;
    }

    fn oem_name(&mut self, vid: u16, pid: u16, fallback: &str) -> String {
        if let Some(cached) = self.oem_cache.get(&(vid, pid)) {
            return cached.clone();
        }
        let resolved = read_windows_oem_name(vid, pid)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| fallback.to_string());
        self.oem_cache.insert((vid, pid), resolved.clone());
        resolved
    }

    pub fn poll(&mut self, hb_cfg: &MozaHandbrakeConfig, fanatec: FanatecDeviceSnapshot) -> HardwareTelemetrySnapshot {
        let mut snap = HardwareTelemetrySnapshot {
            fanatec: fanatec.clone(),
            ..Default::default()
        };

        let mut joysticks = Vec::new();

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
                let raw_name = String::from_utf16_lossy(&pname[..len]);
                let name = self.oem_name(caps.wMid, caps.wPid, &raw_name);

                let norm = |v: u32, lo: u32, hi: u32| -> f32 {
                    if hi <= lo {
                        0.0
                    } else {
                        ((v.saturating_sub(lo)) as f32 / (hi - lo) as f32).clamp(0.0, 1.0)
                    }
                };

                let x = norm(info.dwXpos, caps.wXmin, caps.wXmax);
                let y = norm(info.dwYpos, caps.wYmin, caps.wYmax);
                let z = norm(info.dwZpos, caps.wZmin, caps.wZmax);
                let r = norm(info.dwRpos, caps.wRmin, caps.wRmax);
                let u = norm(info.dwUpos, caps.wUmin, caps.wUmax);
                let v = norm(info.dwVpos, caps.wVmin, caps.wVmax);

                // Update rest baseline during the first 10 warmup ticks (~330ms) so transient
                // driver wake frames never stick as a false rest offset.
                if self.warmup_ticks < 10 {
                    self.rest_axes.insert(id, [x, y, z, r, u, v]);
                } else {
                    self.rest_axes.entry(id).or_insert([x, y, z, r, u, v]);
                }

                let mut active_buttons = Vec::new();
                for b in 0..32u32 {
                    if (info.dwButtons & (1 << b)) != 0 {
                        active_buttons.push(b + 1);
                    }
                }

                joysticks.push(DetectedJoystick {
                    id,
                    name,
                    vid: caps.wMid,
                    pid: caps.wPid,
                    num_axes: caps.wNumAxes,
                    num_buttons: caps.wNumButtons,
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

        // 1. Detect connected wheel base + steering wheel from catalog (SDK + USB VID/PID + OEMName)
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

        // 2. Pick primary Wheelbase joystick WITHOUT letting an idle secondary collection (#4) overwrite active (#3)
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
                    let rest = self.rest_axes.get(&j.id).copied().unwrap_or([0.5; 6]);
                    let motion = (j.x - 0.5).abs() * 3.0
                        + (j.y - rest[1]).abs()
                        + (j.z - rest[2]).abs()
                        + (j.r - rest[3]).abs()
                        + (j.u - rest[4]).abs()
                        + if j.buttons_mask != 0 { 1.0 } else { 0.0 };
                    // Prefer active motion; tie-break by lower joystick index (COL01 comes before COL02!)
                    motion * 100.0 - (j.id as f32) * 0.01
                };
                score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal)
            });

        if let Some(wj) = best_wheel_joy {
            snap.wheelbase_hid_connected = true;
            let rest = self.rest_axes.get(&wj.id).copied().unwrap_or([0.5; 6]);
            let half_deg = if fanatec.sen >= 90 {
                (fanatec.sen as f32) / 2.0
            } else {
                450.0
            };
            snap.steer_max_half_deg = half_deg;
            snap.steer_deg = (wj.x - 0.5) * 2.0 * half_deg;
            snap.wheel_buttons = wj.active_buttons.clone();

            // Adaptive pedal travel (works whether pedals rest at 1.0, 0.5, or 0.0!)
            snap.throttle_pct = adaptive_axis_travel(wj.y, rest[1]) * 100.0;
            let brk_z = adaptive_axis_travel(wj.z, rest[2]);
            let brk_r = adaptive_axis_travel(wj.r, rest[3]);
            snap.brake_pct = brk_z.max(brk_r) * 100.0;
            let clu_u = adaptive_axis_travel(wj.u, rest[4]);
            let clu_v = adaptive_axis_travel(wj.v, rest[5]);
            snap.clutch_pct = clu_u.max(clu_v) * 100.0;
        }

        // 3. Moza HBP Handbrake (VID 0x346E PID 0x001F/0x0022 or OEMName "HBP"/"Handbrake")
        if let Some(hb) = joysticks.iter().find(|j| {
            let nl = j.name.to_lowercase();
            (j.vid == 0x346E && matches!(j.pid, 0x001F | 0x0022))
                || nl.contains("handbrake")
                || nl.contains("hbp")
        }) {
            snap.moza_hb_connected = true;
            snap.moza_hb_name = hb.name.clone();
            let rest = self.rest_axes.get(&hb.id).copied().unwrap_or([0.5, 0.5, 0.5, 0.5, 0.0, 0.0]);
            let vals = [hb.x, hb.y, hb.z, hb.r, hb.u, hb.v];
            // Pick whichever axis moved farthest from rest!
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
                // SGP sequential shifter fires button 1 / 2 (or 13 / 14) on pull/push
                let up_pressed = sh.active_buttons.iter().any(|&b| b == 1 || b == 13);
                let dn_pressed = sh.active_buttons.iter().any(|&b| b == 2 || b == 14);
                let neutral_pressed = sh.active_buttons.iter().any(|&b| b == 3 || b == 4);

                if (rising & ((1 << 0) | (1 << 12))) != 0 {
                    self.seq_gear = (self.seq_gear + 1).min(6);
                } else if (rising & ((1 << 1) | (1 << 13))) != 0 {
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
    if delta < 0.012 {
        return 0.0;
    }
    if rest > 0.85 {
        ((rest - cur) / rest.max(0.1)).clamp(0.0, 1.0)
    } else if rest < 0.15 {
        ((cur - rest) / (1.0 - rest).max(0.1)).clamp(0.0, 1.0)
    } else {
        // Resting centered (~0.50): full travel reaches either 0.0 or 1.0
        (delta / 0.5).clamp(0.0, 1.0)
    }
}

#[cfg(windows)]
fn read_windows_oem_name(vid: u16, pid: u16) -> Option<String> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey,
        RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::PCWSTR;

    let subkey = format!(
        "System\\CurrentControlSet\\Control\\MediaProperties\\PrivateProperties\\Joystick\\OEM\\VID_{vid:04X}&PID_{pid:04X}\0"
    );
    let subkey_w: Vec<u16> = subkey.encode_utf16().collect();
    let val_w: Vec<u16> = "OEMName\0".encode_utf16().collect();

    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), Some(0), KEY_READ, &mut hkey).is_ok() {
                let mut buf = [0u16; 128];
                let mut cb = (buf.len() * 2) as u32;
                let ok = RegGetValueW(
                    hkey,
                    PCWSTR::null(),
                    PCWSTR(val_w.as_ptr()),
                    RRF_RT_REG_SZ,
                    None,
                    Some(buf.as_mut_ptr() as *mut _),
                    Some(&mut cb),
                )
                .is_ok();
                let _ = RegCloseKey(hkey);
                if ok && cb >= 2 {
                    let len = buf.iter().position(|&c| c == 0).unwrap_or((cb as usize) / 2);
                    let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn read_windows_oem_name(_vid: u16, _pid: u16) -> Option<String> {
    None
}

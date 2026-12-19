use crate::backend::hardware_inputs::FanatecDeviceSnapshot;
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsdCategory {
    Fanatec,
    Volume,
    AudioDevice,
}

#[derive(Clone, Debug)]
pub struct OsdNotification {
    pub id: u64,
    pub category: OsdCategory,
    pub badge: String,
    pub title: String,
    pub value_text: String,
    pub delta_text: Option<String>,
    pub progress: Option<f32>,
    pub muted: bool,
    pub created_at: Instant,
    pub duration_ms: u64,
}

impl OsdNotification {
    pub fn sample_fanatec(duration_ms: u64) -> Self {
        Self {
            id: 0,
            category: OsdCategory::Fanatec,
            badge: "FANATEC · Setup 1".into(),
            title: "BRF · Brake Force".into(),
            value_text: "60%".into(),
            delta_text: Some("50% → 60%".into()),
            progress: Some(0.60),
            muted: false,
            created_at: Instant::now(),
            duration_ms,
        }
    }

    pub fn sample_volume(device_name: &str, duration_ms: u64) -> Self {
        Self {
            id: 0,
            category: OsdCategory::Volume,
            badge: "VOLUME · DEFAULT".into(),
            title: clean_audio_device_name(device_name),
            value_text: "74%".into(),
            delta_text: Some("70% → 74%".into()),
            progress: Some(0.74),
            muted: false,
            created_at: Instant::now(),
            duration_ms,
        }
    }

    pub fn sample_audio_device(device_name: &str, duration_ms: u64) -> Self {
        Self {
            id: 0,
            category: OsdCategory::AudioDevice,
            badge: "AUDIO OUTPUT".into(),
            title: clean_audio_device_name(device_name),
            value_text: "74%".into(),
            delta_text: Some("From Speakers (Realtek)".into()),
            progress: Some(0.74),
            muted: false,
            created_at: Instant::now(),
            duration_ms,
        }
    }
}

fn short_prev_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.chars().count() > 26 {
        let mut s: String = trimmed.chars().take(25).collect();
        s.push('…');
        s
    } else {
        trimmed.to_string()
    }
}

/// Resolves a Windows Core Audio endpoint ID (`{0.0.0.00000000}.{...}`) into its clean friendly name.
#[cfg(windows)]
pub fn resolve_audio_device_friendly_name(device_id: &str) -> Option<String> {
    if device_id.is_empty() {
        return None;
    }
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        CoUninitialize, STGM_READ,
    };
    use windows::core::PCWSTR;

    unsafe {
        let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let res = (|| -> Option<String> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let id_w: Vec<u16> = device_id.encode_utf16().chain(Some(0)).collect();
            let dev = enumerator.GetDevice(PCWSTR(id_w.as_ptr())).ok()?;
            let store = dev.OpenPropertyStore(STGM_READ).ok()?;
            let pv = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
            let pw = PropVariantToStringAlloc(&pv).ok()?;
            let s = pw.to_string().ok();
            CoTaskMemFree(Some(pw.0 as *const _));
            s.map(|raw| clean_audio_device_name(&raw))
        })();
        if com_ok {
            CoUninitialize();
        }
        res
    }
}

#[cfg(not(windows))]
pub fn resolve_audio_device_friendly_name(_device_id: &str) -> Option<String> {
    None
}

/// Detects SteelSeries Sonar physical output/input device re-routing changes across
/// `game`, `chat`, `media`, `aux`, and `mic` channels.
pub fn diff_sonar_routing(
    prev: &[(String, String, bool)],
    next: &[(String, String, bool)],
    duration_ms: u64,
) -> Option<OsdNotification> {
    if prev.is_empty() || next.is_empty() {
        return None;
    }
    let prev_map: HashMap<&str, &str> = prev
        .iter()
        .map(|(ch, dev, _)| (ch.as_str(), dev.as_str()))
        .collect();

    // Prioritize primary channels (game -> chat -> media -> aux -> mic)
    let priority = |ch: &str| -> u8 {
        match ch.to_lowercase().as_str() {
            "game" => 5,
            "chat" => 4,
            "media" => 3,
            "aux" => 2,
            "mic" => 1,
            _ => 0,
        }
    };

    let mut best: Option<(u8, &str, &str, &str)> = None;
    for (ch, new_dev, _) in next {
        let Some(&old_dev) = prev_map.get(ch.as_str()) else {
            continue;
        };
        if !new_dev.is_empty() && !old_dev.is_empty() && new_dev != old_dev {
            let p = priority(ch);
            if best.map(|(bp, _, _, _)| p > bp).unwrap_or(true) {
                best = Some((p, ch.as_str(), old_dev, new_dev.as_str()));
            }
        }
    }

    let (_, ch, old_id, new_id) = best?;
    let new_name = resolve_audio_device_friendly_name(new_id).unwrap_or_else(|| new_id.to_string());
    let old_name = resolve_audio_device_friendly_name(old_id);
    let ch_upper = ch.to_uppercase();
    let badge = if ch.eq_ignore_ascii_case("mic") {
        "MIC · SONAR".into()
    } else {
        format!("SONAR · {ch_upper}")
    };
    let delta = old_name
        .map(|o| format!("From {}", short_prev_name(&o)))
        .or_else(|| Some("Sonar device routing switched".into()));

    Some(OsdNotification {
        id: 0,
        category: OsdCategory::AudioDevice,
        badge,
        title: new_name,
        value_text: "ROUTED".into(),
        delta_text: delta,
        progress: None,
        muted: false,
        created_at: Instant::now(),
        duration_ms,
    })
}

/// Detects wireless headset connect / standby transitions (e.g. Arctis Nova Pro Wireless).
pub fn diff_headset_connection(
    prev_online: Option<bool>,
    next_online: bool,
    headset_name: &str,
    headset_pct: Option<u8>,
    duration_ms: u64,
) -> Option<OsdNotification> {
    let was = prev_online?;
    if was == next_online {
        return None;
    }
    let clean_name = if headset_name.trim().is_empty() {
        "Wireless Headset".into()
    } else {
        headset_name.trim().to_string()
    };
    if next_online {
        let val = headset_pct
            .map(|p| format!("{p}%"))
            .unwrap_or_else(|| "ONLINE".into());
        Some(OsdNotification {
            id: 0,
            category: OsdCategory::AudioDevice,
            badge: "HEADSET CONNECTED".into(),
            title: clean_name,
            value_text: val,
            delta_text: Some("Wireless headset powered on".into()),
            progress: headset_pct.map(|p| (p as f32 / 100.0).clamp(0.0, 1.0)),
            muted: false,
            created_at: Instant::now(),
            duration_ms,
        })
    } else {
        Some(OsdNotification {
            id: 0,
            category: OsdCategory::AudioDevice,
            badge: "HEADSET STANDBY".into(),
            title: clean_name,
            value_text: "OFFLINE".into(),
            delta_text: Some("Wireless headset powered off / standby".into()),
            progress: None,
            muted: true,
            created_at: Instant::now(),
            duration_ms,
        })
    }
}

pub fn clean_audio_device_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Audio Output".into();
    }
    // Trim redundant Sonar virtual driver suffix so the channel name stands out cleanly
    if let Some(idx) = trimmed.find(" (SteelSeries Sonar Virtual Audio Device)") {
        return trimmed[..idx].to_string();
    }
    if let Some(idx) = trimmed.find(" (SteelSeries Sonar") {
        return trimmed[..idx].to_string();
    }
    trimmed.to_string()
}

fn fanatec_slot_label(idx: u8) -> String {
    match idx {
        1..=5 => format!("Setup {idx}"),
        6 => "Auto Setup".into(),
        _ => "Active".into(),
    }
}

fn fmt_sen(v: u16) -> String {
    if v == 0 {
        "AUTO".into()
    } else {
        format!("{v}°")
    }
}

fn fmt_ffs(v: u8) -> String {
    if v == 0 { "LINEAR".into() } else { "PEAK".into() }
}

fn fmt_bli(v: u8) -> String {
    if v > 100 { "OFF".into() } else { format!("{v}%") }
}

fn fmt_dri(v: i8) -> String {
    if v == 0 { "OFF".into() } else { format!("{v:+}") }
}

fn fmt_mps(v: u8) -> String {
    match v {
        0 => "AUTO".into(),
        1 => "PULSE".into(),
        2 => "CONST".into(),
        3 => "ENC".into(),
        _ => format!("{v}"),
    }
}

fn fmt_apm(v: u8) -> String {
    match v {
        0 => "BITE".into(),
        1 => "CLU+HB".into(),
        2 => "BRK+THR".into(),
        3 => "ANALOG".into(),
        _ => format!("{v}"),
    }
}

fn fmt_int(v: u8) -> String {
    if v == 0 { "OFF".into() } else { format!("{v}") }
}

fn fmt_on_off_inv(v: u8) -> String {
    if v == 0 { "ON".into() } else { "OFF".into() }
}

/// Compare two connected Fanatec tuning snapshots and produce an OSD notification
/// if the preset slot or any of the 20 tuning parameters changed.
pub fn diff_fanatec_tuning(
    prev: &FanatecDeviceSnapshot,
    next: &FanatecDeviceSnapshot,
    duration_ms: u64,
) -> Option<OsdNotification> {
    if !prev.connected || !next.connected {
        return None;
    }

    let slot_now = fanatec_slot_label(next.setup_index);
    let badge = format!("FANATEC · {slot_now}");

    // 1. Preset Slot switch takes priority so changing S_1 -> S_2 doesn't spam sub-params
    if prev.setup_index != next.setup_index {
        let old_slot = fanatec_slot_label(prev.setup_index);
        return Some(OsdNotification {
            id: 0,
            category: OsdCategory::Fanatec,
            badge: "FANATEC · PRESET".into(),
            title: format!("Tuning Slot {old_slot} → {slot_now}"),
            value_text: slot_now,
            delta_text: Some(format!(
                "FF {}% · BRF {}% · NDP {}%",
                next.ff, next.brf, next.ndp
            )),
            progress: Some(next.ff as f32 / 100.0),
            muted: false,
            created_at: Instant::now(),
            duration_ms,
        });
    }

    // Helper closure for standard changes
    let make = |title: &str, val: String, old_s: String, progress: Option<f32>| -> OsdNotification {
        let delta = Some(format!("{old_s} → {val}"));
        OsdNotification {
            id: 0,
            category: OsdCategory::Fanatec,
            badge: badge.clone(),
            title: title.to_string(),
            value_text: val,
            delta_text: delta,
            progress,
            muted: false,
            created_at: Instant::now(),
            duration_ms,
        }
    };

    if prev.ff != next.ff {
        return Some(make("FF · Force Feedback", format!("{}%", next.ff), format!("{}%", prev.ff), Some(next.ff as f32 / 100.0)));
    }
    if prev.brf != next.brf {
        return Some(make("BRF · Brake Force", format!("{}%", next.brf), format!("{}%", prev.brf), Some(next.brf as f32 / 100.0)));
    }
    if prev.ndp != next.ndp {
        return Some(make("NDP · Natural Damper", format!("{}%", next.ndp), format!("{}%", prev.ndp), Some(next.ndp as f32 / 100.0)));
    }
    if prev.sen != next.sen {
        let prog = if next.sen == 0 { None } else { Some((next.sen as f32 / 2520.0).clamp(0.0, 1.0)) };
        return Some(make("SEN · Sensitivity", fmt_sen(next.sen), fmt_sen(prev.sen), prog));
    }
    if prev.ffs != next.ffs {
        return Some(make("FFS · FFB Scaling", fmt_ffs(next.ffs), fmt_ffs(prev.ffs), None));
    }
    if prev.nfr != next.nfr {
        return Some(make("NFR · Natural Friction", format!("{}%", next.nfr), format!("{}%", prev.nfr), Some(next.nfr as f32 / 100.0)));
    }
    if prev.nin != next.nin {
        return Some(make("NIN · Natural Inertia", format!("{}%", next.nin), format!("{}%", prev.nin), Some(next.nin as f32 / 100.0)));
    }
    if prev.int_val != next.int_val {
        return Some(make("INT · FFB Interpolation", fmt_int(next.int_val), fmt_int(prev.int_val), Some(next.int_val as f32 / 20.0)));
    }
    if prev.fei != next.fei {
        return Some(make("FEI · Force Intensity", format!("{}", next.fei), format!("{}", prev.fei), Some(next.fei as f32 / 100.0)));
    }
    if prev.for_val != next.for_val {
        return Some(make("FOR · Force Effect", format!("{}%", next.for_val), format!("{}%", prev.for_val), Some((next.for_val as f32 / 120.0).clamp(0.0, 1.0))));
    }
    if prev.spr != next.spr {
        return Some(make("SPR · Spring Effect", format!("{}%", next.spr), format!("{}%", prev.spr), Some((next.spr as f32 / 120.0).clamp(0.0, 1.0))));
    }
    if prev.dpr != next.dpr {
        return Some(make("DPR · Damper Effect", format!("{}%", next.dpr), format!("{}%", prev.dpr), Some((next.dpr as f32 / 120.0).clamp(0.0, 1.0))));
    }
    if prev.sho != next.sho {
        return Some(make("SHO · Shock / Rumble", format!("{}%", next.sho), format!("{}%", prev.sho), Some(next.sho as f32 / 100.0)));
    }
    if prev.bli != next.bli {
        let prog = if next.bli > 100 { None } else { Some(next.bli as f32 / 100.0) };
        return Some(make("BLI · Brake Level Ind.", fmt_bli(next.bli), fmt_bli(prev.bli), prog));
    }
    if prev.dri != next.dri {
        let prog = Some(((next.dri as f32 + 5.0) / 8.0).clamp(0.0, 1.0));
        return Some(make("DRI · Drift Mode", fmt_dri(next.dri), fmt_dri(prev.dri), prog));
    }
    if prev.mps != next.mps {
        return Some(make("MPS · Multi-Pos Switch", fmt_mps(next.mps), fmt_mps(prev.mps), None));
    }
    if prev.apm != next.apm {
        return Some(make("APM · Advanced Paddles", fmt_apm(next.apm), fmt_apm(prev.apm), None));
    }
    if prev.ful != next.ful {
        return Some(make("FUL · FullForce", format!("{}%", next.ful), format!("{}%", prev.ful), Some(next.ful as f32 / 100.0)));
    }
    if prev.bil != next.bil {
        return Some(make("BIL · Button Lights", fmt_on_off_inv(next.bil), fmt_on_off_inv(prev.bil), None));
    }
    if prev.rot != next.rot {
        return Some(make("ROT · Display Rotation", fmt_on_off_inv(next.rot), fmt_on_off_inv(prev.rot), None));
    }

    None
}

// ===================== WINDOWS CORE AUDIO VOLUME & DEVICE WATCHER =====================

#[cfg(windows)]
struct TrackedEndpoint {
    id: String,
    friendly_name: String,
    is_capture: bool,
    is_default: bool,
    vol_if: windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume,
    last_pct: i32,
    last_muted: bool,
}

#[cfg(windows)]
pub struct VolumeDeviceWatcher {
    com_init: bool,
    initialized: bool,
    tick: u64,
    endpoints: Vec<TrackedEndpoint>,
    last_state: HashMap<String, (i32, bool)>,
    known_devices: HashMap<String, (String, bool)>, // id -> (friendly_name, is_capture)
    default_render_id: String,
    default_render_name: String,
    default_comms_id: String,
    default_comms_name: String,
    default_capture_id: String,
    default_capture_name: String,
}

#[cfg(windows)]
impl VolumeDeviceWatcher {
    pub fn new() -> Self {
        let com_init = unsafe {
            use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
            CoInitializeEx(None, COINIT_MULTITHREADED).is_ok()
        };
        let mut s = Self {
            com_init,
            initialized: false,
            tick: 0,
            endpoints: Vec::new(),
            last_state: HashMap::new(),
            known_devices: HashMap::new(),
            default_render_id: String::new(),
            default_render_name: String::new(),
            default_comms_id: String::new(),
            default_comms_name: String::new(),
            default_capture_id: String::new(),
            default_capture_name: String::new(),
        };
        let _ = s.refresh_endpoints(2400);
        s.initialized = true;
        s
    }

    /// Lightweight ~0.05ms check to see if ANY Windows default playback, comms, or mic device changed.
    fn defaults_changed_quickly(&self) -> bool {
        use windows::Win32::Media::Audio::{
            EDataFlow, ERole, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eCommunications,
            eConsole, eRender,
        };
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};

        unsafe {
            let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return false;
            };
            let get_id = |flow: EDataFlow, role: ERole| -> String {
                enumerator
                    .GetDefaultAudioEndpoint(flow, role)
                    .ok()
                    .and_then(|d| d.GetId().ok())
                    .and_then(|pw| {
                        let s = pw.to_string().ok();
                        CoTaskMemFree(Some(pw.0 as *const _));
                        s
                    })
                    .unwrap_or_default()
            };
            let r = get_id(eRender, eConsole);
            let c = get_id(eRender, eCommunications);
            let m = get_id(eCapture, eConsole);
            (!r.is_empty() && r != self.default_render_id)
                || (!c.is_empty() && c != self.default_comms_id)
                || (!m.is_empty() && m != self.default_capture_id)
        }
    }

    fn refresh_endpoints(&mut self, duration_ms: u64) -> Option<OsdNotification> {
        use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::Media::Audio::{
            DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDeviceEnumerator, MMDeviceEnumerator,
            eCapture, eCommunications, eConsole, eRender,
        };
        use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};

        let mut device_notif: Option<OsdNotification> = None;

        unsafe {
            let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return None;
            };

            let get_default_id = |flow: EDataFlow, role: ERole| -> String {
                enumerator
                    .GetDefaultAudioEndpoint(flow, role)
                    .ok()
                    .and_then(|d| d.GetId().ok())
                    .and_then(|pw| {
                        let s = pw.to_string().ok();
                        CoTaskMemFree(Some(pw.0 as *const _));
                        s
                    })
                    .unwrap_or_default()
            };

            let def_render = get_default_id(eRender, eConsole);
            let def_comms = get_default_id(eRender, eCommunications);
            let def_capture = get_default_id(eCapture, eConsole);

            let mut next_endpoints = Vec::new();
            let mut next_known: HashMap<String, (String, bool)> = HashMap::new();
            let mut new_render_info: Option<(String, i32, bool)> = None;
            let mut new_comms_info: Option<(String, i32, bool)> = None;
            let mut new_capture_info: Option<(String, i32, bool)> = None;

            for &(flow, is_capture) in &[(eRender, false), (eCapture, true)] {
                let Ok(col) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
                    continue;
                };
                let count = col.GetCount().unwrap_or(0);
                for i in 0..count {
                    let Ok(dev) = col.Item(i) else { continue };
                    let id = dev
                        .GetId()
                        .ok()
                        .and_then(|pw| {
                            let s = pw.to_string().ok();
                            CoTaskMemFree(Some(pw.0 as *const _));
                            s
                        })
                        .unwrap_or_default();
                    if id.is_empty() {
                        continue;
                    }

                    let friendly_raw = dev
                        .OpenPropertyStore(STGM_READ)
                        .ok()
                        .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName).ok())
                        .and_then(|pv| {
                            PropVariantToStringAlloc(&pv).ok().and_then(|pw| {
                                let s = pw.to_string().ok();
                                CoTaskMemFree(Some(pw.0 as *const _));
                                s
                            })
                        })
                        .unwrap_or_else(|| {
                            if is_capture {
                                format!("Microphone {}", i + 1)
                            } else {
                                format!("Audio Output {}", i + 1)
                            }
                        });

                    let friendly_name = clean_audio_device_name(&friendly_raw);
                    next_known.insert(id.clone(), (friendly_name.clone(), is_capture));

                    let Ok(vol_if): Result<IAudioEndpointVolume, _> =
                        dev.Activate(CLSCTX_ALL, None)
                    else {
                        continue;
                    };

                    let cur_scalar = vol_if.GetMasterVolumeLevelScalar().unwrap_or(0.0);
                    let cur_pct = (cur_scalar * 100.0).round().clamp(0.0, 100.0) as i32;
                    let cur_muted = vol_if.GetMute().map(|b| b.as_bool()).unwrap_or(false);

                    let (last_pct, last_muted) = self
                        .last_state
                        .get(&id)
                        .copied()
                        .unwrap_or((cur_pct, cur_muted));
                    self.last_state.entry(id.clone()).or_insert((cur_pct, cur_muted));

                    let is_default = if is_capture {
                        !def_capture.is_empty() && id == def_capture
                    } else {
                        !def_render.is_empty() && id == def_render
                    };

                    if !is_capture && id == def_render {
                        new_render_info = Some((friendly_name.clone(), cur_pct, cur_muted));
                    }
                    if !is_capture && id == def_comms {
                        new_comms_info = Some((friendly_name.clone(), cur_pct, cur_muted));
                    }
                    if is_capture && id == def_capture {
                        new_capture_info = Some((friendly_name.clone(), cur_pct, cur_muted));
                    }

                    next_endpoints.push(TrackedEndpoint {
                        id,
                        friendly_name,
                        is_capture,
                        is_default,
                        vol_if,
                        last_pct,
                        last_muted,
                    });
                }
            }

            if self.initialized {
                let render_changed = !def_render.is_empty()
                    && !self.default_render_id.is_empty()
                    && def_render != self.default_render_id;
                let comms_changed = !def_comms.is_empty()
                    && !self.default_comms_id.is_empty()
                    && def_comms != self.default_comms_id;
                let capture_changed = !def_capture.is_empty()
                    && !self.default_capture_id.is_empty()
                    && def_capture != self.default_capture_id;

                // 1. Default Playback Output switched (highest priority)
                if render_changed {
                    if let Some((name, pct, muted)) = &new_render_info {
                        let delta = if !self.default_render_name.is_empty() {
                            format!("From {}", short_prev_name(&self.default_render_name))
                        } else {
                            "Active playback device switched".into()
                        };
                        device_notif = Some(OsdNotification {
                            id: 0,
                            category: OsdCategory::AudioDevice,
                            badge: "AUDIO OUTPUT".into(),
                            title: name.clone(),
                            value_text: if *muted { "MUTED".into() } else { format!("{pct}%") },
                            delta_text: Some(delta),
                            progress: Some(*pct as f32 / 100.0),
                            muted: *muted,
                            created_at: Instant::now(),
                            duration_ms,
                        });
                    }
                }
                // 2. Default Communications Output switched independently
                else if comms_changed && def_comms != def_render {
                    if let Some((name, pct, muted)) = &new_comms_info {
                        let delta = if !self.default_comms_name.is_empty() {
                            format!("From {}", short_prev_name(&self.default_comms_name))
                        } else {
                            "Communications output switched".into()
                        };
                        device_notif = Some(OsdNotification {
                            id: 0,
                            category: OsdCategory::AudioDevice,
                            badge: "COMMS OUTPUT".into(),
                            title: name.clone(),
                            value_text: if *muted { "MUTED".into() } else { format!("{pct}%") },
                            delta_text: Some(delta),
                            progress: Some(*pct as f32 / 100.0),
                            muted: *muted,
                            created_at: Instant::now(),
                            duration_ms,
                        });
                    }
                }
                // 3. Default Microphone / Input switched
                else if capture_changed {
                    if let Some((name, pct, muted)) = &new_capture_info {
                        let delta = if !self.default_capture_name.is_empty() {
                            format!("From {}", short_prev_name(&self.default_capture_name))
                        } else {
                            "Active microphone switched".into()
                        };
                        device_notif = Some(OsdNotification {
                            id: 0,
                            category: OsdCategory::AudioDevice,
                            badge: "MIC INPUT".into(),
                            title: name.clone(),
                            value_text: if *muted { "MUTED".into() } else { format!("{pct}%") },
                            delta_text: Some(delta),
                            progress: Some(*pct as f32 / 100.0),
                            muted: *muted,
                            created_at: Instant::now(),
                            duration_ms,
                        });
                    }
                }
                // 4. Audio device plugged in / connected
                else if let Some((_, (name, is_cap))) = next_known
                    .iter()
                    .find(|(id, _)| !self.known_devices.contains_key(*id))
                {
                    device_notif = Some(OsdNotification {
                        id: 0,
                        category: OsdCategory::AudioDevice,
                        badge: if *is_cap {
                            "MIC CONNECTED".into()
                        } else {
                            "DEVICE CONNECTED".into()
                        },
                        title: name.clone(),
                        value_text: "ONLINE".into(),
                        delta_text: Some(if *is_cap {
                            "Microphone ready".into()
                        } else {
                            "Audio playback device ready".into()
                        }),
                        progress: None,
                        muted: false,
                        created_at: Instant::now(),
                        duration_ms,
                    });
                }
                // 5. Audio device unplugged / disconnected
                else if let Some((_, (name, is_cap))) = self
                    .known_devices
                    .iter()
                    .find(|(id, _)| !next_known.contains_key(*id))
                {
                    device_notif = Some(OsdNotification {
                        id: 0,
                        category: OsdCategory::AudioDevice,
                        badge: if *is_cap {
                            "MIC REMOVED".into()
                        } else {
                            "DEVICE REMOVED".into()
                        },
                        title: name.clone(),
                        value_text: "OFFLINE".into(),
                        delta_text: Some("Audio device disconnected".into()),
                        progress: None,
                        muted: true,
                        created_at: Instant::now(),
                        duration_ms,
                    });
                }
            }

            if let Some((name, _, _)) = new_render_info {
                self.default_render_name = name;
            }
            if let Some((name, _, _)) = new_comms_info {
                self.default_comms_name = name;
            }
            if let Some((name, _, _)) = new_capture_info {
                self.default_capture_name = name;
            }
            self.default_render_id = def_render;
            self.default_comms_id = def_comms;
            self.default_capture_id = def_capture;
            self.known_devices = next_known;
            self.endpoints = next_endpoints;
        }

        device_notif
    }

    pub fn poll(&mut self, duration_ms: u64) -> Option<OsdNotification> {
        self.tick = self.tick.wrapping_add(1);
        // Check default playback/comms/mic switch every 200ms, and full plug/unplug set every 500ms
        let need_refresh = (self.tick % 5 == 0)
            || (self.tick % 2 == 0 && self.defaults_changed_quickly());
        if need_refresh {
            if let Some(dev_notif) = self.refresh_endpoints(duration_ms) {
                return Some(dev_notif);
            }
        }

        // Scan all endpoints in this tick, update all cached states so mirrored changes
        // never double-fire, and choose the highest-priority changed device.
        let mut best: Option<(u8, OsdNotification)> = None;

        for ep in &mut self.endpoints {
            let (cur_pct, cur_muted) = unsafe {
                let Ok(scalar) = ep.vol_if.GetMasterVolumeLevelScalar() else {
                    continue;
                };
                let pct = (scalar * 100.0).round().clamp(0.0, 100.0) as i32;
                let muted = ep.vol_if.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                (pct, muted)
            };

            let old_pct = ep.last_pct;
            let old_muted = ep.last_muted;
            if cur_pct == old_pct && cur_muted == old_muted {
                continue;
            }

            ep.last_pct = cur_pct;
            ep.last_muted = cur_muted;
            self.last_state.insert(ep.id.clone(), (cur_pct, cur_muted));

            let is_sonar = ep.friendly_name.to_lowercase().contains("sonar");
            let priority: u8 = match (ep.is_capture, ep.is_default, is_sonar) {
                (false, true, _) => 4,
                (false, false, true) => 3,
                (false, false, false) => 2,
                (true, true, _) => 1,
                (true, false, _) => 0,
            };

            let badge = if ep.is_capture {
                if ep.is_default {
                    "MIC · DEFAULT".into()
                } else {
                    "MIC VOLUME".into()
                }
            } else if ep.is_default {
                "VOLUME · DEFAULT".into()
            } else if is_sonar {
                "VOLUME · SONAR".into()
            } else {
                "VOLUME".into()
            };

            let (value_text, delta_text) = if cur_muted != old_muted {
                if cur_muted {
                    ("MUTED".into(), Some(format!("Was {cur_pct}%")))
                } else {
                    (format!("{cur_pct}%"), Some("Unmuted".into()))
                }
            } else {
                (
                    if cur_muted {
                        format!("MUTED ({cur_pct}%)")
                    } else {
                        format!("{cur_pct}%")
                    },
                    Some(format!("{old_pct}% → {cur_pct}%")),
                )
            };

            let notif = OsdNotification {
                id: 0,
                category: OsdCategory::Volume,
                badge,
                title: ep.friendly_name.clone(),
                value_text,
                delta_text,
                progress: Some(cur_pct as f32 / 100.0),
                muted: cur_muted,
                created_at: Instant::now(),
                duration_ms,
            };

            if best.as_ref().map(|(p, _)| priority > *p).unwrap_or(true) {
                best = Some((priority, notif));
            }
        }

        best.map(|(_, n)| n)
    }
}

#[cfg(windows)]
impl Drop for VolumeDeviceWatcher {
    fn drop(&mut self) {
        if self.com_init {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

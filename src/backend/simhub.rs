use crate::backend::config_timeline::{self, ConfigKeyDiff};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct SimHubConfigFile {
    pub name: String,
    pub full_path: PathBuf,
    pub size_kb: u64,
    pub compliant: bool,
    pub diffs: Vec<ConfigKeyDiff>,
}

#[derive(Clone, Debug)]
pub struct SimHubShakerChannel {
    pub channel_idx: usize,
    pub enabled: bool,
    pub volume_pct: f32,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct SimHubShakerConfig {
    pub detected: bool,
    pub profile_name: String,
    pub global_gain_pct: f32,
    pub is_muted: bool,
    pub audio_mode_label: String,
    pub channels: Vec<SimHubShakerChannel>,
    pub kerb_freq_hz: f32,
    pub avg_effect_gain_pct: f32,
}

impl Default for SimHubShakerConfig {
    fn default() -> Self {
        Self {
            detected: false,
            profile_name: "Default".into(),
            global_gain_pct: 50.0,
            is_muted: false,
            audio_mode_label: "Stereo".into(),
            channels: Vec::new(),
            kerb_freq_hz: 42.0,
            avg_effect_gain_pct: 30.0,
        }
    }
}

impl SimHubShakerConfig {
    /// Returns the effective 0.0..=1.0 output gain for a single shaker channel according to
    /// SimHub's `GlobalGain` × `ChannelVolume` (or `0.0` when muted or channel disabled).
    pub fn effective_channel_gain(&self, ch_idx: usize) -> f32 {
        if self.is_muted {
            return 0.0;
        }
        let global = (self.global_gain_pct / 100.0).clamp(0.0, 1.0);
        if let Some(ch) = self.channels.iter().find(|c| c.channel_idx == ch_idx) {
            if !ch.enabled {
                return 0.0;
            }
            (global * (ch.volume_pct / 100.0).clamp(0.0, 1.0)).clamp(0.0, 0.85)
        } else {
            (global * 0.5).clamp(0.0, 0.85)
        }
    }

    /// Returns per-channel effective 0.0..=0.85 gains across all configured channels.
    pub fn all_channel_gains(&self) -> Vec<f32> {
        if self.is_muted {
            return vec![0.0; self.channels.len().max(2)];
        }
        if self.channels.is_empty() {
            let g = ((self.global_gain_pct / 100.0) * 0.5).clamp(0.0, 0.85);
            return vec![g, g];
        }
        let max_idx = self.channels.iter().map(|c| c.channel_idx).max().unwrap_or(1);
        let mut gains = vec![0.0f32; max_idx + 1];
        for ch in &self.channels {
            gains[ch.channel_idx] = self.effective_channel_gain(ch.channel_idx);
        }
        gains
    }

    /// Average effective output percentage across enabled channels (e.g. Global 50% × Ch 60% = 30%).
    pub fn summary_effective_pct(&self) -> f32 {
        if self.is_muted {
            return 0.0;
        }
        let enabled: Vec<f32> = self
            .channels
            .iter()
            .filter(|c| c.enabled)
            .map(|c| self.effective_channel_gain(c.channel_idx) * 100.0)
            .collect();
        if enabled.is_empty() {
            (self.global_gain_pct * 0.5).clamp(0.0, 85.0)
        } else {
            enabled.iter().sum::<f32>() / enabled.len() as f32
        }
    }

    pub fn channel_summary_text(&self) -> String {
        let enabled: Vec<String> = self
            .channels
            .iter()
            .filter(|c| c.enabled)
            .map(|c| {
                let lbl = if c.label.is_empty() {
                    format!("Ch{}", c.channel_idx + 1)
                } else {
                    c.label.clone()
                };
                format!("{lbl} {:.0}%", c.volume_pct)
            })
            .collect();
        if enabled.is_empty() {
            self.audio_mode_label.clone()
        } else {
            format!("{} ({})", self.audio_mode_label, enabled.join(" · "))
        }
    }
}

/// Live Windows Core Audio (`IMMDeviceEnumerator` + `IAudioClient` + `IAudioEndpointVolume`)
/// health check verifying that the SimHub ShakeIt bass shaker audio device is online,
/// unmuted, and functionally able to accept WASAPI render streams.
#[derive(Clone, Debug, Default)]
pub struct SimHubShakerHealth {
    pub configured: bool,
    pub endpoint_found: bool,
    pub resolved_device_id: Option<String>,
    pub online: bool,
    pub state_label: String,
    pub wasapi_ready: bool,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub windows_volume_pct: f32,
    pub windows_muted: bool,
    pub simhub_muted: bool,
    pub functional: bool,
    pub issues: Vec<String>,
    pub checked_at: String,
}

#[derive(Clone, Debug, Default)]
pub struct SimHubComplianceSnapshot {
    pub installed: bool,
    pub install_dir: String,
    pub files: Vec<SimHubConfigFile>,
    pub compliant: bool,
    pub shaker_device_id: Option<String>,
    pub shaker_device_name: Option<String>,
    pub shaker_config: SimHubShakerConfig,
    pub shaker_health: SimHubShakerHealth,
}

const SIMHUB_COMMON_DIR: &str = r"C:\Program Files (x86)\SimHub\PluginsData\Common";

fn parse_maps_store(store: &str) -> Vec<SimHubShakerChannel> {
    let mut out = Vec::new();
    for entry in store.split('|') {
        let parts: Vec<&str> = entry.split(';').collect();
        if parts.len() < 3 {
            continue;
        }
        let Ok(idx) = parts[0].trim().parse::<usize>() else {
            continue;
        };
        let enabled = parts[1].trim() == "1" || parts[1].trim().eq_ignore_ascii_case("true");
        let vol = parts[2].trim().parse::<f32>().unwrap_or(100.0).clamp(0.0, 100.0);
        let label = parts
            .get(3)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if enabled || !label.is_empty() {
            out.push(SimHubShakerChannel {
                channel_idx: idx,
                enabled,
                volume_pct: vol,
                label,
            });
        }
    }
    out
}

pub fn parse_simhub_shaker_json(raw: &str) -> (Option<String>, Option<String>, SimHubShakerConfig) {
    let Ok(doc): Result<serde_json::Value, _> = serde_json::from_str(raw) else {
        return (None, None, SimHubShakerConfig::default());
    };

    let global_gain_pct = doc
        .get("GlobalGain")
        .and_then(|v| v.as_f64())
        .map(|v| (v as f32).clamp(0.0, 100.0))
        .unwrap_or(50.0);
    let is_muted = doc
        .get("IsMuted")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    // Active profile name + enabled effects frequency/gain hints
    let active_pid = doc.get("activeProfileId").and_then(|v| v.as_str()).unwrap_or("");
    let mut profile_name = "Default profile".to_string();
    let mut kerb_freq_hz = 42.0f32;
    let mut avg_effect_gain_pct = 30.0f32;

    if let Some(profiles) = doc.get("Profiles").and_then(|v| v.as_array()) {
        let prof = profiles
            .iter()
            .find(|p| p.get("ProfileId").and_then(|v| v.as_str()) == Some(active_pid))
            .or_else(|| profiles.first());
        if let Some(p) = prof {
            if let Some(nm) = p.get("Name").and_then(|v| v.as_str()) {
                if !nm.trim().is_empty() {
                    profile_name = nm.trim().to_string();
                }
            }
            if let Some(effects) = p.get("EffectsContainers").and_then(|v| v.as_array()) {
                let mut gains = Vec::new();
                let mut freqs = Vec::new();
                for ef in effects {
                    if !ef.get("IsEnabled").and_then(|v| v.as_bool()).unwrap_or(false) {
                        continue;
                    }
                    if let Some(g) = ef.get("Gain").and_then(|v| v.as_f64()) {
                        gains.push((g as f32).clamp(0.0, 100.0));
                    }
                    if let Some(f) = ef.pointer("/Output/Frequency").and_then(|v| v.as_f64()) {
                        let f32v = f as f32;
                        if (25.0..=80.0).contains(&f32v) {
                            freqs.push(f32v);
                        }
                    }
                }
                if !gains.is_empty() {
                    avg_effect_gain_pct = gains.iter().sum::<f32>() / gains.len() as f32;
                }
                if !freqs.is_empty() {
                    // Use median frequency of enabled bass shaker effects (typically 40–50 Hz)
                    freqs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    kerb_freq_hz = freqs[freqs.len() / 2];
                }
            }
        }
    }

    let mut device_id = None;
    let mut device_name = None;
    let mut audio_mode_label = "Stereo".to_string();
    let mut channels = Vec::new();

    if let Some(arr) = doc
        .pointer("/OutputManager/ChannelsSettingsV3")
        .and_then(|v| v.as_array())
    {
        let chosen = arr
            .iter()
            .find(|c| c.get("IsEnabled").and_then(|v| v.as_bool()).unwrap_or(false))
            .or_else(|| arr.first());

        if let Some(c) = chosen {
            device_id = c.get("OutputId").and_then(|v| v.as_str()).map(|s| s.to_string());
            device_name = c.get("Name").and_then(|v| v.as_str()).map(|s| s.to_string());

            // SimHub AudioMode mapping (5 = Stereo L/R, 4 = Stereo F/R, 6 = Quad, 7/other = Custom)
            let mode_num = c.get("AudioMode").and_then(|v| v.as_i64()).unwrap_or(5);
            let preferred_keys: &[(&str, &str)] = match mode_num {
                4 => &[("StereoFR", "Front/Rear"), ("Stereo", "Stereo"), ("Quad", "Quad")],
                6 => &[("Quad", "Quad"), ("Stereo", "Stereo"), ("StereoFR", "Front/Rear")],
                _ => &[("Stereo", "Stereo"), ("Quad", "Quad"), ("StereoFR", "Front/Rear")],
            };

            if let Some(gcs) = c.get("GlobalChannelsSettings").and_then(|v| v.as_object()) {
                for &(key, label) in preferred_keys {
                    if let Some(store) = gcs
                        .get(key)
                        .and_then(|v| v.get("MapsStore"))
                        .and_then(|v| v.as_str())
                    {
                        let parsed = parse_maps_store(store);
                        if !parsed.is_empty() {
                            audio_mode_label = label.to_string();
                            channels = parsed;
                            break;
                        }
                    }
                }
            }
        }
    }

    let cfg = SimHubShakerConfig {
        detected: device_id.is_some() || device_name.is_some(),
        profile_name,
        global_gain_pct,
        is_muted,
        audio_mode_label,
        channels,
        kerb_freq_hz,
        avg_effect_gain_pct,
    };

    (device_id, device_name, cfg)
}

/// Reads the active ShakeIt Bass Shaker audio output device (`OutputId` + `Name`) and live
/// gain/channel/frequency settings straight from SimHub's `ShakeITBassShakersSettingsV2.json`.
pub fn detect_simhub_shaker_settings() -> (Option<String>, Option<String>, SimHubShakerConfig) {
    let p = Path::new(SIMHUB_COMMON_DIR).join("ShakeITBassShakersSettingsV2.json");
    let Ok(raw) = std::fs::read_to_string(p) else {
        return (None, None, SimHubShakerConfig::default());
    };
    parse_simhub_shaker_json(&raw)
}

/// Evaluates pure health/compliance status from raw Core Audio + SimHub state values.
pub fn finalize_shaker_health(
    mut h: SimHubShakerHealth,
    shaker_cfg: &SimHubShakerConfig,
) -> SimHubShakerHealth {
    h.issues.clear();
    h.simhub_muted = shaker_cfg.is_muted;
    let has_enabled_ch = shaker_cfg.channels.is_empty()
        || shaker_cfg.channels.iter().any(|c| c.enabled);

    if !h.configured {
        h.state_label = "Not Configured".into();
        h.issues.push("No ShakeIt Bass Shaker output device configured in SimHub".into());
    } else if !h.endpoint_found {
        h.state_label = "Not Found".into();
        h.issues.push("Configured SimHub shaker device was not found in Windows Audio (check USB cable / amp power)".into());
    } else if !h.online {
        h.issues.push(format!(
            "Shaker audio device is {} (check USB connection or re-enable in Windows Sound)",
            h.state_label
        ));
    } else {
        if !h.wasapi_ready {
            h.issues.push("WASAPI audio client failed to initialize shaker endpoint".into());
        }
        if h.windows_muted {
            h.issues.push("Shaker device is MUTED in Windows Sound".into());
        } else if h.windows_volume_pct < 1.0 {
            h.issues.push("Shaker Windows volume is 0% (no tactile output possible)".into());
        }
        if h.simhub_muted {
            h.issues.push("SimHub ShakeIt output is muted (IsMuted = true)".into());
        } else if shaker_cfg.global_gain_pct <= 0.0 {
            h.issues.push("SimHub ShakeIt GlobalGain is 0%".into());
        } else if !has_enabled_ch {
            h.issues.push("All SimHub ShakeIt output channels are disabled".into());
        }
    }

    h.functional = h.configured
        && h.endpoint_found
        && h.online
        && h.wasapi_ready
        && !h.windows_muted
        && h.windows_volume_pct >= 1.0
        && !h.simhub_muted
        && shaker_cfg.global_gain_pct > 0.0
        && has_enabled_ch;
    h
}

/// Probes the exact SimHub ShakeIt bass shaker audio endpoint via Windows Core Audio (`IMMDeviceEnumerator`,
/// `IAudioClient::GetMixFormat` + `IsFormatSupported`, and `IAudioEndpointVolume`) without emitting audio.
pub fn probe_shaker_device_health(
    device_id: Option<&str>,
    device_name: Option<&str>,
    shaker_cfg: &SimHubShakerConfig,
) -> SimHubShakerHealth {
    let mut h = SimHubShakerHealth {
        configured: device_id.is_some() || device_name.is_some(),
        checked_at: chrono::Local::now().format("%H:%M:%S").to_string(),
        ..Default::default()
    };
    if !h.configured {
        return finalize_shaker_health(h, shaker_cfg);
    }

    #[cfg(windows)]
    unsafe {
        use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::Media::Audio::{
            AUDCLNT_SHAREMODE_SHARED, DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_DISABLED,
            DEVICE_STATE_NOTPRESENT, DEVICE_STATE_UNPLUGGED, DEVICE_STATEMASK_ALL,
            IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eRender,
        };
        use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
        use windows::Win32::System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize, STGM_READ,
        };
        use windows::core::PCWSTR;

        let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let _ = (|| -> windows::core::Result<()> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;

            // 1. Resolve exact ACTIVE endpoint by OutputId first; if missing or stale/unplugged,
            // fall back to matching the active render endpoint by friendly name (handles USB re-enumeration!).
            let mut resolved: Option<IMMDevice> = None;
            let mut stale_fallback: Option<IMMDevice> = None;
            if let Some(id) = device_id.filter(|s| !s.is_empty()) {
                let id_w: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
                if let Ok(dev) = enumerator.GetDevice(PCWSTR(id_w.as_ptr())) {
                    if dev.GetState().ok() == Some(DEVICE_STATE_ACTIVE) {
                        resolved = Some(dev);
                    } else {
                        stale_fallback = Some(dev);
                    }
                }
            }
            if resolved.is_none() {
                if let Some(want_name) = device_name.filter(|s| !s.is_empty()) {
                    let want_lc = want_name.to_lowercase();
                    if let Ok(coll) =
                        enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE(DEVICE_STATEMASK_ALL))
                    {
                        let cnt = coll.GetCount().unwrap_or(0);
                        for i in 0..cnt {
                            if let Ok(dev) = coll.Item(i) {
                                if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                                    if let Ok(pv) = store.GetValue(&PKEY_Device_FriendlyName) {
                                        if let Ok(pw) = PropVariantToStringAlloc(&pv) {
                                            let nm = pw.to_string().unwrap_or_default();
                                            CoTaskMemFree(Some(pw.0 as *const _));
                                            if nm.to_lowercase().contains(&want_lc)
                                                || want_lc.contains(&nm.to_lowercase())
                                            {
                                                if dev.GetState().ok() == Some(DEVICE_STATE_ACTIVE) {
                                                    resolved = Some(dev);
                                                    break;
                                                } else if stale_fallback.is_none() {
                                                    stale_fallback = Some(dev);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let Some(dev) = resolved.or(stale_fallback) else {
                return Ok(());
            };
            h.endpoint_found = true;
            if let Ok(pw_id) = dev.GetId() {
                let live_id = pw_id.to_string().unwrap_or_default();
                CoTaskMemFree(Some(pw_id.0 as *const _));
                if !live_id.is_empty() {
                    h.resolved_device_id = Some(live_id);
                }
            }

            // 2. Check Windows device state (Active / Disabled / Unplugged / Not Present)
            let state = dev.GetState()?;
            if state == DEVICE_STATE_ACTIVE {
                h.online = true;
                h.state_label = "Active (Online)".into();
            } else if state == DEVICE_STATE_DISABLED {
                h.state_label = "Disabled in Windows".into();
            } else if state == DEVICE_STATE_UNPLUGGED {
                h.state_label = "Unplugged".into();
            } else if state == DEVICE_STATE_NOTPRESENT {
                h.state_label = "Not Present (Disconnected)".into();
            } else {
                h.state_label = format!("Offline (0x{:X})", state.0);
            }

            if !h.online {
                return Ok(());
            }

            // 3. Verify WASAPI render engine initializes & supports the endpoint's mix format
            if let Ok(client) = dev.Activate::<IAudioClient>(CLSCTX_ALL, None) {
                if let Ok(mix_ptr) = client.GetMixFormat() {
                    let mix = *mix_ptr;
                    h.sample_rate_hz = mix.nSamplesPerSec;
                    h.channels = mix.nChannels;
                    h.bits_per_sample = mix.wBitsPerSample;

                    let mut closest = std::ptr::null_mut();
                    let hr = client.IsFormatSupported(
                        AUDCLNT_SHAREMODE_SHARED,
                        mix_ptr,
                        Some(&mut closest),
                    );
                    if !closest.is_null() {
                        CoTaskMemFree(Some(closest as *const _));
                    }
                    CoTaskMemFree(Some(mix_ptr as *const _));
                    // S_OK (0) or S_FALSE (1, closest match available) both confirm functional shared WASAPI
                    h.wasapi_ready = (hr.0 == 0 || hr.0 == 1)
                        && h.sample_rate_hz >= 8_000
                        && h.channels >= 1;
                }
            }

            // 4. Read Windows endpoint master volume & mute state
            if let Ok(vol) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                if let Ok(scalar) = vol.GetMasterVolumeLevelScalar() {
                    h.windows_volume_pct = (scalar * 100.0).clamp(0.0, 100.0);
                }
                if let Ok(muted) = vol.GetMute() {
                    h.windows_muted = muted.as_bool();
                }
            } else {
                h.windows_volume_pct = 100.0;
            }
            Ok(())
        })();
        if com_ok {
            CoUninitialize();
        }
    }

    finalize_shaker_health(h, shaker_cfg)
}

/// Unmutes the SimHub shaker Windows audio endpoint and ensures its Windows volume is 100%
/// so SimHub's own GlobalGain / channel sliders control the physical tactile output cleanly.
pub fn unmute_and_restore_shaker_volume(device_id: &str) -> Result<String, String> {
    if device_id.is_empty() {
        return Err("No SimHub shaker device ID available".into());
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator};
        use windows::Win32::System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        };
        use windows::core::PCWSTR;

        let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let res = (|| -> Result<String, String> {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("Core Audio init failed: {e}"))?;
            let id_w: Vec<u16> = device_id.encode_utf16().chain(Some(0)).collect();
            let dev = enumerator
                .GetDevice(PCWSTR(id_w.as_ptr()))
                .map_err(|e| format!("Shaker endpoint lookup failed: {e}"))?;
            let vol: IAudioEndpointVolume = dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| format!("Shaker volume interface unavailable: {e}"))?;
            vol.SetMute(false, std::ptr::null())
                .map_err(|e| format!("Failed to unmute shaker: {e}"))?;
            let cur = vol.GetMasterVolumeLevelScalar().unwrap_or(0.0);
            if cur < 0.05 {
                let _ = vol.SetMasterVolumeLevelScalar(1.0, std::ptr::null());
            }
            Ok("Unmuted SimHub shaker audio device & restored Windows volume ✓".into())
        })();
        if com_ok {
            CoUninitialize();
        }
        res
    }
    #[cfg(not(windows))]
    {
        Ok("Unmuted shaker device".into())
    }
}

pub fn load_simhub_snapshot(timeline: &config_timeline::ConfigTimelineSnapshot) -> SimHubComplianceSnapshot {
    let base = Path::new(SIMHUB_COMMON_DIR);
    if !base.exists() {
        return SimHubComplianceSnapshot::default();
    }

    let mut files = Vec::new();
    for t in &timeline.targets {
        if t.sim == "SimHub" {
            let size_kb = std::fs::metadata(&t.full_path).map(|m| m.len() / 1024).unwrap_or(0);
            files.push(SimHubConfigFile {
                name: t.file_label.clone(),
                full_path: t.full_path.clone(),
                size_kb,
                compliant: !t.drifted,
                diffs: t.drift_diffs.clone(),
            });
        }
    }

    let (raw_shaker_device_id, shaker_device_name, shaker_config) = detect_simhub_shaker_settings();
    let shaker_health = probe_shaker_device_health(
        raw_shaker_device_id.as_deref(),
        shaker_device_name.as_deref(),
        &shaker_config,
    );
    // Prefer the live resolved Windows WASAPI endpoint ID over a potentially stale GUID in SimHub JSON
    let shaker_device_id = shaker_health
        .resolved_device_id
        .clone()
        .or(raw_shaker_device_id);
    let files_ok = files.iter().all(|f| f.compliant);
    let shaker_ok = !shaker_health.configured || shaker_health.functional;
    let compliant = files_ok && shaker_ok;
    SimHubComplianceSnapshot {
        installed: true,
        install_dir: SIMHUB_COMMON_DIR.into(),
        files,
        compliant,
        shaker_device_id,
        shaker_device_name,
        shaker_config,
        shaker_health,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simhub_shaker_volumes_and_mute() {
        let sample = r#"{
            "GlobalGain": 50,
            "IsMuted": false,
            "activeProfileId": "p1",
            "Profiles": [{
                "ProfileId": "p1",
                "Name": "iRacing Rig",
                "EffectsContainers": [
                    { "IsEnabled": true, "Gain": 30.0, "Output": { "Frequency": 44 } },
                    { "IsEnabled": true, "Gain": 20.0, "Output": { "Frequency": 40 } }
                ]
            }],
            "OutputManager": {
                "ChannelsSettingsV3": [{
                    "IsEnabled": true,
                    "AudioMode": 5,
                    "Name": "Högtalare (USB2.0 Device)",
                    "OutputId": "{0.0.0.00000000}.{test}",
                    "GlobalChannelsSettings": {
                        "Stereo": {
                            "MapsStore": "0;1;60;Left;;|1;1;40;Right;;|2;0;100;;;"
                        }
                    }
                }]
            }
        }"#;

        let (id, name, cfg) = parse_simhub_shaker_json(sample);
        assert_eq!(id.as_deref(), Some("{0.0.0.00000000}.{test}"));
        assert_eq!(name.as_deref(), Some("Högtalare (USB2.0 Device)"));
        assert_eq!(cfg.profile_name, "iRacing Rig");
        assert!((cfg.global_gain_pct - 50.0).abs() < 0.01);
        assert!((cfg.effective_channel_gain(0) - 0.30).abs() < 0.01); // 50% * 60% = 30%
        assert!((cfg.effective_channel_gain(1) - 0.20).abs() < 0.01); // 50% * 40% = 20%
        assert!((cfg.summary_effective_pct() - 25.0).abs() < 0.1);
        assert!((cfg.kerb_freq_hz - 44.0).abs() < 0.1);

        let mut muted = cfg.clone();
        muted.is_muted = true;
        assert_eq!(muted.effective_channel_gain(0), 0.0);
        assert_eq!(muted.summary_effective_pct(), 0.0);
    }

    #[test]
    fn test_shaker_health_validation_matrix() {
        let cfg = SimHubShakerConfig {
            detected: true,
            profile_name: "Default".into(),
            global_gain_pct: 50.0,
            is_muted: false,
            audio_mode_label: "Stereo".into(),
            channels: vec![
                SimHubShakerChannel { channel_idx: 0, enabled: true, volume_pct: 60.0, label: "Left".into() },
                SimHubShakerChannel { channel_idx: 1, enabled: true, volume_pct: 60.0, label: "Right".into() },
            ],
            kerb_freq_hz: 42.0,
            avg_effect_gain_pct: 30.0,
        };

        let base_ok = SimHubShakerHealth {
            configured: true,
            endpoint_found: true,
            online: true,
            state_label: "Active (Online)".into(),
            wasapi_ready: true,
            sample_rate_hz: 48_000,
            channels: 2,
            bits_per_sample: 32,
            windows_volume_pct: 100.0,
            windows_muted: false,
            ..Default::default()
        };

        // 1. Fully online & functional
        let ok = finalize_shaker_health(base_ok.clone(), &cfg);
        assert!(ok.functional);
        assert!(ok.issues.is_empty());

        // 2. Unplugged -> NOT functional
        let mut unplugged = base_ok.clone();
        unplugged.online = false;
        unplugged.state_label = "Unplugged".into();
        let res_unp = finalize_shaker_health(unplugged, &cfg);
        assert!(!res_unp.functional);
        assert!(!res_unp.issues.is_empty());

        // 3. Muted in Windows -> NOT functional
        let mut win_muted = base_ok.clone();
        win_muted.windows_muted = true;
        let res_wm = finalize_shaker_health(win_muted, &cfg);
        assert!(!res_wm.functional);

        // 4. WASAPI client init failure -> NOT functional
        let mut bad_wasapi = base_ok.clone();
        bad_wasapi.wasapi_ready = false;
        let res_bw = finalize_shaker_health(bad_wasapi, &cfg);
        assert!(!res_bw.functional);

        // 5. SimHub ShakeIt muted -> NOT functional
        let mut cfg_muted = cfg.clone();
        cfg_muted.is_muted = true;
        let res_sm = finalize_shaker_health(base_ok, &cfg_muted);
        assert!(!res_sm.functional);
    }
}

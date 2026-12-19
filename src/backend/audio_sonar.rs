use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SonarStatus {
    pub gg_installed: bool,
    pub api_reachable: bool,
    pub sonar_enabled: bool,
    pub sonar_ready: bool,
    pub sonar_running: bool,
    pub sonar_base_url: Option<String>,
    pub routing_summary: Vec<(String, String, bool)>, // (channel, device_id, is_running)
    pub active_game_device_id: Option<String>,
    pub active_game_device_name: Option<String>,
    pub physical_outputs: Vec<(String, String)>, // (device_id, friendly_name)
    pub error: Option<String>,
}

impl SonarStatus {
    pub fn healthy(&self) -> bool {
        self.api_reachable
            && self.sonar_enabled
            && self.sonar_ready
            && self.sonar_running
            && self.sonar_base_url.is_some()
    }
}

const CORE_PROPS_CANDIDATES: &[&str] = &[
    r"C:\ProgramData\SteelSeries\GG\coreProps.json",
    r"C:\ProgramData\SteelSeries\SteelSeries Engine 3\coreProps.json",
];

fn sonar_http() -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(3))
        .build()
        .ok()
}

pub fn check_sonar_status() -> SonarStatus {
    let mut st = SonarStatus::default();
    let Some(core_props) = CORE_PROPS_CANDIDATES.iter().find(|p| Path::new(p).exists()) else {
        st.error = Some("SteelSeries GG not installed (coreProps.json not found).".into());
        return st;
    };
    st.gg_installed = true;

    let Ok(raw) = std::fs::read_to_string(core_props) else {
        st.error = Some("Cannot read coreProps.json".into());
        return st;
    };
    let Ok(doc): Result<serde_json::Value, _> = serde_json::from_str(&raw) else {
        st.error = Some("Invalid coreProps.json".into());
        return st;
    };
    let Some(addr) = doc.get("ggEncryptedAddress").and_then(|v| v.as_str()) else {
        st.error = Some("GG not running (no ggEncryptedAddress)".into());
        return st;
    };

    let Some(client) = sonar_http() else {
        st.error = Some("HTTP client init failed".into());
        return st;
    };

    let url = format!("https://{addr}/subApps");
    match client.get(&url).send() {
        Ok(resp) if resp.status().is_success() => {
            st.api_reachable = true;
            if let Ok(json) = resp.json::<serde_json::Value>() {
                if let Some(sonar) = json.pointer("/subApps/sonar") {
                    st.sonar_enabled = sonar.get("isEnabled").and_then(|v| v.as_bool()).unwrap_or(false);
                    st.sonar_ready = sonar.get("isReady").and_then(|v| v.as_bool()).unwrap_or(false);
                    st.sonar_running = sonar.get("isRunning").and_then(|v| v.as_bool()).unwrap_or(false);
                    st.sonar_base_url = sonar
                        .pointer("/metadata/webServerAddress")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                }
            }
            if let Some(base) = &st.sonar_base_url {
                // Fetch physical render devices for clean name resolution & UI display
                let mut dev_name_map = std::collections::HashMap::<String, String>::new();
                if let Ok(r) = client.get(format!("{base}/audioDevices")).send() {
                    if let Ok(arr) = r.json::<Vec<serde_json::Value>>() {
                        for d in arr {
                            let id = d.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let name = d
                                .get("friendlyName")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let flow = d.get("dataFlow").and_then(|v| v.as_str()).unwrap_or("");
                            let role = d.get("role").and_then(|v| v.as_str()).unwrap_or("none");
                            if !id.is_empty() && !name.is_empty() {
                                dev_name_map.insert(id.clone(), name.clone());
                                let is_virtual = role != "none"
                                    || name.to_lowercase().contains("steelseries sonar");
                                if flow == "render" && !is_virtual {
                                    st.physical_outputs.push((id, name));
                                }
                            }
                        }
                    }
                }

                // Read Classic Mode redirections first (most users), falling back to Streamer Mode
                let mut loaded_routes = false;
                for ep in ["classicRedirections", "streamRedirections"] {
                    if let Ok(r) = client.get(format!("{base}/{ep}")).send() {
                        if let Ok(arr) = r.json::<Vec<serde_json::Value>>() {
                            if !arr.is_empty() {
                                for item in arr {
                                    let id = item
                                        .get("id")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    let dev = item
                                        .get("deviceId")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    let running = item
                                        .get("isRunning")
                                        .and_then(|v| v.as_bool())
                                        .unwrap_or(false);
                                    if id.eq_ignore_ascii_case("game") && !dev.is_empty() {
                                        st.active_game_device_id = Some(dev.clone());
                                        st.active_game_device_name = dev_name_map
                                            .get(&dev)
                                            .cloned()
                                            .or_else(|| {
                                                crate::backend::osd_watcher::resolve_audio_device_friendly_name(&dev)
                                            });
                                    }
                                    st.routing_summary.push((id, dev, running));
                                }
                                loaded_routes = true;
                                break;
                            }
                        }
                    }
                }
                let _ = loaded_routes;
            }
        }
        Ok(resp) => {
            st.error = Some(format!("GG API HTTP {}", resp.status()));
        }
        Err(e) => {
            st.error = Some(format!("GG API unreachable: {e}"));
        }
    }
    st
}

pub fn reroute_sonar_to_headset(headset_fragment: &str) -> Result<String, String> {
    reroute_sonar_to_device(headset_fragment)
}

/// Routes all 4 Sonar playback channels (`game`, `chat`, `media`, `aux`) to the physical
/// render device matching `device_fragment` (works in both Sonar Classic Mode and Streamer Mode).
pub fn reroute_sonar_to_device(device_fragment: &str) -> Result<String, String> {
    let st = check_sonar_status();
    let Some(base) = st.sonar_base_url else {
        return Err(st.error.unwrap_or_else(|| "Sonar web server unavailable".into()));
    };
    let client = sonar_http().ok_or("HTTP client init failed")?;

    let devices: Vec<serde_json::Value> = client
        .get(format!("{base}/audioDevices"))
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;

    let frag_lower = device_fragment.to_lowercase();
    let target = devices.iter().find(|d| {
        let name = d.get("friendlyName").and_then(|v| v.as_str()).unwrap_or("");
        let nl = name.to_lowercase();
        let flow = d.get("dataFlow").and_then(|v| v.as_str()).unwrap_or("");
        let role = d.get("role").and_then(|v| v.as_str()).unwrap_or("none");
        let is_virtual = role != "none" || nl.contains("steelseries sonar");
        flow == "render" && !is_virtual && nl.contains(&frag_lower)
    });

    let Some(dev) = target else {
        return Err(format!("No active render device matching '{device_fragment}'"));
    };
    let dev_id = dev.get("id").and_then(|v| v.as_str()).ok_or("Missing device id")?;
    let dev_name = dev.get("friendlyName").and_then(|v| v.as_str()).unwrap_or(device_fragment);

    let encoded_id = url_encode(dev_id);
    let mut routed = 0;
    for ch in ["game", "chat", "media", "aux"] {
        // Try Classic Mode first, then Streamer Mode (and chatRender alias)
        let classic_url = format!("{base}/classicRedirections/{ch}/deviceId/{encoded_id}");
        if client.put(&classic_url).send().map(|r| r.status().is_success()).unwrap_or(false) {
            routed += 1;
            continue;
        }
        let stream_url = format!("{base}/streamRedirections/{ch}/deviceId/{encoded_id}");
        if client.put(&stream_url).send().map(|r| r.status().is_success()).unwrap_or(false) {
            routed += 1;
        }
    }
    if routed == 0 {
        return Err(format!("Sonar rejected routing to {dev_name}"));
    }
    Ok(format!("Sonar ({routed}/4 ch) → {dev_name}"))
}

/// Routes Sonar to the preferred fallback speaker device (matching `fallback_fragment`, or auto-picking
/// the first active non-headset, non-Oculus, non-SimHub-shaker physical output).
pub fn reroute_sonar_to_fallback(
    primary_headset_fragment: &str,
    fallback_fragment: &str,
) -> Result<String, String> {
    if !fallback_fragment.trim().is_empty() {
        if let Ok(msg) = reroute_sonar_to_device(fallback_fragment) {
            return Ok(msg);
        }
    }
    let st = check_sonar_status();
    let head_l = primary_headset_fragment.to_lowercase();
    if let Some((_, name)) = st.physical_outputs.iter().find(|(_, n)| {
        let nl = n.to_lowercase();
        !nl.contains(&head_l)
            && !nl.contains("oculus")
            && !nl.contains("usb2.0")
            && !nl.contains("spdif")
    }) {
        return reroute_sonar_to_device(name);
    }
    Err("No fallback speaker device found in Sonar".into())
}

pub fn restart_steelseries_gg() -> Result<String, String> {
    for proc_name in [
        "SteelSeriesGG.exe",
        "SteelSeriesGGClient.exe",
        "SteelSeriesSonar.exe",
        "SteelSeriesEngine.exe",
    ] {
        let _ = Command::new("taskkill").args(["/F", "/IM", proc_name]).output();
    }
    std::thread::sleep(Duration::from_millis(800));
    let launcher = r"C:\Program Files\SteelSeries\GG\SteelSeriesGG.exe";
    if Path::new(launcher).exists() {
        Command::new(launcher)
            .args(["-dataPath=C:\\ProgramData\\SteelSeries\\GG", "-dbEnv=production"])
            .spawn()
            .map_err(|e| format!("Failed to relaunch GG: {e}"))?;
        Ok("Restarted SteelSeries GG".into())
    } else {
        Err("SteelSeriesGG.exe not found at default path".into())
    }
}

/// Plays a native WASAPI shared-mode multichannel float signal directly to a specific
/// Windows render endpoint (`device_id` e.g. `{0.0.0.00000000}.{...}`).
/// - `target_channel`: `Some(ch)` isolates playback exclusively to channel `ch` (e.g. FL=0, FR=1, C=2, LFE=3, RL=4, RR=5, SL=6, SR=7);
///   `None` plays across all channels of the target device (used for SimHub bass shakers).
/// - `kerb_rhythm`: when true, outputs 42Hz kerb-slat bursts (110ms on / 70ms gap).
pub fn play_wasapi_signal(
    device_id: String,
    target_channel: Option<usize>,
    freq_hz: f32,
    duration_ms: u32,
    kerb_rhythm: bool,
    gain: f32,
) -> Result<(), String> {
    let gains = target_channel.map(|ch| {
        let mut v = vec![0.0f32; ch + 1];
        v[ch] = gain.clamp(0.0, 0.85);
        v
    });
    play_wasapi_signal_gains(device_id, gains, freq_hz, duration_ms, kerb_rhythm, gain)
}

/// Plays a WASAPI multichannel signal with explicit per-channel gain multipliers (e.g. from SimHub's
/// `GlobalGain × ChannelVolume` map) so asymmetric Left/Right or Quad shaker setups play at exact levels.
pub fn play_wasapi_signal_gains(
    device_id: String,
    per_channel_gains: Option<Vec<f32>>,
    freq_hz: f32,
    duration_ms: u32,
    kerb_rhythm: bool,
    fallback_gain: f32,
) -> Result<(), String> {
    if device_id.is_empty() {
        return Err("Target audio device ID is empty".into());
    }
    let gain = fallback_gain.clamp(0.0, 0.85);

    #[cfg(windows)]
    std::thread::spawn(move || {
        use windows::Win32::Media::Audio::{
            AUDCLNT_SHAREMODE_SHARED, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator,
            MMDeviceEnumerator,
        };
        use windows::Win32::System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize,
        };
        use windows::core::PCWSTR;

        unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let _ = (|| -> windows::core::Result<()> {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let id_w: Vec<u16> = device_id.encode_utf16().chain(Some(0)).collect();
                let device = enumerator.GetDevice(PCWSTR(id_w.as_ptr()))?;
                let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
                let mix_ptr = client.GetMixFormat()?;
                let mix = *mix_ptr;
                let sample_rate = mix.nSamplesPerSec.max(44_100);
                let channels = (mix.nChannels as usize).max(1);
                let bits = mix.wBitsPerSample;

                // 100ms shared-mode buffer (in 100-ns units)
                let hns_buf_dur: i64 = 1_000_000;
                client.Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    0,
                    hns_buf_dur,
                    0,
                    mix_ptr,
                    None,
                )?;
                let buf_frames = client.GetBufferSize()?;
                let render: IAudioRenderClient = client.GetService()?;
                CoTaskMemFree(Some(mix_ptr as *const _));

                let total_frames = ((sample_rate as u64 * duration_ms as u64) / 1000) as usize;
                let mut written: usize = 0;

                client.Start()?;

                while written < total_frames {
                    let padding = client.GetCurrentPadding()?;
                    let avail = (buf_frames.saturating_sub(padding)) as usize;
                    if avail == 0 {
                        std::thread::sleep(Duration::from_millis(8));
                        continue;
                    }
                    let chunk = avail.min(total_frames - written);
                    let data_ptr = render.GetBuffer(chunk as u32)?;

                    for f in 0..chunk {
                        let frame_idx = written + f;
                        let t = frame_idx as f32 / sample_rate as f32;

                        let env = if kerb_rhythm {
                            // 110ms burst + 70ms gap (180ms kerb-slat cycle)
                            let phase_ms = (t * 1000.0) % 180.0;
                            if phase_ms < 110.0 {
                                (phase_ms / 8.0).min(1.0) * ((110.0 - phase_ms) / 8.0).min(1.0)
                            } else {
                                0.0
                            }
                        } else {
                            (frame_idx as f32 / (sample_rate as f32 * 0.02)).min(1.0)
                                * ((total_frames - frame_idx) as f32 / (sample_rate as f32 * 0.02)).min(1.0)
                        };

                        let wave = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * env;

                        for ch in 0..channels {
                            let ch_gain = match &per_channel_gains {
                                Some(v) => v.get(ch).copied().unwrap_or(0.0).clamp(0.0, 0.85),
                                None => gain,
                            };
                            let val = wave * ch_gain;
                            if bits == 32 {
                                let out = (data_ptr as *mut f32).add(f * channels + ch);
                                *out = val;
                            } else if bits == 16 {
                                let out = (data_ptr as *mut i16).add(f * channels + ch);
                                *out = (val.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            }
                        }
                    }

                    render.ReleaseBuffer(chunk as u32, 0)?;
                    written += chunk;
                }

                // Let remaining buffered frames finish playing cleanly
                std::thread::sleep(Duration::from_millis(120));
                let _ = client.Stop();
                Ok(())
            })();
            if com_ok {
                CoUninitialize();
            }
        }
    });

    Ok(())
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

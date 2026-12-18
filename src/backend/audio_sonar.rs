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
                if let Ok(r) = client.get(format!("{base}/streamRedirections")).send() {
                    if let Ok(arr) = r.json::<Vec<serde_json::Value>>() {
                        for item in arr {
                            let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let dev = item.get("deviceId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let running = item.get("isRunning").and_then(|v| v.as_bool()).unwrap_or(false);
                            st.routing_summary.push((id, dev, running));
                        }
                    }
                }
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

    let frag_lower = headset_fragment.to_lowercase();
    let target = devices.iter().find(|d| {
        let name = d.get("friendlyName").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
        let flow = d.get("dataFlow").and_then(|v| v.as_str()).unwrap_or("");
        let is_vad = d.get("role").and_then(|v| v.as_str()).unwrap_or("") != "none";
        flow == "render" && !is_vad && name.contains(&frag_lower)
    });

    let Some(dev) = target else {
        return Err(format!("No active render device matching '{headset_fragment}'"));
    };
    let dev_id = dev.get("id").and_then(|v| v.as_str()).ok_or("Missing device id")?;
    let dev_name = dev.get("friendlyName").and_then(|v| v.as_str()).unwrap_or(headset_fragment);

    let mut routed = 0;
    for ch in ["game", "chat", "media", "aux"] {
        let url = format!("{base}/streamRedirections/{ch}/deviceId/{}", url_encode(dev_id));
        if client.put(&url).send().map(|r| r.status().is_success()).unwrap_or(false) {
            routed += 1;
        }
    }
    Ok(format!("Re-routed {routed}/4 Sonar channels → {dev_name}"))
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

/// Generates a short in-memory PCM WAV sine burst and plays it via WinMM `PlaySoundW`
/// for speaker channel verification or 42Hz bass-shaker kerb-strike testing.
pub fn play_test_tone(freq_hz: f32, duration_ms: u32, kerb_rhythm: bool) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_SYNC};
        let sample_rate: u32 = 44_100;
        let num_samples = (sample_rate * duration_ms / 1000) as usize;
        let data_bytes = (num_samples * 2) as u32;
        let mut wav = Vec::with_capacity(44 + data_bytes as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes()); // PCM header size
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
        wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_bytes.to_le_bytes());

        for i in 0..num_samples {
            let t = i as f32 / sample_rate as f32;
            let env = if kerb_rhythm {
                // Kerb-slat 12Hz pulse modulation on 42Hz fundamental
                if ((t * 12.0) % 1.0) < 0.55 { 0.85 } else { 0.1 }
            } else {
                let fade = (i as f32 / 800.0).min(1.0) * ((num_samples - i) as f32 / 800.0).min(1.0);
                0.45 * fade
            };
            let s = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * env;
            let pcm = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            wav.extend_from_slice(&pcm.to_le_bytes());
        }

        unsafe {
            let _ = PlaySoundW(
                windows::core::PCWSTR(wav.as_ptr() as *const u16),
                None,
                SND_MEMORY | SND_SYNC,
            );
        }
    });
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

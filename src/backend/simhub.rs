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

#[derive(Clone, Debug, Default)]
pub struct SimHubComplianceSnapshot {
    pub installed: bool,
    pub install_dir: String,
    pub files: Vec<SimHubConfigFile>,
    pub compliant: bool,
    pub shaker_device_id: Option<String>,
    pub shaker_device_name: Option<String>,
    pub shaker_config: SimHubShakerConfig,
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

    let (shaker_device_id, shaker_device_name, shaker_config) = detect_simhub_shaker_settings();
    let compliant = files.iter().all(|f| f.compliant);
    SimHubComplianceSnapshot {
        installed: true,
        install_dir: SIMHUB_COMMON_DIR.into(),
        files,
        compliant,
        shaker_device_id,
        shaker_device_name,
        shaker_config,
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
}

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn default_true_sonar() -> bool {
    true
}

fn default_headset_match_sonar() -> String {
    "Arctis Nova".into()
}

fn default_speaker_match_sonar() -> String {
    "Sound Blaster".into()
}

/// Canonical 4 Sonar playback channels in UI display order:
/// `(route_id, volume_api_key, display_label)`
pub const SONAR_PLAYBACK_CHANNELS: &[(&str, &str, &str)] = &[
    ("game", "game", "Gaming"),
    ("chat", "chatRender", "Chat"),
    ("media", "media", "Media"),
    ("aux", "aux", "Aux"),
];

pub fn sonar_channel_meta(id: &str) -> (&'static str, &'static str, &'static str) {
    match id.to_lowercase().as_str() {
        "game" | "gaming" => ("game", "game", "Gaming"),
        "chat" | "chatrender" => ("chat", "chatRender", "Chat"),
        "media" => ("media", "media", "Media"),
        "aux" => ("aux", "aux", "Aux"),
        _ => ("game", "game", "Gaming"),
    }
}

/// Per-channel compliance policy for SteelSeries Sonar (`Gaming`, `Chat`, `Media`, `Aux`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SonarChannelPolicy {
    pub channel: String, // "game" | "chat" | "media" | "aux"
    #[serde(default = "default_true_sonar")]
    pub check_device: bool,
    #[serde(default)]
    pub check_volume: bool,
    #[serde(default)]
    pub target_volume_pct: Option<u8>, // 0..100
    #[serde(default)]
    pub target_muted: bool,
}

impl SonarChannelPolicy {
    pub fn default_for(channel: &str) -> Self {
        let is_media_or_aux = channel.eq_ignore_ascii_case("media") || channel.eq_ignore_ascii_case("aux");
        Self {
            channel: channel.to_lowercase(),
            check_device: true,
            check_volume: is_media_or_aux,
            target_volume_pct: None,
            target_muted: false,
        }
    }
}

/// Automatic SteelSeries Sonar Headset Priority ↔ Locked Fallback Device Switching &
/// 4-Channel (Gaming / Chat / Media / Aux) Device + Volume Compliance.
/// Can fully take over SteelSeries GG's built-in Backup Device Switch.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SonarAutoRouteConfig {
    /// Master switch: Auto-fix Sound Devices & Volumes (takes over SteelSeries GG Backup Switching).
    #[serde(default = "default_true_sonar")]
    pub enabled: bool,
    #[serde(default = "default_headset_match_sonar")]
    pub primary_headset_match: String,
    #[serde(default = "default_speaker_match_sonar")]
    pub fallback_speaker_match: String,
    /// Optional exact locked physical render device ID when wireless headset is ON.
    #[serde(default)]
    pub headset_device_id: Option<String>,
    #[serde(default)]
    pub headset_device_name: Option<String>,
    /// Exact locked physical render device ID when wireless headset is OFF (e.g. SPDIF Sound Blaster X4).
    #[serde(default)]
    pub fallback_device_id: Option<String>,
    #[serde(default)]
    pub fallback_device_name: Option<String>,
    /// True when the user explicitly picked & locked the Headset-OFF fallback output device.
    #[serde(default)]
    pub fallback_locked: bool,
    /// When enabled, continuously enforces device & volume compliance across all checked channels,
    /// taking over from SteelSeries GG's Backup Device Switch whenever GG drifts a channel.
    #[serde(default = "default_true_sonar")]
    pub override_gg_backup_switch: bool,
    /// Set true once initial live Sonar channel volumes have been safely captured as baseline targets.
    #[serde(default)]
    pub volumes_initialized: bool,
    /// Per-channel device & volume check policies (`game`, `chat`, `media`, `aux`).
    #[serde(default = "default_sonar_channels")]
    pub channels: Vec<SonarChannelPolicy>,
}

fn default_sonar_channels() -> Vec<SonarChannelPolicy> {
    SONAR_PLAYBACK_CHANNELS
        .iter()
        .map(|(id, _, _)| SonarChannelPolicy::default_for(id))
        .collect()
}

impl Default for SonarAutoRouteConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            primary_headset_match: default_headset_match_sonar(),
            fallback_speaker_match: default_speaker_match_sonar(),
            headset_device_id: None,
            headset_device_name: None,
            fallback_device_id: None,
            fallback_device_name: None,
            fallback_locked: false,
            override_gg_backup_switch: true,
            volumes_initialized: false,
            channels: default_sonar_channels(),
        }
    }
}

impl SonarAutoRouteConfig {
    pub fn ensure_all_channels(&mut self) {
        for (id, _, _) in SONAR_PLAYBACK_CHANNELS {
            if !self.channels.iter().any(|c| c.channel.eq_ignore_ascii_case(id)) {
                self.channels.push(SonarChannelPolicy::default_for(id));
            }
        }
        // Keep canonical order: game, chat, media, aux
        self.channels.sort_by_key(|c| {
            SONAR_PLAYBACK_CHANNELS
                .iter()
                .position(|(id, _, _)| id.eq_ignore_ascii_case(&c.channel))
                .unwrap_or(99)
        });
    }

    pub fn policy_for(&self, channel_id: &str) -> SonarChannelPolicy {
        self.channels
            .iter()
            .find(|c| c.channel.eq_ignore_ascii_case(channel_id))
            .cloned()
            .unwrap_or_else(|| SonarChannelPolicy::default_for(channel_id))
    }

    pub fn policy_mut(&mut self, channel_id: &str) -> &mut SonarChannelPolicy {
        self.ensure_all_channels();
        let idx = self
            .channels
            .iter()
            .position(|c| c.channel.eq_ignore_ascii_case(channel_id))
            .unwrap_or(0);
        &mut self.channels[idx]
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SonarChannelState {
    pub id: String,      // "game", "chat", "media", "aux"
    pub vol_key: String, // "game", "chatRender", "media", "aux"
    pub label: String,   // "Gaming", "Chat", "Media", "Aux"
    pub device_id: String,
    pub device_name: String,
    pub is_running: bool,
    pub volume_pct: Option<u8>,
    pub muted: Option<bool>,
    // Compliance evaluation fields (updated against SonarAutoRouteConfig + headset state)
    pub check_device: bool,
    pub check_volume: bool,
    pub expected_device_id: Option<String>,
    pub expected_device_name: Option<String>,
    pub target_volume_pct: Option<u8>,
    pub target_muted: bool,
    pub device_compliant: bool,
    pub volume_compliant: bool,
}

impl SonarChannelState {
    pub fn is_compliant(&self) -> bool {
        (!self.check_device || self.device_compliant) && (!self.check_volume || self.volume_compliant)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SonarStatus {
    pub gg_installed: bool,
    pub api_reachable: bool,
    pub sonar_enabled: bool,
    pub sonar_ready: bool,
    pub sonar_running: bool,
    pub sonar_base_url: Option<String>,
    pub mode: String, // "classic" | "streamer"
    pub routing_summary: Vec<(String, String, bool)>, // (channel, device_id, is_running)
    pub active_game_device_id: Option<String>,
    pub active_game_device_name: Option<String>,
    pub master_volume_pct: Option<u8>,
    pub master_muted: Option<bool>,
    pub channels: Vec<SonarChannelState>,
    pub expected_route_summary: String,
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

    pub fn drifted_channel_count(&self) -> usize {
        self.channels.iter().filter(|c| !c.is_compliant()).count()
    }

    pub fn channels_compliant(&self) -> bool {
        self.drifted_channel_count() == 0
    }

    pub fn fully_compliant(&self) -> bool {
        self.healthy() && self.channels_compliant()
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

fn parse_vol_entry(v: &serde_json::Value) -> (Option<u8>, Option<bool>) {
    let pct = v
        .get("volume")
        .and_then(|x| x.as_f64())
        .map(|f| (f.clamp(0.0, 1.0) * 100.0).round() as u8);
    let muted = v.get("muted").and_then(|x| x.as_bool());
    (pct, muted)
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
                // Detect Classic vs Streamer mode
                st.mode = client
                    .get(format!("{base}/mode/"))
                    .send()
                    .ok()
                    .and_then(|r| r.json::<String>().ok())
                    .unwrap_or_else(|| "classic".into());

                // Fetch physical render devices for clean name resolution & UI device picker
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
                            let state = d.get("state").and_then(|v| v.as_str()).unwrap_or("active");
                            if !id.is_empty() && !name.is_empty() {
                                dev_name_map.insert(id.clone(), name.clone());
                                let is_virtual = role != "none"
                                    || name.to_lowercase().contains("steelseries sonar");
                                if flow == "render" && !is_virtual && state.eq_ignore_ascii_case("active") {
                                    st.physical_outputs.push((id, name));
                                }
                            }
                        }
                    }
                }

                // Read per-channel device redirections (Classic first, Streamer fallback)
                let mut route_map = std::collections::HashMap::<String, (String, bool)>::new();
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
                                    if !id.is_empty() {
                                        route_map.insert(id.to_lowercase(), (dev.clone(), running));
                                        st.routing_summary.push((id, dev, running));
                                    }
                                }
                                break;
                            }
                        }
                    }
                }

                // Read live Sonar channel volumes & mute states (`/volumeSettings/classic` or `/streamer`)
                let mut vol_map = std::collections::HashMap::<String, (Option<u8>, Option<bool>)>::new();
                let is_streamer = st.mode.eq_ignore_ascii_case("streamer");
                let vol_ep = if is_streamer {
                    "volumeSettings/streamer"
                } else {
                    "volumeSettings/classic"
                };
                if let Ok(r) = client.get(format!("{base}/{vol_ep}")).send() {
                    if let Ok(vjson) = r.json::<serde_json::Value>() {
                        let master_node = if is_streamer {
                            vjson.pointer("/masters/stream/monitoring")
                        } else {
                            vjson.pointer("/masters/classic")
                        };
                        if let Some(m) = master_node {
                            let (mp, mm) = parse_vol_entry(m);
                            st.master_volume_pct = mp;
                            st.master_muted = mm;
                        }
                        if let Some(devs) = vjson.get("devices").and_then(|v| v.as_object()) {
                            for (k, node) in devs {
                                let entry = if is_streamer {
                                    node.pointer("/stream/monitoring").or_else(|| node.get("classic"))
                                } else {
                                    node.get("classic").or_else(|| node.pointer("/stream/monitoring"))
                                };
                                if let Some(e) = entry {
                                    vol_map.insert(k.to_lowercase(), parse_vol_entry(e));
                                }
                            }
                        }
                    }
                }

                // Assemble structured 4-channel state (`Gaming`, `Chat`, `Media`, `Aux`)
                for &(route_id, vol_key, label) in SONAR_PLAYBACK_CHANNELS {
                    let (dev_id, running) = route_map
                        .get(route_id)
                        .cloned()
                        .unwrap_or_else(|| (String::new(), false));
                    let dev_name = if dev_id.is_empty() {
                        "Unassigned".into()
                    } else {
                        dev_name_map
                            .get(&dev_id)
                            .cloned()
                            .or_else(|| {
                                crate::backend::osd_watcher::resolve_audio_device_friendly_name(&dev_id)
                            })
                            .unwrap_or_else(|| dev_id.clone())
                    };
                    let (vol_pct, muted) = vol_map
                        .get(&vol_key.to_lowercase())
                        .copied()
                        .unwrap_or((None, None));
                    st.channels.push(SonarChannelState {
                        id: route_id.into(),
                        vol_key: vol_key.into(),
                        label: label.into(),
                        device_id: dev_id,
                        device_name: dev_name,
                        is_running: running,
                        volume_pct: vol_pct,
                        muted,
                        check_device: true,
                        check_volume: false,
                        expected_device_id: None,
                        expected_device_name: None,
                        target_volume_pct: None,
                        target_muted: false,
                        device_compliant: true,
                        volume_compliant: true,
                    });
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

/// Resolves the physical output `(device_id, friendly_name)` to use when the wireless headset is ON.
pub fn resolve_target_headset_device(
    cfg: &SonarAutoRouteConfig,
    physical_outputs: &[(String, String)],
) -> Option<(String, String)> {
    if let Some(id) = &cfg.headset_device_id {
        if let Some(found) = physical_outputs.iter().find(|(did, _)| did == id) {
            return Some(found.clone());
        }
    }
    if let Some(name) = &cfg.headset_device_name {
        let nl = name.to_lowercase();
        if let Some(found) = physical_outputs.iter().find(|(_, n)| n.to_lowercase() == nl) {
            return Some(found.clone());
        }
    }
    let frag = cfg.primary_headset_match.trim().to_lowercase();
    if !frag.is_empty() {
        if let Some(found) = physical_outputs.iter().find(|(_, n)| n.to_lowercase().contains(&frag)) {
            return Some(found.clone());
        }
    }
    None
}

/// Resolves the physical output `(device_id, friendly_name)` to use when the wireless headset is OFF.
/// Strictly honors the user's locked fallback device (including SPDIF Sound Blaster X4!).
pub fn resolve_target_fallback_device(
    cfg: &SonarAutoRouteConfig,
    physical_outputs: &[(String, String)],
) -> Option<(String, String)> {
    // 1. Exact locked device ID
    if let Some(id) = &cfg.fallback_device_id {
        if let Some(found) = physical_outputs.iter().find(|(did, _)| did == id) {
            return Some(found.clone());
        }
    }
    // 2. Exact locked device friendly name (survives Windows GUID re-enumeration)
    if let Some(name) = &cfg.fallback_device_name {
        let nl = name.to_lowercase();
        if let Some(found) = physical_outputs
            .iter()
            .find(|(_, n)| n.to_lowercase() == nl || n.to_lowercase().contains(&nl))
        {
            return Some(found.clone());
        }
    }
    // 3. Configured fallback match substring (allows SPDIF!)
    let fb_frag = cfg.fallback_speaker_match.trim().to_lowercase();
    let head_l = cfg.primary_headset_match.trim().to_lowercase();
    if !fb_frag.is_empty() {
        // Prefer SPDIF variant if user typed "spdif" or if multiple Sound Blaster outputs exist and SPDIF is present
        if let Some(found) = physical_outputs.iter().find(|(_, n)| {
            let nl = n.to_lowercase();
            nl.contains(&fb_frag) && nl.contains("spdif") && (head_l.is_empty() || !nl.contains(&head_l))
        }) {
            return Some(found.clone());
        }
        if let Some(found) = physical_outputs.iter().find(|(_, n)| {
            let nl = n.to_lowercase();
            nl.contains(&fb_frag) && (head_l.is_empty() || !nl.contains(&head_l))
        }) {
            return Some(found.clone());
        }
    }
    // 4. Auto-pick any non-headset, non-Oculus, non-SimHub-USB2.0 output (SPDIF allowed!)
    physical_outputs
        .iter()
        .find(|(_, n)| {
            let nl = n.to_lowercase();
            (head_l.is_empty() || !nl.contains(&head_l))
                && !nl.contains("oculus")
                && !nl.contains("usb2.0")
        })
        .cloned()
}

/// Evaluates device & volume compliance across all 4 Sonar channels (`Gaming`, `Chat`, `Media`, `Aux`)
/// against `cfg` and live wireless headset online status.
pub fn evaluate_sonar_compliance(
    status: &mut SonarStatus,
    cfg: &SonarAutoRouteConfig,
    headset_detected: bool,
    headset_online: bool,
) {
    let target_dev = if headset_detected {
        if headset_online {
            resolve_target_headset_device(cfg, &status.physical_outputs)
        } else {
            resolve_target_fallback_device(cfg, &status.physical_outputs)
        }
    } else if cfg.fallback_locked {
        resolve_target_fallback_device(cfg, &status.physical_outputs)
    } else {
        None
    };

    status.expected_route_summary = match (&target_dev, headset_detected, headset_online) {
        (Some((_, name)), true, true) => format!("Headset ON → {name}"),
        (Some((_, name)), true, false) => {
            if cfg.fallback_locked {
                format!("Headset OFF → 🔒 {name}")
            } else {
                format!("Headset OFF → {name}")
            }
        }
        (Some((_, name)), false, _) => format!("Locked Fallback → 🔒 {name}"),
        (None, true, true) => format!("Headset ON (no match for '{}')", cfg.primary_headset_match),
        (None, true, false) => "Headset OFF (pick fallback device below)".into(),
        (None, false, _) => "No wireless headset detected — lock fallback to enforce".into(),
    };

    for ch in &mut status.channels {
        let pol = cfg.policy_for(&ch.id);
        ch.check_device = pol.check_device;
        ch.check_volume = pol.check_volume;
        ch.target_volume_pct = pol.target_volume_pct;
        ch.target_muted = pol.target_muted;

        if let Some((exp_id, exp_name)) = &target_dev {
            ch.expected_device_id = Some(exp_id.clone());
            ch.expected_device_name = Some(exp_name.clone());
            ch.device_compliant = if ch.check_device {
                ch.device_id.eq_ignore_ascii_case(exp_id)
                    || ch.device_name.eq_ignore_ascii_case(exp_name)
            } else {
                true
            };
        } else {
            ch.expected_device_id = None;
            ch.expected_device_name = None;
            ch.device_compliant = true;
        }

        if ch.check_volume {
            if let Some(target_pct) = pol.target_volume_pct {
                let vol_ok = ch
                    .volume_pct
                    .map(|cur| cur.abs_diff(target_pct) <= 2)
                    .unwrap_or(true);
                let mute_ok = ch.muted.map(|m| m == pol.target_muted).unwrap_or(true);
                ch.volume_compliant = vol_ok && mute_ok;
            } else {
                ch.volume_compliant = true;
            }
        } else {
            ch.volume_compliant = true;
        }
    }
}

fn put_channel_device(
    client: &reqwest::blocking::Client,
    base: &str,
    channel_id: &str,
    dev_id: &str,
) -> bool {
    let encoded_id = url_encode(dev_id);
    let classic_url = format!("{base}/classicRedirections/{channel_id}/deviceId/{encoded_id}");
    if client.put(&classic_url).send().map(|r| r.status().is_success()).unwrap_or(false) {
        return true;
    }
    let stream_url = format!("{base}/streamRedirections/{channel_id}/deviceId/{encoded_id}");
    client.put(&stream_url).send().map(|r| r.status().is_success()).unwrap_or(false)
}

fn put_channel_volume_and_mute(
    client: &reqwest::blocking::Client,
    base: &str,
    is_streamer: bool,
    vol_key: &str,
    volume_pct: u8,
    muted: bool,
) -> bool {
    let val = (volume_pct.min(100) as f32) / 100.0;
    let val_str = format!("{val:.2}");
    let mute_str = if muted { "true" } else { "false" };
    let (vol_url, mute_url) = if is_streamer {
        (
            format!("{base}/volumeSettings/streamer/monitoring/{vol_key}/Volume/{val_str}"),
            format!("{base}/volumeSettings/streamer/monitoring/{vol_key}/Mute/{mute_str}"),
        )
    } else {
        (
            format!("{base}/volumeSettings/classic/{vol_key}/Volume/{val_str}"),
            format!("{base}/volumeSettings/classic/{vol_key}/Mute/{mute_str}"),
        )
    };
    let ok1 = client.put(&vol_url).send().map(|r| r.status().is_success()).unwrap_or(false);
    let ok2 = client.put(&mute_url).send().map(|r| r.status().is_success()).unwrap_or(false);
    ok1 || ok2
}

/// Immediately sets a single Sonar channel's volume (0..100%) and mute state.
pub fn set_sonar_channel_volume(channel_id: &str, volume_pct: u8, muted: bool) -> Result<String, String> {
    let st = check_sonar_status();
    let Some(base) = st.sonar_base_url else {
        return Err(st.error.unwrap_or_else(|| "Sonar web server unavailable".into()));
    };
    let client = sonar_http().ok_or("HTTP client init failed")?;
    let (_, vol_key, label) = sonar_channel_meta(channel_id);
    let is_streamer = st.mode.eq_ignore_ascii_case("streamer");
    if put_channel_volume_and_mute(&client, &base, is_streamer, vol_key, volume_pct, muted) {
        let mute_tag = if muted { " (Muted)" } else { "" };
        Ok(format!("Sonar {label} → {volume_pct}%{mute_tag}"))
    } else {
        Err(format!("Sonar rejected volume update for {label}"))
    }
}

/// Immediately routes a single Sonar channel (`game`, `chat`, `media`, `aux`) to `device_id_or_fragment`.
pub fn set_sonar_channel_device(channel_id: &str, device_id_or_fragment: &str) -> Result<String, String> {
    let st = check_sonar_status();
    let Some(base) = st.sonar_base_url else {
        return Err(st.error.unwrap_or_else(|| "Sonar web server unavailable".into()));
    };
    let client = sonar_http().ok_or("HTTP client init failed")?;
    let (route_id, _, label) = sonar_channel_meta(channel_id);
    let frag_l = device_id_or_fragment.to_lowercase();
    let target = st
        .physical_outputs
        .iter()
        .find(|(id, name)| id.eq_ignore_ascii_case(device_id_or_fragment) || name.to_lowercase().contains(&frag_l))
        .ok_or_else(|| format!("No active render device matching '{device_id_or_fragment}'"))?;

    if put_channel_device(&client, &base, route_id, &target.0) {
        Ok(format!("Sonar {label} → {}", target.1))
    } else {
        Err(format!("Sonar rejected routing {label} → {}", target.1))
    }
}

/// Checks and corrects EVERY drifted Sonar channel (`Gaming`, `Chat`, `Media`, `Aux`) for both
/// active output device (Headset ON → Headset; Headset OFF → Locked Fallback e.g. SPDIF Sound Blaster X4)
/// and target volume / mute compliance.
pub fn apply_sonar_compliance(
    cfg: &SonarAutoRouteConfig,
    headset_detected: bool,
    headset_online: bool,
) -> Result<(SonarStatus, Vec<String>), String> {
    let mut st = check_sonar_status();
    let Some(base) = st.sonar_base_url.clone() else {
        return Err(st.error.unwrap_or_else(|| "Sonar web server unavailable".into()));
    };
    evaluate_sonar_compliance(&mut st, cfg, headset_detected, headset_online);

    let client = sonar_http().ok_or("HTTP client init failed")?;
    let is_streamer = st.mode.eq_ignore_ascii_case("streamer");
    let mut actions = Vec::new();

    for ch in &st.channels {
        if ch.check_device && !ch.device_compliant {
            if let (Some(exp_id), Some(exp_name)) = (&ch.expected_device_id, &ch.expected_device_name) {
                if put_channel_device(&client, &base, &ch.id, exp_id) {
                    actions.push(format!("{} → {}", ch.label, exp_name));
                }
            }
        }
        if ch.check_volume && !ch.volume_compliant {
            if let Some(target_pct) = ch.target_volume_pct {
                if put_channel_volume_and_mute(&client, &base, is_streamer, &ch.vol_key, target_pct, ch.target_muted) {
                    let m = if ch.target_muted { " Muted" } else { "" };
                    actions.push(format!("{} Vol → {target_pct}%{m}", ch.label));
                }
            }
        }
    }

    let mut fresh = check_sonar_status();
    evaluate_sonar_compliance(&mut fresh, cfg, headset_detected, headset_online);
    Ok((fresh, actions))
}

pub fn reroute_sonar_to_headset(headset_fragment: &str) -> Result<String, String> {
    reroute_sonar_to_device(headset_fragment)
}

/// Routes all 4 Sonar playback channels (`game`, `chat`, `media`, `aux`) to the physical
/// render device matching `device_id_or_fragment` (exact ID OR friendly name substring).
pub fn reroute_sonar_to_device(device_id_or_fragment: &str) -> Result<String, String> {
    let st = check_sonar_status();
    let Some(base) = st.sonar_base_url else {
        return Err(st.error.unwrap_or_else(|| "Sonar web server unavailable".into()));
    };
    let client = sonar_http().ok_or("HTTP client init failed")?;

    let frag_lower = device_id_or_fragment.to_lowercase();
    let target = st
        .physical_outputs
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(device_id_or_fragment))
        .or_else(|| st.physical_outputs.iter().find(|(_, n)| n.to_lowercase() == frag_lower))
        .or_else(|| st.physical_outputs.iter().find(|(_, n)| n.to_lowercase().contains(&frag_lower)));

    let Some((dev_id, dev_name)) = target else {
        return Err(format!("No active render device matching '{device_id_or_fragment}'"));
    };

    let mut routed = 0;
    for &(ch, _, _) in SONAR_PLAYBACK_CHANNELS {
        if put_channel_device(&client, &base, ch, dev_id) {
            routed += 1;
        }
    }
    if routed == 0 {
        return Err(format!("Sonar rejected routing to {dev_name}"));
    }
    Ok(format!("Sonar ({routed}/4 ch) → {dev_name}"))
}

/// Routes Sonar to the preferred / locked fallback output device (honoring exact locked device ID/name,
/// including SPDIF Sound Blaster X4, with zero SPDIF exclusion!).
pub fn reroute_sonar_to_fallback_cfg(cfg: &SonarAutoRouteConfig) -> Result<String, String> {
    let st = check_sonar_status();
    if let Some((dev_id, _)) = resolve_target_fallback_device(cfg, &st.physical_outputs) {
        return reroute_sonar_to_device(&dev_id);
    }
    Err("No fallback speaker / SPDIF device found in Sonar".into())
}

/// Legacy wrapper kept for backward compatibility.
pub fn reroute_sonar_to_fallback(
    primary_headset_fragment: &str,
    fallback_fragment: &str,
) -> Result<String, String> {
    let cfg = SonarAutoRouteConfig {
        primary_headset_match: primary_headset_fragment.into(),
        fallback_speaker_match: fallback_fragment.into(),
        ..Default::default()
    };
    reroute_sonar_to_fallback_cfg(&cfg)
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
    play_wasapi_signal_gains_ex(
        device_id,
        None,
        per_channel_gains,
        freq_hz,
        duration_ms,
        kerb_rhythm,
        fallback_gain,
    )
}

/// Like `play_wasapi_signal_gains`, but also accepts an optional friendly device name fallback
/// (survives USB endpoint GUID re-enumeration!) and synchronously verifies WASAPI initialization
/// before returning `Ok(())` so playback errors are never silently swallowed.
pub fn play_wasapi_signal_gains_ex(
    device_id: String,
    device_name_hint: Option<String>,
    per_channel_gains: Option<Vec<f32>>,
    freq_hz: f32,
    duration_ms: u32,
    kerb_rhythm: bool,
    fallback_gain: f32,
) -> Result<(), String> {
    if device_id.is_empty() && device_name_hint.as_deref().unwrap_or("").is_empty() {
        return Err("Target audio device ID is empty".into());
    }
    let gain = fallback_gain.clamp(0.0, 0.85);

    #[cfg(windows)]
    {
        let (init_tx, init_rx) = std::sync::mpsc::sync_channel::<Result<(), String>>(1);

        std::thread::spawn(move || {
            use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
            use windows::Win32::Media::Audio::{
                AUDCLNT_SHAREMODE_SHARED, DEVICE_STATE_ACTIVE, IAudioClient, IAudioRenderClient,
                IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eRender,
            };
            use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
            use windows::Win32::System::Com::{
                CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
                CoUninitialize, STGM_READ,
            };
            use windows::core::PCWSTR;

            // KSDATAFORMAT_SUBTYPE_IEEE_FLOAT = {00000003-0000-0010-8000-00aa00389b71}
            const IEEE_FLOAT_GUID_BYTES: [u8; 16] = [
                0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00,
                0x38, 0x9b, 0x71,
            ];

            unsafe {
                let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let mut sent_init = false;
                let res: Result<(), String> = (|| {
                    let enumerator: IMMDeviceEnumerator =
                        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                            .map_err(|e| format!("WASAPI enumerator failed: {e}"))?;

                    // 1. Try exact device_id only if the endpoint exists AND is ACTIVE
                    let mut target_dev: Option<IMMDevice> = None;
                    if !device_id.is_empty() {
                        let id_w: Vec<u16> = device_id.encode_utf16().chain(Some(0)).collect();
                        if let Ok(dev) = enumerator.GetDevice(PCWSTR(id_w.as_ptr())) {
                            if dev.GetState().ok() == Some(DEVICE_STATE_ACTIVE) {
                                target_dev = Some(dev);
                            }
                        }
                    }

                    // 2. Fallback: match active render endpoint by friendly name hint (handles USB GUID changes)
                    if target_dev.is_none() {
                        if let Some(hint) = device_name_hint.as_deref().filter(|s| !s.trim().is_empty()) {
                            let hint_lc = hint.to_lowercase();
                            if let Ok(coll) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
                                let cnt = coll.GetCount().unwrap_or(0);
                                for i in 0..cnt {
                                    if let Ok(dev) = coll.Item(i) {
                                        if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
                                            if let Ok(pv) = store.GetValue(&PKEY_Device_FriendlyName) {
                                                if let Ok(pw) = PropVariantToStringAlloc(&pv) {
                                                    let nm = pw.to_string().unwrap_or_default();
                                                    CoTaskMemFree(Some(pw.0 as *const _));
                                                    let nm_lc = nm.to_lowercase();
                                                    if nm_lc == hint_lc
                                                        || nm_lc.contains(&hint_lc)
                                                        || hint_lc.contains(&nm_lc)
                                                    {
                                                        target_dev = Some(dev);
                                                        break;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let device = target_dev.ok_or_else(|| {
                        format!(
                            "Active WASAPI endpoint not found ({})",
                            device_name_hint.as_deref().unwrap_or(&device_id)
                        )
                    })?;

                    let client: IAudioClient = device
                        .Activate(CLSCTX_ALL, None)
                        .map_err(|e| format!("WASAPI Activate failed: {e}"))?;
                    let mix_ptr = client
                        .GetMixFormat()
                        .map_err(|e| format!("WASAPI GetMixFormat failed: {e}"))?;
                    let mix = *mix_ptr;
                    let sample_rate = mix.nSamplesPerSec.max(44_100);
                    let channels = (mix.nChannels as usize).max(1);
                    let bits = mix.wBitsPerSample;

                    // Determine IEEE float vs integer PCM cleanly
                    let is_float = if mix.wFormatTag == 3 {
                        true
                    } else if mix.wFormatTag == 0xFFFE && mix.cbSize >= 22 {
                        let sub_ptr = (mix_ptr as *const u8).add(24);
                        let sub_slice = std::slice::from_raw_parts(sub_ptr, 16);
                        sub_slice == IEEE_FLOAT_GUID_BYTES
                    } else {
                        false
                    };

                    // 100ms shared-mode buffer (in 100-ns units)
                    let hns_buf_dur: i64 = 1_000_000;
                    client
                        .Initialize(
                            AUDCLNT_SHAREMODE_SHARED,
                            0,
                            hns_buf_dur,
                            0,
                            mix_ptr,
                            None,
                        )
                        .map_err(|e| format!("WASAPI Initialize failed: {e}"))?;
                    let buf_frames = client
                        .GetBufferSize()
                        .map_err(|e| format!("WASAPI GetBufferSize failed: {e}"))?;
                    let render: IAudioRenderClient = client
                        .GetService()
                        .map_err(|e| format!("WASAPI GetService failed: {e}"))?;
                    CoTaskMemFree(Some(mix_ptr as *const _));

                    let total_frames = ((sample_rate as u64 * duration_ms as u64) / 1000) as usize;
                    let mut written: usize = 0;

                    let write_chunk = |data_ptr: *mut u8, start_frame: usize, chunk: usize| {
                        for f in 0..chunk {
                            let frame_idx = start_frame + f;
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
                                    * ((total_frames.saturating_sub(frame_idx)) as f32
                                        / (sample_rate as f32 * 0.02))
                                        .min(1.0)
                            };

                            let wave = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * env;

                            for ch in 0..channels {
                                let ch_gain = match &per_channel_gains {
                                    Some(v) => v.get(ch).copied().unwrap_or(0.0).clamp(0.0, 0.85),
                                    None => gain,
                                };
                                let val = (wave * ch_gain).clamp(-1.0, 1.0);
                                let sample_idx = f * channels + ch;
                                if bits == 32 && is_float {
                                    let out = (data_ptr as *mut f32).add(sample_idx);
                                    *out = val;
                                } else if bits == 32 {
                                    let out = (data_ptr as *mut i32).add(sample_idx);
                                    *out = (val * i32::MAX as f32) as i32;
                                } else if bits == 24 {
                                    let iv = (val * 8_388_607.0) as i32;
                                    let out = data_ptr.add(sample_idx * 3);
                                    *out = (iv & 0xFF) as u8;
                                    *out.add(1) = ((iv >> 8) & 0xFF) as u8;
                                    *out.add(2) = ((iv >> 16) & 0xFF) as u8;
                                } else if bits == 16 {
                                    let out = (data_ptr as *mut i16).add(sample_idx);
                                    *out = (val * i16::MAX as f32) as i16;
                                }
                            }
                        }
                    };

                    // Pre-fill initial buffer BEFORE client.Start() per WASAPI best practice
                    let initial_chunk = (buf_frames as usize).min(total_frames);
                    if initial_chunk > 0 {
                        let data_ptr = render
                            .GetBuffer(initial_chunk as u32)
                            .map_err(|e| format!("WASAPI prefill GetBuffer failed: {e}"))?;
                        write_chunk(data_ptr, 0, initial_chunk);
                        render
                            .ReleaseBuffer(initial_chunk as u32, 0)
                            .map_err(|e| format!("WASAPI prefill ReleaseBuffer failed: {e}"))?;
                        written = initial_chunk;
                    }

                    client
                        .Start()
                        .map_err(|e| format!("WASAPI Start failed: {e}"))?;

                    // Signal caller immediately that live WASAPI playback has started!
                    let _ = init_tx.send(Ok(()));
                    sent_init = true;

                    while written < total_frames {
                        let padding = client.GetCurrentPadding().unwrap_or(0);
                        let avail = (buf_frames.saturating_sub(padding)) as usize;
                        if avail == 0 {
                            std::thread::sleep(Duration::from_millis(8));
                            continue;
                        }
                        let chunk = avail.min(total_frames - written);
                        if let Ok(data_ptr) = render.GetBuffer(chunk as u32) {
                            write_chunk(data_ptr, written, chunk);
                            let _ = render.ReleaseBuffer(chunk as u32, 0);
                            written += chunk;
                        } else {
                            break;
                        }
                    }

                    // Drain remaining buffered audio frames cleanly
                    let drain_deadline = std::time::Instant::now() + Duration::from_millis(300);
                    while std::time::Instant::now() < drain_deadline {
                        if client.GetCurrentPadding().unwrap_or(0) == 0 {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    let _ = client.Stop();
                    Ok(())
                })();

                if !sent_init {
                    let _ = init_tx.send(res);
                }
                if com_ok {
                    CoUninitialize();
                }
            }
        });

        // Wait up to 800ms for WASAPI stream initialization confirmation
        match init_rx.recv_timeout(Duration::from_millis(800)) {
            Ok(r) => r,
            Err(_) => Ok(()),
        }
    }

    #[cfg(not(windows))]
    {
        Ok(())
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_outputs() -> Vec<(String, String)> {
        vec![
            ("{id-oculus}".into(), "Hörlurar (Oculus Virtual Audio Device)".into()),
            ("{id-spk}".into(), "Högtalare (Sound Blaster X4)".into()),
            ("{id-spdif}".into(), "SPDIF-gränssnitt (Sound Blaster X4)".into()),
            ("{id-nova}".into(), "Hörlurar (Arctis Nova Pro Wireless)".into()),
            ("{id-shaker}".into(), "Högtalare (USB2.0 Device)".into()),
        ]
    }

    fn sample_status(aux_dev: &str, aux_vol: u8, media_dev: &str, media_vol: u8) -> SonarStatus {
        let outputs = sample_outputs();
        let name_of = |id: &str| {
            outputs
                .iter()
                .find(|(d, _)| d == id)
                .map(|(_, n)| n.clone())
                .unwrap_or_default()
        };
        SonarStatus {
            gg_installed: true,
            api_reachable: true,
            sonar_enabled: true,
            sonar_ready: true,
            sonar_running: true,
            sonar_base_url: Some("http://127.0.0.1:56058".into()),
            mode: "classic".into(),
            physical_outputs: outputs.clone(),
            channels: vec![
                SonarChannelState {
                    id: "game".into(),
                    vol_key: "game".into(),
                    label: "Gaming".into(),
                    device_id: "{id-nova}".into(),
                    device_name: name_of("{id-nova}"),
                    is_running: true,
                    volume_pct: Some(76),
                    muted: Some(false),
                    ..Default::default()
                },
                SonarChannelState {
                    id: "chat".into(),
                    vol_key: "chatRender".into(),
                    label: "Chat".into(),
                    device_id: "{id-nova}".into(),
                    device_name: name_of("{id-nova}"),
                    is_running: true,
                    volume_pct: Some(100),
                    muted: Some(false),
                    ..Default::default()
                },
                SonarChannelState {
                    id: "media".into(),
                    vol_key: "media".into(),
                    label: "Media".into(),
                    device_id: media_dev.into(),
                    device_name: name_of(media_dev),
                    is_running: true,
                    volume_pct: Some(media_vol),
                    muted: Some(false),
                    ..Default::default()
                },
                SonarChannelState {
                    id: "aux".into(),
                    vol_key: "aux".into(),
                    label: "Aux".into(),
                    device_id: aux_dev.into(),
                    device_name: name_of(aux_dev),
                    is_running: true,
                    volume_pct: Some(aux_vol),
                    muted: Some(false),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn fallback_lock_honors_spdif_soundblaster_x4() {
        let mut cfg = SonarAutoRouteConfig::default();
        cfg.fallback_device_id = Some("{id-spdif}".into());
        cfg.fallback_device_name = Some("SPDIF-gränssnitt (Sound Blaster X4)".into());
        cfg.fallback_locked = true;

        let resolved = resolve_target_fallback_device(&cfg, &sample_outputs()).unwrap();
        assert_eq!(resolved.0, "{id-spdif}");
        assert!(resolved.1.contains("SPDIF"));
    }

    #[test]
    fn aux_and_media_device_and_volume_drift_detected() {
        let mut cfg = SonarAutoRouteConfig::default();
        cfg.fallback_device_id = Some("{id-spdif}".into());
        cfg.fallback_device_name = Some("SPDIF-gränssnitt (Sound Blaster X4)".into());
        cfg.fallback_locked = true;
        cfg.policy_mut("media").target_volume_pct = Some(10);
        cfg.policy_mut("aux").target_volume_pct = Some(100);

        // Headset ON: media wrongly on Speakers and aux volume drifted to 45%
        let mut st_on = sample_status("{id-nova}", 45, "{id-spk}", 10);
        evaluate_sonar_compliance(&mut st_on, &cfg, true, true);
        assert_eq!(st_on.drifted_channel_count(), 2);
        let media = st_on.channels.iter().find(|c| c.id == "media").unwrap();
        let aux = st_on.channels.iter().find(|c| c.id == "aux").unwrap();
        assert!(!media.device_compliant);
        assert!(media.volume_compliant);
        assert!(aux.device_compliant);
        assert!(!aux.volume_compliant);

        // Headset OFF: all channels still on Headset instead of locked SPDIF
        let mut st_off = sample_status("{id-nova}", 100, "{id-nova}", 10);
        evaluate_sonar_compliance(&mut st_off, &cfg, true, false);
        assert_eq!(st_off.drifted_channel_count(), 4);
        assert!(st_off.expected_route_summary.contains("SPDIF"));
    }
}

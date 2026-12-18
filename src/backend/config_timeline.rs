use crate::backend::paths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrackedConfigTarget {
    pub sim: String,        // "iRacing", "LMU", "R3E", "ACE", "ACR", "AMS2", "SimHub", "Marvin"
    pub file_label: String, // e.g. "app.ini"
    pub full_path: PathBuf,
    pub exists: bool,
    pub current_hash: String,
    pub baseline_hash: Option<String>,
    pub drifted: bool,
    pub drift_diffs: Vec<ConfigKeyDiff>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConfigKeyDiff {
    pub key: String,
    pub old_val: String,
    pub new_val: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub id: u64,
    pub timestamp: String,
    pub sim: String,
    pub file_label: String,
    pub full_path: String,
    pub old_hash: String,
    pub new_hash: String,
    pub snapshot_file: String,
    pub origin: String,
    pub diffs: Vec<ConfigKeyDiff>,
    pub reverted: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct TimelineStore {
    next_id: u64,
    baselines: BTreeMap<String, String>, // full_path -> snapshot_filename
    latest_hashes: BTreeMap<String, String>,
    events: Vec<TimelineEvent>,
}

#[derive(Clone, Debug, Default)]
pub struct ConfigTimelineSnapshot {
    pub targets: Vec<TrackedConfigTarget>,
    pub events: Vec<TimelineEvent>,
}

impl ConfigTimelineSnapshot {
    pub fn drifted_count(&self) -> usize {
        self.targets.iter().filter(|t| t.drifted).count()
    }
}

fn snapshots_dir() -> PathBuf {
    let dir = paths::app_data_dir().join("config-snapshots");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn store_path() -> PathBuf {
    paths::app_data_dir().join("config-timeline.json")
}

fn load_store() -> TimelineStore {
    std::fs::read_to_string(store_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| TimelineStore {
            next_id: 1,
            ..Default::default()
        })
}

fn save_store(store: &TimelineStore) {
    if let Ok(json) = serde_json::to_string_pretty(store) {
        let _ = std::fs::write(store_path(), json);
    }
}

fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    format!("{:x}", h.finalize())
}

/// Discovers real config files across iRacing, LMU, RaceRoom, AC Evo, AC Rally,
/// Automobilista 2, SimHub, and Marvin's AIRA Refactored.
pub fn discover_tracked_files() -> Vec<(String, String, PathBuf)> {
    fn push_doc(out: &mut Vec<(String, String, PathBuf)>, sim: &str, rel: &str) {
        if let Some(p) = paths::find_in_documents(rel) {
            let label = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| rel.into());
            out.push((sim.into(), label, p));
        }
    }

    let mut out = Vec::new();

    // 1. iRacing
    push_doc(&mut out, "iRacing", r"iRacing\app.ini");
    push_doc(&mut out, "iRacing", r"iRacing\core.ini");
    push_doc(&mut out, "iRacing", r"iRacing\rendererDX11Monitor.ini");

    // 2. Le Mans Ultimate
    push_doc(&mut out, "LMU", r"Le Mans Ultimate\UserData\player\Settings.JSON");
    push_doc(&mut out, "LMU", r"Le Mans Ultimate\UserData\Config_DX11.ini");
    for steam_lmu in [
        r"C:\Program Files (x86)\Steam\steamapps\common\Le Mans Ultimate\UserData\player\Settings.JSON",
        r"C:\Program Files (x86)\Steam\steamapps\common\Le Mans Ultimate\UserData\Config_DX11.ini",
        r"D:\SteamLibrary\steamapps\common\Le Mans Ultimate\UserData\player\Settings.JSON",
        r"D:\SteamLibrary\steamapps\common\Le Mans Ultimate\UserData\Config_DX11.ini",
    ] {
        let p = PathBuf::from(steam_lmu);
        if p.exists() && !out.iter().any(|(_, _, ep)| ep == &p) {
            let label = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            out.push(("LMU".into(), label, p));
        }
    }

    // 3. RaceRoom (R3E)
    push_doc(&mut out, "R3E", r"My Games\SimBin\RaceRoom Racing Experience\UserData\graphics_options.xml");
    push_doc(&mut out, "R3E", r"My Games\SimBin\RaceRoom Racing Experience\UserData\audio_options.xml");
    push_doc(&mut out, "R3E", r"My Games\SimBin\RaceRoom Racing Experience\UserData\hud_options.xml");

    // 4. Assetto Corsa Evo (ACE)
    push_doc(&mut out, "ACE", r"ACE\video.videosettings");
    push_doc(&mut out, "ACE", r"ACE\audio.audiosettings");
    push_doc(&mut out, "ACE", r"ACE\input_settings.inputsettings");
    push_doc(&mut out, "ACE", r"ACE\camerasettings.camerasettings");

    // 5. Assetto Corsa Rally (ACR)
    push_doc(&mut out, "ACR", r"Assetto Corsa Rally\video.videosettings");
    push_doc(&mut out, "ACR", r"Assetto Corsa Rally\input_settings.inputsettings");
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        for rel in [
            r"Assetto Corsa Rally\Saved\Config\Windows\GameUserSettings.ini",
            r"ACR\Saved\Config\Windows\GameUserSettings.ini",
        ] {
            let p = local.join(rel);
            if p.exists() {
                out.push(("ACR".into(), "GameUserSettings.ini".into(), p));
            }
        }
    }

    // 6. Automobilista 2 (AMS2)
    push_doc(&mut out, "AMS2", r"Automobilista 2\ffb_custom_settings.txt");
    push_doc(&mut out, "AMS2", r"Automobilista 2\graphicsconfigdx11.xml");
    push_doc(&mut out, "AMS2", r"Automobilista 2\triplescreensettings.xml");

    // 7. Marvin's AIRA Refactored
    push_doc(&mut out, "Marvin", r"MarvinsAIRA Refactored\Settings.xml");

    // 8. SimHub
    for sh in [
        r"C:\Program Files (x86)\SimHub\PluginsData\Common\ShakeITBassShakersSettingsV2.json",
        r"C:\Program Files (x86)\SimHub\PluginsData\Common\DashStudioSettings.json",
        r"C:\Program Files (x86)\SimHub\PluginsData\Common\ControlMapperPlugin.GeneralSettingsV2.json",
    ] {
        let p = PathBuf::from(sh);
        if p.exists() {
            let label = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            out.push(("SimHub".into(), label, p));
        }
    }

    out
}

/// Scans all discovered config files, records baseline snapshots on first sight,
/// detects changes & builds field-level diffs whenever a file hash changes.
pub fn scan_and_update_timeline() -> ConfigTimelineSnapshot {
    let mut store = load_store();
    let discovered = discover_tracked_files();
    let mut targets = Vec::new();
    let mut store_dirty = false;

    for (sim, label, path) in discovered {
        let key = path.to_string_lossy().to_string();
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let hash = sha256_bytes(&bytes);
        let short_hash = &hash[..12.min(hash.len())];
        let snap_name = format!("{}_{}_{}.snap", sim.to_lowercase(), sanitize(&label), short_hash);
        let snap_path = snapshots_dir().join(&snap_name);

        if !snap_path.exists() {
            let _ = std::fs::write(&snap_path, &bytes);
        }

        // First time seeing this file -> pin as baseline and log initial baseline event
        if !store.baselines.contains_key(&key) {
            store.baselines.insert(key.clone(), snap_name.clone());
            store.latest_hashes.insert(key.clone(), hash.clone());
            let id = store.next_id;
            store.next_id += 1;
            store.events.insert(
                0,
                TimelineEvent {
                    id,
                    timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                    sim: sim.clone(),
                    file_label: label.clone(),
                    full_path: key.clone(),
                    old_hash: short_hash.to_string(),
                    new_hash: short_hash.to_string(),
                    snapshot_file: snap_name.clone(),
                    origin: "Baseline ★".into(),
                    diffs: Vec::new(),
                    reverted: false,
                },
            );
            store_dirty = true;
        } else if store.latest_hashes.get(&key).map(|h| h != &hash).unwrap_or(true) {
            let old_snap_name = store.baselines.get(&key).cloned().unwrap_or_default();
            let old_text = std::fs::read_to_string(snapshots_dir().join(&old_snap_name)).unwrap_or_default();
            let new_text = String::from_utf8_lossy(&bytes).to_string();
            let diffs = compute_semantic_diff(&old_text, &new_text, 16);

            let old_hash = store
                .latest_hashes
                .get(&key)
                .map(|h| h[..12.min(h.len())].to_string())
                .unwrap_or_default();
            store.latest_hashes.insert(key.clone(), hash.clone());

            let id = store.next_id;
            store.next_id += 1;
            store.events.insert(
                0,
                TimelineEvent {
                    id,
                    timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                    sim: sim.clone(),
                    file_label: label.clone(),
                    full_path: key.clone(),
                    old_hash,
                    new_hash: short_hash.to_string(),
                    snapshot_file: snap_name.clone(),
                    origin: "Config Changed".into(),
                    diffs,
                    reverted: false,
                },
            );
            store.events.truncate(200);
            store_dirty = true;
        }

        // Compare live content against pinned baseline
        let baseline_snap = store.baselines.get(&key).cloned();
        let (drifted, drift_diffs) = if let Some(b_name) = &baseline_snap {
            let b_path = snapshots_dir().join(b_name);
            if let Ok(b_bytes) = std::fs::read(&b_path) {
                let b_hash = sha256_bytes(&b_bytes);
                if b_hash != hash {
                    let old_t = String::from_utf8_lossy(&b_bytes).to_string();
                    let new_t = String::from_utf8_lossy(&bytes).to_string();
                    (true, compute_semantic_diff(&old_t, &new_t, 12))
                } else {
                    (false, Vec::new())
                }
            } else {
                (false, Vec::new())
            }
        } else {
            (false, Vec::new())
        };

        targets.push(TrackedConfigTarget {
            sim,
            file_label: label,
            full_path: path,
            exists: true,
            current_hash: short_hash.to_string(),
            baseline_hash: baseline_snap,
            drifted,
            drift_diffs,
        });
    }

    if store_dirty {
        save_store(&store);
    }

    ConfigTimelineSnapshot {
        targets,
        events: store.events,
    }
}

/// Reverts a tracked file back to its pinned baseline snapshot.
pub fn revert_to_baseline(full_path: &str) -> Result<String, String> {
    let mut store = load_store();
    let b_name = store
        .baselines
        .get(full_path)
        .cloned()
        .ok_or_else(|| "No baseline snapshot found for file".to_string())?;
    let snap_bytes = std::fs::read(snapshots_dir().join(&b_name)).map_err(|e| e.to_string())?;
    std::fs::write(full_path, &snap_bytes).map_err(|e| e.to_string())?;

    let hash = sha256_bytes(&snap_bytes);
    let short_hash = hash[..12.min(hash.len())].to_string();
    store.latest_hashes.insert(full_path.to_string(), hash);
    for ev in &mut store.events {
        if ev.full_path == full_path {
            ev.reverted = true;
        }
    }
    let id = store.next_id;
    store.next_id += 1;
    let file_label = Path::new(full_path)
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| full_path.into());
    store.events.insert(
        0,
        TimelineEvent {
            id,
            timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            sim: infer_sim_from_path(full_path),
            file_label: file_label.clone(),
            full_path: full_path.to_string(),
            old_hash: short_hash.clone(),
            new_hash: short_hash,
            snapshot_file: b_name,
            origin: "Rigmaster Revert ↺".into(),
            diffs: Vec::new(),
            reverted: false,
        },
    );
    save_store(&store);
    Ok(format!("Reverted {file_label} to baseline"))
}

/// Restores a specific historical snapshot from a TimelineEvent.
pub fn restore_event_snapshot(event_id: u64) -> Result<String, String> {
    let store = load_store();
    let ev = store
        .events
        .iter()
        .find(|e| e.id == event_id)
        .cloned()
        .ok_or_else(|| "Timeline event not found".to_string())?;
    let snap_bytes = std::fs::read(snapshots_dir().join(&ev.snapshot_file)).map_err(|e| e.to_string())?;
    std::fs::write(&ev.full_path, &snap_bytes).map_err(|e| e.to_string())?;
    let _ = scan_and_update_timeline();
    Ok(format!("Restored {} from {}", ev.file_label, ev.timestamp))
}

/// Updates the pinned baseline for a file to its current on-disk state.
pub fn pin_current_as_baseline(full_path: &str) -> Result<String, String> {
    let mut store = load_store();
    let bytes = std::fs::read(full_path).map_err(|e| e.to_string())?;
    let hash = sha256_bytes(&bytes);
    let short_hash = &hash[..12.min(hash.len())];
    let label = Path::new(full_path)
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| "config".into());
    let sim = infer_sim_from_path(full_path);
    let snap_name = format!("{}_{}_{}.snap", sim.to_lowercase(), sanitize(&label), short_hash);
    std::fs::write(snapshots_dir().join(&snap_name), &bytes).map_err(|e| e.to_string())?;
    store.baselines.insert(full_path.to_string(), snap_name);
    store.latest_hashes.insert(full_path.to_string(), hash);
    save_store(&store);
    Ok(format!("Pinned current {label} as new baseline ★"))
}

fn infer_sim_from_path(p: &str) -> String {
    let l = p.to_lowercase();
    if l.contains("iracing") { "iRacing".into() }
    else if l.contains("le mans ultimate") { "LMU".into() }
    else if l.contains("raceroom") || l.contains("simbin") { "R3E".into() }
    else if l.contains("\\ace\\") { "ACE".into() }
    else if l.contains("rally") { "ACR".into() }
    else if l.contains("automobilista") { "AMS2".into() }
    else if l.contains("marvin") { "Marvin".into() }
    else if l.contains("simhub") { "SimHub".into() }
    else { "Config".into() }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// Lightweight key/value semantic diff for INI, JSON, XML, and text config files.
pub fn compute_semantic_diff(old_text: &str, new_text: &str, max_items: usize) -> Vec<ConfigKeyDiff> {
    let old_map = extract_kv_pairs(old_text);
    let new_map = extract_kv_pairs(new_text);
    let mut diffs = Vec::new();

    for (k, new_v) in &new_map {
        match old_map.get(k) {
            Some(old_v) if old_v != new_v => {
                diffs.push(ConfigKeyDiff {
                    key: k.clone(),
                    old_val: truncate_val(old_v),
                    new_val: truncate_val(new_v),
                });
            }
            None => {
                diffs.push(ConfigKeyDiff {
                    key: k.clone(),
                    old_val: "(added)".into(),
                    new_val: truncate_val(new_v),
                });
            }
            _ => {}
        }
        if diffs.len() >= max_items {
            break;
        }
    }
    diffs
}

fn extract_kv_pairs(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        // XML leaf <Tag>value</Tag>
        if line.starts_with('<') && !line.starts_with("</") && !line.starts_with("<?") {
            if let (Some(gt), Some(lt2)) = (line.find('>'), line.rfind("</")) {
                if lt2 > gt + 1 {
                    let tag = line[1..gt].split_whitespace().next().unwrap_or("");
                    let val = line[gt + 1..lt2].trim();
                    if !tag.is_empty() && !val.contains('<') {
                        map.insert(tag.to_string(), val.to_string());
                    }
                }
            }
            continue;
        }
        // INI key=value
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.split(';').next().unwrap_or(v).trim();
            if !key.is_empty() {
                let full_k = if section.is_empty() {
                    key.to_string()
                } else {
                    format!("{section}.{key}")
                };
                map.insert(full_k, val.to_string());
            }
            continue;
        }
        // JSON "key": value
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().trim_matches('"');
            let val = v.trim().trim_end_matches(',').trim_matches('"');
            if !key.is_empty() && !val.starts_with('{') && !val.starts_with('[') {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    map
}

fn truncate_val(s: &str) -> String {
    if s.len() > 28 {
        format!("{}…", &s[..27])
    } else {
        s.to_string()
    }
}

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
    pub baseline_snapshot_file: Option<String>,
    pub current_size_bytes: u64,
    pub snapshot_count: usize,
    pub drifted: bool,
    pub drift_diffs: Vec<ConfigKeyDiff>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConfigKeyDiff {
    pub key: String,
    pub old_val: String,
    pub new_val: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Removed,
    Added,
}

#[derive(Clone, Debug)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct FullFileDiff {
    pub title: String,
    pub sim: String,
    pub file_label: String,
    pub full_path: String,
    pub old_label: String,
    pub new_label: String,
    pub old_snapshot_file: String,
    pub new_snapshot_file: String,
    pub old_size_bytes: usize,
    pub new_size_bytes: usize,
    pub identical: bool,
    pub key_diffs: Vec<ConfigKeyDiff>,
    pub line_diffs: Vec<DiffLine>,
    pub preview_lines: Vec<(usize, String)>,
    pub live_text: String,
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
    #[serde(default)]
    pub prev_snapshot_file: String,
    pub snapshot_file: String,
    pub origin: String,
    pub diffs: Vec<ConfigKeyDiff>,
    #[serde(default)]
    pub acknowledged: bool,
    pub reverted: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct TimelineStore {
    next_id: u64,
    baselines: BTreeMap<String, String>, // full_path -> baseline snapshot filename
    latest_hashes: BTreeMap<String, String>,
    #[serde(default)]
    latest_snapshots: BTreeMap<String, String>, // full_path -> most recent snapshot filename
    events: Vec<TimelineEvent>,
}

#[derive(Clone, Debug, Default)]
pub struct ConfigTimelineSnapshot {
    pub targets: Vec<TrackedConfigTarget>,
    pub events: Vec<TimelineEvent>,
    pub snapshots_dir: PathBuf,
}

impl ConfigTimelineSnapshot {
    pub fn drifted_count(&self) -> usize {
        self.targets.iter().filter(|t| t.drifted).count()
    }
}

pub fn snapshots_dir() -> PathBuf {
    let dir = paths::app_data_dir().join("config-snapshots");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn open_snapshots_folder() -> Result<String, String> {
    let dir = snapshots_dir();
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("Failed to open snapshots folder: {e}"))?;
    }
    Ok(format!("Opened {}", dir.display()))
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
            let label = p
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_else(|| rel.into());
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

/// Scans all discovered config files, archives full verbatim copies of every unique version
/// in `%LOCALAPPDATA%\Rigmaster\config-snapshots`, detects drift vs. baseline, and records
/// structured field-level diffs whenever a file changes.
pub fn scan_and_update_timeline() -> ConfigTimelineSnapshot {
    let mut store = load_store();
    let discovered = discover_tracked_files();
    let snap_dir = snapshots_dir();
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
        let snap_path = snap_dir.join(&snap_name);

        // Always persist a full verbatim copy of every unique file version
        if !snap_path.exists() {
            let _ = std::fs::write(&snap_path, &bytes);
        }

        // First time seeing this file -> pin as baseline and log initial baseline event
        if !store.baselines.contains_key(&key) {
            store.baselines.insert(key.clone(), snap_name.clone());
            store.latest_hashes.insert(key.clone(), hash.clone());
            store.latest_snapshots.insert(key.clone(), snap_name.clone());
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
                    prev_snapshot_file: snap_name.clone(),
                    snapshot_file: snap_name.clone(),
                    origin: "Baseline ★".into(),
                    diffs: Vec::new(),
                    acknowledged: true,
                    reverted: false,
                },
            );
            store_dirty = true;
        } else if store.latest_hashes.get(&key).map(|h| h != &hash).unwrap_or(true) {
            let prev_snap = store
                .latest_snapshots
                .get(&key)
                .or_else(|| store.baselines.get(&key))
                .cloned()
                .unwrap_or_default();
            let old_text = std::fs::read_to_string(snap_dir.join(&prev_snap)).unwrap_or_default();
            let new_text = String::from_utf8_lossy(&bytes).to_string();
            let diffs = compute_semantic_diff(&old_text, &new_text, 64);

            let old_hash = store
                .latest_hashes
                .get(&key)
                .map(|h| h[..12.min(h.len())].to_string())
                .unwrap_or_default();
            store.latest_hashes.insert(key.clone(), hash.clone());
            store.latest_snapshots.insert(key.clone(), snap_name.clone());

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
                    prev_snapshot_file: prev_snap,
                    snapshot_file: snap_name.clone(),
                    origin: "Config Changed".into(),
                    diffs,
                    acknowledged: false,
                    reverted: false,
                },
            );
            store.events.truncate(250);
            store_dirty = true;
        } else if !store.latest_snapshots.contains_key(&key) {
            store.latest_snapshots.insert(key.clone(), snap_name.clone());
            store_dirty = true;
        }

        // Compare live content against pinned baseline full copy
        let baseline_snap = store.baselines.get(&key).cloned();
        let (drifted, drift_diffs, baseline_short) = if let Some(b_name) = &baseline_snap {
            let b_path = snap_dir.join(b_name);
            if let Ok(b_bytes) = std::fs::read(&b_path) {
                let b_hash = sha256_bytes(&b_bytes);
                let b_short = b_hash[..12.min(b_hash.len())].to_string();
                if b_hash != hash {
                    let old_t = String::from_utf8_lossy(&b_bytes).to_string();
                    let new_t = String::from_utf8_lossy(&bytes).to_string();
                    (true, compute_semantic_diff(&old_t, &new_t, 64), Some(b_short))
                } else {
                    (false, Vec::new(), Some(b_short))
                }
            } else {
                (false, Vec::new(), None)
            }
        } else {
            (false, Vec::new(), None)
        };

        // Count unique archived snapshot copies for this file
        let prefix = format!("{}_{}_", sim.to_lowercase(), sanitize(&label));
        let snap_count = std::fs::read_dir(&snap_dir)
            .ok()
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
                    .count()
            })
            .unwrap_or(1)
            .max(1);

        targets.push(TrackedConfigTarget {
            sim,
            file_label: label,
            full_path: path,
            exists: true,
            current_hash: short_hash.to_string(),
            baseline_hash: baseline_short,
            baseline_snapshot_file: baseline_snap,
            current_size_bytes: bytes.len() as u64,
            snapshot_count: snap_count,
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
        snapshots_dir: snap_dir,
    }
}

/// Loads the full diff between the pinned Baseline snapshot copy and the current live file on disk.
pub fn load_target_diff(full_path: &str) -> Result<FullFileDiff, String> {
    let store = load_store();
    let snap_dir = snapshots_dir();
    let label = Path::new(full_path)
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| full_path.into());
    let sim = infer_sim_from_path(full_path);

    let live_bytes = std::fs::read(full_path).map_err(|e| format!("Cannot read live file: {e}"))?;
    let live_hash = sha256_bytes(&live_bytes);
    let live_short = &live_hash[..12.min(live_hash.len())];
    let live_text = String::from_utf8_lossy(&live_bytes).to_string();

    let b_name = store.baselines.get(full_path).cloned().unwrap_or_default();
    let b_bytes = if !b_name.is_empty() {
        std::fs::read(snap_dir.join(&b_name)).unwrap_or_else(|_| live_bytes.clone())
    } else {
        live_bytes.clone()
    };
    let b_hash = sha256_bytes(&b_bytes);
    let b_short = &b_hash[..12.min(b_hash.len())];
    let b_text = String::from_utf8_lossy(&b_bytes).to_string();

    let identical = b_hash == live_hash;
    let key_diffs = if identical {
        Vec::new()
    } else {
        compute_semantic_diff(&b_text, &live_text, 64)
    };
    let line_diffs = if identical {
        Vec::new()
    } else {
        compute_line_diff(&b_text, &live_text, 400)
    };
    let preview_lines: Vec<(usize, String)> = live_text
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.to_string()))
        .collect();

    Ok(FullFileDiff {
        title: format!("{sim} · {label} (Baseline vs Live)"),
        sim,
        file_label: label,
        full_path: full_path.to_string(),
        old_label: format!("Baseline ({b_short})"),
        new_label: format!("Current Live ({live_short})"),
        old_snapshot_file: b_name,
        new_snapshot_file: "Live on disk".into(),
        old_size_bytes: b_bytes.len(),
        new_size_bytes: live_bytes.len(),
        identical,
        key_diffs,
        line_diffs,
        preview_lines,
        live_text,
    })
}

/// Loads the full diff for a specific historical TimelineEvent (previous saved copy vs. new saved copy).
pub fn load_event_diff(event_id: u64) -> Result<FullFileDiff, String> {
    let store = load_store();
    let snap_dir = snapshots_dir();
    let ev = store
        .events
        .iter()
        .find(|e| e.id == event_id)
        .cloned()
        .ok_or_else(|| "Timeline event not found".to_string())?;

    let new_bytes = std::fs::read(snap_dir.join(&ev.snapshot_file))
        .map_err(|e| format!("Cannot read snapshot {}: {e}", ev.snapshot_file))?;
    let prev_file = if !ev.prev_snapshot_file.is_empty() {
        ev.prev_snapshot_file.clone()
    } else {
        store
            .baselines
            .get(&ev.full_path)
            .cloned()
            .unwrap_or_else(|| ev.snapshot_file.clone())
    };
    let old_bytes = std::fs::read(snap_dir.join(&prev_file)).unwrap_or_else(|_| new_bytes.clone());

    let old_text = String::from_utf8_lossy(&old_bytes).to_string();
    let new_text = String::from_utf8_lossy(&new_bytes).to_string();
    let identical = old_bytes == new_bytes;

    let key_diffs = if identical {
        Vec::new()
    } else {
        compute_semantic_diff(&old_text, &new_text, 64)
    };
    let line_diffs = if identical {
        Vec::new()
    } else {
        compute_line_diff(&old_text, &new_text, 400)
    };
    let preview_lines: Vec<(usize, String)> = new_text
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.to_string()))
        .collect();
    let live_text = std::fs::read_to_string(&ev.full_path).unwrap_or(new_text);

    Ok(FullFileDiff {
        title: format!("{} · {} @ {} ({})", ev.sim, ev.file_label, ev.timestamp, ev.origin),
        sim: ev.sim,
        file_label: ev.file_label,
        full_path: ev.full_path,
        old_label: format!("Previous ({})", ev.old_hash),
        new_label: format!("Snapshot ({})", ev.new_hash),
        old_snapshot_file: prev_file,
        new_snapshot_file: ev.snapshot_file,
        old_size_bytes: old_bytes.len(),
        new_size_bytes: new_bytes.len(),
        identical,
        key_diffs,
        line_diffs,
        preview_lines,
        live_text,
    })
}

/// Saves edited config text back to disk, archives a full snapshot copy, updates the timeline,
/// and optionally accepts the saved version as the new compliant baseline.
pub fn save_edited_config(
    full_path: &str,
    content: &str,
    accept_baseline: bool,
) -> Result<String, String> {
    std::fs::write(full_path, content.as_bytes()).map_err(|e| format!("Failed to save {full_path}: {e}"))?;
    let _ = scan_and_update_timeline();
    let label = Path::new(full_path)
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| full_path.into());
    if accept_baseline {
        pin_current_as_baseline(full_path)?;
        Ok(format!("Saved {label} & accepted as new compliant baseline ✓"))
    } else {
        Ok(format!("Saved {label} to disk (full snapshot archived; diff logged)"))
    }
}

/// Reverts a tracked file back to its pinned baseline snapshot copy.
pub fn revert_to_baseline(full_path: &str) -> Result<String, String> {
    let mut store = load_store();
    let snap_dir = snapshots_dir();
    let b_name = store
        .baselines
        .get(full_path)
        .cloned()
        .ok_or_else(|| "No baseline snapshot found for file".to_string())?;
    let prev_snap = store.latest_snapshots.get(full_path).cloned().unwrap_or_default();
    let prev_hash = store
        .latest_hashes
        .get(full_path)
        .map(|h| h[..12.min(h.len())].to_string())
        .unwrap_or_default();

    let snap_bytes = std::fs::read(snap_dir.join(&b_name)).map_err(|e| e.to_string())?;
    std::fs::write(full_path, &snap_bytes).map_err(|e| e.to_string())?;

    let hash = sha256_bytes(&snap_bytes);
    let short_hash = hash[..12.min(hash.len())].to_string();
    store.latest_hashes.insert(full_path.to_string(), hash);
    store.latest_snapshots.insert(full_path.to_string(), b_name.clone());
    for ev in &mut store.events {
        if ev.full_path == full_path {
            ev.reverted = true;
            ev.acknowledged = true;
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
            old_hash: prev_hash,
            new_hash: short_hash,
            prev_snapshot_file: prev_snap,
            snapshot_file: b_name,
            origin: "Rigmaster Revert ↺".into(),
            diffs: Vec::new(),
            acknowledged: true,
            reverted: false,
        },
    );
    save_store(&store);
    Ok(format!("Reverted {file_label} to baseline"))
}

/// Restores a specific historical snapshot copy from a TimelineEvent back to the live file.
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

/// Accepts/acknowledges the current on-disk state of a tracked config file as the new compliant baseline.
pub fn pin_current_as_baseline(full_path: &str) -> Result<String, String> {
    let mut store = load_store();
    let snap_dir = snapshots_dir();
    let bytes = std::fs::read(full_path).map_err(|e| e.to_string())?;
    let hash = sha256_bytes(&bytes);
    let short_hash = hash[..12.min(hash.len())].to_string();
    let label = Path::new(full_path)
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| "config".into());
    let sim = infer_sim_from_path(full_path);
    let snap_name = format!("{}_{}_{}.snap", sim.to_lowercase(), sanitize(&label), short_hash);
    std::fs::write(snap_dir.join(&snap_name), &bytes).map_err(|e| e.to_string())?;

    let prev_baseline = store.baselines.get(full_path).cloned().unwrap_or_default();
    let old_text = if !prev_baseline.is_empty() {
        std::fs::read_to_string(snap_dir.join(&prev_baseline)).unwrap_or_default()
    } else {
        String::new()
    };
    let new_text = String::from_utf8_lossy(&bytes).to_string();
    let diffs = if !old_text.is_empty() && old_text != new_text {
        compute_semantic_diff(&old_text, &new_text, 64)
    } else {
        Vec::new()
    };
    let prev_short = if let Ok(pb) = std::fs::read(snap_dir.join(&prev_baseline)) {
        let ph = sha256_bytes(&pb);
        ph[..12.min(ph.len())].to_string()
    } else {
        short_hash.clone()
    };

    store.baselines.insert(full_path.to_string(), snap_name.clone());
    store.latest_hashes.insert(full_path.to_string(), hash);
    store.latest_snapshots.insert(full_path.to_string(), snap_name.clone());

    for ev in &mut store.events {
        if ev.full_path == full_path {
            ev.acknowledged = true;
        }
    }
    let id = store.next_id;
    store.next_id += 1;
    store.events.insert(
        0,
        TimelineEvent {
            id,
            timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            sim,
            file_label: label.clone(),
            full_path: full_path.to_string(),
            old_hash: prev_short,
            new_hash: short_hash,
            prev_snapshot_file: prev_baseline,
            snapshot_file: snap_name,
            origin: "Baseline Accepted ✓".into(),
            diffs,
            acknowledged: true,
            reverted: false,
        },
    );
    store.events.truncate(250);
    save_store(&store);
    Ok(format!("Accepted current {label} as new compliant baseline ✓"))
}

/// Acknowledges a specific timeline event and accepts its snapshot as the new baseline.
pub fn acknowledge_event_as_baseline(event_id: u64) -> Result<String, String> {
    let mut store = load_store();
    let ev = store
        .events
        .iter()
        .find(|e| e.id == event_id)
        .cloned()
        .ok_or_else(|| "Timeline event not found".to_string())?;
    let snap_bytes = std::fs::read(snapshots_dir().join(&ev.snapshot_file)).map_err(|e| e.to_string())?;
    let hash = sha256_bytes(&snap_bytes);

    store.baselines.insert(ev.full_path.clone(), ev.snapshot_file.clone());
    store.latest_hashes.insert(ev.full_path.clone(), hash);
    for e in &mut store.events {
        if e.full_path == ev.full_path {
            e.acknowledged = true;
        }
    }
    save_store(&store);
    Ok(format!("Acknowledged & accepted {} ({}) as baseline ✓", ev.file_label, ev.timestamp))
}

/// Accepts all currently drifted config files as new compliant baselines.
pub fn accept_all_drifted_baselines() -> Result<String, String> {
    let snap = scan_and_update_timeline();
    let mut count = 0usize;
    for t in &snap.targets {
        if t.drifted {
            if pin_current_as_baseline(&t.full_path.to_string_lossy()).is_ok() {
                count += 1;
            }
        }
    }
    if count == 0 {
        Ok("All tracked config files are already compliant with baseline".into())
    } else {
        Ok(format!("Accepted {count} drifted config file(s) as new baseline ✓"))
    }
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

/// Structured key/value semantic diff for JSON (full recursive paths), INI (section-aware),
/// XML (path/occurrence-aware), and plain text config files. Detects Modified, Added, and Removed keys.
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
            return diffs;
        }
    }

    for (k, old_v) in &old_map {
        if !new_map.contains_key(k) {
            diffs.push(ConfigKeyDiff {
                key: k.clone(),
                old_val: truncate_val(old_v),
                new_val: "(removed)".into(),
            });
            if diffs.len() >= max_items {
                break;
            }
        }
    }
    diffs
}

/// Computes a unified line-by-line diff between two full config file texts (with line numbers and context).
pub fn compute_line_diff(old_text: &str, new_text: &str, max_lines: usize) -> Vec<DiffLine> {
    let old_lines: Vec<&str> = old_text.lines().collect();
    let new_lines: Vec<&str> = new_text.lines().collect();

    // Fast line-by-line hunk comparison (handles large JSON/XML/INI files smoothly without O(N^2) blowup)
    let mut out = Vec::new();
    let mut i = 0usize;
    let mut j = 0usize;

    while (i < old_lines.len() || j < new_lines.len()) && out.len() < max_lines {
        if i < old_lines.len() && j < new_lines.len() && old_lines[i] == new_lines[j] {
            i += 1;
            j += 1;
            continue;
        }

        // Emit 1 context line before hunk if available
        if i > 0 && j > 0 && out.last().map(|l: &DiffLine| l.old_line != Some(i)).unwrap_or(true) {
            out.push(DiffLine {
                kind: DiffLineKind::Context,
                old_line: Some(i),
                new_line: Some(j),
                text: truncate_line(old_lines[i - 1]),
            });
        }

        // Look ahead up to 12 lines to re-synchronize insertions/deletions
        let mut sync: Option<(usize, usize)> = None;
        'search: for dist in 1..=12usize {
            for di in 0..=dist {
                let dj = dist - di;
                if i + di < old_lines.len()
                    && j + dj < new_lines.len()
                    && old_lines[i + di] == new_lines[j + dj]
                {
                    sync = Some((di, dj));
                    break 'search;
                }
            }
        }

        match sync {
            Some((di, dj)) => {
                for k in 0..di {
                    if out.len() >= max_lines { break; }
                    out.push(DiffLine {
                        kind: DiffLineKind::Removed,
                        old_line: Some(i + k + 1),
                        new_line: None,
                        text: truncate_line(old_lines[i + k]),
                    });
                }
                for k in 0..dj {
                    if out.len() >= max_lines { break; }
                    out.push(DiffLine {
                        kind: DiffLineKind::Added,
                        old_line: None,
                        new_line: Some(j + k + 1),
                        text: truncate_line(new_lines[j + k]),
                    });
                }
                i += di;
                j += dj;
            }
            None => {
                if i < old_lines.len() {
                    out.push(DiffLine {
                        kind: DiffLineKind::Removed,
                        old_line: Some(i + 1),
                        new_line: None,
                        text: truncate_line(old_lines[i]),
                    });
                    i += 1;
                }
                if j < new_lines.len() && out.len() < max_lines {
                    out.push(DiffLine {
                        kind: DiffLineKind::Added,
                        old_line: None,
                        new_line: Some(j + 1),
                        text: truncate_line(new_lines[j]),
                    });
                    j += 1;
                }
            }
        }
    }

    out
}

fn flatten_json(val: &serde_json::Value, prefix: &str, out: &mut BTreeMap<String, String>) {
    match val {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_json(v, &next, out);
            }
        }
        serde_json::Value::Array(arr) => {
            for (idx, v) in arr.iter().enumerate() {
                let next = format!("{prefix}[{idx}]");
                flatten_json(v, &next, out);
            }
        }
        serde_json::Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
        other => {
            out.insert(prefix.to_string(), other.to_string());
        }
    }
}

fn extract_kv_pairs(text: &str) -> BTreeMap<String, String> {
    let trimmed = text.trim_start_matches('\u{feff}').trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let mut map = BTreeMap::new();
            flatten_json(&v, "", &mut map);
            return map;
        }
    }

    let mut map = BTreeMap::new();
    let mut section = String::new();
    let mut xml_counts: BTreeMap<String, usize> = BTreeMap::new();

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        // XML leaf <Tag>value</Tag> (numbered if tag repeats across contexts)
        if line.starts_with('<') && !line.starts_with("</") && !line.starts_with("<?") {
            if let (Some(gt), Some(lt2)) = (line.find('>'), line.rfind("</")) {
                if lt2 > gt + 1 {
                    let tag = line[1..gt].split_whitespace().next().unwrap_or("");
                    let val = line[gt + 1..lt2].trim();
                    if !tag.is_empty() && !val.contains('<') {
                        let c = xml_counts.entry(tag.to_string()).or_insert(0);
                        *c += 1;
                        let key = if *c == 1 {
                            tag.to_string()
                        } else {
                            format!("{tag}#{c}")
                        };
                        map.insert(key, val.to_string());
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
        // Fallback JSON-like "key": value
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
    if s.chars().count() > 64 {
        let cut: String = s.chars().take(63).collect();
        format!("{cut}…")
    } else {
        s.to_string()
    }
}

fn truncate_line(s: &str) -> String {
    if s.chars().count() > 140 {
        let cut: String = s.chars().take(139).collect();
        format!("{cut}…")
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_diff_json_nested_paths_and_removals() {
        let old = r#"{"Effects":[{"Name":"Road","Gain":80},{"Name":"Kerb","Gain":65}],"OldKey":true}"#;
        let new = r#"{"Effects":[{"Name":"Road","Gain":80},{"Name":"Kerb","Gain":92}],"NewKey":42}"#;
        let diffs = compute_semantic_diff(old, new, 32);
        assert!(diffs.iter().any(|d| d.key == "Effects[1].Gain" && d.old_val == "65" && d.new_val == "92"));
        assert!(diffs.iter().any(|d| d.key == "NewKey" && d.old_val == "(added)" && d.new_val == "42"));
        assert!(diffs.iter().any(|d| d.key == "OldKey" && d.old_val == "true" && d.new_val == "(removed)"));
    }

    #[test]
    fn line_diff_detects_modified_ini_lines() {
        let old = "[Graphics]\nfullScreen=1\nmaxAniso=16\n";
        let new = "[Graphics]\nfullScreen=0\nmaxAniso=16\n";
        let lines = compute_line_diff(old, new, 32);
        assert!(lines.iter().any(|l| l.kind == DiffLineKind::Removed && l.text.contains("fullScreen=1")));
        assert!(lines.iter().any(|l| l.kind == DiffLineKind::Added && l.text.contains("fullScreen=0")));
    }
}

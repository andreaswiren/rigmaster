use crate::backend::config_timeline::{DiffLine, DiffLineKind, compute_line_diff};
use crate::backend::paths;
use chrono::Local;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};

/// Where Rigmaster stores its daily (30-rev) & per-change full configuration snapshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SnapshotStorageMode {
    #[default]
    Documents,
    AppData,
    Custom,
}

impl SnapshotStorageMode {
    pub fn all() -> &'static [Self] {
        &[Self::Documents, Self::AppData, Self::Custom]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Documents => "Documents\\RigMaster",
            Self::AppData => "AppData\\Rigmaster",
            Self::Custom => "Custom Folder",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SnapshotStorageConfig {
    #[serde(default)]
    pub mode: SnapshotStorageMode,
    #[serde(default)]
    pub custom_dir: String,
}

impl SnapshotStorageConfig {
    pub fn resolved_dir(&self) -> PathBuf {
        let dir = match self.mode {
            SnapshotStorageMode::Documents => paths::rigmaster_documents_dir(),
            SnapshotStorageMode::AppData => paths::app_data_dir().join("snapshots"),
            SnapshotStorageMode::Custom => {
                let trimmed = self.custom_dir.trim();
                if trimmed.is_empty() {
                    paths::rigmaster_documents_dir()
                } else {
                    PathBuf::from(trimmed)
                }
            }
        };
        let _ = std::fs::create_dir_all(&dir);
        dir
    }
}

static ACTIVE_STORAGE_CFG: LazyLock<RwLock<SnapshotStorageConfig>> =
    LazyLock::new(|| RwLock::new(SnapshotStorageConfig::default()));

pub fn set_snapshot_storage_config(cfg: &SnapshotStorageConfig) {
    *ACTIVE_STORAGE_CFG.write() = cfg.clone();
    let root = cfg.resolved_dir();
    ensure_subdirs(&root);
    bump_generation();
}

/// Maximum number of rolling daily full snapshots kept in `Documents\RigMaster\daily\`.
pub const MAX_DAILY_REVISIONS: usize = 30;
/// Maximum number of rolling per-change snapshots kept in `Documents\RigMaster\changes\`.
pub const MAX_CHANGE_REVISIONS: usize = 200;

static SNAPSHOT_LOCK: Mutex<()> = Mutex::new(());
static SNAPSHOT_GEN: AtomicU64 = AtomicU64::new(1);

pub fn snapshot_generation() -> u64 {
    SNAPSHOT_GEN.load(Ordering::Relaxed)
}

fn bump_generation() {
    SNAPSHOT_GEN.fetch_add(1, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnapshotKind {
    Daily,
    Change,
    Manual,
}

impl SnapshotKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Daily => "DAILY",
            Self::Change => "CHANGE",
            Self::Manual => "MANUAL",
        }
    }

    pub fn subdir(&self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Change => "changes",
            Self::Manual => "manual",
        }
    }
}

/// Full serialized snapshot file stored under `Documents\RigMaster\{daily,changes,manual}\*.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSnapshotFile {
    pub id: String,
    pub kind: SnapshotKind,
    pub created_at: String,
    pub app_version: String,
    pub fingerprint: String,
    pub summary: String,
    #[serde(default)]
    pub changed_keys: Vec<String>,
    pub settings: Value,
}

/// Lightweight index entry displayed in the App Snapshots timeline UI.
#[derive(Clone, Debug)]
pub struct AppSnapshotEntry {
    pub id: String,
    pub kind: SnapshotKind,
    pub created_at: String,
    pub app_version: String,
    pub fingerprint: String,
    pub summary: String,
    pub changed_keys: Vec<String>,
    pub file_path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticKind {
    Added,
    Removed,
    Modified,
}

#[derive(Clone, Debug)]
pub struct SemanticDiffEntry {
    pub path: String,
    pub kind: SemanticKind,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug)]
pub struct AppSnapshotDiff {
    pub left_label: String,
    pub right_label: String,
    pub semantic: Vec<SemanticDiffEntry>,
    pub lines: Vec<DiffLine>,
    pub added_lines: usize,
    pub removed_lines: usize,
}

#[derive(Clone, Debug, Default)]
pub struct AppSnapshotInventory {
    pub root_dir: PathBuf,
    pub entries: Vec<AppSnapshotEntry>,
    pub daily_count: usize,
    pub change_count: usize,
    pub manual_count: usize,
}

/// Fast deterministic 64-bit FNV-1a hex fingerprint for canonical JSON strings.
pub fn content_fingerprint(text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn ensure_subdirs(root: &Path) {
    let _ = std::fs::create_dir_all(root.join("daily"));
    let _ = std::fs::create_dir_all(root.join("changes"));
    let _ = std::fs::create_dir_all(root.join("manual"));
}

/// Ensures today's daily snapshot exists in `Documents\RigMaster\daily\rigmaster-daily-YYYY-MM-DD.json`
/// and prunes older daily files beyond `MAX_DAILY_REVISIONS` (30).
pub fn ensure_daily_snapshot_in(root: &Path, settings_val: &Value) -> Result<bool, String> {
    let _g = SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_subdirs(root);

    let today = Local::now().format("%Y-%m-%d").to_string();
    let id = format!("rigmaster-daily-{today}");
    let daily_dir = root.join("daily");
    let path = daily_dir.join(format!("{id}.json"));

    let created = if !path.exists() {
        let pretty = serde_json::to_string_pretty(settings_val).map_err(|e| e.to_string())?;
        let fp = content_fingerprint(&pretty);

        // Compare against most recent prior daily snapshot (if any) to summarize day-over-day changes
        let prior = list_dir_files(&daily_dir)
            .into_iter()
            .filter(|p| p != &path)
            .last()
            .and_then(|p| read_snapshot_file(&p).ok());

        let (summary, changed_keys) = if let Some(prev) = prior {
            let sem = diff_json_semantic(&prev.settings, settings_val);
            if sem.is_empty() {
                (format!("Daily backup ({today}) · No changes since previous day"), Vec::new())
            } else {
                let keys: Vec<String> = sem.iter().map(|e| e.path.clone()).take(12).collect();
                (
                    format!("Daily backup ({today}) · {} change(s) vs previous day", sem.len()),
                    keys,
                )
            }
        } else {
            (format!("Daily backup ({today}) · Initial full Rigmaster snapshot"), Vec::new())
        };

        let rec = AppSnapshotFile {
            id,
            kind: SnapshotKind::Daily,
            created_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            fingerprint: fp,
            summary,
            changed_keys,
            settings: settings_val.clone(),
        };
        write_snapshot_file(&path, &rec)?;
        bump_generation();
        true
    } else {
        false
    };

    prune_oldest_in_dir(&daily_dir, MAX_DAILY_REVISIONS);
    Ok(created)
}

/// Records an automatic on-change snapshot in `Documents\RigMaster\changes\` whenever `settings_val`
/// differs from the most recent change snapshot (deduplicated by content fingerprint).
pub fn record_change_snapshot_in(
    root: &Path,
    settings_val: &Value,
    custom_note: Option<&str>,
) -> Result<Option<AppSnapshotEntry>, String> {
    let _g = SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_subdirs(root);

    let pretty = serde_json::to_string_pretty(settings_val).map_err(|e| e.to_string())?;
    let fp = content_fingerprint(&pretty);
    let changes_dir = root.join("changes");

    let latest = list_dir_files(&changes_dir)
        .into_iter()
        .last()
        .and_then(|p| read_snapshot_file(&p).ok());

    if let Some(ref prev) = latest {
        if prev.fingerprint == fp && custom_note.is_none() {
            return Ok(None);
        }
    }

    let (summary, changed_keys) = if let Some(note) = custom_note {
        let keys = latest
            .as_ref()
            .map(|p| {
                diff_json_semantic(&p.settings, settings_val)
                    .into_iter()
                    .map(|e| e.path)
                    .take(12)
                    .collect()
            })
            .unwrap_or_default();
        (note.to_string(), keys)
    } else if let Some(ref prev) = latest {
        let sem = diff_json_semantic(&prev.settings, settings_val);
        let keys: Vec<String> = sem.iter().map(|e| e.path.clone()).take(12).collect();
        let top_groups: Vec<String> = {
            let mut set = BTreeSet::new();
            for k in &keys {
                let head = k.split('.').next().unwrap_or(k).to_string();
                set.insert(head);
            }
            set.into_iter().take(3).collect()
        };
        let sum = if sem.is_empty() {
            "Config saved".to_string()
        } else {
            format!("Changed {} key(s): {}", sem.len(), top_groups.join(", "))
        };
        (sum, keys)
    } else {
        ("Initial Rigmaster configuration baseline".to_string(), Vec::new())
    };

    let now = Local::now();
    let ts_id = now.format("%Y%m%d-%H%M%S-%3f").to_string();
    let short_fp = &fp[..fp.len().min(8)];
    let id = format!("rigmaster-change-{ts_id}-{short_fp}");
    let path = changes_dir.join(format!("{id}.json"));

    let rec = AppSnapshotFile {
        id: id.clone(),
        kind: SnapshotKind::Change,
        created_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        fingerprint: fp.clone(),
        summary: summary.clone(),
        changed_keys: changed_keys.clone(),
        settings: settings_val.clone(),
    };
    write_snapshot_file(&path, &rec)?;
    prune_oldest_in_dir(&changes_dir, MAX_CHANGE_REVISIONS);
    bump_generation();

    let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(Some(AppSnapshotEntry {
        id,
        kind: SnapshotKind::Change,
        created_at: rec.created_at,
        app_version: rec.app_version,
        fingerprint: fp,
        summary,
        changed_keys,
        file_path: path,
        size_bytes,
    }))
}

/// Creates a manual full snapshot right now in `Documents\RigMaster\manual\`.
pub fn create_manual_snapshot_in(
    root: &Path,
    settings_val: &Value,
    label: Option<&str>,
) -> Result<AppSnapshotEntry, String> {
    let _g = SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_subdirs(root);

    let pretty = serde_json::to_string_pretty(settings_val).map_err(|e| e.to_string())?;
    let fp = content_fingerprint(&pretty);
    let now = Local::now();
    let ts_id = now.format("%Y%m%d-%H%M%S").to_string();
    let short_fp = &fp[..fp.len().min(6)];
    let id = format!("rigmaster-manual-{ts_id}-{short_fp}");
    let manual_dir = root.join("manual");
    let path = manual_dir.join(format!("{id}.json"));

    let summary = label
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Manual full snapshot ({})", now.format("%Y-%m-%d %H:%M")));

    let rec = AppSnapshotFile {
        id: id.clone(),
        kind: SnapshotKind::Manual,
        created_at: now.format("%Y-%m-%d %H:%M:%S").to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        fingerprint: fp.clone(),
        summary: summary.clone(),
        changed_keys: Vec::new(),
        settings: settings_val.clone(),
    };
    write_snapshot_file(&path, &rec)?;
    bump_generation();
    let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(AppSnapshotEntry {
        id,
        kind: SnapshotKind::Manual,
        created_at: rec.created_at,
        app_version: rec.app_version,
        fingerprint: fp,
        summary,
        changed_keys: Vec::new(),
        file_path: path,
        size_bytes,
    })
}

/// Lists all snapshots across `daily/`, `changes/`, and `manual/` sorted newest-first.
pub fn scan_snapshots_in(root: &Path) -> AppSnapshotInventory {
    ensure_subdirs(root);
    let mut entries = Vec::new();
    let mut daily_count = 0usize;
    let mut change_count = 0usize;
    let mut manual_count = 0usize;

    for kind in [SnapshotKind::Daily, SnapshotKind::Change, SnapshotKind::Manual] {
        let dir = root.join(kind.subdir());
        for p in list_dir_files(&dir) {
            if let Ok(rec) = read_snapshot_file(&p) {
                let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                match rec.kind {
                    SnapshotKind::Daily => daily_count += 1,
                    SnapshotKind::Change => change_count += 1,
                    SnapshotKind::Manual => manual_count += 1,
                }
                entries.push(AppSnapshotEntry {
                    id: rec.id,
                    kind: rec.kind,
                    created_at: rec.created_at,
                    app_version: rec.app_version,
                    fingerprint: rec.fingerprint,
                    summary: rec.summary,
                    changed_keys: rec.changed_keys,
                    file_path: p,
                    size_bytes: sz,
                });
            }
        }
    }

    // Sort newest first by created_at (then id descending for sub-second precision)
    entries.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));

    AppSnapshotInventory {
        root_dir: root.to_path_buf(),
        entries,
        daily_count,
        change_count,
        manual_count,
    }
}

pub fn load_snapshot_by_id_in(root: &Path, id: &str) -> Result<AppSnapshotFile, String> {
    for kind in [SnapshotKind::Daily, SnapshotKind::Change, SnapshotKind::Manual] {
        let p = root.join(kind.subdir()).join(format!("{id}.json"));
        if p.exists() {
            return read_snapshot_file(&p);
        }
    }
    Err(format!("Snapshot '{id}' not found"))
}

pub fn delete_snapshot_by_id_in(root: &Path, id: &str) -> Result<String, String> {
    let _g = SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    for kind in [SnapshotKind::Daily, SnapshotKind::Change, SnapshotKind::Manual] {
        let p = root.join(kind.subdir()).join(format!("{id}.json"));
        if p.exists() {
            std::fs::remove_file(&p).map_err(|e| format!("Failed to delete snapshot: {e}"))?;
            bump_generation();
            return Ok(format!("Deleted snapshot {id}"));
        }
    }
    Err(format!("Snapshot '{id}' not found"))
}

/// Computes both semantic key-path diffs and unified console line diffs between two JSON values.
pub fn compute_snapshot_diff(
    left_label: &str,
    left_val: &Value,
    right_label: &str,
    right_val: &Value,
) -> AppSnapshotDiff {
    let semantic = diff_json_semantic(left_val, right_val);
    let left_pretty = serde_json::to_string_pretty(left_val).unwrap_or_default();
    let right_pretty = serde_json::to_string_pretty(right_val).unwrap_or_default();
    let lines = compute_line_diff(&left_pretty, &right_pretty, 600);
    let added_lines = lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Added)
        .count();
    let removed_lines = lines
        .iter()
        .filter(|l| l.kind == DiffLineKind::Removed)
        .count();

    AppSnapshotDiff {
        left_label: left_label.to_string(),
        right_label: right_label.to_string(),
        semantic,
        lines,
        added_lines,
        removed_lines,
    }
}

/// Recursive semantic JSON diff returning dotted key paths (e.g. `bigscreen_display.idle_dim_mins`).
pub fn diff_json_semantic(before: &Value, after: &Value) -> Vec<SemanticDiffEntry> {
    let mut out = Vec::new();
    diff_json_rec("", before, after, &mut out);
    out
}

fn compact_val(v: &Value) -> String {
    let s = match v {
        Value::String(st) => format!("\"{st}\""),
        other => other.to_string(),
    };
    if s.len() > 110 {
        format!("{}…", &s[..109])
    } else {
        s
    }
}

fn diff_json_rec(prefix: &str, a: &Value, b: &Value, out: &mut Vec<SemanticDiffEntry>) {
    if a == b {
        return;
    }
    match (a, b) {
        (Value::Object(ma), Value::Object(mb)) => {
            let mut keys: BTreeSet<&String> = BTreeSet::new();
            keys.extend(ma.keys());
            keys.extend(mb.keys());
            for k in keys {
                let p = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                match (ma.get(k), mb.get(k)) {
                    (Some(va), Some(vb)) => diff_json_rec(&p, va, vb, out),
                    (Some(va), None) => out.push(SemanticDiffEntry {
                        path: p,
                        kind: SemanticKind::Removed,
                        before: compact_val(va),
                        after: String::new(),
                    }),
                    (None, Some(vb)) => out.push(SemanticDiffEntry {
                        path: p,
                        kind: SemanticKind::Added,
                        before: String::new(),
                        after: compact_val(vb),
                    }),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(aa), Value::Array(ab)) => {
            let max_len = aa.len().max(ab.len());
            for i in 0..max_len {
                let p = format!("{prefix}[{i}]");
                match (aa.get(i), ab.get(i)) {
                    (Some(va), Some(vb)) => diff_json_rec(&p, va, vb, out),
                    (Some(va), None) => out.push(SemanticDiffEntry {
                        path: p,
                        kind: SemanticKind::Removed,
                        before: compact_val(va),
                        after: String::new(),
                    }),
                    (None, Some(vb)) => out.push(SemanticDiffEntry {
                        path: p,
                        kind: SemanticKind::Added,
                        before: String::new(),
                        after: compact_val(vb),
                    }),
                    (None, None) => {}
                }
            }
        }
        _ => {
            out.push(SemanticDiffEntry {
                path: if prefix.is_empty() {
                    "(root)".to_string()
                } else {
                    prefix.to_string()
                },
                kind: SemanticKind::Modified,
                before: compact_val(a),
                after: compact_val(b),
            });
        }
    }
}

fn list_dir_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    files.sort();
    files
}

fn prune_oldest_in_dir(dir: &Path, max_keep: usize) {
    let files = list_dir_files(dir);
    if files.len() > max_keep {
        let to_drop = files.len() - max_keep;
        for old in files.into_iter().take(to_drop) {
            let _ = std::fs::remove_file(old);
        }
    }
}

fn write_snapshot_file(path: &Path, rec: &AppSnapshotFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let text = serde_json::to_string_pretty(rec).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

fn read_snapshot_file(path: &Path) -> Result<AppSnapshotFile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

// ===================== DEFAULT PRODUCTION WRAPPERS (Documents\RigMaster) =====================

pub fn snapshot_root() -> PathBuf {
    ACTIVE_STORAGE_CFG.read().resolved_dir()
}

pub fn ensure_daily_snapshot(settings_val: &Value) -> Result<bool, String> {
    ensure_daily_snapshot_in(&snapshot_root(), settings_val)
}

pub fn record_change_snapshot(
    settings_val: &Value,
    custom_note: Option<&str>,
) -> Result<Option<AppSnapshotEntry>, String> {
    record_change_snapshot_in(&snapshot_root(), settings_val, custom_note)
}

pub fn create_manual_snapshot(
    settings_val: &Value,
    label: Option<&str>,
) -> Result<AppSnapshotEntry, String> {
    create_manual_snapshot_in(&snapshot_root(), settings_val, label)
}

pub fn scan_snapshots() -> AppSnapshotInventory {
    scan_snapshots_in(&snapshot_root())
}

pub fn load_snapshot_by_id(id: &str) -> Result<AppSnapshotFile, String> {
    load_snapshot_by_id_in(&snapshot_root(), id)
}

pub fn delete_snapshot_by_id(id: &str) -> Result<String, String> {
    delete_snapshot_by_id_in(&snapshot_root(), id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_daily_30_revision_retention_and_change_dedup_and_diff() {
        let tmp = std::env::temp_dir().join(format!(
            "rigmaster_snap_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        ensure_subdirs(&tmp);

        // 1. Create 34 synthetic daily snapshots -> ensure_daily_snapshot_in must prune to 30!
        let daily_dir = tmp.join("daily");
        for day in 1..=34u32 {
            let p = daily_dir.join(format!("rigmaster-daily-2025-01-{day:02}.json"));
            let rec = AppSnapshotFile {
                id: format!("rigmaster-daily-2025-01-{day:02}"),
                kind: SnapshotKind::Daily,
                created_at: format!("2025-01-{day:02} 09:00:00"),
                app_version: "4.5.0".into(),
                fingerprint: format!("{day:016x}"),
                summary: format!("Daily {day}"),
                changed_keys: Vec::new(),
                settings: json!({ "day": day }),
            };
            write_snapshot_file(&p, &rec).unwrap();
        }

        let v1 = json!({
            "bigscreen_display": { "idle_dim_mins": 30, "keep_pc_unlocked": false },
            "game_profiles": { "profiles": [ { "profile_name": "iRacing Flat" } ] }
        });
        assert!(ensure_daily_snapshot_in(&tmp, &v1).unwrap());
        assert_eq!(list_dir_files(&daily_dir).len(), MAX_DAILY_REVISIONS);

        // 2. Per-change snapshot records v1, deduplicates identical v1, and records modified v2
        let first = record_change_snapshot_in(&tmp, &v1, None).unwrap();
        assert!(first.is_some());
        let dup = record_change_snapshot_in(&tmp, &v1, None).unwrap();
        assert!(dup.is_none(), "identical config save must not spam duplicate change snapshot");

        let v2 = json!({
            "bigscreen_display": { "idle_dim_mins": 15, "keep_pc_unlocked": true },
            "game_profiles": { "profiles": [ { "profile_name": "iRacing Flat" }, { "profile_name": "iRacing VR" } ] }
        });
        let second = record_change_snapshot_in(&tmp, &v2, None).unwrap().unwrap();
        assert!(second.changed_keys.iter().any(|k| k.contains("idle_dim_mins")));

        // 3. Semantic + line diff reports exact changes cleanly
        let diff = compute_snapshot_diff("Before", &v1, "After", &v2);
        assert_eq!(diff.semantic.len(), 3);
        assert!(diff.added_lines > 0);
        assert!(diff.removed_lines > 0);

        // 4. Inventory scan & delete work cleanly
        let inv = scan_snapshots_in(&tmp);
        assert_eq!(inv.daily_count, MAX_DAILY_REVISIONS);
        assert_eq!(inv.change_count, 2);
        delete_snapshot_by_id_in(&tmp, &second.id).unwrap();
        let inv2 = scan_snapshots_in(&tmp);
        assert_eq!(inv2.change_count, 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_snapshot_storage_modes_resolve_cleanly() {
        let custom = std::env::temp_dir().join(format!("rigmaster_custom_{}", std::process::id()));
        let cfg_custom = SnapshotStorageConfig {
            mode: SnapshotStorageMode::Custom,
            custom_dir: custom.to_string_lossy().to_string(),
        };
        assert_eq!(cfg_custom.resolved_dir(), custom);
        let cfg_app = SnapshotStorageConfig {
            mode: SnapshotStorageMode::AppData,
            custom_dir: String::new(),
        };
        assert!(cfg_app.resolved_dir().ends_with("snapshots"));
        let _ = std::fs::remove_dir_all(&custom);
    }
}

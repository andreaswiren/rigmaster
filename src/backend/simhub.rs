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

#[derive(Clone, Debug, Default)]
pub struct SimHubComplianceSnapshot {
    pub installed: bool,
    pub install_dir: String,
    pub files: Vec<SimHubConfigFile>,
    pub compliant: bool,
    pub shaker_device_id: Option<String>,
    pub shaker_device_name: Option<String>,
}

const SIMHUB_COMMON_DIR: &str = r"C:\Program Files (x86)\SimHub\PluginsData\Common";

/// Reads the active ShakeIt Bass Shaker audio output device (`OutputId` + `Name`)
/// straight from SimHub's `ShakeITBassShakersSettingsV2.json`.
pub fn detect_simhub_shaker_output() -> (Option<String>, Option<String>) {
    let p = Path::new(SIMHUB_COMMON_DIR).join("ShakeITBassShakersSettingsV2.json");
    let Ok(raw) = std::fs::read_to_string(p) else {
        return (None, None);
    };
    let Ok(doc): Result<serde_json::Value, _> = serde_json::from_str(&raw) else {
        return (None, None);
    };
    let Some(arr) = doc.pointer("/OutputManager/ChannelsSettingsV3").and_then(|v| v.as_array()) else {
        return (None, None);
    };
    // Prefer enabled device first, otherwise first entry
    let chosen = arr
        .iter()
        .find(|c| c.get("IsEnabled").and_then(|v| v.as_bool()).unwrap_or(false))
        .or_else(|| arr.first());
    if let Some(c) = chosen {
        let id = c.get("OutputId").and_then(|v| v.as_str()).map(|s| s.to_string());
        let name = c.get("Name").and_then(|v| v.as_str()).map(|s| s.to_string());
        return (id, name);
    }
    (None, None)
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

    let (shaker_device_id, shaker_device_name) = detect_simhub_shaker_output();
    let compliant = files.iter().all(|f| f.compliant);
    SimHubComplianceSnapshot {
        installed: true,
        install_dir: SIMHUB_COMMON_DIR.into(),
        files,
        compliant,
        shaker_device_id,
        shaker_device_name,
    }
}

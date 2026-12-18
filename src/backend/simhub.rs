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
}

const SIMHUB_COMMON_DIR: &str = r"C:\Program Files (x86)\SimHub\PluginsData\Common";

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

    let compliant = files.iter().all(|f| f.compliant);
    SimHubComplianceSnapshot {
        installed: true,
        install_dir: SIMHUB_COMMON_DIR.into(),
        files,
        compliant,
    }
}

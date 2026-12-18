use crate::backend::paths;
use quick_xml::Reader;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MarvinContextProfile {
    #[serde(default)]
    pub wheelbase_guid: String,
    pub car_name: String,
    pub track_name: String,
    pub wet_dry: String,
    pub ffb_enabled: bool,
    pub wheel_force_nm: f32,
    pub strength: f32,
    pub algorithm: String,
    pub detail_boost: f32,
    pub multi_360hz_detail: f32,
    pub lfe_strength: f32,
    pub seat_of_pants: bool,
    pub understeer_enabled: bool,
    pub oversteer_enabled: bool,
}

impl MarvinContextProfile {
    pub fn context_key(&self) -> String {
        let wb = &self.wheelbase_guid[..8.min(self.wheelbase_guid.len())];
        format!("{} | {} | {} | {}", wb, self.car_name, self.track_name, self.wet_dry)
    }
}

#[derive(Clone, Debug, Default)]
pub struct MarvinComplianceSnapshot {
    pub settings_path: Option<PathBuf>,
    pub contexts: Vec<MarvinContextProfile>,
    pub baselines: BTreeMap<String, MarvinContextProfile>,
    pub drifted_contexts: Vec<String>,
    pub error: Option<String>,
}

fn baseline_path() -> PathBuf {
    paths::app_data_dir().join("marvin-baselines.json")
}

fn load_baselines() -> BTreeMap<String, MarvinContextProfile> {
    std::fs::read_to_string(baseline_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_baselines(map: &BTreeMap<String, MarvinContextProfile>) {
    if let Ok(json) = serde_json::to_string_pretty(map) {
        let _ = std::fs::write(baseline_path(), json);
    }
}

pub fn find_marvin_settings() -> Option<PathBuf> {
    paths::find_in_documents(r"MarvinsAIRA Refactored\Settings.xml")
        .or_else(|| paths::find_in_documents(r"MarvinsAIRA\Settings.xml"))
}

pub fn load_marvin_snapshot() -> MarvinComplianceSnapshot {
    let Some(path) = find_marvin_settings() else {
        return MarvinComplianceSnapshot {
            error: Some("MarvinsAIRA Refactored\\Settings.xml not found".into()),
            ..Default::default()
        };
    };

    let Ok(xml) = std::fs::read_to_string(&path) else {
        return MarvinComplianceSnapshot {
            settings_path: Some(path),
            error: Some("Failed to read Marvin Settings.xml".into()),
            ..Default::default()
        };
    };

    let contexts = parse_settings_xml(&xml);
    let mut baselines = load_baselines();
    if baselines.is_empty() && !contexts.is_empty() {
        for c in &contexts {
            baselines.insert(c.context_key(), c.clone());
        }
        save_baselines(&baselines);
    }

    let mut drifted = Vec::new();
    for c in &contexts {
        if let Some(b) = baselines.get(&c.context_key()) {
            let changed = (c.wheel_force_nm - b.wheel_force_nm).abs() > 0.01
                || (c.strength - b.strength).abs() > 0.001
                || (c.detail_boost - b.detail_boost).abs() > 0.001
                || c.algorithm != b.algorithm
                || c.ffb_enabled != b.ffb_enabled
                || c.seat_of_pants != b.seat_of_pants;
            if changed {
                drifted.push(c.context_key());
            }
        }
    }

    MarvinComplianceSnapshot {
        settings_path: Some(path),
        contexts,
        baselines,
        drifted_contexts: drifted,
        error: None,
    }
}

pub fn pin_marvin_baseline(ctx: &MarvinContextProfile) -> Result<String, String> {
    let mut baselines = load_baselines();
    baselines.insert(ctx.context_key(), ctx.clone());
    save_baselines(&baselines);
    Ok(format!("Pinned Marvin baseline for {}", ctx.car_name))
}

/// Updates a specific car/track/wet-dry context inside `MarvinsAIRA Refactored\Settings.xml`
/// preserving all untouched XML lines verbatim.
pub fn write_marvin_context(target: &MarvinContextProfile) -> Result<String, String> {
    let path = find_marvin_settings().ok_or("Marvin Settings.xml not found")?;
    let xml = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;

    let mut out = String::with_capacity(xml.len());
    let mut in_matching_item = false;
    let mut current_car = String::new();
    let mut current_track = String::new();
    let mut current_wet = String::new();
    let mut updated = false;

    for line in xml.lines() {
        let trimmed = line.trim();
        if trimmed == "<item>" {
            in_matching_item = false;
            current_car.clear();
            current_track.clear();
            current_wet.clear();
        } else if let Some(v) = extract_tag(trimmed, "CarName") {
            current_car = v.to_string();
        } else if let Some(v) = extract_tag(trimmed, "TrackName") {
            current_track = v.to_string();
        } else if let Some(v) = extract_tag(trimmed, "WetDryName") {
            current_wet = v.to_string();
            if current_car == target.car_name
                && current_track == target.track_name
                && current_wet == target.wet_dry
            {
                in_matching_item = true;
                updated = true;
            }
        }

        if in_matching_item {
            if let Some(replaced) = replace_tag_line(line, "RacingWheelEnableForceFeedback", if target.ffb_enabled { "true" } else { "false" })
                .or_else(|| replace_tag_line(line, "RacingWheelWheelForce", &format_num(target.wheel_force_nm)))
                .or_else(|| replace_tag_line(line, "RacingWheelStrength", &format_num(target.strength)))
                .or_else(|| replace_tag_line(line, "RacingWheelDetailBoost", &format_num(target.detail_boost)))
                .or_else(|| replace_tag_line(line, "RacingWheelLFEStrength", &format_num(target.lfe_strength)))
                .or_else(|| replace_tag_line(line, "SteeringEffectsSeatOfPantsEnabled", if target.seat_of_pants { "true" } else { "false" }))
            {
                out.push_str(&replaced);
                out.push_str("\r\n");
                continue;
            }
            if trimmed == "</item>" {
                in_matching_item = false;
            }
        }
        out.push_str(line);
        out.push_str("\r\n");
    }

    if !updated {
        return Err(format!("Context '{}' not found in Settings.xml", target.context_key()));
    }
    std::fs::write(&path, out).map_err(|e| e.to_string())?;
    Ok(format!("Synced Marvin FFB for {} ({} Nm)", target.car_name, format_num(target.wheel_force_nm)))
}

fn format_num(v: f32) -> String {
    let s = format!("{:.3}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn extract_tag<'a>(trimmed: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    trimmed.strip_prefix(&open)?.strip_suffix(&close)
}

fn replace_tag_line(line: &str, tag: &str, new_val: &str) -> Option<String> {
    let trimmed = line.trim();
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    if trimmed.starts_with(&open) && trimmed.ends_with(&close) {
        let indent_len = line.len() - line.trim_start().len();
        let indent = &line[..indent_len];
        Some(format!("{indent}{open}{new_val}{close}"))
    } else {
        None
    }
}

fn parse_settings_xml(xml: &str) -> Vec<MarvinContextProfile> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut results = Vec::new();

    let mut in_dict = false;
    let mut in_item = false;
    let mut current_tag = String::new();
    let mut cur = default_ctx();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "ContextSettingsDictionary" {
                    in_dict = true;
                } else if in_dict && name == "item" {
                    in_item = true;
                    cur = default_ctx();
                }
                current_tag = name;
            }
            Ok(Event::Text(t)) if in_item => {
                let val = t.unescape().map(|c| c.to_string()).unwrap_or_default();
                match current_tag.as_str() {
                    "WheelbaseGuid" => cur.wheelbase_guid = val,
                    "CarName" => cur.car_name = val,
                    "TrackName" => cur.track_name = val,
                    "WetDryName" => cur.wet_dry = val,
                    "RacingWheelEnableForceFeedback" => cur.ffb_enabled = val == "true",
                    "RacingWheelWheelForce" => cur.wheel_force_nm = val.parse().unwrap_or(5.0),
                    "RacingWheelStrength" => cur.strength = val.parse().unwrap_or(0.1),
                    "RacingWheelAlgorithm" => cur.algorithm = val,
                    "RacingWheelDetailBoost" => cur.detail_boost = val.parse().unwrap_or(0.5),
                    "RacingWheelMulti360HzDetail" => cur.multi_360hz_detail = val.parse().unwrap_or(1.0),
                    "RacingWheelLFEStrength" => cur.lfe_strength = val.parse().unwrap_or(0.05),
                    "SteeringEffectsSeatOfPantsEnabled" => cur.seat_of_pants = val == "true",
                    "SteeringEffectsUndersteerEnabled" => cur.understeer_enabled = val == "true",
                    "SteeringEffectsOversteerEnabled" => cur.oversteer_enabled = val == "true",
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if in_item && name == "item" {
                    in_item = false;
                    if !cur.car_name.is_empty() {
                        results.push(cur.clone());
                    }
                } else if name == "ContextSettingsDictionary" {
                    in_dict = false;
                }
                current_tag.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    results
}

fn default_ctx() -> MarvinContextProfile {
    MarvinContextProfile {
        wheelbase_guid: String::new(),
        car_name: String::new(),
        track_name: "Default".into(),
        wet_dry: "Dry".into(),
        ffb_enabled: true,
        wheel_force_nm: 5.0,
        strength: 0.1,
        algorithm: "DetailBoosterOn60Hz".into(),
        detail_boost: 0.5,
        multi_360hz_detail: 1.0,
        lfe_strength: 0.05,
        seat_of_pants: true,
        understeer_enabled: false,
        oversteer_enabled: false,
    }
}

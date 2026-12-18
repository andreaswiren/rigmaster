use crate::backend::paths;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

fn default_bpp() -> u32 {
    32
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DisplayInfo {
    pub device_name: String,
    pub adapter_name: String,
    pub friendly_name: String,
    #[serde(default)]
    pub connector: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
    #[serde(default = "default_bpp")]
    pub bits_per_pel: u32,
    #[serde(default)]
    pub orientation_deg: u32,
    pub is_primary: bool,
    pub is_surround_span: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DisplayProfile {
    pub name: String,
    pub expect_surround: bool,
    pub expected_displays: Vec<DisplayInfo>,
    pub saved_at: String,
}

#[derive(Clone, Debug)]
pub struct ComplianceCheckRow {
    pub label: String,
    pub expected: String,
    pub actual: String,
    pub passed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct DisplayComplianceReport {
    pub nvapi_present: bool,
    pub gpu_name: String,
    pub live_displays: Vec<DisplayInfo>,
    pub active_profile_name: Option<String>,
    pub saved_profiles: Vec<DisplayProfile>,
    pub surround_active: bool,
    pub compliant: bool,
    pub issues: Vec<String>,
    pub checks: Vec<ComplianceCheckRow>,
}

fn profiles_path() -> PathBuf {
    paths::app_data_dir().join("display-profiles.json")
}

pub fn load_display_profiles() -> Vec<DisplayProfile> {
    std::fs::read_to_string(profiles_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_display_profiles(profiles: &[DisplayProfile]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(profiles).map_err(|e| e.to_string())?;
    std::fs::write(profiles_path(), json).map_err(|e| e.to_string())
}

pub fn detect_nvapi() -> bool {
    #[cfg(windows)]
    {
        std::path::Path::new(r"C:\Windows\System32\nvapi64.dll").exists()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Queries Windows DisplayConfig (CCD) for real EDID monitor model names and physical connector types
/// keyed by GDI device name (`\\.\DISPLAY1`, etc.).
#[cfg(windows)]
fn query_edid_monitor_map() -> HashMap<String, (String, String)> {
    use windows::Win32::Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME,
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
        QueryDisplayConfig,
    };

    let mut map = HashMap::new();
    unsafe {
        let mut path_count = 0u32;
        let mut mode_count = 0u32;
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count).0 != 0 {
            return map;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
        .0 != 0
        {
            return map;
        }

        for p in &paths[..path_count as usize] {
            let mut src_name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: p.sourceInfo.adapterId,
                    id: p.sourceInfo.id,
                },
                ..Default::default()
            };
            if DisplayConfigGetDeviceInfo(&mut src_name.header) != 0 {
                continue;
            }
            let gdi = utf16_to_string(&src_name.viewGdiDeviceName);
            if gdi.is_empty() {
                continue;
            }

            let mut tgt_name = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: p.targetInfo.adapterId,
                    id: p.targetInfo.id,
                },
                ..Default::default()
            };
            let (edid_name, tech) = if DisplayConfigGetDeviceInfo(&mut tgt_name.header) == 0 {
                let n = utf16_to_string(&tgt_name.monitorFriendlyDeviceName);
                let c = format_output_tech(tgt_name.outputTechnology);
                (n, c)
            } else {
                (String::new(), format_output_tech(p.targetInfo.outputTechnology))
            };
            if !edid_name.is_empty() || !tech.is_empty() {
                map.insert(gdi, (edid_name, tech));
            }
        }
    }
    map
}

#[cfg(windows)]
fn format_output_tech(t: windows::Win32::Devices::Display::DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> String {
    match t.0 {
        5 => "HDMI".into(),
        10 | 11 => "DisplayPort".into(),
        4 => "DVI".into(),
        0 => "VGA".into(),
        15 => "Internal".into(),
        _ => "Digital".into(),
    }
}

/// Enumerates all active Windows displays with exact EDID monitor name, connector, virtual coordinates,
/// resolution, refresh rate, color depth, orientation, primary flag, and NVIDIA Surround detection.
pub fn enumerate_live_displays() -> (String, Vec<DisplayInfo>) {
    let mut displays = Vec::new();
    let mut gpu_name = String::from("NVIDIA GPU");

    #[cfg(windows)]
    unsafe {
        use windows::Win32::Graphics::Gdi::{
            DEVMODEW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_PRIMARY_DEVICE,
            DISPLAY_DEVICE_STATE_FLAGS, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_FLAGS,
            EnumDisplayDevicesW, EnumDisplaySettingsExW,
        };
        use windows::core::PCWSTR;

        let edid_map = query_edid_monitor_map();

        let mut dev_idx = 0u32;
        loop {
            let mut dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            if !EnumDisplayDevicesW(PCWSTR::null(), dev_idx, &mut dd, 0).as_bool() {
                break;
            }
            dev_idx += 1;

            if (dd.StateFlags & DISPLAY_DEVICE_ACTIVE) == DISPLAY_DEVICE_STATE_FLAGS(0) {
                continue;
            }

            let dev_name = utf16_to_string(&dd.DeviceName);
            let adapter = utf16_to_string(&dd.DeviceString);
            if adapter.to_lowercase().contains("nvidia") {
                gpu_name = adapter.clone();
            } else if gpu_name == "NVIDIA GPU" && !adapter.is_empty() {
                gpu_name = adapter.clone();
            }

            // Query monitor friendly name (prefer real EDID model name over "Generic PnP Monitor")
            let mut mon_dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let dev_w: Vec<u16> = dev_name.encode_utf16().chain(Some(0)).collect();
            let gdi_mon = if EnumDisplayDevicesW(PCWSTR(dev_w.as_ptr()), 0, &mut mon_dd, 0).as_bool() {
                utf16_to_string(&mon_dd.DeviceString)
            } else {
                String::new()
            };
            let (edid_name, connector) = edid_map
                .get(&dev_name)
                .cloned()
                .unwrap_or_else(|| (String::new(), "DisplayPort / HDMI".into()));
            let friendly = if !edid_name.is_empty() {
                edid_name
            } else if !gdi_mon.is_empty() {
                gdi_mon
            } else {
                dev_name.clone()
            };

            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if EnumDisplaySettingsExW(
                PCWSTR(dev_w.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut dm,
                ENUM_DISPLAY_SETTINGS_FLAGS(0),
            )
            .as_bool()
            {
                let w = dm.dmPelsWidth;
                let h = dm.dmPelsHeight;
                let hz = dm.dmDisplayFrequency;
                let bpp = if dm.dmBitsPerPel > 0 { dm.dmBitsPerPel } else { 32 };
                let orient_deg = match dm.Anonymous1.Anonymous2.dmDisplayOrientation.0 {
                    1 => 90,
                    2 => 180,
                    3 => 270,
                    _ => 0,
                };
                let pos = dm.Anonymous1.Anonymous2.dmPosition;
                let aspect = if h > 0 { w as f32 / h as f32 } else { 0.0 };
                let is_surround = aspect >= 3.2 || w >= 5760;

                displays.push(DisplayInfo {
                    device_name: dev_name,
                    adapter_name: adapter,
                    friendly_name: friendly,
                    connector,
                    x: pos.x,
                    y: pos.y,
                    width: w,
                    height: h,
                    refresh_hz: hz,
                    bits_per_pel: bpp,
                    orientation_deg: orient_deg,
                    is_primary: (dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE)
                        != DISPLAY_DEVICE_STATE_FLAGS(0),
                    is_surround_span: is_surround,
                });
            }
        }
    }

    displays.sort_by_key(|d| (d.x, d.y));
    (gpu_name, displays)
}

pub fn build_compliance_report(active_profile_name: Option<&str>) -> DisplayComplianceReport {
    let nvapi_present = detect_nvapi();
    let (gpu_name, live_displays) = enumerate_live_displays();
    let mut saved_profiles = load_display_profiles();

    // Auto-seed a baseline profile from current detected monitors on first run so compliance works immediately
    if saved_profiles.is_empty() && !live_displays.is_empty() {
        let surround = live_displays.iter().any(|d| d.is_surround_span);
        let default_name = if surround { "Triple Surround" } else { "Current Rig Baseline" };
        saved_profiles.push(DisplayProfile {
            name: default_name.into(),
            expect_surround: surround,
            expected_displays: live_displays.clone(),
            saved_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        });
        let _ = save_display_profiles(&saved_profiles);
    }

    let surround_active = live_displays.iter().any(|d| d.is_surround_span);
    let target_profile = active_profile_name
        .and_then(|name| saved_profiles.iter().find(|p| p.name == name))
        .or_else(|| saved_profiles.first());

    let mut issues = Vec::new();
    let mut checks = Vec::new();
    let active_name = target_profile.map(|p| p.name.clone());

    if let Some(prof) = target_profile {
        // 1. Surround / Topology Mode check
        let mode_ok = prof.expect_surround == surround_active;
        checks.push(ComplianceCheckRow {
            label: "Topology Mode".into(),
            expected: if prof.expect_surround {
                "NVIDIA Surround Span".into()
            } else {
                "Standard / Extended".into()
            },
            actual: if surround_active {
                "NVIDIA Surround Span".into()
            } else {
                "Standard / Extended".into()
            },
            passed: mode_ok,
        });
        if prof.expect_surround && !surround_active {
            issues.push("NVIDIA Surround span is NOT active (expected Surround enabled)".into());
        } else if !prof.expect_surround && surround_active {
            issues.push("NVIDIA Surround span is active (expected Standard/Extended)".into());
        }

        // 2. Display Count check
        let count_ok = live_displays.len() == prof.expected_displays.len();
        checks.push(ComplianceCheckRow {
            label: "Active Monitor Count".into(),
            expected: format!("{} display(s)", prof.expected_displays.len()),
            actual: format!("{} display(s)", live_displays.len()),
            passed: count_ok,
        });
        if !count_ok {
            issues.push(format!(
                "Display count mismatch: detected {}, expected {}",
                live_displays.len(),
                prof.expected_displays.len()
            ));
        }

        // 3. Per-Monitor Resolution, Refresh Rate, Position/Primary, Color Depth checks
        for (idx, exp) in prof.expected_displays.iter().enumerate() {
            let tag = format!("D{} ({})", idx + 1, short_dev(&exp.device_name));
            if let Some(live) = live_displays
                .iter()
                .find(|d| d.device_name == exp.device_name)
                .or_else(|| live_displays.iter().find(|d| d.x == exp.x && d.y == exp.y))
            {
                let res_ok = live.width == exp.width && live.height == exp.height;
                checks.push(ComplianceCheckRow {
                    label: format!("{tag} Resolution"),
                    expected: format!("{} × {}", exp.width, exp.height),
                    actual: format!("{} × {}", live.width, live.height),
                    passed: res_ok,
                });
                if !res_ok {
                    issues.push(format!(
                        "{}: resolution {}×{} (expected {}×{})",
                        live.device_name, live.width, live.height, exp.width, exp.height
                    ));
                }

                let hz_ok = live.refresh_hz == exp.refresh_hz;
                checks.push(ComplianceCheckRow {
                    label: format!("{tag} Refresh Rate"),
                    expected: format!("{} Hz", exp.refresh_hz),
                    actual: format!("{} Hz", live.refresh_hz),
                    passed: hz_ok,
                });
                if !hz_ok {
                    issues.push(format!(
                        "{}: refresh {} Hz (expected {} Hz)",
                        live.device_name, live.refresh_hz, exp.refresh_hz
                    ));
                }

                let pos_ok = live.x == exp.x && live.y == exp.y && live.is_primary == exp.is_primary;
                checks.push(ComplianceCheckRow {
                    label: format!("{tag} Layout & Primary"),
                    expected: format!(
                        "({}, {}){}",
                        exp.x,
                        exp.y,
                        if exp.is_primary { " · Primary ★" } else { "" }
                    ),
                    actual: format!(
                        "({}, {}){}",
                        live.x,
                        live.y,
                        if live.is_primary { " · Primary ★" } else { "" }
                    ),
                    passed: pos_ok,
                });
                if !pos_ok {
                    issues.push(format!(
                        "{}: position ({},{}) primary={} (expected ({},{}) primary={})",
                        live.device_name, live.x, live.y, live.is_primary, exp.x, exp.y, exp.is_primary
                    ));
                }

                let bpp_ok = live.bits_per_pel == exp.bits_per_pel && live.orientation_deg == exp.orientation_deg;
                checks.push(ComplianceCheckRow {
                    label: format!("{tag} Color & Orientation"),
                    expected: format!("{}-bit · {}°", exp.bits_per_pel, exp.orientation_deg),
                    actual: format!("{}-bit · {}°", live.bits_per_pel, live.orientation_deg),
                    passed: bpp_ok,
                });
                if !bpp_ok {
                    issues.push(format!(
                        "{}: {}-bit {}° (expected {}-bit {}°)",
                        live.device_name,
                        live.bits_per_pel,
                        live.orientation_deg,
                        exp.bits_per_pel,
                        exp.orientation_deg
                    ));
                }
            } else {
                checks.push(ComplianceCheckRow {
                    label: format!("{tag} Presence"),
                    expected: format!("{}×{} @ {} Hz", exp.width, exp.height, exp.refresh_hz),
                    actual: "NOT DETECTED".into(),
                    passed: false,
                });
                issues.push(format!(
                    "Expected display {} ({}×{} @ {} Hz) not detected",
                    exp.device_name, exp.width, exp.height, exp.refresh_hz
                ));
            }
        }
    }

    DisplayComplianceReport {
        nvapi_present,
        gpu_name,
        live_displays,
        active_profile_name: active_name,
        saved_profiles,
        surround_active,
        compliant: issues.is_empty(),
        issues,
        checks,
    }
}

pub fn save_current_as_profile(name: &str) -> Result<DisplayProfile, String> {
    let (_, live) = enumerate_live_displays();
    let surround = live.iter().any(|d| d.is_surround_span);
    let profile = DisplayProfile {
        name: name.to_string(),
        expect_surround: surround,
        expected_displays: live,
        saved_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
    };
    let mut all = load_display_profiles();
    if let Some(existing) = all.iter_mut().find(|p| p.name == name) {
        *existing = profile.clone();
    } else {
        all.push(profile.clone());
    }
    save_display_profiles(&all)?;
    Ok(profile)
}

pub fn delete_display_profile(name: &str) -> Result<String, String> {
    let mut all = load_display_profiles();
    if all.len() <= 1 {
        return Err("Cannot delete the last remaining display profile".into());
    }
    let before = all.len();
    all.retain(|p| p.name != name);
    if all.len() == before {
        return Err(format!("Profile '{name}' not found"));
    }
    save_display_profiles(&all)?;
    Ok(format!("Deleted display profile '{name}'"))
}

/// Re-applies resolution, position, and refresh rate for all displays in the named profile
/// using Windows `ChangeDisplaySettingsExW` (`CDS_UPDATEREGISTRY | CDS_NORESET` + final flush).
pub fn apply_display_profile(profile: &DisplayProfile) -> Result<String, String> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Graphics::Gdi::{
            CDS_NORESET, CDS_SET_PRIMARY, CDS_UPDATEREGISTRY, ChangeDisplaySettingsExW,
            DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, DM_PELSWIDTH, DM_PELSHEIGHT,
            DM_POSITION, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_FLAGS,
            EnumDisplaySettingsExW,
        };
        use windows::core::PCWSTR;

        let mut applied = 0usize;
        for disp in &profile.expected_displays {
            let dev_w: Vec<u16> = disp.device_name.encode_utf16().chain(Some(0)).collect();
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if !EnumDisplaySettingsExW(
                PCWSTR(dev_w.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut dm,
                ENUM_DISPLAY_SETTINGS_FLAGS(0),
            )
            .as_bool()
            {
                continue;
            }
            dm.dmPelsWidth = disp.width;
            dm.dmPelsHeight = disp.height;
            dm.dmDisplayFrequency = disp.refresh_hz;
            dm.Anonymous1.Anonymous2.dmPosition.x = disp.x;
            dm.Anonymous1.Anonymous2.dmPosition.y = disp.y;
            dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_POSITION;

            let mut flags = CDS_UPDATEREGISTRY | CDS_NORESET;
            if disp.is_primary {
                flags |= CDS_SET_PRIMARY;
            }
            let rc = ChangeDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), Some(&dm), None, flags, None);
            if rc == DISP_CHANGE_SUCCESSFUL {
                applied += 1;
            }
        }
        // Commit staged changes atomically
        let commit = ChangeDisplaySettingsExW(PCWSTR::null(), None, None, Default::default(), None);
        if commit == DISP_CHANGE_SUCCESSFUL {
            Ok(format!("Applied '{}' ({applied} displays committed)", profile.name))
        } else {
            Err(format!("Windows display commit returned code {}", commit.0))
        }
    }
    #[cfg(not(windows))]
    {
        Ok(format!("Simulated apply of '{}'", profile.name))
    }
}

pub fn short_dev(dev: &str) -> &str {
    dev.trim_start_matches(r"\\.\")
}

#[cfg(windows)]
fn utf16_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

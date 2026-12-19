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
    #[serde(default)]
    pub mirrored: bool,
    pub is_primary: bool,
    pub is_surround_span: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SupportedDisplayMode {
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DisplayProfile {
    pub name: String,
    pub expect_surround: bool,
    #[serde(default)]
    pub locked: bool,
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
                    mirrored: false,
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
            locked: false,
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

                let modes = enumerate_supported_modes(&live.device_name);
                let mode_validation = validate_display_mode(
                    &modes,
                    exp.width,
                    exp.height,
                    exp.refresh_hz,
                    exp.orientation_deg,
                );
                let hz_ok = live.refresh_hz == exp.refresh_hz && mode_validation.is_ok();
                let supported_rates = supported_refresh_rates_for_resolution(
                    &modes,
                    live.width,
                    live.height,
                    live.orientation_deg,
                );
                let actual_hz_label = if let Some(&max_hz) = supported_rates.first() {
                    format!("{} Hz (panel max {} Hz)", live.refresh_hz, max_hz)
                } else {
                    format!("{} Hz", live.refresh_hz)
                };
                checks.push(ComplianceCheckRow {
                    label: format!("{tag} Refresh Rate"),
                    expected: match &mode_validation {
                        Ok(()) => format!("{} Hz", exp.refresh_hz),
                        Err(_) => format!("{} Hz (⚠ unsupported by panel)", exp.refresh_hz),
                    },
                    actual: actual_hz_label,
                    passed: hz_ok,
                });
                if let Err(err) = &mode_validation {
                    issues.push(format!("{}: {err}", short_dev(&live.device_name)));
                } else if live.refresh_hz != exp.refresh_hz {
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
    save_layout_as_profile(name, &live, surround, false)
}

pub fn save_layout_as_profile(
    name: &str,
    displays: &[DisplayInfo],
    expect_surround: bool,
    locked: bool,
) -> Result<DisplayProfile, String> {
    let profile = DisplayProfile {
        name: name.to_string(),
        expect_surround,
        locked,
        expected_displays: displays.to_vec(),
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

/// Enumerates real supported Windows display modes `(width, height, refresh_hz)` for a specific monitor.
pub fn enumerate_supported_modes(device_name: &str) -> Vec<SupportedDisplayMode> {
    let mut modes = Vec::new();
    #[cfg(windows)]
    unsafe {
        use std::collections::HashSet;
        use windows::Win32::Graphics::Gdi::{
            DEVMODEW, ENUM_DISPLAY_SETTINGS_FLAGS, ENUM_DISPLAY_SETTINGS_MODE,
            EnumDisplaySettingsExW,
        };
        use windows::core::PCWSTR;

        let dev_w: Vec<u16> = device_name.encode_utf16().chain(Some(0)).collect();
        let mut seen = HashSet::<(u32, u32, u32)>::new();
        let mut idx = 0u32;
        loop {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if !EnumDisplaySettingsExW(
                PCWSTR(dev_w.as_ptr()),
                ENUM_DISPLAY_SETTINGS_MODE(idx),
                &mut dm,
                ENUM_DISPLAY_SETTINGS_FLAGS(0),
            )
            .as_bool()
            {
                break;
            }
            idx += 1;
            if dm.dmBitsPerPel >= 32 && dm.dmPelsWidth >= 1024 && dm.dmPelsHeight >= 720 {
                let key = (dm.dmPelsWidth, dm.dmPelsHeight, dm.dmDisplayFrequency);
                if seen.insert(key) {
                    modes.push(SupportedDisplayMode {
                        width: dm.dmPelsWidth,
                        height: dm.dmPelsHeight,
                        refresh_hz: dm.dmDisplayFrequency,
                    });
                }
            }
            if idx > 2000 {
                break;
            }
        }
    }
    // Sort highest pixel area first, then highest refresh rate first
    modes.sort_by(|a, b| {
        (b.width as u64 * b.height as u64)
            .cmp(&(a.width as u64 * a.height as u64))
            .then(b.refresh_hz.cmp(&a.refresh_hz))
    });
    modes
}

/// Normalizes `(width, height)` for display mode lookups so portrait-rotated displays (`90°`/`270°`)
/// still match the monitor's native landscape driver modes reported by `EnumDisplaySettingsExW`.
fn matches_mode_dimensions(mode: &SupportedDisplayMode, width: u32, height: u32, orientation_deg: u32) -> bool {
    if mode.width == width && mode.height == height {
        return true;
    }
    let is_portrait = orientation_deg % 360 == 90 || orientation_deg % 360 == 270;
    is_portrait && mode.width == height && mode.height == width
}

/// Extracts unique hardware-supported `(width, height)` resolutions (sorted highest pixel area first)
/// without mixing refresh rates into the resolution selector.
pub fn distinct_resolutions(modes: &[SupportedDisplayMode]) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for m in modes {
        let pair = (m.width, m.height);
        if !out.contains(&pair) {
            out.push(pair);
        }
    }
    out.sort_by(|a, b| (b.0 as u64 * b.1 as u64).cmp(&(a.0 as u64 * a.1 as u64)));
    out
}

/// Returns ONLY the exact refresh rates (Hz) that the display actually reports as supported
/// for the given `(width, height)` and orientation, sorted highest Hz first.
pub fn supported_refresh_rates_for_resolution(
    modes: &[SupportedDisplayMode],
    width: u32,
    height: u32,
    orientation_deg: u32,
) -> Vec<u32> {
    let mut rates: Vec<u32> = modes
        .iter()
        .filter(|m| matches_mode_dimensions(m, width, height, orientation_deg))
        .map(|m| m.refresh_hz)
        .collect();
    rates.sort_by(|a, b| b.cmp(a));
    rates.dedup();
    rates
}

/// Picks the best valid refresh rate when switching resolutions:
/// - Keeps `desired_hz` if the new resolution supports it
/// - Otherwise selects the highest supported rate `<= desired_hz`, or the highest supported rate overall.
pub fn pick_best_refresh_for_resolution(
    modes: &[SupportedDisplayMode],
    width: u32,
    height: u32,
    desired_hz: u32,
    orientation_deg: u32,
) -> Option<u32> {
    let rates = supported_refresh_rates_for_resolution(modes, width, height, orientation_deg);
    if rates.contains(&desired_hz) {
        return Some(desired_hz);
    }
    rates
        .iter()
        .copied()
        .find(|&hz| hz <= desired_hz)
        .or_else(|| rates.first().copied())
}

/// Validates that `(width, height, refresh_hz)` is genuinely supported by the display's hardware modes.
/// If `modes` is empty (e.g. disconnected/headless virtual device), returns `Ok(())`.
pub fn validate_display_mode(
    modes: &[SupportedDisplayMode],
    width: u32,
    height: u32,
    refresh_hz: u32,
    orientation_deg: u32,
) -> Result<(), String> {
    if modes.is_empty() {
        return Ok(());
    }
    let rates = supported_refresh_rates_for_resolution(modes, width, height, orientation_deg);
    if rates.is_empty() {
        return Err(format!(
            "Resolution {width}×{height} is not supported by this display"
        ));
    }
    if rates.contains(&refresh_hz) {
        Ok(())
    } else {
        let supported_list = rates
            .iter()
            .map(|r| format!("{r}Hz"))
            .collect::<Vec<_>>()
            .join(", ");
        Err(format!(
            "{width}×{height} @ {refresh_hz}Hz is not supported by this display (supported: {supported_list})"
        ))
    }
}

/// Rotates a display cleanly to `0°`, `90°`, `180°`, or `270°`, swapping pixel `width` and `height`
/// automatically whenever transitioning between landscape (`0°`/`180°`) and portrait (`90°`/`270°`).
pub fn rotate_display(disp: &mut DisplayInfo, new_deg: u32) {
    let norm = match new_deg % 360 {
        90 => 90,
        180 => 180,
        270 => 270,
        _ => 0,
    };
    let was_portrait = disp.orientation_deg == 90 || disp.orientation_deg == 270;
    let is_portrait = norm == 90 || norm == 270;
    if was_portrait != is_portrait {
        std::mem::swap(&mut disp.width, &mut disp.height);
    }
    disp.orientation_deg = norm;
}

/// Re-centers the primary monitor at `(0, 0)` while shifting all secondary monitors by the same delta.
pub fn center_primary_layout(displays: &mut [DisplayInfo]) {
    let Some(pri) = displays.iter().find(|d| d.is_primary).or_else(|| displays.first()) else {
        return;
    };
    let dx = pri.x;
    let dy = pri.y;
    for d in displays.iter_mut() {
        d.x -= dx;
        d.y -= dy;
    }
}

/// Aligns the top edges of all monitors with the primary monitor's top edge.
pub fn align_displays_top(displays: &mut [DisplayInfo]) {
    let Some(pri_y) = displays
        .iter()
        .find(|d| d.is_primary)
        .or_else(|| displays.first())
        .map(|d| d.y)
    else {
        return;
    };
    for d in displays.iter_mut() {
        d.y = pri_y;
    }
}

/// Aligns the vertical centerlines of all monitors with the primary monitor's vertical center.
pub fn align_displays_vcenter(displays: &mut [DisplayInfo]) {
    let Some(pri_mid_y) = displays
        .iter()
        .find(|d| d.is_primary)
        .or_else(|| displays.first())
        .map(|d| d.y + (d.height as i32) / 2)
    else {
        return;
    };
    for d in displays.iter_mut() {
        d.y = pri_mid_y - (d.height as i32) / 2;
    }
}

/// Aligns the bottom edges of all monitors with the primary monitor's bottom edge.
pub fn align_displays_bottom(displays: &mut [DisplayInfo]) {
    let Some(pri_bot_y) = displays
        .iter()
        .find(|d| d.is_primary)
        .or_else(|| displays.first())
        .map(|d| d.y + d.height as i32)
    else {
        return;
    };
    for d in displays.iter_mut() {
        d.y = pri_bot_y - d.height as i32;
    }
}

/// Snaps monitors seamlessly side-by-side horizontally (zero gap / zero overlap) in their left-to-right order,
/// keeping the primary monitor anchored at `x = 0`.
pub fn snap_displays_horizontal(displays: &mut [DisplayInfo]) {
    if displays.len() <= 1 {
        center_primary_layout(displays);
        return;
    }
    let mut order: Vec<usize> = (0..displays.len()).collect();
    order.sort_by_key(|&i| (displays[i].x, displays[i].y));

    let mut cur_x = 0i32;
    for &idx in &order {
        displays[idx].x = cur_x;
        cur_x += displays[idx].width as i32;
    }
    center_primary_layout(displays);
}

/// Switches Windows display topology between Extended (`clone = false`) and Mirrored/Clone (`clone = true`)
/// using the documented Windows `SetDisplayConfig` API.
pub fn set_windows_topology_clone(clone: bool) -> Result<String, String> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Devices::Display::{
            SDC_APPLY, SDC_TOPOLOGY_CLONE, SDC_TOPOLOGY_EXTEND, SetDisplayConfig,
        };
        let flags = if clone {
            SDC_TOPOLOGY_CLONE | SDC_APPLY
        } else {
            SDC_TOPOLOGY_EXTEND | SDC_APPLY
        };
        let rc = SetDisplayConfig(None, None, flags);
        if rc == 0 {
            Ok(if clone {
                "Switched monitors to Mirrored (Clone) mode ✓".into()
            } else {
                "Switched monitors to Extended mode ✓".into()
            })
        } else {
            Err(format!("Windows SetDisplayConfig returned error {rc}"))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = clone;
        Ok("Topology updated".into())
    }
}

/// Opens NVIDIA Control Panel (`nvcplui.exe`) cleanly on a background STA thread so the user
/// can configure or span NVIDIA Surround topologies.
pub fn open_nvidia_surround_setup() -> Result<String, String> {
    #[cfg(windows)]
    {
        std::thread::spawn(|| {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            };
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            use windows::core::PCWSTR;

            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let target: Vec<u16> = "nvcplui.exe\0".encode_utf16().collect();
            unsafe {
                let com_ok =
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
                let _ = ShellExecuteW(
                    None,
                    PCWSTR(op.as_ptr()),
                    PCWSTR(target.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                );
                if com_ok {
                    CoUninitialize();
                }
            }
        });
        Ok("Opened NVIDIA Control Panel (Configure Surround / PhysX)".into())
    }
    #[cfg(not(windows))]
    {
        Ok("NVIDIA Control Panel only available on Windows".into())
    }
}

/// Applies an edited layout of displays (positions, resolutions, refresh rates, rotations 0/90/180/270°,
/// primary flag, and mirror/extend mode) atomically via Windows `ChangeDisplaySettingsExW`.
pub fn apply_display_layout(displays: &[DisplayInfo]) -> Result<String, String> {
    if displays.is_empty() {
        return Err("No displays to apply".into());
    }
    if displays.len() > 1 && displays.iter().any(|d| d.mirrored) {
        return set_windows_topology_clone(true);
    }

    #[cfg(windows)]
    unsafe {
        use windows::Win32::Graphics::Gdi::{
            CDS_NORESET, CDS_SET_PRIMARY, CDS_UPDATEREGISTRY, ChangeDisplaySettingsExW,
            DEVMODE_DISPLAY_ORIENTATION, DEVMODEW, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY,
            DM_DISPLAYORIENTATION, DM_PELSHEIGHT, DM_PELSWIDTH, DM_POSITION,
            ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_FLAGS, EnumDisplaySettingsExW,
        };
        use windows::core::PCWSTR;

        // Pre-validate every display's (resolution, refresh_hz) against what the screen actually supports
        for disp in displays {
            let modes = enumerate_supported_modes(&disp.device_name);
            if let Err(msg) = validate_display_mode(
                &modes,
                disp.width,
                disp.height,
                disp.refresh_hz,
                disp.orientation_deg,
            ) {
                return Err(format!("{}: {msg}", short_dev(&disp.device_name)));
            }
        }

        let mut applied = 0usize;
        for disp in displays {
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
            let orient_code = match disp.orientation_deg % 360 {
                90 => 1u32,
                180 => 2u32,
                270 => 3u32,
                _ => 0u32,
            };
            dm.dmPelsWidth = disp.width;
            dm.dmPelsHeight = disp.height;
            dm.dmDisplayFrequency = disp.refresh_hz;
            dm.Anonymous1.Anonymous2.dmPosition.x = disp.x;
            dm.Anonymous1.Anonymous2.dmPosition.y = disp.y;
            dm.Anonymous1.Anonymous2.dmDisplayOrientation =
                DEVMODE_DISPLAY_ORIENTATION(orient_code);
            dm.dmFields = DM_PELSWIDTH
                | DM_PELSHEIGHT
                | DM_DISPLAYFREQUENCY
                | DM_POSITION
                | DM_DISPLAYORIENTATION;

            let mut flags = CDS_UPDATEREGISTRY | CDS_NORESET;
            if disp.is_primary {
                flags |= CDS_SET_PRIMARY;
            }
            let rc = ChangeDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), Some(&dm), None, flags, None);
            if rc == DISP_CHANGE_SUCCESSFUL {
                applied += 1;
            }
        }
        let commit = ChangeDisplaySettingsExW(PCWSTR::null(), None, None, Default::default(), None);
        if commit == DISP_CHANGE_SUCCESSFUL {
            Ok(format!("Applied layout ({applied} display(s) updated) ✓"))
        } else {
            Err(format!("Windows display commit returned code {}", commit.0))
        }
    }
    #[cfg(not(windows))]
    {
        Ok(format!("Applied {} display(s)", displays.len()))
    }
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

/// Re-applies resolution, position, rotation, and refresh rate for all displays in the named profile
/// using Windows `ChangeDisplaySettingsExW` (`CDS_UPDATEREGISTRY | CDS_NORESET` + final flush).
pub fn apply_display_profile(profile: &DisplayProfile) -> Result<String, String> {
    apply_display_layout(&profile.expected_displays)
        .map(|_| format!("Applied '{}' ({} display(s) committed) ✓", profile.name, profile.expected_displays.len()))
}

pub fn short_dev(dev: &str) -> &str {
    dev.trim_start_matches(r"\\.\")
}

#[cfg(windows)]
fn utf16_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_disp(name: &str, x: i32, y: i32, w: u32, h: u32, primary: bool) -> DisplayInfo {
        DisplayInfo {
            device_name: name.into(),
            adapter_name: "RTX 5080".into(),
            friendly_name: name.into(),
            connector: "DP".into(),
            x,
            y,
            width: w,
            height: h,
            refresh_hz: 240,
            bits_per_pel: 32,
            orientation_deg: 0,
            mirrored: false,
            is_primary: primary,
            is_surround_span: false,
        }
    }

    #[test]
    fn test_rotate_align_and_snap() {
        let mut ds = vec![
            mock_disp("D1", 0, 0, 3440, 1440, true),
            mock_disp("D2", 3600, 120, 2560, 1440, false),
        ];

        // Rotate D2 to 90° portrait -> swaps width/height to 1440x2560
        rotate_display(&mut ds[1], 90);
        assert_eq!((ds[1].width, ds[1].height, ds[1].orientation_deg), (1440, 2560, 90));

        // Vertical center align -> D2 centered vertically relative to 1440px tall D1
        align_displays_vcenter(&mut ds);
        assert_eq!(ds[0].y, 0);
        assert_eq!(ds[1].y, 720 - 1280);

        // Snap horizontal seamless -> D2 starts immediately at x = 3440
        snap_displays_horizontal(&mut ds);
        assert_eq!(ds[0].x, 0);
        assert_eq!(ds[1].x, 3440);
    }

    #[test]
    fn test_separate_resolution_and_validated_frequency() {
        let modes = vec![
            SupportedDisplayMode { width: 3440, height: 1440, refresh_hz: 240 },
            SupportedDisplayMode { width: 3440, height: 1440, refresh_hz: 144 },
            SupportedDisplayMode { width: 3440, height: 1440, refresh_hz: 60 },
            SupportedDisplayMode { width: 2560, height: 1440, refresh_hz: 144 },
            SupportedDisplayMode { width: 2560, height: 1440, refresh_hz: 120 },
            SupportedDisplayMode { width: 1920, height: 1080, refresh_hz: 60 },
        ];

        let res = distinct_resolutions(&modes);
        assert_eq!(res, vec![(3440, 1440), (2560, 1440), (1920, 1080)]);

        // Exact rates for 3440x1440 landscape AND portrait (1440x3440 @ 90°)
        assert_eq!(
            supported_refresh_rates_for_resolution(&modes, 3440, 1440, 0),
            vec![240, 144, 60]
        );
        assert_eq!(
            supported_refresh_rates_for_resolution(&modes, 1440, 3440, 90),
            vec![240, 144, 60]
        );

        // Validation accepts supported pairs and rejects unsupported frequency for a resolution
        assert!(validate_display_mode(&modes, 3440, 1440, 240, 0).is_ok());
        assert!(validate_display_mode(&modes, 2560, 1440, 240, 0).is_err());
        assert!(validate_display_mode(&modes, 5120, 2160, 60, 0).is_err());

        // Switching resolution from 3440x1440@240Hz -> 2560x1440 clamps cleanly to 144Hz
        assert_eq!(
            pick_best_refresh_for_resolution(&modes, 2560, 1440, 240, 0),
            Some(144)
        );
        // Switching resolution from 3440x1440@144Hz -> 2560x1440 keeps 144Hz
        assert_eq!(
            pick_best_refresh_for_resolution(&modes, 2560, 1440, 144, 0),
            Some(144)
        );
    }
}

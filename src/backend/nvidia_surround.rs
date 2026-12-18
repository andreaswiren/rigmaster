use crate::backend::paths;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DisplayInfo {
    pub device_name: String,
    pub adapter_name: String,
    pub friendly_name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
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

/// Enumerates all active Windows displays with exact virtual coordinates, resolution,
/// refresh rate, primary flag, and detects NVIDIA Surround spans (aspect ratio >= 3.2:1).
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

            // Query monitor friendly name attached to this display output
            let mut mon_dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let dev_w: Vec<u16> = dev_name.encode_utf16().chain(Some(0)).collect();
            let friendly = if EnumDisplayDevicesW(PCWSTR(dev_w.as_ptr()), 0, &mut mon_dd, 0).as_bool() {
                let s = utf16_to_string(&mon_dd.DeviceString);
                if s.is_empty() { dev_name.clone() } else { s }
            } else {
                dev_name.clone()
            };

            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if EnumDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm, ENUM_DISPLAY_SETTINGS_FLAGS(0)).as_bool() {
                let w = dm.dmPelsWidth;
                let h = dm.dmPelsHeight;
                let hz = dm.dmDisplayFrequency;
                let pos = dm.Anonymous1.Anonymous2.dmPosition;
                let aspect = if h > 0 { w as f32 / h as f32 } else { 0.0 };
                let is_surround = aspect >= 3.2 || w >= 5760;

                displays.push(DisplayInfo {
                    device_name: dev_name,
                    adapter_name: adapter,
                    friendly_name: friendly,
                    x: pos.x,
                    y: pos.y,
                    width: w,
                    height: h,
                    refresh_hz: hz,
                    is_primary: (dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != DISPLAY_DEVICE_STATE_FLAGS(0),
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
    let active_name = target_profile.map(|p| p.name.clone());

    if let Some(prof) = target_profile {
        if prof.expect_surround && !surround_active {
            issues.push("NVIDIA Surround span is NOT active (expected Surround enabled)".into());
        }
        if live_displays.len() != prof.expected_displays.len() {
            issues.push(format!(
                "Display count mismatch: detected {}, expected {}",
                live_displays.len(),
                prof.expected_displays.len()
            ));
        }
        for exp in &prof.expected_displays {
            if let Some(live) = live_displays
                .iter()
                .find(|d| d.device_name == exp.device_name)
                .or_else(|| live_displays.iter().find(|d| d.x == exp.x && d.y == exp.y))
            {
                if live.width != exp.width || live.height != exp.height {
                    issues.push(format!(
                        "{}: resolution {}x{} (expected {}x{})",
                        live.device_name, live.width, live.height, exp.width, exp.height
                    ));
                }
                if live.refresh_hz != exp.refresh_hz {
                    issues.push(format!(
                        "{}: refresh {}Hz (expected {}Hz)",
                        live.device_name, live.refresh_hz, exp.refresh_hz
                    ));
                }
            } else {
                issues.push(format!(
                    "Expected display {} ({}x{} @ {}Hz) not detected",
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
            if !EnumDisplaySettingsExW(PCWSTR(dev_w.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm, ENUM_DISPLAY_SETTINGS_FLAGS(0)).as_bool() {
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

#[cfg(windows)]
fn utf16_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

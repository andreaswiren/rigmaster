use serde::{Deserialize, Serialize};
use std::path::Path;

/// Display output mode for a Game Profile or one-click launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DisplayOutputMode {
    #[default]
    FlatScreen,
    Vr,
}

impl DisplayOutputMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::FlatScreen => "Normal Display",
            Self::Vr => "VR Mode",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::FlatScreen => "🖥 Flat",
            Self::Vr => "🥽 VR",
        }
    }
}

/// Preferred VR runtime for VR-mode game profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VrRuntimePref {
    #[default]
    Auto,
    OpenXr,
    OpenVr,
    Oculus,
    SteamVr,
}

impl VrRuntimePref {
    pub fn all() -> &'static [VrRuntimePref] {
        &[
            Self::Auto,
            Self::OpenXr,
            Self::OpenVr,
            Self::Oculus,
            Self::SteamVr,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::OpenXr => "OpenXR",
            Self::OpenVr => "OpenVR",
            Self::Oculus => "Oculus / Meta",
            Self::SteamVr => "SteamVR",
        }
    }
}

/// Purely informational snapshot of connected VR headsets and installed VR runtimes
/// (OpenXR, OpenVR, SteamVR). Intentionally NEVER treated as a compliance drift or Check+Fix error.
#[derive(Clone, Debug, Default)]
pub struct VrEnvironmentSnapshot {
    pub headset_connected: bool,
    pub headset_name: Option<String>,
    pub headset_source: String,
    pub openxr_available: bool,
    pub openxr_runtime_name: String,
    pub openxr_runtime_path: String,
    pub openvr_available: bool,
    pub openvr_path: String,
    pub steamvr_available: bool,
    pub steamvr_running: bool,
    pub steamvr_path: String,
}

/// Detects connected VR headsets and available OpenXR / OpenVR / SteamVR runtimes on Windows.
/// Informational only — not all runtimes are expected to be installed.
pub fn scan_vr_environment() -> VrEnvironmentSnapshot {
    let mut snap = VrEnvironmentSnapshot {
        headset_source: "None".into(),
        ..Default::default()
    };

    #[cfg(windows)]
    {
        // 1. OpenXR active runtime via HKLM\SOFTWARE\Khronos\OpenXR\1 -> ActiveRuntime
        if let Some(rt_path) = read_openxr_active_runtime() {
            if Path::new(&rt_path).exists() {
                snap.openxr_available = true;
                snap.openxr_runtime_name = classify_openxr_runtime(&rt_path);
                snap.openxr_runtime_path = rt_path;
            }
        }

        // 2. OpenVR & SteamVR via %LOCALAPPDATA%\openvr\openvrpaths.vrpath and Steam libraries
        if let Some(ov_path) = detect_openvr_runtime_path() {
            snap.openvr_available = true;
            snap.openvr_path = ov_path;
        }
        if let Some(svr_path) = detect_steamvr_exe() {
            snap.steamvr_available = true;
            snap.steamvr_path = svr_path;
            if !snap.openvr_available {
                snap.openvr_available = true;
                snap.openvr_path = snap.steamvr_path.clone();
            }
        }

        // 3. Running VR runtimes / streamers + live USB HID headset VID probe
        let (steamvr_up, proc_headset) = detect_running_vr_daemons();
        snap.steamvr_running = steamvr_up;

        if let Some((name, src)) = detect_usb_vr_headset() {
            snap.headset_connected = true;
            snap.headset_name = Some(name);
            snap.headset_source = src;
        } else if let Some((name, src)) = proc_headset {
            snap.headset_connected = true;
            snap.headset_name = Some(name);
            snap.headset_source = src;
        }
    }

    snap
}

pub fn classify_openxr_runtime(path: &str) -> String {
    let lc = path.to_lowercase();
    if lc.contains("virtualdesktop") || lc.contains("vdxr") {
        "VirtualDesktopXR".into()
    } else if lc.contains("steamvr") || lc.contains("steamxr") {
        "SteamVR OpenXR".into()
    } else if lc.contains("oculus") || lc.contains("meta") {
        "Meta / Oculus OpenXR".into()
    } else if lc.contains("pimax") {
        "PimaxXR".into()
    } else if lc.contains("varjo") {
        "Varjo OpenXR".into()
    } else if lc.contains("mixedreality") || lc.contains("wmr") {
        "Windows Mixed Reality".into()
    } else if lc.contains("vive") || lc.contains("htc") {
        "VIVE OpenXR".into()
    } else {
        Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "OpenXR Runtime".into())
    }
}

#[cfg(windows)]
fn read_openxr_active_runtime() -> Option<String> {
    use windows::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::PCWSTR;

    let sub: Vec<u16> = "SOFTWARE\\Khronos\\OpenXR\\1\0".encode_utf16().collect();
    let val: Vec<u16> = "ActiveRuntime\0".encode_utf16().collect();
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(sub.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut cb = (buf.len() * 2) as u32;
        let ok = RegGetValueW(
            hkey,
            PCWSTR::null(),
            PCWSTR(val.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut cb),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if !ok {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    }
}

#[cfg(windows)]
fn detect_openvr_runtime_path() -> Option<String> {
    let local = std::env::var("LOCALAPPDATA").ok()?;
    let vrpath = Path::new(&local).join("openvr").join("openvrpaths.vrpath");
    let raw = std::fs::read_to_string(&vrpath).ok()?;
    let doc: serde_json::Value = serde_json::from_str(&raw).ok()?;
    if let Some(arr) = doc.get("runtime").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(p) = item.as_str() {
                if Path::new(p).exists() {
                    return Some(p.to_string());
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn detect_steamvr_exe() -> Option<String> {
    let mut candidates = vec![
        r"C:\Program Files (x86)\Steam\steamapps\common\SteamVR\bin\win64\vrserver.exe".to_string(),
        r"C:\Program Files\Steam\steamapps\common\SteamVR\bin\win64\vrserver.exe".to_string(),
    ];
    for vdf in [
        r"C:\Program Files (x86)\Steam\steamapps\libraryfolders.vdf",
        r"C:\Program Files\Steam\steamapps\libraryfolders.vdf",
    ] {
        if let Ok(text) = std::fs::read_to_string(vdf) {
            for line in text.lines() {
                let t = line.trim();
                if t.starts_with("\"path\"") {
                    let parts: Vec<&str> = t.split('"').collect();
                    if parts.len() >= 4 {
                        let lib = parts[3].replace("\\\\", "\\");
                        candidates.push(format!(
                            r"{lib}\steamapps\common\SteamVR\bin\win64\vrserver.exe"
                        ));
                    }
                }
            }
        }
    }
    candidates.into_iter().find(|p| Path::new(p).exists())
}

#[cfg(windows)]
fn detect_running_vr_daemons() -> (bool, Option<(String, String)>) {
    use sysinfo::System;
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let mut steamvr_running = false;
    let mut vd_streamer = false;
    let mut pimax_running = false;
    let mut varjo_running = false;

    for proc_ in sys.processes().values() {
        let nm = proc_.name().to_string_lossy().to_lowercase();
        if nm == "vrserver.exe" || nm == "vrmonitor.exe" {
            steamvr_running = true;
        } else if nm.contains("virtualdesktop.streamer") {
            vd_streamer = true;
        } else if nm.contains("pimaxclient") || nm.contains("pi_server") {
            pimax_running = true;
        } else if nm.contains("varjobase") {
            varjo_running = true;
        }
    }

    let hint = if varjo_running {
        Some(("Varjo VR Headset".into(), "Varjo Base".into()))
    } else if pimax_running {
        Some(("Pimax VR Headset".into(), "Pimax Play".into()))
    } else if steamvr_running {
        Some(("SteamVR Headset Active".into(), "SteamVR".into()))
    } else if vd_streamer {
        Some(("Virtual Desktop Streamer Ready".into(), "Wireless Streamer".into()))
    } else {
        None
    };

    (steamvr_running, hint)
}

#[cfg(windows)]
fn detect_usb_vr_headset() -> Option<(String, String)> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::HidD_GetHidGuid;
    use windows::core::PCWSTR;

    // Known VR headset USB VIDs (lowercase hex fragments in HID interface path)
    const VR_VIDS: &[(&str, &str)] = &[
        ("vid_2833", "Meta / Oculus VR Headset"),
        ("vid_28de&pid_2300", "Valve Index HMD"),
        ("vid_28de&pid_2000", "Valve / Lighthouse VR HMD"),
        ("vid_0bb4&pid_2c87", "HTC Vive HMD"),
        ("vid_0bb4&pid_0309", "HTC Vive Pro HMD"),
        ("vid_0bb4&pid_030e", "HTC Vive Cosmos / Pro 2"),
        ("vid_34a4", "Pimax VR Headset"),
        ("vid_35bd", "Bigscreen Beyond VR"),
        ("vid_3262", "Varjo VR Headset"),
        ("vid_2d40", "Pico VR Headset"),
        ("vid_045e&pid_0659", "Windows Mixed Reality HMD"),
        ("vid_03f0&pid_0580", "HP Reverb G2 VR"),
        ("vid_054c&pid_0cde", "PlayStation VR2 (PC)"),
    ];

    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let dev_info = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;

        let mut found: Option<(String, String)> = None;
        let mut idx = 0u32;
        loop {
            let mut if_data = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(dev_info, None, &hid_guid, idx, &mut if_data).is_err() {
                break;
            }
            idx += 1;

            let mut req_size = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                None,
                0,
                Some(&mut req_size),
                None,
            );
            if req_size == 0 {
                continue;
            }
            let mut buf = vec![0u8; req_size as usize];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                Some(detail),
                req_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 {
                len += 1;
            }
            let path_lc =
                String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len)).to_lowercase();

            for &(frag, label) in VR_VIDS {
                if path_lc.contains(frag) {
                    found = Some((label.into(), "USB Connected".into()));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(dev_info);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_openxr_runtime_names() {
        assert_eq!(
            classify_openxr_runtime(r"C:\Program Files\Virtual Desktop Streamer\OpenXR\virtualdesktop-openxr.json"),
            "VirtualDesktopXR"
        );
        assert_eq!(
            classify_openxr_runtime(r"C:\Program Files (x86)\Steam\steamapps\common\SteamVR\steamxr_win64.json"),
            "SteamVR OpenXR"
        );
        assert_eq!(
            classify_openxr_runtime(r"C:\Program Files\Oculus\Support\oculus-runtime\oculus_openxr_64.json"),
            "Meta / Oculus OpenXR"
        );
        assert_eq!(
            classify_openxr_runtime(r"C:\Program Files\Pimax\Runtime\pimax-openxr.json"),
            "PimaxXR"
        );
    }
}

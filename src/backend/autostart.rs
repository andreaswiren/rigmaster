use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupMode {
    MinimizedToTray,
    DesktopWindow,
    BigScreenFullscreen,
}

impl Default for StartupMode {
    fn default() -> Self {
        Self::MinimizedToTray
    }
}

impl StartupMode {
    pub fn all() -> &'static [StartupMode] {
        &[
            Self::BigScreenFullscreen,
            Self::MinimizedToTray,
            Self::DesktopWindow,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::BigScreenFullscreen => "Big Screen Fullscreen",
            Self::MinimizedToTray => "Minimized to Tray",
            Self::DesktopWindow => "Desktop Window",
        }
    }

    pub fn cli_flag(&self) -> &'static str {
        match self {
            Self::BigScreenFullscreen => " --bigscreen",
            Self::MinimizedToTray => " --minimized",
            Self::DesktopWindow => "",
        }
    }
}

#[cfg(windows)]
const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0";
#[cfg(windows)]
const VALUE_NAME: &str = "Rigmaster\0";

pub fn autostart_command_for_mode(mode: StartupMode) -> String {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "rigmaster.exe".into());
    format!("\"{exe}\"{}", mode.cli_flag())
}

pub fn autostart_command(minimized: bool) -> String {
    autostart_command_for_mode(if minimized {
        StartupMode::MinimizedToTray
    } else {
        StartupMode::DesktopWindow
    })
}

pub fn is_autostart_enabled() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW,
            RegOpenKeyExW,
        };
        use windows::core::PCWSTR;

        let sub: Vec<u16> = RUN_SUBKEY.encode_utf16().collect();
        let val: Vec<u16> = VALUE_NAME.encode_utf16().collect();
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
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
        ok && cb > 2
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_autostart_mode(enable: bool, mode: StartupMode) -> Result<String, String> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
            RegOpenKeyExW, RegSetValueExW,
        };
        use windows::core::PCWSTR;

        let sub: Vec<u16> = RUN_SUBKEY.encode_utf16().collect();
        let val: Vec<u16> = VALUE_NAME.encode_utf16().collect();
        let mut hkey = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .ok()
        .map_err(|e| format!("Registry open failed: {e}"))?;

        let res = if enable {
            let cmd = autostart_command_for_mode(mode);
            let mut wide: Vec<u16> = cmd.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_mut_ptr() as *const u8, wide.len() * 2);
            RegSetValueExW(hkey, PCWSTR(val.as_ptr()), Some(0), REG_SZ, Some(bytes))
                .ok()
                .map(|_| format!("Autostart enabled ({})", mode.label()))
                .map_err(|e| format!("Registry write failed: {e}"))
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val.as_ptr()));
            Ok("Autostart with Windows disabled".into())
        };
        let _ = RegCloseKey(hkey);
        res
    }
    #[cfg(not(windows))]
    {
        Ok(format!("Autostart set to {enable} ({})", mode.label()))
    }
}

pub fn set_autostart(enable: bool, minimized: bool) -> Result<String, String> {
    set_autostart_mode(
        enable,
        if minimized {
            StartupMode::MinimizedToTray
        } else {
            StartupMode::DesktopWindow
        },
    )
}

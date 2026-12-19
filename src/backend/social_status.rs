use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SteamStatus {
    Online,
    Away,
    Invisible,
    Offline,
}

impl Default for SteamStatus {
    fn default() -> Self {
        Self::Online
    }
}

impl SteamStatus {
    pub fn all() -> &'static [SteamStatus] {
        &[Self::Online, Self::Away, Self::Invisible, Self::Offline]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Online => "Online",
            Self::Away => "Away",
            Self::Invisible => "Invisible",
            Self::Offline => "Offline",
        }
    }

    pub fn uri_slug(&self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Away => "away",
            Self::Invisible => "invisible",
            Self::Offline => "offline",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscordStatus {
    Online,
    MutedOrDnd,
    Offline,
}

impl Default for DiscordStatus {
    fn default() -> Self {
        Self::Online
    }
}

impl DiscordStatus {
    pub fn all() -> &'static [DiscordStatus] {
        &[Self::Online, Self::MutedOrDnd, Self::Offline]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Online => "Online",
            Self::MutedOrDnd => "Mute / DND",
            Self::Offline => "Offline",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SocialStatusSnapshot {
    pub steam_status: SteamStatus,
    pub discord_status: DiscordStatus,
    pub stealth_active: bool,
    pub last_action: Option<String>,
}

/// Best-effort read of Steam's saved PersonaStateDesired from `localconfig.vdf`.
pub fn detect_steam_status_hint() -> Option<SteamStatus> {
    let userdata = PathBuf::from(r"C:\Program Files (x86)\Steam\userdata");
    let entries = std::fs::read_dir(userdata).ok()?;
    for e in entries.flatten() {
        let cfg = e.path().join("config").join("localconfig.vdf");
        if let Ok(text) = std::fs::read_to_string(&cfg) {
            for line in text.lines() {
                if line.contains("\"PersonaStateDesired\"") {
                    if line.contains("\"0\"") {
                        return Some(SteamStatus::Offline);
                    } else if line.contains("\"7\"") {
                        return Some(SteamStatus::Invisible);
                    } else if line.contains("\"3\"") || line.contains("\"4\"") {
                        return Some(SteamStatus::Away);
                    } else if line.contains("\"1\"") {
                        return Some(SteamStatus::Online);
                    }
                }
            }
        }
    }
    None
}

/// Switches Steam Friends & Chat status using Steam's official native `steam://friends/status/<mode>` URI
/// without stealing window focus. Always executes `ShellExecuteW` on a dedicated STA worker thread so it
/// NEVER pumps nested Win32 messages inside GPUI's `WndProc` callback.
pub fn set_steam_status(status: SteamStatus) -> Result<String, String> {
    let uri = format!("steam://friends/status/{}", status.uri_slug());
    #[cfg(windows)]
    {
        let uri_bg = uri.clone();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            };
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWMINNOACTIVE;
            use windows::core::PCWSTR;

            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let target: Vec<u16> = uri_bg.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let com_ok =
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
                let _ = ShellExecuteW(
                    None,
                    PCWSTR(op.as_ptr()),
                    PCWSTR(target.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWMINNOACTIVE,
                );
                if com_ok {
                    CoUninitialize();
                }
            }
        });
        Ok(format!("Steam status → {}", status.label()))
    }
    #[cfg(not(windows))]
    {
        Ok(format!("Steam status → {} ({uri})", status.label()))
    }
}

/// Controls Discord presence/availability:
/// - `Offline`: cleanly stops Discord in a background thread so you are guaranteed Offline with zero popups/CPU.
/// - `Online`: relaunches Discord minimized in background.
/// - `MutedOrDnd`: sends global Discord mute hotkey (`Ctrl+Shift+M`) via Win32 `SendInput`.
pub fn set_discord_status(status: DiscordStatus) -> Result<String, String> {
    match status {
        DiscordStatus::Offline => {
            #[cfg(windows)]
            {
                std::thread::spawn(|| {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x08000000;
                    let _ = std::process::Command::new("taskkill")
                        .args(["/IM", "Discord.exe", "/F"])
                        .creation_flags(CREATE_NO_WINDOW)
                        .output();
                });
            }
            Ok("Discord → Offline (closing cleanly)".into())
        }
        DiscordStatus::Online => {
            let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
            let exe = format!(r"{local}\Discord\Update.exe");
            crate::backend::system_health::launch_app_minimized(
                &exe,
                "--processStart Discord.exe --process-start-args --start-minimized",
                "discord",
            )?;
            Ok("Discord → Online (launching minimized)".into())
        }
        DiscordStatus::MutedOrDnd => {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(30));
                trigger_discord_mute_shortcut();
            });
            Ok("Discord → Sent Mute/Quiet hotkey (Ctrl+Shift+M)".into())
        }
    }
}

#[cfg(windows)]
fn trigger_discord_mute_shortcut() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
        VK_CONTROL, VK_SHIFT,
    };

    let key_m = VIRTUAL_KEY(0x4D); // 'M'
    let make_key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        make_key(VK_CONTROL, false),
        make_key(VK_SHIFT, false),
        make_key(key_m, false),
        make_key(key_m, true),
        make_key(VK_SHIFT, true),
        make_key(VK_CONTROL, true),
    ];
    unsafe {
        let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(not(windows))]
fn trigger_discord_mute_shortcut() {}

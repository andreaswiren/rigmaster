use crate::backend::hardware_inputs::HardwareTelemetrySnapshot;
use crate::backend::rig_controller::{ButtonBinding, is_vk_down, scan_pressed_vks, vk_name};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use parking_lot::RwLock;

fn default_true() -> bool {
    true
}

/// Optional user-recorded relative click step inside a game's launcher window (`0.0..=1.0`).
/// Resolution-independent fallback if the user wants a 100% custom click sequence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuickRaceClickStep {
    pub label: String,
    pub rel_x: f32,
    pub rel_y: f32,
    pub delay_ms: u64,
}

/// Per-sim Game Profile stored inside Rigmaster settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameProfileConfig {
    pub sim_id: String,
    #[serde(default = "default_slot_1")]
    pub default_dd2_slot: u8,
    /// Explicit native launcher executable path (for iRacing: `iRacingUI.exe`, NEVER Steam!)
    #[serde(default)]
    pub custom_launcher_path: Option<String>,
    /// Enables the compact floating "Game Launcher Overlay" when this sim's launcher is open
    #[serde(default = "default_true")]
    pub show_launcher_overlay: bool,
    /// Selected AI Race / Season preset name (e.g. "GT3 Series" from Documents\iRacing\aiseasons)
    #[serde(default)]
    pub ai_preset_name: String,
    /// Wheel / shifter / button-box button bound to trigger Quick AI Race
    #[serde(default)]
    pub quick_race_hid: Option<ButtonBinding>,
    /// Global keyboard key bound to trigger Quick AI Race (Win32 VK code, e.g. F8 = 0x77)
    #[serde(default)]
    pub quick_race_vk: Option<u32>,
    /// Optional custom recorded relative click coordinates inside the launcher window
    #[serde(default)]
    pub custom_click_steps: Vec<QuickRaceClickStep>,
}

fn default_slot_1() -> u8 {
    1
}

impl GameProfileConfig {
    pub fn default_for(sim_id: &str) -> Self {
        match sim_id {
            "iracing" => Self {
                sim_id: "iracing".into(),
                default_dd2_slot: 1,
                custom_launcher_path: detect_iracing_ui_exe().map(|p| p.to_string_lossy().to_string()),
                show_launcher_overlay: true,
                ai_preset_name: scan_iracing_ai_presets()
                    .into_iter()
                    .find(|n| n.eq_ignore_ascii_case("GT3 Series"))
                    .or_else(|| scan_iracing_ai_presets().into_iter().next())
                    .unwrap_or_else(|| "GT3 Series".into()),
                quick_race_hid: None,
                quick_race_vk: Some(0x77), // F8 default hotkey
                custom_click_steps: Vec::new(),
            },
            "lmu" => Self {
                sim_id: "lmu".into(),
                default_dd2_slot: 2,
                custom_launcher_path: None,
                show_launcher_overlay: false,
                ai_preset_name: String::new(),
                quick_race_hid: None,
                quick_race_vk: None,
                custom_click_steps: Vec::new(),
            },
            "r3e" => Self {
                sim_id: "r3e".into(),
                default_dd2_slot: 3,
                custom_launcher_path: None,
                show_launcher_overlay: false,
                ai_preset_name: String::new(),
                quick_race_hid: None,
                quick_race_vk: None,
                custom_click_steps: Vec::new(),
            },
            "ace" => Self {
                sim_id: "ace".into(),
                default_dd2_slot: 4,
                custom_launcher_path: None,
                show_launcher_overlay: false,
                ai_preset_name: String::new(),
                quick_race_hid: None,
                quick_race_vk: None,
                custom_click_steps: Vec::new(),
            },
            "acr" => Self {
                sim_id: "acr".into(),
                default_dd2_slot: 5,
                custom_launcher_path: None,
                show_launcher_overlay: false,
                ai_preset_name: String::new(),
                quick_race_hid: None,
                quick_race_vk: None,
                custom_click_steps: Vec::new(),
            },
            _ => Self {
                sim_id: sim_id.to_string(),
                default_dd2_slot: 1,
                custom_launcher_path: None,
                show_launcher_overlay: false,
                ai_preset_name: String::new(),
                quick_race_hid: None,
                quick_race_vk: None,
                custom_click_steps: Vec::new(),
            },
        }
    }

    pub fn binding_badge(&self) -> Option<String> {
        match (&self.quick_race_hid, self.quick_race_vk) {
            (Some(h), Some(vk)) => Some(format!("{} / {}", h.compact_badge(), vk_name(vk))),
            (Some(h), None) => Some(h.compact_badge()),
            (None, Some(vk)) => Some(vk_name(vk)),
            (None, None) => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameProfilesConfig {
    pub profiles: Vec<GameProfileConfig>,
}

impl Default for GameProfilesConfig {
    fn default() -> Self {
        Self {
            profiles: vec![
                GameProfileConfig::default_for("iracing"),
                GameProfileConfig::default_for("lmu"),
                GameProfileConfig::default_for("r3e"),
                GameProfileConfig::default_for("ace"),
                GameProfileConfig::default_for("acr"),
                GameProfileConfig::default_for("ams2"),
            ],
        }
    }
}

impl GameProfilesConfig {
    pub fn ensure_all_sims(&mut self) {
        for sim_id in ["iracing", "lmu", "r3e", "ace", "acr", "ams2"] {
            if !self.profiles.iter().any(|p| p.sim_id == sim_id) {
                self.profiles.push(GameProfileConfig::default_for(sim_id));
            }
        }
    }

    pub fn get(&self, sim_id: &str) -> Option<&GameProfileConfig> {
        self.profiles.iter().find(|p| p.sim_id == sim_id)
    }

    pub fn get_mut(&mut self, sim_id: &str) -> Option<&mut GameProfileConfig> {
        self.ensure_all_sims();
        self.profiles.iter_mut().find(|p| p.sim_id == sim_id)
    }
}

/// Discovers the native iRacing Launcher (`iRacingUI.exe`) directly on disk across standalone
/// installs, Registry, and all Steam library folders — NEVER falls back to Steam URI!
pub fn detect_iracing_ui_exe() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from(r"C:\Program Files (x86)\iRacing\ui\iRacingUI.exe"),
        PathBuf::from(r"C:\Program Files (x86)\iRacing\iRacingUI.exe"),
        PathBuf::from(r"C:\Program Files\iRacing\ui\iRacingUI.exe"),
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\iRacing\ui\iRacingUI.exe"),
        PathBuf::from(r"C:\Program Files\Steam\steamapps\common\iRacing\ui\iRacingUI.exe"),
    ];

    // Also scan Steam libraryfolders.vdf for secondary drives (D:\SteamLibrary, etc.)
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
                        candidates.push(
                            PathBuf::from(&lib)
                                .join("steamapps")
                                .join("common")
                                .join("iRacing")
                                .join("ui")
                                .join("iRacingUI.exe"),
                        );
                    }
                }
            }
        }
    }

    // Check Windows registry install path
    #[cfg(windows)]
    {
        use windows::Win32::System::Registry::{
            HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW, RegOpenKeyExW,
        };
        use windows::core::PCWSTR;
        let sub: Vec<u16> = "SOFTWARE\\WOW6432Node\\iRacing.com\\iRacing\0"
            .encode_utf16()
            .collect();
        let val: Vec<u16> = "InstallPath\0".encode_utf16().collect();
        unsafe {
            let mut hkey = Default::default();
            if RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(sub.as_ptr()), Some(0), KEY_READ, &mut hkey)
                .is_ok()
            {
                let mut buf = [0u16; 512];
                let mut cb = (buf.len() * 2) as u32;
                if RegGetValueW(
                    hkey,
                    PCWSTR::null(),
                    PCWSTR(val.as_ptr()),
                    RRF_RT_REG_SZ,
                    None,
                    Some(buf.as_mut_ptr() as *mut _),
                    Some(&mut cb),
                )
                .is_ok()
                {
                    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                    let dir = String::from_utf16_lossy(&buf[..end]);
                    if !dir.is_empty() {
                        candidates.push(PathBuf::from(&dir).join("ui").join("iRacingUI.exe"));
                        candidates.push(PathBuf::from(&dir).join("iRacingUI.exe"));
                    }
                }
                let _ = RegCloseKey(hkey);
            }
        }
    }

    candidates.into_iter().find(|p| p.exists())
}

/// Scans `Documents\iRacing\aiseasons\*.json` for saved iRacing AI Race / Season presets.
pub fn scan_iracing_ai_presets() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(profile) = std::env::var("USERPROFILE") else {
        return out;
    };
    let dir = PathBuf::from(profile)
        .join("Documents")
        .join("iRacing")
        .join("aiseasons");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.extension()
            .and_then(|s| s.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("json"))
            .unwrap_or(false)
        {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                if !stem.trim().is_empty() {
                    out.push(stem.trim().to_string());
                }
            }
        }
    }
    out.sort();
    out
}

/// Live status of an active Quick AI Race launch sequence (shown inside Game Launcher Overlay).
#[derive(Clone, Debug, Default)]
pub struct QuickRaceStatus {
    pub running: bool,
    pub message: String,
}

/// Executes an iRacing Quick AI Race inside the running `iRacingUI.exe` window on a background
/// worker thread (NEVER blocking GPUI!):
/// - If the user recorded `custom_click_steps`, replays those exact resolution-independent `(rel_x, rel_y)` clicks.
/// - Otherwise uses native Windows UI Automation (`System.Windows.Automation`) on the `iRacingUI` Electron window
///   to navigate straight to **AI Racing / Single Race** (or the chosen `ai_preset_name`) and press **Continue / Launch**.
pub fn trigger_iracing_quick_ai_race(
    profile: GameProfileConfig,
    status_slot: Arc<RwLock<QuickRaceStatus>>,
    cancel_flag: Arc<AtomicBool>,
) {
    cancel_flag.store(false, Ordering::Relaxed);
    {
        let mut st = status_slot.write();
        st.running = true;
        st.message = format!(
            "Starting Quick AI Race ({})…",
            if profile.ai_preset_name.is_empty() {
                "Single Race"
            } else {
                &profile.ai_preset_name
            }
        );
    }

    std::thread::spawn(move || {
        let result = run_iracing_quick_race_worker(&profile, &status_slot, &cancel_flag);
        let mut st = status_slot.write();
        st.running = false;
        st.message = match result {
            Ok(msg) => msg,
            Err(err) => err,
        };
    });
}

#[cfg(windows)]
fn run_iracing_quick_race_worker(
    profile: &GameProfileConfig,
    status_slot: &Arc<RwLock<QuickRaceStatus>>,
    cancel_flag: &Arc<AtomicBool>,
) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    // 1. Custom Recorded Click Steps (100% deterministic resolution-independent replay)
    if !profile.custom_click_steps.is_empty() {
        let Some((left, top, width, height, hwnd)) = find_iracing_ui_window_rect() else {
            return Err("iRacing Launcher window not found — open iRacing UI first".into());
        };
        bring_hwnd_to_front(hwnd);
        std::thread::sleep(std::time::Duration::from_millis(250));

        let total = profile.custom_click_steps.len();
        for (idx, step) in profile.custom_click_steps.iter().enumerate() {
            if cancel_flag.load(Ordering::Relaxed) {
                return Ok("Quick AI Race cancelled".into());
            }
            status_slot.write().message =
                format!("Step {}/{total}: {}…", idx + 1, step.label);
            let x = left + ((width as f32) * step.rel_x.clamp(0.0, 1.0)).round() as i32;
            let y = top + ((height as f32) * step.rel_y.clamp(0.0, 1.0)).round() as i32;
            click_screen_point(x, y);
            let wait = step.delay_ms.clamp(200, 6000);
            std::thread::sleep(std::time::Duration::from_millis(wait));
        }
        return Ok("Quick AI Race sequence completed ✓".into());
    }

    // 2. Zero-Setup Windows UI Automation on the running iRacingUI.exe Electron window
    let Some((_, _, _, _, hwnd)) = find_iracing_ui_window_rect() else {
        return Err("iRacing Launcher window not found — open iRacing UI first".into());
    };
    bring_hwnd_to_front(hwnd);
    status_slot.write().message = "Step 1/3: Focusing iRacing UI & opening AI Racing…".into();

    let preset_escaped = profile.ai_preset_name.replace('\'', "''");
    let ps_script = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class QrMouse {{
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, int dx, int dy, int dwData, UIntPtr dwExtraInfo);
}}
"@

function Click-Element($el) {{
    if (-not $el) {{ return $false }}
    try {{
        $ip = $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
        if ($ip) {{ $ip.Invoke(); return $true }}
    }} catch {{}}
    try {{
        $r = $el.Current.BoundingRectangle
        if ($r.Width -gt 2 -and $r.Height -gt 2) {{
            $cx = [int]($r.Left + $r.Width / 2)
            $cy = [int]($r.Top + $r.Height / 2)
            [QrMouse]::SetCursorPos($cx, $cy) | Out-Null
            Start-Sleep -Milliseconds 80
            [QrMouse]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
            Start-Sleep -Milliseconds 50
            [QrMouse]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
            return $true
        }}
    }} catch {{}}
    return $false
}}

function Find-ByNames($root, [string[]]$patterns) {{
    $all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($pat in $patterns) {{
        for ($i = 0; $i -lt $all.Count; $i++) {{
            $c = $all.Item($i)
            $nm = $c.Current.Name
            if ($nm -and $nm -imatch $pat) {{
                $ct = $c.Current.ControlType.ProgrammaticName
                if ($ct -match 'Button|TabItem|ListItem|MenuItem|Hyperlink|Text|Custom') {{
                    return $c
                }}
            }}
        }}
    }}
    return $null
}}

$hwnd = [IntPtr]{hwnd_raw}
$root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
if (-not $root) {{ Write-Output "ERR:UI Automation handle unavailable"; exit 1 }}

# Step 1: Open AI Racing / Single Race section
$btnAi = Find-ByNames $root @('^AI Single Race$', '^AI Racing$', '^AI Single Player$', 'AI Racing', '^Single Race$')
if ($btnAi) {{
    Click-Element $btnAi | Out-Null
    Start-Sleep -Milliseconds 900
}}

# Step 2: If an AI Single Race or matching preset card is visible, select it
$preset = '{preset_escaped}'
if ($preset.Length -gt 0) {{
    $btnPreset = Find-ByNames $root @([regex]::Escape($preset), '^Single Race$', '^AI Single Race$')
    if ($btnPreset) {{
        Click-Element $btnPreset | Out-Null
        Start-Sleep -Milliseconds 850
    }}
}} else {{
    $btnSingle = Find-ByNames $root @('^Single Race$', '^AI Single Race$')
    if ($btnSingle) {{
        Click-Element $btnSingle | Out-Null
        Start-Sleep -Milliseconds 850
    }}
}}

# Step 3: Click Race / Continue / Launch Session / Go Racing
$clickedLaunch = $false
for ($step = 0; $step -lt 3; $step++) {{
    $btnGo = Find-ByNames $root @('^Launch Session$', '^Start Race$', '^Go Racing$', '^Race Now$', '^Continue$', '^Race$')
    if ($btnGo) {{
        $nm = $btnGo.Current.Name
        Click-Element $btnGo | Out-Null
        $clickedLaunch = $true
        Write-Output "CLICKED:$nm"
        if ($nm -imatch 'Launch|Start Race|Go Racing|Race Now') {{ break }}
        Start-Sleep -Milliseconds 900
    }} else {{
        break
    }}
}}

if ($clickedLaunch) {{
    Write-Output "OK:Quick AI Race triggered in iRacing UI"
}} else {{
    Write-Output "INFO:Opened AI Racing — tip: record custom click steps in Settings -> Game Profiles for 1-click launch"
}}
"#,
        hwnd_raw = hwnd
    );

    if cancel_flag.load(Ordering::Relaxed) {
        return Ok("Quick AI Race cancelled".into());
    }
    status_slot.write().message = "Step 2/3: Selecting AI Race & launching session…".into();

    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("UI Automation launch error: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines().rev() {
        let t = line.trim();
        if let Some(msg) = t.strip_prefix("OK:") {
            return Ok(msg.to_string());
        }
        if let Some(msg) = t.strip_prefix("INFO:") {
            return Ok(msg.to_string());
        }
        if let Some(err) = t.strip_prefix("ERR:") {
            return Err(err.to_string());
        }
    }
    Ok("Sent Quick AI Race sequence to iRacing UI ✓".into())
}

#[cfg(not(windows))]
fn run_iracing_quick_race_worker(
    _profile: &GameProfileConfig,
    _status_slot: &Arc<RwLock<QuickRaceStatus>>,
    _cancel_flag: &Arc<AtomicBool>,
) -> Result<String, String> {
    Err("Quick AI Race is Windows-only".into())
}

#[cfg(windows)]
pub fn find_iracing_ui_window_rect() -> Option<(i32, i32, i32, i32, isize)> {
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowRect, GetWindowTextW, IsWindowVisible,
    };
    use windows::core::BOOL;

    struct Ctx {
        found: Option<(i32, i32, i32, i32, isize)>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len <= 0 {
                return BOOL(1);
            }
            let title = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
            if title.contains("iracing ui") || title == "iracing" {
                let mut r = RECT::default();
                if GetWindowRect(hwnd, &mut r).is_ok() {
                    let w = r.right - r.left;
                    let h = r.bottom - r.top;
                    if w > 600 && h > 400 {
                        ctx.found = Some((r.left, r.top, w, h, hwnd.0 as isize));
                        return BOOL(0);
                    }
                }
            }
        }
        BOOL(1)
    }

    let mut ctx = Ctx { found: None };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.found
}

#[cfg(windows)]
fn bring_hwnd_to_front(hwnd_raw: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SW_RESTORE, SetForegroundWindow, ShowWindow};
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
}

#[cfg(windows)]
fn click_screen_point(x: i32, y: i32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
        SendInput,
    };
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;
    unsafe {
        let _ = SetCursorPos(x, y);
        std::thread::sleep(std::time::Duration::from_millis(60));
        let down = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: MOUSEEVENTF_LEFTDOWN,
                    ..Default::default()
                },
            },
        };
        let up = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: MOUSEEVENTF_LEFTUP,
                    ..Default::default()
                },
            },
        };
        let _ = SendInput(&[down], std::mem::size_of::<INPUT>() as i32);
        std::thread::sleep(std::time::Duration::from_millis(45));
        let _ = SendInput(&[up], std::mem::size_of::<INPUT>() as i32);
    }
}

/// Captures the current mouse cursor position relative to the `iRacingUI` window (`0.0..=1.0`)
/// when the user wants to record a custom deterministic click step.
#[cfg(windows)]
pub fn capture_cursor_relative_to_iracing() -> Result<(f32, f32), String> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let Some((left, top, w, h, _)) = find_iracing_ui_window_rect() else {
        return Err("Open iRacing UI first before recording a click position".into());
    };
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt).map_err(|_| "Could not read cursor position".to_string())?;
    }
    let rx = ((pt.x - left) as f32 / w.max(1) as f32).clamp(0.0, 1.0);
    let ry = ((pt.y - top) as f32 / h.max(1) as f32).clamp(0.0, 1.0);
    Ok((rx, ry))
}

#[cfg(not(windows))]
pub fn capture_cursor_relative_to_iracing() -> Result<(f32, f32), String> {
    Err("Windows only".into())
}

// ===================== QUICK RACE BINDING WATCHER (LEARN + GLOBAL TRIGGER) =====================

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickRaceBindEvent {
    None,
    BoundHid { sim_id: String, binding: ButtonBinding },
    BoundKey { sim_id: String, vk: u32 },
    LearnTimedOut,
    LearnCancelled,
    TriggerQuickRace { sim_id: String, source_label: String },
}

/// Non-blocking 30Hz watcher handling:
/// 1. Interactive "Bind Quick Race Wheel/Rig Button" & "Bind Key" capture for any Game Profile
/// 2. Live rising-edge trigger whenever the active launcher's Quick Race button/key is pressed!
pub struct QuickRaceBindingWatcher {
    learning_hid_sim: Option<String>,
    learning_key_sim: Option<String>,
    learn_started: Option<Instant>,
    baseline_hid: HashSet<(u16, u16, u32)>,
    baseline_vks: HashSet<u32>,
    prev_hid_down: bool,
    prev_vk_down: bool,
    last_trigger: Option<Instant>,
}

impl QuickRaceBindingWatcher {
    pub fn new() -> Self {
        Self {
            learning_hid_sim: None,
            learning_key_sim: None,
            learn_started: None,
            baseline_hid: HashSet::new(),
            baseline_vks: HashSet::new(),
            prev_hid_down: false,
            prev_vk_down: false,
            last_trigger: None,
        }
    }

    pub fn is_learning_hid(&self, sim_id: &str) -> bool {
        self.learning_hid_sim.as_deref() == Some(sim_id)
    }

    pub fn is_learning_key(&self, sim_id: &str) -> bool {
        self.learning_key_sim.as_deref() == Some(sim_id)
    }

    pub fn start_learn_hid(&mut self, sim_id: &str, hw: &HardwareTelemetrySnapshot) {
        self.learning_hid_sim = Some(sim_id.to_string());
        self.learning_key_sim = None;
        self.learn_started = Some(Instant::now());
        self.baseline_hid = collect_hid_buttons(hw)
            .into_iter()
            .map(|(v, p, _, b)| (v, p, b))
            .collect();
    }

    pub fn start_learn_key(&mut self, sim_id: &str) {
        self.learning_key_sim = Some(sim_id.to_string());
        self.learning_hid_sim = None;
        self.learn_started = Some(Instant::now());
        self.baseline_vks = scan_pressed_vks().into_iter().collect();
    }

    pub fn cancel_learn(&mut self) {
        self.learning_hid_sim = None;
        self.learning_key_sim = None;
        self.learn_started = None;
    }

    pub fn poll(
        &mut self,
        hw: &HardwareTelemetrySnapshot,
        profiles: &GameProfilesConfig,
        active_launcher_sim: Option<&str>,
    ) -> QuickRaceBindEvent {
        // 1. Learn HID Button mode
        if let Some(sim_id) = self.learning_hid_sim.clone() {
            if self
                .learn_started
                .map(|t| t.elapsed().as_secs() >= 12)
                .unwrap_or(false)
            {
                self.cancel_learn();
                return QuickRaceBindEvent::LearnTimedOut;
            }
            if is_vk_down(0x1B) {
                self.cancel_learn();
                return QuickRaceBindEvent::LearnCancelled;
            }
            let cur = collect_hid_buttons(hw);
            let cur_set: HashSet<(u16, u16, u32)> =
                cur.iter().map(|(v, p, _, b)| (*v, *p, *b)).collect();
            self.baseline_hid.retain(|k| cur_set.contains(k));
            for (vid, pid, name, btn) in cur {
                if !self.baseline_hid.contains(&(vid, pid, btn)) {
                    self.cancel_learn();
                    self.prev_hid_down = true;
                    self.last_trigger = Some(Instant::now());
                    return QuickRaceBindEvent::BoundHid {
                        sim_id,
                        binding: ButtonBinding {
                            device_vid: vid,
                            device_pid: pid,
                            device_name: name,
                            button_id: btn,
                        },
                    };
                }
            }
            return QuickRaceBindEvent::None;
        }

        // 2. Learn Keyboard Key mode
        if let Some(sim_id) = self.learning_key_sim.clone() {
            if self
                .learn_started
                .map(|t| t.elapsed().as_secs() >= 12)
                .unwrap_or(false)
            {
                self.cancel_learn();
                return QuickRaceBindEvent::LearnTimedOut;
            }
            let pressed = scan_pressed_vks();
            let cur_set: HashSet<u32> = pressed.iter().copied().collect();
            self.baseline_vks.retain(|k| cur_set.contains(k));
            for vk in pressed {
                if !self.baseline_vks.contains(&vk) {
                    self.cancel_learn();
                    if vk == 0x1B {
                        return QuickRaceBindEvent::LearnCancelled;
                    }
                    self.prev_vk_down = true;
                    self.last_trigger = Some(Instant::now());
                    return QuickRaceBindEvent::BoundKey { sim_id, vk };
                }
            }
            return QuickRaceBindEvent::None;
        }

        // 3. Active Launcher Quick-Race Trigger (ONLY active when that game's launcher is open!)
        let Some(sim_id) = active_launcher_sim else {
            self.prev_hid_down = false;
            self.prev_vk_down = false;
            return QuickRaceBindEvent::None;
        };
        let Some(prof) = profiles.get(sim_id) else {
            return QuickRaceBindEvent::None;
        };

        let hid_down = prof
            .quick_race_hid
            .as_ref()
            .map(|b| is_hid_down(hw, b))
            .unwrap_or(false);
        let vk_down = prof.quick_race_vk.map(is_vk_down).unwrap_or(false);

        let hid_rising = hid_down && !self.prev_hid_down;
        let vk_rising = vk_down && !self.prev_vk_down;
        self.prev_hid_down = hid_down;
        self.prev_vk_down = vk_down;

        let cooldown_ok = self
            .last_trigger
            .map(|t| t.elapsed().as_millis() >= 800)
            .unwrap_or(true);
        if !cooldown_ok {
            return QuickRaceBindEvent::None;
        }

        if hid_rising {
            self.last_trigger = Some(Instant::now());
            let lbl = prof
                .quick_race_hid
                .as_ref()
                .map(|b| b.short_label())
                .unwrap_or_else(|| "Rig Button".into());
            return QuickRaceBindEvent::TriggerQuickRace {
                sim_id: sim_id.to_string(),
                source_label: lbl,
            };
        }
        if vk_rising {
            self.last_trigger = Some(Instant::now());
            let lbl = prof.quick_race_vk.map(vk_name).unwrap_or_else(|| "Hotkey".into());
            return QuickRaceBindEvent::TriggerQuickRace {
                sim_id: sim_id.to_string(),
                source_label: lbl,
            };
        }

        QuickRaceBindEvent::None
    }
}

fn collect_hid_buttons(hw: &HardwareTelemetrySnapshot) -> Vec<(u16, u16, String, u32)> {
    let mut out = Vec::new();
    for j in &hw.joysticks {
        for &btn in &j.active_buttons {
            out.push((j.vid, j.pid, j.name.clone(), btn));
        }
    }
    if out.is_empty() && !hw.wheel_buttons.is_empty() {
        for &btn in &hw.wheel_buttons {
            out.push((0, 0, "Steering Wheel".into(), btn));
        }
    }
    out
}

fn is_hid_down(hw: &HardwareTelemetrySnapshot, b: &ButtonBinding) -> bool {
    if b.device_vid == 0 && b.device_pid == 0 {
        return hw.wheel_buttons.contains(&b.button_id);
    }
    for j in &hw.joysticks {
        if j.vid == b.device_vid && j.pid == b.device_pid && j.active_buttons.contains(&b.button_id)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::hardware_inputs::DetectedJoystick;

    #[test]
    fn test_quickrace_watcher_only_fires_in_launcher() {
        let mut w = QuickRaceBindingWatcher::new();
        let mut profiles = GameProfilesConfig::default();
        if let Some(p) = profiles.get_mut("iracing") {
            p.quick_race_hid = Some(ButtonBinding {
                device_vid: 0x0EB7,
                device_pid: 0x0007,
                device_name: "DD2".into(),
                button_id: 9,
            });
            p.quick_race_vk = None;
        }
        let mut hw = HardwareTelemetrySnapshot::default();
        hw.joysticks.push(DetectedJoystick {
            id: 0,
            name: "DD2".into(),
            vid: 0x0EB7,
            pid: 0x0007,
            num_axes: 4,
            num_buttons: 32,
            x: 0.5,
            y: 0.5,
            z: 0.5,
            rx: 0.5,
            ry: 0.5,
            rz: 0.5,
            s0: 0.0,
            s1: 0.0,
            pov_deg: None,
            buttons_mask: 0,
            active_buttons: vec![9],
        });

        // No launcher open -> MUST NOT fire
        assert_eq!(w.poll(&hw, &profiles, None), QuickRaceBindEvent::None);

        // Launcher open -> rising edge fires TriggerQuickRace for iracing!
        match w.poll(&hw, &profiles, Some("iracing")) {
            QuickRaceBindEvent::TriggerQuickRace { sim_id, source_label } => {
                assert_eq!(sim_id, "iracing");
                assert!(source_label.contains("B9"));
            }
            other => panic!("expected TriggerQuickRace, got {other:?}"),
        }
    }
}

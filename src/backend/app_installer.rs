use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppCategory {
    SimCore,
    Hardware,
    Utilities,
}

impl AppCategory {
    pub fn label(&self) -> &'static str {
        match self {
            Self::SimCore => "Sim Core",
            Self::Hardware => "Hardware",
            Self::Utilities => "Utilities",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallMethod {
    /// Automated install via Windows Package Manager (`winget`)
    Winget { id: String },
    /// Auto-fetches latest GitHub Release installer (.exe/.msi) and launches it
    GitHubLatest { repo: String, asset_hint: String },
    /// Opens official vendor download page in the user's browser
    DownloadPage,
}

impl InstallMethod {
    pub fn badge(&self) -> &'static str {
        match self {
            Self::Winget { .. } => "⚡ winget auto",
            Self::GitHubLatest { .. } => "⚡ GitHub auto",
            Self::DownloadPage => "🌐 Official site",
        }
    }

    pub fn is_automated(&self) -> bool {
        !matches!(self, Self::DownloadPage)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppInstallState {
    Idle,
    Queued,
    Installing(String),
    Done(String),
    OpenedPage,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct CatalogApp {
    pub id: String,
    pub name: String,
    pub category: AppCategory,
    pub description: String,
    pub download_url: String,
    pub method: InstallMethod,
    pub installed: bool,
    pub detected_version: Option<String>,
    pub detected_path: Option<String>,
    pub state: AppInstallState,
}

#[derive(Clone, Debug, Default)]
pub struct InstallerSnapshot {
    pub winget_available: bool,
    pub busy: bool,
    pub apps: Vec<CatalogApp>,
    pub log_lines: Vec<String>,
}

struct AppSpec {
    id: &'static str,
    name: &'static str,
    category: AppCategory,
    description: &'static str,
    download_url: &'static str,
    method: InstallMethod,
    exe_candidates: Vec<String>,
    registry_needles: &'static [&'static str],
}

fn catalog_specs() -> Vec<AppSpec> {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| format!(r"C:\Users\{user}\AppData\Local"));
    let roaming = std::env::var("APPDATA")
        .unwrap_or_else(|_| format!(r"C:\Users\{user}\AppData\Roaming"));

    vec![
        // --- SIM CORE ---
        AppSpec {
            id: "simhub",
            name: "SimHub",
            category: AppCategory::SimCore,
            description: "Bass shakers (ShakeIt), dashboards, LEDs & telemetry bridge",
            download_url: "https://www.simhubdash.com/download-2/",
            method: InstallMethod::DownloadPage,
            exe_candidates: vec![
                r"C:\Program Files (x86)\SimHub\SimHubWPF.exe".into(),
                r"C:\Program Files\SimHub\SimHubWPF.exe".into(),
            ],
            registry_needles: &["simhub"],
        },
        AppSpec {
            id: "marvin-aira",
            name: "Marvin's AIRA Refactored",
            category: AppCategory::SimCore,
            description: "Enhanced 360Hz/detail FFB, steering haptics & per-car curves for iRacing",
            download_url: "https://github.com/mherbold/MarvinsAIRARefactored/releases/latest",
            method: InstallMethod::GitHubLatest {
                repo: "mherbold/MarvinsAIRARefactored".into(),
                asset_hint: ".exe".into(),
            },
            exe_candidates: vec![
                r"C:\Program Files\Marvins Awesome iRacing App - Refactored\MarvinsAIRARefactored.exe".into(),
                r"C:\Program Files (x86)\Marvins Awesome iRacing App - Refactored\MarvinsAIRARefactored.exe".into(),
                r"C:\Program Files\Marvins Awesome iRacing App\MarvinsAIRA.exe".into(),
            ],
            registry_needles: &["marvins awesome iracing", "marvinsaira"],
        },
        AppSpec {
            id: "racelab",
            name: "Racelab",
            category: AppCategory::SimCore,
            description: "Standings, relative, radar, fuel calculator & telemetry overlays",
            download_url: "https://racelab.app/",
            method: InstallMethod::DownloadPage,
            exe_candidates: vec![format!(r"{local}\racelabapps\RacelabApps.exe")],
            registry_needles: &["racelab"],
        },
        AppSpec {
            id: "garage61",
            name: "Garage 61",
            category: AppCategory::SimCore,
            description: "Cloud lap telemetry logging, setup sharing & driver comparison",
            download_url: "https://garage61.net/app",
            method: InstallMethod::DownloadPage,
            exe_candidates: vec![
                format!(r"{roaming}\garage61-install\garage61-launcher.exe"),
                format!(r"{local}\garage61-install\garage61-launcher.exe"),
            ],
            registry_needles: &["garage 61", "garage61"],
        },
        AppSpec {
            id: "crewchief",
            name: "Crew Chief V4",
            category: AppCategory::SimCore,
            description: "Voice race engineer & spotter across iRacing, LMU, R3E, AC & AMS2",
            download_url: "https://thecrewchief.org/",
            method: InstallMethod::DownloadPage,
            exe_candidates: vec![
                r"C:\Program Files (x86)\Britton IT Ltd\CrewChiefV4\CrewChiefV4.exe".into(),
                r"C:\Program Files\Britton IT Ltd\CrewChiefV4\CrewChiefV4.exe".into(),
            ],
            registry_needles: &["crew chief", "crewchief"],
        },
        AppSpec {
            id: "tradingpaints",
            name: "Trading Paints",
            category: AppCategory::SimCore,
            description: "Automatic custom car liveries & paint downloader for iRacing",
            download_url: "https://www.tradingpaints.com/install",
            method: InstallMethod::Winget {
                id: "Rhinode.TradingPaints".into(),
            },
            exe_candidates: vec![
                r"C:\Program Files (x86)\Trading Paints\Trading Paints.exe".into(),
                r"C:\Program Files\Trading Paints\Trading Paints.exe".into(),
                format!(r"{local}\Programs\Trading Paints\Trading Paints.exe"),
            ],
            registry_needles: &["trading paints"],
        },
        // --- HARDWARE & DRIVERS ---
        AppSpec {
            id: "fanatec-app",
            name: "Fanatec App",
            category: AppCategory::Hardware,
            description: "Official Fanatec unified wheel base driver, firmware & tuning app",
            download_url: "https://fanatec.com/eu-en/apps",
            method: InstallMethod::DownloadPage,
            exe_candidates: vec![
                r"C:\Program Files\Fanatec\FanatecUI\UI\Fanatec.exe".into(),
                r"C:\Program Files\Fanatec\Fanatec Control Panel\FanatecControlPanel.exe".into(),
            ],
            registry_needles: &["fanatec"],
        },
        AppSpec {
            id: "moza-pithouse",
            name: "MOZA Pit House",
            category: AppCategory::Hardware,
            description: "MOZA Racing wheel bases, HBP handbrake, SGP shifter & firmware",
            download_url: "https://mozaracing.com/pages/downloads",
            method: InstallMethod::DownloadPage,
            exe_candidates: vec![
                r"C:\Program Files (x86)\MOZA Pit House\MOZA Pit House.exe".into(),
                r"C:\Program Files\MOZA Pit House\MOZA Pit House.exe".into(),
            ],
            registry_needles: &["moza pit house"],
        },
        AppSpec {
            id: "simagic-simpro",
            name: "Simagic SimPro Manager",
            category: AppCategory::Hardware,
            description: "Simagic Alpha/EVO wheel bases, GT Neo/FX wheels & pedal calibration",
            download_url: "https://simagic.com/",
            method: InstallMethod::DownloadPage,
            exe_candidates: vec![
                r"C:\Program Files\SimPro Manager\SimPro Manager.exe".into(),
                r"C:\Program Files (x86)\SimPro Manager\SimPro Manager.exe".into(),
            ],
            registry_needles: &["simpro manager", "simagic"],
        },
        AppSpec {
            id: "steelseries-gg",
            name: "SteelSeries GG & Sonar",
            category: AppCategory::Hardware,
            description: "7.1 virtual audio routing (Gaming/Chat/Media/Aux) & Arctis headset EQ",
            download_url: "https://steelseries.com/gg/download",
            method: InstallMethod::Winget {
                id: "SteelSeries.GG".into(),
            },
            exe_candidates: vec![
                r"C:\Program Files\SteelSeries\GG\SteelSeriesGG.exe".into(),
                r"C:\Program Files\SteelSeries\GG\SteelSeriesGGEZ.exe".into(),
            ],
            registry_needles: &["steelseries gg"],
        },
        AppSpec {
            id: "nvidia-app",
            name: "NVIDIA App",
            category: AppCategory::Hardware,
            description: "GeForce drivers, Surround display topology & GPU overlay controls",
            download_url: "https://www.nvidia.com/en-us/software/nvidia-app/",
            method: InstallMethod::DownloadPage,
            exe_candidates: vec![
                r"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe".into(),
                r"C:\Program Files\NVIDIA Corporation\NVIDIA GeForce Experience\NVIDIA GeForce Experience.exe".into(),
            ],
            registry_needles: &["nvidia app", "nvidia geforce experience"],
        },
        AppSpec {
            id: "elgato-streamdeck",
            name: "Elgato Stream Deck",
            category: AppCategory::Hardware,
            description: "Button box macros, pitstop presets & telemetry keybinds",
            download_url: "https://www.elgato.com/downloads",
            method: InstallMethod::Winget {
                id: "Elgato.StreamDeck".into(),
            },
            exe_candidates: vec![r"C:\Program Files\Elgato\StreamDeck\StreamDeck.exe".into()],
            registry_needles: &["elgato stream deck", "stream deck"],
        },
        // --- UTILITIES ---
        AppSpec {
            id: "discord",
            name: "Discord",
            category: AppCategory::Utilities,
            description: "Team radio, league voice comms & endurance stint coordination",
            download_url: "https://discord.com/download",
            method: InstallMethod::Winget {
                id: "Discord.Discord".into(),
            },
            exe_candidates: vec![format!(r"{local}\Discord\Update.exe")],
            registry_needles: &["discord"],
        },
        AppSpec {
            id: "steam",
            name: "Steam",
            category: AppCategory::Utilities,
            description: "Game launcher for LMU, RaceRoom, AC Evo, AC Rally & AMS2",
            download_url: "https://store.steampowered.com/about/",
            method: InstallMethod::Winget {
                id: "Valve.Steam".into(),
            },
            exe_candidates: vec![
                r"C:\Program Files (x86)\Steam\steam.exe".into(),
                r"C:\Program Files\Steam\steam.exe".into(),
            ],
            registry_needles: &["steam"],
        },
        AppSpec {
            id: "obs-studio",
            name: "OBS Studio",
            category: AppCategory::Utilities,
            description: "Low-overhead replay buffer, race recording & streaming",
            download_url: "https://obsproject.com/download",
            method: InstallMethod::Winget {
                id: "OBSProject.OBSStudio".into(),
            },
            exe_candidates: vec![
                r"C:\Program Files\obs-studio\bin\64bit\obs64.exe".into(),
                r"C:\Program Files (x86)\obs-studio\bin\64bit\obs64.exe".into(),
            ],
            registry_needles: &["obs studio"],
        },
        AppSpec {
            id: "hwinfo",
            name: "HWiNFO64",
            category: AppCategory::Utilities,
            description: "Real-time CPU/GPU thermals, clocks & power sensors",
            download_url: "https://www.hwinfo.com/download/",
            method: InstallMethod::Winget {
                id: "REALiX.HWiNFO".into(),
            },
            exe_candidates: vec![
                r"C:\Program Files\HWiNFO64\HWiNFO64.EXE".into(),
                r"C:\Program Files (x86)\HWiNFO64\HWiNFO64.EXE".into(),
            ],
            registry_needles: &["hwinfo"],
        },
    ]
}

/// Scans Windows Uninstall registry hives to detect installed software names + versions
/// even when installed to a custom folder.
#[cfg(windows)]
fn scan_installed_registry_apps() -> Vec<(String, Option<String>)> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, RegCloseKey, RegEnumKeyExW,
        RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::core::PCWSTR;

    let mut out = Vec::new();
    let hives: &[(HKEY, &str)] = &[
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    fn query_sz(hkey: HKEY, name: &str) -> Option<String> {
        let mut wname: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut rtype = windows::Win32::System::Registry::REG_VALUE_TYPE(0);
        let mut buf = [0u8; 512];
        let mut len = buf.len() as u32;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(wname.as_mut_ptr()),
                None,
                Some(&mut rtype),
                Some(buf.as_mut_ptr()),
                Some(&mut len),
            )
        };
        if rc.is_ok() && rtype == REG_SZ && len >= 2 {
            let u16s: Vec<u16> = buf[..len as usize]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&v| v != 0)
                .collect();
            let s = String::from_utf16_lossy(&u16s).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }

    for &(root, sub) in hives {
        let wsub: Vec<u16> = sub.encode_utf16().chain(std::iter::once(0)).collect();
        let mut h_parent = HKEY::default();
        if unsafe { RegOpenKeyExW(root, PCWSTR(wsub.as_ptr()), Some(0), KEY_READ, &mut h_parent) }
            .is_err()
        {
            continue;
        }
        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let rc = unsafe {
                RegEnumKeyExW(
                    h_parent,
                    idx,
                    Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                    &mut name_len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if rc.is_err() {
                break;
            }
            idx += 1;

            let mut h_sub = HKEY::default();
            if unsafe {
                RegOpenKeyExW(
                    h_parent,
                    PCWSTR(name_buf.as_ptr()),
                    Some(0),
                    KEY_READ,
                    &mut h_sub,
                )
            }
            .is_ok()
            {
                if let Some(disp) = query_sz(h_sub, "DisplayName") {
                    let ver = query_sz(h_sub, "DisplayVersion");
                    out.push((disp, ver));
                }
                unsafe {
                    let _ = RegCloseKey(h_sub);
                }
            }
        }
        unsafe {
            let _ = RegCloseKey(h_parent);
        }
    }
    out
}

#[cfg(not(windows))]
fn scan_installed_registry_apps() -> Vec<(String, Option<String>)> {
    Vec::new()
}

pub fn is_winget_available() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        Command::new("winget")
            .arg("--version")
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Scans installed status & versions for all catalog apps, preserving any active install states.
pub fn scan_catalog(prev: Option<&InstallerSnapshot>) -> InstallerSnapshot {
    let reg_apps = scan_installed_registry_apps();
    let prev_states: HashMap<String, AppInstallState> = prev
        .map(|p| {
            p.apps
                .iter()
                .map(|a| (a.id.clone(), a.state.clone()))
                .collect()
        })
        .unwrap_or_default();

    let winget_available = prev
        .map(|p| p.winget_available)
        .unwrap_or_else(is_winget_available);

    let mut apps = Vec::new();
    for spec in catalog_specs() {
        let detected_path = spec
            .exe_candidates
            .iter()
            .find(|p| !p.is_empty() && Path::new(p).exists())
            .cloned();

        let reg_match = reg_apps.iter().find(|(disp, _)| {
            let dl = disp.to_lowercase();
            spec.registry_needles.iter().any(|n| dl.contains(n))
        });

        let installed = detected_path.is_some() || reg_match.is_some();
        let detected_version = reg_match.and_then(|(_, v)| v.clone());
        let state = prev_states
            .get(spec.id)
            .cloned()
            .unwrap_or(AppInstallState::Idle);

        apps.push(CatalogApp {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            category: spec.category,
            description: spec.description.to_string(),
            download_url: spec.download_url.to_string(),
            method: spec.method,
            installed,
            detected_version,
            detected_path,
            state,
        });
    }

    InstallerSnapshot {
        winget_available,
        busy: prev.map(|p| p.busy).unwrap_or(false),
        apps,
        log_lines: prev.map(|p| p.log_lines.clone()).unwrap_or_default(),
    }
}

/// Opens an official download URL cleanly in the user's default web browser.
pub fn open_download_url(url: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        let url_bg = url.to_string();
        std::thread::spawn(move || {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            };
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            use windows::core::PCWSTR;

            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let target: Vec<u16> = url_bg.encode_utf16().chain(std::iter::once(0)).collect();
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
        Ok(format!("Opened {url}"))
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err("Browser launch only supported on Windows".into())
    }
}

fn push_log(store: &Arc<RwLock<InstallerSnapshot>>, line: impl Into<String>) {
    let ts = chrono::Local::now().format("%H:%M:%S");
    let msg = format!("[{ts}] {}", line.into());
    let mut w = store.write();
    w.log_lines.push(msg);
    if w.log_lines.len() > 120 {
        let excess = w.log_lines.len() - 120;
        w.log_lines.drain(0..excess);
    }
}

fn set_app_state(store: &Arc<RwLock<InstallerSnapshot>>, app_id: &str, state: AppInstallState) {
    let mut w = store.write();
    if let Some(a) = w.apps.iter_mut().find(|a| a.id == app_id) {
        a.state = state;
    }
}

/// Runs installation for the chosen app IDs in a background worker thread,
/// streaming live status & console output to `store`.
pub fn start_install_batch(
    store: Arc<RwLock<InstallerSnapshot>>,
    app_ids: Vec<String>,
    on_complete: impl FnOnce() + Send + 'static,
) -> Result<String, String> {
    if app_ids.is_empty() {
        return Err("No apps selected for installation".into());
    }
    {
        let mut w = store.write();
        if w.busy {
            return Err("An installation batch is already in progress".into());
        }
        w.busy = true;
        for id in &app_ids {
            if let Some(a) = w.apps.iter_mut().find(|a| &a.id == id) {
                a.state = AppInstallState::Queued;
            }
        }
    }

    let targets: Vec<CatalogApp> = {
        let r = store.read();
        app_ids
            .iter()
            .filter_map(|id| r.apps.iter().find(|a| &a.id == id).cloned())
            .collect()
    };
    let count = targets.len();

    std::thread::spawn(move || {
        push_log(
            &store,
            format!("Starting installer batch ({count} app(s))…"),
        );

        for app in targets {
            match &app.method {
                InstallMethod::Winget { id } => {
                    set_app_state(
                        &store,
                        &app.id,
                        AppInstallState::Installing("Installing via winget…".into()),
                    );
                    push_log(&store, format!("▶ {}: winget install --id {id}", app.name));
                    match run_winget_install(id) {
                        Ok(summary) => {
                            push_log(&store, format!("✓ {}: {summary}", app.name));
                            set_app_state(&store, &app.id, AppInstallState::Done(summary));
                        }
                        Err(err) => {
                            push_log(&store, format!("✕ {}: {err}", app.name));
                            set_app_state(&store, &app.id, AppInstallState::Failed(err));
                        }
                    }
                }
                InstallMethod::GitHubLatest { repo, asset_hint } => {
                    set_app_state(
                        &store,
                        &app.id,
                        AppInstallState::Installing("Fetching latest GitHub release…".into()),
                    );
                    push_log(&store, format!("▶ {}: checking GitHub {repo}…", app.name));
                    match download_and_run_github_release(repo, asset_hint, &store, &app.id) {
                        Ok(msg) => {
                            push_log(&store, format!("✓ {}: {msg}", app.name));
                            set_app_state(&store, &app.id, AppInstallState::Done(msg));
                        }
                        Err(err) => {
                            push_log(
                                &store,
                                format!("⚠ {}: {err} — opening release page in browser", app.name),
                            );
                            let _ = open_download_url(&app.download_url);
                            set_app_state(&store, &app.id, AppInstallState::OpenedPage);
                        }
                    }
                }
                InstallMethod::DownloadPage => {
                    push_log(
                        &store,
                        format!("🌐 {}: opening official download page ({})", app.name, app.download_url),
                    );
                    match open_download_url(&app.download_url) {
                        Ok(_) => set_app_state(&store, &app.id, AppInstallState::OpenedPage),
                        Err(e) => set_app_state(&store, &app.id, AppInstallState::Failed(e)),
                    }
                }
            }
        }

        // Refresh installed detection after batch finishes
        let refreshed = {
            let prev = store.read().clone();
            let mut next = scan_catalog(Some(&prev));
            next.busy = false;
            next
        };
        *store.write() = refreshed;
        push_log(&store, "Installer batch finished — rescanned installed apps.");
        on_complete();
    });

    Ok(format!("Started installer for {count} app(s)"))
}

#[cfg(windows)]
fn run_winget_install(pkg_id: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let out = Command::new("winget")
        .args([
            "install",
            "--id",
            pkg_id,
            "--exact",
            "--source",
            "winget",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to invoke winget: {e}"))?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let combined = format!("{stdout}\n{stderr}");

    if out.status.success() {
        return Ok("Installed successfully via winget".into());
    }
    if combined.contains("already installed") || combined.contains("No applicable upgrade found") {
        return Ok("Already installed & up to date".into());
    }
    let last_line = combined
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("winget exited with error")
        .trim()
        .to_string();
    Err(last_line)
}

#[cfg(not(windows))]
fn run_winget_install(_pkg_id: &str) -> Result<String, String> {
    Err("winget is only supported on Windows".into())
}

fn download_and_run_github_release(
    repo: &str,
    asset_hint: &str,
    store: &Arc<RwLock<InstallerSnapshot>>,
    app_id: &str,
) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .user_agent("Rigmaster-Installer/2.11")
        .build()
        .map_err(|e| e.to_string())?;

    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let json: serde_json::Value = client
        .get(&api_url)
        .send()
        .map_err(|e| format!("GitHub API request failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("GitHub API error: {e}"))?
        .json()
        .map_err(|e| format!("Invalid GitHub JSON: {e}"))?;

    let tag = json["tag_name"].as_str().unwrap_or("latest").to_string();
    let assets = json["assets"]
        .as_array()
        .ok_or_else(|| "No release assets found".to_string())?;

    let chosen = assets
        .iter()
        .find(|a| {
            let nm = a["name"].as_str().unwrap_or("").to_lowercase();
            nm.ends_with(asset_hint) && !nm.contains("arm64")
        })
        .or_else(|| {
            assets.iter().find(|a| {
                let nm = a["name"].as_str().unwrap_or("").to_lowercase();
                nm.ends_with(".exe") || nm.ends_with(".msi")
            })
        })
        .ok_or_else(|| "No Windows .exe/.msi asset found in latest release".to_string())?;

    let asset_name = chosen["name"].as_str().unwrap_or("installer.exe").to_string();
    let dl_url = chosen["browser_download_url"]
        .as_str()
        .ok_or_else(|| "Missing asset download URL".to_string())?;

    set_app_state(
        store,
        app_id,
        AppInstallState::Installing(format!("Downloading {asset_name}…")),
    );
    push_log(store, format!("Downloading {asset_name} ({tag})…"));

    let bytes = client
        .get(dl_url)
        .send()
        .map_err(|e| format!("Download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download HTTP error: {e}"))?
        .bytes()
        .map_err(|e| format!("Failed reading installer bytes: {e}"))?;

    let dir = std::env::temp_dir().join("RigmasterInstallers");
    let _ = std::fs::create_dir_all(&dir);
    let dest = dir.join(&asset_name);
    std::fs::write(&dest, &bytes).map_err(|e| format!("Failed writing installer: {e}"))?;

    set_app_state(
        store,
        app_id,
        AppInstallState::Installing(format!("Launching {asset_name}…")),
    );

    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::PCWSTR;

        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let file: Vec<u16> = dest
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let rc = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(op.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (rc.0 as isize) <= 32 {
            return Err(format!("Failed to launch downloaded installer {}", dest.display()));
        }
    }

    Ok(format!("Downloaded & launched {asset_name} ({tag})"))
}

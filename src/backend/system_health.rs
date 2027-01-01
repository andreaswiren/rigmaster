use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppRunHealth {
    #[default]
    Stopped,
    Healthy,
    /// Process exists, but a window is hung (`IsHungAppWindow`), stuck as an incomplete stub,
    /// or its local server (e.g. Racelab `:8080`) is unreachable.
    Degraded,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MonitoredApp {
    pub name: String,
    pub short_name: String,
    pub process_name: String,
    pub kill_match: String,
    pub launch_path: String,
    pub launch_args: String,
    pub running: bool,
    #[serde(default)]
    pub health: AppRunHealth,
    #[serde(default)]
    pub status_detail: String,
    #[serde(default)]
    pub process_count: usize,
    pub memory_mb: u64,
    pub enabled: bool,
    #[serde(default)]
    pub is_custom: bool,
}

/// User-defined companion application running check (persisted in `PersistedSettings`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomAppCheck {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub process_name: String,
    pub launch_path: String,
    #[serde(default)]
    pub launch_args: String,
    #[serde(default = "default_true_bool")]
    pub enabled: bool,
}

fn default_true_bool() -> bool {
    true
}

impl CustomAppCheck {
    pub fn to_monitored(&self) -> MonitoredApp {
        let short = if self.short_name.trim().is_empty() {
            self.name.clone()
        } else {
            self.short_name.clone()
        };
        let proc_clean = self.process_name.trim().trim_end_matches(".exe").to_string();
        MonitoredApp {
            name: self.name.clone(),
            short_name: short,
            process_name: proc_clean.clone(),
            kill_match: proc_clean.to_lowercase(),
            launch_path: self.launch_path.clone(),
            launch_args: self.launch_args.clone(),
            running: false,
            health: AppRunHealth::Stopped,
            status_detail: String::new(),
            process_count: 0,
            memory_mb: 0,
            enabled: self.enabled,
            is_custom: true,
        }
    }
}

/// Curated 1-click custom app presets (auto-detecting installed executable paths on this PC!).
pub fn recommended_custom_app_presets() -> Vec<CustomAppCheck> {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| format!(r"C:\Users\{user}\AppData\Local"));
    let roaming = std::env::var("APPDATA")
        .unwrap_or_else(|_| format!(r"C:\Users\{user}\AppData\Roaming"));

    vec![
        CustomAppCheck {
            id: "crew-chief".into(),
            name: "Crew Chief".into(),
            short_name: "CrewChief".into(),
            process_name: "CrewChiefV4".into(),
            launch_path: first_existing(&[
                r"C:\Program Files (x86)\Britton IT Ltd\CrewChiefV4\CrewChiefV4.exe".into(),
                r"C:\Program Files\Britton IT Ltd\CrewChiefV4\CrewChiefV4.exe".into(),
            ]),
            launch_args: String::new(),
            enabled: true,
        },
        CustomAppCheck {
            id: "trading-paints".into(),
            name: "Trading Paints".into(),
            short_name: "TPaints".into(),
            process_name: "Trading Paints".into(),
            launch_path: first_existing(&[
                r"C:\Program Files (x86)\Trading Paints\Trading Paints.exe".into(),
                r"C:\Program Files\Trading Paints\Trading Paints.exe".into(),
            ]),
            launch_args: String::new(),
            enabled: true,
        },
        CustomAppCheck {
            id: "ioverlay".into(),
            name: "iOverlay".into(),
            short_name: "iOverlay".into(),
            process_name: "iOverlay".into(),
            launch_path: first_existing(&[
                format!(r"{local}\iOverlay\iOverlay.exe"),
                r"C:\Program Files\iOverlay\iOverlay.exe".into(),
            ]),
            launch_args: String::new(),
            enabled: true,
        },
        CustomAppCheck {
            id: "kapps".into(),
            name: "Kapps".into(),
            short_name: "Kapps".into(),
            process_name: "Kapps".into(),
            launch_path: first_existing(&[
                format!(r"{local}\Programs\kapps\Kapps.exe"),
                format!(r"{roaming}\Kapps\Kapps.exe"),
            ]),
            launch_args: String::new(),
            enabled: true,
        },
        CustomAppCheck {
            id: "simpro-manager".into(),
            name: "SimPro Manager".into(),
            short_name: "SimPro".into(),
            process_name: "SimProManager".into(),
            launch_path: first_existing(&[
                r"C:\Program Files\SimProManager\SimProManager.exe".into(),
                r"C:\Program Files (x86)\SimProManager\SimProManager.exe".into(),
            ]),
            launch_args: String::new(),
            enabled: true,
        },
        CustomAppCheck {
            id: "vrs-telemetry".into(),
            name: "VRS Telemetry".into(),
            short_name: "VRS".into(),
            process_name: "VRSTelemetryLogger".into(),
            launch_path: first_existing(&[
                format!(r"{local}\VirtualRacingSchool\VRSTelemetryLogger.exe"),
            ]),
            launch_args: String::new(),
            enabled: true,
        },
    ]
}

impl MonitoredApp {
    pub fn is_healthy(&self) -> bool {
        self.running && self.health == AppRunHealth::Healthy
    }
}

#[derive(Clone, Debug)]
pub struct PingResult {
    pub label: String,
    pub host: String,
    pub latency_ms: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct SystemHealthSnapshot {
    pub cpu_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_free_gb: f32,
    pub apps: Vec<MonitoredApp>,
    pub pings: Vec<PingResult>,
}

fn first_existing(candidates: &[String]) -> String {
    for c in candidates {
        if !c.is_empty() && Path::new(c).exists() {
            return c.clone();
        }
    }
    candidates.first().cloned().unwrap_or_default()
}

fn find_racelab_exe(local: &str) -> String {
    let stub = format!(r"{local}\racelabapps\RacelabApps.exe");
    if Path::new(&stub).exists() {
        return stub;
    }
    let root = Path::new(local).join("racelabapps");
    if let Ok(entries) = std::fs::read_dir(&root) {
        let mut versions: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.is_dir() {
                    let candidate = p.join("RacelabApps.exe");
                    if candidate.exists() {
                        return Some(candidate.to_string_lossy().to_string());
                    }
                }
                None
            })
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return latest;
        }
    }
    String::new()
}

pub fn default_monitored_apps() -> Vec<MonitoredApp> {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| format!(r"C:\Users\{user}\AppData\Local"));
    let roaming = std::env::var("APPDATA")
        .unwrap_or_else(|_| format!(r"C:\Users\{user}\AppData\Roaming"));

    let mk = |name: &str,
              short_name: &str,
              process_name: &str,
              kill_match: &str,
              launch_path: String,
              launch_args: &str,
              enabled: bool| MonitoredApp {
        name: name.into(),
        short_name: short_name.into(),
        process_name: process_name.into(),
        kill_match: kill_match.into(),
        launch_path,
        launch_args: launch_args.into(),
        running: false,
        health: AppRunHealth::Stopped,
        status_detail: String::new(),
        process_count: 0,
        memory_mb: 0,
        enabled,
        is_custom: false,
    };

    vec![
        mk(
            "SimHub",
            "SimHub",
            "SimHubWPF",
            "simhubwpf",
            first_existing(&[
                r"C:\Program Files (x86)\SimHub\SimHubWPF.exe".into(),
                r"C:\Program Files\SimHub\SimHubWPF.exe".into(),
            ]),
            "",
            true,
        ),
        {
            let cc_path = first_existing(&[
                r"C:\Program Files (x86)\Britton IT Ltd\CrewChiefV4\CrewChiefV4.exe".into(),
                r"C:\Program Files\Britton IT Ltd\CrewChiefV4\CrewChiefV4.exe".into(),
            ]);
            let cc_installed = !cc_path.is_empty() && Path::new(&cc_path).exists();
            mk(
                "Crew Chief",
                "CrewChief",
                "CrewChiefV4",
                "crewchiefv4",
                cc_path,
                "",
                cc_installed,
            )
        },
        mk(
            "Marvin AIRA",
            "Marvin",
            "MarvinsAIRA",
            "marvinsaira",
            first_existing(&[
                r"C:\Program Files\Marvins Awesome iRacing App - Refactored\MarvinsAIRARefactored.exe".into(),
                r"C:\Program Files (x86)\Marvins Awesome iRacing App - Refactored\MarvinsAIRARefactored.exe".into(),
                r"C:\Program Files\Marvins Awesome iRacing App\MarvinsAIRA.exe".into(),
            ]),
            "",
            true,
        ),
        mk(
            "Racelab",
            "Racelab",
            "RacelabApps",
            "racelabapps",
            find_racelab_exe(&local),
            "",
            true,
        ),
        mk(
            "Garage 61",
            "Garage61",
            "garage61",
            "garage61",
            first_existing(&[
                format!(r"{roaming}\garage61-install\garage61-launcher.exe"),
                format!(r"{local}\garage61-install\garage61-launcher.exe"),
            ]),
            "",
            true,
        ),
        mk(
            "Fanatec App",
            "Fanatec",
            "Fanatec",
            "fanatec.exe",
            first_existing(&[
                r"C:\Program Files\Fanatec\FanatecUI\UI\Fanatec.exe".into(),
                r"C:\Program Files\Fanatec\Fanatec Control Panel\FanatecControlPanel.exe".into(),
            ]),
            "",
            true,
        ),
        mk(
            "SteelSeries GG",
            "Sonar/GG",
            "SteelSeriesGG",
            "steelseriesgg",
            first_existing(&[
                r"C:\Program Files\SteelSeries\GG\SteelSeriesGG.exe".into(),
                r"C:\Program Files\SteelSeries\GG\SteelSeriesGGEZ.exe".into(),
            ]),
            r#"-dataPath="C:\ProgramData\SteelSeries\GG" -dbEnv=production"#,
            true,
        ),
        mk(
            "MOZA Pit House",
            "MOZA",
            "MOZA Pit House",
            "moza pit house",
            first_existing(&[
                r"C:\Program Files (x86)\MOZA Pit House\MOZA Pit House.exe".into(),
                r"C:\Program Files\MOZA Pit House\MOZA Pit House.exe".into(),
            ]),
            "",
            false,
        ),
        mk(
            "Discord",
            "Discord",
            "Discord",
            "discord.exe",
            format!(r"{local}\Discord\Update.exe"),
            "--processStart Discord.exe --process-start-args --start-minimized",
            true,
        ),
        mk(
            "Steam",
            "Steam",
            "steam",
            "steam.exe",
            r"C:\Program Files (x86)\Steam\steam.exe".into(),
            "-silent",
            true,
        ),
    ]
}

pub struct SystemHealthMonitor {
    sys: System,
    disks: Disks,
    apps: Vec<MonitoredApp>,
}

impl SystemHealthMonitor {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_cpu_all();
        Self {
            sys,
            disks: Disks::new_with_refreshed_list(),
            apps: default_monitored_apps(),
        }
    }

    pub fn poll(
        &mut self,
        include_pings: bool,
        global_app_checks: &HashMap<String, bool>,
        custom_apps: &[CustomAppCheck],
    ) -> SystemHealthSnapshot {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        self.disks.refresh(true);

        // Sync user-defined custom app checks cleanly alongside built-in apps
        self.apps.retain(|a| !a.is_custom);
        for ca in custom_apps {
            if !self.apps.iter().any(|a| a.name.eq_ignore_ascii_case(&ca.name)) {
                self.apps.push(ca.to_monitored());
            }
        }

        for app in &mut self.apps {
            if let Some(&ov) = global_app_checks.get(&app.name) {
                app.enabled = ov;
            }
        }

        let cpu_pct = self.sys.global_cpu_usage();
        let ram_used_gb = self.sys.used_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
        let ram_total_gb = self.sys.total_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
        let disk_free_gb = self
            .disks
            .iter()
            .find(|d| d.mount_point().to_string_lossy().starts_with("C:"))
            .map(|d| d.available_space() as f32 / (1024.0 * 1024.0 * 1024.0))
            .unwrap_or(0.0);

        for app in &mut self.apps {
            let needle = app.process_name.to_lowercase();
            let is_racelab = app.name.eq_ignore_ascii_case("Racelab");
            let mut pids: Vec<u32> = Vec::new();
            let mut mem_bytes = 0u64;
            for (pid, proc_) in self.sys.processes() {
                let pname = proc_.name().to_string_lossy().to_lowercase();
                let exe_lc = proc_
                    .exe()
                    .map(|p| p.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let matched = if is_racelab {
                    pname.contains("racelab")
                        || exe_lc.contains(r"\racelabapps\")
                        || exe_lc.contains(r"\racelab\")
                } else {
                    pname.contains(&needle)
                };
                if matched {
                    pids.push(pid.as_u32());
                    mem_bytes += proc_.memory();
                    if app.launch_path.is_empty() {
                        if let Some(exe) = proc_.exe() {
                            app.launch_path = exe.to_string_lossy().to_string();
                        }
                    }
                }
            }
            app.process_count = pids.len();
            app.memory_mb = mem_bytes / (1024 * 1024);

            if pids.is_empty() {
                app.running = false;
                app.health = AppRunHealth::Stopped;
                app.status_detail.clear();
            } else {
                app.running = true;
                let hung = any_pid_window_hung(&pids);
                if is_racelab {
                    let server_ok = probe_local_port(8080);
                    if hung {
                        app.health = AppRunHealth::Degraded;
                        app.status_detail = "Hung window".into();
                    } else if !server_ok {
                        app.health = AppRunHealth::Degraded;
                        app.status_detail = "Server :8080 offline".into();
                    } else if pids.len() < 2 && app.memory_mb < 80 {
                        app.health = AppRunHealth::Degraded;
                        app.status_detail = "Stub / incomplete".into();
                    } else {
                        app.health = AppRunHealth::Healthy;
                        app.status_detail = format!("{}p · :8080 OK", pids.len());
                    }
                } else if hung {
                    app.health = AppRunHealth::Degraded;
                    app.status_detail = "Not responding".into();
                } else {
                    app.health = AppRunHealth::Healthy;
                    app.status_detail.clear();
                }
            }
        }

        let pings = if include_pings {
            vec![
                tcp_ping("iRacing", "members-ng.iracing.com:443"),
                tcp_ping("LMU / Steam", "store.steampowered.com:443"),
                tcp_ping("Cloudflare", "1.1.1.1:443"),
            ]
        } else {
            Vec::new()
        };

        SystemHealthSnapshot {
            cpu_pct,
            ram_used_gb,
            ram_total_gb,
            disk_free_gb,
            apps: self.apps.clone(),
            pings,
        }
    }
}

fn probe_local_port(port: u16) -> bool {
    for addr in [format!("127.0.0.1:{port}"), format!("[::1]:{port}")] {
        if let Ok(mut it) = addr.to_socket_addrs() {
            if let Some(sa) = it.next() {
                if TcpStream::connect_timeout(&sa, Duration::from_millis(120)).is_ok() {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(windows)]
fn any_pid_window_hung(pids: &[u32]) -> bool {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsHungAppWindow, IsWindowVisible,
    };
    use windows::core::BOOL;

    struct Ctx<'a> {
        pids: &'a [u32],
        hung: bool,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx<'_>) };
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if ctx.pids.contains(&pid)
                && IsWindowVisible(hwnd).as_bool()
                && IsHungAppWindow(hwnd).as_bool()
            {
                ctx.hung = true;
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let mut ctx = Ctx { pids, hung: false };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.hung
}

#[cfg(not(windows))]
fn any_pid_window_hung(_pids: &[u32]) -> bool {
    false
}

fn tcp_ping(label: &str, host: &str) -> PingResult {
    let latency_ms = host
        .to_socket_addrs()
        .ok()
        .and_then(|mut it| it.next())
        .and_then(|addr| {
            let t0 = Instant::now();
            TcpStream::connect_timeout(&addr, Duration::from_millis(1200))
                .ok()
                .map(|_| t0.elapsed().as_millis() as u64)
        });
    PingResult {
        label: label.into(),
        host: host.into(),
        latency_ms,
    }
}

/// Launches an app minimized in the background (`SW_SHOWMINNOACTIVE`, never stealing focus from your sim).
pub fn launch_app(path: &str) -> Result<String, String> {
    launch_app_minimized(path, "", "")
}

/// Launches an executable minimized in the background (`SW_SHOWMINNOACTIVE`) and runs a short
/// 4-second background watchdog to gently minimize any splash/main window it spawns so your sim stays focused.
pub fn launch_app_minimized(path: &str, args: &str, process_hint: &str) -> Result<String, String> {
    if path.is_empty() || !Path::new(path).exists() {
        return Err(format!("Executable not found: {path}"));
    }

    let label = Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string());

    #[cfg(windows)]
    {
        let path_owned = path.to_string();
        let args_owned = args.to_string();
        let dir = Path::new(path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let needle = if !process_hint.is_empty() {
            process_hint.to_lowercase()
        } else {
            label.to_lowercase()
        };

        // Run ShellExecuteW + anti-focus-steal watchdog on a dedicated STA worker thread
        // so ShellExecuteW never pumps nested Win32 messages inside GPUI's WndProc.
        std::thread::spawn(move || {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
            };
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWMINNOACTIVE;
            use windows::core::PCWSTR;

            let op_w: Vec<u16> = "open\0".encode_utf16().collect();
            let file_w: Vec<u16> = path_owned.encode_utf16().chain(Some(0)).collect();
            let args_w: Vec<u16> = args_owned.encode_utf16().chain(Some(0)).collect();
            let dir_w: Vec<u16> = dir.encode_utf16().chain(Some(0)).collect();

            unsafe {
                let com_ok =
                    CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
                let _ = ShellExecuteW(
                    None,
                    PCWSTR(op_w.as_ptr()),
                    PCWSTR(file_w.as_ptr()),
                    if args_owned.is_empty() {
                        PCWSTR::null()
                    } else {
                        PCWSTR(args_w.as_ptr())
                    },
                    if dir.is_empty() {
                        PCWSTR::null()
                    } else {
                        PCWSTR(dir_w.as_ptr())
                    },
                    SW_SHOWMINNOACTIVE,
                );
                if com_ok {
                    CoUninitialize();
                }
            }

            for _ in 0..16 {
                std::thread::sleep(Duration::from_millis(250));
                minimize_windows_for_process(&needle);
            }
        });
    }

    Ok(format!("Launched {label} minimized in background"))
}

/// Cleanly terminates all matching processes for a companion app (used by Per-Game "Must Be Stopped" policies,
/// e.g. stopping Marvin AIRA automatically before launching non-iRacing sims). Never kills Windows system services.
pub fn stop_app(app: &MonitoredApp) -> Result<String, String> {
    let name = app.name.clone();
    let kill_needle = if !app.kill_match.is_empty() {
        app.kill_match.to_lowercase()
    } else {
        app.process_name.to_lowercase()
    };
    if kill_needle.is_empty() {
        return Err(format!("No process match configured for {name}"));
    }

    let mut sys = System::new_all();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut killed = 0usize;
    for proc_ in sys.processes().values() {
        let pname = proc_.name().to_string_lossy().to_lowercase();
        let matched = if kill_needle.ends_with(".exe") {
            pname == kill_needle
        } else {
            pname.contains(&kill_needle) && !pname.contains("service") && !pname.contains("rigmaster")
        };
        if matched && proc_.kill() {
            killed += 1;
        }
    }
    if killed > 0 {
        Ok(format!("Stopped {name} ({killed} process(es))"))
    } else {
        Ok(format!("{name} already stopped"))
    }
}

/// Cleanly kills all matching processes for a companion app and relaunches it minimized in the background.
pub fn restart_app_minimized(app: &MonitoredApp) -> Result<String, String> {
    if app.launch_path.is_empty() || !Path::new(&app.launch_path).exists() {
        return Err(format!("Executable not found for {}: {}", app.name, app.launch_path));
    }

    let name = app.name.clone();
    let kill_needle = if !app.kill_match.is_empty() {
        app.kill_match.to_lowercase()
    } else {
        app.process_name.to_lowercase()
    };
    let launch_path = app.launch_path.clone();
    let launch_args = app.launch_args.clone();
    let proc_hint = app.process_name.clone();

    std::thread::spawn(move || {
        let mut sys = System::new_all();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        for proc_ in sys.processes().values() {
            let pname = proc_.name().to_string_lossy().to_lowercase();
            // Match exact exe or prefix, while never killing Windows system services like FanatecService
            let matched = if kill_needle.ends_with(".exe") {
                pname == kill_needle
            } else {
                pname.contains(&kill_needle) && !pname.contains("service")
            };
            if matched {
                let _ = proc_.kill();
            }
        }
        std::thread::sleep(Duration::from_millis(650));
        let _ = launch_app_minimized(&launch_path, &launch_args, &proc_hint);
    });

    Ok(format!("Restarting {name} minimized in background…"))
}

#[cfg(windows)]
fn minimize_windows_for_process(needle_lower: &str) {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_SHOWMINNOACTIVE,
        ShowWindow,
    };
    use windows::core::BOOL;

    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut pids = Vec::new();
    for (pid, proc_) in sys.processes() {
        let pname = proc_.name().to_string_lossy().to_lowercase();
        if pname.contains(needle_lower) && !pname.contains("rigmaster") {
            pids.push(pid.as_u32());
        }
    }
    if pids.is_empty() {
        return;
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let pids = unsafe { &*(lparam.0 as *const Vec<u32>) };
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pids.contains(&pid) && IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
            }
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&pids as *const Vec<u32> as isize));
    }
}

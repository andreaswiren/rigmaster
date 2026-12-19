use serde::{Deserialize, Serialize};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MonitoredApp {
    pub name: String,
    pub short_name: String,
    pub process_name: String,
    pub kill_match: String,
    pub launch_path: String,
    pub launch_args: String,
    pub running: bool,
    pub memory_mb: u64,
    pub enabled: bool,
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

pub fn default_monitored_apps() -> Vec<MonitoredApp> {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| format!(r"C:\Users\{user}\AppData\Local"));
    let roaming = std::env::var("APPDATA")
        .unwrap_or_else(|_| format!(r"C:\Users\{user}\AppData\Roaming"));

    vec![
        MonitoredApp {
            name: "SimHub".into(),
            short_name: "SimHub".into(),
            process_name: "SimHubWPF".into(),
            kill_match: "simhubwpf".into(),
            launch_path: first_existing(&[
                r"C:\Program Files (x86)\SimHub\SimHubWPF.exe".into(),
                r"C:\Program Files\SimHub\SimHubWPF.exe".into(),
            ]),
            launch_args: String::new(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Marvin AIRA".into(),
            short_name: "Marvin".into(),
            process_name: "MarvinsAIRA".into(),
            kill_match: "marvinsaira".into(),
            launch_path: first_existing(&[
                r"C:\Program Files\Marvins Awesome iRacing App - Refactored\MarvinsAIRARefactored.exe".into(),
                r"C:\Program Files (x86)\Marvins Awesome iRacing App - Refactored\MarvinsAIRARefactored.exe".into(),
                r"C:\Program Files\Marvins Awesome iRacing App\MarvinsAIRA.exe".into(),
            ]),
            launch_args: String::new(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Racelab".into(),
            short_name: "Racelab".into(),
            process_name: "RaceLabApps".into(),
            kill_match: "racelabapps".into(),
            launch_path: first_existing(&[
                format!(r"{local}\racelabapps\RacelabApps.exe"),
            ]),
            launch_args: String::new(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Garage 61".into(),
            short_name: "Garage61".into(),
            process_name: "garage61".into(),
            kill_match: "garage61".into(),
            launch_path: first_existing(&[
                format!(r"{roaming}\garage61-install\garage61-launcher.exe"),
                format!(r"{local}\garage61-install\garage61-launcher.exe"),
            ]),
            launch_args: String::new(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Fanatec App".into(),
            short_name: "Fanatec".into(),
            process_name: "Fanatec".into(),
            kill_match: "fanatec.exe".into(),
            launch_path: first_existing(&[
                r"C:\Program Files\Fanatec\FanatecUI\UI\Fanatec.exe".into(),
                r"C:\Program Files\Fanatec\Fanatec Control Panel\FanatecControlPanel.exe".into(),
            ]),
            launch_args: String::new(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "SteelSeries GG".into(),
            short_name: "Sonar/GG".into(),
            process_name: "SteelSeriesGG".into(),
            kill_match: "steelseriesgg".into(),
            launch_path: first_existing(&[
                r"C:\Program Files\SteelSeries\GG\SteelSeriesGG.exe".into(),
                r"C:\Program Files\SteelSeries\GG\SteelSeriesGGEZ.exe".into(),
            ]),
            launch_args: r#"-dataPath="C:\ProgramData\SteelSeries\GG" -dbEnv=production"#.into(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "MOZA Pit House".into(),
            short_name: "MOZA".into(),
            process_name: "MOZA Pit House".into(),
            kill_match: "moza pit house".into(),
            launch_path: first_existing(&[
                r"C:\Program Files (x86)\MOZA Pit House\MOZA Pit House.exe".into(),
                r"C:\Program Files\MOZA Pit House\MOZA Pit House.exe".into(),
            ]),
            launch_args: String::new(),
            running: false,
            memory_mb: 0,
            enabled: false,
        },
        MonitoredApp {
            name: "Discord".into(),
            short_name: "Discord".into(),
            process_name: "Discord".into(),
            kill_match: "discord.exe".into(),
            launch_path: format!(r"{local}\Discord\Update.exe"),
            launch_args: "--processStart Discord.exe --process-start-args --start-minimized".into(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Steam".into(),
            short_name: "Steam".into(),
            process_name: "steam".into(),
            kill_match: "steam.exe".into(),
            launch_path: r"C:\Program Files (x86)\Steam\steam.exe".into(),
            launch_args: "-silent".into(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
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

    pub fn poll(&mut self, include_pings: bool) -> SystemHealthSnapshot {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        self.disks.refresh(true);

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
            let mut found = false;
            let mut mem_bytes = 0u64;
            for proc_ in self.sys.processes().values() {
                let pname = proc_.name().to_string_lossy().to_lowercase();
                if pname.contains(&needle) {
                    found = true;
                    mem_bytes += proc_.memory();
                    if app.launch_path.is_empty() {
                        if let Some(exe) = proc_.exe() {
                            app.launch_path = exe.to_string_lossy().to_string();
                        }
                    }
                }
            }
            app.running = found;
            app.memory_mb = mem_bytes / (1024 * 1024);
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

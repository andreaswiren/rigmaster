use serde::{Deserialize, Serialize};
use std::net::{TcpStream, ToSocketAddrs};
use std::process::Command;
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MonitoredApp {
    pub name: String,
    pub process_name: String,
    pub launch_path: String,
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

pub fn default_monitored_apps() -> Vec<MonitoredApp> {
    let user = std::env::var("USERNAME").unwrap_or_default();
    vec![
        MonitoredApp {
            name: "Discord".into(),
            process_name: "Discord".into(),
            launch_path: format!(r"C:\Users\{user}\AppData\Local\Discord\Update.exe"),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Steam".into(),
            process_name: "steam".into(),
            launch_path: r"C:\Program Files (x86)\Steam\steam.exe".into(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "SimHub".into(),
            process_name: "SimHubWPF".into(),
            launch_path: r"C:\Program Files (x86)\SimHub\SimHubWPF.exe".into(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "SteelSeries GG".into(),
            process_name: "SteelSeriesGG".into(),
            launch_path: r"C:\Program Files\SteelSeries\GG\SteelSeriesGG.exe".into(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Fanatec App".into(),
            process_name: "Fanatec".into(),
            launch_path: r"C:\Program Files\Fanatec\Fanatec Control Panel\FanatecControlPanel.exe".into(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Marvin AIRA".into(),
            process_name: "MarvinsAIRA".into(),
            launch_path: String::new(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Racelab".into(),
            process_name: "RaceLabApps".into(),
            launch_path: String::new(),
            running: false,
            memory_mb: 0,
            enabled: true,
        },
        MonitoredApp {
            name: "Garage 61".into(),
            process_name: "garage61".into(),
            launch_path: String::new(),
            running: false,
            memory_mb: 0,
            enabled: false,
        },
        MonitoredApp {
            name: "MOZA Pit House".into(),
            process_name: "MOZA Pit House".into(),
            launch_path: String::new(),
            running: false,
            memory_mb: 0,
            enabled: false,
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

pub fn launch_app(path: &str) -> Result<String, String> {
    if path.is_empty() || !std::path::Path::new(path).exists() {
        return Err(format!("Executable not found: {path}"));
    }
    Command::new(path).spawn().map_err(|e| e.to_string())?;
    Ok(format!("Launched {path}"))
}

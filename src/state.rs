use crate::backend::{
    audio_meter::AudioMeterSnapshot,
    audio_sonar::SonarStatus,
    config_timeline::ConfigTimelineSnapshot,
    hardware_inputs::{HardwareTelemetrySnapshot, MozaHandbrakeConfig},
    marvin_ffb::MarvinComplianceSnapshot,
    nvidia_surround::DisplayComplianceReport,
    paths,
    simhub::SimHubComplianceSnapshot,
    system_health::SystemHealthSnapshot,
};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActiveWorkspace {
    Cockpit,
    Displays,
    Audio,
    Hardware,
    Compliance,
    Timeline,
    Settings,
}

impl ActiveWorkspace {
    pub fn all() -> &'static [ActiveWorkspace] {
        &[
            Self::Cockpit,
            Self::Displays,
            Self::Audio,
            Self::Hardware,
            Self::Compliance,
            Self::Timeline,
            Self::Settings,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Cockpit => "Cockpit",
            Self::Displays => "Displays & NV",
            Self::Audio => "Audio & Overlay",
            Self::Hardware => "Hardware Live",
            Self::Compliance => "Marvin & SimHub",
            Self::Timeline => "Config Timeline",
            Self::Settings => "Settings",
        }
    }

    pub fn short_icon(&self) -> &'static str {
        match self {
            Self::Cockpit => "⌂",
            Self::Displays => "▣",
            Self::Audio => "♪",
            Self::Hardware => "◎",
            Self::Compliance => "⚡",
            Self::Timeline => "◷",
            Self::Settings => "⚙",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OverlaySettings {
    pub preferred_device: Option<String>,
    pub db_mode: bool,
    pub compact_mode: bool,
    pub always_on_top: bool,
    pub opacity: f32, // 0.35..1.0
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            preferred_device: None,
            db_mode: true,
            compact_mode: false,
            always_on_top: true,
            opacity: 0.86,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedSettings {
    pub active_display_profile: Option<String>,
    pub handbrake: MozaHandbrakeConfig,
    pub overlay: OverlaySettings,
    pub cockpit_cards_visible: Vec<String>,
    #[serde(default = "default_true")]
    pub start_minimized: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub autostart_initialized: bool,
}

impl Default for PersistedSettings {
    fn default() -> Self {
        Self {
            active_display_profile: None,
            handbrake: MozaHandbrakeConfig::default(),
            overlay: OverlaySettings::default(),
            cockpit_cards_visible: vec![
                "health".into(),
                "surround".into(),
                "audio".into(),
                "hardware".into(),
                "timeline".into(),
            ],
            start_minimized: true,
            close_to_tray: true,
            autostart_initialized: false,
        }
    }
}

impl PersistedSettings {
    pub fn load() -> Self {
        let p = paths::app_data_dir().join("rigmaster-v2.json");
        std::fs::read_to_string(p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = paths::app_data_dir().join("rigmaster-v2.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, json);
        }
    }
}

#[derive(Clone, Default)]
pub struct SharedSnapshot {
    pub system: SystemHealthSnapshot,
    pub audio_meter: AudioMeterSnapshot,
    pub sonar: SonarStatus,
    pub displays: DisplayComplianceReport,
    pub hardware: HardwareTelemetrySnapshot,
    pub timeline: ConfigTimelineSnapshot,
    pub marvin: MarvinComplianceSnapshot,
    pub simhub: SimHubComplianceSnapshot,
    pub last_toast: Option<String>,
}

impl SharedSnapshot {
    pub fn total_drifts(&self) -> usize {
        let mut n = 0;
        if !self.displays.compliant {
            n += self.displays.issues.len().max(1);
        }
        if self.sonar.gg_installed && !self.sonar.healthy() {
            n += 1;
        }
        n += self.timeline.drifted_count();
        n += self.marvin.drifted_contexts.len();
        n += self.system.apps.iter().filter(|a| a.enabled && !a.running).count();
        n
    }
}

#[derive(Clone)]
pub struct AppBackend {
    pub snapshot: Arc<RwLock<SharedSnapshot>>,
    pub settings: Arc<RwLock<PersistedSettings>>,
    pub audio_device_request: Arc<RwLock<Option<Option<String>>>>,
    pub recalibrate_hw_flag: Arc<RwLock<bool>>,
}

impl AppBackend {
    pub fn start() -> Self {
        let mut loaded = PersistedSettings::load();
        if !loaded.autostart_initialized {
            let _ = crate::backend::autostart::set_autostart(true, loaded.start_minimized);
            loaded.autostart_initialized = true;
            loaded.save();
        }
        let settings = Arc::new(RwLock::new(loaded));
        let snapshot = Arc::new(RwLock::new(SharedSnapshot::default()));
        let audio_device_request = Arc::new(RwLock::new(None));
        let recalibrate_hw_flag = Arc::new(RwLock::new(false));

        let backend = Self {
            snapshot: snapshot.clone(),
            settings: settings.clone(),
            audio_device_request: audio_device_request.clone(),
            recalibrate_hw_flag: recalibrate_hw_flag.clone(),
        };

        // Fast 30Hz polling thread: WASAPI per-channel audio meter + Hardware HID/Joystick inputs
        {
            let snap = snapshot.clone();
            let sets = settings.clone();
            let dev_req = audio_device_request.clone();
            let recal_flag = recalibrate_hw_flag.clone();
            std::thread::spawn(move || {
                #[cfg(windows)]
                let mut meter = {
                    let pref = sets.read().overlay.preferred_device.clone();
                    crate::backend::audio_meter::WasapiAudioMeter::new(pref)
                };
                let fanatec_bridge = crate::backend::hardware_inputs::FanatecBridge::try_load();
                let mut hw_poller = crate::backend::hardware_inputs::LiveHardwarePoller::new();
                let mut tick: u64 = 0;
                let mut cached_fanatec = fanatec_bridge
                    .as_ref()
                    .map(|b| b.snapshot())
                    .unwrap_or_default();

                loop {
                    #[cfg(windows)]
                    {
                        if let Some(req) = dev_req.write().take() {
                            meter.select_device(req);
                        }
                        let audio = meter.poll();
                        snap.write().audio_meter = audio;
                    }

                    if tick % 90 == 0 {
                        if let Some(b) = &fanatec_bridge {
                            cached_fanatec = b.snapshot();
                        }
                    }

                    if *recal_flag.read() {
                        *recal_flag.write() = false;
                        hw_poller.recalibrate_rest();
                    }
                    let hb_cfg = sets.read().handbrake.clone();
                    let hw = hw_poller.poll(&hb_cfg, cached_fanatec.clone());
                    snap.write().hardware = hw;

                    tick = tick.wrapping_add(1);
                    std::thread::sleep(std::time::Duration::from_millis(33));
                }
            });
        }

        // Fast startup + 3s local polling thread (NO blocking network calls!)
        {
            let snap = snapshot.clone();
            let sets = settings.clone();
            std::thread::spawn(move || {
                let mut sys_mon = crate::backend::system_health::SystemHealthMonitor::new();
                loop {
                    let disp_prof = sets.read().active_display_profile.clone();
                    let displays = crate::backend::nvidia_surround::build_compliance_report(disp_prof.as_deref());
                    snap.write().displays = displays;

                    let timeline = crate::backend::config_timeline::scan_and_update_timeline();
                    let simhub = crate::backend::simhub::load_simhub_snapshot(&timeline);
                    {
                        let mut w = snap.write();
                        w.timeline = timeline;
                        w.simhub = simhub;
                    }

                    let marvin = crate::backend::marvin_ffb::load_marvin_snapshot();
                    snap.write().marvin = marvin;

                    let mut system = sys_mon.poll(false);
                    {
                        let mut w = snap.write();
                        system.pings = w.system.pings.clone();
                        w.system = system;
                    }

                    std::thread::sleep(std::time::Duration::from_secs(3));
                }
            });
        }

        // Separate network / local HTTP polling thread: SteelSeries Sonar + TCP pings
        {
            let snap = snapshot.clone();
            std::thread::spawn(move || {
                let mut sys_mon = crate::backend::system_health::SystemHealthMonitor::new();
                loop {
                    let sonar = crate::backend::audio_sonar::check_sonar_status();
                    snap.write().sonar = sonar;

                    let ping_snap = sys_mon.poll(true);
                    snap.write().system.pings = ping_snap.pings;

                    std::thread::sleep(std::time::Duration::from_secs(8));
                }
            });
        }

        backend
    }

    pub fn set_toast(&self, msg: impl Into<String>) {
        self.snapshot.write().last_toast = Some(msg.into());
    }

    pub fn request_recalibrate_hw(&self) {
        *self.recalibrate_hw_flag.write() = true;
        self.set_toast("Re-zeroed resting axis baselines for wheel, pedals & handbrake");
    }

    pub fn request_audio_device(&self, dev: Option<String>) {
        self.settings.write().overlay.preferred_device = dev.clone();
        self.settings.read().save();
        *self.audio_device_request.write() = Some(dev);
    }

    pub fn force_refresh_slow(&self) {
        let snap = self.snapshot.clone();
        let sets = self.settings.clone();
        std::thread::spawn(move || {
            let disp_prof = sets.read().active_display_profile.clone();
            let displays = crate::backend::nvidia_surround::build_compliance_report(disp_prof.as_deref());
            let timeline = crate::backend::config_timeline::scan_and_update_timeline();
            let marvin = crate::backend::marvin_ffb::load_marvin_snapshot();
            let simhub = crate::backend::simhub::load_simhub_snapshot(&timeline);
            let sonar = crate::backend::audio_sonar::check_sonar_status();
            let mut w = snap.write();
            w.displays = displays;
            w.timeline = timeline;
            w.marvin = marvin;
            w.simhub = simhub;
            w.sonar = sonar;
        });
    }
}

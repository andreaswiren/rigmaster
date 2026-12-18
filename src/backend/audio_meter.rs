use serde::{Deserialize, Serialize};

pub const DB_FLOOR: f32 = -60.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioRenderDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub channel_count: usize,
}

#[derive(Clone, Debug)]
pub struct AudioMeterSnapshot {
    pub device_id: String,
    pub device_name: String,
    pub channel_labels: Vec<String>,
    pub peaks: Vec<f32>,
    pub peak_holds: Vec<f32>,
    pub devices: Vec<AudioRenderDevice>,
    pub error: Option<String>,
}

impl Default for AudioMeterSnapshot {
    fn default() -> Self {
        Self {
            device_id: String::new(),
            device_name: "Default Output".into(),
            channel_labels: channel_labels(2),
            peaks: vec![0.0; 2],
            peak_holds: vec![0.0; 2],
            devices: Vec::new(),
            error: None,
        }
    }
}

pub fn channel_labels(n: usize) -> Vec<String> {
    match n {
        1 => vec!["Mono".into()],
        2 => vec!["FL".into(), "FR".into()],
        3 => vec!["FL".into(), "FR".into(), "LFE".into()],
        4 => vec!["FL".into(), "FR".into(), "RL".into(), "RR".into()],
        5 => vec!["FL".into(), "FR".into(), "C".into(), "RL".into(), "RR".into()],
        6 => vec!["FL".into(), "FR".into(), "C".into(), "LFE".into(), "RL".into(), "RR".into()],
        7 => vec![
            "FL".into(), "FR".into(), "C".into(), "LFE".into(),
            "RL".into(), "RR".into(), "RC".into(),
        ],
        8 => vec![
            "FL".into(), "FR".into(), "C".into(), "LFE".into(),
            "RL".into(), "RR".into(), "SL".into(), "SR".into(),
        ],
        _ => (1..=n).map(|i| format!("Ch{i}")).collect(),
    }
}

pub fn amp_to_db(amp: f32) -> f32 {
    if amp <= 1e-6 {
        f32::NEG_INFINITY
    } else {
        20.0 * amp.log10()
    }
}

pub fn amp_to_frac(amp: f32) -> f32 {
    let db = amp_to_db(amp);
    if !db.is_finite() {
        return 0.0;
    }
    ((db - DB_FLOOR) / (0.0 - DB_FLOOR)).clamp(0.0, 1.0)
}

/// Native Windows Core Audio (`IAudioMeterInformation`) per-channel peak meter.
/// Mirrors `sound_overlay.py` directly in Rust with zero loopback capture and negligible CPU.
#[cfg(windows)]
pub struct WasapiAudioMeter {
    selected_name: Option<String>,
    devices: Vec<AudioRenderDevice>,
    active_id: String,
    active_name: String,
    channel_count: usize,
    peak_holds: Vec<f32>,
    meter: Option<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation>,
    com_init: bool,
}

#[cfg(windows)]
impl WasapiAudioMeter {
    pub fn new(preferred_device: Option<String>) -> Self {
        let com_init = unsafe {
            use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
            CoInitializeEx(None, COINIT_MULTITHREADED).is_ok()
        };
        let mut s = Self {
            selected_name: preferred_device,
            devices: Vec::new(),
            active_id: String::new(),
            active_name: String::new(),
            channel_count: 2,
            peak_holds: vec![0.0; 2],
            meter: None,
            com_init,
        };
        s.refresh_devices();
        s
    }

    pub fn select_device(&mut self, name: Option<String>) {
        self.selected_name = name;
        self.refresh_devices();
    }

    pub fn refresh_devices(&mut self) {
        use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
        use windows::Win32::Media::Audio::{
            DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
        };
        use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};

        self.devices.clear();
        self.meter = None;

        unsafe {
            let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return;
            };

            let default_id = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .ok()
                .and_then(|d| d.GetId().ok())
                .and_then(|pw| {
                    let s = pw.to_string().ok();
                    CoTaskMemFree(Some(pw.0 as *const _));
                    s
                })
                .unwrap_or_default();

            let Ok(collection) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
                return;
            };
            let count = collection.GetCount().unwrap_or(0);

            let mut raw_list = Vec::new();
            for i in 0..count {
                let Ok(dev) = collection.Item(i) else { continue };
                let id = dev
                    .GetId()
                    .ok()
                    .and_then(|pw| {
                        let s = pw.to_string().ok();
                        CoTaskMemFree(Some(pw.0 as *const _));
                        s
                    })
                    .unwrap_or_default();

                let friendly = dev
                    .OpenPropertyStore(STGM_READ)
                    .ok()
                    .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName).ok())
                    .and_then(|pv| {
                        PropVariantToStringAlloc(&pv).ok().and_then(|pw| {
                            let s = pw.to_string().ok();
                            CoTaskMemFree(Some(pw.0 as *const _));
                            s
                        })
                    })
                    .unwrap_or_else(|| format!("Audio Output {}", i + 1));

                let meter: Option<IAudioMeterInformation> = dev.Activate(CLSCTX_ALL, None).ok();
                let ch_count = meter
                    .as_ref()
                    .and_then(|m| m.GetMeteringChannelCount().ok())
                    .map(|c| (c as usize).max(1))
                    .unwrap_or(2);

                let is_default = !default_id.is_empty() && id == default_id;
                self.devices.push(AudioRenderDevice {
                    id: id.clone(),
                    name: friendly.clone(),
                    is_default,
                    channel_count: ch_count,
                });
                raw_list.push((id, friendly, is_default, ch_count, meter));
            }

            // Sort default first, then alphabetically
            self.devices
                .sort_by(|a, b| (!a.is_default).cmp(&(!b.is_default)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));

            // Pick preferred device or default
            let chosen_idx = self
                .selected_name
                .as_ref()
                .and_then(|want| raw_list.iter().position(|r| r.1.eq_ignore_ascii_case(want) || r.1.contains(want.as_str())))
                .or_else(|| raw_list.iter().position(|r| r.2))
                .or_else(|| if raw_list.is_empty() { None } else { Some(0) });

            if let Some(idx) = chosen_idx {
                let (id, name, _, ch, meter) = raw_list.swap_remove(idx);
                self.active_id = id;
                self.active_name = name;
                self.channel_count = ch.max(1);
                self.peak_holds = vec![0.0; self.channel_count];
                self.meter = meter;
            }
        }
    }

    pub fn poll(&mut self) -> AudioMeterSnapshot {
        let mut peaks = vec![0.0f32; self.channel_count.max(1)];
        let mut err = None;

        if let Some(meter) = &self.meter {
            let res = unsafe { meter.GetChannelsPeakValues(&mut peaks) };
            if let Err(e) = res {
                err = Some(format!("Meter read failed: {e}"));
                self.refresh_devices();
            }
        } else {
            err = Some("No active render device".into());
        }

        if self.peak_holds.len() != peaks.len() {
            self.peak_holds = vec![0.0; peaks.len()];
        }

        for (i, &amp) in peaks.iter().enumerate() {
            let frac = amp_to_frac(amp);
            if frac >= self.peak_holds[i] {
                self.peak_holds[i] = frac;
            } else {
                self.peak_holds[i] = (self.peak_holds[i] - 0.025).max(frac);
            }
        }

        AudioMeterSnapshot {
            device_id: self.active_id.clone(),
            device_name: self.active_name.clone(),
            channel_labels: channel_labels(peaks.len()),
            peaks,
            peak_holds: self.peak_holds.clone(),
            devices: self.devices.clone(),
            error: err,
        }
    }
}

#[cfg(windows)]
impl Drop for WasapiAudioMeter {
    fn drop(&mut self) {
        self.meter = None;
        if self.com_init {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

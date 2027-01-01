use serde::{Deserialize, Serialize};
use std::time::Instant;

pub const DB_FLOOR: f32 = -60.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioRenderDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub channel_count: usize,
}

/// Live audio stream codec, endpoint format, and actively-playing channel topology
/// (e.g. `2.0 Stereo`, `2.1`, `5.1`, `7.1`, `PCM`, `DTS`, `Dolby AC-3`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AudioStreamFormat {
    /// Codec reported by endpoint mix format (`PCM`, `Dolby AC-3`, `Dolby Digital+`, `Dolby TrueHD`, `DTS`, `DTS-HD`, etc.)
    pub codec: String,
    /// Endpoint channel layout from `dwChannelMask` / channel count (`2.0`, `2.1`, `5.1`, `7.1`, etc.)
    pub endpoint_layout: String,
    /// Real-time active playing signal layout over a 2.5s activity hold (`Idle`, `1.0 Mono`, `2.0`, `2.1`, `5.1`, `7.1`, or bitstream codec)
    pub active_layout: String,
    /// True when the endpoint is carrying a compressed bitstream (DTS / Dolby AC-3 / E-AC-3 / TrueHD)
    pub is_bitstream: bool,
    pub sample_rate_hz: u32,
    pub bits_per_sample: u16,
    pub is_float: bool,
    pub active_channels_count: usize,
}

impl AudioStreamFormat {
    /// Short badge describing what is actively playing right now (e.g. `2.0 PCM`, `5.1 PCM`, `7.1 PCM`, `DTS 5.1`, `Idle`).
    pub fn live_playing_badge(&self) -> String {
        if self.is_bitstream {
            if self.endpoint_layout.is_empty() {
                self.codec.clone()
            } else {
                format!("{} {}", self.codec, self.endpoint_layout)
            }
        } else if self.active_layout.is_empty() || self.active_layout == "Idle" {
            "Idle".into()
        } else {
            let codec = if self.codec.is_empty() { "PCM" } else { self.codec.as_str() };
            format!("{} {codec}", self.active_layout)
        }
    }

    /// Compact hardware endpoint spec (e.g. `7.1 PCM · 48kHz 32f`).
    pub fn endpoint_spec_badge(&self) -> String {
        let layout = if self.endpoint_layout.is_empty() {
            "2.0"
        } else {
            self.endpoint_layout.as_str()
        };
        let codec = if self.codec.is_empty() {
            "PCM"
        } else {
            self.codec.as_str()
        };
        let khz = if self.sample_rate_hz > 0 {
            if self.sample_rate_hz % 1000 == 0 {
                format!("{}kHz", self.sample_rate_hz / 1000)
            } else {
                format!("{:.1}kHz", self.sample_rate_hz as f32 / 1000.0)
            }
        } else {
            String::new()
        };
        let bits = if self.bits_per_sample > 0 {
            if self.is_float {
                format!("{}f", self.bits_per_sample)
            } else {
                format!("{}b", self.bits_per_sample)
            }
        } else {
            String::new()
        };
        if khz.is_empty() {
            format!("{layout} {codec}")
        } else if bits.is_empty() {
            format!("{layout} {codec} · {khz}")
        } else {
            format!("{layout} {codec} · {khz} {bits}")
        }
    }
}

#[derive(Clone, Debug)]
pub struct AudioMeterSnapshot {
    pub device_id: String,
    pub device_name: String,
    pub channel_labels: Vec<String>,
    pub peaks: Vec<f32>,
    pub peak_holds: Vec<f32>,
    pub format: AudioStreamFormat,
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
            format: AudioStreamFormat {
                codec: "PCM".into(),
                endpoint_layout: "2.0".into(),
                active_layout: "Idle".into(),
                is_bitstream: false,
                sample_rate_hz: 48000,
                bits_per_sample: 32,
                is_float: true,
                active_channels_count: 0,
            },
            devices: Vec::new(),
            error: None,
        }
    }
}

/// Maps Windows `dwChannelMask` + channel count into clean audio layout notation (`2.0`, `2.1`, `5.1`, `7.1`, etc.).
pub fn format_endpoint_layout(ch_count: usize, ch_mask: u32) -> String {
    let has_lfe = (ch_mask & 0x0000_0008) != 0; // SPEAKER_LOW_FREQUENCY
    match ch_count {
        1 => "1.0".into(),
        2 => "2.0".into(),
        3 => if has_lfe { "2.1".into() } else { "3.0".into() },
        4 => if has_lfe { "3.1".into() } else { "4.0".into() },
        5 => if has_lfe { "4.1".into() } else { "5.0".into() },
        6 => if has_lfe || ch_mask == 0 { "5.1".into() } else { "6.0".into() },
        7 => if has_lfe { "6.1".into() } else { "7.0".into() },
        8 => if has_lfe || ch_mask == 0 { "7.1".into() } else { "8.0".into() },
        n => format!("{n}ch"),
    }
}

/// Classifies the currently playing audio topology (`2.0`, `2.1`, `5.1`, `7.1`, etc.) from per-channel
/// recent activity flags matching `channel_labels(n)`.
pub fn classify_active_signal_layout(labels: &[String], active: &[bool]) -> (String, usize) {
    let count = active.iter().filter(|&&a| a).count();
    if count == 0 {
        return ("Idle".into(), 0);
    }
    let is_on = |name: &str| {
        labels
            .iter()
            .zip(active.iter())
            .any(|(l, &a)| a && l.eq_ignore_ascii_case(name))
    };
    let fl = is_on("FL");
    let fr = is_on("FR");
    let c = is_on("C");
    let lfe = is_on("LFE");
    let rl = is_on("RL");
    let rr = is_on("RR");
    let sl = is_on("SL");
    let sr = is_on("SR");
    let rc = is_on("RC");

    let has_rears = rl || rr;
    let has_sides = sl || sr;

    let layout = if labels.len() == 1 || (count == 1 && (fl || fr || c)) {
        "1.0"
    } else if has_sides {
        if lfe || labels.len() >= 8 {
            "7.1"
        } else {
            "7.0"
        }
    } else if rc {
        if lfe { "6.1" } else { "6.0" }
    } else if has_rears && c {
        if lfe || labels.len() >= 6 { "5.1" } else { "5.0" }
    } else if has_rears {
        if lfe { "4.1" } else { "4.0" }
    } else if c {
        if lfe { "3.1" } else { "3.0" }
    } else if fl || fr {
        if lfe { "2.1" } else { "2.0" }
    } else if lfe {
        "0.1 LFE"
    } else {
        return (format!("{count}ch"), count);
    };
    (layout.into(), count)
}

/// Identifies codec name + bitstream flag from `WAVEFORMATEX.wFormatTag` and optional 16-byte `SubFormat` GUID.
pub fn identify_codec(format_tag: u16, subformat_guid_bytes: Option<[u8; 16]>) -> (&'static str, bool, bool) {
    // Returns (codec_name, is_bitstream, is_float)
    const GUID_PCM: [u8; 16] = [
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
    ];
    const GUID_IEEE_FLOAT: [u8; 16] = [
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
    ];
    const GUID_DOLBY_AC3_SPDIF: [u8; 16] = [
        0x92, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
    ];
    const GUID_IEC61937_DTS: [u8; 16] = [
        0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
    ];
    const GUID_IEC61937_DOLBY_DIGITAL_PLUS: [u8; 16] = [
        0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
    ];
    const GUID_IEC61937_DTS_HD: [u8; 16] = [
        0x0b, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
    ];
    const GUID_IEC61937_DOLBY_TRUEHD: [u8; 16] = [
        0x0c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71,
    ];

    if format_tag == 0xFFFE {
        if let Some(g) = subformat_guid_bytes {
            if g == GUID_IEEE_FLOAT {
                return ("PCM", false, true);
            }
            if g == GUID_PCM {
                return ("PCM", false, false);
            }
            if g == GUID_DOLBY_AC3_SPDIF {
                return ("Dolby AC-3", true, false);
            }
            if g == GUID_IEC61937_DOLBY_DIGITAL_PLUS {
                return ("Dolby Digital+", true, false);
            }
            if g == GUID_IEC61937_DOLBY_TRUEHD {
                return ("Dolby TrueHD", true, false);
            }
            if g == GUID_IEC61937_DTS {
                return ("DTS", true, false);
            }
            if g == GUID_IEC61937_DTS_HD {
                return ("DTS-HD", true, false);
            }
            // Check Data1 low word fallback for IEC 61937 codecs
            let d1 = u32::from_le_bytes([g[0], g[1], g[2], g[3]]);
            return match d1 {
                0x0092 | 0x2000 => ("Dolby AC-3", true, false),
                0x2001 => ("DTS", true, false),
                _ => ("PCM", false, false),
            };
        }
    }
    match format_tag {
        1 => ("PCM", false, false),
        3 => ("PCM", false, true),
        0x0092 | 0x2000 => ("Dolby AC-3", true, false),
        0x2001 => ("DTS", true, false),
        0x0164 => ("WMA Pro", true, false),
        _ => ("PCM", false, false),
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

/// Native Windows Core Audio (`IAudioMeterInformation` + `IAudioClient::GetMixFormat`) per-channel
/// peak meter and live audio stream format/topology detector.
#[cfg(windows)]
pub struct WasapiAudioMeter {
    selected_name: Option<String>,
    devices: Vec<AudioRenderDevice>,
    active_id: String,
    active_name: String,
    channel_count: usize,
    peak_holds: Vec<f32>,
    channel_last_active: Vec<Option<Instant>>,
    endpoint_format: AudioStreamFormat,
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
            channel_last_active: vec![None; 2],
            endpoint_format: AudioStreamFormat::default(),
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
            DEVICE_STATE_ACTIVE, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole,
            eRender,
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
                raw_list.push((id, friendly, is_default, ch_count, meter, dev));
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
                let (id, name, _, ch, meter, dev) = raw_list.swap_remove(idx);
                self.active_id = id;
                self.active_name = name;
                self.channel_count = ch.max(1);
                self.peak_holds = vec![0.0; self.channel_count];
                self.channel_last_active = vec![None; self.channel_count];
                self.meter = meter;

                // Inspect live WASAPI endpoint MixFormat (codec, channel mask, sample rate, bit depth)
                let mut fmt = AudioStreamFormat {
                    codec: "PCM".into(),
                    endpoint_layout: format_endpoint_layout(self.channel_count, 0),
                    active_layout: "Idle".into(),
                    is_bitstream: false,
                    sample_rate_hz: 48000,
                    bits_per_sample: 32,
                    is_float: true,
                    active_channels_count: 0,
                };
                if let Ok(cli) = dev.Activate::<IAudioClient>(CLSCTX_ALL, None) {
                    if let Ok(mix_ptr) = cli.GetMixFormat() {
                        let mix = *mix_ptr;
                        fmt.sample_rate_hz = mix.nSamplesPerSec;
                        fmt.bits_per_sample = mix.wBitsPerSample;
                        let mut ch_mask = 0u32;
                        let mut sub_guid = None;
                        if mix.wFormatTag == 0xFFFE && mix.cbSize >= 22 {
                            let base_p = mix_ptr as *const u8;
                            ch_mask = std::ptr::read_unaligned(base_p.add(20) as *const u32);
                            let mut g = [0u8; 16];
                            std::ptr::copy_nonoverlapping(base_p.add(24), g.as_mut_ptr(), 16);
                            sub_guid = Some(g);
                        }
                        let (codec_name, is_bs, is_fl) = identify_codec(mix.wFormatTag, sub_guid);
                        fmt.codec = codec_name.into();
                        fmt.is_bitstream = is_bs;
                        fmt.is_float = is_fl;
                        fmt.endpoint_layout =
                            format_endpoint_layout((mix.nChannels as usize).max(self.channel_count), ch_mask);
                        CoTaskMemFree(Some(mix_ptr as *const _));
                    }
                }
                self.endpoint_format = fmt;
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
        if self.channel_last_active.len() != peaks.len() {
            self.channel_last_active = vec![None; peaks.len()];
        }

        let now = Instant::now();
        let hold_window = std::time::Duration::from_millis(2400);
        let mut active_flags = vec![false; peaks.len()];

        for (i, &amp) in peaks.iter().enumerate() {
            let frac = amp_to_frac(amp);
            if frac >= self.peak_holds[i] {
                self.peak_holds[i] = frac;
            } else {
                self.peak_holds[i] = (self.peak_holds[i] - 0.025).max(frac);
            }
            // Threshold ~ -55 dBFS avoids false positives from noise floor while catching quiet dialogue/LFE
            if amp > 0.0018 {
                self.channel_last_active[i] = Some(now);
            }
            if let Some(ts) = self.channel_last_active[i] {
                if now.duration_since(ts) <= hold_window {
                    active_flags[i] = true;
                }
            }
        }

        let labels = channel_labels(peaks.len());
        let (active_layout, active_cnt) = classify_active_signal_layout(&labels, &active_flags);
        let mut format = self.endpoint_format.clone();
        format.active_layout = active_layout;
        format.active_channels_count = active_cnt;

        AudioMeterSnapshot {
            device_id: self.active_id.clone(),
            device_name: self.active_name.clone(),
            channel_labels: labels,
            peaks,
            peak_holds: self.peak_holds.clone(),
            format,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_active_audio_topologies() {
        let lbl8 = channel_labels(8);
        assert_eq!(classify_active_signal_layout(&lbl8, &[false; 8]), ("Idle".into(), 0));
        assert_eq!(
            classify_active_signal_layout(&lbl8, &[true, true, false, false, false, false, false, false]),
            ("2.0".into(), 2)
        );
        assert_eq!(
            classify_active_signal_layout(&lbl8, &[true, true, false, true, false, false, false, false]),
            ("2.1".into(), 3)
        );
        assert_eq!(
            classify_active_signal_layout(&lbl8, &[true, true, true, true, true, true, false, false]),
            ("5.1".into(), 6)
        );
        assert_eq!(
            classify_active_signal_layout(&lbl8, &[true, true, true, true, true, true, true, true]),
            ("7.1".into(), 8)
        );
    }

    #[test]
    fn test_identify_codecs() {
        assert_eq!(identify_codec(1, None), ("PCM", false, false));
        assert_eq!(identify_codec(3, None), ("PCM", false, true));
        assert_eq!(identify_codec(0x2001, None), ("DTS", true, false));
        assert_eq!(identify_codec(0x0092, None), ("Dolby AC-3", true, false));
    }
}

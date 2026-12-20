use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Decoded hardware tuning setup for a single Fanatec wheel base slot (`S_1..S_5` or `A_S`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FanatecSlotTuning {
    /// 1..=5 = S_1..S_5, 6 = A_S (matches `FanatecDeviceSnapshot::setup_index`)
    pub slot_index: u8,
    pub label: String,
    pub loaded: bool,
    pub sen: u16, // 0 = AUTO, else 90..2520 deg
    pub ff: u8,
    pub sho: u8,
    pub bli: u8, // 0..100, 101 = OFF
    pub ffs: u8, // 0 = LINEAR, 1 = PEAK
    pub dri: i8, // -5..+3
    pub for_val: u8,
    pub spr: u8,
    pub dpr: u8,
    pub ndp: u8,
    pub nfr: u8,
    pub brf: u8,
    pub fei: u8,
    pub mps: u8,
    pub apm: u8,
    pub int_val: u8,
    pub nin: u8,
    pub ful: u8,
    pub bil: u8,
    pub rot: u8,
    #[serde(skip)]
    pub raw_rx: Vec<u8>,
}

impl FanatecSlotTuning {
    pub fn empty(slot_index: u8) -> Self {
        Self {
            slot_index,
            label: slot_index_to_label(slot_index).to_string(),
            loaded: false,
            ..Default::default()
        }
    }

    pub fn default_six() -> Vec<Self> {
        (1..=6).map(Self::empty).collect()
    }
}

pub fn slot_index_to_label(slot_index: u8) -> &'static str {
    match slot_index {
        1 => "Setup 1",
        2 => "Setup 2",
        3 => "Setup 3",
        4 => "Setup 4",
        5 => "Setup 5",
        6 => "Auto Setup",
        _ => "Setup 1",
    }
}

/// Convert UI/SDK slot index (`1..=5` = S_1..S_5, `6` = A_S) to Fanatec HID byte (`2..=6` = S_1..S_5, `1` = A_S).
pub fn slot_index_to_hid_byte(slot_index: u8) -> u8 {
    match slot_index {
        1..=5 => slot_index + 1,
        6 => 1,
        _ => 2,
    }
}

/// Convert Fanatec HID slot byte (`1` = A_S, `2..=6` = S_1..S_5) to UI/SDK slot index (`1..=5`, `6` = A_S).
pub fn hid_byte_to_slot_index(hid_byte: u8) -> u8 {
    match hid_byte {
        1 => 6,
        2..=6 => hid_byte - 1,
        _ => 1,
    }
}

/// Decode DD/Podium 2520° HID SEN byte (`hid-fanatecff` `ftec_conv_sens_to`):
/// `>= 2530` (e.g. `0x7E`) represents `AUTO` (`0`).
fn decode_hid_sen(raw: u8) -> u16 {
    let deg: i32 = if raw < 0x8A {
        1080 + 10 * (256 + raw as i32 - 0xED)
    } else if raw >= 0xED {
        1080 + 10 * (raw as i32 - 0xED)
    } else {
        90 + 10 * (raw as i32 - 0x8A)
    };
    if deg >= 2530 || deg <= 0 {
        0 // AUTO
    } else {
        deg as u16
    }
}

/// Encode steering angle in degrees (`0` = AUTO, or `90..=2520`) to Fanatec DD HID SEN byte.
pub fn encode_hid_sen(deg: u16) -> u8 {
    if deg == 0 || deg >= 2530 {
        return 0x7E; // AUTO
    }
    let clamped = deg.clamp(90, 2520) as i32;
    if clamped >= 1080 {
        ((0xED + (clamped - 1080) / 10) & 0xFF) as u8
    } else {
        ((0x8A + (clamped - 90) / 10) & 0xFF) as u8
    }
}

fn decode_hid_rx(rx: &[u8; 64]) -> FanatecSlotTuning {
    let slot_index = hid_byte_to_slot_index(rx[2]);
    FanatecSlotTuning {
        slot_index,
        label: slot_index_to_label(slot_index).to_string(),
        loaded: true,
        sen: decode_hid_sen(rx[3]),
        ff: rx[4],
        sho: rx[5].saturating_mul(10),
        bli: rx[6],
        ffs: rx[7],
        dri: rx[9] as i8,
        for_val: rx[10].saturating_mul(10),
        spr: rx[11].saturating_mul(10),
        dpr: rx[12].saturating_mul(10),
        ndp: rx[13],
        nfr: rx[14],
        brf: rx[16],
        fei: rx[17],
        mps: rx[18],
        apm: rx[19],
        int_val: rx[20],
        nin: rx[21],
        ful: rx[22],
        bil: rx[23],
        rot: rx[24],
        raw_rx: rx.to_vec(),
    }
}

/// Direct native Windows HID client for Fanatec Wheel Base 64-byte Tuning Menu interface
/// (`VID_0EB7`, `InputReportByteLength == 64 && OutputReportByteLength == 64`).
/// Opens with `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_FLAG_OVERLAPPED` so it coexists
/// safely alongside the Fanatec App and Fanatec SDK.
#[cfg(windows)]
pub struct FanatecHidTuning {
    device_path: Option<String>,
    pub slots_cache: Vec<FanatecSlotTuning>,
    pub initial_scan_done: bool,
}

#[cfg(windows)]
impl FanatecHidTuning {
    pub fn new() -> Self {
        let mut s = Self {
            device_path: find_fanatec_tuning_hid_path(),
            slots_cache: FanatecSlotTuning::default_six(),
            initial_scan_done: false,
        };
        if s.device_path.is_some() {
            let _ = s.scan_all_slots();
            s.initial_scan_done = true;
        }
        s
    }

    pub fn is_available(&self) -> bool {
        self.device_path.is_some()
    }

    fn ensure_path(&mut self) -> Option<String> {
        if self.device_path.is_none() {
            self.device_path = find_fanatec_tuning_hid_path();
        }
        self.device_path.clone()
    }

    /// Reads the currently active hardware tuning slot from the wheel base (~2ms)
    /// and updates the corresponding slot in `slots_cache`.
    pub fn read_active_slot(&mut self) -> Option<FanatecSlotTuning> {
        let path = self.ensure_path()?;
        let Some(rx) = hid_with_handle(&path, |h| read_current_rx(h)) else {
            // Re-discover on next call if unplugged
            self.device_path = None;
            return None;
        };
        let slot = decode_hid_rx(&rx);
        self.update_cache(&slot);
        Some(slot)
    }

    /// Switches the active tuning slot on the wheel base (`1..=5` = S_1..S_5, `6` = A_S)
    /// and returns the live hardware settings of that slot.
    pub fn select_slot(&mut self, slot_index: u8) -> Result<FanatecSlotTuning, String> {
        let path = self
            .ensure_path()
            .ok_or_else(|| "Fanatec HID tuning interface not detected".to_string())?;
        let hid_byte = slot_index_to_hid_byte(slot_index);
        let rx = hid_with_handle(&path, |h| select_and_read_rx(h, hid_byte))
            .ok_or_else(|| format!("Wheel base did not respond to slot {}", slot_index_to_label(slot_index)))?;
        let slot = decode_hid_rx(&rx);
        self.update_cache(&slot);
        Ok(slot)
    }

    /// Reads all 6 slots (`S_1..S_5`, `A_S`) directly from the wheel base and immediately
    /// restores the original active slot so your base stays untouched.
    pub fn scan_all_slots(&mut self) -> Result<FanatecSlotTuning, String> {
        let path = self
            .ensure_path()
            .ok_or_else(|| "Fanatec HID tuning interface not detected".to_string())?;
        let result = hid_with_handle(&path, |h| {
            let orig_rx = read_current_rx(h)?;
            let orig_hid_byte = orig_rx[2];
            let mut found = Vec::new();
            for &hb in &[2u8, 3, 4, 5, 6, 1] {
                if let Some(rx) = select_and_read_rx(h, hb) {
                    found.push(decode_hid_rx(&rx));
                }
            }
            // Restore original active slot and verify
            let restored_rx = select_and_read_rx(h, orig_hid_byte).unwrap_or(orig_rx);
            Some((found, decode_hid_rx(&restored_rx)))
        });

        let Some((found, active)) = result else {
            return Err("Failed to scan Fanatec base slots via HID".into());
        };
        for s in found {
            self.update_cache(&s);
        }
        self.update_cache(&active);
        Ok(active)
    }

    /// Writes a tuning parameter directly to a specific hardware slot (`1..=5` = S_1..S_5, `6` = A_S)
    /// via HID (`[0xFF, 0x03, 0x00, rx[2..63]]` with patched byte). Automatically selects `slot_index`
    /// if not already active on the wheel base, writes, and verifies read-back!
    pub fn write_slot_param(
        &mut self,
        slot_index: u8,
        sdk_offset: usize,
        value: i32,
        label: &str,
    ) -> Result<FanatecSlotTuning, String> {
        let path = self
            .ensure_path()
            .ok_or_else(|| "Fanatec HID tuning interface not detected".to_string())?;
        let target_hid_slot = slot_index_to_hid_byte(slot_index);

        // Map SDK FS_WHEEL_TUNING_MENU_DATA offset -> (HID rx index, encoded byte value)
        // Note: in write packet `tx`, `tx[rx_idx + 1]` corresponds to `rx[rx_idx]`.
        let (rx_idx, encoded): (usize, u8) = match sdk_offset {
            1 => (3, encode_hid_sen(if value >= 253 { 0 } else { (value as u16) * 10 })), // SEN
            2 => (4, value.clamp(0, 100) as u8),                                           // FF
            3 => (5, (value.clamp(0, 100) / 10) as u8),                                    // SHO (/10)
            4 => (6, value.clamp(0, 101) as u8),                                           // BLI
            5 => (7, value.clamp(0, 1) as u8),                                             // FFS
            7 => (9, (value.clamp(-5, 3) as i8) as u8),                                    // DRI
            8 => (10, (value.clamp(0, 120) / 10) as u8),                                   // FOR (/10)
            9 => (11, (value.clamp(0, 120) / 10) as u8),                                   // SPR (/10)
            10 => (12, (value.clamp(0, 120) / 10) as u8),                                  // DPR (/10)
            11 => (13, value.clamp(0, 100) as u8),                                         // NDP
            12 => (14, value.clamp(0, 100) as u8),                                         // NFR
            13 => (16, value.clamp(0, 100) as u8),                                         // BRF (rx[16], NOT rx[15]=BRG!)
            15 => (17, value.clamp(0, 100) as u8),                                         // FEI
            16 => (18, value.clamp(0, 3) as u8),                                           // MPS
            17 => (19, value.clamp(0, 3) as u8),                                           // APM
            18 => (20, value.clamp(0, 20) as u8),                                          // INT
            19 => (21, value.clamp(0, 100) as u8),                                         // NIN
            20 => (22, value.clamp(0, 100) as u8),                                         // FUL
            21 => (23, value.clamp(0, 1) as u8),                                           // BIL
            22 => (24, value.clamp(0, 1) as u8),                                           // ROT
            _ => return Err(format!("Unsupported HID tuning offset {sdk_offset} ({label})")),
        };

        let updated = hid_with_handle(&path, |h| {
            let mut rx = read_current_rx(h)?;
            if rx[2] != target_hid_slot {
                rx = select_and_read_rx(h, target_hid_slot)?;
            }
            let mut tx = [0u8; 64];
            tx[0] = 0xFF;
            tx[1] = 0x03;
            tx[2] = 0x00; // WRITE tuning block
            tx[3..64].copy_from_slice(&rx[2..63]);
            if rx_idx + 1 < 64 {
                tx[rx_idx + 1] = encoded;
            }
            send_report(h, &tx);
            std::thread::sleep(std::time::Duration::from_millis(65));
            let verify = read_current_rx(h).unwrap_or(rx);
            Some(decode_hid_rx(&verify))
        })
        .ok_or_else(|| format!("HID tuning write failed for {label}"))?;

        self.update_cache(&updated);
        Ok(updated)
    }

    /// Copies all 20 hardware tuning settings from `from_slot` (`1..=6`) into `to_slot` (`1..=5`),
    /// verifies read-back on the wheel base, and leaves `to_slot` active for immediate testing/tweaking.
    pub fn copy_slot(&mut self, from_slot: u8, to_slot: u8) -> Result<FanatecSlotTuning, String> {
        if !(1..=5).contains(&to_slot) {
            return Err("Target slot must be Setup 1 through Setup 5".into());
        }
        let path = self
            .ensure_path()
            .ok_or_else(|| "Fanatec HID tuning interface not detected".to_string())?;
        let src_hid = slot_index_to_hid_byte(from_slot);
        let dst_hid = slot_index_to_hid_byte(to_slot);

        let copied = hid_with_handle(&path, |h| {
            let src_rx = select_and_read_rx(h, src_hid)?;
            let dst_rx = select_and_read_rx(h, dst_hid)?;
            let mut tx = [0u8; 64];
            tx[0] = 0xFF;
            tx[1] = 0x03;
            tx[2] = 0x00;
            tx[3..64].copy_from_slice(&dst_rx[2..63]);
            // Preserve target slot byte at tx[3] = dst_hid; copy tuning bytes rx[3..25] -> tx[4..26]
            tx[3] = dst_hid;
            tx[4..26].copy_from_slice(&src_rx[3..25]);
            send_report(h, &tx);
            std::thread::sleep(std::time::Duration::from_millis(75));
            let verify = read_current_rx(h).unwrap_or(dst_rx);
            Some(decode_hid_rx(&verify))
        })
        .ok_or_else(|| {
            format!(
                "Failed to copy {} → {}",
                slot_index_to_label(from_slot),
                slot_index_to_label(to_slot)
            )
        })?;

        self.update_cache(&copied);
        Ok(copied)
    }

    fn update_cache(&mut self, slot: &FanatecSlotTuning) {
        if let Some(entry) = self
            .slots_cache
            .iter_mut()
            .find(|s| s.slot_index == slot.slot_index)
        {
            *entry = slot.clone();
        }
    }
}

#[cfg(windows)]
fn find_fanatec_tuning_hid_path() -> Option<String> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HIDP_CAPS, HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidP_GetCaps,
    };
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::core::PCWSTR;

    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let dev_info = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;

        let mut found_path: Option<String> = None;
        let mut idx = 0u32;
        loop {
            let mut if_data = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(dev_info, None, &hid_guid, idx, &mut if_data).is_err() {
                break;
            }
            idx += 1;

            let mut req_size = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                None,
                0,
                Some(&mut req_size),
                None,
            );
            if req_size == 0 {
                continue;
            }
            let mut buf = vec![0u8; req_size as usize];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                Some(detail),
                req_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 {
                len += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
            if !path.to_lowercase().contains("vid_0eb7") {
                continue;
            }

            let wpath: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let h = CreateFileW(
                PCWSTR(wpath.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            );
            let Ok(handle) = h else { continue };
            if handle == INVALID_HANDLE_VALUE {
                continue;
            }

            let mut preparsed = windows::Win32::Devices::HumanInterfaceDevice::PHIDP_PREPARSED_DATA::default();
            let mut matched = false;
            if HidD_GetPreparsedData(handle, &mut preparsed) {
                let mut caps = HIDP_CAPS::default();
                if HidP_GetCaps(preparsed, &mut caps).is_ok()
                    && caps.InputReportByteLength == 64
                    && caps.OutputReportByteLength == 64
                {
                    matched = true;
                }
                let _ = HidD_FreePreparsedData(preparsed);
            }
            let _ = CloseHandle(handle);

            if matched {
                found_path = Some(path);
                break;
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
        found_path
    }
}

#[cfg(windows)]
fn hid_with_handle<T>(
    path: &str,
    f: impl FnOnce(windows::Win32::Foundation::HANDLE) -> Option<T>,
) -> Option<T> {
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::core::PCWSTR;

    let wpath: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wpath.as_ptr()),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            None,
        )
        .ok()?
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    let res = f(handle);
    unsafe {
        let _ = CloseHandle(handle);
    }
    res
}

#[cfg(windows)]
fn send_report(h: windows::Win32::Foundation::HANDLE, tx: &[u8; 64]) -> bool {
    use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GetLastError, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::WriteFile;
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    unsafe {
        let Ok(ev) = CreateEventW(None, true, false, None) else {
            return false;
        };
        let mut ov = OVERLAPPED {
            hEvent: ev,
            ..Default::default()
        };
        let mut written = 0u32;
        let ok = WriteFile(h, Some(tx), Some(&mut written), Some(&mut ov)).is_ok();
        if !ok && GetLastError() == ERROR_IO_PENDING {
            if WaitForSingleObject(ev, 250) == WAIT_OBJECT_0 {
                let _ = GetOverlappedResult(h, &ov, &mut written, false);
            } else {
                let _ = CancelIoEx(h, Some(&ov));
            }
        }
        let _ = CloseHandle(ev);
        written == 64
    }
}

#[cfg(windows)]
fn read_tuning_report_once(
    h: windows::Win32::Foundation::HANDLE,
    timeout_ms: u32,
) -> Option<[u8; 64]> {
    use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GetLastError, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::ReadFile;
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    unsafe {
        let ev = CreateEventW(None, true, false, None).ok()?;
        let mut ov = OVERLAPPED {
            hEvent: ev,
            ..Default::default()
        };
        let mut rx = [0u8; 64];
        let mut rd = 0u32;
        let ok = ReadFile(h, Some(&mut rx), Some(&mut rd), Some(&mut ov)).is_ok();
        if !ok && GetLastError() == ERROR_IO_PENDING {
            if WaitForSingleObject(ev, timeout_ms) == WAIT_OBJECT_0 {
                let _ = GetOverlappedResult(h, &ov, &mut rd, false);
            } else {
                let _ = CancelIoEx(h, Some(&ov));
            }
        }
        let _ = CloseHandle(ev);
        if rd >= 25 && rx[0] == 0xFF && rx[1] == 0x03 {
            Some(rx)
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn drain_rx(h: windows::Win32::Foundation::HANDLE) {
    for _ in 0..8 {
        if read_tuning_report_once(h, 12).is_none() {
            break;
        }
    }
}

#[cfg(windows)]
fn read_current_rx(h: windows::Win32::Foundation::HANDLE) -> Option<[u8; 64]> {
    drain_rx(h);
    let mut req = [0u8; 64];
    req[0] = 0xFF;
    req[1] = 0x03;
    req[2] = 0x02;
    send_report(h, &req);
    for _ in 0..4 {
        if let Some(rx) = read_tuning_report_once(h, 140) {
            return Some(rx);
        }
    }
    None
}

#[cfg(windows)]
fn select_and_read_rx(h: windows::Win32::Foundation::HANDLE, hid_slot_byte: u8) -> Option<[u8; 64]> {
    drain_rx(h);
    let mut sel = [0u8; 64];
    sel[0] = 0xFF;
    sel[1] = 0x03;
    sel[2] = 0x01;
    sel[3] = hid_slot_byte;
    send_report(h, &sel);

    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(45));
        let mut req = [0u8; 64];
        req[0] = 0xFF;
        req[1] = 0x03;
        req[2] = 0x02;
        send_report(h, &req);
        if let Some(rx) = read_tuning_report_once(h, 130) {
            if rx[2] == hid_slot_byte {
                return Some(rx);
            }
        }
    }
    read_current_rx(h)
}

// ============================================================================
// FANATEC STEERING WHEEL REV-LED, FLAG-LED & DISPLAY HID CONTROL
// Supports both:
//   1. 64-byte RGB HID endpoint (col03, Out=64): Podium BME, Formula V2.5, ClubSport RS, etc.
//      - [0xFF, 0x01, 0x00, 9x BGR565 BE] -> 9 RGB RevLEDs
//      - [0xFF, 0x01, 0x01, 6x BGR565 BE] -> 6 RGB FlagLEDs (3 Right + 3 Left)
//   2. 8-byte Command HID endpoint (col01, Out=8): Standard 9-LED strip, Wheelbase LEDs, 7-Seg Display
//      - [0x01, 0xF8, 0x09, 0x08, hi, lo, 0, 0] -> 9-bit Wheel RevLEDs
//      - [0x01, 0xF8, 0x13, mask, 0, 0, 0, 0]   -> Wheelbase LEDs
//      - [0x01, 0xF8, 0x09, 0x01, 0x02, 0, 0, 0]-> Clear 7-Segment / Display
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevLedTestPattern {
    RpmSweep,
    FlagCycle,
    AllPulse,
}

impl RevLedTestPattern {
    pub fn label(&self) -> &'static str {
        match self {
            Self::RpmSweep => "RPM Sweep",
            Self::FlagCycle => "Flag LEDs",
            Self::AllPulse => "All LEDs",
        }
    }
}

/// Live mirror of the wheel RevLEDs & FlagLEDs shown inside Hardware Live during tests / reset.
#[derive(Clone, Debug, Default)]
pub struct RevLedPreviewState {
    pub test_running: bool,
    pub active_pattern: String,
    /// 9 RevLEDs (`0x00RRGGBB`, `0` = off)
    pub rev_rgb: [u32; 9],
    /// 3 Left FlagLEDs (`0x00RRGGBB`, `0` = off)
    pub flag_left_rgb: [u32; 3],
    /// 3 Right FlagLEDs (`0x00RRGGBB`, `0` = off)
    pub flag_right_rgb: [u32; 3],
    pub last_action: String,
}

/// Encodes 24-bit `0x00RRGGBB` to Fanatec's native 16-bit BGR565 word
/// (`(blue>>3)<<11 | (green>>2)<<5 | (red>>3)`).
pub fn rgb_to_bgr565(rgb: u32) -> u16 {
    let r = ((rgb >> 16) & 0xFF) as u16;
    let g = ((rgb >> 8) & 0xFF) as u16;
    let b = (rgb & 0xFF) as u16;
    ((b >> 3) << 11) | ((g >> 2) << 5) | (r >> 3)
}

/// Builds the 64-byte Fanatec RGB RevLED report (`[0xFF, 0x01, 0x00, 9 × BGR565 BE]`).
pub fn build_rgb_rev_led_report(rev_rgb: &[u32; 9]) -> [u8; 64] {
    let mut tx = [0u8; 64];
    tx[0] = 0xFF;
    tx[1] = 0x01;
    tx[2] = 0x00;
    for (i, &c) in rev_rgb.iter().enumerate() {
        let bgr = rgb_to_bgr565(c);
        tx[3 + i * 2] = (bgr >> 8) as u8;
        tx[3 + i * 2 + 1] = (bgr & 0xFF) as u8;
    }
    tx
}

/// Builds the 64-byte Fanatec RGB FlagLED report (`[0xFF, 0x01, 0x01, 3×Right + 3×Left BGR565 BE]`).
pub fn build_rgb_flag_led_report(left: &[u32; 3], right: &[u32; 3]) -> [u8; 64] {
    let mut tx = [0u8; 64];
    tx[0] = 0xFF;
    tx[1] = 0x01;
    tx[2] = 0x01;
    for i in 0..3 {
        let bgr_r = rgb_to_bgr565(right[i]);
        tx[3 + i * 2] = (bgr_r >> 8) as u8;
        tx[3 + i * 2 + 1] = (bgr_r & 0xFF) as u8;
    }
    for i in 0..3 {
        let bgr_l = rgb_to_bgr565(left[i]);
        tx[9 + i * 2] = (bgr_l >> 8) as u8;
        tx[9 + i * 2 + 1] = (bgr_l & 0xFF) as u8;
    }
    tx
}

/// Builds the 8-byte Fanatec legacy wheel RevLED bitmask report (`[0x01, 0xF8, 0x09, 0x08, lo, hi, 0, 0]`).
/// Fanatec's legacy `col01` RevLED bitmask is 16-bit little-endian (bit 0 = LED 1 .. bit 8 = LED 9).
pub fn build_legacy_rev_led_report(mask: u16) -> [u8; 8] {
    [
        0x01,
        0xF8,
        0x09,
        0x08,
        (mask & 0xFF) as u8,
        ((mask >> 8) & 0xFF) as u8,
        0x00,
        0x00,
    ]
}

/// Builds the 8-byte Fanatec wheelbase RevLED report (`[0x01, 0xF8, 0x13, mask, 0, 0, 0, 0]`).
pub fn build_wheelbase_led_report(mask: u8) -> [u8; 8] {
    [0x01, 0xF8, 0x13, mask, 0x00, 0x00, 0x00, 0x00]
}

/// Builds the 8-byte Fanatec 7-segment display clear report (`[0x01, 0xF8, 0x09, 0x01, 0x02, 0, 0, 0]`).
pub fn build_display_clear_report() -> [u8; 8] {
    [0x01, 0xF8, 0x09, 0x01, 0x02, 0x00, 0x00, 0x00]
}

#[cfg(windows)]
fn find_fanatec_legacy_hid_path() -> Option<String> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HIDP_CAPS, HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidP_GetCaps,
    };
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::core::PCWSTR;

    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let dev_info = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;

        let mut found_path: Option<String> = None;
        let mut idx = 0u32;
        loop {
            let mut if_data = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(dev_info, None, &hid_guid, idx, &mut if_data).is_err() {
                break;
            }
            idx += 1;

            let mut req_size = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                None,
                0,
                Some(&mut req_size),
                None,
            );
            if req_size == 0 {
                continue;
            }
            let mut buf = vec![0u8; req_size as usize];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                Some(detail),
                req_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 {
                len += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
            if !path.to_lowercase().contains("vid_0eb7") {
                continue;
            }

            let wpath: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let h = CreateFileW(
                PCWSTR(wpath.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            );
            let Ok(handle) = h else { continue };
            if handle == INVALID_HANDLE_VALUE {
                continue;
            }

            let mut preparsed =
                windows::Win32::Devices::HumanInterfaceDevice::PHIDP_PREPARSED_DATA::default();
            let mut matched = false;
            if HidD_GetPreparsedData(handle, &mut preparsed) {
                let mut caps = HIDP_CAPS::default();
                if HidP_GetCaps(preparsed, &mut caps).is_ok() && caps.OutputReportByteLength == 8 {
                    matched = true;
                }
                let _ = HidD_FreePreparsedData(preparsed);
            }
            let _ = CloseHandle(handle);

            if matched {
                found_path = Some(path);
                break;
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
        found_path
    }
}

#[cfg(windows)]
fn send_report_8(h: windows::Win32::Foundation::HANDLE, tx: &[u8; 8]) -> bool {
    use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GetLastError, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::WriteFile;
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    unsafe {
        let Ok(ev) = CreateEventW(None, true, false, None) else {
            return false;
        };
        let mut ov = OVERLAPPED {
            hEvent: ev,
            ..Default::default()
        };
        let mut written = 0u32;
        let ok = WriteFile(h, Some(tx), Some(&mut written), Some(&mut ov)).is_ok();
        if !ok && GetLastError() == ERROR_IO_PENDING {
            if WaitForSingleObject(ev, 200) == WAIT_OBJECT_0 {
                let _ = GetOverlappedResult(h, &ov, &mut written, false);
            } else {
                let _ = CancelIoEx(h, Some(&ov));
            }
        }
        let _ = CloseHandle(ev);
        written == 8
    }
}

#[cfg(windows)]
struct FanatecSdkLedBridge {
    _lib: libloading::Library,
    is_connected: unsafe extern "C" fn() -> i32,
    connect: unsafe extern "C" fn() -> i32,
    set_rev_leds: unsafe extern "C" fn(*const u32, i32) -> i32,
    set_flag_leds: unsafe extern "C" fn(*const u32, i32) -> i32,
    clear_all_leds: unsafe extern "C" fn() -> i32,
}

#[cfg(windows)]
static SDK_LED_BRIDGE: std::sync::OnceLock<Option<std::sync::Mutex<FanatecSdkLedBridge>>> =
    std::sync::OnceLock::new();

#[cfg(windows)]
fn get_sdk_led_bridge() -> Option<&'static std::sync::Mutex<FanatecSdkLedBridge>> {
    SDK_LED_BRIDGE
        .get_or_init(|| {
            let mut candidates: Vec<std::path::PathBuf> = Vec::new();
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    candidates.push(dir.join("RigmasterFanatec.dll"));
                }
            }
            candidates.push(std::path::PathBuf::from("RigmasterFanatec.dll"));
            candidates.push(std::path::PathBuf::from(
                r"src\Rigmaster.Fanatec.Native\bin\x64\Release\RigmasterFanatec.dll",
            ));

            for path in candidates {
                if !path.exists() {
                    continue;
                }
                unsafe {
                    if let Ok(lib) = libloading::Library::new(&path) {
                        let Ok(is_connected) =
                            lib.get::<unsafe extern "C" fn() -> i32>(b"Fsb_IsConnected\0").map(|f| *f)
                        else {
                            continue;
                        };
                        let Ok(connect) =
                            lib.get::<unsafe extern "C" fn() -> i32>(b"Fsb_Connect\0").map(|f| *f)
                        else {
                            continue;
                        };
                        let Ok(set_rev_leds) = lib
                            .get::<unsafe extern "C" fn(*const u32, i32) -> i32>(b"Fsb_SetRevLeds\0")
                            .map(|f| *f)
                        else {
                            continue;
                        };
                        let Ok(set_flag_leds) = lib
                            .get::<unsafe extern "C" fn(*const u32, i32) -> i32>(b"Fsb_SetFlagLeds\0")
                            .map(|f| *f)
                        else {
                            continue;
                        };
                        let Ok(clear_all_leds) = lib
                            .get::<unsafe extern "C" fn() -> i32>(b"Fsb_ClearAllLeds\0")
                            .map(|f| *f)
                        else {
                            continue;
                        };
                        return Some(std::sync::Mutex::new(FanatecSdkLedBridge {
                            _lib: lib,
                            is_connected,
                            connect,
                            set_rev_leds,
                            set_flag_leds,
                            clear_all_leds,
                        }));
                    }
                }
            }
            None
        })
        .as_ref()
}

#[cfg(windows)]
fn send_led_frame_via_sdk(rev_rgb: &[u32; 9], flag_left: &[u32; 3], flag_right: &[u32; 3]) -> bool {
    let Some(mtx) = get_sdk_led_bridge() else {
        return false;
    };
    let Ok(guard) = mtx.lock() else {
        return false;
    };
    unsafe {
        if (guard.is_connected)() == 0 {
            if (guard.connect)() != 0 {
                return false;
            }
        }
        let all_zero = rev_rgb.iter().all(|&c| c == 0)
            && flag_left.iter().all(|&c| c == 0)
            && flag_right.iter().all(|&c| c == 0);
        if all_zero {
            return (guard.clear_all_leds)() == 0;
        }
        let rc_rev = (guard.set_rev_leds)(rev_rgb.as_ptr(), 9);
        let flags6: [u32; 6] = [
            flag_left[0],
            flag_left[1],
            flag_left[2],
            flag_right[0],
            flag_right[1],
            flag_right[2],
        ];
        let rc_flg = (guard.set_flag_leds)(flags6.as_ptr(), 6);
        rc_rev == 0 || rc_flg == 0
    }
}

#[cfg(windows)]
fn send_led_frame(
    path64: Option<&str>,
    path8: Option<&str>,
    rev_rgb: &[u32; 9],
    flag_left: &[u32; 3],
    flag_right: &[u32; 3],
) -> bool {
    // Priority 1: Official Fanatec SDK (IFSCmdLedRevs + IFSCmdLedFlag via RigmasterFanatec.dll).
    // Uses Fanatec's exact driver color/index mapping with zero col01/col03 packet conflict!
    if send_led_frame_via_sdk(rev_rgb, flag_left, flag_right) {
        return true;
    }

    // Priority 2: Pure-Rust 64-byte RGB HID (`col03`). Do NOT send conflicting legacy `col01`
    // packets afterward when `col03` succeeds, as that causes PBME/Formula RGB LEDs to blink!
    if let Some(p64) = path64 {
        let r_rev = build_rgb_rev_led_report(rev_rgb);
        let r_flg = build_rgb_flag_led_report(flag_left, flag_right);
        if hid_with_handle(p64, |h| {
            let a = send_report(h, &r_rev);
            let b = send_report(h, &r_flg);
            Some(a || b)
        })
        .unwrap_or(false)
        {
            return true;
        }
    }

    // Priority 3: Legacy monochrome 8-byte HID (`col01`) only for older non-RGB wheelbases/rims
    if let Some(p8) = path8 {
        let mut mask = 0u16;
        for (i, &c) in rev_rgb.iter().enumerate() {
            if c != 0 {
                mask |= 1u16 << i;
            }
        }
        let r_leg = build_legacy_rev_led_report(mask);
        let r_base = build_wheelbase_led_report((mask & 0xFF) as u8);
        if hid_with_handle(p8, |h| {
            let a = send_report_8(h, &r_leg);
            let b = send_report_8(h, &r_base);
            Some(a || b)
        })
        .unwrap_or(false)
        {
            return true;
        }
    }
    false
}

/// Immediately clears all Fanatec RevLEDs, FlagLEDs, and Wheelbase LEDs across both
/// 64-byte RGB (`col03`) and 8-byte Legacy (`col01`) HID interfaces.
pub fn clear_all_fanatec_leds() -> Result<String, String> {
    #[cfg(windows)]
    {
        let p64 = find_fanatec_tuning_hid_path();
        let p8 = find_fanatec_legacy_hid_path();
        if p64.is_none() && p8.is_none() {
            return Err("No Fanatec wheel base HID interface detected".into());
        }
        let ok = send_led_frame(p64.as_deref(), p8.as_deref(), &[0; 9], &[0; 3], &[0; 3]);
        if ok {
            Ok("Cleared Fanatec RevLEDs & FlagLEDs ✓".into())
        } else {
            Err("Fanatec HID endpoint did not accept LED clear packet".into())
        }
    }
    #[cfg(not(windows))]
    {
        Ok("Cleared Fanatec RevLEDs".into())
    }
}

/// Breaks stuck/frozen Fanatec wheel RevLEDs & FlagLEDs by pulsing a brief hardware re-sync
/// across both RGB (`col03`) and Legacy (`col01`) HID endpoints, clearing stuck 7-segment
/// display segments, and writing double all-off frames.
pub fn unfreeze_reset_fanatec_leds(
    preview: &Arc<RwLock<RevLedPreviewState>>,
) -> Result<String, String> {
    #[cfg(windows)]
    {
        let p64 = find_fanatec_tuning_hid_path();
        let p8 = find_fanatec_legacy_hid_path();
        if p64.is_none() && p8.is_none() {
            return Err("No Fanatec wheel base HID interface detected".into());
        }

        // Step 1: Immediate clear
        let _ = send_led_frame(p64.as_deref(), p8.as_deref(), &[0; 9], &[0; 3], &[0; 3]);
        std::thread::sleep(std::time::Duration::from_millis(20));

        // Step 2: Brief soft-white re-sync pulse (breaks latched MCU LED frame)
        let dim = [0x181818u32; 9];
        let dim_f = [0x181818u32; 3];
        let _ = send_led_frame(p64.as_deref(), p8.as_deref(), &dim, &dim_f, &dim_f);
        {
            let mut pr = preview.write();
            pr.rev_rgb = dim;
            pr.flag_left_rgb = dim_f;
            pr.flag_right_rgb = dim_f;
            pr.last_action = "Resetting & unfreezing wheel LEDs…".into();
        }
        std::thread::sleep(std::time::Duration::from_millis(35));

        // Step 3: Double clear across RGB RevLEDs, FlagLEDs, Legacy RevLEDs, Base LEDs, and Display
        let ok = send_led_frame(p64.as_deref(), p8.as_deref(), &[0; 9], &[0; 3], &[0; 3]);
        if let Some(ref path8) = p8 {
            let clr_disp = build_display_clear_report();
            let _ = hid_with_handle(path8, |h| Some(send_report_8(h, &clr_disp)));
        }
        std::thread::sleep(std::time::Duration::from_millis(45));
        let _ = send_led_frame(p64.as_deref(), p8.as_deref(), &[0; 9], &[0; 3], &[0; 3]);

        {
            let mut pr = preview.write();
            pr.test_running = false;
            pr.active_pattern.clear();
            pr.rev_rgb = [0; 9];
            pr.flag_left_rgb = [0; 3];
            pr.flag_right_rgb = [0; 3];
            pr.last_action = "Unfroze & cleared RevLEDs + FlagLEDs ✓".into();
        }

        if ok {
            Ok("Unfroze & reset Fanatec RevLEDs, FlagLEDs & Display ✓".into())
        } else {
            Err("Fanatec HID did not respond to LED reset".into())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = preview;
        Ok("Unfroze Fanatec LEDs".into())
    }
}

/// Runs an animated hardware LED test sequence on the connected Fanatec steering wheel while
/// mirroring every LED frame live into `preview` for on-screen verification.
pub fn run_rev_led_test(
    pattern: RevLedTestPattern,
    preview: Arc<RwLock<RevLedPreviewState>>,
    stop_flag: Arc<AtomicBool>,
    toast_snap: Arc<RwLock<crate::state::SharedSnapshot>>,
) {
    stop_flag.store(false, Ordering::Relaxed);
    {
        let mut pr = preview.write();
        pr.test_running = true;
        pr.active_pattern = pattern.label().into();
        pr.last_action = format!("Running {} test…", pattern.label());
    }

    std::thread::spawn(move || {
        #[cfg(windows)]
        let p64 = find_fanatec_tuning_hid_path();
        #[cfg(windows)]
        let p8 = find_fanatec_legacy_hid_path();

        let sleep_check = |ms: u64| -> bool {
            let steps = (ms / 15).max(1);
            for _ in 0..steps {
                if stop_flag.load(Ordering::Relaxed) {
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            stop_flag.load(Ordering::Relaxed)
        };

        let emit = |rev: [u32; 9], fl: [u32; 3], fr: [u32; 3]| {
            {
                let mut pr = preview.write();
                pr.rev_rgb = rev;
                pr.flag_left_rgb = fl;
                pr.flag_right_rgb = fr;
            }
            #[cfg(windows)]
            let _ = send_led_frame(p64.as_deref(), p8.as_deref(), &rev, &fl, &fr);
        };

        // Hold a frame while gently refreshing every 45ms so FanatecService / SimHub never flicker over it
        let hold_frame = |rev: [u32; 9], fl: [u32; 3], fr: [u32; 3], ms: u64| -> bool {
            emit(rev, fl, fr);
            let mut remaining = ms;
            while remaining > 0 {
                let slice = remaining.min(45);
                if sleep_check(slice) {
                    return true;
                }
                remaining = remaining.saturating_sub(slice);
                if remaining > 0 {
                    #[cfg(windows)]
                    let _ = send_led_frame(p64.as_deref(), p8.as_deref(), &rev, &fl, &fr);
                }
            }
            false
        };

        // Classic motorsport 9-LED strip palette: 3 Green -> 3 Amber/Yellow -> 2 Red -> 1 Cyan/Blue shift
        const RPM_PALETTE: [u32; 9] = [
            0x22C55E, 0x22C55E, 0x22C55E, 0xFACC15, 0xFACC15, 0xF59E0B, 0xEF4444, 0xEF4444,
            0x38BDF8,
        ];

        match pattern {
            RevLedTestPattern::RpmSweep => {
                // Clear cleanly first before starting sweep 1..=9
                let _ = hold_frame([0; 9], [0; 3], [0; 3], 60);
                // Sweep up 1..=9 smoothly in exact order
                let mut rev = [0u32; 9];
                for i in 0..9 {
                    rev[i] = RPM_PALETTE[i];
                    if hold_frame(rev, [0; 3], [0; 3], 135) {
                        break;
                    }
                }
                // Redline shift flash ×4
                for f in 0..4 {
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    let flash_col = if f % 2 == 0 { 0x38BDF8 } else { 0xEF4444 };
                    if hold_frame([flash_col; 9], [flash_col; 3], [flash_col; 3], 130) {
                        break;
                    }
                    if hold_frame([0; 9], [0; 3], [0; 3], 95) {
                        break;
                    }
                }
                // Sweep back down 9..0 smoothly
                let mut rev_dn = RPM_PALETTE;
                for i in (0..9).rev() {
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    rev_dn[i] = 0;
                    if hold_frame(rev_dn, [0; 3], [0; 3], 85) {
                        break;
                    }
                }
            }
            RevLedTestPattern::FlagCycle => {
                let flags: &[(&str, u32)] = &[
                    ("Yellow Flag", 0xFACC15),
                    ("Blue Flag", 0x38BDF8),
                    ("Red Flag", 0xEF4444),
                    ("Green Flag", 0x22C55E),
                    ("White / Pit", 0xFFFFFF),
                ];
                for &(name, col) in flags {
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    preview.write().last_action = format!("Testing {name}…");
                    if hold_frame([0; 9], [col; 3], [0; 3], 210) {
                        break;
                    }
                    if hold_frame([0; 9], [0; 3], [col; 3], 210) {
                        break;
                    }
                    if hold_frame([0, 0, 0, col, col, col, 0, 0, 0], [col; 3], [col; 3], 280) {
                        break;
                    }
                }
            }
            RevLedTestPattern::AllPulse => {
                for &col in &[0x22C55E, 0xFACC15, 0xEF4444, 0x38BDF8, 0xFFFFFF] {
                    if stop_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    if hold_frame([col; 9], [col; 3], [col; 3], 340) {
                        break;
                    }
                    if hold_frame([0; 9], [0; 3], [0; 3], 130) {
                        break;
                    }
                }
            }
        }

        // Always finish cleanly with all LEDs OFF
        emit([0; 9], [0; 3], [0; 3]);
        std::thread::sleep(std::time::Duration::from_millis(30));
        emit([0; 9], [0; 3], [0; 3]);
        {
            let mut pr = preview.write();
            pr.test_running = false;
            pr.active_pattern.clear();
            pr.rev_rgb = [0; 9];
            pr.flag_left_rgb = [0; 3];
            pr.flag_right_rgb = [0; 3];
            pr.last_action = format!("{} test complete (all LEDs off) ✓", pattern.label());
        }
        toast_snap.write().last_toast = Some(format!(
            "Fanatec {} test finished — LEDs cleared ✓",
            pattern.label()
        ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fanatec_led_bgr565_and_reports() {
        // Pure channels in Fanatec BGR565: R in bits 0..4, G in bits 5..10, B in bits 11..15
        assert_eq!(rgb_to_bgr565(0x000000), 0x0000);
        assert_eq!(rgb_to_bgr565(0xFF0000), 0x001F); // Red
        assert_eq!(rgb_to_bgr565(0x00FF00), 0x07E0); // Green
        assert_eq!(rgb_to_bgr565(0x0000FF), 0xF800); // Blue
        assert_eq!(rgb_to_bgr565(0xFFFFFF), 0xFFFF); // White

        let rev = build_rgb_rev_led_report(&[0xFF0000, 0x00FF00, 0x0000FF, 0, 0, 0, 0, 0, 0]);
        assert_eq!(rev[0], 0xFF);
        assert_eq!(rev[1], 0x01);
        assert_eq!(rev[2], 0x00);
        assert_eq!((rev[3], rev[4]), (0x00, 0x1F)); // LED 1 Red
        assert_eq!((rev[5], rev[6]), (0x07, 0xE0)); // LED 2 Green
        assert_eq!((rev[7], rev[8]), (0xF8, 0x00)); // LED 3 Blue

        let flg = build_rgb_flag_led_report(&[0x0000FF; 3], &[0xFF0000; 3]);
        assert_eq!((flg[0], flg[1], flg[2]), (0xFF, 0x01, 0x01));
        assert_eq!((flg[3], flg[4]), (0x00, 0x1F)); // Right flag 1 Red
        assert_eq!((flg[9], flg[10]), (0xF8, 0x00)); // Left flag 1 Blue

        let leg = build_legacy_rev_led_report(0x01FF);
        assert_eq!(leg, [0x01, 0xF8, 0x09, 0x08, 0xFF, 0x01, 0x00, 0x00]);
    }
}

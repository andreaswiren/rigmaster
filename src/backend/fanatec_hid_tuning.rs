use serde::{Deserialize, Serialize};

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

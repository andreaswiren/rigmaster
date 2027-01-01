//! Wireless Keyboard, Mouse & Peripheral Battery Monitor.
//!
//! Supports three live telemetry sources natively on Windows (zero vendor bloat required):
//! 1. **Logitech Unifying / Bolt / Lightspeed Receivers** (`VID_046D`, PIDs `C52B`, `C548`, `C539`, `C53F`, `C545`, `C547`, `C54D`)
//!    via native **HID++ 2.0 & HID++ 1.0** over non-exclusive Win32 overlapped HID I/O — reads paired device names,
//!    device type (Keyboard / Mouse / Trackpad), exact battery percentage, and charging state across slots 1..=6.
//! 2. **Windows Bluetooth / BLE GATT Battery Service** via native `SetupDiGetDevicePropertyW`
//!    (`DEVPKEY_Device_BatteryLevel` = `{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2`).
//! 3. **2.4 GHz Wireless USB Receivers** (e.g. Compx `VID_25A7&PID_FA61`, 8BitDo `VID_2DC8&PID_3109`) — detects presence
//!    and reports live connection status (plus battery if exposed via HID Battery Strength).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeripheralKind {
    Keyboard,
    Mouse,
    Headset,
    Controller,
    Peripheral,
}

impl PeripheralKind {
    pub fn icon_key(&self) -> &'static str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Mouse => "mouse",
            Self::Headset => "headset",
            Self::Controller => "gamepad",
            Self::Peripheral => "logitech",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Keyboard => "Keyboard",
            Self::Mouse => "Mouse",
            Self::Headset => "Headset",
            Self::Controller => "Controller",
            Self::Peripheral => "Wireless",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PeripheralBatteryDevice {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub kind: PeripheralKind,
    pub battery_pct: Option<u8>,
    pub charging: bool,
    pub online: bool,
    pub transport: String,
    pub status_text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PeripheralsBatterySnapshot {
    pub devices: Vec<PeripheralBatteryDevice>,
    pub low_battery_threshold_pct: u8,
}

impl PeripheralsBatterySnapshot {
    pub fn low_devices(&self) -> Vec<&PeripheralBatteryDevice> {
        let thresh = if self.low_battery_threshold_pct == 0 {
            20
        } else {
            self.low_battery_threshold_pct
        };
        self.devices
            .iter()
            .filter(|d| {
                d.online
                    && !d.charging
                    && d.battery_pct.map(|p| p <= thresh).unwrap_or(false)
            })
            .collect()
    }

    pub fn low_count(&self) -> usize {
        self.low_devices().len()
    }
}

pub fn poll_peripheral_batteries(low_threshold_pct: u8) -> PeripheralsBatterySnapshot {
    let mut devices: Vec<PeripheralBatteryDevice> = Vec::new();
    #[cfg(windows)]
    {
        devices.extend(poll_logitech_hidpp_receivers());
        devices.extend(poll_windows_pnp_battery_devices());
        devices.extend(poll_generic_wireless_receivers(&devices));
    }
    // Deduplicate by lowercase name + kind
    let mut dedup: Vec<PeripheralBatteryDevice> = Vec::new();
    for d in devices {
        if !dedup.iter().any(|x| {
            x.name.eq_ignore_ascii_case(&d.name) && x.kind == d.kind
        }) {
            dedup.push(d);
        }
    }
    PeripheralsBatterySnapshot {
        devices: dedup,
        low_battery_threshold_pct: low_threshold_pct.clamp(5, 50),
    }
}

fn classify_kind_from_name(name: &str) -> PeripheralKind {
    let l = name.to_ascii_lowercase();
    if l.contains("mouse")
        || l.contains("mus")
        || l.contains("mx master")
        || l.contains("mx anywhere")
        || l.contains("mx vertical")
        || l.contains("superlight")
        || l.contains("g pro")
        || l.contains("g305")
        || l.contains("g502")
        || l.contains("g604")
        || l.contains("g703")
        || l.contains("g903")
        || l.contains("m705")
        || l.contains("m720")
        || l.contains("m510")
        || l.contains("m325")
        || l.contains("m185")
        || l.contains("trackball")
        || l.contains("ergo")
        || l.contains("viper")
        || l.contains("deathadder")
        || l.contains("aerox")
    {
        PeripheralKind::Mouse
    } else if l.contains("keyboard")
        || l.contains("tangentbord")
        || l.contains("k400")
        || l.contains("k830")
        || l.contains("k780")
        || l.contains("k380")
        || l.contains("k850")
        || l.contains("k270")
        || l.contains("k360")
        || l.contains("k520")
        || l.contains("mx keys")
        || l.contains("craft")
        || l.contains("g915")
        || l.contains("keychron")
        || l.contains("apex pro")
    {
        PeripheralKind::Keyboard
    } else if l.contains("headset") || l.contains("arctis") || l.contains("nova") || l.contains("airpods") {
        PeripheralKind::Headset
    } else if l.contains("controller") || l.contains("gamepad") || l.contains("8bitdo") || l.contains("xbox") || l.contains("dualsense") {
        PeripheralKind::Controller
    } else {
        PeripheralKind::Peripheral
    }
}

/// Map HID++ 2.0 `0x1001` voltage (mV) for alkaline/Li-ion cells to an estimated battery percentage.
pub fn estimate_pct_from_mv(mv: u16) -> u8 {
    if mv >= 3200 {
        // Li-Ion 1S cell (3500..4180 mV)
        let frac = ((mv as f32 - 3500.0) / (4150.0 - 3500.0)).clamp(0.0, 1.0);
        (frac * 100.0).round() as u8
    } else if mv >= 2000 {
        // 2x AA / AAA Alkaline (2100..3050 mV)
        let frac = ((mv as f32 - 2100.0) / (3000.0 - 2100.0)).clamp(0.0, 1.0);
        (frac * 100.0).round() as u8
    } else if mv >= 900 {
        // 1x AA Alkaline (1050..1520 mV)
        let frac = ((mv as f32 - 1050.0) / (1500.0 - 1050.0)).clamp(0.0, 1.0);
        (frac * 100.0).round() as u8
    } else {
        0
    }
}

#[cfg(windows)]
fn poll_logitech_hidpp_receivers() -> Vec<PeripheralBatteryDevice> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HIDP_CAPS, HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidP_GetCaps,
    };
    use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        ReadFile, WriteFile,
    };
    use windows::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::core::PCWSTR;

    const GENERIC_RW: u32 = 0x8000_0000 | 0x4000_0000;
    const LOGI_RECEIVER_PIDS: &[&str] = &[
        "PID_C52B", // Unifying
        "PID_C548", // Bolt
        "PID_C539", // Lightspeed G Pro
        "PID_C53F", // Lightspeed G305/G703
        "PID_C545", // Lightspeed G502X
        "PID_C547", // Lightspeed Superlight
        "PID_C54D", // Lightspeed G915
    ];

    unsafe fn hid_xfer(handle: HANDLE, out_report: &[u8], expect_dev: u8, timeout_ms: u32) -> Option<Vec<u8>> {
        unsafe {
            let write_ev = CreateEventW(None, true, false, PCWSTR::null()).ok()?;
            let mut ov_w = OVERLAPPED {
                hEvent: write_ev,
                ..Default::default()
            };
            let mut written = 0u32;
            if WriteFile(handle, Some(out_report), Some(&mut written), Some(&mut ov_w)).is_err() {
                if GetLastError() == ERROR_IO_PENDING {
                    if WaitForSingleObject(write_ev, 80) != windows::Win32::Foundation::WAIT_OBJECT_0 {
                        let _ = CancelIo(handle);
                        let _ = CloseHandle(write_ev);
                        return None;
                    }
                    let _ = GetOverlappedResult(handle, &ov_w, &mut written, false);
                } else {
                    let _ = CloseHandle(write_ev);
                    return None;
                }
            }
            let _ = CloseHandle(write_ev);

            // Read up to 4 frames until we see a response matching expect_dev
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);
            for _ in 0..5 {
                let rem = deadline
                    .saturating_duration_since(std::time::Instant::now())
                    .as_millis() as u32;
                if rem == 0 {
                    break;
                }
                let read_ev = CreateEventW(None, true, false, PCWSTR::null()).ok()?;
                let mut ov_r = OVERLAPPED {
                    hEvent: read_ev,
                    ..Default::default()
                };
                let mut in_buf = vec![0u8; 20];
                let mut got = 0u32;
                let ok = if ReadFile(handle, Some(&mut in_buf), Some(&mut got), Some(&mut ov_r)).is_ok() {
                    true
                } else if GetLastError() == ERROR_IO_PENDING {
                    if WaitForSingleObject(read_ev, rem.min(90)) == windows::Win32::Foundation::WAIT_OBJECT_0 {
                        GetOverlappedResult(handle, &ov_r, &mut got, false).is_ok()
                    } else {
                        let _ = CancelIo(handle);
                        false
                    }
                } else {
                    false
                };
                let _ = CloseHandle(read_ev);
                if ok && got >= 7 && (in_buf[0] == 0x10 || in_buf[0] == 0x11) && in_buf[1] == expect_dev {
                    in_buf.truncate(got as usize);
                    return Some(in_buf);
                }
            }
            None
        }
    }

    unsafe fn hidpp20_find_feature(handle: HANDLE, dev_idx: u8, feature_id: u16, report_len: usize) -> Option<u8> {
        let mut req = vec![0u8; report_len];
        req[0] = if report_len >= 20 { 0x11 } else { 0x10 };
        req[1] = dev_idx;
        req[2] = 0x00; // IRoot feature index 0
        req[3] = 0x0A; // getFeature (func 0, sw_id 0xA)
        req[4] = (feature_id >> 8) as u8;
        req[5] = (feature_id & 0xFF) as u8;
        let resp = unsafe { hid_xfer(handle, &req, dev_idx, 100)? };
        if resp.len() >= 5 && resp[2] != 0x8F && resp[2] != 0xFF && resp[4] != 0 {
            Some(resp[4])
        } else {
            None
        }
    }

    unsafe fn query_receiver_slot_name_hidpp10(handle: HANDLE, dev_idx: u8, short_len: usize) -> Option<String> {
        // HID++ 1.0 receiver register 0xB5 (pairing info), sub 0x40 + (dev_idx - 1) = device name
        let mut req = vec![0u8; short_len];
        req[0] = 0x10;
        req[1] = 0xFF; // Receiver
        req[2] = 0x83; // GET_LONG_REGISTER
        req[3] = 0xB5;
        req[4] = 0x40u8.saturating_add(dev_idx.saturating_sub(1));
        let resp = unsafe { hid_xfer(handle, &req, 0xFF, 90)? };
        if resp.len() >= 8 && resp[2] == 0x83 && resp[3] == 0xB5 {
            let name_len = (resp[5] as usize).min(resp.len().saturating_sub(6)).min(14);
            if name_len > 0 {
                let s = String::from_utf8_lossy(&resp[6..6 + name_len])
                    .trim_matches('\0')
                    .trim()
                    .to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }

    let mut found: Vec<PeripheralBatteryDevice> = Vec::new();

    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let Ok(dev_info) = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            return found;
        };

        let mut short_handle: Option<(HANDLE, usize, String)> = None;
        let mut long_handle: Option<(HANDLE, usize, String)> = None;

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
            let _ = SetupDiGetDeviceInterfaceDetailW(dev_info, &if_data, None, 0, Some(&mut req_size), None);
            if req_size < 8 {
                continue;
            }
            let mut buf = vec![0u8; req_size as usize];
            let detail_ptr = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail_ptr).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(dev_info, &if_data, Some(detail_ptr), req_size, None, None).is_err() {
                continue;
            }
            let path_ptr = std::ptr::addr_of!((*detail_ptr).DevicePath) as *const u16;
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 && len < 512 {
                len += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
            let up = path.to_uppercase();
            if !up.contains("VID_046D") || !LOGI_RECEIVER_PIDS.iter().any(|p| up.contains(p)) {
                continue;
            }
            let transport = if up.contains("PID_C548") {
                "Logitech Bolt"
            } else if up.contains("PID_C52B") {
                "Logitech Unifying"
            } else {
                "Logitech Lightspeed"
            };

            let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
            let Ok(h) = CreateFileW(
                PCWSTR(wide.as_ptr()),
                GENERIC_RW,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            ) else {
                continue;
            };
            if h == INVALID_HANDLE_VALUE {
                continue;
            }

            let mut ppd = windows::Win32::Devices::HumanInterfaceDevice::PHIDP_PREPARSED_DATA::default();
            if HidD_GetPreparsedData(h, &mut ppd) {
                let mut caps = HIDP_CAPS::default();
                let ok_caps = HidP_GetCaps(ppd, &mut caps).is_ok();
                let _ = HidD_FreePreparsedData(ppd);
                if ok_caps && caps.UsagePage == 0xFF00 {
                    let out_len = caps.OutputReportByteLength as usize;
                    if out_len == 7 && short_handle.is_none() {
                        short_handle = Some((h, out_len, transport.to_string()));
                        continue;
                    } else if out_len == 20 && long_handle.is_none() {
                        long_handle = Some((h, out_len, transport.to_string()));
                        continue;
                    }
                }
            }
            let _ = CloseHandle(h);
        }
        let _ = SetupDiDestroyDeviceInfoList(dev_info);

        let primary = long_handle.as_ref().or(short_handle.as_ref());
        if let Some((h_ref, rlen_ref, transport)) = primary {
            let h = *h_ref;
            let rlen = *rlen_ref;
            for dev_idx in 1u8..=6u8 {
                // First query pairing name from receiver (fast, even if device is sleeping!)
                let paired_name = if let Some((sh, sl, _)) = short_handle.as_ref() {
                    query_receiver_slot_name_hidpp10(*sh, dev_idx, *sl)
                } else {
                    None
                };

                // Ping device via HID++ 2.0 IRoot ping (feature 0, func 1)
                let mut ping = vec![0u8; rlen];
                ping[0] = if rlen >= 20 { 0x11 } else { 0x10 };
                ping[1] = dev_idx;
                ping[2] = 0x00;
                ping[3] = 0x1A; // ping
                ping[6] = 0x5A;
                let ping_resp = hid_xfer(h, &ping, dev_idx, 75);

                let is_error = ping_resp
                    .as_ref()
                    .map(|r| r.len() >= 5 && (r[2] == 0x8F || r[2] == 0xFF))
                    .unwrap_or(true);

                if is_error && paired_name.is_none() {
                    continue;
                }

                let mut dev_name = paired_name
                    .clone()
                    .unwrap_or_else(|| format!("Logitech Device #{dev_idx}"));
                let mut pct: Option<u8> = None;
                let mut charging = false;
                let online = !is_error;

                if online {
                    // Try HID++ 2.0 Unified Battery (0x1004)
                    if let Some(feat) = hidpp20_find_feature(h, dev_idx, 0x1004, rlen) {
                        let mut q = vec![0u8; rlen];
                        q[0] = if rlen >= 20 { 0x11 } else { 0x10 };
                        q[1] = dev_idx;
                        q[2] = feat;
                        q[3] = 0x1A; // get_status
                        if let Some(r) = hid_xfer(h, &q, dev_idx, 90) {
                            if r.len() >= 7 && r[2] == feat {
                                if r[4] <= 100 && r[4] > 0 {
                                    pct = Some(r[4]);
                                } else {
                                    // level bitmask in r[5]: 8=full, 4=good, 2=low, 1=crit
                                    pct = match r[5] {
                                        b if b & 8 != 0 => Some(95),
                                        b if b & 4 != 0 => Some(60),
                                        b if b & 2 != 0 => Some(20),
                                        b if b & 1 != 0 => Some(5),
                                        _ => None,
                                    };
                                }
                                charging = matches!(r[6], 1 | 2 | 3);
                            }
                        }
                    }
                    // Fallback: HID++ 2.0 Battery Status (0x1000)
                    if pct.is_none() {
                        if let Some(feat) = hidpp20_find_feature(h, dev_idx, 0x1000, rlen) {
                            let mut q = vec![0u8; rlen];
                            q[0] = if rlen >= 20 { 0x11 } else { 0x10 };
                            q[1] = dev_idx;
                            q[2] = feat;
                            q[3] = 0x0A; // getBatteryLevelStatus
                            if let Some(r) = hid_xfer(h, &q, dev_idx, 90) {
                                if r.len() >= 7 && r[2] == feat {
                                    if r[4] <= 100 {
                                        pct = Some(r[4]);
                                    }
                                    charging = matches!(r[6], 1 | 2 | 3);
                                }
                            }
                        }
                    }
                    // Fallback: HID++ 2.0 Battery Voltage (0x1001)
                    if pct.is_none() {
                        if let Some(feat) = hidpp20_find_feature(h, dev_idx, 0x1001, rlen) {
                            let mut q = vec![0u8; rlen];
                            q[0] = if rlen >= 20 { 0x11 } else { 0x10 };
                            q[1] = dev_idx;
                            q[2] = feat;
                            q[3] = 0x0A;
                            if let Some(r) = hid_xfer(h, &q, dev_idx, 90) {
                                if r.len() >= 7 && r[2] == feat {
                                    let mv = ((r[4] as u16) << 8) | (r[5] as u16);
                                    if mv >= 900 {
                                        pct = Some(estimate_pct_from_mv(mv));
                                    }
                                    charging = (r[6] & 0x80) != 0;
                                }
                            }
                        }
                    }
                    // Query HID++ 2.0 Device Name (0x0005) if receiver didn't have one
                    if paired_name.is_none() {
                        if let Some(feat) = hidpp20_find_feature(h, dev_idx, 0x0005, rlen) {
                            let mut q = vec![0u8; rlen];
                            q[0] = if rlen >= 20 { 0x11 } else { 0x10 };
                            q[1] = dev_idx;
                            q[2] = feat;
                            q[3] = 0x1A; // getDeviceName(offset=0)
                            if let Some(r) = hid_xfer(h, &q, dev_idx, 90) {
                                if r.len() >= 8 && r[2] == feat {
                                    let s = String::from_utf8_lossy(&r[4..])
                                        .trim_matches('\0')
                                        .trim()
                                        .to_string();
                                    if !s.is_empty() {
                                        dev_name = s;
                                    }
                                }
                            }
                        }
                    }
                }

                // Fallback: HID++ 1.0 battery register 0x07
                if pct.is_none() {
                    if let Some((sh, sl, _)) = short_handle.as_ref() {
                        let mut q = vec![0u8; *sl];
                        q[0] = 0x10;
                        q[1] = dev_idx;
                        q[2] = 0x81; // GET_REGISTER
                        q[3] = 0x07; // Battery status
                        if let Some(r) = hid_xfer(*sh, &q, dev_idx, 75) {
                            if r.len() >= 7 && r[2] == 0x81 && r[3] == 0x07 {
                                pct = match r[4] {
                                    7 => Some(95),
                                    5 => Some(65),
                                    3 => Some(30),
                                    1 => Some(10),
                                    _ => None,
                                };
                                charging = r[5] == 0x21 || r[5] == 0x25;
                            }
                        }
                    }
                }

                let kind = classify_kind_from_name(&dev_name);
                let status_text = if !online {
                    "Standby / Sleeping".into()
                } else if charging {
                    match pct {
                        Some(p) => format!("Charging · {p}%"),
                        None => "Charging".into(),
                    }
                } else if let Some(p) = pct {
                    format!("{p}%")
                } else {
                    "Online".into()
                };

                found.push(PeripheralBatteryDevice {
                    id: format!("logi-slot-{dev_idx}"),
                    name: dev_name,
                    vendor: "Logitech".into(),
                    kind,
                    battery_pct: pct,
                    charging,
                    online,
                    transport: transport.clone(),
                    status_text,
                });
            }
        }

        if let Some((h, _, _)) = short_handle {
            let _ = CloseHandle(h);
        }
        if let Some((h, _, _)) = long_handle {
            let _ = CloseHandle(h);
        }
    }

    found
}

#[cfg(windows)]
fn poll_windows_pnp_battery_devices() -> Vec<PeripheralBatteryDevice> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_ALLCLASSES, DIGCF_PRESENT, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDevicePropertyW,
    };
    use windows::Win32::Devices::Properties::{DEVPKEY_Device_FriendlyName, DEVPROPTYPE};
    use windows::Win32::Foundation::DEVPROPKEY;
    use windows::core::{GUID, PCWSTR};

    // DEVPKEY_Bluetooth_BatteryLevel / Windows generic PnP Battery Level:
    // {104EA319-6EE2-4701-BD47-8DDBF425BBE5} pid 2
    const DEVPKEY_BATTERY_LEVEL: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5),
        pid: 2,
    };

    let mut out = Vec::new();
    unsafe {
        let Ok(dev_info) = SetupDiGetClassDevsW(
            None,
            PCWSTR::null(),
            None,
            DIGCF_ALLCLASSES | DIGCF_PRESENT,
        ) else {
            return out;
        };

        let mut idx = 0u32;
        loop {
            let mut did = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(dev_info, idx, &mut did).is_err() {
                break;
            }
            idx += 1;

            let mut prop_type = DEVPROPTYPE(0);
            let mut bat_buf = [0u8; 4];
            let mut req = 0u32;
            if SetupDiGetDevicePropertyW(
                dev_info,
                &did,
                &DEVPKEY_BATTERY_LEVEL,
                &mut prop_type,
                Some(&mut bat_buf),
                Some(&mut req),
                0,
            )
            .is_err()
                || req == 0
            {
                continue;
            }

            let pct = bat_buf[0].min(100);
            let mut name_buf = [0u8; 512];
            let mut name_req = 0u32;
            let mut name_type = DEVPROPTYPE(0);
            let friendly = if SetupDiGetDevicePropertyW(
                dev_info,
                &did,
                &DEVPKEY_Device_FriendlyName,
                &mut name_type,
                Some(&mut name_buf),
                Some(&mut name_req),
                0,
            )
            .is_ok()
                && name_req >= 2
            {
                let u16s: Vec<u16> = name_buf[..name_req as usize]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|&w| w != 0)
                    .collect();
                String::from_utf16_lossy(&u16s)
            } else {
                format!("Bluetooth Device #{idx}")
            };

            let kind = classify_kind_from_name(&friendly);
            out.push(PeripheralBatteryDevice {
                id: format!("bt-pnp-{idx}"),
                name: friendly.clone(),
                vendor: "Bluetooth".into(),
                kind,
                battery_pct: Some(pct),
                charging: false,
                online: true,
                transport: "Bluetooth LE".into(),
                status_text: format!("{pct}%"),
            });
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }
    out
}

#[cfg(windows)]
fn poll_generic_wireless_receivers(existing: &[PeripheralBatteryDevice]) -> Vec<PeripheralBatteryDevice> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::HidD_GetHidGuid;
    use windows::core::PCWSTR;

    let mut out = Vec::new();
    let mut seen_compx = false;
    let mut seen_8bitdo = false;
    let mut seen_logi_fallback = existing.iter().any(|d| d.vendor == "Logitech");

    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let Ok(dev_info) = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        ) else {
            return out;
        };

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
            let _ = SetupDiGetDeviceInterfaceDetailW(dev_info, &if_data, None, 0, Some(&mut req_size), None);
            if req_size < 8 {
                continue;
            }
            let mut buf = vec![0u8; req_size as usize];
            let detail_ptr = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail_ptr).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(dev_info, &if_data, Some(detail_ptr), req_size, None, None).is_err() {
                continue;
            }
            let path_ptr = std::ptr::addr_of!((*detail_ptr).DevicePath) as *const u16;
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 && len < 512 {
                len += 1;
            }
            let up = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len)).to_uppercase();

            if !seen_compx && up.contains("VID_25A7") && up.contains("PID_FA61") {
                seen_compx = true;
                out.push(PeripheralBatteryDevice {
                    id: "usb-25a7-fa61".into(),
                    name: "2.4G Wireless Mouse / KB".into(),
                    vendor: "2.4G Wireless".into(),
                    kind: PeripheralKind::Mouse,
                    battery_pct: None,
                    charging: false,
                    online: true,
                    transport: "2.4G Dongle".into(),
                    status_text: "Connected (no sensor)".into(),
                });
            }
            if !seen_8bitdo && up.contains("VID_2DC8") && up.contains("PID_3109") {
                seen_8bitdo = true;
                out.push(PeripheralBatteryDevice {
                    id: "usb-2dc8-3109".into(),
                    name: "8BitDo Ultimate Wireless".into(),
                    vendor: "8BitDo".into(),
                    kind: PeripheralKind::Controller,
                    battery_pct: None,
                    charging: false,
                    online: true,
                    transport: "2.4G Wireless".into(),
                    status_text: "Connected".into(),
                });
            }
            if !seen_logi_fallback && up.contains("VID_046D") && up.contains("PID_C52B") {
                seen_logi_fallback = true;
                out.push(PeripheralBatteryDevice {
                    id: "usb-046d-c52b".into(),
                    name: "Logitech Unifying Receiver".into(),
                    vendor: "Logitech".into(),
                    kind: PeripheralKind::Keyboard,
                    battery_pct: None,
                    charging: false,
                    online: true,
                    transport: "Unifying HID++".into(),
                    status_text: "Receiver Online (wake KB/mouse)".into(),
                });
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(dev_info);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_voltage_and_low_battery_checks() {
        assert!(estimate_pct_from_mv(4120) >= 90);
        assert!(estimate_pct_from_mv(3560) <= 15);
        assert!(estimate_pct_from_mv(2950) >= 90);
        assert!(estimate_pct_from_mv(2200) <= 20);

        let snap = PeripheralsBatterySnapshot {
            low_battery_threshold_pct: 20,
            devices: vec![
                PeripheralBatteryDevice {
                    id: "kb1".into(),
                    name: "Logitech K400 Plus".into(),
                    vendor: "Logitech".into(),
                    kind: PeripheralKind::Keyboard,
                    battery_pct: Some(15),
                    charging: false,
                    online: true,
                    transport: "Logitech Unifying".into(),
                    status_text: "15%".into(),
                },
                PeripheralBatteryDevice {
                    id: "m1".into(),
                    name: "MX Master 3S".into(),
                    vendor: "Logitech".into(),
                    kind: PeripheralKind::Mouse,
                    battery_pct: Some(10),
                    charging: true,
                    online: true,
                    transport: "Logitech Bolt".into(),
                    status_text: "Charging · 10%".into(),
                },
            ],
        };
        assert_eq!(snap.low_count(), 1);
        assert_eq!(snap.low_devices()[0].name, "Logitech K400 Plus");
    }
}

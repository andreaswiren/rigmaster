/// Native Win32 HID battery reader for SteelSeries Arctis Nova Pro Wireless (VID 0x1038, PID 0x12E0).
/// Uses non-exclusive shared access + overlapped I/O timeout so it never conflicts with SteelSeries GG
/// and never blocks the polling thread.

#[derive(Clone, Debug, Default)]
pub struct HeadsetBatterySnapshot {
    pub detected: bool,
    pub model: String,
    pub headset_online: bool,
    pub headset_charging: bool,
    pub headset_pct: Option<u8>,
    pub dock_battery_pct: Option<u8>,
    pub status_label: String,
}

pub fn poll_headset_battery() -> HeadsetBatterySnapshot {
    #[cfg(windows)]
    {
        if let Some(snap) = poll_arctis_nova_pro_hid() {
            return snap;
        }
    }
    HeadsetBatterySnapshot {
        detected: false,
        model: "No Wireless Headset HID".into(),
        headset_online: false,
        headset_charging: false,
        headset_pct: None,
        dock_battery_pct: None,
        status_label: "Not detected".into(),
    }
}

#[cfg(windows)]
fn poll_arctis_nova_pro_hid() -> Option<HeadsetBatterySnapshot> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
        SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HIDP_CAPS, HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidP_GetCaps,
    };
    use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GetLastError, INVALID_HANDLE_VALUE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        ReadFile, WriteFile,
    };
    use windows::Win32::System::IO::{CancelIo, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::core::PCWSTR;

    const GENERIC_READ_WRITE: u32 = 0x8000_0000 | 0x4000_0000;

    unsafe {
        let hid_guid = HidD_GetHidGuid();
        let dev_info = SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;

        let mut result: Option<HeadsetBatterySnapshot> = None;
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
            if req_size < 8 {
                continue;
            }

            let mut buf = vec![0u8; req_size as usize];
            let detail_ptr = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail_ptr).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;

            if SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                Some(detail_ptr),
                req_size,
                None,
                None,
            )
            .is_err()
            {
                continue;
            }

            let path_ptr = std::ptr::addr_of!((*detail_ptr).DevicePath) as *const u16;
            let mut len = 0usize;
            while *path_ptr.add(len) != 0 && len < 512 {
                len += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
            let up = path.to_uppercase();
            if !(up.contains("VID_1038") && up.contains("PID_12E0") && up.contains("MI_04")) {
                continue;
            }

            let wide_path: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
            let handle = match CreateFileW(
                PCWSTR(wide_path.as_ptr()),
                GENERIC_READ_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            ) {
                Ok(h) if h != INVALID_HANDLE_VALUE => h,
                _ => continue,
            };

            let mut usage_page = 0u16;
            let mut in_len = 64usize;
            let mut out_len = 64usize;
            let mut ppd = windows::Win32::Devices::HumanInterfaceDevice::PHIDP_PREPARSED_DATA::default();
            if HidD_GetPreparsedData(handle, &mut ppd) {
                let mut caps = HIDP_CAPS::default();
                let _ = HidP_GetCaps(ppd, &mut caps);
                usage_page = caps.UsagePage;
                in_len = caps.InputReportByteLength as usize;
                out_len = caps.OutputReportByteLength as usize;
                let _ = HidD_FreePreparsedData(ppd);
            }

            if usage_page == 0xFFC0 && out_len >= 64 && in_len >= 64 {
                if let Ok(ev) = CreateEventW(None, true, false, PCWSTR::null()) {
                    let mut req = vec![0u8; out_len];
                    req[0] = 0x06;
                    req[1] = 0xB0;

                    let mut ov_w = OVERLAPPED {
                        hEvent: ev,
                        ..Default::default()
                    };
                    let mut written = 0u32;
                    let w_res = WriteFile(handle, Some(&req), Some(&mut written), Some(&mut ov_w));
                    let w_ok = if w_res.is_ok() {
                        true
                    } else if GetLastError() == ERROR_IO_PENDING {
                        WaitForSingleObject(ev, 150) == windows::Win32::Foundation::WAIT_OBJECT_0
                            && GetOverlappedResult(handle, &ov_w, &mut written, false).is_ok()
                    } else {
                        false
                    };

                    if w_ok {
                        let mut rep = vec![0u8; in_len];
                        let mut ov_r = OVERLAPPED {
                            hEvent: ev,
                            ..Default::default()
                        };
                        let mut read = 0u32;
                        let r_res = ReadFile(handle, Some(&mut rep), Some(&mut read), Some(&mut ov_r));
                        let r_ok = if r_res.is_ok() {
                            true
                        } else if GetLastError() == ERROR_IO_PENDING {
                            if WaitForSingleObject(ev, 180) == windows::Win32::Foundation::WAIT_OBJECT_0 {
                                GetOverlappedResult(handle, &ov_r, &mut read, false).is_ok()
                            } else {
                                let _ = CancelIo(handle);
                                false
                            }
                        } else {
                            false
                        };

                        if r_ok && read >= 16 && rep[0] == 0x06 && rep[1] == 0xB0 {
                            let hs_bars = rep[6].min(8);
                            let dock_bars = rep[7].min(8);
                            let conn = rep[15];
                            let online = conn == 0x08 || conn == 0x02;
                            let charging = conn == 0x02;
                            let dock_pct = ((dock_bars as u32 * 100) / 8) as u8;
                            let hs_pct = if online {
                                Some(((hs_bars as u32 * 100) / 8) as u8)
                            } else {
                                None
                            };
                            let status_label = match (online, charging, hs_pct) {
                                (true, true, Some(p)) => format!("Headset {p}% (Charging) · Dock {dock_pct}%"),
                                (true, false, Some(p)) => format!("Headset {p}% · Dock Spare {dock_pct}%"),
                                _ => format!("Headset Standby · Dock Spare {dock_pct}%"),
                            };
                            result = Some(HeadsetBatterySnapshot {
                                detected: true,
                                model: "Arctis Nova Pro Wireless".into(),
                                headset_online: online,
                                headset_charging: charging,
                                headset_pct: hs_pct,
                                dock_battery_pct: Some(dock_pct),
                                status_label,
                            });
                        }
                    }
                    let _ = CloseHandle(ev);
                }
            }

            let _ = CloseHandle(handle);
            if result.is_some() {
                break;
            }
        }

        let _ = SetupDiDestroyDeviceInfoList(dev_info);
        result
    }
}

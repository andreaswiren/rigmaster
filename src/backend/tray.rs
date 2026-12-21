use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc;

#[derive(Clone, Copy, Debug)]
pub enum TrayCommand {
    ToggleWindow,
    ToggleBigScreen,
    ToggleOverlay,
    FixAll,
    ToggleAutostart,
    Quit,
}

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
#[cfg(windows)]
static SAVED_DESKTOP_RECT: parking_lot::Mutex<Option<(i32, i32, i32, i32)>> =
    parking_lot::Mutex::new(None);
#[cfg(windows)]
static SAVED_DESKTOP_STYLE: parking_lot::Mutex<Option<i32>> =
    parking_lot::Mutex::new(None);

pub fn register_main_hwnd(hwnd_raw: isize) {
    if hwnd_raw != 0 {
        MAIN_HWND.store(hwnd_raw, Ordering::Relaxed);
    }
}

pub fn main_hwnd() -> isize {
    MAIN_HWND.load(Ordering::Relaxed)
}

pub fn is_main_window_visible_and_open() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
        let h = MAIN_HWND.load(Ordering::Relaxed);
        if h != 0 {
            let hwnd = HWND(h as *mut _);
            return unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() };
        }
        false
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Returns true when the main Rigmaster window is currently the active foreground window.
pub fn is_main_window_foreground() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        let h = MAIN_HWND.load(Ordering::Relaxed);
        if h != 0 {
            let fg = unsafe { GetForegroundWindow() };
            return (fg.0 as isize) == h;
        }
        false
    }
    #[cfg(not(windows))]
    {
        true
    }
}

/// Returns true ONLY when the active Windows foreground window belongs to a known racing sim executable.
/// This ensures Big Screen wheel/pedal navigation and live hardware polling stay 100% active whenever
/// Big Screen is open on screen (even if opened via a wheel button while a sim sits in the background),
/// yet immediately pause the instant the driver is actually focused inside the racing simulator!
pub fn is_foreground_sim_process() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        const SIM_EXES: &[&str] = &[
            "iracingsim64dx11.exe",
            "iracingsim64.exe",
            "le mans ultimate.exe",
            "lmu.exe",
            "rrre64.exe",
            "rrre.exe",
            "assettocorsaevo.exe",
            "acevo.exe",
            "assettocorsarally.exe",
            "acrally.exe",
            "acr.exe",
            "ams2avx.exe",
            "ams2.exe",
        ];
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid == 0 {
                return false;
            }
            if let Ok(proc_h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(
                    proc_h,
                    PROCESS_NAME_WIN32,
                    windows::core::PWSTR(buf.as_mut_ptr()),
                    &mut len,
                )
                .is_ok();
                let _ = CloseHandle(proc_h);
                if ok && len > 0 {
                    let full = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
                    let exe = full.rsplit(['\\', '/']).next().unwrap_or("");
                    return SIM_EXES.iter().any(|&s| s == exe);
                }
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn minimize_main_window() {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_NOTOPMOST, SW_MINIMIZE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
            ShowWindow,
        };
        let h = MAIN_HWND.load(Ordering::Relaxed);
        if h != 0 {
            let hwnd = HWND(h as *mut _);
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_NOTOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
    }
}

pub fn hide_main_window() {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
        let h = MAIN_HWND.load(Ordering::Relaxed);
        if h != 0 {
            unsafe {
                let _ = ShowWindow(HWND(h as *mut _), SW_HIDE);
            }
        }
    }
}

pub fn show_main_window() {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
        };
        let h = MAIN_HWND.load(Ordering::Relaxed);
        if h != 0 {
            unsafe {
                let hwnd = HWND(h as *mut _);
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

pub fn set_main_window_topmost(topmost: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
        };
        let h = MAIN_HWND.load(Ordering::Relaxed);
        if h != 0 {
            unsafe {
                let _ = SetWindowPos(
                    HWND(h as *mut _),
                    Some(if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST }),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}

/// Switches Rigmaster's main HWND cleanly between borderless Fullscreen Big Screen Cockpit
/// (`HWND_TOPMOST`, spanning primary monitor) and saved Desktop Pitwall window bounds.
/// Enters or exits fullscreen borderless Big Screen mode cleanly.
/// When `span_side_screens` is true on a horizontal multi-monitor rig (non-Surround Extended triples
/// or side displays), spans cleanly across all monitors sharing the primary vertical band so side
/// screens are covered seamlessly while the focused cockpit stays centered.
pub fn set_bigscreen_window_mode(enter: bool, always_on_top: bool) {
    set_bigscreen_window_mode_ex(enter, always_on_top, false);
}

pub fn set_bigscreen_window_mode_ex(enter: bool, always_on_top: bool, span_side_screens: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::Graphics::Dwm::{
            DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT,
            DWMWCP_DONOTROUND, DwmSetWindowAttribute,
        };
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_STYLE, GetClientRect, GetSystemMetrics, GetWindowLongW, GetWindowRect,
            HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, SIZE_RESTORED, SM_CXVIRTUALSCREEN,
            SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_RESTORE, SW_SHOW,
            SWP_FRAMECHANGED, SWP_SHOWWINDOW, SendMessageW, SetForegroundWindow, SetWindowLongW,
            SetWindowPos, ShowWindow, WM_SIZE, WS_BORDER, WS_CAPTION, WS_MAXIMIZEBOX,
            WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
        };

        let h = MAIN_HWND.load(Ordering::Relaxed);
        if h == 0 {
            return;
        }
        let hwnd = HWND(h as *mut _);
        unsafe {
            if enter {
                let mut r = RECT::default();
                if !IsIconic(hwnd).as_bool() && GetWindowRect(hwnd, &mut r).is_ok() {
                    let mut saved = SAVED_DESKTOP_RECT.lock();
                    if saved.is_none() && r.left > -10000 && (r.right - r.left) < 3200 {
                        *saved = Some((r.left, r.top, r.right - r.left, r.bottom - r.top));
                    }
                }
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = ShowWindow(hwnd, SW_RESTORE);

                // Strip WS_THICKFRAME / WS_CAPTION / WS_BORDER so Windows 11 DWM does NOT add an
                // invisible 7px resize shadow gap on the left, right, and bottom edges of fullscreen!
                let cur_style = GetWindowLongW(hwnd, GWL_STYLE);
                {
                    let mut saved_st = SAVED_DESKTOP_STYLE.lock();
                    if saved_st.is_none() {
                        *saved_st = Some(cur_style);
                    }
                }
                let strip_mask = (WS_CAPTION.0
                    | WS_THICKFRAME.0
                    | WS_MINIMIZEBOX.0
                    | WS_MAXIMIZEBOX.0
                    | WS_SYSMENU.0
                    | WS_BORDER.0) as i32;
                let borderless_style =
                    (cur_style & !strip_mask) | (WS_POPUP.0 | WS_VISIBLE.0) as i32;
                let _ = SetWindowLongW(hwnd, GWL_STYLE, borderless_style);

                // Disable Windows 11 DWM rounded corners in fullscreen so corners sit flush at (0,0)
                let pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &pref as *const _ as *const _,
                    std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );

                let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let (mx, my, mw, mh) = if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                    (
                        mi.rcMonitor.left,
                        mi.rcMonitor.top,
                        mi.rcMonitor.right - mi.rcMonitor.left,
                        mi.rcMonitor.bottom - mi.rcMonitor.top,
                    )
                } else {
                    (0, 0, 1920, 1080)
                };
                let (x, y, w, bh) = if span_side_screens {
                    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
                    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
                    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
                    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
                    if vw > mw + 100 && vh > 0 {
                        (vx, vy, vw, vh)
                    } else {
                        (mx, my, mw, mh)
                    }
                } else {
                    (mx, my, mw, mh)
                };
                let _ = SetWindowPos(
                    hwnd,
                    Some(if always_on_top {
                        HWND_TOPMOST
                    } else {
                        HWND_NOTOPMOST
                    }),
                    x,
                    y,
                    w,
                    bh,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                let _ = SetForegroundWindow(hwnd);
                // Ensure GPUI's DirectX renderer and Window.viewport_size always receive the exact client size
                let mut cr = RECT::default();
                if GetClientRect(hwnd, &mut cr).is_ok() {
                    let cw = (cr.right - cr.left).max(1) as usize;
                    let ch = (cr.bottom - cr.top).max(1) as usize;
                    let lparam = ((ch & 0xFFFF) << 16) | (cw & 0xFFFF);
                    let _ = SendMessageW(
                        hwnd,
                        WM_SIZE,
                        Some(windows::Win32::Foundation::WPARAM(SIZE_RESTORED as usize)),
                        Some(windows::Win32::Foundation::LPARAM(lparam as isize)),
                    );
                }
            } else {
                if let Some(orig_style) = SAVED_DESKTOP_STYLE.lock().take() {
                    let _ = SetWindowLongW(hwnd, GWL_STYLE, orig_style);
                }
                let pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DEFAULT;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &pref as *const _ as *const _,
                    std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
                let (x, y, w, bh) = SAVED_DESKTOP_RECT
                    .lock()
                    .take()
                    .unwrap_or((160, 90, 1480, 900));
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_NOTOPMOST),
                    x,
                    y,
                    w,
                    bh,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                let mut cr = RECT::default();
                if GetClientRect(hwnd, &mut cr).is_ok() {
                    let cw = (cr.right - cr.left).max(1) as usize;
                    let ch = (cr.bottom - cr.top).max(1) as usize;
                    let lparam = ((ch & 0xFFFF) << 16) | (cw & 0xFFFF);
                    let _ = SendMessageW(
                        hwnd,
                        WM_SIZE,
                        Some(windows::Win32::Foundation::WPARAM(SIZE_RESTORED as usize)),
                        Some(windows::Win32::Foundation::LPARAM(lparam as isize)),
                    );
                }
            }
        }
    }
}

pub fn toggle_main_window_visibility() {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
        let h = MAIN_HWND.load(Ordering::Relaxed);
        if h != 0 {
            let vis = unsafe { IsWindowVisible(HWND(h as *mut _)).as_bool() };
            if vis {
                hide_main_window();
            } else {
                show_main_window();
            }
        }
    }
}

/// Spawns a native Windows system tray icon (`Shell_NotifyIconW`) using the embedded `app.ico`
/// resource (ID 1). Left-click shows/hides Rigmaster; right-click opens the quick action menu.
pub fn spawn_tray_icon(tx: mpsc::Sender<TrayCommand>) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        use std::sync::OnceLock;
        use std::sync::atomic::AtomicU32;
        use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
            DispatchMessageW, GetCursorPos, GetMessageW, HICON, IDI_APPLICATION, IMAGE_ICON,
            LR_DEFAULTSIZE, LR_SHARED, LoadIconW, LoadImageW, MF_CHECKED, MF_SEPARATOR, MF_STRING,
            MF_UNCHECKED, MSG, PostMessageW, RegisterClassW, RegisterWindowMessageW,
            SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TrackPopupMenu,
            TranslateMessage, WM_APP, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
            WNDCLASSW,
        };
        use windows::core::PCWSTR;

        const WM_TRAY: u32 = WM_APP + 42;
        const ID_SHOW: u32 = 1001;
        const ID_BIGSCREEN: u32 = 1005;
        const ID_OVERLAY: u32 = 1002;
        const ID_FIXALL: u32 = 1003;
        const ID_AUTOSTART: u32 = 1004;
        const ID_QUIT: u32 = 1099;

        static TRAY_TX: OnceLock<mpsc::Sender<TrayCommand>> = OnceLock::new();
        static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
        static TRAY_ICON_RAW: AtomicIsize = AtomicIsize::new(0);
        let _ = TRAY_TX.set(tx);

        unsafe fn add_tray_icon(hwnd: HWND, icon: HICON) {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY,
                hIcon: icon,
                ..Default::default()
            };
            let tip: Vec<u16> = "Rigmaster v2 — Click to Show / Hide".encode_utf16().collect();
            let n = tip.len().min(nid.szTip.len() - 1);
            nid.szTip[..n].copy_from_slice(&tip[..n]);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_ADD, &nid);
            }
        }

        unsafe extern "system" fn wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            let tb_msg = WM_TASKBAR_CREATED.load(Ordering::Relaxed);
            if tb_msg != 0 && msg == tb_msg {
                let icon_ptr = TRAY_ICON_RAW.load(Ordering::Relaxed) as *mut core::ffi::c_void;
                unsafe { add_tray_icon(hwnd, HICON(icon_ptr)) };
                return LRESULT(0);
            }
            if msg == WM_TRAY {
                let ev = (lparam.0 as u32) & 0xFFFF;
                if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                    toggle_main_window_visibility();
                    return LRESULT(0);
                }
                if ev == WM_RBUTTONUP {
                    unsafe {
                        let Ok(menu) = CreatePopupMenu() else {
                            return LRESULT(0);
                        };
                        let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
                        let s_show = w("Show / Hide Rigmaster");
                        let s_ov = w("Toggle 7.1 Sound Overlay");
                        let s_fix = w("Fix All Drifts");
                        let s_auto = w("Start with Windows (Minimized)");
                        let s_quit = w("Quit Rigmaster");

                        let auto_flag = if crate::backend::autostart::is_autostart_enabled() {
                            MF_STRING | MF_CHECKED
                        } else {
                            MF_STRING | MF_UNCHECKED
                        };

                        let s_bs: Vec<u16> = "Toggle Big Screen Cockpit (Fullscreen)\0".encode_utf16().collect();
                        let _ = AppendMenuW(menu, MF_STRING, ID_SHOW as usize, PCWSTR(s_show.as_ptr()));
                        let _ = AppendMenuW(menu, MF_STRING, ID_BIGSCREEN as usize, PCWSTR(s_bs.as_ptr()));
                        let _ = AppendMenuW(menu, MF_STRING, ID_OVERLAY as usize, PCWSTR(s_ov.as_ptr()));
                        let _ = AppendMenuW(menu, MF_STRING, ID_FIXALL as usize, PCWSTR(s_fix.as_ptr()));
                        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                        let _ = AppendMenuW(menu, auto_flag, ID_AUTOSTART as usize, PCWSTR(s_auto.as_ptr()));
                        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                        let _ = AppendMenuW(menu, MF_STRING, ID_QUIT as usize, PCWSTR(s_quit.as_ptr()));

                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        let _ = SetForegroundWindow(hwnd);
                        let cmd = TrackPopupMenu(
                            menu,
                            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                            pt.x,
                            pt.y,
                            Some(0),
                            hwnd,
                            None,
                        );
                        let _ = DestroyMenu(menu);
                        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));

                        if let Some(sender) = TRAY_TX.get() {
                            match cmd.0 as u32 {
                                ID_SHOW => {
                                    toggle_main_window_visibility();
                                }
                                ID_BIGSCREEN => {
                                    show_main_window();
                                    let _ = sender.send(TrayCommand::ToggleBigScreen);
                                }
                                ID_OVERLAY => {
                                    let _ = sender.send(TrayCommand::ToggleOverlay);
                                }
                                ID_FIXALL => {
                                    let _ = sender.send(TrayCommand::FixAll);
                                }
                                ID_AUTOSTART => {
                                    let _ = sender.send(TrayCommand::ToggleAutostart);
                                }
                                ID_QUIT => {
                                    let nid = NOTIFYICONDATAW {
                                        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                                        hWnd: hwnd,
                                        uID: 1,
                                        ..Default::default()
                                    };
                                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                                    let _ = sender.send(TrayCommand::Quit);
                                    std::process::exit(0);
                                }
                                _ => {}
                            }
                        }
                    }
                    return LRESULT(0);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }

        unsafe {
            let Ok(hmod) = GetModuleHandleW(None) else { return };
            let hinst: HINSTANCE = hmod.into();
            let cls: Vec<u16> = "RigmasterTrayHost\0".encode_utf16().collect();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst,
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);

            let Ok(hwnd) = CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR(cls.as_ptr()),
                Default::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst),
                None,
            ) else {
                return;
            };

            let tb_name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
            WM_TASKBAR_CREATED.store(
                RegisterWindowMessageW(PCWSTR(tb_name.as_ptr())),
                Ordering::Relaxed,
            );

            let icon = LoadImageW(
                Some(hinst),
                PCWSTR(1 as *const u16),
                IMAGE_ICON,
                16,
                16,
                LR_SHARED | LR_DEFAULTSIZE,
            )
            .map(|h| HICON(h.0))
            .ok()
            .filter(|h| !h.is_invalid())
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default();
            TRAY_ICON_RAW.store(icon.0 as isize, Ordering::Relaxed);

            add_tray_icon(hwnd, icon);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    });
}

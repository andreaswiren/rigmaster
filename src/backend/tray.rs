use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc;

#[derive(Clone, Copy, Debug)]
pub enum TrayCommand {
    ToggleWindow,
    ToggleOverlay,
    FixAll,
    ToggleAutostart,
    Quit,
}

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn register_main_hwnd(hwnd_raw: isize) {
    if hwnd_raw != 0 {
        MAIN_HWND.store(hwnd_raw, Ordering::Relaxed);
    }
}

pub fn main_hwnd() -> isize {
    MAIN_HWND.load(Ordering::Relaxed)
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

                        let _ = AppendMenuW(menu, MF_STRING, ID_SHOW as usize, PCWSTR(s_show.as_ptr()));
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

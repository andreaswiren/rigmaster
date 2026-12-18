#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod backend;
mod state;
mod theme;
mod ui;

use gpui_kit::*;
use state::AppBackend;
use ui::app_shell::RigmasterShell;

#[cfg(windows)]
fn apply_exe_window_icon() {
    // Runs shortly after window creation so the embedded app.ico resource (ID 1)
    // is applied to both ICON_BIG (Alt-Tab) and ICON_SMALL (Taskbar / Titlebar).
    std::thread::spawn(|| {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, ICON_BIG, ICON_SMALL, IMAGE_ICON,
            IsWindowVisible, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW, WM_SETICON,
        };
        use windows::core::{BOOL, PCWSTR};

        std::thread::sleep(std::time::Duration::from_millis(250));
        unsafe {
            let Ok(hmod) = GetModuleHandleW(None) else { return };
            let hinst: windows::Win32::Foundation::HINSTANCE = hmod.into();
            let big = LoadImageW(Some(hinst), PCWSTR(1 as *const u16), IMAGE_ICON, 48, 48, LR_SHARED | LR_DEFAULTSIZE).ok();
            let small = LoadImageW(Some(hinst), PCWSTR(1 as *const u16), IMAGE_ICON, 16, 16, LR_SHARED).ok();
            if big.is_none() && small.is_none() {
                return;
            }

            struct Ctx {
                pid: u32,
                big: usize,
                small: usize,
            }
            unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: windows::Win32::Foundation::LPARAM) -> BOOL {
                let ctx = unsafe { &*(lparam.0 as *const Ctx) };
                let mut pid = 0u32;
                unsafe {
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                    if pid == ctx.pid && IsWindowVisible(hwnd).as_bool() {
                        if ctx.big != 0 {
                            SendMessageW(hwnd, WM_SETICON, Some(windows::Win32::Foundation::WPARAM(ICON_BIG as usize)), Some(windows::Win32::Foundation::LPARAM(ctx.big as isize)));
                        }
                        if ctx.small != 0 {
                            SendMessageW(hwnd, WM_SETICON, Some(windows::Win32::Foundation::WPARAM(ICON_SMALL as usize)), Some(windows::Win32::Foundation::LPARAM(ctx.small as isize)));
                        }
                    }
                }
                BOOL(1)
            }

            let ctx = Ctx {
                pid: GetCurrentProcessId(),
                big: big.map(|h| h.0 as usize).unwrap_or(0),
                small: small.map(|h| h.0 as usize).unwrap_or(0),
            };
            let _ = EnumWindows(Some(enum_cb), windows::Win32::Foundation::LPARAM(&ctx as *const Ctx as isize));
        }
    });
}

fn main() {
    let backend = AppBackend::start();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            let bounds = Bounds::centered(None, size(px(1480.0), px(900.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Rigmaster v2 — Modular Pitwall".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(px(1080.0), px(700.0))),
                ..Default::default()
            };

            let b = backend.clone();
            gpui_kit::open_window(options, cx, move |_, cx| {
                #[cfg(windows)]
                apply_exe_window_icon();
                cx.new(|cx| RigmasterShell::new(b.clone(), cx))
            })
            .detach_and_log_err(cx);
        });
}

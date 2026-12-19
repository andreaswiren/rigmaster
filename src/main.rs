#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod backend;
mod state;
mod theme;
mod ui;

use backend::tray;
use gpui_kit::*;
use state::AppBackend;
use std::sync::mpsc;
use ui::app_shell::RigmasterShell;

#[cfg(windows)]
fn register_window_icon_and_tray_hook(start_minimized: bool, start_bigscreen: bool, bs_topmost: bool) {
    // Applies embedded app.ico (ID 1) to ICON_BIG/ICON_SMALL, registers the main HWND
    // with the system tray controller, and hides immediately to tray if `--minimized` was passed.
    std::thread::spawn(move || {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowRect, GetWindowThreadProcessId, ICON_BIG, ICON_SMALL,
            IMAGE_ICON, IsWindowVisible, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW,
            WM_SETICON,
        };
        use windows::core::{BOOL, PCWSTR};

        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(80));
            unsafe {
                let Ok(hmod) = GetModuleHandleW(None) else { return };
                let hinst: windows::Win32::Foundation::HINSTANCE = hmod.into();
                let big = LoadImageW(Some(hinst), PCWSTR(1 as *const u16), IMAGE_ICON, 48, 48, LR_SHARED | LR_DEFAULTSIZE).ok();
                let small = LoadImageW(Some(hinst), PCWSTR(1 as *const u16), IMAGE_ICON, 16, 16, LR_SHARED).ok();

                struct Ctx {
                    pid: u32,
                    big: usize,
                    small: usize,
                    found_hwnd: isize,
                }
                unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: windows::Win32::Foundation::LPARAM) -> BOOL {
                    let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
                    let mut pid = 0u32;
                    unsafe {
                        GetWindowThreadProcessId(hwnd, Some(&mut pid));
                        if pid == ctx.pid && IsWindowVisible(hwnd).as_bool() {
                            let mut r = windows::Win32::Foundation::RECT::default();
                            if GetWindowRect(hwnd, &mut r).is_ok() && (r.right - r.left) > 500 {
                                ctx.found_hwnd = hwnd.0 as isize;
                                if ctx.big != 0 {
                                    SendMessageW(
                                        hwnd,
                                        WM_SETICON,
                                        Some(windows::Win32::Foundation::WPARAM(ICON_BIG as usize)),
                                        Some(windows::Win32::Foundation::LPARAM(ctx.big as isize)),
                                    );
                                }
                                if ctx.small != 0 {
                                    SendMessageW(
                                        hwnd,
                                        WM_SETICON,
                                        Some(windows::Win32::Foundation::WPARAM(ICON_SMALL as usize)),
                                        Some(windows::Win32::Foundation::LPARAM(ctx.small as isize)),
                                    );
                                }
                            }
                        }
                    }
                    BOOL(1)
                }

                let mut ctx = Ctx {
                    pid: GetCurrentProcessId(),
                    big: big.map(|h| h.0 as usize).unwrap_or(0),
                    small: small.map(|h| h.0 as usize).unwrap_or(0),
                    found_hwnd: 0,
                };
                let _ = EnumWindows(Some(enum_cb), windows::Win32::Foundation::LPARAM(&mut ctx as *mut Ctx as isize));
                if ctx.found_hwnd != 0 {
                    tray::register_main_hwnd(ctx.found_hwnd);
                    if start_bigscreen {
                        tray::set_bigscreen_window_mode(true, bs_topmost);
                    } else if start_minimized {
                        tray::hide_main_window();
                    }
                    break;
                }
            }
        }
    });
}

fn main() {
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let start_bigscreen = std::env::args().any(|a| a == "--bigscreen");
    let backend = AppBackend::start();
    let bs_topmost = backend.settings.read().bigscreen_always_on_top;
    let (tray_tx, tray_rx) = mpsc::channel();
    tray::spawn_tray_icon(tray_tx);

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);

            let bounds = Bounds::centered(None, size(px(1480.0), px(900.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Rigmaster v3 — Apex Glass Pitwall".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(px(1080.0), px(700.0))),
                show: true,
                ..Default::default()
            };

            let b = backend.clone();
            let rx_holder = std::rc::Rc::new(std::cell::RefCell::new(Some(tray_rx)));
            gpui_kit::open_window(options, cx, move |window, cx| {
                #[cfg(windows)]
                register_window_icon_and_tray_hook(start_minimized, start_bigscreen, bs_topmost);
                let rx = rx_holder.borrow_mut().take().unwrap_or_else(|| mpsc::channel().1);
                cx.new(|cx| RigmasterShell::new(b.clone(), rx, start_bigscreen, window, cx))
            })
            .detach_and_log_err(cx);
        });
}

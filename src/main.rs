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
fn register_window_icon_and_tray_hook(
    start_minimized: bool,
    start_bigscreen: bool,
    bs_topmost: bool,
    cover_sides: bool,
    stay_hidden_quiet: bool,
    quiet_reason: String,
    backend: AppBackend,
) {
    // Applies embedded app.ico (ID 1) to ICON_BIG/ICON_SMALL, registers the main HWND
    // (created with `show: false` so NO window ever flashes on launch!), and ONLY shows the window
    // if this is NOT a Windows startup launch, NO sim game is running, and Windows is NOT in DND/Game Mode.
    std::thread::spawn(move || {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, ICON_BIG,
            ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW, WM_SETICON,
        };
        use windows::core::{BOOL, PCWSTR};

        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(60));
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
                        if pid == ctx.pid {
                            let mut title_buf = [0u16; 128];
                            let tlen = GetWindowTextW(hwnd, &mut title_buf);
                            let title = if tlen > 0 {
                                String::from_utf16_lossy(&title_buf[..tlen as usize])
                            } else {
                                String::new()
                            };
                            let mut r = windows::Win32::Foundation::RECT::default();
                            let wide = GetWindowRect(hwnd, &mut r).is_ok() && (r.right - r.left) > 500;
                            if title.contains("Rigmaster") || wide {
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
                                return BOOL(0);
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
                    if start_minimized || stay_hidden_quiet {
                        tray::hide_main_window();
                        if stay_hidden_quiet && !start_minimized {
                            backend.set_toast(format!(
                                "Started silently in tray ({quiet_reason})"
                            ));
                        }
                    } else if start_bigscreen {
                        tray::set_bigscreen_window_mode_ex(true, bs_topmost, cover_sides);
                    } else {
                        tray::show_main_window();
                    }
                    break;
                }
            }
        }
    });
}

fn main() {
    let start_minimized = std::env::args().any(|a| a == "--minimized" || a == "--startup");
    let start_bigscreen = std::env::args().any(|a| a == "--bigscreen");
    let force_show = std::env::args().any(|a| a == "--force-show");

    // Pre-window quiet check: detect active sim game OR Windows DND / Focus Assist / Game Mode
    // BEFORE any window is ever shown so Rigmaster never disturbs an active session.
    let quiet = backend::game_watchdog::check_quiet_launch_state();
    let stay_hidden_quiet = !force_show && quiet.should_stay_hidden();
    let effective_bigscreen = start_bigscreen && !stay_hidden_quiet && !start_minimized;

    let backend = AppBackend::start();
    let (bs_topmost, cover_sides) = {
        let s = backend.settings.read();
        (s.bigscreen_always_on_top, s.bigscreen_display.cover_side_screens)
    };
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
                // Always spawn hidden first so zero window flashes before the pre-game/DND check completes!
                show: false,
                ..Default::default()
            };

            let b = backend.clone();
            let q_reason = quiet.summary();
            let rx_holder = std::rc::Rc::new(std::cell::RefCell::new(Some(tray_rx)));
            gpui_kit::open_window(options, cx, move |window, cx| {
                #[cfg(windows)]
                register_window_icon_and_tray_hook(
                    start_minimized,
                    effective_bigscreen,
                    bs_topmost,
                    cover_sides,
                    stay_hidden_quiet,
                    q_reason.clone(),
                    b.clone(),
                );
                let rx = rx_holder.borrow_mut().take().unwrap_or_else(|| mpsc::channel().1);
                cx.new(|cx| RigmasterShell::new(b.clone(), rx, effective_bigscreen, window, cx))
            })
            .detach_and_log_err(cx);
        });
}

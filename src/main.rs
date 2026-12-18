#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod backend;
mod state;
mod theme;
mod ui;

use gpui_kit::*;
use state::AppBackend;
use ui::app_shell::RigmasterShell;

fn main() {
    let backend = AppBackend::start();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            let bounds = Bounds::centered(None, size(px(1360.0), px(840.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Rigmaster v2 — Modular Pitwall".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(px(1040.0), px(680.0))),
                ..Default::default()
            };

            let b = backend.clone();
            gpui_kit::open_window(options, cx, move |_, cx| {
                cx.new(|cx| RigmasterShell::new(b.clone(), cx))
            })
            .detach_and_log_err(cx);
        });
}

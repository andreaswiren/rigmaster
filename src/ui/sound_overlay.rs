use crate::state::AppBackend;
use crate::theme::PitwallTheme as T;
use crate::ui::render_led_meters;
use gpui_kit::*;
use std::time::Duration;

/// Independent Always-on-Top Transparent 7.1 Sound Overlay window (native GPUI port of `sound_overlay.py`).
pub struct SoundOverlayView {
    backend: AppBackend,
}

impl SoundOverlayView {
    pub fn new(backend: AppBackend, cx: &mut Context<Self>) -> Self {
        // 30fps live meter refresh loop
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(33)).await;
            let ok = this.update(cx, |_, cx| cx.notify()).is_ok();
            if !ok {
                break;
            }
        })
        .detach();
        Self { backend }
    }

    pub fn open_window(backend: AppBackend, cx: &mut App) -> Task<Result<AnyWindowHandle>> {
        let compact = backend.settings.read().overlay.compact_mode;
        let bounds = Bounds::centered(
            None,
            if compact {
                size(px(260.0), px(120.0))
            } else {
                size(px(360.0), px(228.0))
            },
            cx,
        );
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            window_background: WindowBackgroundAppearance::Transparent,
            is_movable: true,
            is_resizable: true,
            ..Default::default()
        };

        let task = gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(|cx| SoundOverlayView::new(backend.clone(), cx))
        });

        cx.spawn(async move |_| {
            let (handle, _) = task.await?;
            Ok(handle)
        })
    }
}

impl Render for SoundOverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let meter = self.backend.snapshot.read().audio_meter.clone();
        let overlay = self.backend.settings.read().overlay.clone();
        let alpha_byte = ((overlay.opacity.clamp(0.35, 1.0) * 255.0) as u32) & 0xFF;
        let bg = rgba((0x11100Fu32 << 8) | alpha_byte);

        let devices = meter.devices.clone();
        let cur_idx = devices
            .iter()
            .position(|d| d.name == meter.device_name)
            .unwrap_or(0);

        let short_name = meter
            .device_name
            .split(" (")
            .next()
            .unwrap_or(&meter.device_name)
            .to_string();

        if overlay.compact_mode {
            // Borderless compact mode: drag anywhere, double-click anywhere to expand back
            return div()
                .id("sound-overlay-compact")
                .size_full()
                .bg(bg)
                .border_1()
                .border_color(rgba(0xFFF8EB22))
                .rounded(px(9.0))
                .p(px(8.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .window_control_area(WindowControlArea::Drag)
                .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
                    if ev.click_count() >= 2 {
                        {
                            let mut s = this.backend.settings.write();
                            s.overlay.compact_mode = false;
                            s.save();
                        }
                        window.resize(size(px(360.0), px(228.0)));
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(T::text())
                        .flex()
                        .justify_center()
                        .child(format!("{short_name} · dbl-click to expand")),
                )
                .child(render_led_meters(
                    &meter.channel_labels,
                    &meter.peaks,
                    &meter.peak_holds,
                    16,
                    68.0,
                    true,
                    overlay.db_mode,
                    true,
                ))
                .into_any_element();
        }

        // Full transparent overlay mode
        div()
            .id("sound-overlay-full")
            .size_full()
            .bg(bg)
            .border_1()
            .border_color(rgba(0xFFF8EB28))
            .rounded(px(10.0))
            .flex()
            .flex_col()
            .overflow_hidden()
            // Draggable micro-header
            .child(
                div()
                    .h(px(30.0))
                    .px(px(8.0))
                    .bg(rgba(0x1C1B19CC))
                    .border_b_1()
                    .border_color(rgba(0xFFF8EB18))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .window_control_area(WindowControlArea::Drag)
                            .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(T::ok()))
                            .child(
                                div()
                                    .id("hud-cycle-dev")
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(rgba(0xFFFFFF12))
                                    .hover(|s| s.bg(rgba(0xFFFFFF22)))
                                    .text_size(px(11.0))
                                    .text_color(T::text())
                                    .cursor_pointer()
                                    .child(format!("{short_name} ▾"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !devices.is_empty() {
                                            let next = &devices[(cur_idx + 1) % devices.len()];
                                            this.backend.request_audio_device(Some(next.name.clone()));
                                            cx.notify();
                                        }
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("hud-db-btn")
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(rgba(0xFFFFFF16))
                                    .hover(|s| s.bg(rgba(0xFFFFFF26)))
                                    .text_size(px(10.0))
                                    .text_color(T::text())
                                    .cursor_pointer()
                                    .child(if overlay.db_mode { "dB" } else { "%" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.overlay.db_mode = !s.overlay.db_mode;
                                        s.save();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("hud-compact-btn")
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(rgba(0xFFFFFF16))
                                    .hover(|s| s.bg(rgba(0xFFFFFF26)))
                                    .text_size(px(10.5))
                                    .text_color(T::text())
                                    .cursor_pointer()
                                    .child("⇲")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        {
                                            let mut s = this.backend.settings.write();
                                            s.overlay.compact_mode = true;
                                            s.save();
                                        }
                                        window.resize(size(px(260.0), px(120.0)));
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("hud-close-btn")
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .hover(|s| s.bg(rgba(0xEF444444)))
                                    .text_size(px(10.5))
                                    .text_color(T::text_sec())
                                    .cursor_pointer()
                                    .child("✕")
                                    .on_click(move |_, window, _| {
                                        window.remove_window();
                                    }),
                            ),
                    ),
            )
            // Live 24-segment LED meter body
            .child(
                div().flex_1().px(px(10.0)).py(px(8.0)).child(render_led_meters(
                    &meter.channel_labels,
                    &meter.peaks,
                    &meter.peak_holds,
                    18,
                    118.0,
                    false,
                    overlay.db_mode,
                    true,
                )),
            )
            // Opacity & info footer
            .child(
                div()
                    .h(px(28.0))
                    .px(px(10.0))
                    .bg(rgba(0x161513CC))
                    .border_t_1()
                    .border_color(rgba(0xFFF8EB14))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(10.5))
                    .text_color(T::text_sec())
                    .child(format!("{} ch · WASAPI Peak", meter.peaks.len()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(format!("Opacity {}%", (overlay.opacity * 100.0).round() as i32))
                            .child(
                                div()
                                    .id("hud-op-down")
                                    .px(px(5.0))
                                    .rounded(px(3.0))
                                    .bg(rgba(0xFFFFFF16))
                                    .cursor_pointer()
                                    .child("−")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.overlay.opacity = (s.overlay.opacity - 0.1).max(0.35);
                                        s.save();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("hud-op-up")
                                    .px(px(5.0))
                                    .rounded(px(3.0))
                                    .bg(rgba(0xFFFFFF16))
                                    .cursor_pointer()
                                    .child("+")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut s = this.backend.settings.write();
                                        s.overlay.opacity = (s.overlay.opacity + 0.1).min(1.0);
                                        s.save();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}

use crate::backend::nvidia_surround::DisplayInfo;
use crate::theme::PitwallTheme as T;
use crate::ui::osd_popup::enumerate_screen_choices;
use gpui_kit::*;

const BADGE_W: f32 = 280.0;
const BADGE_H: f32 = 176.0;

/// Transparent, always-on-top, click-through physical Monitor Identification Badge
/// rendered directly on each connected monitor (`1`, `2`, `3`...) when "Show Monitor IDs" is ON.
pub struct MonitorIdBadgeView {
    pub monitor_number: usize,
    pub model_name: String,
    pub spec_line: String,
    pub pos_line: String,
    pub is_primary: bool,
}

impl MonitorIdBadgeView {
    pub fn open_all_badges(
        live_displays: &[DisplayInfo],
        cx: &mut App,
    ) -> Vec<Task<Result<AnyWindowHandle>>> {
        let choices = enumerate_screen_choices(live_displays, cx);
        let mut live_sorted = live_displays.to_vec();
        live_sorted.sort_by_key(|d| (d.x, d.y));

        let mut tasks = Vec::with_capacity(choices.len());
        for (idx, choice) in choices.into_iter().enumerate() {
            let b = choice.bounds;
            let ox: f32 = b.origin.x.into();
            let oy: f32 = b.origin.y.into();
            let dw: f32 = b.size.width.into();
            let dh: f32 = b.size.height.into();
            let x = ox + (dw - BADGE_W) * 0.5;
            let y = oy + (dh - BADGE_H) * 0.5;

            let matched = if choice.is_primary {
                live_sorted.iter().find(|d| d.is_primary)
            } else {
                None
            }
            .or_else(|| live_sorted.get(idx));

            let monitor_number = idx + 1;
            let model_name = matched
                .map(|m| m.friendly_name.clone())
                .unwrap_or_else(|| choice.label.clone());
            let spec_line = matched
                .map(|m| format!("{}×{} · {} Hz · {}°", m.width, m.height, m.refresh_hz, m.orientation_deg))
                .unwrap_or_else(|| choice.sub_label.clone());
            let pos_line = matched
                .map(|m| format!("Pos ({}, {}) · {}", m.x, m.y, m.connector))
                .unwrap_or_else(|| format!("Display {}", monitor_number));
            let is_primary = choice.is_primary;

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(x), px(y)),
                    size(px(BADGE_W), px(BADGE_H)),
                ))),
                display_id: Some(choice.display_id),
                titlebar: None,
                kind: WindowKind::PopUp,
                window_background: WindowBackgroundAppearance::Transparent,
                focus: false,
                show: true,
                is_movable: false,
                is_resizable: false,
                ..Default::default()
            };

            let win = cx.open_window(options, move |window, cx| {
                window.set_background_appearance(WindowBackgroundAppearance::Transparent);
                #[cfg(windows)]
                apply_badge_win32_clickthrough();
                cx.new(|_| MonitorIdBadgeView {
                    monitor_number,
                    model_name: model_name.clone(),
                    spec_line: spec_line.clone(),
                    pos_line: pos_line.clone(),
                    is_primary,
                })
            });

            tasks.push(cx.spawn(async move |_| {
                let handle = win.await?;
                Ok(handle.into())
            }));
        }
        tasks
    }
}

#[cfg(windows)]
fn apply_badge_win32_clickthrough() {
    std::thread::spawn(|| {
        use std::time::Duration;
        use windows::Win32::Foundation::{HWND, LPARAM, RECT};
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
            HWND_TOPMOST, IsWindowVisible, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        };
        use windows::core::BOOL;

        let main_hwnd = crate::backend::tray::main_hwnd();
        let my_pid = unsafe { GetCurrentProcessId() };

        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(25));
            struct Ctx {
                pid: u32,
                main_hwnd: isize,
            }
            unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
                let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
                let mut pid = 0u32;
                unsafe {
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                    if pid == ctx.pid
                        && (hwnd.0 as isize) != ctx.main_hwnd
                        && IsWindowVisible(hwnd).as_bool()
                    {
                        let mut r = RECT::default();
                        if GetWindowRect(hwnd, &mut r).is_ok() {
                            let w = r.right - r.left;
                            let h = r.bottom - r.top;
                            if (220..=580).contains(&w) && (130..=360).contains(&h) {
                                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                                let want = ex
                                    | (WS_EX_NOACTIVATE.0 as isize)
                                    | (WS_EX_TRANSPARENT.0 as isize)
                                    | (WS_EX_TOOLWINDOW.0 as isize)
                                    | (WS_EX_TOPMOST.0 as isize);
                                if want != ex {
                                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want);
                                }
                                let _ = SetWindowPos(
                                    hwnd,
                                    Some(HWND_TOPMOST),
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                                );
                            }
                        }
                    }
                }
                BOOL(1)
            }
            let mut ctx = Ctx {
                pid: my_pid,
                main_hwnd,
            };
            unsafe {
                let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
            }
        }
    });
}

impl Render for MonitorIdBadgeView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let accent = if self.is_primary { T::ok() } else { T::accent() };
        div()
            .size_full()
            .p(px(6.0))
            .child(
                div()
                    .size_full()
                    .rounded(px(18.0))
                    .bg(rgba(0x090D16E6))
                    .border_2()
                    .border_color(accent)
                    .px(px(16.0))
                    .py(px(12.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_size(px(64.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(accent)
                                    .line_height(px(66.0))
                                    .child(format!("{}", self.monitor_number)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(999.0))
                                            .bg(if self.is_primary { T::ok_bg() } else { T::accent_bg() })
                                            .font_family("Consolas")
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(accent)
                                            .child(if self.is_primary {
                                                "★ PRIMARY"
                                            } else {
                                                "SECONDARY"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xF8FAFC))
                                            .child(self.model_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .font_family("Consolas")
                                            .text_size(px(10.5))
                                            .text_color(rgba(0xE2E8F0DD))
                                            .child(self.spec_line.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(10.0))
                            .text_color(rgba(0x94A3B8EE))
                            .child(self.pos_line.clone()),
                    ),
            )
    }
}

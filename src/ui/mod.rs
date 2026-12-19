pub mod app_shell;
pub mod audio_view;
pub mod big_screen;
pub mod compliance_view;
pub mod dashboard;
pub mod displays_view;
pub mod hardware_assets;
pub mod hardware_view;
pub mod installer_view;
pub mod osd_popup;
pub mod settings_view;
pub mod sound_overlay;
pub mod timeline_view;

use crate::backend::audio_meter::{amp_to_db, amp_to_frac};
use crate::theme::PitwallTheme as T;
use gpui_kit::*;

pub fn sim_badge(sim: &str) -> Div {
    let label = sim.to_string();
    div()
        .px(px(6.0))
        .py(px(1.5))
        .rounded(px(4.0))
        .bg(T::sim_bg(sim))
        .border_1()
        .border_color(T::sim_border(sim))
        .text_color(rgb(T::sim_color(sim)))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

pub fn status_pill(ok: bool, ok_label: &str, warn_label: &str) -> Div {
    let (bg, fg, txt) = if ok {
        (T::ok_bg(), T::ok(), format!("● {ok_label}"))
    } else {
        (T::warn_bg(), T::warn(), format!("▲ {warn_label}"))
    };
    div()
        .px(px(8.0))
        .py(px(2.5))
        .rounded(px(999.0))
        .bg(bg)
        .text_color(fg)
        .text_size(px(10.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(txt)
}

pub fn pill_btn(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool) -> Stateful<Div> {
    let br = T::btn_radius().min(999.0);
    let base = div()
        .id(id)
        .px(px(11.0))
        .py(px(4.5))
        .rounded(px(br))
        .text_size(px(11.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center();

    if primary {
        // Use dark ink on bright lime/gold/cyan accents for crisp readability
        let pal = crate::theme::current_palette();
        let r = ((pal.accent_cta >> 16) & 0xFF) as f32;
        let g = ((pal.accent_cta >> 8) & 0xFF) as f32;
        let b = (pal.accent_cta & 0xFF) as f32;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        let fg = if luma > 155.0 { rgb(0x06090F) } else { rgb(0xFFFFFF) };

        base.bg(T::accent_cta())
            .text_color(fg)
            .font_weight(FontWeight::BOLD)
            .hover(|s| s.bg(T::accent()))
            .child(label.into())
    } else {
        base.bg(T::elevated())
            .border_1()
            .border_color(T::border_strong())
            .text_color(T::text())
            .font_weight(FontWeight::MEDIUM)
            .hover(|s| s.bg(T::hover()).border_color(T::accent_border()))
            .child(label.into())
    }
}

/// Apex Glass Modular Surface with luminous specular top rim & generous spatial breathing room.
pub fn modular_card(
    title: impl Into<SharedString>,
    edit_mode: bool,
    header_right: impl IntoElement,
    body: impl IntoElement,
) -> Div {
    let rad = T::radius();
    div()
        .h_full()
        .flex()
        .flex_col()
        .bg(T::surface())
        .border_1()
        .border_color(if edit_mode { T::accent() } else { T::border() })
        .border_t_1()
        .rounded(px(rad))
        .overflow_hidden()
        // Subtle Apex Glass specular top-rim highlight
        .child(div().w_full().h(px(1.0)).bg(T::specular_top()))
        .child(
            div()
                .h(px(34.0))
                .px(px(12.0))
                .bg(T::elevated())
                .border_b_1()
                .border_color(T::border())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(if edit_mode { T::accent() } else { T::muted() })
                                .child("⋮⋮"),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(T::text())
                                .child(title.into()),
                        ),
                )
                .child(header_right),
        )
        .child(div().p(px(10.0)).flex_1().child(body))
}

/// Renders crisp vertical LED peak-meter columns (used in both Sound Overlay & Cockpit mini-widget).
pub fn render_led_meters(
    labels: &[String],
    peaks: &[f32],
    holds: &[f32],
    n_segments: usize,
    bar_height: f32,
    compact: bool,
    db_mode: bool,
    show_labels: bool,
) -> Div {
    let n = peaks.len().max(1);
    let seg_gap = 1.5f32;
    let seg_h = ((bar_height - seg_gap * (n_segments as f32 - 1.0)) / n_segments as f32).max(2.0);

    let mut row = div().flex().flex_row().items_end().gap(px(5.0)).w_full();

    for i in 0..n {
        let amp = peaks.get(i).copied().unwrap_or(0.0);
        let frac = amp_to_frac(amp);
        let hold_frac = holds.get(i).copied().unwrap_or(0.0);
        let lit = (frac * n_segments as f32).round() as usize;
        let hold_idx = ((hold_frac * (n_segments - 1) as f32).round() as usize).min(n_segments - 1);
        let lbl = labels.get(i).cloned().unwrap_or_else(|| format!("Ch{}", i + 1));

        let mut col = div().flex_1().flex().flex_col().items_center().gap(px(2.0));

        if !compact {
            let readout = if db_mode {
                let db = amp_to_db(amp);
                if db.is_finite() { format!("{db:.0}") } else { "-∞".into() }
            } else {
                format!("{}", (amp * 100.0).round() as i32)
            };
            col = col.child(
                div()
                    .text_size(px(9.5))
                    .text_color(T::text_sec())
                    .child(readout),
            );
        }

        let mut stack = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(seg_gap))
            .bg(T::well())
            .p(px(2.0))
            .rounded(px(3.0));

        for s in (0..n_segments).rev() {
            let sf = s as f32 / (n_segments.saturating_sub(1).max(1)) as f32;
            let is_hold = s == hold_idx && hold_frac > 0.02;
            let on = s < lit;
            let color = if is_hold {
                rgb(0xFFFFFF)
            } else if sf >= 0.85 {
                if on { rgb(T::LED_RED) } else { rgb(T::LED_RED_DIM) }
            } else if sf >= 0.65 {
                if on { rgb(T::LED_AMBER) } else { rgb(T::LED_AMBER_DIM) }
            } else if on {
                rgb(T::LED_GREEN)
            } else {
                rgb(T::LED_GREEN_DIM)
            };
            stack = stack.child(div().w_full().h(px(seg_h)).rounded(px(1.0)).bg(color));
        }

        col = col.child(stack);
        if show_labels {
            col = col.child(
                div()
                    .text_size(px(9.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(T::text())
                    .child(lbl),
            );
        }
        row = row.child(col);
    }

    row
}

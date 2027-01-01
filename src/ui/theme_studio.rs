//! Deep Theme & Layout Studio — renders either as a docked live right-hand drawer
//! inside the Cockpit Overview (Mockup #14 Weissach Studio) or expanded inside Settings.

use crate::state::CockpitGridConfig;
use crate::theme::{
    self, AVAILABLE_MONO_FONTS, AVAILABLE_UI_FONTS, OverviewLayoutPreset, PitwallTheme as T,
    ThemePreset,
};
use crate::ui::app_shell::RigmasterShell;
use crate::ui::pill_btn;
use gpui_kit::*;

const COLOR_SWATCHES_ACCENT: &[(&str, u32)] = &[
    ("Cyan", 0x38BDF8),
    ("Papaya", 0xFF8000),
    ("Corsa Red", 0xDC2626),
    ("Weissach", 0xE11D48),
    ("Petronas", 0x00D2BE),
    ("Lime", 0xA3E635),
    ("Yellow", 0xFACC15),
    ("Purple", 0xA855F7),
    ("Emerald", 0x22E58B),
    ("White", 0xF8FAFC),
];

const COLOR_SWATCHES_CANVAS: &[(&str, u32)] = &[
    ("OLED #000", 0x000000),
    ("Carbon", 0x090B0E),
    ("Navy", 0x0A1022),
    ("Nero", 0x0B0A0C),
    ("Slate", 0x111317),
    ("Graphite", 0x0D1014),
    ("Midnight", 0x0A0E17),
    ("Light", 0xEEF3F8),
];

const COLOR_SWATCHES_SURFACE: &[(&str, u32)] = &[
    ("OLED Card", 0x0B0D11),
    ("Carbon Card", 0x10141B),
    ("Slate Card", 0x15181E),
    ("Navy Card", 0x111933),
    ("Nero Card", 0x131115),
    ("White", 0xFFFFFF),
];

const COLOR_SWATCHES_TEXT: &[(&str, u32)] = &[
    ("Pure White", 0xFFFFFF),
    ("Crisp Ice", 0xF3F6FA),
    ("Warm Ivory", 0xFAF7F2),
    ("Phosphor", 0xE8F1EC),
    ("Ink Dark", 0x0F172A),
];

pub fn render_docked_theme_studio(
    shell: &RigmasterShell,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let settings = shell.backend.settings.read().clone();
    let brand = settings.brand.clone();
    let pal = brand.resolved_palette();
    let grid = settings.cockpit_grid.clone();

    let mut panel = div()
        .w(px(312.0))
        .flex_shrink_0()
        .h_full()
        .bg(T::surface())
        .border_1()
        .border_color(T::border_strong())
        .rounded(px(T::radius()))
        .overflow_hidden()
        .flex()
        .flex_col();

    // Header
    panel = panel.child(
        div()
            .h(px(36.0))
            .px(px(10.0))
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
                    .child(div().text_size(px(12.0)).text_color(T::accent()).child("🎨"))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(T::text())
                            .child("THEME & LAYOUT STUDIO"),
                    ),
            )
            .child(
                div()
                    .id("studio-dock-close")
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .hover(|s| s.bg(T::hover()))
                    .cursor_pointer()
                    .text_size(px(11.0))
                    .text_color(T::text_sec())
                    .child("✕")
                    .on_click(cx.listener(|this, _, _, cx| {
                        {
                            let mut s = this.backend.settings.write();
                            s.cockpit_grid.studio_docked = false;
                            s.save();
                        }
                        cx.notify();
                    })),
            ),
    );

    // Scrollable studio body
    let mut body = div()
        .id("studio-dock-scroll")
        .flex_1()
        .overflow_y_scroll()
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(10.0));

    // 1. Approved Layout + Theme Presets (#6, #8, #11, #13, #14, #15)
    let mut layout_grid = div().flex().flex_wrap().gap(px(4.0));
    for &lp in OverviewLayoutPreset::all() {
        let active = brand.layout_preset == lp;
        layout_grid = layout_grid.child(
            div()
                .id(SharedString::from(format!("studio-lp-{lp:?}")))
                .px(px(7.0))
                .py(px(4.0))
                .rounded(px(T::badge_radius().max(3.0)))
                .bg(if active { T::accent_bg() } else { T::elevated() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .hover(|s| s.bg(T::hover()))
                .cursor_pointer()
                .text_size(px(10.0))
                .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                .text_color(if active { T::accent() } else { T::text() })
                .child(lp.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let theme_p = lp.matching_theme();
                    {
                        let mut s = this.backend.settings.write();
                        s.brand.layout_preset = lp;
                        s.brand.preset = theme_p;
                        s.brand.clear_overrides();
                        let keep_docked = s.cockpit_grid.studio_docked;
                        s.cockpit_grid = CockpitGridConfig::for_preset(lp);
                        if keep_docked {
                            s.cockpit_grid.studio_docked = true;
                        }
                        theme::apply_brand_theme(&s.brand);
                        s.save_with_note(&format!("Applied layout + theme: {}", lp.label()));
                    }
                    this.backend
                        .set_toast(format!("Applied {} layout & theme ✓", lp.label()));
                    cx.notify();
                })),
        );
    }

    body = body.child(studio_section("APPROVED MOCKUP PRESETS (LAYOUT + THEME)", layout_grid));

    // 2. All 20 Theme Presets (compact selectable pills with dual color dot)
    let mut theme_pills = div().flex().flex_wrap().gap(px(4.0));
    for &preset in ThemePreset::all() {
        let active = brand.preset == preset;
        let pp = preset.palette();
        theme_pills = theme_pills.child(
            div()
                .id(SharedString::from(format!("studio-th-{preset:?}")))
                .px(px(6.0))
                .py(px(3.5))
                .rounded(px(4.0))
                .bg(if active { T::accent_bg() } else { T::well() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .hover(|s| s.bg(T::hover()))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(div().w(px(7.0)).h(px(7.0)).rounded(px(2.0)).bg(rgb(pp.accent)))
                .child(
                    div()
                        .w(px(5.0))
                        .h(px(7.0))
                        .rounded(px(1.5))
                        .bg(rgb(pp.accent_secondary)),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                        .text_color(if active { T::accent() } else { T::text_sec() })
                        .child(preset.label()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.brand.preset = preset;
                        s.brand.clear_overrides();
                        theme::apply_brand_theme(&s.brand);
                        s.save();
                    }
                    this.backend
                        .set_toast(format!("Applied theme: {}", preset.label()));
                    cx.notify();
                })),
        );
    }
    body = body.child(studio_section("ALL 20 THEMES (10 NEW + 10 CLASSIC)", theme_pills));

    // 3. Independent Border Radius (Cards, Buttons, Badges)
    body = body.child(studio_section(
        "BORDER RADIUS (CARDS / BUTTONS / BADGES)",
        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(radius_row(
                "Card",
                pal.radius,
                &[0.0, 2.0, 4.0, 6.0, 10.0, 14.0, 20.0],
                "card",
                cx,
            ))
            .child(radius_row(
                "Btn",
                pal.btn_radius,
                &[0.0, 2.0, 4.0, 8.0, 12.0, 999.0],
                "btn",
                cx,
            ))
            .child(radius_row(
                "Badge",
                pal.badge_radius,
                &[0.0, 2.0, 4.0, 6.0, 12.0],
                "badge",
                cx,
            )),
    ));

    // 4. Directional Element Accents (Top / Left / Right / Bottom: 0..=4px)
    body = body.child(studio_section(
        "DIRECTIONAL ELEMENT ACCENTS (TOP · LEFT · RIGHT · BOTTOM)",
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(edge_row("Top", pal.accent_top_px, "top", cx))
            .child(edge_row("Left", pal.accent_left_px, "left", cx))
            .child(edge_row("Right", pal.accent_right_px, "right", cx))
            .child(edge_row("Bottom", pal.accent_bottom_px, "bottom", cx)),
    ));

    // 5. Typography / Font Family Pickers (UI Font + Mono Font)
    let mut ui_font_row = div().flex().flex_wrap().gap(px(4.0));
    for &font in AVAILABLE_UI_FONTS {
        let active = pal.ui_font.eq_ignore_ascii_case(font);
        ui_font_row = ui_font_row.child(
            div()
                .id(SharedString::from(format!("studio-uifont-{font}")))
                .px(px(6.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .bg(if active { T::accent_bg() } else { T::well() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .cursor_pointer()
                .font_family(font)
                .text_size(px(10.0))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .child(font)
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.brand.custom_ui_font = Some(font.to_string());
                        theme::apply_brand_theme(&s.brand);
                        s.save();
                    }
                    cx.notify();
                })),
        );
    }
    let mut mono_font_row = div().flex().flex_wrap().gap(px(4.0));
    for &font in AVAILABLE_MONO_FONTS {
        let active = pal.mono_font.eq_ignore_ascii_case(font);
        mono_font_row = mono_font_row.child(
            div()
                .id(SharedString::from(format!("studio-monofont-{font}")))
                .px(px(6.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .bg(if active { T::accent_bg() } else { T::well() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .cursor_pointer()
                .font_family(font)
                .text_size(px(10.0))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .child(font)
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.brand.custom_mono_font = Some(font.to_string());
                        theme::apply_brand_theme(&s.brand);
                        s.save();
                    }
                    cx.notify();
                })),
        );
    }
    body = body.child(studio_section(
        "TYPOGRAPHY (UI FONT & MONO TELEMETRY)",
        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(div().text_size(px(9.5)).text_color(T::muted()).child("UI Font"))
            .child(ui_font_row)
            .child(div().text_size(px(9.5)).text_color(T::muted()).child("Telemetry Mono Font"))
            .child(mono_font_row),
    ));

    // 6. Full Color Token Swatch Editor
    body = body.child(studio_section(
        "COLOR TOKENS (ALL SURFACES & ACCENTS)",
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(swatch_row("Primary Accent", pal.accent, COLOR_SWATCHES_ACCENT, "accent", cx))
            .child(swatch_row("Secondary Edge", pal.accent_secondary, COLOR_SWATCHES_ACCENT, "accent2", cx))
            .child(swatch_row("CTA Button", pal.accent_cta, COLOR_SWATCHES_ACCENT, "cta", cx))
            .child(swatch_row("Canvas BG", pal.canvas, COLOR_SWATCHES_CANVAS, "canvas", cx))
            .child(swatch_row("Card Surface", pal.surface, COLOR_SWATCHES_SURFACE, "surface", cx))
            .child(swatch_row("Text Ink", pal.text, COLOR_SWATCHES_TEXT, "text", cx))
            .child(swatch_row("OK / Ready", pal.ok, COLOR_SWATCHES_ACCENT, "ok", cx))
            .child(swatch_row("Warn / Drift", pal.warn, COLOR_SWATCHES_ACCENT, "warn", cx)),
    ));

    // 7. Visible Cards & Grid Reset
    let mut vis_row = div().flex().flex_wrap().gap(px(4.0));
    for c in &grid.cards {
        let cid = c.id.clone();
        let active = c.visible;
        vis_row = vis_row.child(
            div()
                .id(SharedString::from(format!("studio-vis-{cid}")))
                .px(px(6.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .bg(if active { T::ok_bg() } else { T::well() })
                .border_1()
                .border_color(if active { T::ok() } else { T::border() })
                .cursor_pointer()
                .text_size(px(9.5))
                .text_color(if active { T::ok() } else { T::muted() })
                .child(format!("{} {}×{}", card_short_name(&cid), c.col_span, c.row_span))
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        s.cockpit_grid.toggle_visible(&cid);
                        s.save();
                    }
                    cx.notify();
                })),
        );
    }
    body = body.child(studio_section(
        "OVERVIEW CARDS (CLICK TO SHOW/HIDE)",
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(vis_row)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        pill_btn(
                            "studio-toggle-edit",
                            if shell.edit_layout { "✓ Lock Grid" } else { "⊞ Edit Grid" },
                            shell.edit_layout,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.edit_layout = !this.edit_layout;
                            cx.notify();
                        })),
                    )
                    .child(
                        pill_btn("studio-reset-overrides", "↺ Reset Theme", false).on_click(
                            cx.listener(|this, _, _, cx| {
                                {
                                    let mut s = this.backend.settings.write();
                                    s.brand.clear_overrides();
                                    theme::apply_brand_theme(&s.brand);
                                    s.save();
                                }
                                this.backend.set_toast("Reset custom theme overrides to preset defaults");
                                cx.notify();
                            }),
                        ),
                    ),
            ),
    ));

    panel.child(body)
}

pub fn card_short_name(id: &str) -> &'static str {
    match id {
        "sims" => "Sims",
        "hardware" => "Hardware",
        "audio" => "Audio",
        "apps" => "Apps",
        "telemetry" => "Waveform",
        "surround" => "Monitor",
        "health" => "Health",
        "batteries" => "Batteries",
        "timeline" => "Timeline",
        _ => "Widget",
    }
}

fn studio_section(title: &str, body: impl IntoElement) -> Div {
    div()
        .p(px(8.0))
        .rounded(px(T::radius().min(8.0)))
        .bg(T::elevated())
        .border_1()
        .border_color(T::border())
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .font_family(T::mono_font())
                .text_size(px(9.5))
                .font_weight(FontWeight::BOLD)
                .text_color(T::muted())
                .child(title.to_string()),
        )
        .child(body)
}

fn radius_row(
    label: &str,
    current: f32,
    options: &[f32],
    kind: &'static str,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            div()
                .w(px(36.0))
                .text_size(px(10.0))
                .text_color(T::text_sec())
                .child(label.to_string()),
        );
    for &val in options {
        let active = (current - val).abs() < 0.6 || (val > 100.0 && current > 100.0);
        let txt = if val > 100.0 {
            "Pill".to_string()
        } else {
            format!("{val:.0}")
        };
        row = row.child(
            div()
                .id(SharedString::from(format!("studio-rad-{kind}-{val:.0}")))
                .px(px(5.5))
                .py(px(2.0))
                .rounded(px(3.0))
                .bg(if active { T::accent_bg() } else { T::well() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .cursor_pointer()
                .font_family(T::mono_font())
                .text_size(px(9.5))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .child(txt)
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        match kind {
                            "card" => s.brand.custom_radius = Some(val),
                            "btn" => s.brand.custom_btn_radius = Some(val),
                            _ => s.brand.custom_badge_radius = Some(val),
                        }
                        theme::apply_brand_theme(&s.brand);
                        s.save();
                    }
                    cx.notify();
                })),
        );
    }
    row
}

fn edge_row(
    label: &str,
    current_px: u8,
    side: &'static str,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            div()
                .w(px(44.0))
                .text_size(px(10.0))
                .text_color(T::text_sec())
                .child(label.to_string()),
        );
    for v in 0u8..=4u8 {
        let active = current_px == v;
        let lbl = if v == 0 { "OFF".into() } else { format!("{v}px") };
        row = row.child(
            div()
                .id(SharedString::from(format!("studio-edge-{side}-{v}")))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(3.0))
                .bg(if active { T::accent_bg() } else { T::well() })
                .border_1()
                .border_color(if active { T::accent() } else { T::border() })
                .cursor_pointer()
                .font_family(T::mono_font())
                .text_size(px(9.5))
                .text_color(if active { T::accent() } else { T::text_sec() })
                .child(lbl)
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        match side {
                            "top" => s.brand.custom_accent_top_px = Some(v),
                            "left" => s.brand.custom_accent_left_px = Some(v),
                            "right" => s.brand.custom_accent_right_px = Some(v),
                            _ => s.brand.custom_accent_bottom_px = Some(v),
                        }
                        theme::apply_brand_theme(&s.brand);
                        s.save();
                    }
                    cx.notify();
                })),
        );
    }
    row
}

fn swatch_row(
    label: &str,
    current: u32,
    swatches: &[(&str, u32)],
    slot: &'static str,
    cx: &mut Context<RigmasterShell>,
) -> Div {
    let mut dots = div().flex().flex_wrap().items_center().gap(px(4.0));
    for &(_name, hex) in swatches {
        let active = current == hex;
        dots = dots.child(
            div()
                .id(SharedString::from(format!("studio-sw-{slot}-{hex:06X}")))
                .w(px(17.0))
                .h(px(17.0))
                .rounded(px(4.0))
                .bg(rgb(hex))
                .border_2()
                .border_color(if active { rgb(0xFFFFFF) } else { T::border_strong() })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    {
                        let mut s = this.backend.settings.write();
                        match slot {
                            "accent" => s.brand.custom_accent_hex = Some(hex),
                            "accent2" => s.brand.custom_accent2_hex = Some(hex),
                            "cta" => s.brand.custom_cta_hex = Some(hex),
                            "canvas" => s.brand.custom_canvas_hex = Some(hex),
                            "surface" => s.brand.custom_surface_hex = Some(hex),
                            "text" => s.brand.custom_text_hex = Some(hex),
                            "ok" => s.brand.custom_ok_hex = Some(hex),
                            "warn" => s.brand.custom_warn_hex = Some(hex),
                            _ => {}
                        }
                        theme::apply_brand_theme(&s.brand);
                        s.save();
                    }
                    cx.notify();
                })),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(9.5)).text_color(T::text_sec()).child(label.to_string()))
                .child(
                    div()
                        .font_family(T::mono_font())
                        .text_size(px(9.0))
                        .text_color(T::muted())
                        .child(format!("#{current:06X}")),
                ),
        )
        .child(dots)
}

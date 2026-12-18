use gpui_kit::{Rgba, rgb, rgba};

/// Concept C — "Modular Pitwall" (Arke Layout-Editor Aesthetic)
/// Warm Win11 Mica gunmetal surfaces, crisp 1px hairlines, Motorsport Amber + Copper accents.
#[derive(Clone, Copy)]
pub struct PitwallTheme;

impl PitwallTheme {
    // Surfaces
    pub const BG: u32 = 0x11100F;
    pub const RAIL: u32 = 0x161513;
    pub const CANVAS: u32 = 0x131210;
    pub const SURFACE: u32 = 0x1C1B19;
    pub const ELEVATED: u32 = 0x24221F;
    pub const HOVER: u32 = 0x2A2724;
    pub const ACTIVE: u32 = 0x322F2A;
    pub const WELL: u32 = 0x100F0D;

    // Borders
    pub const BORDER: u32 = 0x2E2B27;
    pub const BORDER_STRONG: u32 = 0x46413B;

    // Typography
    pub const TEXT: u32 = 0xF5F3EF;
    pub const TEXT_SEC: u32 = 0xABA49C;
    pub const MUTED: u32 = 0x756E67;

    // Accents & Status
    pub const ACCENT: u32 = 0xF59E0B;        // Motorsport Amber
    pub const ACCENT_CTA: u32 = 0xEA580C;    // Burnished Copper
    pub const OK: u32 = 0x34D399;            // Soft Emerald
    pub const WARN: u32 = 0xFBBF24;          // Amber Warning
    pub const ERR: u32 = 0xFB7185;           // Rose Error
    pub const CYAN: u32 = 0x38BDF8;          // Telemetry Cyan

    // LED Meter segments (matching SoundOverlay)
    pub const LED_GREEN: u32 = 0x3AD46B;
    pub const LED_GREEN_DIM: u32 = 0x183626;
    pub const LED_AMBER: u32 = 0xFFCC33;
    pub const LED_AMBER_DIM: u32 = 0x3A341F;
    pub const LED_RED: u32 = 0xFF4D4D;
    pub const LED_RED_DIM: u32 = 0x3A1F1F;

    pub fn bg() -> Rgba { rgb(Self::BG) }
    pub fn rail() -> Rgba { rgb(Self::RAIL) }
    pub fn canvas() -> Rgba { rgb(Self::CANVAS) }
    pub fn surface() -> Rgba { rgb(Self::SURFACE) }
    pub fn elevated() -> Rgba { rgb(Self::ELEVATED) }
    pub fn hover() -> Rgba { rgb(Self::HOVER) }
    pub fn active() -> Rgba { rgb(Self::ACTIVE) }
    pub fn well() -> Rgba { rgb(Self::WELL) }

    pub fn border() -> Rgba { rgb(Self::BORDER) }
    pub fn border_strong() -> Rgba { rgb(Self::BORDER_STRONG) }

    pub fn text() -> Rgba { rgb(Self::TEXT) }
    pub fn text_sec() -> Rgba { rgb(Self::TEXT_SEC) }
    pub fn muted() -> Rgba { rgb(Self::MUTED) }

    pub fn accent() -> Rgba { rgb(Self::ACCENT) }
    pub fn accent_cta() -> Rgba { rgb(Self::ACCENT_CTA) }
    pub fn accent_bg() -> Rgba { rgba(0xF59E0B24) }
    pub fn accent_border() -> Rgba { rgba(0xF59E0B66) }

    pub fn ok() -> Rgba { rgb(Self::OK) }
    pub fn ok_bg() -> Rgba { rgba(0x34D39922) }
    pub fn warn() -> Rgba { rgb(Self::WARN) }
    pub fn warn_bg() -> Rgba { rgba(0xFBBF2424) }
    pub fn err() -> Rgba { rgb(Self::ERR) }
    pub fn err_bg() -> Rgba { rgba(0xFB718524) }
    pub fn cyan() -> Rgba { rgb(Self::CYAN) }
    pub fn cyan_bg() -> Rgba { rgba(0x38BDF822) }

    pub fn sim_color(sim: &str) -> u32 {
        match sim {
            "iRacing" | "iR" => 0x3B82F6,
            "LMU" | "Le Mans Ultimate" => 0xEF4444,
            "R3E" | "RaceRoom" => 0xF97316,
            "ACE" | "AC Evo" => 0xE11D48,
            "ACR" | "AC Rally" => 0xF59E0B,
            "AMS2" | "Automobilista 2" => 0x22C55E,
            "SimHub" => 0x06B6D4,
            "Marvin" | "MAIRA" => 0xA855F7,
            _ => 0x94A3B8,
        }
    }

    pub fn sim_bg(sim: &str) -> Rgba {
        rgba((Self::sim_color(sim) << 8) | 0x22)
    }

    pub fn sim_border(sim: &str) -> Rgba {
        rgba((Self::sim_color(sim) << 8) | 0x58)
    }
}

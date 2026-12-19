use gpui_kit::{Rgba, rgb, rgba};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Built-in Rigmaster v3 Modern Design Presets (10 curated themes, Default: Apex Glass).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    ApexGlass,
    PaddockCinema,
    TelemetryPro,
    TactileDeck,
    StealthHorizon,
    ScuderiaRosso,
    BritishRacingGreen,
    PapayaWorks,
    NordicFrost,
    SynthwaveNightrun,
}

impl Default for ThemePreset {
    fn default() -> Self {
        Self::ApexGlass
    }
}

impl ThemePreset {
    pub fn all() -> &'static [ThemePreset] {
        &[
            Self::ApexGlass,
            Self::PaddockCinema,
            Self::TelemetryPro,
            Self::TactileDeck,
            Self::StealthHorizon,
            Self::ScuderiaRosso,
            Self::BritishRacingGreen,
            Self::PapayaWorks,
            Self::NordicFrost,
            Self::SynthwaveNightrun,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::ApexGlass => "Apex Glass",
            Self::PaddockCinema => "Paddock Cinema",
            Self::TelemetryPro => "Telemetry Pro",
            Self::TactileDeck => "Tactile Deck",
            Self::StealthHorizon => "Stealth Horizon",
            Self::ScuderiaRosso => "Scuderia Rosso",
            Self::BritishRacingGreen => "AMR Racing Green",
            Self::PapayaWorks => "Papaya Works",
            Self::NordicFrost => "Nordic Frost",
            Self::SynthwaveNightrun => "Nightrun Synth",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            Self::ApexGlass => "Apple visionOS × Porsche Taycan",
            Self::PaddockCinema => "Gran Turismo 7 × Steam Deck",
            Self::TelemetryPro => "F1 Pitwall × Linear × MoTeC",
            Self::TactileDeck => "Porsche GT3 R × Teenage Eng.",
            Self::StealthHorizon => "21:9 Spatial Ultrawide",
            Self::ScuderiaRosso => "Ferrari F80 × Maranello Carbon",
            Self::BritishRacingGreen => "Aston Martin AMR × Silverstone",
            Self::PapayaWorks => "McLaren Woking × Gulf Aero",
            Self::NordicFrost => "Scandinavian Daylight Studio",
            Self::SynthwaveNightrun => "Tokyo Expressway × Neon Glass",
        }
    }

    pub fn palette(&self) -> ThemePalette {
        match self {
            // Concept 1: Apex Glass — Deep obsidian void, frosted sapphire-slate glass, specular top rim, icy cyan + emerald
            Self::ApexGlass => ThemePalette {
                bg: 0x07090D,
                rail: 0x0B0F17,
                canvas: 0x080B11,
                surface: 0x111723,
                elevated: 0x182131,
                hover: 0x1F2B40,
                active: 0x24344D,
                well: 0x090D14,
                border: 0x222D40,
                border_strong: 0x334563,
                specular_top: 0xFFFFFF2A,
                text: 0xF5F7FA,
                text_sec: 0x94A3B8,
                muted: 0x56657D,
                accent: 0x38BDF8,     // Taycan Luminous Cyan
                accent_cta: 0x0EA5E9, // Electric Sky CTA
                ok: 0x22E58B,         // Emerald Ready
                warn: 0xFFB020,       // Warm Amber Drift
                err: 0xFF4D6A,        // Crisp Rose Fault
                cyan: 0x38BDF8,
                radius: 13.0,
                btn_radius: 999.0, // Pill CTAs
            },
            // Concept 2: Paddock Cinema — Cinema obsidian + champagne championship gold
            Self::PaddockCinema => ThemePalette {
                bg: 0x050507,
                rail: 0x0B0B0E,
                canvas: 0x07070A,
                surface: 0x121318,
                elevated: 0x1B1C23,
                hover: 0x23252F,
                active: 0x2C2E3B,
                well: 0x09090C,
                border: 0x262730,
                border_strong: 0x3C3E4C,
                specular_top: 0xE5B86930,
                text: 0xFFFFFF,
                text_sec: 0xC4C4CE,
                muted: 0x7A7A88,
                accent: 0xE5B869,     // GT7 Championship Gold
                accent_cta: 0xD4A24C,
                ok: 0x34D399,
                warn: 0xFBBF24,
                err: 0xF43F5E,
                cyan: 0x60A5FA,
                radius: 11.0,
                btn_radius: 8.0,
            },
            // Concept 3: Telemetry Pro — Carbon slate + hairline grid + electric F1 lime & cyan
            Self::TelemetryPro => ThemePalette {
                bg: 0x090B0E,
                rail: 0x0C0F14,
                canvas: 0x090B0E,
                surface: 0x0F1217,
                elevated: 0x161B24,
                hover: 0x1D2430,
                active: 0x232C3B,
                well: 0x07090C,
                border: 0x232A36,
                border_strong: 0x364154,
                specular_top: 0x00E5FF24,
                text: 0xEEF2F6,
                text_sec: 0x8B95A5,
                muted: 0x525E70,
                accent: 0xC4F82A,     // F1 Telemetry Lime
                accent_cta: 0x9ED615,
                ok: 0xC4F82A,
                warn: 0xFF9F1C,
                err: 0xFF3B5C,
                cyan: 0x00E5FF,
                radius: 5.0,
                btn_radius: 4.0,
            },
            // Concept 4: Tactile Deck — Matte anodized graphite + Porsche Signal Orange & Pit Yellow
            Self::TactileDeck => ThemePalette {
                bg: 0x111214,
                rail: 0x16181B,
                canvas: 0x121315,
                surface: 0x1B1D21,
                elevated: 0x24272D,
                hover: 0x2D3138,
                active: 0x353A42,
                well: 0x0D0E10,
                border: 0x2E323A,
                border_strong: 0x454B57,
                specular_top: 0xFFFFFF22,
                text: 0xF4F4F0,
                text_sec: 0xA0A5AF,
                muted: 0x6E737D,
                accent: 0xFFD000,     // GT3 Pit Yellow
                accent_cta: 0xFF5500, // Porsche Signal Orange
                ok: 0x00D67D,
                warn: 0xFFD000,
                err: 0xFF2E4C,
                cyan: 0x38BDF8,
                radius: 9.0,
                btn_radius: 6.0,
            },
            // Concept 5: Stealth Horizon — Nocturnal indigo slate + electric indigo/cyan horizon
            Self::StealthHorizon => ThemePalette {
                bg: 0x080A10,
                rail: 0x0C1018,
                canvas: 0x080A10,
                surface: 0x0F1420,
                elevated: 0x151D2E,
                hover: 0x1C273E,
                active: 0x23314E,
                well: 0x07090F,
                border: 0x1E2738,
                border_strong: 0x31405C,
                specular_top: 0x22D3EE28,
                text: 0xF1F5F9,
                text_sec: 0x8E9CB2,
                muted: 0x52617A,
                accent: 0x22D3EE,
                accent_cta: 0x6366F1,
                ok: 0x10B981,
                warn: 0xF59E0B,
                err: 0xEF4444,
                cyan: 0x22D3EE,
                radius: 12.0,
                btn_radius: 10.0,
            },
            // Theme 6: Scuderia Rosso — Maranello carbon nero + Corsa Red + Modena Yellow
            Self::ScuderiaRosso => ThemePalette {
                bg: 0x0A0607,
                rail: 0x110A0C,
                canvas: 0x0C0708,
                surface: 0x170E10,
                elevated: 0x221418,
                hover: 0x2E1B20,
                active: 0x3A2027,
                well: 0x080405,
                border: 0x341D22,
                border_strong: 0x522B34,
                specular_top: 0xFF2A3C38,
                text: 0xFAF5F5,
                text_sec: 0xB89EA3,
                muted: 0x7A6066,
                accent: 0xFF2A3C,     // Corsa Red
                accent_cta: 0xDC2626, // Deep Scuderia CTA
                ok: 0x22C55E,
                warn: 0xFACC15,       // Modena Yellow
                err: 0xFF4D6A,
                cyan: 0xFACC15,
                radius: 9.0,
                btn_radius: 7.0,
            },
            // Theme 7: AMR British Racing Green — Silverstone spruce carbon + AMR lime-mint
            Self::BritishRacingGreen => ThemePalette {
                bg: 0x050C0A,
                rail: 0x091411,
                canvas: 0x060E0B,
                surface: 0x0D1B17,
                elevated: 0x132721,
                hover: 0x19342C,
                active: 0x204238,
                well: 0x040907,
                border: 0x1D3B32,
                border_strong: 0x2C594B,
                specular_top: 0x2EE59D34,
                text: 0xF0FAF6,
                text_sec: 0x94B8AC,
                muted: 0x577A6E,
                accent: 0x2EE59D,     // AMR Mint
                accent_cta: 0x84CC16, // AMR Lime Flash
                ok: 0x2EE59D,
                warn: 0xFBBF24,
                err: 0xFB7185,
                cyan: 0x5EEAD4,
                radius: 12.0,
                btn_radius: 999.0,
            },
            // Theme 8: Papaya Works — Woking warm carbon + McLaren Papaya Orange + Gulf Aero Cyan
            Self::PapayaWorks => ThemePalette {
                bg: 0x0B0A09,
                rail: 0x12100E,
                canvas: 0x0D0B0A,
                surface: 0x171412,
                elevated: 0x211D1A,
                hover: 0x2B2521,
                active: 0x352E28,
                well: 0x080706,
                border: 0x332B24,
                border_strong: 0x4E4136,
                specular_top: 0xFF800038,
                text: 0xFAF7F2,
                text_sec: 0xB5A89C,
                muted: 0x7A6F66,
                accent: 0xFF8000,     // McLaren Papaya
                accent_cta: 0xEA580C,
                ok: 0x34D399,
                warn: 0xFBBF24,
                err: 0xF43F5E,
                cyan: 0x38BDF8,       // Gulf Blue telemetry
                radius: 10.0,
                btn_radius: 8.0,
            },
            // Theme 9: Nordic Frost — Clean Scandinavian Daylight Modern Light Theme
            Self::NordicFrost => ThemePalette {
                bg: 0xE8EEF5,
                rail: 0xDFE7F0,
                canvas: 0xEEF3F8,
                surface: 0xFFFFFF,
                elevated: 0xF4F7FB,
                hover: 0xE6EEF8,
                active: 0xD7E5F7,
                well: 0xEBF0F6,
                border: 0xCBD5E1,
                border_strong: 0x94A3B8,
                specular_top: 0x2563EB2E,
                text: 0x0F172A,
                text_sec: 0x475569,
                muted: 0x64748B,
                accent: 0x2563EB,     // Nordic Cobalt
                accent_cta: 0x1D4ED8,
                ok: 0x059669,
                warn: 0xD97706,
                err: 0xDC2626,
                cyan: 0x0284C7,
                radius: 12.0,
                btn_radius: 999.0,
            },
            // Theme 10: Nightrun Synth — Tokyo Expressway midnight violet + neon magenta & cyber cyan
            Self::SynthwaveNightrun => ThemePalette {
                bg: 0x080510,
                rail: 0x0F0A1D,
                canvas: 0x0A0614,
                surface: 0x140E26,
                elevated: 0x1E1538,
                hover: 0x281D4A,
                active: 0x33245E,
                well: 0x07040E,
                border: 0x2E1F54,
                border_strong: 0x4A3185,
                specular_top: 0xF43F9E40,
                text: 0xF8F4FF,
                text_sec: 0xB4A2D6,
                muted: 0x766499,
                accent: 0xF43F9E,     // Neon Magenta
                accent_cta: 0xD946EF, // Electric Fuchsia CTA
                ok: 0x22E58B,
                warn: 0xFACC15,
                err: 0xFF3B6B,
                cyan: 0x00F0FF,       // Cyber Cyan
                radius: 14.0,
                btn_radius: 999.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub bg: u32,
    pub rail: u32,
    pub canvas: u32,
    pub surface: u32,
    pub elevated: u32,
    pub hover: u32,
    pub active: u32,
    pub well: u32,
    pub border: u32,
    pub border_strong: u32,
    pub specular_top: u32, // RGBA
    pub text: u32,
    pub text_sec: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_cta: u32,
    pub ok: u32,
    pub warn: u32,
    pub err: u32,
    pub cyan: u32,
    pub radius: f32,
    pub btn_radius: f32,
}

/// Full white-label branding & custom theme pack (persisted & exportable as JSON).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BrandThemeConfig {
    #[serde(default = "default_brand_name")]
    pub brand_name: String,
    #[serde(default = "default_brand_tagline")]
    pub brand_tagline: String,
    #[serde(default = "default_brand_monogram")]
    pub brand_monogram: String,
    #[serde(default)]
    pub logo_path: Option<String>,
    #[serde(default)]
    pub preset: ThemePreset,
    #[serde(default)]
    pub custom_accent_hex: Option<u32>,
    #[serde(default)]
    pub custom_cta_hex: Option<u32>,
    #[serde(default)]
    pub custom_canvas_hex: Option<u32>,
    #[serde(default)]
    pub custom_radius: Option<f32>,
}

fn default_brand_name() -> String {
    "RIGMASTER".into()
}

fn default_brand_tagline() -> String {
    "APEX GLASS PITWALL".into()
}

fn default_brand_monogram() -> String {
    "R".into()
}

impl Default for BrandThemeConfig {
    fn default() -> Self {
        Self {
            brand_name: default_brand_name(),
            brand_tagline: default_brand_tagline(),
            brand_monogram: default_brand_monogram(),
            logo_path: None,
            preset: ThemePreset::ApexGlass,
            custom_accent_hex: None,
            custom_cta_hex: None,
            custom_canvas_hex: None,
            custom_radius: None,
        }
    }
}

impl BrandThemeConfig {
    pub fn resolved_palette(&self) -> ThemePalette {
        let mut p = self.preset.palette();
        if let Some(a) = self.custom_accent_hex {
            p.accent = a;
            p.specular_top = (a << 8) | 0x36;
        }
        if let Some(cta) = self.custom_cta_hex {
            p.accent_cta = cta;
        } else if let Some(a) = self.custom_accent_hex {
            p.accent_cta = a;
        }
        if let Some(c) = self.custom_canvas_hex {
            p.canvas = c;
            p.bg = c;
        }
        if let Some(r) = self.custom_radius {
            p.radius = r.clamp(3.0, 22.0);
        }
        p
    }
}

static ACTIVE_PALETTE: OnceLock<RwLock<ThemePalette>> = OnceLock::new();

fn palette_lock() -> &'static RwLock<ThemePalette> {
    ACTIVE_PALETTE.get_or_init(|| RwLock::new(ThemePreset::ApexGlass.palette()))
}

pub fn apply_brand_theme(cfg: &BrandThemeConfig) {
    *palette_lock().write() = cfg.resolved_palette();
}

pub fn current_palette() -> ThemePalette {
    *palette_lock().read()
}

/// Live Theme accessor (defaulting to Apex Glass and dynamically responding to theme switches & custom brand packs).
#[derive(Clone, Copy)]
pub struct PitwallTheme;

impl PitwallTheme {
    // LED Meter segments (always crisp semantic audio meter colors)
    pub const LED_GREEN: u32 = 0x22E58B;
    pub const LED_GREEN_DIM: u32 = 0x132E24;
    pub const LED_AMBER: u32 = 0xFFB020;
    pub const LED_AMBER_DIM: u32 = 0x352B19;
    pub const LED_RED: u32 = 0xFF4D6A;
    pub const LED_RED_DIM: u32 = 0x381922;

    pub fn bg() -> Rgba { rgb(current_palette().bg) }
    pub fn rail() -> Rgba { rgb(current_palette().rail) }
    pub fn canvas() -> Rgba { rgb(current_palette().canvas) }
    pub fn surface() -> Rgba { rgb(current_palette().surface) }
    pub fn elevated() -> Rgba { rgb(current_palette().elevated) }
    pub fn hover() -> Rgba { rgb(current_palette().hover) }
    pub fn active() -> Rgba { rgb(current_palette().active) }
    pub fn well() -> Rgba { rgb(current_palette().well) }

    pub fn border() -> Rgba { rgb(current_palette().border) }
    pub fn border_strong() -> Rgba { rgb(current_palette().border_strong) }
    pub fn specular_top() -> Rgba { rgba(current_palette().specular_top) }

    pub fn text() -> Rgba { rgb(current_palette().text) }
    pub fn text_sec() -> Rgba { rgb(current_palette().text_sec) }
    pub fn muted() -> Rgba { rgb(current_palette().muted) }

    pub fn accent() -> Rgba { rgb(current_palette().accent) }
    pub fn accent_cta() -> Rgba { rgb(current_palette().accent_cta) }
    pub fn accent_bg() -> Rgba { rgba((current_palette().accent << 8) | 0x24) }
    pub fn accent_border() -> Rgba { rgba((current_palette().accent << 8) | 0x6E) }

    pub fn ok() -> Rgba { rgb(current_palette().ok) }
    pub fn ok_bg() -> Rgba { rgba((current_palette().ok << 8) | 0x22) }
    pub fn warn() -> Rgba { rgb(current_palette().warn) }
    pub fn warn_bg() -> Rgba { rgba((current_palette().warn << 8) | 0x24) }
    pub fn err() -> Rgba { rgb(current_palette().err) }
    pub fn err_bg() -> Rgba { rgba((current_palette().err << 8) | 0x24) }
    pub fn cyan() -> Rgba { rgb(current_palette().cyan) }
    pub fn cyan_bg() -> Rgba { rgba((current_palette().cyan << 8) | 0x22) }

    pub fn radius() -> f32 { current_palette().radius }
    pub fn btn_radius() -> f32 { current_palette().btn_radius }

    /// High-contrast ink color (dark or white) automatically matched against `accent_cta` luminance.
    pub fn cta_text() -> Rgba {
        let c = current_palette().accent_cta;
        let r = ((c >> 16) & 0xFF) as f32;
        let g = ((c >> 8) & 0xFF) as f32;
        let b = (c & 0xFF) as f32;
        if (0.299 * r + 0.587 * g + 0.114 * b) > 152.0 {
            rgb(0x06090F)
        } else {
            rgb(0xFFFFFF)
        }
    }

    pub fn sim_color(sim: &str) -> u32 {
        match sim {
            "iRacing" | "iR" => 0x2D7FF9,
            "LMU" | "Le Mans Ultimate" => 0xE11D48,
            "R3E" | "RaceRoom" => 0xF97316,
            "ACE" | "AC Evo" | "Assetto Corsa Evo" => 0xEF4444,
            "ACR" | "AC Rally" | "Assetto Corsa Rally" => 0xF59E0B,
            "AMS2" | "Automobilista 2" => 0x10B981,
            "SimHub" => 0x06B6D4,
            "Marvin" | "MAIRA" => 0xA855F7,
            _ => 0x94A3B8,
        }
    }

    pub fn sim_bg(sim: &str) -> Rgba {
        rgba((Self::sim_color(sim) << 8) | 0x24)
    }

    pub fn sim_border(sim: &str) -> Rgba {
        rgba((Self::sim_color(sim) << 8) | 0x66)
    }
}

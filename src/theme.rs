use gpui_kit::{Rgba, rgb, rgba};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Built-in Rigmaster v5 Modern Design Presets (20 curated themes: 10 classic + 10 v5 Pitwall Telemetry themes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    // --- Classic 10 ---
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
    // --- New v5.0 10 Pitwall Telemetry Themes (incl. Approved Mockups #6, #8, #11, #13, #14, #15) ---
    FiaTelemetryCanvas,    // Mockup #6 ★
    McLarenPapayaPitwall,  // Mockup #8 ★
    FerrariAfCorse,        // Mockup #11 ★
    RedBullTelemetryWall,  // Mockup #13 ★
    PorscheWeissachStudio, // Mockup #14 ★
    StealthOledPitwall,    // Mockup #15 ★
    LeMansPitwallPro,      // Mockup #7
    MotecOscilloscope,     // Mockup #9
    AmgPetronasCommand,    // Mockup #10
    CyberPitwall2099,      // Mockup #12
}

impl Default for ThemePreset {
    fn default() -> Self {
        Self::FiaTelemetryCanvas
    }
}

/// 6 Approved Modular Cockpit Overview Layout Presets (drag-and-drop & resizable 12-col grid).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverviewLayoutPreset {
    FiaTelemetryCanvas,    // #6: Full-width Sim Strip + 3-col Hardware/Audio/Apps + Wide Telemetry/Status
    McLarenPapayaGrid,     // #8: Wide Monitor Top-Left + Hardware Top-Right + 3-col Audio/Apps/Sims Bottom
    AfCorseStrip,          // #11: Live Telemetry Banner + 3-col Sims/Hardware/Monitor + Companion Suite Bottom
    RedBullWall,           // #13: Monitor+DD2+Audio Top Tier + 6-Sim & Vendor Compliance Bottom Tier
    WeissachStudio,        // #14: 2-col Modular Canvas + Docked Live Theme & Layout Studio on Right
    StealthOledGrid,       // #15: Pure OLED 3-Column Modular Dock Grid (Sims/Hardware/Apps + Pedals/Audio/Monitor)
}

impl Default for OverviewLayoutPreset {
    fn default() -> Self {
        Self::FiaTelemetryCanvas
    }
}

impl OverviewLayoutPreset {
    pub fn all() -> &'static [Self] {
        &[
            Self::FiaTelemetryCanvas,
            Self::McLarenPapayaGrid,
            Self::AfCorseStrip,
            Self::RedBullWall,
            Self::WeissachStudio,
            Self::StealthOledGrid,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::FiaTelemetryCanvas => "#6 FIA Canvas",
            Self::McLarenPapayaGrid => "#8 McLaren Grid",
            Self::AfCorseStrip => "#11 AF Corse",
            Self::RedBullWall => "#13 Red Bull Wall",
            Self::WeissachStudio => "#14 Weissach Studio",
            Self::StealthOledGrid => "#15 Stealth OLED",
        }
    }

    pub fn matching_theme(&self) -> ThemePreset {
        match self {
            Self::FiaTelemetryCanvas => ThemePreset::FiaTelemetryCanvas,
            Self::McLarenPapayaGrid => ThemePreset::McLarenPapayaPitwall,
            Self::AfCorseStrip => ThemePreset::FerrariAfCorse,
            Self::RedBullWall => ThemePreset::RedBullTelemetryWall,
            Self::WeissachStudio => ThemePreset::PorscheWeissachStudio,
            Self::StealthOledGrid => ThemePreset::StealthOledPitwall,
        }
    }
}

pub const AVAILABLE_UI_FONTS: &[&str] = &[
    "Segoe UI",
    "Bahnschrift",
    "Segoe UI Variable",
    "Consolas",
    "Cascadia Mono",
    "Georgia",
    "Arial",
];

pub const AVAILABLE_MONO_FONTS: &[&str] = &[
    "Consolas",
    "Cascadia Mono",
    "Lucida Console",
    "Courier New",
];

impl ThemePreset {
    pub fn all() -> &'static [ThemePreset] {
        &[
            // Approved v5.0 Pitwall Telemetry themes first for quick access
            Self::FiaTelemetryCanvas,
            Self::McLarenPapayaPitwall,
            Self::FerrariAfCorse,
            Self::RedBullTelemetryWall,
            Self::PorscheWeissachStudio,
            Self::StealthOledPitwall,
            Self::LeMansPitwallPro,
            Self::MotecOscilloscope,
            Self::AmgPetronasCommand,
            Self::CyberPitwall2099,
            // Classic 10 preserved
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

    pub fn v5_approved() -> &'static [ThemePreset] {
        &[
            Self::FiaTelemetryCanvas,
            Self::McLarenPapayaPitwall,
            Self::FerrariAfCorse,
            Self::RedBullTelemetryWall,
            Self::PorscheWeissachStudio,
            Self::StealthOledPitwall,
        ]
    }

    pub fn is_new_v5(&self) -> bool {
        matches!(
            self,
            Self::FiaTelemetryCanvas
                | Self::McLarenPapayaPitwall
                | Self::FerrariAfCorse
                | Self::RedBullTelemetryWall
                | Self::PorscheWeissachStudio
                | Self::StealthOledPitwall
                | Self::LeMansPitwallPro
                | Self::MotecOscilloscope
                | Self::AmgPetronasCommand
                | Self::CyberPitwall2099
        )
    }

    pub fn default_layout(&self) -> Option<OverviewLayoutPreset> {
        match self {
            Self::FiaTelemetryCanvas => Some(OverviewLayoutPreset::FiaTelemetryCanvas),
            Self::McLarenPapayaPitwall => Some(OverviewLayoutPreset::McLarenPapayaGrid),
            Self::FerrariAfCorse => Some(OverviewLayoutPreset::AfCorseStrip),
            Self::RedBullTelemetryWall => Some(OverviewLayoutPreset::RedBullWall),
            Self::PorscheWeissachStudio => Some(OverviewLayoutPreset::WeissachStudio),
            Self::StealthOledPitwall => Some(OverviewLayoutPreset::StealthOledGrid),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::FiaTelemetryCanvas => "★ FIA Telemetry (#6)",
            Self::McLarenPapayaPitwall => "★ McLaren Pitwall (#8)",
            Self::FerrariAfCorse => "★ Ferrari AF Corse (#11)",
            Self::RedBullTelemetryWall => "★ Red Bull Wall (#13)",
            Self::PorscheWeissachStudio => "★ Porsche Weissach (#14)",
            Self::StealthOledPitwall => "★ Stealth OLED (#15)",
            Self::LeMansPitwallPro => "Le Mans Pitwall Pro",
            Self::MotecOscilloscope => "MoTeC Oscilloscope",
            Self::AmgPetronasCommand => "AMG Petronas Command",
            Self::CyberPitwall2099 => "Cyber Pitwall 2099",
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
            Self::FiaTelemetryCanvas => "Pitch Carbon · Left 4px F1 Sector Bars · 2px Sharp",
            Self::McLarenPapayaPitwall => "Anthracite · Top 3px Papaya + Left 3px Ice Cyan",
            Self::FerrariAfCorse => "Nero Carbon · Top 3px Corsa Red · Modena Yellow",
            Self::RedBullTelemetryWall => "Racing Navy · Top 3px Red + Left 3px Sun Yellow",
            Self::PorscheWeissachStudio => "Brushed Slate · Bottom+Right 3px Weissach Red/Amber",
            Self::StealthOledPitwall => "Pure #000000 OLED · Left 2px Ice Blue · Crisp Icons",
            Self::LeMansPitwallPro => "Sarthe Navy · Top 2px Headlamp Yellow + Right Crimson",
            Self::MotecOscilloscope => "Matte Graphite · Bottom+Left 2px Phosphor Green/Amber",
            Self::AmgPetronasCommand => "Obsidian · Left 4px Petronas Teal · Brushed Silver",
            Self::CyberPitwall2099 => "Void Black · Top 2px Acid Lime + Right 3px Laser Cyan",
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
            // === NEW v5.0 10 PITWALL TELEMETRY THEMES ===
            // #6 FIA Telemetry Canvas — Pitch carbon, 2px razor corners, Left 4px F1 sector bars, Consolas HUD
            Self::FiaTelemetryCanvas => ThemePalette {
                bg: 0x07090C,
                rail: 0x0B0E14,
                canvas: 0x090B0E,
                surface: 0x10141B,
                elevated: 0x161C26,
                hover: 0x1E2634,
                active: 0x253042,
                well: 0x07090D,
                border: 0x222A38,
                border_strong: 0x354258,
                specular_top: 0x38BDF82A,
                text: 0xF3F6FA,
                text_sec: 0x94A3B8,
                muted: 0x5A677C,
                accent: 0x38BDF8,
                accent_secondary: 0xA855F7,
                accent_cta: 0x22C55E,
                ok: 0x22E58B,
                warn: 0xF59E0B,
                err: 0xEF4444,
                cyan: 0x38BDF8,
                radius: 3.0,
                btn_radius: 3.0,
                badge_radius: 2.0,
                accent_top_px: 0,
                accent_left_px: 4,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0x38BDF8,
                edge_color_left: 0x38BDF8,
                edge_color_right: 0xA855F7,
                edge_color_bottom: 0x22E58B,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
            // #8 McLaren Papaya Pitwall — Carbon anthracite, 4px corners, Top 3px Papaya + Left 3px Ice Cyan
            Self::McLarenPapayaPitwall => ThemePalette {
                bg: 0x0B0D10,
                rail: 0x101216,
                canvas: 0x0E1014,
                surface: 0x15181E,
                elevated: 0x1C2028,
                hover: 0x242A34,
                active: 0x2C3442,
                well: 0x0A0C0F,
                border: 0x262B36,
                border_strong: 0x3B4354,
                specular_top: 0xFF800044,
                text: 0xF8FAFC,
                text_sec: 0x9CA3AF,
                muted: 0x64748B,
                accent: 0xFF8000,
                accent_secondary: 0x38BDF8,
                accent_cta: 0xFF8000,
                ok: 0x22C55E,
                warn: 0xFBBF24,
                err: 0xEF4444,
                cyan: 0x38BDF8,
                radius: 5.0,
                btn_radius: 4.0,
                badge_radius: 3.0,
                accent_top_px: 3,
                accent_left_px: 3,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0xFF8000,
                edge_color_left: 0x38BDF8,
                edge_color_right: 0xFF8000,
                edge_color_bottom: 0x38BDF8,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
            // #11 Ferrari AF Corse Pitwall — Nero carbon, 4px chamfered, Top 3px Corsa Red + Modena Yellow
            Self::FerrariAfCorse => ThemePalette {
                bg: 0x080709,
                rail: 0x0E0C0F,
                canvas: 0x0B0A0C,
                surface: 0x131115,
                elevated: 0x1C181F,
                hover: 0x27212B,
                active: 0x332A38,
                well: 0x070608,
                border: 0x2B2329,
                border_strong: 0x4A353D,
                specular_top: 0xDC262655,
                text: 0xFAF6F6,
                text_sec: 0xB3A1A6,
                muted: 0x736167,
                accent: 0xDC2626,
                accent_secondary: 0xFACC15,
                accent_cta: 0xDC2626,
                ok: 0x22C55E,
                warn: 0xFACC15,
                err: 0xEF4444,
                cyan: 0xFACC15,
                radius: 4.0,
                btn_radius: 4.0,
                badge_radius: 3.0,
                accent_top_px: 3,
                accent_left_px: 0,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0xDC2626,
                edge_color_left: 0xFACC15,
                edge_color_right: 0xDC2626,
                edge_color_bottom: 0xFACC15,
                ui_font: "Bahnschrift",
                mono_font: "Consolas",
            },
            // #13 Red Bull Telemetry Wall — Deep racing navy, Top 3px Racing Red + Left 3px Sun Yellow
            Self::RedBullTelemetryWall => ThemePalette {
                bg: 0x070B18,
                rail: 0x0A1022,
                canvas: 0x090F20,
                surface: 0x111933,
                elevated: 0x182346,
                hover: 0x202E5C,
                active: 0x283972,
                well: 0x060A15,
                border: 0x24325B,
                border_strong: 0x3A4E8C,
                specular_top: 0xE11D4848,
                text: 0xF4F7FF,
                text_sec: 0x99A9D1,
                muted: 0x5E6F9E,
                accent: 0xE11D48,
                accent_secondary: 0xFBBF24,
                accent_cta: 0xE11D48,
                ok: 0x22E58B,
                warn: 0xFBBF24,
                err: 0xF43F5E,
                cyan: 0x38BDF8,
                radius: 5.0,
                btn_radius: 4.0,
                badge_radius: 3.0,
                accent_top_px: 3,
                accent_left_px: 3,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0xE11D48,
                edge_color_left: 0xFBBF24,
                edge_color_right: 0xE11D48,
                edge_color_bottom: 0xFBBF24,
                ui_font: "Bahnschrift",
                mono_font: "Consolas",
            },
            // #14 Porsche Weissach Telemetry Studio — Brushed slate, 6px machined, Bottom+Right 3px Red/Amber
            Self::PorscheWeissachStudio => ThemePalette {
                bg: 0x0B0C0F,
                rail: 0x101216,
                canvas: 0x0D0F13,
                surface: 0x15181E,
                elevated: 0x1E222B,
                hover: 0x272C37,
                active: 0x313745,
                well: 0x090A0D,
                border: 0x292E3A,
                border_strong: 0x434B5E,
                specular_top: 0xE11D4830,
                text: 0xF8FAFC,
                text_sec: 0x9CA3AF,
                muted: 0x64748B,
                accent: 0xE11D48,
                accent_secondary: 0xF59E0B,
                accent_cta: 0xE11D48,
                ok: 0x22C55E,
                warn: 0xF59E0B,
                err: 0xFB7185,
                cyan: 0x38BDF8,
                radius: 6.0,
                btn_radius: 5.0,
                badge_radius: 4.0,
                accent_top_px: 0,
                accent_left_px: 0,
                accent_right_px: 3,
                accent_bottom_px: 3,
                edge_color_top: 0xE11D48,
                edge_color_left: 0xF59E0B,
                edge_color_right: 0xF59E0B,
                edge_color_bottom: 0xE11D48,
                ui_font: "Bahnschrift",
                mono_font: "Consolas",
            },
            // #15 Stealth OLED Pitwall — Pure #000000 OLED canvas, Left 2px Ice Blue, crisp high-contrast icons
            Self::StealthOledPitwall => ThemePalette {
                bg: 0x000000,
                rail: 0x050608,
                canvas: 0x000000,
                surface: 0x0B0D11,
                elevated: 0x12161D,
                hover: 0x1A202B,
                active: 0x222B3A,
                well: 0x040507,
                border: 0x1E242E,
                border_strong: 0x333E50,
                specular_top: 0x38BDF824,
                text: 0xFFFFFF,
                text_sec: 0x94A3B8,
                muted: 0x526075,
                accent: 0x38BDF8,
                accent_secondary: 0xF97316,
                accent_cta: 0x0EA5E9,
                ok: 0x22E58B,
                warn: 0xF59E0B,
                err: 0xFF4D6A,
                cyan: 0x38BDF8,
                radius: 4.0,
                btn_radius: 4.0,
                badge_radius: 3.0,
                accent_top_px: 0,
                accent_left_px: 2,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0x38BDF8,
                edge_color_left: 0x38BDF8,
                edge_color_right: 0x38BDF8,
                edge_color_bottom: 0x38BDF8,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
            // #7 Le Mans Pitwall Pro — Sarthe midnight navy, Top 2px Headlamp Yellow + Right 2px Crimson
            Self::LeMansPitwallPro => ThemePalette {
                bg: 0x070A12,
                rail: 0x0A0E17,
                canvas: 0x0A0E17,
                surface: 0x111827,
                elevated: 0x1A2336,
                hover: 0x23304A,
                active: 0x2B3B5C,
                well: 0x060910,
                border: 0x24314A,
                border_strong: 0x3B4F75,
                specular_top: 0xFACC1538,
                text: 0xF8FAFC,
                text_sec: 0x94A3B8,
                muted: 0x5D6E8A,
                accent: 0xFACC15,
                accent_secondary: 0xEF4444,
                accent_cta: 0xEF4444,
                ok: 0x22C55E,
                warn: 0xFACC15,
                err: 0xEF4444,
                cyan: 0x38BDF8,
                radius: 6.0,
                btn_radius: 5.0,
                badge_radius: 4.0,
                accent_top_px: 2,
                accent_left_px: 0,
                accent_right_px: 2,
                accent_bottom_px: 0,
                edge_color_top: 0xFACC15,
                edge_color_left: 0xFACC15,
                edge_color_right: 0xEF4444,
                edge_color_bottom: 0xEF4444,
                ui_font: "Bahnschrift",
                mono_font: "Consolas",
            },
            // #9 MoTeC Oscilloscope — Matte graphite, 1px razor, Bottom 2px Amber + Left 2px Phosphor Green
            Self::MotecOscilloscope => ThemePalette {
                bg: 0x090B0E,
                rail: 0x0D1014,
                canvas: 0x0D1014,
                surface: 0x13171D,
                elevated: 0x1B2129,
                hover: 0x232B36,
                active: 0x2C3644,
                well: 0x07090C,
                border: 0x262F3A,
                border_strong: 0x3E4C5E,
                specular_top: 0x22C55E30,
                text: 0xE8F1EC,
                text_sec: 0x8FA398,
                muted: 0x55665D,
                accent: 0x22C55E,
                accent_secondary: 0xF59E0B,
                accent_cta: 0xF59E0B,
                ok: 0x22C55E,
                warn: 0xF59E0B,
                err: 0xEF4444,
                cyan: 0x38BDF8,
                radius: 1.0,
                btn_radius: 2.0,
                badge_radius: 1.0,
                accent_top_px: 0,
                accent_left_px: 2,
                accent_right_px: 0,
                accent_bottom_px: 2,
                edge_color_top: 0x22C55E,
                edge_color_left: 0x22C55E,
                edge_color_right: 0xF59E0B,
                edge_color_bottom: 0xF59E0B,
                ui_font: "Consolas",
                mono_font: "Consolas",
            },
            // #10 AMG Petronas Command — Obsidian + Left 4px Petronas Teal + Brushed Silver
            Self::AmgPetronasCommand => ThemePalette {
                bg: 0x06090B,
                rail: 0x0A0E12,
                canvas: 0x080B0E,
                surface: 0x10161B,
                elevated: 0x182128,
                hover: 0x202C36,
                active: 0x283845,
                well: 0x050709,
                border: 0x23313B,
                border_strong: 0x384E5E,
                specular_top: 0x00D2BE36,
                text: 0xF3F7F7,
                text_sec: 0x94A8AC,
                muted: 0x576B70,
                accent: 0x00D2BE,
                accent_secondary: 0xCBD5E1,
                accent_cta: 0x00D2BE,
                ok: 0x00D2BE,
                warn: 0xFBBF24,
                err: 0xF43F5E,
                cyan: 0x00D2BE,
                radius: 4.0,
                btn_radius: 4.0,
                badge_radius: 3.0,
                accent_top_px: 0,
                accent_left_px: 4,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0x00D2BE,
                edge_color_left: 0x00D2BE,
                edge_color_right: 0xCBD5E1,
                edge_color_bottom: 0x00D2BE,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
            // #12 Cyber Pitwall 2099 — Void black, 2px sharp, Top 2px Acid Lime + Right 3px Laser Cyan
            Self::CyberPitwall2099 => ThemePalette {
                bg: 0x040609,
                rail: 0x070A10,
                canvas: 0x05070B,
                surface: 0x0C1018,
                elevated: 0x131A26,
                hover: 0x1B2536,
                active: 0x243147,
                well: 0x030508,
                border: 0x1C2B3D,
                border_strong: 0x2E4866,
                specular_top: 0xA3E63544,
                text: 0xF0FDFA,
                text_sec: 0x8BAEC4,
                muted: 0x4E6E85,
                accent: 0x00F0FF,
                accent_secondary: 0xA3E635,
                accent_cta: 0xA3E635,
                ok: 0xA3E635,
                warn: 0xFACC15,
                err: 0xFF3366,
                cyan: 0x00F0FF,
                radius: 2.0,
                btn_radius: 2.0,
                badge_radius: 2.0,
                accent_top_px: 2,
                accent_left_px: 0,
                accent_right_px: 3,
                accent_bottom_px: 0,
                edge_color_top: 0xA3E635,
                edge_color_left: 0x00F0FF,
                edge_color_right: 0x00F0FF,
                edge_color_bottom: 0xA3E635,
                ui_font: "Consolas",
                mono_font: "Consolas",
            },

            // === CLASSIC 10 PRESERVED ===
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
                accent: 0x38BDF8,
                accent_secondary: 0x0EA5E9,
                accent_cta: 0x0EA5E9,
                ok: 0x22E58B,
                warn: 0xFFB020,
                err: 0xFF4D6A,
                cyan: 0x38BDF8,
                radius: 13.0,
                btn_radius: 999.0,
                badge_radius: 6.0,
                accent_top_px: 0,
                accent_left_px: 0,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0x38BDF8,
                edge_color_left: 0x38BDF8,
                edge_color_right: 0x38BDF8,
                edge_color_bottom: 0x38BDF8,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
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
                accent: 0xE5B869,
                accent_secondary: 0x60A5FA,
                accent_cta: 0xD4A24C,
                ok: 0x34D399,
                warn: 0xFBBF24,
                err: 0xF43F5E,
                cyan: 0x60A5FA,
                radius: 11.0,
                btn_radius: 8.0,
                badge_radius: 5.0,
                accent_top_px: 1,
                accent_left_px: 0,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0xE5B869,
                edge_color_left: 0xE5B869,
                edge_color_right: 0xE5B869,
                edge_color_bottom: 0xE5B869,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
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
                accent: 0xC4F82A,
                accent_secondary: 0x00E5FF,
                accent_cta: 0x9ED615,
                ok: 0xC4F82A,
                warn: 0xFF9F1C,
                err: 0xFF3B5C,
                cyan: 0x00E5FF,
                radius: 5.0,
                btn_radius: 4.0,
                badge_radius: 3.0,
                accent_top_px: 0,
                accent_left_px: 3,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0xC4F82A,
                edge_color_left: 0xC4F82A,
                edge_color_right: 0x00E5FF,
                edge_color_bottom: 0x00E5FF,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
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
                accent: 0xFFD000,
                accent_secondary: 0xFF5500,
                accent_cta: 0xFF5500,
                ok: 0x00D67D,
                warn: 0xFFD000,
                err: 0xFF2E4C,
                cyan: 0x38BDF8,
                radius: 9.0,
                btn_radius: 6.0,
                badge_radius: 4.0,
                accent_top_px: 2,
                accent_left_px: 0,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0xFFD000,
                edge_color_left: 0xFF5500,
                edge_color_right: 0xFF5500,
                edge_color_bottom: 0xFFD000,
                ui_font: "Bahnschrift",
                mono_font: "Consolas",
            },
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
                accent_secondary: 0x6366F1,
                accent_cta: 0x6366F1,
                ok: 0x10B981,
                warn: 0xF59E0B,
                err: 0xEF4444,
                cyan: 0x22D3EE,
                radius: 12.0,
                btn_radius: 10.0,
                badge_radius: 6.0,
                accent_top_px: 0,
                accent_left_px: 0,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0x22D3EE,
                edge_color_left: 0x22D3EE,
                edge_color_right: 0x6366F1,
                edge_color_bottom: 0x6366F1,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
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
                accent: 0xFF2A3C,
                accent_secondary: 0xFACC15,
                accent_cta: 0xDC2626,
                ok: 0x22C55E,
                warn: 0xFACC15,
                err: 0xFF4D6A,
                cyan: 0xFACC15,
                radius: 9.0,
                btn_radius: 7.0,
                badge_radius: 4.0,
                accent_top_px: 2,
                accent_left_px: 0,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0xFF2A3C,
                edge_color_left: 0xFF2A3C,
                edge_color_right: 0xFACC15,
                edge_color_bottom: 0xFACC15,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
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
                accent: 0x2EE59D,
                accent_secondary: 0x84CC16,
                accent_cta: 0x84CC16,
                ok: 0x2EE59D,
                warn: 0xFBBF24,
                err: 0xFB7185,
                cyan: 0x5EEAD4,
                radius: 12.0,
                btn_radius: 999.0,
                badge_radius: 6.0,
                accent_top_px: 0,
                accent_left_px: 2,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0x2EE59D,
                edge_color_left: 0x2EE59D,
                edge_color_right: 0x84CC16,
                edge_color_bottom: 0x84CC16,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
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
                accent: 0xFF8000,
                accent_secondary: 0x38BDF8,
                accent_cta: 0xEA580C,
                ok: 0x34D399,
                warn: 0xFBBF24,
                err: 0xF43F5E,
                cyan: 0x38BDF8,
                radius: 10.0,
                btn_radius: 8.0,
                badge_radius: 5.0,
                accent_top_px: 2,
                accent_left_px: 0,
                accent_right_px: 0,
                accent_bottom_px: 0,
                edge_color_top: 0xFF8000,
                edge_color_left: 0x38BDF8,
                edge_color_right: 0xFF8000,
                edge_color_bottom: 0x38BDF8,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
            },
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
                accent: 0x2563EB,
                accent_secondary: 0x0284C7,
                accent_cta: 0x1D4ED8,
                ok: 0x059669,
                warn: 0xD97706,
                err: 0xDC2626,
                cyan: 0x0284C7,
                radius: 12.0,
                btn_radius: 999.0,
                badge_radius: 6.0,
                accent_top_px: 0,
                accent_left_px: 0,
                accent_right_px: 0,
                accent_bottom_px: 2,
                edge_color_top: 0x2563EB,
                edge_color_left: 0x2563EB,
                edge_color_right: 0x0284C7,
                edge_color_bottom: 0x2563EB,
                ui_font: "Segoe UI Variable",
                mono_font: "Consolas",
            },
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
                accent: 0xF43F9E,
                accent_secondary: 0x00F0FF,
                accent_cta: 0xD946EF,
                ok: 0x22E58B,
                warn: 0xFACC15,
                err: 0xFF3B6B,
                cyan: 0x00F0FF,
                radius: 14.0,
                btn_radius: 999.0,
                badge_radius: 6.0,
                accent_top_px: 2,
                accent_left_px: 0,
                accent_right_px: 2,
                accent_bottom_px: 0,
                edge_color_top: 0xF43F9E,
                edge_color_left: 0xF43F9E,
                edge_color_right: 0x00F0FF,
                edge_color_bottom: 0x00F0FF,
                ui_font: "Segoe UI",
                mono_font: "Consolas",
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
    pub accent_secondary: u32,
    pub accent_cta: u32,
    pub ok: u32,
    pub warn: u32,
    pub err: u32,
    pub cyan: u32,
    pub radius: f32,
    pub btn_radius: f32,
    pub badge_radius: f32,
    pub accent_top_px: u8,
    pub accent_left_px: u8,
    pub accent_right_px: u8,
    pub accent_bottom_px: u8,
    pub edge_color_top: u32,
    pub edge_color_left: u32,
    pub edge_color_right: u32,
    pub edge_color_bottom: u32,
    pub ui_font: &'static str,
    pub mono_font: &'static str,
}

/// Full white-label branding & Deep Theme Studio pack (persisted & exportable as JSON).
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
    pub layout_preset: OverviewLayoutPreset,
    // --- Full Color Token Overrides ---
    #[serde(default)]
    pub custom_accent_hex: Option<u32>,
    #[serde(default)]
    pub custom_accent2_hex: Option<u32>,
    #[serde(default)]
    pub custom_cta_hex: Option<u32>,
    #[serde(default)]
    pub custom_canvas_hex: Option<u32>,
    #[serde(default)]
    pub custom_surface_hex: Option<u32>,
    #[serde(default)]
    pub custom_elevated_hex: Option<u32>,
    #[serde(default)]
    pub custom_border_hex: Option<u32>,
    #[serde(default)]
    pub custom_text_hex: Option<u32>,
    #[serde(default)]
    pub custom_ok_hex: Option<u32>,
    #[serde(default)]
    pub custom_warn_hex: Option<u32>,
    #[serde(default)]
    pub custom_err_hex: Option<u32>,
    // --- Independent Corner Radii ---
    #[serde(default)]
    pub custom_radius: Option<f32>,
    #[serde(default)]
    pub custom_btn_radius: Option<f32>,
    #[serde(default)]
    pub custom_badge_radius: Option<f32>,
    // --- Independent Directional Accent Edges (0..=4 px) ---
    #[serde(default)]
    pub custom_accent_top_px: Option<u8>,
    #[serde(default)]
    pub custom_accent_left_px: Option<u8>,
    #[serde(default)]
    pub custom_accent_right_px: Option<u8>,
    #[serde(default)]
    pub custom_accent_bottom_px: Option<u8>,
    // --- Independent Typography ---
    #[serde(default)]
    pub custom_ui_font: Option<String>,
    #[serde(default)]
    pub custom_mono_font: Option<String>,
}

fn default_brand_name() -> String {
    "RIGMASTER".into()
}

fn default_brand_tagline() -> String {
    "PITWALL TELEMETRY SUITE".into()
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
            preset: ThemePreset::FiaTelemetryCanvas,
            layout_preset: OverviewLayoutPreset::FiaTelemetryCanvas,
            custom_accent_hex: None,
            custom_accent2_hex: None,
            custom_cta_hex: None,
            custom_canvas_hex: None,
            custom_surface_hex: None,
            custom_elevated_hex: None,
            custom_border_hex: None,
            custom_text_hex: None,
            custom_ok_hex: None,
            custom_warn_hex: None,
            custom_err_hex: None,
            custom_radius: None,
            custom_btn_radius: None,
            custom_badge_radius: None,
            custom_accent_top_px: None,
            custom_accent_left_px: None,
            custom_accent_right_px: None,
            custom_accent_bottom_px: None,
            custom_ui_font: None,
            custom_mono_font: None,
        }
    }
}

fn static_font_name(name: &str, list: &[&'static str], fallback: &'static str) -> &'static str {
    for &f in list {
        if f.eq_ignore_ascii_case(name) {
            return f;
        }
    }
    fallback
}

impl BrandThemeConfig {
    pub fn clear_overrides(&mut self) {
        self.custom_accent_hex = None;
        self.custom_accent2_hex = None;
        self.custom_cta_hex = None;
        self.custom_canvas_hex = None;
        self.custom_surface_hex = None;
        self.custom_elevated_hex = None;
        self.custom_border_hex = None;
        self.custom_text_hex = None;
        self.custom_ok_hex = None;
        self.custom_warn_hex = None;
        self.custom_err_hex = None;
        self.custom_radius = None;
        self.custom_btn_radius = None;
        self.custom_badge_radius = None;
        self.custom_accent_top_px = None;
        self.custom_accent_left_px = None;
        self.custom_accent_right_px = None;
        self.custom_accent_bottom_px = None;
        self.custom_ui_font = None;
        self.custom_mono_font = None;
    }

    pub fn resolved_palette(&self) -> ThemePalette {
        let mut p = self.preset.palette();
        if let Some(a) = self.custom_accent_hex {
            p.accent = a;
            p.specular_top = (a << 8) | 0x36;
            p.edge_color_top = a;
            p.edge_color_left = a;
        }
        if let Some(a2) = self.custom_accent2_hex {
            p.accent_secondary = a2;
            p.edge_color_right = a2;
            p.edge_color_bottom = a2;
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
        if let Some(s) = self.custom_surface_hex {
            p.surface = s;
        }
        if let Some(e) = self.custom_elevated_hex {
            p.elevated = e;
        }
        if let Some(b) = self.custom_border_hex {
            p.border = b;
        }
        if let Some(t) = self.custom_text_hex {
            p.text = t;
        }
        if let Some(ok) = self.custom_ok_hex {
            p.ok = ok;
        }
        if let Some(w) = self.custom_warn_hex {
            p.warn = w;
        }
        if let Some(er) = self.custom_err_hex {
            p.err = er;
        }
        if let Some(r) = self.custom_radius {
            p.radius = r.clamp(0.0, 22.0);
        }
        if let Some(br) = self.custom_btn_radius {
            p.btn_radius = br.clamp(0.0, 999.0);
        }
        if let Some(bgr) = self.custom_badge_radius {
            p.badge_radius = bgr.clamp(0.0, 14.0);
        }
        if let Some(v) = self.custom_accent_top_px {
            p.accent_top_px = v.min(4);
        }
        if let Some(v) = self.custom_accent_left_px {
            p.accent_left_px = v.min(4);
        }
        if let Some(v) = self.custom_accent_right_px {
            p.accent_right_px = v.min(4);
        }
        if let Some(v) = self.custom_accent_bottom_px {
            p.accent_bottom_px = v.min(4);
        }
        if let Some(ref f) = self.custom_ui_font {
            p.ui_font = static_font_name(f, AVAILABLE_UI_FONTS, p.ui_font);
        }
        if let Some(ref f) = self.custom_mono_font {
            p.mono_font = static_font_name(f, AVAILABLE_MONO_FONTS, p.mono_font);
        }
        p
    }
}

static ACTIVE_PALETTE: OnceLock<RwLock<ThemePalette>> = OnceLock::new();

fn palette_lock() -> &'static RwLock<ThemePalette> {
    ACTIVE_PALETTE.get_or_init(|| RwLock::new(ThemePreset::FiaTelemetryCanvas.palette()))
}

pub fn apply_brand_theme(cfg: &BrandThemeConfig) {
    *palette_lock().write() = cfg.resolved_palette();
}

pub fn current_palette() -> ThemePalette {
    *palette_lock().read()
}

/// Live Theme accessor dynamically responding to all 20 presets + Deep Theme Studio overrides.
#[derive(Clone, Copy)]
pub struct PitwallTheme;

impl PitwallTheme {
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
    pub fn accent_secondary() -> Rgba { rgb(current_palette().accent_secondary) }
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
    pub fn badge_radius() -> f32 { current_palette().badge_radius }

    pub fn accent_top_px() -> u8 { current_palette().accent_top_px }
    pub fn accent_left_px() -> u8 { current_palette().accent_left_px }
    pub fn accent_right_px() -> u8 { current_palette().accent_right_px }
    pub fn accent_bottom_px() -> u8 { current_palette().accent_bottom_px }
    pub fn edge_color_top() -> Rgba { rgb(current_palette().edge_color_top) }
    pub fn edge_color_left() -> Rgba { rgb(current_palette().edge_color_left) }
    pub fn edge_color_right() -> Rgba { rgb(current_palette().edge_color_right) }
    pub fn edge_color_bottom() -> Rgba { rgb(current_palette().edge_color_bottom) }

    pub fn ui_font() -> &'static str { current_palette().ui_font }
    pub fn mono_font() -> &'static str { current_palette().mono_font }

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
            "Crew Chief" => 0xF59E0B,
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

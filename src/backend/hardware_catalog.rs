use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Brand {
    Fanatec,
    Simagic,
    Simucube,
    Moza,
    Logitech,
}

impl Brand {
    pub fn all() -> &'static [Brand] {
        &[
            Brand::Fanatec,
            Brand::Simagic,
            Brand::Simucube,
            Brand::Moza,
            Brand::Logitech,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Brand::Fanatec => "Fanatec",
            Brand::Simagic => "Simagic",
            Brand::Simucube => "Simucube",
            Brand::Moza => "Moza Racing",
            Brand::Logitech => "Logitech G",
        }
    }

    pub fn accent_hex(&self) -> u32 {
        match self {
            Brand::Fanatec => 0xF59E0B,
            Brand::Simagic => 0xEF4444,
            Brand::Simucube => 0xF97316,
            Brand::Moza => 0x38BDF8,
            Brand::Logitech => 0x06B6D4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelFormFactor {
    FormulaButterfly,
    Gt3FlatBottom,
    RoundMotorsport,
    DShape,
    Truck,
}

impl WheelFormFactor {
    pub fn label(&self) -> &'static str {
        match self {
            Self::FormulaButterfly => "Formula / GT Butterfly",
            Self::Gt3FlatBottom => "GT3 / Endurance",
            Self::RoundMotorsport => "Round GT / Rally",
            Self::DShape => "D-Shape Sport",
            Self::Truck => "Truck / Commercial",
        }
    }
}

#[derive(Clone, Debug)]
pub struct WheelBaseSpec {
    pub id: &'static str,
    pub brand: Brand,
    pub name: &'static str,
    pub max_torque_nm: f32,
    pub drive_type: &'static str,
    pub usb_vid: u16,
    pub usb_pids: &'static [u16],
    pub fanatec_base_type: Option<i32>,
    pub name_keywords: &'static [&'static str],
    pub image_key: &'static str,
}

#[derive(Clone, Debug)]
pub struct SteeringWheelSpec {
    pub id: &'static str,
    pub brand: Brand,
    pub name: &'static str,
    pub diameter_mm: u16,
    pub form_factor: WheelFormFactor,
    pub has_display: bool,
    pub has_rev_leds: bool,
    pub fanatec_sw_type: Option<i32>,
    pub name_keywords: &'static [&'static str],
    pub image_key: &'static str,
}

#[derive(Clone, Debug)]
pub struct DetectedRigProfile {
    pub base: Option<WheelBaseSpec>,
    pub wheel: Option<SteeringWheelSpec>,
    pub pedals_name: Option<String>,
    pub detection_source: String,
}

/// Complete indexed catalog of current Fanatec, Simagic, Simucube, Moza Racing, and Logitech G wheel bases.
pub fn all_wheel_bases() -> Vec<WheelBaseSpec> {
    vec![
        // ===================== FANATEC (VID 0x0EB7) =====================
        WheelBaseSpec {
            id: "fanatec_pdd2",
            brand: Brand::Fanatec,
            name: "Fanatec Podium Wheel Base DD2",
            max_torque_nm: 25.0,
            drive_type: "Direct Drive (Outrunner)",
            usb_vid: 0x0EB7,
            usb_pids: &[0x0007],
            fanatec_base_type: Some(8), // FS_WHEEL_BASETYPE_PDD2
            name_keywords: &["dd2", "podium wheel base dd2"],
            image_key: "base_fanatec_dd2",
        },
        WheelBaseSpec {
            id: "fanatec_pdd1",
            brand: Brand::Fanatec,
            name: "Fanatec Podium Wheel Base DD1",
            max_torque_nm: 20.0,
            drive_type: "Direct Drive (Outrunner)",
            usb_vid: 0x0EB7,
            usb_pids: &[0x0006, 0x0007],
            fanatec_base_type: Some(6), // FS_WHEEL_BASETYPE_PDD1
            name_keywords: &["dd1", "podium wheel base dd1"],
            image_key: "base_fanatec_dd2",
        },
        WheelBaseSpec {
            id: "fanatec_csdd_plus",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport DD+",
            max_torque_nm: 15.0,
            drive_type: "Direct Drive (FullForce)",
            usb_vid: 0x0EB7,
            usb_pids: &[0x01E9],
            fanatec_base_type: Some(12), // FS_WHEEL_BASETYPE_CSDDPLUS
            name_keywords: &["clubsport dd+", "dd+"],
            image_key: "base_fanatec_dd2",
        },
        WheelBaseSpec {
            id: "fanatec_csdd",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport DD",
            max_torque_nm: 12.0,
            drive_type: "Direct Drive (FullForce)",
            usb_vid: 0x0EB7,
            usb_pids: &[0x01E9],
            fanatec_base_type: Some(11), // FS_WHEEL_BASETYPE_CSDD
            name_keywords: &["clubsport dd"],
            image_key: "base_fanatec_dd2",
        },
        WheelBaseSpec {
            id: "fanatec_gtddpro",
            brand: Brand::Fanatec,
            name: "Fanatec Gran Turismo DD Pro",
            max_torque_nm: 8.0,
            drive_type: "Direct Drive (FluxBarrier)",
            usb_vid: 0x0EB7,
            usb_pids: &[0x0024],
            fanatec_base_type: Some(9), // FS_WHEEL_BASETYPE_GTDDPRO
            name_keywords: &["gt dd pro", "gran turismo dd"],
            image_key: "base_fanatec_dd2",
        },
        WheelBaseSpec {
            id: "fanatec_csldd",
            brand: Brand::Fanatec,
            name: "Fanatec CSL DD (5 / 8 Nm)",
            max_torque_nm: 8.0,
            drive_type: "Direct Drive (FluxBarrier)",
            usb_vid: 0x0EB7,
            usb_pids: &[0x0020],
            fanatec_base_type: Some(10), // FS_WHEEL_BASETYPE_CSLDD
            name_keywords: &["csl dd"],
            image_key: "base_fanatec_dd2",
        },
        WheelBaseSpec {
            id: "fanatec_csw25",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport Wheel Base V2.5",
            max_torque_nm: 8.0,
            drive_type: "Belt Drive (Brushless)",
            usb_vid: 0x0EB7,
            usb_pids: &[0x0004],
            fanatec_base_type: Some(2),
            name_keywords: &["v2.5", "csw v2.5"],
            image_key: "base_fanatec_dd2",
        },
        // ===================== SIMAGIC (VID 0x0483 / 0x3670) =====================
        WheelBaseSpec {
            id: "simagic_evo_ultra",
            brand: Brand::Simagic,
            name: "Simagic Alpha EVO Ultra",
            max_torque_nm: 28.0,
            drive_type: "Direct Drive (Zero-Cogging 5-Pole)",
            usb_vid: 0x3670,
            usb_pids: &[0x0503, 0x0504],
            fanatec_base_type: None,
            name_keywords: &["alpha evo ultra", "evo ultra"],
            image_key: "base_simagic_alpha",
        },
        WheelBaseSpec {
            id: "simagic_evo_pro",
            brand: Brand::Simagic,
            name: "Simagic Alpha EVO Pro",
            max_torque_nm: 18.0,
            drive_type: "Direct Drive (Zero-Cogging)",
            usb_vid: 0x3670,
            usb_pids: &[0x0502],
            fanatec_base_type: None,
            name_keywords: &["alpha evo pro", "evo pro"],
            image_key: "base_simagic_alpha",
        },
        WheelBaseSpec {
            id: "simagic_evo",
            brand: Brand::Simagic,
            name: "Simagic Alpha EVO (12 Nm)",
            max_torque_nm: 12.0,
            drive_type: "Direct Drive (Zero-Cogging)",
            usb_vid: 0x3670,
            usb_pids: &[0x0501],
            fanatec_base_type: None,
            name_keywords: &["alpha evo"],
            image_key: "base_simagic_alpha",
        },
        WheelBaseSpec {
            id: "simagic_evo_sport",
            brand: Brand::Simagic,
            name: "Simagic Alpha EVO Sport (9 Nm)",
            max_torque_nm: 9.0,
            drive_type: "Direct Drive (Zero-Cogging)",
            usb_vid: 0x3670,
            usb_pids: &[0x0500],
            fanatec_base_type: None,
            name_keywords: &["evo sport"],
            image_key: "base_simagic_alpha",
        },
        WheelBaseSpec {
            id: "simagic_alpha_u",
            brand: Brand::Simagic,
            name: "Simagic Alpha Ultimate",
            max_torque_nm: 23.0,
            drive_type: "Direct Drive (3-Phase Servo)",
            usb_vid: 0x0483,
            usb_pids: &[0x0522],
            fanatec_base_type: None,
            name_keywords: &["alpha ultimate", "simagic alpha u"],
            image_key: "base_simagic_alpha",
        },
        WheelBaseSpec {
            id: "simagic_alpha",
            brand: Brand::Simagic,
            name: "Simagic Alpha (15 Nm)",
            max_torque_nm: 15.0,
            drive_type: "Direct Drive (3-Phase Servo)",
            usb_vid: 0x0483,
            usb_pids: &[0x0522],
            fanatec_base_type: None,
            name_keywords: &["simagic alpha"],
            image_key: "base_simagic_alpha",
        },
        WheelBaseSpec {
            id: "simagic_alpha_mini",
            brand: Brand::Simagic,
            name: "Simagic Alpha Mini (10 Nm)",
            max_torque_nm: 10.0,
            drive_type: "Direct Drive (3-Phase Servo)",
            usb_vid: 0x0483,
            usb_pids: &[0x0522],
            fanatec_base_type: None,
            name_keywords: &["alpha mini"],
            image_key: "base_simagic_alpha",
        },
        // ===================== SIMUCUBE (VID 0x16D0) =====================
        WheelBaseSpec {
            id: "simucube_2_ultimate",
            brand: Brand::Simucube,
            name: "Simucube 2 Ultimate",
            max_torque_nm: 32.0,
            drive_type: "Direct Drive (24-bit Industrial Servo)",
            usb_vid: 0x16D0,
            usb_pids: &[0x0D5F],
            fanatec_base_type: None,
            name_keywords: &["simucube 2 ultimate", "sc2 ultimate"],
            image_key: "base_simucube_2",
        },
        WheelBaseSpec {
            id: "simucube_2_pro",
            brand: Brand::Simucube,
            name: "Simucube 2 Pro",
            max_torque_nm: 25.0,
            drive_type: "Direct Drive (22-bit Industrial Servo)",
            usb_vid: 0x16D0,
            usb_pids: &[0x0D60],
            fanatec_base_type: None,
            name_keywords: &["simucube 2 pro", "sc2 pro"],
            image_key: "base_simucube_2",
        },
        WheelBaseSpec {
            id: "simucube_2_sport",
            brand: Brand::Simucube,
            name: "Simucube 2 Sport",
            max_torque_nm: 17.0,
            drive_type: "Direct Drive (22-bit Industrial Servo)",
            usb_vid: 0x16D0,
            usb_pids: &[0x0D61],
            fanatec_base_type: None,
            name_keywords: &["simucube 2 sport", "sc2 sport"],
            image_key: "base_simucube_2",
        },
        WheelBaseSpec {
            id: "simucube_1_osw",
            brand: Brand::Simucube,
            name: "Simucube 1 (OSW)",
            max_torque_nm: 20.0,
            drive_type: "Direct Drive (MiGE Servo)",
            usb_vid: 0x16D0,
            usb_pids: &[0x0D5A],
            fanatec_base_type: None,
            name_keywords: &["simucube 1", "osw"],
            image_key: "base_simucube_2",
        },
        // ===================== MOZA RACING (VID 0x346E) =====================
        WheelBaseSpec {
            id: "moza_r21",
            brand: Brand::Moza,
            name: "Moza R21 V2 Direct Drive",
            max_torque_nm: 21.0,
            drive_type: "Direct Drive (18-bit Encoder)",
            usb_vid: 0x346E,
            usb_pids: &[0x0000, 0x0010],
            fanatec_base_type: None,
            name_keywords: &["moza r21", "r21"],
            image_key: "base_moza_r12",
        },
        WheelBaseSpec {
            id: "moza_r16",
            brand: Brand::Moza,
            name: "Moza R16 V2 Direct Drive",
            max_torque_nm: 16.0,
            drive_type: "Direct Drive (18-bit Encoder)",
            usb_vid: 0x346E,
            usb_pids: &[0x0000, 0x0010],
            fanatec_base_type: None,
            name_keywords: &["moza r16", "r16"],
            image_key: "base_moza_r12",
        },
        WheelBaseSpec {
            id: "moza_r12",
            brand: Brand::Moza,
            name: "Moza R12 V2 Direct Drive",
            max_torque_nm: 12.0,
            drive_type: "Direct Drive (21-bit Encoder)",
            usb_vid: 0x346E,
            usb_pids: &[0x0006, 0x0016],
            fanatec_base_type: None,
            name_keywords: &["moza r12", "r12"],
            image_key: "base_moza_r12",
        },
        WheelBaseSpec {
            id: "moza_r9",
            brand: Brand::Moza,
            name: "Moza R9 V2 / V3 Direct Drive",
            max_torque_nm: 9.0,
            drive_type: "Direct Drive (21-bit Encoder)",
            usb_vid: 0x346E,
            usb_pids: &[0x0002, 0x0012],
            fanatec_base_type: None,
            name_keywords: &["moza r9", "r9"],
            image_key: "base_moza_r12",
        },
        WheelBaseSpec {
            id: "moza_r5",
            brand: Brand::Moza,
            name: "Moza R5 Direct Drive",
            max_torque_nm: 5.5,
            drive_type: "Direct Drive (15-bit Encoder)",
            usb_vid: 0x346E,
            usb_pids: &[0x0004, 0x0014],
            fanatec_base_type: None,
            name_keywords: &["moza r5", "r5"],
            image_key: "base_moza_r12",
        },
        WheelBaseSpec {
            id: "moza_r3",
            brand: Brand::Moza,
            name: "Moza R3 Direct Drive",
            max_torque_nm: 3.9,
            drive_type: "Direct Drive (15-bit Encoder)",
            usb_vid: 0x346E,
            usb_pids: &[0x0005, 0x0015],
            fanatec_base_type: None,
            name_keywords: &["moza r3", "r3"],
            image_key: "base_moza_r12",
        },
        // ===================== LOGITECH G (VID 0x046D) =====================
        WheelBaseSpec {
            id: "logitech_gpro",
            brand: Brand::Logitech,
            name: "Logitech G PRO Racing Wheel (Direct Drive)",
            max_torque_nm: 11.0,
            drive_type: "Direct Drive + TRUEFORCE",
            usb_vid: 0x046D,
            usb_pids: &[0xC268, 0xC272],
            fanatec_base_type: None,
            name_keywords: &["g pro racing", "pro racing wheel"],
            image_key: "base_logitech_gpro",
        },
        WheelBaseSpec {
            id: "logitech_g923",
            brand: Brand::Logitech,
            name: "Logitech G923 TRUEFORCE",
            max_torque_nm: 2.3,
            drive_type: "Dual-Motor Gear + TRUEFORCE",
            usb_vid: 0x046D,
            usb_pids: &[0xC266, 0xC26E],
            fanatec_base_type: None,
            name_keywords: &["g923"],
            image_key: "base_logitech_gpro",
        },
        WheelBaseSpec {
            id: "logitech_g29",
            brand: Brand::Logitech,
            name: "Logitech G29 / G920 Driving Force",
            max_torque_nm: 2.1,
            drive_type: "Dual-Motor Helical Gear",
            usb_vid: 0x046D,
            usb_pids: &[0xC24F, 0xC262],
            fanatec_base_type: None,
            name_keywords: &["g29", "g920"],
            image_key: "base_logitech_gpro",
        },
    ]
}

/// Complete indexed catalog of current Fanatec, Simagic, Simucube, Moza Racing, and Logitech G steering wheels.
pub fn all_steering_wheels() -> Vec<SteeringWheelSpec> {
    vec![
        // ===================== FANATEC WHEELS =====================
        SteeringWheelSpec {
            id: "fan_phub",
            brand: Brand::Fanatec,
            name: "Fanatec Podium Hub / PBME Endurance",
            diameter_mm: 320,
            form_factor: WheelFormFactor::Gt3FlatBottom,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(12), // FS_WHEEL_SWTYPE_PHUB
            name_keywords: &["podium hub", "endurance", "pbme"],
            image_key: "wheel_fanatec_podium_hub",
        },
        SteeringWheelSpec {
            id: "fan_bmw_m4_gt3",
            brand: Brand::Fanatec,
            name: "Fanatec Podium Steering Wheel BMW M4 GT3",
            diameter_mm: 308,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(20),
            name_keywords: &["bmw m4 gt3"],
            image_key: "wheel_formula_gt",
        },
        SteeringWheelSpec {
            id: "fan_bentley_gt3",
            brand: Brand::Fanatec,
            name: "Fanatec Podium Steering Wheel Bentley GT3",
            diameter_mm: 310,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(21),
            name_keywords: &["bentley gt3"],
            image_key: "wheel_formula_gt",
        },
        SteeringWheelSpec {
            id: "fan_formula_v25",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport Steering Wheel Formula V2.5 / V2.5X",
            diameter_mm: 270,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(10),
            name_keywords: &["formula v2", "v2.5"],
            image_key: "wheel_formula_gt",
        },
        SteeringWheelSpec {
            id: "fan_f1_esports_v2",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport F1 Esports V2",
            diameter_mm: 270,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(19),
            name_keywords: &["f1 esports"],
            image_key: "wheel_formula_gt",
        },
        SteeringWheelSpec {
            id: "fan_mclaren_v2",
            brand: Brand::Fanatec,
            name: "Fanatec CSL Elite McLaren GT3 V2",
            diameter_mm: 300,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: false,
            fanatec_sw_type: Some(11),
            name_keywords: &["mclaren gt3"],
            image_key: "wheel_formula_gt",
        },
        SteeringWheelSpec {
            id: "fan_rs",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport Steering Wheel RS",
            diameter_mm: 320,
            form_factor: WheelFormFactor::RoundMotorsport,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(17),
            name_keywords: &["clubsport rs"],
            image_key: "wheel_round_gt",
        },
        SteeringWheelSpec {
            id: "fan_bmw_v2",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport Steering Wheel BMW GT2 V2",
            diameter_mm: 320,
            form_factor: WheelFormFactor::RoundMotorsport,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(16),
            name_keywords: &["bmw gt2", "bmw v2"],
            image_key: "wheel_round_gt",
        },
        SteeringWheelSpec {
            id: "fan_wrc",
            brand: Brand::Fanatec,
            name: "Fanatec CSL Elite Steering Wheel WRC",
            diameter_mm: 300,
            form_factor: WheelFormFactor::RoundMotorsport,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(15),
            name_keywords: &["wrc"],
            image_key: "wheel_round_gt",
        },
        SteeringWheelSpec {
            id: "fan_porsche_918",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport Porsche 918 RSR",
            diameter_mm: 320,
            form_factor: WheelFormFactor::RoundMotorsport,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(4),
            name_keywords: &["porsche 918"],
            image_key: "wheel_round_gt",
        },
        SteeringWheelSpec {
            id: "fan_csuh_v2",
            brand: Brand::Fanatec,
            name: "Fanatec ClubSport Universal Hub V2",
            diameter_mm: 320,
            form_factor: WheelFormFactor::Gt3FlatBottom,
            has_display: true,
            has_rev_leds: false,
            fanatec_sw_type: Some(18),
            name_keywords: &["universal hub"],
            image_key: "wheel_fanatec_podium_hub",
        },
        SteeringWheelSpec {
            id: "fan_gt_dd_pro",
            brand: Brand::Fanatec,
            name: "Fanatec Gran Turismo DD Pro Wheel",
            diameter_mm: 280,
            form_factor: WheelFormFactor::DShape,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: Some(13),
            name_keywords: &["gt dd pro"],
            image_key: "wheel_round_gt",
        },
        // ===================== SIMAGIC WHEELS =====================
        SteeringWheelSpec {
            id: "simagic_gt_neo",
            brand: Brand::Simagic,
            name: "Simagic GT Neo",
            diameter_mm: 300,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["gt neo"],
            image_key: "wheel_simagic_gtneo",
        },
        SteeringWheelSpec {
            id: "simagic_fx_pro",
            brand: Brand::Simagic,
            name: "Simagic FX Pro Formula",
            diameter_mm: 290,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["fx pro"],
            image_key: "wheel_formula_gt",
        },
        SteeringWheelSpec {
            id: "simagic_fx",
            brand: Brand::Simagic,
            name: "Simagic FX Formula",
            diameter_mm: 290,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["simagic fx"],
            image_key: "wheel_simagic_gtneo",
        },
        SteeringWheelSpec {
            id: "simagic_zeus_f",
            brand: Brand::Simagic,
            name: "Simagic Zeus Formula / GT",
            diameter_mm: 300,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["zeus"],
            image_key: "wheel_simagic_gtneo",
        },
        SteeringWheelSpec {
            id: "simagic_neo_x",
            brand: Brand::Simagic,
            name: "Simagic Neo X Hub + Round / D Rim",
            diameter_mm: 330,
            form_factor: WheelFormFactor::RoundMotorsport,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["neo x", "gts", "gtc", "gt1"],
            image_key: "wheel_round_gt",
        },
        // ===================== SIMUCUBE WHEELS =====================
        SteeringWheelSpec {
            id: "sc_valo_gt23",
            brand: Brand::Simucube,
            name: "Simucube Valo GT-23",
            diameter_mm: 320,
            form_factor: WheelFormFactor::Gt3FlatBottom,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["valo gt-23", "valo"],
            image_key: "wheel_fanatec_podium_hub",
        },
        SteeringWheelSpec {
            id: "sc_tahko_gt21",
            brand: Brand::Simucube,
            name: "Simucube Tahko GT-21 Wireless",
            diameter_mm: 320,
            form_factor: WheelFormFactor::DShape,
            has_display: false,
            has_rev_leds: false,
            fanatec_sw_type: None,
            name_keywords: &["tahko gt-21", "tahko"],
            image_key: "wheel_round_gt",
        },
        SteeringWheelSpec {
            id: "sc_tahko_round",
            brand: Brand::Simucube,
            name: "Simucube Tahko Round Wireless",
            diameter_mm: 320,
            form_factor: WheelFormFactor::RoundMotorsport,
            has_display: false,
            has_rev_leds: false,
            fanatec_sw_type: None,
            name_keywords: &["tahko round"],
            image_key: "wheel_round_gt",
        },
        // ===================== MOZA RACING WHEELS =====================
        SteeringWheelSpec {
            id: "moza_fsr",
            brand: Brand::Moza,
            name: "Moza FSR Formula (4.3\" Screen)",
            diameter_mm: 280,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["fsr"],
            image_key: "wheel_formula_gt",
        },
        SteeringWheelSpec {
            id: "moza_vision_gs",
            brand: Brand::Moza,
            name: "Moza Vision GS (Circular Screen)",
            diameter_mm: 310,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: true,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["vision gs"],
            image_key: "wheel_moza_ks",
        },
        SteeringWheelSpec {
            id: "moza_gs_v2p",
            brand: Brand::Moza,
            name: "Moza GS V2P GT Wheel",
            diameter_mm: 300,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["gs v2", "gs gt"],
            image_key: "wheel_moza_ks",
        },
        SteeringWheelSpec {
            id: "moza_ks",
            brand: Brand::Moza,
            name: "Moza KS GT Butterfly Wheel",
            diameter_mm: 300,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["moza ks"],
            image_key: "wheel_moza_ks",
        },
        SteeringWheelSpec {
            id: "moza_cs_v2p",
            brand: Brand::Moza,
            name: "Moza CS V2P / RS V2 Round Wheel",
            diameter_mm: 330,
            form_factor: WheelFormFactor::RoundMotorsport,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["cs v2", "rs v2", "moza es"],
            image_key: "wheel_round_gt",
        },
        SteeringWheelSpec {
            id: "moza_tsw",
            brand: Brand::Moza,
            name: "Moza TSW Truck Wheel",
            diameter_mm: 400,
            form_factor: WheelFormFactor::Truck,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["tsw", "truck"],
            image_key: "wheel_round_gt",
        },
        // ===================== LOGITECH G WHEELS =====================
        SteeringWheelSpec {
            id: "logi_gpro_rim",
            brand: Brand::Logitech,
            name: "Logitech G PRO Racing Rim (D-Shape)",
            diameter_mm: 300,
            form_factor: WheelFormFactor::DShape,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["g pro"],
            image_key: "wheel_logitech_gpro",
        },
        SteeringWheelSpec {
            id: "logi_rs_track",
            brand: Brand::Logitech,
            name: "Logitech G RS Track Wheel",
            diameter_mm: 291,
            form_factor: WheelFormFactor::FormulaButterfly,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["rs track"],
            image_key: "wheel_moza_ks",
        },
        SteeringWheelSpec {
            id: "logi_rs_round",
            brand: Brand::Logitech,
            name: "Logitech G RS Round / MOMO SIM GT 320",
            diameter_mm: 320,
            form_factor: WheelFormFactor::RoundMotorsport,
            has_display: false,
            has_rev_leds: true,
            fanatec_sw_type: None,
            name_keywords: &["rs round", "momo", "g923", "g29"],
            image_key: "wheel_round_gt",
        },
    ]
}

pub fn fanatec_pedals_name(pedals_type: i32) -> Option<&'static str> {
    match pedals_type {
        2 => Some("Fanatec Analog / ClubSport Pedals"),
        3 => Some("Fanatec ClubSport Pedals V3"),
        4 => Some("Fanatec CSL Elite Pedals LC"),
        5 => Some("Fanatec CSL Pedals Load Cell"),
        6 => Some("Fanatec CSL Elite Pedals"),
        7 => Some("Fanatec CSL Elite Pedals V2"),
        _ => None,
    }
}

/// Detects the connected wheel base and steering wheel from Fanatec SDK enums + USB VID/PID + OEM names.
pub fn detect_connected_profile(
    fanatec_connected: bool,
    fanatec_base_type: i32,
    fanatec_sw_type: i32,
    fanatec_pedals_type: i32,
    usb_devices: &[(u16, u16, String)], // (vid, pid, oem_name)
) -> DetectedRigProfile {
    let bases = all_wheel_bases();
    let wheels = all_steering_wheels();

    // 1. Highest fidelity: Fanatec SDK active enumeration (exact BaseType + SteeringWheelType + PedalsType!)
    if fanatec_connected {
        let base = bases
            .iter()
            .find(|b| b.fanatec_base_type == Some(fanatec_base_type))
            .cloned()
            .or_else(|| bases.iter().find(|b| b.brand == Brand::Fanatec).cloned());
        let wheel = wheels
            .iter()
            .find(|w| w.fanatec_sw_type == Some(fanatec_sw_type))
            .cloned();
        let pedals_name = fanatec_pedals_name(fanatec_pedals_type).map(|s| s.to_string());
        return DetectedRigProfile {
            base,
            wheel,
            pedals_name,
            detection_source: format!(
                "Fanatec SDK (BaseType={fanatec_base_type}, SWType={fanatec_sw_type}, Pedals={fanatec_pedals_type})"
            ),
        };
    }

    // 2. USB VID/PID + OEM Name detection across Fanatec, Simagic, Simucube, Moza, Logitech
    for (vid, pid, oem) in usb_devices {
        let oem_l = oem.to_lowercase();
        // Skip Moza standalone peripherals (HBP handbrake, HGP/SGP shifter)
        if *vid == 0x346E && matches!(*pid, 0x001F | 0x0020 | 0x0022 | 0x0023) {
            continue;
        }
        // Try keyword + VID match first (disambiguates shared PIDs like Simagic 0x0522 or Moza R16/R21)
        let matched_base = bases
            .iter()
            .find(|b| b.usb_vid == *vid && b.name_keywords.iter().any(|kw| oem_l.contains(kw)))
            .or_else(|| bases.iter().find(|b| b.usb_vid == *vid && b.usb_pids.contains(pid)))
            .cloned();

        if let Some(base) = matched_base {
            let matched_wheel = wheels
                .iter()
                .find(|w| w.brand == base.brand && w.name_keywords.iter().any(|kw| oem_l.contains(kw)))
                .or_else(|| wheels.iter().find(|w| w.brand == base.brand))
                .cloned();
            return DetectedRigProfile {
                base: Some(base),
                wheel: matched_wheel,
                pedals_name: None,
                detection_source: format!("USB HID VID:{vid:04X} PID:{pid:04X} ({oem})"),
            };
        }
    }

    DetectedRigProfile {
        base: None,
        wheel: None,
        pedals_name: None,
        detection_source: "No wheelbase connected".into(),
    }
}

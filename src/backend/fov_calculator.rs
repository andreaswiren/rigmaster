use serde::{Deserialize, Serialize};

/// Persisted Sim-Rig physical screen geometry used for accurate optical FOV calculation
/// (supports single & triple screens, flat & curved radii 1800R/1500R/1000R/800R, bezel width, and eye distance).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FovRigConfig {
    /// 1 = Single Screen, 3 = Triple Screens
    #[serde(default = "default_one")]
    pub screen_count: u8,
    /// Diagonal panel size in inches (e.g. 27, 32, 34, 45, 49)
    #[serde(default = "default_diag")]
    pub diagonal_inches: f32,
    /// Per-screen horizontal pixel resolution
    #[serde(default = "default_w_px")]
    pub width_px: u32,
    /// Per-screen vertical pixel resolution
    #[serde(default = "default_h_px")]
    pub height_px: u32,
    /// Curvature radius in mm: 0 = Flat, 1800 = 1800R, 1500 = 1500R, 1000 = 1000R, 800 = 800R
    #[serde(default = "default_curve")]
    pub curvature_r_mm: u32,
    /// Distance from driver's eyes to the center of the center screen (cm)
    #[serde(default = "default_dist_cm")]
    pub eye_distance_cm: f32,
    /// Single bezel width in mm (used for triple-screen side angle & bezel correction)
    #[serde(default = "default_bezel_mm")]
    pub bezel_mm: f32,
}

fn default_one() -> u8 { 1 }
fn default_diag() -> f32 { 34.0 }
fn default_w_px() -> u32 { 3440 }
fn default_h_px() -> u32 { 1440 }
fn default_curve() -> u32 { 800 }
fn default_dist_cm() -> f32 { 60.0 }
fn default_bezel_mm() -> f32 { 8.0 }

impl Default for FovRigConfig {
    fn default() -> Self {
        Self {
            screen_count: 1,
            diagonal_inches: 34.0,
            width_px: 3440,
            height_px: 1440,
            curvature_r_mm: 800,
            eye_distance_cm: 60.0,
            bezel_mm: 8.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SimFovRecommendation {
    pub sim: &'static str,
    pub setting_name: &'static str,
    pub primary_value: String,
    pub extra_note: String,
}

#[derive(Clone, Debug)]
pub struct FovCalculation {
    pub aspect_ratio: f32,
    pub aspect_label: String,
    pub screen_height_cm: f32,
    pub screen_arc_width_cm: f32,
    pub screen_chord_width_cm: f32,
    pub curve_depth_cm: f32,
    pub effective_edge_distance_cm: f32,
    pub single_hfov_deg: f32,
    pub flat_hfov_deg: f32,
    pub curve_gain_deg: f32,
    pub total_hfov_deg: f32,
    pub vfov_deg: f32,
    pub triple_side_angle_deg: f32,
    pub total_rig_width_cm: f32,
    pub per_sim: Vec<SimFovRecommendation>,
}

pub fn format_aspect_label(w: u32, h: u32) -> String {
    if h == 0 {
        return "16:9".into();
    }
    if w == 5120 && h == 2160 {
        return "21:9 5K2K Ultrawide".into();
    }
    if w == 7680 && h == 2160 {
        return "32:9 Dual-4K Ultrawide".into();
    }
    let r = w as f32 / h as f32;
    if (r - 16.0 / 9.0).abs() < 0.04 {
        "16:9".into()
    } else if (r - 16.0 / 10.0).abs() < 0.04 {
        "16:10".into()
    } else if (r - 21.0 / 9.0).abs() < 0.08 {
        "21:9 Ultrawide".into()
    } else if (r - 32.0 / 9.0).abs() < 0.12 {
        "32:9 Super-Ultrawide".into()
    } else if r > 4.2 {
        "Triple Span".into()
    } else {
        format!("{r:.2}:1")
    }
}

pub fn calculate_fov(cfg: &FovRigConfig) -> FovCalculation {
    let w_px = cfg.width_px.max(640) as f32;
    let h_px = cfg.height_px.max(480) as f32;
    let aspect = w_px / h_px;
    let diag_mm = cfg.diagonal_inches.clamp(19.0, 85.0) * 25.4;
    let eye_mm = cfg.eye_distance_cm.clamp(30.0, 200.0) * 10.0;
    let bezel_mm = cfg.bezel_mm.clamp(0.0, 40.0);

    // Physical height & surface arc width of one screen
    let height_mm = diag_mm / (aspect * aspect + 1.0).sqrt();
    let arc_width_mm = aspect * height_mm;

    // Flat reference horizontal FOV (no curve)
    let flat_hfov_rad = 2.0 * ((arc_width_mm * 0.5) / eye_mm).atan();
    let flat_hfov_deg = flat_hfov_rad.to_degrees();

    // Curved geometry: chord width + sagitta (edges wrap closer to eyes)
    let (chord_width_mm, sagitta_mm) = if cfg.curvature_r_mm >= 400 {
        let r_mm = cfg.curvature_r_mm as f32;
        let half_theta = (arc_width_mm / (2.0 * r_mm)).min(std::f32::consts::FRAC_PI_2 - 0.05);
        let chord = 2.0 * r_mm * half_theta.sin();
        let sagitta = r_mm * (1.0 - half_theta.cos());
        (chord, sagitta)
    } else {
        (arc_width_mm, 0.0)
    };

    let eff_edge_dist_mm = (eye_mm - sagitta_mm).max(80.0);
    let single_hfov_rad = 2.0 * ((chord_width_mm * 0.5) / eff_edge_dist_mm).atan();
    let single_hfov_deg = single_hfov_rad.to_degrees().clamp(15.0, 170.0);
    let curve_gain_deg = (single_hfov_deg - flat_hfov_deg).max(0.0);

    // Exact Vertical FOV (measured at screen center perpendicular to eyes)
    let vfov_rad = 2.0 * ((height_mm * 0.5) / eye_mm).atan();
    let vfov_deg = vfov_rad.to_degrees().clamp(10.0, 120.0);

    // Single vs Triple screen geometry
    let screens = if cfg.screen_count >= 3 { 3 } else { 1 };
    let (total_hfov_deg, triple_side_angle_deg, total_rig_width_mm) = if screens == 3 {
        let eff_single_w = chord_width_mm + bezel_mm * 2.0;
        let side_angle_rad = 2.0 * ((eff_single_w * 0.5) / eff_edge_dist_mm).atan();
        let side_deg = side_angle_rad.to_degrees().clamp(15.0, 75.0);
        let total_hfov = (single_hfov_deg * 3.0).clamp(60.0, 210.0);
        // Physical width footprint = center chord + 2 * side_chord * cos(side_angle)
        let footprint = chord_width_mm + 2.0 * eff_single_w * side_deg.to_radians().cos();
        (total_hfov, side_deg, footprint)
    } else {
        (single_hfov_deg, 0.0, chord_width_mm)
    };

    let r3e_mult = vfov_deg / 58.0; // RaceRoom baseline 1.0x = 58° vertical FOV

    let per_sim = vec![
        SimFovRecommendation {
            sim: "iRacing",
            setting_name: "Horizontal FOV",
            primary_value: format!("{:.0}°", total_hfov_deg.round()),
            extra_note: if screens == 3 {
                format!(
                    "Width {:.0}mm · Dist {:.0}mm · Angle {:.0}°",
                    chord_width_mm.round(),
                    eye_mm.round(),
                    triple_side_angle_deg.round()
                )
            } else {
                format!(
                    "Width {:.0}mm · Dist {:.0}mm",
                    chord_width_mm.round(),
                    eye_mm.round()
                )
            },
        },
        SimFovRecommendation {
            sim: "LMU",
            setting_name: "Vertical FOV",
            primary_value: format!("{:.0}°", vfov_deg.round()),
            extra_note: "Settings → Graphics → Vertical FOV".into(),
        },
        SimFovRecommendation {
            sim: "R3E",
            setting_name: "vFOV Multiplier",
            primary_value: format!("{r3e_mult:.2}×"),
            extra_note: format!("({:.1}° vFOV / 58° base)", vfov_deg),
        },
        SimFovRecommendation {
            sim: "ACE",
            setting_name: "Vertical FOV",
            primary_value: format!("{:.0}°", vfov_deg.round()),
            extra_note: "View Settings → Camera FOV (vFOV)".into(),
        },
        SimFovRecommendation {
            sim: "ACR",
            setting_name: "Vertical FOV",
            primary_value: format!("{:.0}°", vfov_deg.round()),
            extra_note: "Cockpit Camera → Vertical FOV".into(),
        },
        SimFovRecommendation {
            sim: "AMS2",
            setting_name: "Horizontal FOV",
            primary_value: format!("{:.0}°", total_hfov_deg.round()),
            extra_note: if screens == 3 {
                format!("Triple Screen · Side Angle {:.0}°", triple_side_angle_deg.round())
            } else {
                "Options → Camera → Field of View (hFOV)".into()
            },
        },
    ];

    FovCalculation {
        aspect_ratio: aspect,
        aspect_label: format_aspect_label(cfg.width_px, cfg.height_px),
        screen_height_cm: height_mm / 10.0,
        screen_arc_width_cm: arc_width_mm / 10.0,
        screen_chord_width_cm: chord_width_mm / 10.0,
        curve_depth_cm: sagitta_mm / 10.0,
        effective_edge_distance_cm: eff_edge_dist_mm / 10.0,
        single_hfov_deg,
        flat_hfov_deg,
        curve_gain_deg,
        total_hfov_deg,
        vfov_deg,
        triple_side_angle_deg,
        total_rig_width_cm: total_rig_width_mm / 10.0,
        per_sim,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_34_ultrawide_flat_and_curved() {
        let flat = FovRigConfig {
            screen_count: 1,
            diagonal_inches: 34.0,
            width_px: 3440,
            height_px: 1440,
            curvature_r_mm: 0,
            eye_distance_cm: 60.0,
            bezel_mm: 8.0,
        };
        let r_flat = calculate_fov(&flat);
        // 34" 21:9 flat @ 60cm -> ~79.7cm wide, ~33.4cm tall -> hFOV ~67°, vFOV ~31°
        assert!((r_flat.screen_arc_width_cm - 79.7).abs() < 1.0);
        assert!((r_flat.vfov_deg - 31.1).abs() < 1.0);
        assert!((r_flat.single_hfov_deg - 67.2).abs() < 1.5);

        let curved = FovRigConfig {
            curvature_r_mm: 800,
            ..flat
        };
        let r_curved = calculate_fov(&curved);
        assert!(r_curved.curve_depth_cm > 8.0);
        assert!(r_curved.single_hfov_deg > r_flat.single_hfov_deg);
    }

    #[test]
    fn test_triple_27_16x9() {
        let triple = FovRigConfig {
            screen_count: 3,
            diagonal_inches: 27.0,
            width_px: 2560,
            height_px: 1440,
            curvature_r_mm: 0,
            eye_distance_cm: 55.0,
            bezel_mm: 8.0,
        };
        let r = calculate_fov(&triple);
        assert!(r.total_hfov_deg > 160.0 && r.total_hfov_deg < 185.0);
        assert!(r.triple_side_angle_deg > 50.0 && r.triple_side_angle_deg < 65.0);
    }
}

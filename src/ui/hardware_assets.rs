use gpui_kit::{Image, ImageFormat};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

static IMAGES: OnceLock<HashMap<&'static str, Arc<Image>>> = OnceLock::new();

fn init_images() -> HashMap<&'static str, Arc<Image>> {
    let entries: &[(&'static str, &'static [u8])] = &[
        ("base_fanatec_dd2", include_bytes!("../../assets/hardware/base_fanatec_dd2.jpg")),
        ("base_simagic_alpha", include_bytes!("../../assets/hardware/base_simagic_alpha.jpg")),
        ("base_simucube_2", include_bytes!("../../assets/hardware/base_simucube_2.jpg")),
        ("base_moza_r12", include_bytes!("../../assets/hardware/base_moza_r12.jpg")),
        ("base_logitech_gpro", include_bytes!("../../assets/hardware/base_logitech_gpro.jpg")),
        ("wheel_fanatec_podium_hub", include_bytes!("../../assets/hardware/wheel_fanatec_podium_hub.jpg")),
        ("wheel_formula_gt", include_bytes!("../../assets/hardware/wheel_formula_gt.jpg")),
        ("wheel_round_gt", include_bytes!("../../assets/hardware/wheel_round_gt.jpg")),
        ("wheel_simagic_gtneo", include_bytes!("../../assets/hardware/wheel_simagic_gtneo.jpg")),
        ("wheel_moza_ks", include_bytes!("../../assets/hardware/wheel_moza_ks.jpg")),
        ("wheel_logitech_gpro", include_bytes!("../../assets/hardware/wheel_logitech_gpro.jpg")),
    ];

    let mut map = HashMap::with_capacity(entries.len());
    for &(key, bytes) in entries {
        map.insert(key, Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes.to_vec())));
    }
    map
}

pub fn hardware_image(key: &str) -> Option<Arc<Image>> {
    IMAGES.get_or_init(init_images).get(key).cloned()
}

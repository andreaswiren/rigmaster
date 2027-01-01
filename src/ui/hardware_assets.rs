use gpui_kit::{Image, ImageFormat};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

static IMAGES: OnceLock<HashMap<&'static str, Arc<Image>>> = OnceLock::new();
static SIM_IMAGES: OnceLock<HashMap<&'static str, Arc<Image>>> = OnceLock::new();
static SIM_ICONS: OnceLock<HashMap<&'static str, Arc<Image>>> = OnceLock::new();
static VENDOR_ICONS: OnceLock<HashMap<&'static str, Arc<Image>>> = OnceLock::new();
static APP_WHEEL_ICON: OnceLock<Arc<Image>> = OnceLock::new();
static SIM_ART_GALLERY: OnceLock<HashMap<&'static str, Vec<(String, Arc<Image>)>>> = OnceLock::new();
static CUSTOM_SLIDESHOW_CACHE: OnceLock<Mutex<(String, Vec<(String, String, Arc<Image>)>)>> =
    OnceLock::new();

/// Pixel-centered Rigmaster orange-and-black steering-wheel app icon (256x256 PNG).
pub fn app_wheel_icon() -> Arc<Image> {
    APP_WHEEL_ICON
        .get_or_init(|| {
            Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../assets/app_icon.png").to_vec(),
            ))
        })
        .clone()
}

fn init_vendor_icons() -> HashMap<&'static str, Arc<Image>> {
    let entries: &[(&'static str, &'static [u8])] = &[
        ("fanatec", include_bytes!("../../assets/vendors/fanatec.png")),
        ("moza", include_bytes!("../../assets/vendors/moza.png")),
        ("simucube", include_bytes!("../../assets/vendors/simucube.png")),
        ("simagic", include_bytes!("../../assets/vendors/simagic.png")),
        ("heusinkveld", include_bytes!("../../assets/vendors/heusinkveld.png")),
        ("vrs", include_bytes!("../../assets/vendors/vrs.png")),
        ("asetek", include_bytes!("../../assets/vendors/asetek.png")),
        ("logitech", include_bytes!("../../assets/vendors/logitech.png")),
        ("steelseries", include_bytes!("../../assets/vendors/steelseries.png")),
        ("nvidia", include_bytes!("../../assets/vendors/nvidia.png")),
        ("simhub", include_bytes!("../../assets/vendors/simhub.png")),
        ("crewchief", include_bytes!("../../assets/vendors/crewchief.png")),
        ("racelab", include_bytes!("../../assets/vendors/racelab.png")),
        ("marvin", include_bytes!("../../assets/vendors/marvin.png")),
        ("garage61", include_bytes!("../../assets/vendors/garage61.png")),
        ("steam", include_bytes!("../../assets/vendors/steam.png")),
        ("discord", include_bytes!("../../assets/vendors/discord.png")),
        ("vr", include_bytes!("../../assets/vendors/vr.png")),
        ("keyboard", include_bytes!("../../assets/vendors/keyboard.png")),
        ("mouse", include_bytes!("../../assets/vendors/mouse.png")),
        ("headset", include_bytes!("../../assets/vendors/headset.png")),
        ("gamepad", include_bytes!("../../assets/vendors/gamepad.png")),
    ];
    let mut map = HashMap::with_capacity(entries.len());
    for &(key, bytes) in entries {
        map.insert(key, Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())));
    }
    map
}

/// Returns a crisp embedded 64x64 vendor, companion-app, or peripheral icon by flexible name matching.
pub fn vendor_icon_image(name: &str) -> Option<Arc<Image>> {
    let lower = name.to_ascii_lowercase();
    let key = if lower.contains("fanatec") {
        "fanatec"
    } else if lower.contains("moza") {
        "moza"
    } else if lower.contains("simucube") {
        "simucube"
    } else if lower.contains("simagic") {
        "simagic"
    } else if lower.contains("heusinkveld") {
        "heusinkveld"
    } else if lower.contains("vrs") {
        "vrs"
    } else if lower.contains("asetek") {
        "asetek"
    } else if lower.contains("logitech") || lower.contains("unifying") || lower.contains("bolt") {
        "logitech"
    } else if lower.contains("steelseries") || lower.contains("sonar") || lower.contains("arctis") {
        "steelseries"
    } else if lower.contains("nvidia") || lower.contains("rtx") || lower.contains("surround") || lower.contains("geforce") {
        "nvidia"
    } else if lower.contains("simhub") {
        "simhub"
    } else if lower.contains("crew") && lower.contains("chief") || lower == "crewchief" {
        "crewchief"
    } else if lower.contains("racelab") {
        "racelab"
    } else if lower.contains("marvin") || lower.contains("maira") {
        "marvin"
    } else if lower.contains("garage") || lower.contains("g61") {
        "garage61"
    } else if lower.contains("steam") {
        "steam"
    } else if lower.contains("discord") {
        "discord"
    } else if lower.contains("openxr") || lower.contains("openvr") || lower == "vr" {
        "vr"
    } else if lower.contains("keyboard") || lower.contains("k400") || lower.contains("k830") {
        "keyboard"
    } else if lower.contains("mouse") || lower.contains("trackpad") {
        "mouse"
    } else if lower.contains("headset") || lower.contains("nova") {
        "headset"
    } else if lower.contains("gamepad") || lower.contains("controller") || lower.contains("8bitdo") {
        "gamepad"
    } else {
        return None;
    };
    VENDOR_ICONS.get_or_init(init_vendor_icons).get(key).cloned()
}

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

fn init_sim_images() -> HashMap<&'static str, Arc<Image>> {
    let entries: &[(&'static str, &'static [u8])] = &[
        ("iracing", include_bytes!("../../assets/games/sim_iracing.jpg")),
        ("lmu", include_bytes!("../../assets/games/sim_lmu.jpg")),
        ("r3e", include_bytes!("../../assets/games/sim_r3e.jpg")),
        ("ace", include_bytes!("../../assets/games/sim_ace.jpg")),
        ("acr", include_bytes!("../../assets/games/sim_acr.jpg")),
        ("ams2", include_bytes!("../../assets/games/sim_ams2.jpg")),
    ];

    let mut map = HashMap::with_capacity(entries.len());
    for &(key, bytes) in entries {
        map.insert(key, Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes.to_vec())));
    }
    map
}

fn canonical_sim_key(sim_id: &str) -> Option<&'static str> {
    match sim_id.to_lowercase().as_str() {
        "iracing" | "ir" => Some("iracing"),
        "lmu" | "lemansultimate" => Some("lmu"),
        "r3e" | "raceroom" => Some("r3e"),
        "ace" | "assettocorsaevo" => Some("ace"),
        "acr" | "assettocorsarally" => Some("acr"),
        "ams2" | "automobilista2" => Some("ams2"),
        _ => None,
    }
}

/// Discovers Steam installation root + all Steam library roots from `libraryfolders.vdf`.
fn discover_steam_roots() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut steam_installs = Vec::new();
    for cand in [
        r"C:\Program Files (x86)\Steam",
        r"C:\Program Files\Steam",
        r"D:\Steam",
        r"E:\Steam",
    ] {
        let p = PathBuf::from(cand);
        if p.exists() {
            steam_installs.push(p);
        }
    }

    let mut libraries = steam_installs.clone();
    for root in &steam_installs {
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(text) = std::fs::read_to_string(&vdf) {
            for line in text.lines() {
                let t = line.trim();
                if t.starts_with("\"path\"") {
                    let parts: Vec<&str> = t.split('"').collect();
                    if parts.len() >= 4 {
                        let lib_path = PathBuf::from(parts[3].replace("\\\\", "\\"));
                        if lib_path.exists() && !libraries.contains(&lib_path) {
                            libraries.push(lib_path);
                        }
                    }
                }
            }
        }
    }
    (steam_installs, libraries)
}

fn is_40_hex_stem(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    stem.len() == 40 && stem.chars().all(|c| c.is_ascii_hexdigit())
}

/// Recursively looks inside `<Steam>/appcache/librarycache/<app_id>/` for the official
/// 40-hex-character Steam game icon (`<hash>.jpg` / `<hash>.png`) and matching `<Steam>/steam/games/<hash>.ico`.
fn find_steam_cached_icon(steam_roots: &[PathBuf], app_id: u32) -> (Option<PathBuf>, Option<PathBuf>) {
    let mut best_ico: Option<PathBuf> = None;
    let mut best_img: Option<PathBuf> = None;

    for root in steam_roots {
        let cache_dir = root.join("appcache").join("librarycache").join(app_id.to_string());
        if !cache_dir.exists() {
            continue;
        }
        let mut stack = vec![cache_dir];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else {
                continue;
            };
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if is_40_hex_stem(&p) {
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if ext == "jpg" || ext == "jpeg" || ext == "png" {
                        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                            let ico_cand = root.join("steam").join("games").join(format!("{stem}.ico"));
                            if ico_cand.exists() && best_ico.is_none() {
                                best_ico = Some(ico_cand);
                            }
                        }
                        if best_img.is_none() {
                            best_img = Some(p);
                        }
                    }
                }
            }
        }
    }
    (best_ico, best_img)
}

/// Extracts a 64x64 32-bit RGBA icon from a Windows `.exe` and wraps it as an in-memory `.ico`
/// for zero-dependency GPUI `ImageFormat::Ico` decoding.
#[cfg(windows)]
fn extract_exe_icon_as_ico(exe_path: &Path) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO,
    };

    if !exe_path.exists() {
        return None;
    }

    let mut wide_buf = [0u16; 260];
    let encoded: Vec<u16> = exe_path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .collect();
    if encoded.len() >= wide_buf.len() {
        return None;
    }
    wide_buf[..encoded.len()].copy_from_slice(&encoded);

    unsafe {
        let mut hicons = [HICON::default(); 1];
        let mut icon_id = 0u32;
        let count = PrivateExtractIconsW(
            &wide_buf,
            0,
            64,
            64,
            Some(&mut hicons),
            Some(&mut icon_id),
            0,
        );
        let hicon = hicons[0];
        if count == 0 || hicon.is_invalid() {
            return None;
        }

        let mut info = ICONINFO::default();
        let ok = GetIconInfo(hicon, &mut info).is_ok();
        let _ = DestroyIcon(hicon);
        if !ok {
            return None;
        }

        let color_bmp = info.hbmColor;
        let mask_bmp = info.hbmMask;

        let result = (|| -> Option<Vec<u8>> {
            if color_bmp.is_invalid() {
                return None;
            }
            let mut bm = BITMAP::default();
            let got = windows::Win32::Graphics::Gdi::GetObjectW(
                color_bmp.into(),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut _ as *mut _),
            );
            if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 || bm.bmWidth > 256 || bm.bmHeight > 256 {
                return None;
            }

            let w = bm.bmWidth as u32;
            let h = bm.bmHeight as u32;
            let hdc = CreateCompatibleDC(None);
            if hdc.is_invalid() {
                return None;
            }

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: h as i32, // positive = bottom-up DIB, matching ICO spec!
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut bgra = vec![0u8; (w * h * 4) as usize];
            let scanlines = GetDIBits(
                hdc,
                color_bmp,
                0,
                h,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            let _ = DeleteDC(hdc);
            if scanlines == 0 {
                return None;
            }

            // If a legacy 32-bit icon has all-zero alpha channel, restore opaque alpha on non-black pixels
            let any_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
            if !any_alpha {
                for px in bgra.chunks_exact_mut(4) {
                    if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                        px[3] = 255;
                    }
                }
            }

            // Build standard single-entry 32-bit RGBA ICO container
            let and_stride = ((w + 31) / 32) * 4;
            let and_mask_len = (and_stride * h) as usize;
            let dib_header_len = 40u32;
            let image_bytes_len = dib_header_len + bgra.len() as u32 + and_mask_len as u32;

            let mut ico = Vec::with_capacity(22 + image_bytes_len as usize);
            // ICONDIR (6 bytes)
            ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
            ico.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
            ico.extend_from_slice(&1u16.to_le_bytes()); // count = 1
            // ICONDIRENTRY (16 bytes)
            ico.push(if w >= 256 { 0 } else { w as u8 });
            ico.push(if h >= 256 { 0 } else { h as u8 });
            ico.push(0); // color count
            ico.push(0); // reserved
            ico.extend_from_slice(&1u16.to_le_bytes()); // planes
            ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
            ico.extend_from_slice(&image_bytes_len.to_le_bytes()); // bytes in res
            ico.extend_from_slice(&22u32.to_le_bytes()); // image offset
            // BITMAPINFOHEADER (40 bytes) — ICO requires biHeight = h * 2 (XOR + AND masks)
            ico.extend_from_slice(&40u32.to_le_bytes());
            ico.extend_from_slice(&(w as i32).to_le_bytes());
            ico.extend_from_slice(&((h * 2) as i32).to_le_bytes());
            ico.extend_from_slice(&1u16.to_le_bytes());
            ico.extend_from_slice(&32u16.to_le_bytes());
            ico.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
            ico.extend_from_slice(&(bgra.len() as u32).to_le_bytes());
            ico.extend_from_slice(&0i32.to_le_bytes());
            ico.extend_from_slice(&0i32.to_le_bytes());
            ico.extend_from_slice(&0u32.to_le_bytes());
            ico.extend_from_slice(&0u32.to_le_bytes());
            // XOR pixel data (bottom-up BGRA) + zeroed AND mask
            ico.extend_from_slice(&bgra);
            ico.resize(ico.len() + and_mask_len, 0u8);

            Some(ico)
        })();

        if !color_bmp.is_invalid() {
            let _ = DeleteObject(color_bmp.into());
        }
        if !mask_bmp.is_invalid() {
            let _ = DeleteObject(mask_bmp.into());
        }
        result
    }
}

#[cfg(not(windows))]
fn extract_exe_icon_as_ico(_exe_path: &Path) -> Option<Vec<u8>> {
    None
}

fn load_sim_icon_for(
    key: &'static str,
    app_id: u32,
    rel_exes: &[&str],
    extra_abs_exes: &[&str],
    steam_roots: &[PathBuf],
    steam_libs: &[PathBuf],
) -> Option<Arc<Image>> {
    // 1. High-res Steam .ico in `<Steam>/steam/games/<hash>.ico`
    let (steam_ico, steam_jpg) = find_steam_cached_icon(steam_roots, app_id);
    if let Some(ico_path) = steam_ico {
        if let Ok(bytes) = std::fs::read(&ico_path) {
            if !bytes.is_empty() {
                return Some(Arc::new(Image::from_bytes(ImageFormat::Ico, bytes)));
            }
        }
    }

    // 2. High-res 64x64 icon extracted straight from the installed game's executable
    let mut exe_candidates: Vec<PathBuf> = extra_abs_exes.iter().map(PathBuf::from).collect();
    if key == "iracing" {
        if let Some(ir_ui) = crate::backend::iracing_quickrace::detect_iracing_ui_exe() {
            exe_candidates.insert(0, ir_ui);
        }
    }
    for lib in steam_libs {
        let common = lib.join("steamapps").join("common");
        for rel in rel_exes {
            exe_candidates.push(common.join(rel));
        }
    }
    for exe in exe_candidates {
        if let Some(ico_bytes) = extract_exe_icon_as_ico(&exe) {
            return Some(Arc::new(Image::from_bytes(ImageFormat::Ico, ico_bytes)));
        }
    }

    // 3. Official Steam librarycache square game icon (`<40-hex>.jpg` / `.png`)
    if let Some(img_path) = steam_jpg {
        if let Ok(bytes) = std::fs::read(&img_path) {
            if !bytes.is_empty() {
                let fmt = if img_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("png"))
                    .unwrap_or(false)
                {
                    ImageFormat::Png
                } else {
                    ImageFormat::Jpeg
                };
                return Some(Arc::new(Image::from_bytes(fmt, bytes)));
            }
        }
    }

    None
}

fn init_sim_icons() -> HashMap<&'static str, Arc<Image>> {
    let (steam_roots, steam_libs) = discover_steam_roots();
    let specs: &[(&'static str, u32, &[&str], &[&str])] = &[
        (
            "iracing",
            266410,
            &[r"iRacing\ui\iRacingUI.exe", r"iRacing\iRacingSim64DX11.exe"],
            &[
                r"C:\Program Files (x86)\iRacing\ui\iRacingUI.exe",
                r"C:\Program Files\iRacing\ui\iRacingUI.exe",
            ],
        ),
        (
            "lmu",
            2399420,
            &[r"Le Mans Ultimate\Le Mans Ultimate.exe"],
            &[],
        ),
        (
            "r3e",
            211500,
            &[
                r"raceroom racing experience\Game\x64\RRRE64.exe",
                r"raceroom racing experience\Game\RRRE.exe",
            ],
            &[],
        ),
        (
            "ace",
            3058630,
            &[r"Assetto Corsa EVO\AssettoCorsaEVO.exe"],
            &[],
        ),
        (
            "acr",
            3917090,
            &[
                r"Assetto Corsa Rally\acr\Binaries\Win64\acr.exe",
                r"Assetto Corsa Rally\AssettoCorsaRally.exe",
            ],
            &[],
        ),
        (
            "ams2",
            1066890,
            &[r"Automobilista 2\AMS2AVX.exe", r"Automobilista 2\AMS2.exe"],
            &[],
        ),
    ];

    let mut map = HashMap::with_capacity(specs.len());
    for &(key, app_id, rel_exes, abs_exes) in specs {
        if let Some(img) = load_sim_icon_for(key, app_id, rel_exes, abs_exes, &steam_roots, &steam_libs) {
            map.insert(key, img);
        }
    }
    map
}

pub fn hardware_image(key: &str) -> Option<Arc<Image>> {
    IMAGES.get_or_init(init_images).get(key).cloned()
}

pub fn sim_hero_image(sim_id: &str) -> Option<Arc<Image>> {
    let key = canonical_sim_key(sim_id)?;
    SIM_IMAGES.get_or_init(init_sim_images).get(key).cloned()
}

/// Returns the authentic local game icon for a supported sim (from high-res Steam `.ico`,
/// installed `.exe` icon extraction, or Steam `librarycache` icon).
pub fn sim_icon_image(sim_id: &str) -> Option<Arc<Image>> {
    let key = canonical_sim_key(sim_id)?;
    SIM_ICONS.get_or_init(init_sim_icons).get(key).cloned()
}

fn load_image_from_disk(path: &Path) -> Option<Arc<Image>> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let fmt = match ext.as_str() {
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "png" => ImageFormat::Png,
        "webp" => ImageFormat::Webp,
        _ => return None,
    };
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(Arc::new(Image::from_bytes(fmt, bytes)))
}

fn pretty_art_label(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Artwork");
    let stripped = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_' || c == '-');
    let words: Vec<String> = stripped
        .split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut ch = w.chars();
            match ch.next() {
                Some(first) => first.to_uppercase().collect::<String>() + ch.as_str(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        "5K2K Key Art".into()
    } else {
        words.join(" ")
    }
}

fn rigmaster_art_pack_root() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Rigmaster").join("art"))
}

fn init_sim_art_gallery() -> HashMap<&'static str, Vec<(String, Arc<Image>)>> {
    let mut map: HashMap<&'static str, Vec<(String, Arc<Image>)>> = HashMap::new();
    let root = rigmaster_art_pack_root();

    for key in ["iracing", "lmu", "r3e", "ace", "acr", "ams2"] {
        let mut variants: Vec<(String, Arc<Image>)> = Vec::new();
        if let Some(ref r) = root {
            let dir = r.join(key);
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut paths: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file())
                    .collect();
                paths.sort();
                for p in paths {
                    if let Some(img) = load_image_from_disk(&p) {
                        variants.push((pretty_art_label(&p), img));
                    }
                }
            }
        }
        if variants.is_empty() {
            if let Some(def) = sim_hero_image(key) {
                variants.push(("Default 5K2K".into(), def));
            }
        }
        map.insert(key, variants);
    }
    map
}

/// Returns `(variant_label, total_variants, Arc<Image>)` for a sim's 5K2K artwork gallery
/// (loads all 5 5K2K variants from `%APPDATA%\Rigmaster\art\<sim>\`, falling back to bundled 5K2K).
pub fn sim_hero_image_variant(sim_id: &str, idx: usize) -> Option<(String, usize, Arc<Image>)> {
    let key = canonical_sim_key(sim_id)?;
    let gallery = SIM_ART_GALLERY.get_or_init(init_sim_art_gallery);
    let list = gallery.get(key)?;
    if list.is_empty() {
        return None;
    }
    let chosen = &list[idx % list.len()];
    Some((chosen.0.clone(), list.len(), chosen.1.clone()))
}

/// Returns the complete 5K2K slideshow playlist for Extra Screen / Side Wings:
/// either images from `custom_folder` (if non-empty and containing valid images),
/// or all 30 5K2K sim artworks across the 6 supported racing sims.
pub fn extra_screen_slideshow_at(
    custom_folder: &str,
    slide_idx: usize,
) -> Option<(String, String, usize, Arc<Image>)> {
    let trimmed = custom_folder.trim();
    if !trimmed.is_empty() {
        let cache = CUSTOM_SLIDESHOW_CACHE.get_or_init(|| Mutex::new((String::new(), Vec::new())));
        if let Ok(mut guard) = cache.lock() {
            if guard.0 != trimmed {
                let mut imgs = Vec::new();
                if let Ok(rd) = std::fs::read_dir(trimmed) {
                    let mut paths: Vec<PathBuf> = rd
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.is_file())
                        .collect();
                    paths.sort();
                    for p in paths.into_iter().take(48) {
                        if let Some(img) = load_image_from_disk(&p) {
                            imgs.push(("Custom Gallery".to_string(), pretty_art_label(&p), img));
                        }
                    }
                }
                guard.0 = trimmed.to_string();
                guard.1 = imgs;
            }
            if !guard.1.is_empty() {
                let n = guard.1.len();
                let item = &guard.1[slide_idx % n];
                return Some((item.0.clone(), item.1.clone(), n, item.2.clone()));
            }
        }
    }

    let gallery = SIM_ART_GALLERY.get_or_init(init_sim_art_gallery);
    let ordered: &[(&str, &str)] = &[
        ("iracing", "iRacing"),
        ("lmu", "Le Mans Ultimate"),
        ("r3e", "RaceRoom"),
        ("ace", "Assetto Corsa EVO"),
        ("acr", "Assetto Corsa Rally"),
        ("ams2", "Automobilista 2"),
    ];
    let mut flat: Vec<(&str, &String, &Arc<Image>)> = Vec::new();
    // Interleave across sims (slide 0 = iR #1, slide 1 = LMU #1, ..., slide 6 = iR #2, ...) for visual variety!
    for round in 0..8 {
        let mut added = false;
        for &(key, display) in ordered {
            if let Some(list) = gallery.get(key) {
                if let Some((lbl, img)) = list.get(round) {
                    flat.push((display, lbl, img));
                    added = true;
                }
            }
        }
        if !added {
            break;
        }
    }
    if flat.is_empty() {
        return None;
    }
    let n = flat.len();
    let (sim_lbl, art_lbl, img) = flat[slide_idx % n];
    Some((sim_lbl.to_string(), art_lbl.clone(), n, img.clone()))
}

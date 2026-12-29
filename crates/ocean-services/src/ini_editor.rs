//! Safe comment-preserving reader and writer for the game's `settings.ini`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::presets;
use crate::store;
use crate::ServiceError;

#[derive(Debug, Clone, Copy)]
pub struct IniFieldDef {
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub live_effect: bool,
    pub values: &'static [&'static str],
}

pub const INI_FIELDS: &[IniFieldDef] = &[
    IniFieldDef {
        section: "picture",
        key: "display_mode",
        label: "Display Mode",
        title: "DISPLAY MODE",
        desc: "Borderless fills the monitor with Direct Flip and instant Alt+Tab. Windowed shows a standard movable window frame.",
        live_effect: true,
        values: &["default", "borderless", "windowed"],
    },
    IniFieldDef {
        section: "picture",
        key: "hdr",
        label: "HDR10 Output",
        title: "HDR10 OUTPUT",
        desc: "Enables BT.2020 PQ HDR10 output when Windows HDR is active; falls back cleanly to SDR otherwise.",
        live_effect: false,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "frame_rate",
        label: "Frame Rate Cap",
        title: "FRAME RATE CAP",
        desc: "Target real frames per second for the game clock before frame generation multiplies them.",
        live_effect: true,
        values: &["default", "20", "30", "40", "60", "120"],
    },
    IniFieldDef {
        section: "picture",
        key: "frame_pacing",
        label: "Smooth Frame Pacing",
        title: "SMOOTH FRAME PACING",
        desc: "Keeps frames evenly spaced when running below the cap to reduce micro-stutter.",
        live_effect: true,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "upscaler",
        label: "Upscaler",
        title: "UPSCALER",
        desc: "Selects DLSS, FSR, XeSS, or the game's built-in TAAU upscaler.",
        live_effect: true,
        values: &["default", "off", "dlss", "fsr", "xess"],
    },
    IniFieldDef {
        section: "picture",
        key: "upscaler_mode",
        label: "Upscaler Mode",
        title: "UPSCALER MODE",
        desc: "Controls internal render resolution ratio. Lower modes free VRAM and GPU time.",
        live_effect: true,
        values: &[
            "default",
            "native",
            "ultra quality",
            "quality",
            "balanced",
            "performance",
            "ultra performance",
        ],
    },
    IniFieldDef {
        section: "picture",
        key: "upscaler_sharpening",
        label: "Upscaler Sharpening",
        title: "UPSCALER SHARPENING",
        desc: "Adjusts sharpening strength applied after upscaling (off to 1.0).",
        live_effect: true,
        values: &[
            "default", "off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1",
        ],
    },
    IniFieldDef {
        section: "picture",
        key: "upscaler_sharpener",
        label: "Sharpening Filter",
        title: "SHARPENING FILTER",
        desc: "Chooses RCAS, CAS (DLSS only), or NIS sharpening filter. Switches live.",
        live_effect: true,
        values: &["default", "rcas", "cas", "nis"],
    },
    IniFieldDef {
        section: "picture",
        key: "frame_generation",
        label: "Frame Generation",
        title: "FRAME GENERATION",
        desc: "Generates extra frames between real frames (2x to 4x; 3x/4x DLSS uses MFG Unlocker).",
        live_effect: true,
        values: &["default", "off", "2x", "3x", "4x"],
    },
    IniFieldDef {
        section: "picture",
        key: "frame_generator",
        label: "Frame Generator",
        title: "FRAME GENERATOR",
        desc: "Selects NVIDIA DLSS, AMD FSR, or Intel XeSS frame generation backend.",
        live_effect: true,
        values: &["default", "dlss", "fsr", "xess"],
    },
    IniFieldDef {
        section: "picture",
        key: "reflex",
        label: "NVIDIA Reflex",
        title: "NVIDIA REFLEX",
        desc: "Lowers render-queue latency on NVIDIA GPUs. Boost holds max clocks for snappier camera response.",
        live_effect: true,
        values: &["default", "off", "on", "boost"],
    },
    IniFieldDef {
        section: "picture",
        key: "ray_reconstruction",
        label: "Ray Reconstruction",
        title: "RAY RECONSTRUCTION",
        desc: "Uses DLSS denoising for ray-traced reflections and shadows. Requires nvngx_dlssd.dll.",
        live_effect: true,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "texture_detail",
        label: "Texture Detail",
        title: "TEXTURE DETAIL",
        desc: "Drops streamed textures 1 or 2 mip levels to free substantial VRAM on 8 GB GPUs.",
        live_effect: true,
        values: &["default", "full", "1 level down", "2 levels down"],
    },
    IniFieldDef {
        section: "picture",
        key: "texture_sharpness",
        label: "Texture Sharpness",
        title: "TEXTURE SHARPNESS",
        desc: "Sharp preserves crisp fine detail while upscaling; Soft softens shimmering fabrics or gratings.",
        live_effect: false,
        values: &["default", "sharp", "soft", "off"],
    },
    IniFieldDef {
        section: "picture",
        key: "anisotropic_filtering",
        label: "16x Anisotropic Filter",
        title: "16X ANISOTROPIC FILTERING",
        desc: "Keeps roads, floors, and walls crisp at grazing angles with minimal GPU cost.",
        live_effect: false,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "full_reflections",
        label: "Full Reflections",
        title: "FULL-DETAIL REFLECTIONS",
        desc: "Traces ray-traced reflections at full detail across every quality tier.",
        live_effect: false,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "draw_scale",
        label: "Draw Distance Scale",
        title: "DRAW DISTANCE SCALE",
        desc: "Scales object and grass detail distances and small-object culling to reduce CPU draw calls.",
        live_effect: true,
        values: &[
            "default", "40%", "50%", "60%", "70%", "80%", "90%", "100%", "125%", "150%",
        ],
    },
    IniFieldDef {
        section: "picture",
        key: "crowd_density",
        label: "Crowd Density",
        title: "CROWD DENSITY",
        desc: "Scales ambient pedestrian spawn density live to reduce CPU AI and draw load.",
        live_effect: true,
        values: &[
            "default", "0%", "10%", "25%", "40%", "50%", "65%", "75%", "100%",
        ],
    },
    IniFieldDef {
        section: "picture",
        key: "traffic_density",
        label: "Traffic Density",
        title: "TRAFFIC DENSITY",
        desc: "Scales road and parked vehicle spawn density live to cut CPU simulation load.",
        live_effect: true,
        values: &[
            "default", "0%", "10%", "25%", "40%", "50%", "65%", "75%", "100%",
        ],
    },
    IniFieldDef {
        section: "picture",
        key: "motion_blur",
        label: "Motion Blur",
        title: "MOTION BLUR",
        desc: "Toggles the game's camera and object motion blur effect.",
        live_effect: true,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "depth_of_field",
        label: "Depth of Field",
        title: "DEPTH OF FIELD",
        desc: "Experimental. Off removes depth-of-field blur so distant objects stay sharp.",
        live_effect: false,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "vignette",
        label: "Vignette",
        title: "VIGNETTE",
        desc: "Experimental. Off removes darkened screen corners.",
        live_effect: false,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "aim_vignette",
        label: "Aim Vignette",
        title: "AIM & SPEED VIGNETTE",
        desc: "Experimental. Off removes dark vignetting when aiming or driving at high speed.",
        live_effect: false,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "dark_edges",
        label: "Dark Screen Edges",
        title: "DARK SCREEN EDGES",
        desc: "Experimental. Off removes darkening along screen borders. Turn back on if square blocks appear.",
        live_effect: false,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "heat_haze",
        label: "Heat Haze",
        title: "HEAT HAZE",
        desc: "Experimental. Off skips heat shimmer distortion while keeping sky and atmosphere intact.",
        live_effect: false,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "color_filter",
        label: "Colour Filter",
        title: "COLOUR FILTER",
        desc: "Reduces the warm yellow cast in the picture. 0% leaves it stock; 100% is strongest.",
        live_effect: true,
        values: &["default", "0%", "25%", "50%", "75%", "100%"],
    },
    IniFieldDef {
        section: "picture",
        key: "rain_fix",
        label: "Rain Fix",
        title: "RAIN FIX",
        desc: "Overrides the rain fix immediately. Missions and cutscenes keep their own rain.",
        live_effect: true,
        values: &["default", "off", "on"],
    },
    IniFieldDef {
        section: "picture",
        key: "perf_overlay",
        label: "In-Game Perf Overlay",
        title: "IN-GAME PERF OVERLAY",
        desc: "Controls the game layer's own F8 performance overlay mode (off, simple, or full).",
        live_effect: true,
        values: &["default", "off", "simple", "full"],
    },
    IniFieldDef {
        section: "picture",
        key: "panel_position",
        label: "Overlay Position",
        title: "PERF OVERLAY POSITION",
        desc: "Selects which corner displays the in-game F8 performance overlay.",
        live_effect: true,
        values: &[
            "default",
            "top-left",
            "top-right",
            "bottom-left",
            "bottom-right",
        ],
    },
];

/// Returns `<path>.bak` beside `settings.ini` (e.g. `settings.ini.bak`).
pub fn backup_path_for(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".bak");
    PathBuf::from(name)
}

/// Loads all `[picture]` (and section-qualified) key-value entries from `settings.ini`.
pub fn load_ini_map(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(text) = fs::read_to_string(path) else {
        return map;
    };
    let mut section = String::new();
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = rest.trim().to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().to_owned();
        if section == "picture" {
            map.insert(key.clone(), val.clone());
        }
        map.insert(format!("{section}.{key}"), val);
    }
    map
}

/// Updates a single `(section, key)` in `settings.ini`, creating `<path>.bak` once before
/// the first edit and preserving all existing comments and formatting.
pub fn update_ini_value(
    path: &Path,
    section: &str,
    key: &str,
    value: &str,
) -> Result<(), ServiceError> {
    let existing = if path.is_file() {
        let backup = backup_path_for(path);
        if !backup.exists() {
            fs::copy(path, &backup).map_err(|source| ServiceError::Io {
                path: backup,
                source,
            })?;
        }
        fs::read_to_string(path).map_err(|source| ServiceError::Io {
            path: path.to_path_buf(),
            source,
        })?
    } else {
        String::new()
    };

    let patched = presets::patch_ini_text(&existing, &[(section, key, value)]);
    store::atomic_write(path, patched.as_bytes())
}

/// Restores `settings.ini` from `<path>.bak`.
pub fn restore_ini_backup(path: &Path) -> Result<(), ServiceError> {
    let backup = backup_path_for(path);
    if !backup.is_file() {
        return Err(ServiceError::Invalid(format!(
            "No backup found at {}",
            backup.display()
        )));
    }
    let bytes = fs::read(&backup).map_err(|source| ServiceError::Io {
        path: backup,
        source,
    })?;
    store::atomic_write(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ocean-ini-{tag}-{}-{}",
            std::process::id(),
            store::now_unix()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn loads_updates_backs_up_and_restores_preserving_comments() {
        let dir = temp_dir("roundtrip");
        let ini = dir.join("settings.ini");
        let original = "; header comment\n[picture]\n; fps comment\nframe_rate = 30\nmotion_blur = off\n";
        fs::write(&ini, original).unwrap();

        let map = load_ini_map(&ini);
        assert_eq!(map.get("frame_rate").map(String::as_str), Some("30"));
        assert_eq!(map.get("motion_blur").map(String::as_str), Some("off"));

        update_ini_value(&ini, "picture", "frame_rate", "60").unwrap();
        let bak = backup_path_for(&ini);
        assert!(bak.is_file());
        assert_eq!(fs::read_to_string(&bak).unwrap(), original);

        let updated = fs::read_to_string(&ini).unwrap();
        assert!(updated.contains("; header comment"));
        assert!(updated.contains("; fps comment"));
        assert!(updated.contains("frame_rate = 60"));
        assert!(updated.contains("motion_blur = off"));

        // Second update must not overwrite the original .bak
        update_ini_value(&ini, "picture", "motion_blur", "on").unwrap();
        assert_eq!(fs::read_to_string(&bak).unwrap(), original);

        restore_ini_backup(&ini).unwrap();
        assert_eq!(fs::read_to_string(&ini).unwrap(), original);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn restore_errors_when_backup_missing() {
        let dir = temp_dir("nobak");
        let ini = dir.join("settings.ini");
        assert!(restore_ini_backup(&ini).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}

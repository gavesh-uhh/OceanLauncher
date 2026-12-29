//! Curated & user-editable port/game tuning presets.
//!
//! Safely updates only managed tuning keys in a port's `options.json` and,
//! when enabled and present, comment-preservingly patches `settings.ini`.

use crate::store;
use crate::ServiceError;
use ocean_core::settings::Settings;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Managed keys written to `options.json`.
const MANAGED_OPTIONS_KEYS: &[&str] = &[
    "VODKA_PROFILE",
    "LARP_FRAME_RATE",
    "LARP_UPSCALER",
    "LARP_UPSCALER_SCALE",
    "LARP_FRAME_GENERATOR",
    "LARP_FRAME_GENERATION",
    "LARP_MFG_UNLOCKER",
    "LARP_SHARPENING",
    "LARP_REFLEX",
    "LARP_KEEP_DRAWN_PIPELINES",
    "LARP_DS_TRIGGER_RUMBLE",
    "LARP_HAPTICS_GAIN_DB",
    "LARP_EVEN_PACING",
    "LARP_TEXTURE_DETAIL",
];

/// Pure-GPU PS5 visual upgrade entries inside `[untested]`.
/// CPU/VRAM-heavy shadows, GI, BVH, and RT knobs remain untouched at `default`.
const PS5_VISUALS_HIGH_KEYS: &[(&str, &str)] = &[
    ("lighting_quality", "high"),
    ("particle_quality", "high"),
    ("reflection_quality", "high"),
    ("subsurface_scatter_quality", "high"),
    ("tessellation", "high"),
    ("volumetrics_quality", "high"),
    ("water_quality", "high"),
    ("alpha_transmission", "high"),
    ("decal_quality", "high"),
    ("deepsurface_quality", "high"),
    ("fur_display_quality", "high"),
    ("ped_max_texture_quality", "high"),
    ("ped_prop_max_texture_quality", "high"),
    ("pom_quality", "high"),
    ("tree_quality", "high"),
    ("tree_tessellation_enabled", "on"),
    ("volumetrics_lighting_quality", "high"),
    ("water_lighting_quality", "high"),
    ("water_reflection_ssr", "on"),
    ("water_simulation_quality", "high"),
    ("water_tessellation_quality", "high"),
    ("weapon_max_texture_quality", "high"),
    ("grass_lod", "0.75"),
    ("hair_simulation_quality", "medium"),
    ("small_cull_threshold", "1"),
    ("vehicle_hd_count", "3"),
    ("map_msaa", "off"),
    ("vrs_enabled", "off"),
];

const PS5_VISUALS_RESET_KEYS: &[(&str, &str)] = &[
    ("lighting_quality", "default"),
    ("particle_quality", "default"),
    ("reflection_quality", "default"),
    ("subsurface_scatter_quality", "default"),
    ("tessellation", "default"),
    ("volumetrics_quality", "default"),
    ("water_quality", "default"),
    ("alpha_transmission", "default"),
    ("decal_quality", "default"),
    ("deepsurface_quality", "default"),
    ("fur_display_quality", "default"),
    ("ped_max_texture_quality", "default"),
    ("ped_prop_max_texture_quality", "default"),
    ("pom_quality", "default"),
    ("tree_quality", "default"),
    ("tree_tessellation_enabled", "default"),
    ("volumetrics_lighting_quality", "default"),
    ("water_lighting_quality", "default"),
    ("water_reflection_ssr", "default"),
    ("water_simulation_quality", "default"),
    ("water_tessellation_quality", "default"),
    ("weapon_max_texture_quality", "default"),
    ("grass_lod", "default"),
    ("hair_simulation_quality", "default"),
    ("small_cull_threshold", "default"),
    ("vehicle_hd_count", "default"),
    ("map_msaa", "default"),
    ("vrs_enabled", "default"),
];

/// Complete tunable configuration applied by a preset.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct TuningConfig {
    pub console_profile: String,
    pub frame_rate: String,
    pub frame_pacing: bool,
    pub upscaler: String,
    pub upscaler_mode: String,
    pub sharpening: String,
    pub sharpener: String,
    pub frame_generator: String,
    pub frame_generation: String,
    pub mfg_unlocker: bool,
    pub reflex: String,
    pub texture_detail: String,
    pub texture_sharpness: String,
    pub anisotropic_filtering: bool,
    pub full_reflections: bool,
    pub draw_scale: String,
    pub crowd_density: String,
    pub traffic_density: String,
    pub clean_post_fx: bool,
    pub ps5_visuals_pack: bool,
    pub keep_drawn_pipelines: bool,
    pub dualsense_triggers: bool,
    pub sync_game_ini: bool,
    pub is_stock_reset: bool,
}

impl Default for TuningConfig {
    fn default() -> Self {
        Self::ps5_8gb_3x()
    }
}

impl TuningConfig {
    /// Verified 8 GB RTX tuned setup: Series S, 30 fps base, DLSS Ultra Quality + 0.6 RCAS,
    /// 3x DLSS FG with MFG Unlocker, Reflex Boost, 1-level-down sharp textures, and 24+ GPU-only
    /// PS5 visual upgrades with safe CPU/VRAM density caps.
    pub fn ps5_8gb_3x() -> Self {
        Self {
            console_profile: "s".to_owned(),
            frame_rate: "30".to_owned(),
            frame_pacing: true,
            upscaler: "dlss".to_owned(),
            upscaler_mode: "ultra quality".to_owned(),
            sharpening: "0.6".to_owned(),
            sharpener: "rcas".to_owned(),
            frame_generator: "dlss".to_owned(),
            frame_generation: "3x".to_owned(),
            mfg_unlocker: true,
            reflex: "boost".to_owned(),
            texture_detail: "1 level down".to_owned(),
            texture_sharpness: "sharp".to_owned(),
            anisotropic_filtering: true,
            full_reflections: true,
            draw_scale: "60%".to_owned(),
            crowd_density: "25%".to_owned(),
            traffic_density: "25%".to_owned(),
            clean_post_fx: true,
            ps5_visuals_pack: true,
            keep_drawn_pipelines: true,
            dualsense_triggers: true,
            sync_game_ini: true,
            is_stock_reset: false,
        }
    }

    pub fn balanced_8gb() -> Self {
        Self {
            console_profile: "s".to_owned(),
            frame_rate: "30".to_owned(),
            frame_pacing: true,
            upscaler: "dlss".to_owned(),
            upscaler_mode: "quality".to_owned(),
            sharpening: "0.4".to_owned(),
            sharpener: "rcas".to_owned(),
            frame_generator: "dlss".to_owned(),
            frame_generation: "2x".to_owned(),
            mfg_unlocker: false,
            reflex: "on".to_owned(),
            texture_detail: "1 level down".to_owned(),
            texture_sharpness: "sharp".to_owned(),
            anisotropic_filtering: true,
            full_reflections: true,
            draw_scale: "75%".to_owned(),
            crowd_density: "50%".to_owned(),
            traffic_density: "50%".to_owned(),
            clean_post_fx: true,
            ps5_visuals_pack: false,
            keep_drawn_pipelines: true,
            dualsense_triggers: true,
            sync_game_ini: true,
            is_stock_reset: false,
        }
    }

    pub fn max_fps() -> Self {
        Self {
            console_profile: "s".to_owned(),
            frame_rate: "30".to_owned(),
            frame_pacing: true,
            upscaler: "dlss".to_owned(),
            upscaler_mode: "performance".to_owned(),
            sharpening: "0.5".to_owned(),
            sharpener: "rcas".to_owned(),
            frame_generator: "dlss".to_owned(),
            frame_generation: "2x".to_owned(),
            mfg_unlocker: false,
            reflex: "boost".to_owned(),
            texture_detail: "2 levels down".to_owned(),
            texture_sharpness: "default".to_owned(),
            anisotropic_filtering: true,
            full_reflections: false,
            draw_scale: "50%".to_owned(),
            crowd_density: "10%".to_owned(),
            traffic_density: "10%".to_owned(),
            clean_post_fx: true,
            ps5_visuals_pack: false,
            keep_drawn_pipelines: true,
            dualsense_triggers: true,
            sync_game_ini: true,
            is_stock_reset: false,
        }
    }

    pub fn fsr_clean() -> Self {
        Self {
            console_profile: "s".to_owned(),
            frame_rate: "30".to_owned(),
            frame_pacing: true,
            upscaler: "fsr".to_owned(),
            upscaler_mode: "ultra quality".to_owned(),
            sharpening: "0.5".to_owned(),
            sharpener: "rcas".to_owned(),
            frame_generator: "fsr".to_owned(),
            frame_generation: "3x".to_owned(),
            mfg_unlocker: false,
            reflex: "off".to_owned(),
            texture_detail: "1 level down".to_owned(),
            texture_sharpness: "sharp".to_owned(),
            anisotropic_filtering: true,
            full_reflections: true,
            draw_scale: "60%".to_owned(),
            crowd_density: "25%".to_owned(),
            traffic_density: "25%".to_owned(),
            clean_post_fx: true,
            ps5_visuals_pack: true,
            keep_drawn_pipelines: true,
            dualsense_triggers: true,
            sync_game_ini: true,
            is_stock_reset: false,
        }
    }

    pub fn high_end_12gb() -> Self {
        Self {
            console_profile: "x".to_owned(),
            frame_rate: "60".to_owned(),
            frame_pacing: true,
            upscaler: "dlss".to_owned(),
            upscaler_mode: "quality".to_owned(),
            sharpening: "0.4".to_owned(),
            sharpener: "rcas".to_owned(),
            frame_generator: "dlss".to_owned(),
            frame_generation: "2x".to_owned(),
            mfg_unlocker: false,
            reflex: "on".to_owned(),
            texture_detail: "full".to_owned(),
            texture_sharpness: "sharp".to_owned(),
            anisotropic_filtering: true,
            full_reflections: true,
            draw_scale: "100%".to_owned(),
            crowd_density: "100%".to_owned(),
            traffic_density: "100%".to_owned(),
            clean_post_fx: true,
            ps5_visuals_pack: true,
            keep_drawn_pipelines: true,
            dualsense_triggers: true,
            sync_game_ini: true,
            is_stock_reset: false,
        }
    }

    pub fn stock() -> Self {
        Self {
            console_profile: "x".to_owned(),
            frame_rate: "30".to_owned(),
            frame_pacing: false,
            upscaler: "off".to_owned(),
            upscaler_mode: "quality".to_owned(),
            sharpening: "0.0".to_owned(),
            sharpener: "off".to_owned(),
            frame_generator: "off".to_owned(),
            frame_generation: "off".to_owned(),
            mfg_unlocker: false,
            reflex: "off".to_owned(),
            texture_detail: "full".to_owned(),
            texture_sharpness: "default".to_owned(),
            anisotropic_filtering: false,
            full_reflections: false,
            draw_scale: "100%".to_owned(),
            crowd_density: "100%".to_owned(),
            traffic_density: "100%".to_owned(),
            clean_post_fx: false,
            ps5_visuals_pack: false,
            keep_drawn_pipelines: false,
            dualsense_triggers: false,
            sync_game_ini: true,
            is_stock_reset: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PresetEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub summary: &'static str,
    pub config: TuningConfig,
}

pub fn built_in_presets() -> Vec<PresetEntry> {
    vec![
        PresetEntry {
            id: "ps5_8gb_3x",
            name: "PS5 Visuals + 3x FG (8 GB)",
            subtitle: "Verified 8 GB RTX laptop profile",
            summary: "Series S memory profile, 30 fps base with smooth pacing, DLSS Ultra Quality + 0.6 RCAS sharpening, 3x DLSS frame generation, Reflex Boost, sharp 1-level-down textures, and pure-GPU PS5 visual upgrades.",
            config: TuningConfig::ps5_8gb_3x(),
        },
        PresetEntry {
            id: "balanced_8gb",
            name: "Balanced 8 GB (2x FG)",
            subtitle: "Lower latency, steadier headroom",
            summary: "Series S profile with DLSS Quality, 0.4 sharpening, 2x frame generation, Reflex On, 75% draw scale, and 50% traffic and crowd density.",
            config: TuningConfig::balanced_8gb(),
        },
        PresetEntry {
            id: "max_fps",
            name: "Max Performance (6-8 GB)",
            subtitle: "Aggressive VRAM and CPU relief",
            summary: "DLSS Performance, 2-levels-down textures, 50% draw scale, 10% density, and 2x frame generation for tight 6-8 GB GPUs or heavy city scenes.",
            config: TuningConfig::max_fps(),
        },
        PresetEntry {
            id: "fsr_clean",
            name: "AMD / FSR Clean (3x FG)",
            subtitle: "Vendor-neutral FSR upscaling & FG",
            summary: "FSR Ultra Quality with 0.5 RCAS sharpening, 3x FSR frame generation, clean post-processing, and PS5 visual upgrades without NVIDIA-only DLL hooks.",
            config: TuningConfig::fsr_clean(),
        },
        PresetEntry {
            id: "high_end_12gb",
            name: "High-End Quality (12 GB+)",
            subtitle: "Series X profile with full textures",
            summary: "Series X profile, 60 fps cap, DLSS Quality, 2x FG, full textures, 100% draw scale and world density, plus the PS5 visual upgrades.",
            config: TuningConfig::high_end_12gb(),
        },
        PresetEntry {
            id: "stock",
            name: "Stock Default",
            subtitle: "Clear managed tuning overrides",
            summary: "Removes OceanLauncher's managed launch flag overrides from options.json and resets matching settings.ini keys back to default/off.",
            config: TuningConfig::stock(),
        },
    ]
}

pub fn all_presets(custom: &TuningConfig) -> Vec<PresetEntry> {
    let mut list = built_in_presets();
    list.push(PresetEntry {
        id: "custom",
        name: "Custom",
        subtitle: "Saved in OceanLauncher config",
        summary: "Your editable tuning profile persisted in custom-preset.json. Changing any knob below branches into Custom automatically.",
        config: custom.clone(),
    });
    list
}

#[derive(Debug, Clone)]
pub struct ApplyOutcome {
    pub options_path: PathBuf,
    pub ini_updated: bool,
    pub ini_path: Option<PathBuf>,
}

pub fn game_settings_ini_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var("LOCALAPPDATA")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(|root| {
                PathBuf::from(root)
                    .join("larp")
                    .join("data")
                    .join("7952987A")
                    .join("settings.ini")
            })
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

pub fn custom_preset_path(local_root: &Path) -> PathBuf {
    local_root.join("custom-preset.json")
}

pub fn load_custom_preset(local_root: &Path) -> Option<TuningConfig> {
    let raw = fs::read_to_string(custom_preset_path(local_root)).ok()?;
    serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()
}

pub fn save_custom_preset(local_root: &Path, config: &TuningConfig) -> Result<(), ServiceError> {
    let text = serde_json::to_string_pretty(config).unwrap_or_else(|_| "{}".to_owned());
    store::atomic_write(&custom_preset_path(local_root), text.as_bytes())
}

pub fn load_or_seed_custom(
    local_root: &Path,
    settings: &Settings,
    port_id: Option<&str>,
) -> TuningConfig {
    if let Some(saved) = load_custom_preset(local_root) {
        return saved;
    }
    read_live_tuning(
        local_root,
        settings,
        port_id,
        game_settings_ini_path().as_deref(),
    )
}

/// Reads current values from a port's `options.json` and optional `settings.ini`,
/// falling back to `TuningConfig::ps5_8gb_3x()` for anything absent.
pub fn read_live_tuning(
    local_root: &Path,
    settings: &Settings,
    port_id: Option<&str>,
    ini_path: Option<&Path>,
) -> TuningConfig {
    let mut cfg = TuningConfig::ps5_8gb_3x();
    cfg.is_stock_reset = false;

    if let Some(pid) = port_id {
        let opts = store::load_options(local_root, settings, pid);
        let flag_on = |key: &str| match opts.get(key).and_then(Value::as_str) {
            Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes"),
            None => false,
        };
        let val_of = |key: &str| {
            opts.get(&format!("{key}:value"))
                .and_then(Value::as_str)
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
        };

        if opts.contains_key("VODKA_PROFILE") {
            cfg.console_profile = if flag_on("VODKA_PROFILE") { "s" } else { "x" }.to_owned();
        }
        if opts.contains_key("LARP_FRAME_RATE") {
            if let Some(v) = val_of("LARP_FRAME_RATE") {
                cfg.frame_rate = v.to_ascii_lowercase();
            } else if flag_on("LARP_FRAME_RATE") {
                cfg.frame_rate = "30".to_owned();
            }
        }
        if opts.contains_key("LARP_UPSCALER") {
            if !flag_on("LARP_UPSCALER") {
                cfg.upscaler = "off".to_owned();
            } else if let Some(v) = val_of("LARP_UPSCALER") {
                cfg.upscaler = v.to_ascii_lowercase();
            }
        }
        if let Some(v) = val_of("LARP_UPSCALER_SCALE") {
            cfg.upscaler_mode = v.to_ascii_lowercase();
        }
        if opts.contains_key("LARP_SHARPENING") {
            if !flag_on("LARP_SHARPENING") {
                cfg.sharpener = "off".to_owned();
                cfg.sharpening = "0.0".to_owned();
            } else if let Some(v) = val_of("LARP_SHARPENING") {
                cfg.sharpener = "rcas".to_owned();
                cfg.sharpening = v;
            }
        }
        if opts.contains_key("LARP_FRAME_GENERATOR") {
            if !flag_on("LARP_FRAME_GENERATOR") {
                cfg.frame_generator = "off".to_owned();
            } else if let Some(v) = val_of("LARP_FRAME_GENERATOR") {
                cfg.frame_generator = v.to_ascii_lowercase();
            }
        }
        if opts.contains_key("LARP_FRAME_GENERATION") {
            if !flag_on("LARP_FRAME_GENERATION") {
                cfg.frame_generation = "off".to_owned();
            } else if let Some(v) = val_of("LARP_FRAME_GENERATION") {
                cfg.frame_generation = v.to_ascii_lowercase();
            }
        }
        if opts.contains_key("LARP_MFG_UNLOCKER") {
            cfg.mfg_unlocker = flag_on("LARP_MFG_UNLOCKER");
        }
        if opts.contains_key("LARP_REFLEX") {
            if !flag_on("LARP_REFLEX") {
                cfg.reflex = "off".to_owned();
            } else if let Some(v) = val_of("LARP_REFLEX") {
                cfg.reflex = v.to_ascii_lowercase();
            } else {
                cfg.reflex = "boost".to_owned();
            }
        }
        if opts.contains_key("LARP_KEEP_DRAWN_PIPELINES") {
            cfg.keep_drawn_pipelines = flag_on("LARP_KEEP_DRAWN_PIPELINES");
        }
        if opts.contains_key("LARP_DS_TRIGGER_RUMBLE") {
            cfg.dualsense_triggers = flag_on("LARP_DS_TRIGGER_RUMBLE");
        }
    }

    if let Some(path) = ini_path
        && path.is_file()
        && let Ok(text) = fs::read_to_string(path)
    {
        let mut section = String::new();
        let mut high_hits = 0usize;
        for raw_line in text.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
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
            let val = v.trim().to_ascii_lowercase();
            if section == "picture" {
                match key.as_str() {
                    "frame_rate" => cfg.frame_rate = val,
                    "frame_pacing" => cfg.frame_pacing = val == "on" || val == "1",
                    "upscaler" => cfg.upscaler = val,
                    "upscaler_mode" => cfg.upscaler_mode = val,
                    "upscaler_sharpening" => cfg.sharpening = val,
                    "upscaler_sharpener" => cfg.sharpener = val,
                    "frame_generation" => cfg.frame_generation = val,
                    "frame_generator" => cfg.frame_generator = val,
                    "reflex" => cfg.reflex = val,
                    "texture_detail" => cfg.texture_detail = val,
                    "texture_sharpness" => cfg.texture_sharpness = val,
                    "anisotropic_filtering" => cfg.anisotropic_filtering = val == "on",
                    "full_reflections" => cfg.full_reflections = val == "on",
                    "draw_scale" => cfg.draw_scale = val,
                    "crowd_density" => cfg.crowd_density = val,
                    "traffic_density" => cfg.traffic_density = val,
                    "motion_blur" => {
                        if val == "off" {
                            cfg.clean_post_fx = true;
                        }
                    }
                    _ => {}
                }
            } else if section == "untested"
                && matches!(
                    (key.as_str(), val.as_str()),
                    ("lighting_quality", "high")
                        | ("volumetrics_quality", "high")
                        | ("water_quality", "high")
                        | ("tessellation", "high")
                        | ("reflection_quality", "high")
                )
            {
                high_hits += 1;
            }
        }
        cfg.ps5_visuals_pack = high_hits >= 3;
    }

    cfg
}

/// Applies managed tuning keys to an `options.json` object without touching unrelated keys.
pub fn apply_options_map(
    options: &mut Map<String, Value>,
    config: &TuningConfig,
    mfg_dll_path: Option<&Path>,
) {
    apply_options_for_port_inner(options, config, &[], None, mfg_dll_path);
}

/// Applies managed tuning keys tailored to a port's flags and runtime DLL folders.
pub fn apply_options_for_port(
    options: &mut Map<String, Value>,
    config: &TuningConfig,
    recipe_flags: &[ocean_core::recipe::FlagSpec],
    app_dir: Option<&Path>,
) {
    let mfg_candidate = app_dir.map(|d| d.join("mfg").join("MFGUnlocker.dll"));
    let mfg_dll = mfg_candidate
        .as_deref()
        .filter(|p| p.is_file());
    apply_options_for_port_inner(options, config, recipe_flags, app_dir, mfg_dll);
}

fn apply_options_for_port_inner(
    options: &mut Map<String, Value>,
    config: &TuningConfig,
    recipe_flags: &[ocean_core::recipe::FlagSpec],
    app_dir: Option<&Path>,
    mfg_dll_path: Option<&Path>,
) {
    if config.is_stock_reset {
        for key in MANAGED_OPTIONS_KEYS {
            options.remove(*key);
            options.remove(&format!("{key}:value"));
        }
        return;
    }

    let set_bool = |map: &mut Map<String, Value>, key: &str, on: bool| {
        map.insert(key.to_owned(), Value::String(if on { "1" } else { "0" }.to_owned()));
        map.remove(&format!("{key}:value"));
    };
    let set_val = |map: &mut Map<String, Value>, key: &str, enabled: bool, val: &str| {
        if enabled {
            map.insert(key.to_owned(), Value::String("1".to_owned()));
            map.insert(format!("{key}:value"), Value::String(val.to_owned()));
        } else {
            map.insert(key.to_owned(), Value::String("0".to_owned()));
            map.remove(&format!("{key}:value"));
        }
    };

    let has_flag = |key: &str| {
        recipe_flags
            .iter()
            .any(|f| f.key.trim().eq_ignore_ascii_case(key))
    };
    let is_larp_style = recipe_flags.is_empty()
        || recipe_flags.iter().any(|f| {
            let up = f.key.trim().to_ascii_uppercase();
            up.starts_with("LARP_") || up.starts_with("VODKA_")
        });

    if is_larp_style {
        let profile = if config.console_profile == "s" { "s" } else { "x" };
        set_val(options, "VODKA_PROFILE", config.console_profile == "s", profile);

        if config.frame_rate.eq_ignore_ascii_case("unlocked") {
            set_bool(options, "LARP_FRAME_RATE", false);
        } else {
            set_val(options, "LARP_FRAME_RATE", true, &config.frame_rate);
        }
        set_bool(options, "LARP_EVEN_PACING", config.frame_pacing);

        let tex_level = match config.texture_detail.to_ascii_lowercase().as_str() {
            "1 level down" => "1",
            "2 levels down" => "2",
            _ => "0",
        };
        set_val(options, "LARP_TEXTURE_DETAIL", tex_level != "0", tex_level);

        let upscaler_val = config.upscaler.to_ascii_lowercase();
        let upscaler_on = !matches!(upscaler_val.as_str(), "off" | "default" | "taau");
        set_val(options, "LARP_UPSCALER", upscaler_on, &upscaler_val);
        set_val(
            options,
            "LARP_UPSCALER_SCALE",
            upscaler_on,
            &config.upscaler_mode,
        );

        let sharp_on = config.sharpener != "off"
            && config.sharpening != "0"
            && config.sharpening != "0.0"
            && config.sharpening != "0.00";
        set_val(options, "LARP_SHARPENING", sharp_on, &config.sharpening);

        let fg_on = config.frame_generation != "off" && config.frame_generator != "off";
        set_val(
            options,
            "LARP_FRAME_GENERATOR",
            fg_on,
            &config.frame_generator,
        );
        set_val(
            options,
            "LARP_FRAME_GENERATION",
            fg_on,
            &config.frame_generation,
        );

        let needs_mfg = config.mfg_unlocker
            && fg_on
            && config.frame_generator == "dlss"
            && matches!(config.frame_generation.as_str(), "3x" | "4x");
        if needs_mfg {
            let val = mfg_dll_path
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "auto".to_owned());
            set_val(options, "LARP_MFG_UNLOCKER", true, &val);
        } else {
            set_bool(options, "LARP_MFG_UNLOCKER", false);
        }

        set_val(options, "LARP_REFLEX", config.reflex != "off", &config.reflex);
        set_bool(
            options,
            "LARP_KEEP_DRAWN_PIPELINES",
            config.keep_drawn_pipelines,
        );
        set_bool(
            options,
            "LARP_DS_TRIGGER_RUMBLE",
            config.dualsense_triggers,
        );
        if config.dualsense_triggers {
            options.insert(
                "LARP_HAPTICS_GAIN_DB".to_owned(),
                Value::String("0".to_owned()),
            );
        } else {
            options.remove("LARP_HAPTICS_GAIN_DB");
        }

        if let Some(dir) = app_dir.filter(|d| d.is_dir()) {
            let dlss_dir = dir.join("dlss");
            if dlss_dir.join("nvngx_dlss.dll").is_file() {
                set_val(options, "LARP_DLSS_PATH", true, &dlss_dir.to_string_lossy());
            }
            let fsr_dir = dir.join("fsr");
            if fsr_dir.join("amd_fidelityfx_loader_dx12.dll").is_file() {
                set_val(options, "LARP_FSR_PATH", true, &fsr_dir.to_string_lossy());
            }
            let xess_dir = dir.join("xess");
            if xess_dir.join("libxess.dll").is_file() {
                set_val(options, "LARP_XESS_PATH", true, &xess_dir.to_string_lossy());
            }
            let sl_dir = dir.join("streamline");
            if sl_dir.is_dir() {
                set_val(options, "LARP_STREAMLINE_DIR", true, &sl_dir.to_string_lossy());
            }
        }
    }

    // Translate tuning preset onto non-VODKA ports' flags when present.
    let console_token = if config.console_profile == "s" {
        "series-s"
    } else {
        "series-x"
    };
    for key in ["--console", "--set title.console={value}"] {
        if has_flag(key) {
            set_val(options, key, true, console_token);
        }
    }
    for key in ["--fps {value}", "MINIXS_FPS"] {
        if has_flag(key) {
            let fps = if config.frame_rate.eq_ignore_ascii_case("unlocked") {
                "120"
            } else {
                config.frame_rate.as_str()
            };
            set_val(options, key, true, fps);
        }
    }
    if has_flag("--dlss {value}") {
        if config.upscaler.eq_ignore_ascii_case("dlss") {
            let mode = match config.upscaler_mode.to_ascii_lowercase().as_str() {
                "ultra quality" | "quality" | "0.72" => "quality",
                "balanced" => "balanced",
                "performance" => "performance",
                "native" => "dlaa",
                _ => "quality",
            };
            set_val(options, "--dlss {value}", true, mode);
        } else {
            set_val(options, "--dlss {value}", true, "off");
        }
    }
    if has_flag("--framegen {value}") {
        let mult = match config.frame_generation.as_str() {
            "2x" => Some("2"),
            "3x" => Some("3"),
            "4x" => Some("4"),
            _ => None,
        };
        if let Some(m) = mult {
            set_val(options, "--framegen {value}", true, m);
        } else {
            set_val(options, "--framegen {value}", false, "0");
        }
    }
    if has_flag("--set display.upscaler={value}") {
        let up = match config.upscaler.to_ascii_lowercase().as_str() {
            "dlss" => "dlss",
            "fsr" => "fsr4",
            "xess" => "xess",
            _ => "off",
        };
        set_val(options, "--set display.upscaler={value}", up != "off", up);
    }
    if has_flag("--set display.upscaler_quality={value}") {
        let q = match config.upscaler_mode.to_ascii_lowercase().as_str() {
            "ultra quality" | "native" => "ultra_quality",
            "balanced" | "0.72" => "balanced",
            "performance" => "performance",
            _ => "quality",
        };
        set_val(options, "--set display.upscaler_quality={value}", true, q);
    }
    if has_flag("--set display.frame_generation={value}") {
        let fg = if config.frame_generation == "off" {
            "off"
        } else if config.frame_generator.eq_ignore_ascii_case("dlss") {
            "full"
        } else {
            "fsr"
        };
        set_val(options, "--set display.frame_generation={value}", fg != "off", fg);
    }
}

/// Builds the list of `(section, key, value)` updates to patch into `settings.ini`.
pub fn ini_updates_for(config: &TuningConfig) -> Vec<(&'static str, &'static str, String)> {
    let mut u = Vec::new();
    let push = |out: &mut Vec<(&'static str, &'static str, String)>,
                s: &'static str,
                k: &'static str,
                v: &str| {
        out.push((s, k, v.to_owned()));
    };

    if config.is_stock_reset {
        for (k, v) in [
            ("frame_rate", "30"),
            ("frame_pacing", "default"),
            ("upscaler", "off"),
            ("upscaler_mode", "quality"),
            ("upscaler_sharpening", "default"),
            ("upscaler_sharpener", "default"),
            ("frame_generation", "off"),
            ("frame_generator", "default"),
            ("reflex", "off"),
            ("texture_detail", "default"),
            ("texture_sharpness", "default"),
            ("anisotropic_filtering", "default"),
            ("full_reflections", "default"),
            ("draw_scale", "100%"),
            ("crowd_density", "100%"),
            ("traffic_density", "100%"),
            ("depth_of_field", "default"),
            ("vignette", "default"),
            ("aim_vignette", "default"),
            ("dark_edges", "default"),
            ("heat_haze", "default"),
            ("motion_blur", "default"),
            ("color_filter", "default"),
            ("rain_fix", "default"),
        ] {
            push(&mut u, "picture", k, v);
        }
        for (k, v) in PS5_VISUALS_RESET_KEYS {
            push(&mut u, "untested", k, v);
        }
        return u;
    }

    let ini_fps = match config.frame_rate.to_ascii_lowercase().as_str() {
        "20" | "30" | "40" | "60" | "120" => config.frame_rate.as_str(),
        _ => "default",
    };
    push(&mut u, "picture", "frame_rate", ini_fps);
    push(
        &mut u,
        "picture",
        "frame_pacing",
        if config.frame_pacing { "on" } else { "off" },
    );
    let ini_upscaler = match config.upscaler.to_ascii_lowercase().as_str() {
        "off" | "dlss" | "fsr" | "xess" => config.upscaler.as_str(),
        _ => "default",
    };
    push(&mut u, "picture", "upscaler", ini_upscaler);
    let ini_upscale_mode = match config.upscaler_mode.to_ascii_lowercase().as_str() {
        "native" | "ultra quality" | "quality" | "balanced" | "performance"
        | "ultra performance" => config.upscaler_mode.as_str(),
        "0.72" => "quality",
        _ => "default",
    };
    push(&mut u, "picture", "upscaler_mode", ini_upscale_mode);
    let ini_sharp = match config.sharpening.trim() {
        "0" | "0.0" | "0.00" => "off",
        other => other,
    };
    push(&mut u, "picture", "upscaler_sharpening", ini_sharp);
    let ini_sharpener = if config.sharpener.eq_ignore_ascii_case("off") || ini_sharp == "off" {
        "default"
    } else {
        config.sharpener.as_str()
    };
    push(&mut u, "picture", "upscaler_sharpener", ini_sharpener);
    push(
        &mut u,
        "picture",
        "frame_generation",
        &config.frame_generation,
    );
    let ini_fg_engine = match config.frame_generator.to_ascii_lowercase().as_str() {
        "dlss" | "fsr" | "xess" => config.frame_generator.as_str(),
        _ => "default",
    };
    push(&mut u, "picture", "frame_generator", ini_fg_engine);
    push(&mut u, "picture", "reflex", &config.reflex);
    push(
        &mut u,
        "picture",
        "texture_detail",
        &config.texture_detail,
    );
    push(
        &mut u,
        "picture",
        "texture_sharpness",
        &config.texture_sharpness,
    );
    push(
        &mut u,
        "picture",
        "anisotropic_filtering",
        if config.anisotropic_filtering {
            "on"
        } else {
            "off"
        },
    );
    push(
        &mut u,
        "picture",
        "full_reflections",
        if config.full_reflections { "on" } else { "off" },
    );
    push(&mut u, "picture", "draw_scale", &config.draw_scale);
    push(&mut u, "picture", "crowd_density", &config.crowd_density);
    push(
        &mut u,
        "picture",
        "traffic_density",
        &config.traffic_density,
    );

    if config.clean_post_fx {
        for (k, v) in [
            ("depth_of_field", "off"),
            ("vignette", "off"),
            ("aim_vignette", "off"),
            ("dark_edges", "on"),
            ("heat_haze", "off"),
            ("motion_blur", "off"),
            ("color_filter", "25%"),
            ("rain_fix", "on"),
        ] {
            push(&mut u, "picture", k, v);
        }
    }

    let visuals = if config.ps5_visuals_pack {
        PS5_VISUALS_HIGH_KEYS
    } else {
        PS5_VISUALS_RESET_KEYS
    };
    for (k, v) in visuals {
        push(&mut u, "untested", k, v);
    }

    u
}

/// Comment- and line-ending-preserving INI updater.
/// Updates existing keys in their matching `[section]`, appends missing keys at the
/// end of the matching `[section]`, and appends any absent `[section]` at EOF.
pub fn patch_ini_text(existing: &str, updates: &[(&str, &str, &str)]) -> String {
    let eol = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let trailing_newline = existing.ends_with('\n');
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let mut applied = vec![false; updates.len()];

    // Pass 1: update existing keys in place while preserving spacing around '='.
    let mut current_section = String::new();
    for line in &mut lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            current_section = rest.trim().to_ascii_lowercase();
            continue;
        }
        let Some(eq_pos) = line.find('=') else {
            continue;
        };
        let key_part = &line[..eq_pos];
        let val_part = &line[eq_pos + 1..];
        let key_lower = key_part.trim().to_ascii_lowercase();

        for (idx, (sec, key, new_val)) in updates.iter().enumerate() {
            if !applied[idx]
                && sec.eq_ignore_ascii_case(&current_section)
                && key.eq_ignore_ascii_case(&key_lower)
            {
                let leading_ws_len = val_part.len() - val_part.trim_start().len();
                let leading_ws = &val_part[..leading_ws_len];
                *line = format!("{key_part}={leading_ws}{new_val}");
                applied[idx] = true;
                break;
            }
        }
    }

    // Pass 2: insert missing keys at the end of existing sections.
    let mut missing_by_section: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for (idx, (sec, key, new_val)) in updates.iter().enumerate() {
        if applied[idx] {
            continue;
        }
        let sec_lower = sec.to_ascii_lowercase();
        if let Some((_, items)) = missing_by_section
            .iter_mut()
            .find(|(name, _)| name == &sec_lower)
        {
            items.push(((*key).to_owned(), (*new_val).to_owned()));
        } else {
            missing_by_section.push((sec_lower, vec![((*key).to_owned(), (*new_val).to_owned())]));
        }
    }

    for (sec_name, items) in missing_by_section {
        let mut sec_start: Option<usize> = None;
        let mut sec_end: Option<usize> = None;
        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                if sec_start.is_some() {
                    sec_end = Some(i);
                    break;
                }
                if rest.trim().eq_ignore_ascii_case(&sec_name) {
                    sec_start = Some(i);
                }
            }
        }
        let new_lines: Vec<String> = items.into_iter().map(|(k, v)| format!("{k}={v}")).collect();
        if sec_start.is_some() {
            let mut insert_at = sec_end.unwrap_or(lines.len());
            while insert_at > 0 && lines[insert_at - 1].trim().is_empty() {
                insert_at -= 1;
            }
            for (offset, nl) in new_lines.into_iter().enumerate() {
                lines.insert(insert_at + offset, nl);
            }
        } else {
            if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[{sec_name}]"));
            lines.extend(new_lines);
        }
    }

    let mut out = lines.join(eol);
    if trailing_newline || existing.is_empty() {
        out.push_str(eol);
    }
    out
}

pub fn apply_preset_with_ini(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    config: &TuningConfig,
    ini_path: Option<&Path>,
) -> Result<ApplyOutcome, ServiceError> {
    apply_preset_with_flags_and_ini(local_root, settings, port_id, config, &[], ini_path)
}

pub fn apply_preset_for_port(
    local_root: &Path,
    settings: &Settings,
    catalog: &crate::catalog::Catalog,
    port_id: &str,
    config: &TuningConfig,
) -> Result<ApplyOutcome, ServiceError> {
    let recipe = store::recipe_for_id(catalog, port_id);
    let flags = store::effective_flags(local_root, settings, port_id, recipe.as_ref());
    apply_preset_with_flags_and_ini(
        local_root,
        settings,
        port_id,
        config,
        &flags,
        game_settings_ini_path().as_deref(),
    )
}

pub fn apply_preset_with_flags_and_ini(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    config: &TuningConfig,
    recipe_flags: &[ocean_core::recipe::FlagSpec],
    ini_path: Option<&Path>,
) -> Result<ApplyOutcome, ServiceError> {
    let mut options = store::load_options(local_root, settings, port_id);
    let app_dir = store::app_dir(local_root, settings, port_id);
    let app_opt = app_dir.is_dir().then_some(app_dir.as_path());
    apply_options_for_port(&mut options, config, recipe_flags, app_opt);
    store::save_options(local_root, settings, port_id, &options)?;
    store::sync_port_flags_json(local_root, settings, port_id, &options);
    let options_path = store::port_dir(local_root, settings, port_id).join("options.json");

    let mut ini_updated = false;
    let mut out_ini_path = None;
    if config.sync_game_ini
        && let Some(path) = ini_path
        && path.is_file()
    {
        let existing = fs::read_to_string(path).map_err(|source| ServiceError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let backup = path.with_extension("ini.bak");
        if !backup.exists() {
            let _ = fs::write(&backup, existing.as_bytes());
        }
        let owned_updates = ini_updates_for(config);
        let borrowed: Vec<(&str, &str, &str)> = owned_updates
            .iter()
            .map(|(s, k, v)| (*s, *k, v.as_str()))
            .collect();
        let patched = patch_ini_text(&existing, &borrowed);
        store::atomic_write(path, patched.as_bytes())?;
        ini_updated = true;
        out_ini_path = Some(path.to_path_buf());
    }

    Ok(ApplyOutcome {
        options_path,
        ini_updated,
        ini_path: out_ini_path,
    })
}

pub fn apply_preset(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    config: &TuningConfig,
) -> Result<ApplyOutcome, ServiceError> {
    apply_preset_with_ini(
        local_root,
        settings,
        port_id,
        config,
        game_settings_ini_path().as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("ocean-presets-{name}-{nanos}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn patch_ini_preserves_comments_and_updates_sections() {
        let src = "; header comment\r\n[picture]\r\n# keep this note\r\nframe_rate = 60\r\nupscaler=fsr\r\n\r\n[audio]\r\nvolume = 80\r\n";
        let patched = patch_ini_text(
            src,
            &[
                ("picture", "frame_rate", "30"),
                ("picture", "upscaler_sharpening", "0.6"),
                ("untested", "water_quality", "high"),
            ],
        );
        assert!(patched.contains("; header comment\r\n"));
        assert!(patched.contains("# keep this note\r\n"));
        assert!(patched.contains("frame_rate = 30\r\n"));
        assert!(patched.contains("upscaler=fsr\r\n"));
        assert!(patched.contains("upscaler_sharpening=0.6\r\n"));
        assert!(patched.contains("volume = 80\r\n"));
        assert!(patched.contains("[untested]\r\nwater_quality=high\r\n"));
    }

    #[test]
    fn ps5_preset_writes_expected_options_and_preserves_unrelated_keys() {
        let mut opts = Map::new();
        opts.insert(
            "LARP_DLSS_PATH".to_owned(),
            Value::String("D:\\ports\\vodka\\app\\dlss".to_owned()),
        );
        opts.insert("LARP_DLSS_PRESET".to_owned(), Value::String("K".to_owned()));

        let dll = Path::new("D:\\ports\\vodka\\app\\mfg\\MFGUnlocker.dll");
        apply_options_map(&mut opts, &TuningConfig::ps5_8gb_3x(), Some(dll));

        assert_eq!(opts.get("VODKA_PROFILE").and_then(Value::as_str), Some("1"));
        assert_eq!(
            opts.get("LARP_UPSCALER:value").and_then(Value::as_str),
            Some("dlss")
        );
        assert_eq!(
            opts.get("LARP_UPSCALER_SCALE:value")
                .and_then(Value::as_str),
            Some("ultra quality")
        );
        assert_eq!(
            opts.get("LARP_FRAME_GENERATION:value")
                .and_then(Value::as_str),
            Some("3x")
        );
        assert_eq!(
            opts.get("LARP_SHARPENING:value").and_then(Value::as_str),
            Some("0.6")
        );
        assert_eq!(
            opts.get("LARP_MFG_UNLOCKER:value").and_then(Value::as_str),
            Some("D:\\ports\\vodka\\app\\mfg\\MFGUnlocker.dll")
        );
        assert_eq!(
            opts.get("LARP_DLSS_PATH").and_then(Value::as_str),
            Some("D:\\ports\\vodka\\app\\dlss")
        );
        assert_eq!(
            opts.get("LARP_DLSS_PRESET").and_then(Value::as_str),
            Some("K")
        );
    }

    #[test]
    fn stock_preset_clears_managed_keys_without_removing_dlss_path() {
        let mut opts = Map::new();
        opts.insert("LARP_DLSS_PATH".to_owned(), Value::String("keep".to_owned()));
        apply_options_map(&mut opts, &TuningConfig::ps5_8gb_3x(), None);
        apply_options_map(&mut opts, &TuningConfig::stock(), None);

        assert!(!opts.contains_key("VODKA_PROFILE"));
        assert!(!opts.contains_key("LARP_UPSCALER"));
        assert!(!opts.contains_key("LARP_UPSCALER:value"));
        assert!(!opts.contains_key("LARP_FRAME_GENERATION"));
        assert_eq!(
            opts.get("LARP_DLSS_PATH").and_then(Value::as_str),
            Some("keep")
        );
    }

    #[test]
    fn custom_preset_round_trips_and_imports_live_ini() {
        let root = temp_dir("roundtrip");
        let ports_root = root.join("ports");
        let vodka_dir = ports_root.join("vodka");
        fs::create_dir_all(&vodka_dir).unwrap();

        let mut settings = Settings::default();
        settings.set("workspaceRoot", Value::String(ports_root.to_string_lossy().into_owned()));

        let ini_path = root.join("settings.ini");
        fs::write(
            &ini_path,
            "[picture]\nframe_rate=30\nupscaler=fsr\nupscaler_mode=quality\ndraw_scale=75%\ncrowd_density=50%\n",
        )
        .unwrap();

        let mut custom = TuningConfig::balanced_8gb();
        custom.sharpening = "0.8".to_owned();
        save_custom_preset(&root, &custom).unwrap();
        let loaded = load_custom_preset(&root).unwrap();
        assert_eq!(loaded, custom);

        let outcome = apply_preset_with_ini(&root, &settings, "vodka", &custom, Some(&ini_path))
            .unwrap();
        assert!(outcome.ini_updated);
        assert!(ini_path.with_extension("ini.bak").is_file());

        let live = read_live_tuning(&root, &settings, Some("vodka"), Some(&ini_path));
        assert_eq!(live.upscaler, "dlss");
        assert_eq!(live.upscaler_mode, "quality");
        assert_eq!(live.sharpening, "0.8");
        assert_eq!(live.draw_scale, "75%");
        assert_eq!(live.crowd_density, "50%");

        let _ = fs::remove_dir_all(&root);
    }
}

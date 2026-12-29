//! SETTINGS — 1:1 recreation of the actual GTA VI Settings screen:
//! frosted Vice-plum blur, 1px hairline list, solid pure-white 0px active bar,
//! right-aligned Off/On pill toggles & `< >` steppers, floating right description.
//!
//! Includes two sub-sections:
//! - PRESETS & TUNING: curated hardware presets + live-editable Custom profile
//! - LAUNCHER: paths, wallpaper, telemetry, backups, motion, and toolchain checks

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};
use ocean_services::presets::{self, TuningConfig};
use serde_json::json;

use super::super::app::OceanApp;
use super::super::state::SettingsSection;
use super::super::widgets;

struct SettingDef {
    id: &'static str,
    label: &'static str,
    title: &'static str,
    desc: &'static str,
}

const PRESET_ITEMS: [SettingDef; 15] = [
    SettingDef {
        id: "preset",
        label: "Tuning Preset",
        title: "TUNING PRESET",
        desc: "Select a curated profile or Custom. Press Left/Right to cycle presets, then press Apply or A to write options.json (and settings.ini when sync is enabled).",
    },
    SettingDef {
        id: "console_profile",
        label: "Console Profile",
        title: "CONSOLE PROFILE",
        desc: "Series S uses less VRAM and system memory, making it the safer baseline on 8-12 GB cards. Series X unlocks higher budgets for 12 GB+ GPUs.",
    },
    SettingDef {
        id: "frame_rate",
        label: "Frame Rate Cap",
        title: "BASE FRAME RATE CAP",
        desc: "Target real FPS before frame generation. 30 fps base paired with 3x FG yields smooth 90 Hz motion with the steadiest frame times on 8 GB laptops.",
    },
    SettingDef {
        id: "frame_pacing",
        label: "Frame Pacing",
        title: "SMOOTH FRAME PACING",
        desc: "Enables the port's pacing gate inside settings.ini to keep frame delivery intervals even and prevent micro-stutter.",
    },
    SettingDef {
        id: "upscaler",
        label: "Upscaler",
        title: "UPSCALER",
        desc: "Chooses the temporal upscaler written to both launch flags and settings.ini. DLSS fits RTX GPUs; FSR works across all cards.",
    },
    SettingDef {
        id: "upscaler_mode",
        label: "Upscale Mode",
        title: "UPSCALE QUALITY",
        desc: "Controls internal render resolution ratio. Ultra Quality gives the cleanest image; Scale 0.72 and Balanced trade a touch of sharpness for VRAM headroom.",
    },
    SettingDef {
        id: "sharpening",
        label: "Sharpening (RCAS)",
        title: "RCAS SHARPENING",
        desc: "Applies AMD RCAS sharpening after upscaling to recover crisp texture detail without shimmer. 0.60 matches your tuned 8 GB RTX profile.",
    },
    SettingDef {
        id: "frame_generation",
        label: "Frame Generation",
        title: "FRAME GENERATION",
        desc: "Multiplies base frames for smoother camera motion. 3x and 4x on RTX 30/40/50 cards work with MFG Unlocker enabled below.",
    },
    SettingDef {
        id: "frame_generator",
        label: "Frame Gen Engine",
        title: "FRAME GEN ENGINE",
        desc: "Selects DLSS or FSR frame generation backend. Switch to FSR if you experience motion wobble or artifacting on DLSS FG.",
    },
    SettingDef {
        id: "mfg_unlocker",
        label: "MFG Unlocker (3x/4x)",
        title: "MULTI-FRAME GEN UNLOCKER",
        desc: "Points LARP_MFG_UNLOCKER at the active port's app/mfg/MFGUnlocker.dll (or auto if absent) so 3x and 4x DLSS frame generation can run.",
    },
    SettingDef {
        id: "reflex",
        label: "NVIDIA Reflex",
        title: "NVIDIA REFLEX",
        desc: "Reduces render queue latency when frame generation is active. Boost keeps GPU clocks up for snappier camera and steering response.",
    },
    SettingDef {
        id: "texture_detail",
        label: "Texture Detail",
        title: "TEXTURE DETAIL",
        desc: "1 Level Down trims VRAM pressure significantly on 8 GB GPUs while pairing cleanly with Sharp texture filtering and anisotropic filtering.",
    },
    SettingDef {
        id: "density_pack",
        label: "Draw & Density",
        title: "DRAW SCALE & WORLD DENSITY",
        desc: "Bundled preset for draw_scale, crowd_density, and traffic_density in settings.ini. Tuned 8 GB (60/25%) eases CPU hitches in heavy city streets.",
    },
    SettingDef {
        id: "ps5_visuals_pack",
        label: "PS5 Visuals Pack",
        title: "PS5 VISUALS PACK",
        desc: "Upgrades 24+ GPU-side quality knobs (lighting, volumetrics, water, tessellation, POM, particles, decals, trees, ped & weapon textures) while keeping heavy shadows, GI, BVH, and RT at default.",
    },
    SettingDef {
        id: "sync_game_ini",
        label: "Sync Game settings.ini",
        title: "SYNC GAME SETTINGS.INI",
        desc: "When enabled, applying a preset also updates %LOCALAPPDATA%\\larp\\data\\7952987A\\settings.ini safely, keeping all comments intact and writing a .ini.bak backup first.",
    },
];

const LAUNCHER_ITEMS: [SettingDef; 9] = [
    SettingDef {
        id: "game_folder",
        label: "Game Folder",
        title: "GTA VI GAME FOLDER",
        desc: "Points OceanLauncher at your extracted GTA VI game directory.",
    },
    SettingDef {
        id: "wallpaper",
        label: "Wallpaper",
        title: "BACKGROUND WALLPAPER",
        desc: "Cycles through the official HD GTA VI artworks shown on the front screen and blurred behind every menu.",
    },
    SettingDef {
        id: "showConsole",
        label: "Live Console on Launch",
        title: "LIVE CONSOLE ON LAUNCH",
        desc: "Automatically opens the live FPS, VRAM, CPU and log stream view whenever a game port starts.",
    },
    SettingDef {
        id: "sessionReports",
        label: "Record Session Reports",
        title: "RECORD SESSION REPORTS",
        desc: "Captures frame pacing, 1% lows, CPU, RAM and VRAM telemetry after each play session inside the Sessions tab.",
    },
    SettingDef {
        id: "autoSaveBefore",
        label: "Auto-Backup Before Launch",
        title: "AUTO-BACKUP BEFORE LAUNCH",
        desc: "Creates a safety snapshot of your active save directory before launching the game.",
    },
    SettingDef {
        id: "autoSaveAfter",
        label: "Auto-Backup After Exit",
        title: "AUTO-BACKUP AFTER EXIT",
        desc: "Takes a second snapshot automatically after the game closes.",
    },
    SettingDef {
        id: "checkOnStart",
        label: "Check Updates on Start",
        title: "CHECK UPDATES ON START",
        desc: "Refreshes PortWatch compatibility scores and metadata in the background when OceanLauncher opens.",
    },
    SettingDef {
        id: "reduceMotion",
        label: "Reduce Motion",
        title: "REDUCE MOTION",
        desc: "Disables cross-fade and blur transitions for instant snapping between menus.",
    },
    SettingDef {
        id: "deps",
        label: "Toolchain & Runtimes",
        title: "TOOLCHAIN & RUNTIMES",
        desc: "Checks Git, Rust, Visual C++ Runtime and DirectX Shader Compiler availability on this PC. Press Enter or R to re-check.",
    },
];

const FRAME_RATES: &[&str] = &["20", "30", "40", "60", "120"];
const UPSCALERS: &[&str] = &["dlss", "fsr", "xess", "default", "off"];
const UPSCALE_MODES: &[&str] = &[
    "ultra quality",
    "quality",
    "0.72",
    "balanced",
    "performance",
    "native",
];
const SHARPENING_STEPS: &[&str] = &["0.0", "0.2", "0.4", "0.5", "0.6", "0.8"];
const FG_MODES: &[&str] = &["off", "2x", "3x", "4x"];
const FG_ENGINES: &[&str] = &["dlss", "fsr", "off"];
const REFLEX_MODES: &[&str] = &["off", "on", "boost"];
const TEXTURE_MODES: &[&str] = &["full", "1 level down", "2 levels down"];
const DENSITY_TIERS: &[(&str, &str, &str, &str)] = &[
    ("Low (50/10%)", "50%", "10%", "10%"),
    ("Tuned 8 GB (60/25%)", "60%", "25%", "25%"),
    ("Balanced (75/50%)", "75%", "50%", "50%"),
    ("Full (100%)", "100%", "100%", "100%"),
];

fn step_slice(values: &[&str], current: &str, delta: isize) -> String {
    let idx = values
        .iter()
        .position(|v| v.eq_ignore_ascii_case(current))
        .unwrap_or(0);
    let next = (idx as isize + delta).rem_euclid(values.len() as isize) as usize;
    values[next].to_owned()
}

fn slice_counter(values: &[&str], current: &str) -> String {
    let idx = values
        .iter()
        .position(|v| v.eq_ignore_ascii_case(current))
        .unwrap_or(0);
    format!("{} / {}", idx + 1, values.len())
}

fn density_index(cfg: &TuningConfig) -> usize {
    DENSITY_TIERS
        .iter()
        .position(|(_, draw, crowd, _)| *draw == cfg.draw_scale && *crowd == cfg.crowd_density)
        .unwrap_or(1)
}

fn upscaler_label(v: &str) -> &'static str {
    match v.to_ascii_lowercase().as_str() {
        "dlss" => "DLSS",
        "fsr" => "FSR",
        "xess" => "XeSS",
        "default" | "taau" => "Default (TAAU)",
        _ => "Off",
    }
}

fn upscale_mode_label(v: &str) -> String {
    match v.to_ascii_lowercase().as_str() {
        "ultra quality" => "Ultra Quality".to_owned(),
        "quality" => "Quality".to_owned(),
        "0.72" => "Scale 0.72".to_owned(),
        "balanced" => "Balanced".to_owned(),
        "performance" => "Performance".to_owned(),
        "native" => "Native".to_owned(),
        other => other.to_owned(),
    }
}

fn frame_rate_label(v: &str) -> String {
    match v.to_ascii_lowercase().as_str() {
        "unlocked" => "Unlocked".to_owned(),
        other => format!("{other} fps"),
    }
}

fn sharpening_label(cfg: &TuningConfig) -> String {
    if cfg.sharpener.eq_ignore_ascii_case("off")
        || matches!(cfg.sharpening.as_str(), "0" | "0.0" | "0.00")
    {
        "Off".to_owned()
    } else {
        cfg.sharpening.clone()
    }
}

fn reflex_label(v: &str) -> &'static str {
    match v.to_ascii_lowercase().as_str() {
        "boost" => "Boost",
        "on" => "On",
        _ => "Off",
    }
}

fn texture_label(v: &str) -> &'static str {
    match v.to_ascii_lowercase().as_str() {
        "full" => "Full",
        "1 level down" => "1 Level Down",
        "2 levels down" => "2 Levels Down",
        _ => "Default",
    }
}

fn active_items(section: SettingsSection) -> &'static [SettingDef] {
    match section {
        SettingsSection::Presets => &PRESET_ITEMS,
        SettingsSection::Launcher => &LAUNCHER_ITEMS,
    }
}

pub fn handle_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    let items = active_items(app.settings_section);
    match key {
        "tab" => {
            app.settings_section = match app.settings_section {
                SettingsSection::Presets => SettingsSection::Launcher,
                SettingsSection::Launcher => SettingsSection::Presets,
            };
            app.settings_row_idx = 0;
            app.settings_scroll.scroll_to_item(0);
            cx.notify();
        }
        "a" if app.settings_section == SettingsSection::Presets => {
            app.apply_active_preset(cx);
        }
        "up" => {
            app.settings_row_idx = app.settings_row_idx.saturating_sub(1);
            app.settings_scroll.scroll_to_item(app.settings_row_idx);
            cx.notify();
        }
        "down" => {
            app.settings_row_idx = (app.settings_row_idx + 1).min(items.len() - 1);
            app.settings_scroll.scroll_to_item(app.settings_row_idx);
            cx.notify();
        }
        "left" => {
            let item = &items[app.settings_row_idx.min(items.len() - 1)];
            activate_item(app, item.id, -1, cx);
        }
        "right" | "enter" => {
            let item = &items[app.settings_row_idx.min(items.len() - 1)];
            activate_item(app, item.id, 1, cx);
        }
        _ => {}
    }
}

fn activate_item(app: &mut OceanApp, id: &str, delta: isize, cx: &mut Context<OceanApp>) {
    match id {
        // --- Preset & Tuning items ---
        "preset" => {
            let all = presets::all_presets(&app.custom_preset);
            let cur = all
                .iter()
                .position(|p| p.id == app.active_preset_id)
                .unwrap_or(0);
            let next = (cur as isize + delta).rem_euclid(all.len() as isize) as usize;
            let next_id = all[next].id;
            app.select_preset(next_id, cx);
        }
        "console_profile" => {
            app.mutate_custom_preset(
                |cfg| {
                    cfg.console_profile = if cfg.console_profile == "s" { "x" } else { "s" }.to_owned();
                },
                cx,
            );
        }
        "frame_rate" => {
            app.mutate_custom_preset(
                |cfg| cfg.frame_rate = step_slice(FRAME_RATES, &cfg.frame_rate, delta),
                cx,
            );
        }
        "frame_pacing" => {
            app.mutate_custom_preset(|cfg| cfg.frame_pacing = !cfg.frame_pacing, cx);
        }
        "upscaler" => {
            app.mutate_custom_preset(
                |cfg| cfg.upscaler = step_slice(UPSCALERS, &cfg.upscaler, delta),
                cx,
            );
        }
        "upscaler_mode" => {
            app.mutate_custom_preset(
                |cfg| cfg.upscaler_mode = step_slice(UPSCALE_MODES, &cfg.upscaler_mode, delta),
                cx,
            );
        }
        "sharpening" => {
            app.mutate_custom_preset(
                |cfg| {
                    let next = step_slice(SHARPENING_STEPS, &cfg.sharpening, delta);
                    cfg.sharpener = if next == "0.0" { "off" } else { "rcas" }.to_owned();
                    cfg.sharpening = next;
                },
                cx,
            );
        }
        "frame_generation" => {
            app.mutate_custom_preset(
                |cfg| {
                    cfg.frame_generation = step_slice(FG_MODES, &cfg.frame_generation, delta);
                    if cfg.frame_generation != "off" && cfg.frame_generator == "off" {
                        cfg.frame_generator = "dlss".to_owned();
                    }
                },
                cx,
            );
        }
        "frame_generator" => {
            app.mutate_custom_preset(
                |cfg| cfg.frame_generator = step_slice(FG_ENGINES, &cfg.frame_generator, delta),
                cx,
            );
        }
        "mfg_unlocker" => {
            app.mutate_custom_preset(|cfg| cfg.mfg_unlocker = !cfg.mfg_unlocker, cx);
        }
        "reflex" => {
            app.mutate_custom_preset(
                |cfg| cfg.reflex = step_slice(REFLEX_MODES, &cfg.reflex, delta),
                cx,
            );
        }
        "texture_detail" => {
            app.mutate_custom_preset(
                |cfg| cfg.texture_detail = step_slice(TEXTURE_MODES, &cfg.texture_detail, delta),
                cx,
            );
        }
        "density_pack" => {
            app.mutate_custom_preset(
                |cfg| {
                    let cur = density_index(cfg);
                    let next =
                        (cur as isize + delta).rem_euclid(DENSITY_TIERS.len() as isize) as usize;
                    let (_, draw, crowd, traffic) = DENSITY_TIERS[next];
                    cfg.draw_scale = draw.to_owned();
                    cfg.crowd_density = crowd.to_owned();
                    cfg.traffic_density = traffic.to_owned();
                },
                cx,
            );
        }
        "ps5_visuals_pack" => {
            app.mutate_custom_preset(|cfg| cfg.ps5_visuals_pack = !cfg.ps5_visuals_pack, cx);
        }
        "sync_game_ini" => {
            app.mutate_custom_preset(|cfg| cfg.sync_game_ini = !cfg.sync_game_ini, cx);
        }

        // --- Launcher items ---
        "game_folder" => app.pick_game_folder(cx),
        "wallpaper" => app.cycle_wallpaper_delta(delta, cx),
        "deps" => app.check_deps(cx),
        "showConsole" => {
            let v = app.snapshot.settings.boolean("showConsole", true);
            app.save_setting("showConsole", json!(!v), cx);
        }
        "sessionReports" => {
            let v = app.snapshot.settings.boolean("sessionReports", true);
            app.save_setting("sessionReports", json!(!v), cx);
        }
        "autoSaveBefore" => {
            let v = app.snapshot.settings.boolean("autoSaveBefore", true);
            app.save_setting("autoSaveBefore", json!(!v), cx);
        }
        "autoSaveAfter" => {
            let v = app.snapshot.settings.boolean("autoSaveAfter", false);
            app.save_setting("autoSaveAfter", json!(!v), cx);
        }
        "checkOnStart" => {
            let v = app.snapshot.settings.boolean("checkOnStart", true);
            app.save_setting("checkOnStart", json!(!v), cx);
        }
        "reduceMotion" => {
            let v = app.snapshot.settings.reduce_motion();
            cx.set_reduce_motion(!v);
            app.save_setting("reduceMotion", json!(!v), cx);
        }
        _ => {}
    }
}

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let items = active_items(app.settings_section);
    let sel_idx = app.settings_row_idx.min(items.len() - 1);
    let active_item = &items[sel_idx];

    let all_presets = presets::all_presets(&app.custom_preset);
    let preset_pos = all_presets
        .iter()
        .position(|p| p.id == app.active_preset_id)
        .unwrap_or(0);
    let active_preset = &all_presets[preset_pos];
    let cfg = &active_preset.config;

    let rows: Vec<AnyElement> = match app.settings_section {
        SettingsSection::Presets => render_preset_rows(app, items, sel_idx, &all_presets, preset_pos, cfg, cx),
        SettingsSection::Launcher => render_launcher_rows(app, items, sel_idx, cx),
    };

    let right = match app.settings_section {
        SettingsSection::Presets => render_preset_detail(app, active_item, active_preset, cfg, cx),
        SettingsSection::Launcher => render_launcher_detail(app, active_item, cx),
    };

    let sub_tabs = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pb(px(4.0))
        .child(
            widgets::gta_tab(
                "set-sub-presets",
                "PRESETS & TUNING",
                app.settings_section == SettingsSection::Presets,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_section = SettingsSection::Presets;
                this.settings_row_idx = 0;
                this.settings_scroll.scroll_to_item(0);
                cx.notify();
            })),
        )
        .child(
            widgets::gta_tab(
                "set-sub-launcher",
                "LAUNCHER",
                app.settings_section == SettingsSection::Launcher,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_section = SettingsSection::Launcher;
                this.settings_row_idx = 0;
                this.settings_scroll.scroll_to_item(0);
                cx.notify();
            })),
        );

    div()
        .w_full()
        .max_w(px(1380.0))
        .h_full()
        .px(px(48.0))
        .pt(px(16.0))
        .flex()
        .gap(px(56.0))
        .child(
            div()
                .w(px(490.0))
                .min_w(px(360.0))
                .max_w(px(530.0))
                .flex_shrink_0()
                .h_full()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(sub_tabs)
                .child(
                    div()
                        .id("settings-scroll")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .track_scroll(&app.settings_scroll)
                        .children(rows),
                )
                .child(widgets::gta_counter(sel_idx + 1, items.len())),
        )
        .child(right)
        .into_any_element()
}

fn render_preset_rows(
    _app: &OceanApp,
    items: &[SettingDef],
    sel_idx: usize,
    all_presets: &[presets::PresetEntry],
    preset_pos: usize,
    cfg: &TuningConfig,
    cx: &mut Context<OceanApp>,
) -> Vec<AnyElement> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let selected = i == sel_idx;
            let id = item.id;
            let row = match id {
                "preset" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(all_presets[preset_pos].name.to_owned()),
                    Some(format!("{} / {}", preset_pos + 1, all_presets.len())),
                    true,
                    None,
                    selected,
                ),
                "console_profile" => {
                    let is_s = cfg.console_profile == "s";
                    widgets::gta_list_row(
                        format!("set-{id}"),
                        item.label,
                        Some(if is_s { "Series S" } else { "Series X" }.to_owned()),
                        Some(if is_s { "1 / 2" } else { "2 / 2" }.to_owned()),
                        true,
                        None,
                        selected,
                    )
                }
                "frame_rate" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(frame_rate_label(&cfg.frame_rate)),
                    Some(slice_counter(FRAME_RATES, &cfg.frame_rate)),
                    true,
                    None,
                    selected,
                ),
                "frame_pacing" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(cfg.frame_pacing),
                    selected,
                ),
                "upscaler" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(upscaler_label(&cfg.upscaler).to_owned()),
                    Some(slice_counter(UPSCALERS, &cfg.upscaler)),
                    true,
                    None,
                    selected,
                ),
                "upscaler_mode" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(upscale_mode_label(&cfg.upscaler_mode)),
                    Some(slice_counter(UPSCALE_MODES, &cfg.upscaler_mode)),
                    true,
                    None,
                    selected,
                ),
                "sharpening" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(sharpening_label(cfg)),
                    Some(slice_counter(SHARPENING_STEPS, &cfg.sharpening)),
                    true,
                    None,
                    selected,
                ),
                "frame_generation" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(if cfg.frame_generation == "off" {
                        "Off".to_owned()
                    } else {
                        cfg.frame_generation.to_ascii_uppercase()
                    }),
                    Some(slice_counter(FG_MODES, &cfg.frame_generation)),
                    true,
                    None,
                    selected,
                ),
                "frame_generator" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(upscaler_label(&cfg.frame_generator).to_owned()),
                    Some(slice_counter(FG_ENGINES, &cfg.frame_generator)),
                    true,
                    None,
                    selected,
                ),
                "mfg_unlocker" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(cfg.mfg_unlocker),
                    selected,
                ),
                "reflex" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(reflex_label(&cfg.reflex).to_owned()),
                    Some(slice_counter(REFLEX_MODES, &cfg.reflex)),
                    true,
                    None,
                    selected,
                ),
                "texture_detail" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(texture_label(&cfg.texture_detail).to_owned()),
                    Some(slice_counter(TEXTURE_MODES, &cfg.texture_detail)),
                    true,
                    None,
                    selected,
                ),
                "density_pack" => {
                    let idx = density_index(cfg);
                    widgets::gta_list_row(
                        format!("set-{id}"),
                        item.label,
                        Some(DENSITY_TIERS[idx].0.to_owned()),
                        Some(format!("{} / {}", idx + 1, DENSITY_TIERS.len())),
                        true,
                        None,
                        selected,
                    )
                }
                "ps5_visuals_pack" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(cfg.ps5_visuals_pack),
                    selected,
                ),
                "sync_game_ini" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(cfg.sync_game_ini),
                    selected,
                ),
                _ => unreachable!(),
            };
            row.on_click(cx.listener(move |this, _, _, cx| {
                this.settings_row_idx = i;
                activate_item(this, id, 1, cx);
            }))
            .into_any_element()
        })
        .collect()
}

fn render_launcher_rows(
    app: &OceanApp,
    items: &[SettingDef],
    sel_idx: usize,
    cx: &mut Context<OceanApp>,
) -> Vec<AnyElement> {
    let s = &app.snapshot.settings;
    let wall_count = app.wallpapers.len().max(1);
    let wall_cur = (app.wallpaper_idx % wall_count) + 1;

    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let selected = i == sel_idx;
            let id = item.id;
            let row = match id {
                "game_folder" => {
                    let short = s
                        .string("gameFolder")
                        .and_then(|p| std::path::Path::new(p).file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "Not set".to_owned());
                    widgets::gta_list_row(
                        format!("set-{id}"),
                        item.label,
                        Some(short),
                        None,
                        false,
                        None,
                        selected,
                    )
                }
                "wallpaper" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    Some(format!("Artwork {wall_cur}")),
                    Some(format!("{wall_cur} / {wall_count}")),
                    true,
                    None,
                    selected,
                ),
                "deps" => {
                    let summary = if app.deps.is_empty() {
                        "Check".to_owned()
                    } else {
                        let ok = app.deps.iter().filter(|d| d.ok).count();
                        format!("{ok} / {} OK", app.deps.len())
                    };
                    widgets::gta_list_row(
                        format!("set-{id}"),
                        item.label,
                        Some(summary),
                        None,
                        false,
                        None,
                        selected,
                    )
                }
                "showConsole" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(s.boolean("showConsole", true)),
                    selected,
                ),
                "sessionReports" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(s.boolean("sessionReports", true)),
                    selected,
                ),
                "autoSaveBefore" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(s.boolean("autoSaveBefore", true)),
                    selected,
                ),
                "autoSaveAfter" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(s.boolean("autoSaveAfter", false)),
                    selected,
                ),
                "checkOnStart" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(s.boolean("checkOnStart", true)),
                    selected,
                ),
                "reduceMotion" => widgets::gta_list_row(
                    format!("set-{id}"),
                    item.label,
                    None,
                    None,
                    false,
                    Some(s.reduce_motion()),
                    selected,
                ),
                _ => unreachable!(),
            };
            row.on_click(cx.listener(move |this, _, _, cx| {
                this.settings_row_idx = i;
                activate_item(this, id, 1, cx);
            }))
            .into_any_element()
        })
        .collect()
}

fn render_preset_detail(
    app: &OceanApp,
    active_item: &SettingDef,
    active_preset: &presets::PresetEntry,
    cfg: &TuningConfig,
    cx: &mut Context<OceanApp>,
) -> AnyElement {
    let active_port = app.active_port_row();
    let port_name = active_port
        .map(|r| r.name.clone())
        .unwrap_or_else(|| "PORT".to_owned());
    let port_id = active_port.map(|r| r.id.clone());
    let port_installed = active_port.is_some_and(|r| r.installed);

    let ini_status = match presets::game_settings_ini_path() {
        Some(p) if p.is_file() => "settings.ini detected (will back up to .ini.bak)",
        Some(_) => "settings.ini not created yet (options.json only)",
        None => "settings.ini sync unavailable on this OS",
    };

    let mode_line = if cfg.is_stock_reset {
        "Resets managed launch flags and settings.ini keys back to default / off.".to_owned()
    } else {
        format!(
            "{}  ·  {} {} + RCAS {}  ·  {} {} FG  ·  Reflex {}",
            if cfg.console_profile == "s" {
                "Series S (8-12 GB)"
            } else {
                "Series X (12 GB+)"
            },
            upscaler_label(&cfg.upscaler),
            upscale_mode_label(&cfg.upscaler_mode),
            sharpening_label(cfg),
            upscaler_label(&cfg.frame_generator),
            cfg.frame_generation.to_ascii_uppercase(),
            reflex_label(&cfg.reflex),
        )
    };

    let world_line = if cfg.is_stock_reset {
        "Untouched: DLSS folder paths, presets, and unrelated user keys.".to_owned()
    } else {
        format!(
            "Textures {}  ·  Draw {}  ·  Crowd {}  ·  Traffic {}  ·  PS5 Visuals {}",
            texture_label(&cfg.texture_detail),
            cfg.draw_scale,
            cfg.crowd_density,
            cfg.traffic_density,
            if cfg.ps5_visuals_pack { "On" } else { "Off" },
        )
    };

    let mut actions = div()
        .pt(px(10.0))
        .flex()
        .flex_wrap()
        .gap(px(10.0))
        .child(
            widgets::gta_action_button(
                "set-apply-preset",
                format!("APPLY TO {}", port_name.to_uppercase()),
                true,
                false,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.apply_active_preset(cx);
            })),
        )
        .child(
            widgets::gta_action_button("set-load-live", "LOAD LIVE TO CUSTOM", false, false)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.import_live_into_custom(cx);
                })),
        );

    if port_installed && let Some(pid) = port_id {
        actions = actions.child(
            widgets::gta_action_button("set-open-options", "ALL PORT OPTIONS", false, false)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_options_drawer(&pid, cx);
                })),
        );
    }

    let branch_note = if active_preset.id == "custom" {
        "Changes auto-apply to the active port and save to custom-preset.json."
    } else {
        "Preset switches auto-apply immediately; editing any knob branches into Custom."
    };

    div()
        .flex_1()
        .min_w(px(320.0))
        .max_w(px(680.0))
        .pt(px(8.0))
        .pr(px(16.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(widgets::gta_detail_header(active_item.title))
        .child(widgets::gta_detail_body(active_item.desc))
        .child(div().h(px(6.0)))
        .child(widgets::gta_detail_header(format!(
            "{}  ·  {}",
            active_preset.name.to_uppercase(),
            active_preset.subtitle.to_uppercase()
        )))
        .child(widgets::gta_detail_body(active_preset.summary))
        .child(widgets::gta_detail_body(mode_line))
        .child(widgets::gta_detail_body(world_line))
        .child(widgets::gta_detail_body(format!(
            "Target: {port_name}  ·  {ini_status}"
        )))
        .child(widgets::gta_detail_body(branch_note))
        .child(actions)
        .into_any_element()
}

fn render_launcher_detail(
    app: &OceanApp,
    active_item: &SettingDef,
    cx: &mut Context<OceanApp>,
) -> AnyElement {
    let s = &app.snapshot.settings;
    let mut right = div()
        .flex_1()
        .min_w(px(320.0))
        .max_w(px(680.0))
        .pt(px(8.0))
        .pr(px(16.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(widgets::gta_detail_header(active_item.title))
        .child(widgets::gta_detail_body(active_item.desc));

    if active_item.id == "game_folder" {
        right = right
            .child(widgets::gta_detail_body(
                s.string("gameFolder").unwrap_or("Not set").to_owned(),
            ))
            .child(
                widgets::gta_action_button("set-browse-btn", "BROWSE FOLDER", true, false)
                    .w(px(180.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pick_game_folder(cx);
                    })),
            );
    } else if active_item.id == "deps" {
        for d in &app.deps {
            let status = if d.ok { "OK" } else { "MISSING" };
            right = right.child(widgets::gta_detail_body(format!(
                "{status}  ·  {}  -  {}",
                d.name, d.detail
            )));
        }
        right = right.child(
            widgets::gta_action_button("set-deps-btn", "RE-CHECK", true, false)
                .w(px(150.0))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.check_deps(cx);
                })),
        );
    }
    right.into_any_element()
}

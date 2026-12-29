//! SETTINGS — 1:1 recreation of the actual GTA VI Settings screen:
//! frosted Vice-plum blur, 1px hairline list, solid pure-white 0px active bar,
//! right-aligned Off/On pill toggles & `< >` steppers, floating right description.

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};
use serde_json::json;

use super::super::app::OceanApp;
use super::super::widgets;

struct SettingDef {
    id: &'static str,
    label: &'static str,
    title: &'static str,
    desc: &'static str,
}

const ITEMS: [SettingDef; 9] = [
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

pub fn handle_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    match key {
        "up" => {
            app.settings_row_idx = app.settings_row_idx.saturating_sub(1);
            cx.notify();
        }
        "down" => {
            app.settings_row_idx = (app.settings_row_idx + 1).min(ITEMS.len() - 1);
            cx.notify();
        }
        "left" | "right" | "enter" => {
            let item = &ITEMS[app.settings_row_idx.min(ITEMS.len() - 1)];
            activate_item(app, item.id, cx);
        }
        _ => {}
    }
}

fn activate_item(app: &mut OceanApp, id: &str, cx: &mut Context<OceanApp>) {
    match id {
        "game_folder" => app.pick_game_folder(cx),
        "wallpaper" => app.cycle_wallpaper(cx),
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
    let s = &app.snapshot.settings;
    let sel_idx = app.settings_row_idx.min(ITEMS.len() - 1);
    let wall_count = app.wallpapers.len().max(1);
    let wall_cur = (app.wallpaper_idx % wall_count) + 1;

    let rows: Vec<AnyElement> = ITEMS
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
                activate_item(this, id, cx);
            }))
            .into_any_element()
        })
        .collect();

    let active_item = &ITEMS[sel_idx];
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
                "{status}  ·  {}  —  {}",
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
                .w(px(480.0))
                .min_w(px(360.0))
                .max_w(px(520.0))
                .flex_shrink_0()
                .h_full()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .id("settings-scroll")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .children(rows),
                )
                .child(widgets::gta_counter(sel_idx + 1, ITEMS.len())),
        )
        .child(right)
        .into_any_element()
}

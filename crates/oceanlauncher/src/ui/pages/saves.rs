//! SAVES GTA VI scroll menu — two sub-tabs:
//! - BACKUPS: named & automatic snapshots, backup/export/restore
//! - SAVE EDITOR: native safe-Rust GTA VI editor for money, health, armor, and title

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};
use ocean_services::save_editor;

use super::super::app::{OceanApp, SaveEditorDraft};
use super::super::state::{ConfirmAction, ConfirmDialog, SaveEditorField, SavesSection, SearchFocus};
use super::super::widgets;

#[derive(Clone)]
enum SaveRow {
    NameInput,
    BackupNow,
    ExportZip,
    Named(ocean_services::save_manager::SaveSlotRow),
    Auto(ocean_services::save_manager::SaveSlotRow),
}

fn build_rows(app: &OceanApp) -> (String, Vec<SaveRow>) {
    let port_id = app
        .saves_port
        .clone()
        .or_else(|| app.active_port_row().map(|r| r.id.clone()))
        .unwrap_or_else(|| "vodka".to_owned());
    let mut rows = vec![SaveRow::NameInput, SaveRow::BackupNow, SaveRow::ExportZip];
    if let Some(v) = &app.save_view {
        for s in &v.data.slots {
            rows.push(SaveRow::Named(s.clone()));
        }
        for a in &v.data.autos {
            rows.push(SaveRow::Auto(a.clone()));
        }
    }
    (port_id, rows)
}

fn fmt_dollars(v: i64) -> String {
    let s = v.abs().to_string();
    let mut out = String::new();
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let rev: String = out.chars().rev().collect();
    if v < 0 {
        format!("-${rev}")
    } else {
        format!("${rev}")
    }
}

fn parse_i64(raw: &str) -> i64 {
    let clean: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    clean.parse::<i64>().unwrap_or(0)
}

fn step_draft_field(app: &mut OceanApp, row_idx: usize, delta: isize, cx: &mut Context<OceanApp>) {
    let (Some(loaded), Some(draft)) = (app.save_editor_loaded.as_ref(), app.save_editor_draft.as_mut())
    else {
        return;
    };
    match row_idx {
        2 => {
            let v = (parse_i64(&draft.cash) + delta as i64 * 1_000).clamp(0, loaded.cash_max);
            draft.cash = v.to_string();
        }
        3 => {
            let v =
                (parse_i64(&draft.checking) + delta as i64 * 5_000).clamp(0, loaded.checking_max);
            draft.checking = v.to_string();
        }
        4 => {
            let v =
                (parse_i64(&draft.savings) + delta as i64 * 5_000).clamp(0, loaded.savings_max);
            draft.savings = v.to_string();
        }
        5 => {
            let cur = draft.health.trim().parse::<f32>().unwrap_or(100.0);
            let next = (cur + delta as f32 * 10.0).clamp(1.0, save_editor::HEALTH_MAX);
            draft.health = format!("{}", next.round() as i32);
        }
        6 => {
            let cur = draft.armor.trim().parse::<f32>().unwrap_or(0.0);
            let next = (cur + delta as f32 * 25.0).clamp(0.0, save_editor::ARMOR_MAX);
            draft.armor = format!("{}", next.round() as i32);
        }
        _ => return,
    }
    cx.notify();
}

pub fn handle_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    if key == "tab" {
        app.saves_section = match app.saves_section {
            SavesSection::Backups => SavesSection::Editor,
            SavesSection::Editor => SavesSection::Backups,
        };
        app.search_focus = None;
        if app.saves_section == SavesSection::Editor {
            app.reload_save_editor_async(cx);
        }
        cx.notify();
        return;
    }

    if app.saves_section == SavesSection::Editor {
        handle_editor_key(app, key, cx);
        return;
    }

    let (port_id, rows) = build_rows(app);
    if rows.is_empty() {
        return;
    }
    let cur = app.saves_row_idx.min(rows.len() - 1);
    match key {
        "up" => {
            let next = cur.saturating_sub(1);
            app.saves_row_idx = next;
            app.saves_scroll.scroll_to_item(next);
            cx.notify();
        }
        "down" => {
            let next = (cur + 1).min(rows.len() - 1);
            app.saves_row_idx = next;
            app.saves_scroll.scroll_to_item(next);
            cx.notify();
        }
        "enter" => match &rows[cur] {
            SaveRow::NameInput => {
                app.search_focus = Some(SearchFocus::SaveName);
                cx.notify();
            }
            SaveRow::BackupNow => {
                let name = app.save_name_input.clone();
                app.capture_save(port_id, name, cx);
            }
            SaveRow::ExportZip => app.export_saves_zip(port_id, cx),
            SaveRow::Named(s) => app.apply_save_slot(port_id, s.name.clone(), cx),
            SaveRow::Auto(a) => app.apply_save_auto(port_id, a.archive.clone(), cx),
        },
        _ => {}
    }
}

fn handle_editor_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    if !app.save_editor_keys_ok {
        match key {
            "up" => {
                app.save_editor_row_idx = app.save_editor_row_idx.saturating_sub(1);
                cx.notify();
            }
            "down" => {
                app.save_editor_row_idx = (app.save_editor_row_idx + 1).min(1);
                cx.notify();
            }
            "enter" => {
                if app.save_editor_row_idx == 0 {
                    app.fetch_save_keys_async(cx);
                } else {
                    app.import_save_keys_file(cx);
                }
            }
            _ => {}
        }
        return;
    }

    match key {
        "s" => app.commit_save_edits_async(cx),
        "up" => {
            app.save_editor_row_idx = app.save_editor_row_idx.saturating_sub(1);
            app.save_editor_scroll.scroll_to_item(app.save_editor_row_idx);
            cx.notify();
        }
        "down" => {
            app.save_editor_row_idx = (app.save_editor_row_idx + 1).min(6);
            app.save_editor_scroll.scroll_to_item(app.save_editor_row_idx);
            cx.notify();
        }
        "left" => {
            if app.save_editor_row_idx == 0 {
                app.select_save_editor_slot(-1, cx);
            } else {
                step_draft_field(app, app.save_editor_row_idx, -1, cx);
            }
        }
        "right" => {
            if app.save_editor_row_idx == 0 {
                app.select_save_editor_slot(1, cx);
            } else {
                step_draft_field(app, app.save_editor_row_idx, 1, cx);
            }
        }
        "enter" => {
            let field = match app.save_editor_row_idx {
                0 => {
                    app.select_save_editor_slot(1, cx);
                    return;
                }
                1 => SaveEditorField::Title,
                2 => SaveEditorField::Cash,
                3 => SaveEditorField::Checking,
                4 => SaveEditorField::Savings,
                5 => SaveEditorField::Health,
                _ => SaveEditorField::Armor,
            };
            app.search_focus = Some(SearchFocus::SaveEditorField(field));
            cx.notify();
        }
        _ => {}
    }
}

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let sub_tabs = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pb(px(4.0))
        .child(
            widgets::gta_tab(
                "sv-sub-backups",
                "BACKUPS",
                app.saves_section == SavesSection::Backups,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.saves_section = SavesSection::Backups;
                this.search_focus = None;
                cx.notify();
            })),
        )
        .child(
            widgets::gta_tab(
                "sv-sub-editor",
                "SAVE EDITOR",
                app.saves_section == SavesSection::Editor,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.saves_section = SavesSection::Editor;
                this.search_focus = None;
                this.reload_save_editor_async(cx);
                cx.notify();
            })),
        );

    match app.saves_section {
        SavesSection::Backups => render_backups(app, sub_tabs, cx),
        SavesSection::Editor => render_editor(app, sub_tabs, cx),
    }
}

fn render_editor(app: &OceanApp, sub_tabs: gpui::Div, cx: &mut Context<OceanApp>) -> AnyElement {
    if !app.save_editor_keys_ok {
        let sel = app.save_editor_row_idx.min(1);
        let rows = vec![
            widgets::gta_list_row(
                "sve-fetch-keys",
                "Fetch Community Keys",
                Some("Verified SHA-256".to_owned()),
                None,
                false,
                None,
                sel == 0,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.save_editor_row_idx = 0;
                this.fetch_save_keys_async(cx);
            }))
            .into_any_element(),
            widgets::gta_list_row(
                "sve-import-keys",
                "Import Key File",
                Some("JSON / PY".to_owned()),
                None,
                false,
                None,
                sel == 1,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.save_editor_row_idx = 1;
                this.import_save_keys_file(cx);
            }))
            .into_any_element(),
        ];

        let mut right = div()
            .flex_1()
            .min_w(px(320.0))
            .max_w(px(680.0))
            .pt(px(8.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(widgets::gta_detail_header("SAVE KEYS REQUIRED"))
            .child(widgets::gta_detail_body(
                "OceanLauncher does not bundle game encryption keys in the app binary. Fetch the verified community keys once or import your own save-keys.json / gta6_save_tool.py. Keys are stored only on your PC inside %LOCALAPPDATA%\\OceanLauncher\\save-keys.json.",
            ));
        if let Some(err) = &app.save_editor_error {
            right = right.child(widgets::gta_detail_body(format!("Last error: {err}")));
        }
        right = right.child(
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    widgets::gta_action_button("sve-btn-fetch", "FETCH KEYS", true, false)
                        .on_click(cx.listener(|this, _, _, cx| this.fetch_save_keys_async(cx))),
                )
                .child(
                    widgets::gta_action_button("sve-btn-import", "IMPORT FILE", false, false)
                        .on_click(cx.listener(|this, _, _, cx| this.import_save_keys_file(cx))),
                ),
        );

        return div()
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
                            .id("save-editor-scroll")
                            .w_full()
                            .flex_1()
                            .min_h(px(0.0))
                            .overflow_y_scroll()
                            .track_scroll(&app.save_editor_scroll)
                            .children(rows),
                    )
                    .child(widgets::gta_counter(sel + 1, 2)),
            )
            .child(right)
            .into_any_element();
    }

    let (Some(loaded), Some(draft)) = (app.save_editor_loaded.as_ref(), app.save_editor_draft.as_ref())
    else {
        let msg = if app.save_editor_busy {
            "Reading save file..."
        } else {
            app.save_editor_error
                .as_deref()
                .unwrap_or("Click Reload to scan your GTA VI save folder.")
        };
        return div()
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
                    .flex_shrink_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(sub_tabs)
                    .child(widgets::gta_detail_body(msg.to_owned())),
            )
            .child(
                div()
                    .flex_1()
                    .max_w(px(680.0))
                    .pt(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(widgets::gta_detail_header("SAVE EDITOR"))
                    .child(widgets::gta_detail_body(msg.to_owned()))
                    .child(
                        widgets::gta_action_button("sve-reload-empty", "RELOAD SAVES", true, false)
                            .w(px(180.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reload_save_editor_async(cx);
                            })),
                    ),
            )
            .into_any_element();
    };

    let sel = app.save_editor_row_idx.min(6);
    let slot_count = app.save_editor_slots.len().max(1);
    let slot_pos = (app.save_editor_slot_idx % slot_count) + 1;
    let slot_label = format!("{} · {}", loaded.summary.slot, loaded.summary.title);
    let short_slot = if slot_label.chars().count() > 26 {
        format!("{}...", slot_label.chars().take(23).collect::<String>())
    } else {
        slot_label
    };

    let typing_field = |f: SaveEditorField| {
        matches!(&app.search_focus, Some(SearchFocus::SaveEditorField(cur)) if *cur == f)
    };
    let display_money = |raw: &str, f: SaveEditorField| {
        if typing_field(f) {
            raw.to_owned()
        } else {
            fmt_dollars(parse_i64(raw))
        }
    };

    let rows: Vec<AnyElement> = vec![
        widgets::gta_list_row(
            "sve-slot",
            "Save Slot",
            Some(short_slot),
            Some(format!("{slot_pos} / {slot_count}")),
            slot_count > 1,
            None,
            sel == 0,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_editor_row_idx = 0;
            this.select_save_editor_slot(1, cx);
        }))
        .into_any_element(),
        widgets::gta_input_row(
            "sve-title",
            "Save Title",
            &draft.title,
            "Slot name",
            sel == 1,
            typing_field(SaveEditorField::Title),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_editor_row_idx = 1;
            this.search_focus = Some(SearchFocus::SaveEditorField(SaveEditorField::Title));
            cx.notify();
        }))
        .into_any_element(),
        widgets::gta_input_row(
            "sve-cash",
            "Pocket Cash",
            &display_money(&draft.cash, SaveEditorField::Cash),
            "0",
            sel == 2,
            typing_field(SaveEditorField::Cash),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_editor_row_idx = 2;
            this.search_focus = Some(SearchFocus::SaveEditorField(SaveEditorField::Cash));
            cx.notify();
        }))
        .into_any_element(),
        widgets::gta_input_row(
            "sve-checking",
            "BuckMe Checking",
            &display_money(&draft.checking, SaveEditorField::Checking),
            "0",
            sel == 3,
            typing_field(SaveEditorField::Checking),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_editor_row_idx = 3;
            this.search_focus = Some(SearchFocus::SaveEditorField(SaveEditorField::Checking));
            cx.notify();
        }))
        .into_any_element(),
        widgets::gta_input_row(
            "sve-savings",
            "Family Savings",
            &display_money(&draft.savings, SaveEditorField::Savings),
            "0",
            sel == 4,
            typing_field(SaveEditorField::Savings),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_editor_row_idx = 4;
            this.search_focus = Some(SearchFocus::SaveEditorField(SaveEditorField::Savings));
            cx.notify();
        }))
        .into_any_element(),
        widgets::gta_input_row(
            "sve-health",
            "Player Health",
            &draft.health,
            "100",
            sel == 5,
            typing_field(SaveEditorField::Health),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_editor_row_idx = 5;
            this.search_focus = Some(SearchFocus::SaveEditorField(SaveEditorField::Health));
            cx.notify();
        }))
        .into_any_element(),
        widgets::gta_input_row(
            "sve-armor",
            "Player Armor",
            &draft.armor,
            "0",
            sel == 6,
            typing_field(SaveEditorField::Armor),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_editor_row_idx = 6;
            this.search_focus = Some(SearchFocus::SaveEditorField(SaveEditorField::Armor));
            cx.notify();
        }))
        .into_any_element(),
    ];

    let (title, desc) = match sel {
        0 => (
            "SAVE SLOT",
            "Choose which story save slot or autosave to edit. Committing writes a brand-new v<N+1> version and keeps your previous version untouched.".to_owned(),
        ),
        1 => (
            "SAVE TITLE",
            "Updates the display title inside both the ASAV save container and the Xbox Save Game Header.".to_owned(),
        ),
        2 => (
            "POCKET CASH",
            format!("Wallet cash carried by the active protagonist. Safe cap: {}. Press Enter to type or Left/Right to step ±$1,000.", fmt_dollars(loaded.cash_max)),
        ),
        3 => (
            "BUCKME CHECKING",
            format!("Shared checking account balance across your unlocked boxes. Safe cap: {}. Updates Inventory, Stats, and Ledger together.", fmt_dollars(loaded.checking_max)),
        ),
        4 => (
            "FAMILY SAVINGS",
            format!("Family Savings balance. Safe cap: {}. Press Enter to type or Left/Right to step ±$5,000.", fmt_dollars(loaded.savings_max)),
        ),
        5 => (
            "PLAYER HEALTH",
            "Current ped health inside PlayerPed (1 to 200). Press Enter to type or Left/Right to step ±10.".to_owned(),
        ),
        _ => (
            "PLAYER ARMOR",
            "Current ped body armor inside PlayerPed (0 to 100). Press Enter to type or Left/Right to step ±25.".to_owned(),
        ),
    };

    let total_draft =
        parse_i64(&draft.cash) + parse_i64(&draft.checking) + parse_i64(&draft.savings);
    let pos_line = loaded
        .position
        .map(|(x, y, z)| format!("Position: ({x:.1}, {y:.1}, {z:.1})"))
        .unwrap_or_else(|| "Position: unavailable".to_owned());

    let cash_max = loaded.cash_max;
    let checking_max = loaded.checking_max;
    let savings_max = loaded.savings_max;
    let revert_copy = loaded.clone();

    let right = div()
        .flex_1()
        .min_w(px(320.0))
        .max_w(px(680.0))
        .pt(px(8.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(widgets::gta_detail_header(title))
        .child(widgets::gta_detail_body(desc))
        .child(div().h(px(6.0)))
        .child(widgets::gta_detail_header(format!(
            "{}  ·  V{} -> V{}",
            loaded.summary.slot,
            loaded.summary.version,
            loaded.summary.version + 1
        )))
        .child(widgets::gta_detail_body(format!(
            "Total Balance (Draft): {}  ·  Cash max {}  ·  Checking max {}  ·  Savings max {}",
            fmt_dollars(total_draft),
            fmt_dollars(cash_max),
            fmt_dollars(checking_max),
            fmt_dollars(savings_max),
        )))
        .child(widgets::gta_detail_body(pos_line))
        .child(widgets::gta_detail_body(
            "Saves are automatically backed up first, verified by full decryption read-back, and committed safely as a new version.",
        ))
        .child(
            div()
                .pt(px(8.0))
                .flex()
                .flex_wrap()
                .gap(px(10.0))
                .child(
                    widgets::gta_action_button("sve-save", "SAVE CHANGES", true, false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.commit_save_edits_async(cx);
                        })),
                )
                .child(
                    widgets::gta_action_button("sve-max-money", "MAX MONEY", false, false)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(d) = &mut this.save_editor_draft {
                                d.cash = cash_max.to_string();
                                d.checking = checking_max.to_string();
                                d.savings = savings_max.to_string();
                                cx.notify();
                            }
                        })),
                )
                .child(
                    widgets::gta_action_button("sve-full-hp", "FULL HEALTH & ARMOR", false, false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(d) = &mut this.save_editor_draft {
                                d.health = "200".to_owned();
                                d.armor = "100".to_owned();
                                cx.notify();
                            }
                        })),
                )
                .child(
                    widgets::gta_action_button("sve-revert", "RELOAD SLOT", false, false)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.save_editor_draft =
                                Some(SaveEditorDraft::from_editable(&revert_copy));
                            this.search_focus = None;
                            cx.notify();
                        })),
                ),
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
                        .id("save-editor-scroll")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .track_scroll(&app.save_editor_scroll)
                        .children(rows),
                )
                .child(widgets::gta_counter(sel + 1, 7)),
        )
        .child(right)
        .into_any_element()
}

fn render_backups(app: &OceanApp, sub_tabs: gpui::Div, cx: &mut Context<OceanApp>) -> AnyElement {
    let (port_id, rows) = build_rows(app);
    let total = rows.len();
    let sel_idx = app.saves_row_idx.min(total.saturating_sub(1));
    let folder_text = app
        .save_view
        .as_ref()
        .map(|v| v.data.folder_text.clone())
        .unwrap_or_else(|| "No active save folder detected.".to_owned());

    let list_elements: Vec<AnyElement> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let active = i == sel_idx;
            match row {
                SaveRow::NameInput => widgets::gta_input_row(
                    "sv-name",
                    "Backup Label",
                    &app.save_name_input,
                    "Optional name",
                    active,
                    app.search_focus == Some(SearchFocus::SaveName),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.saves_row_idx = i;
                    this.search_focus = Some(SearchFocus::SaveName);
                    cx.notify();
                }))
                .into_any_element(),
                SaveRow::BackupNow => {
                    let pid = port_id.clone();
                    widgets::gta_list_row(
                        "sv-backup-now",
                        "Back Up Active Saves",
                        Some("Action".to_owned()),
                        None,
                        false,
                        None,
                        active,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.saves_row_idx = i;
                        let name = this.save_name_input.clone();
                        this.capture_save(pid.clone(), name, cx);
                    }))
                    .into_any_element()
                }
                SaveRow::ExportZip => {
                    let pid = port_id.clone();
                    widgets::gta_list_row(
                        "sv-export-zip",
                        "Export All Saves (ZIP)",
                        Some("Action".to_owned()),
                        None,
                        false,
                        None,
                        active,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.saves_row_idx = i;
                        this.export_saves_zip(pid.clone(), cx);
                    }))
                    .into_any_element()
                }
                SaveRow::Named(s) => widgets::gta_list_row(
                    format!("sv-n-{}", s.archive),
                    s.name.clone(),
                    Some("Named".to_owned()),
                    None,
                    false,
                    None,
                    active,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.saves_row_idx = i;
                    cx.notify();
                }))
                .into_any_element(),
                SaveRow::Auto(a) => widgets::gta_list_row(
                    format!("sv-a-{}", a.archive),
                    a.name.clone(),
                    Some("Auto".to_owned()),
                    None,
                    false,
                    None,
                    active,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.saves_row_idx = i;
                    cx.notify();
                }))
                .into_any_element(),
            }
        })
        .collect();

    let detail: AnyElement = match &rows[sel_idx] {
        SaveRow::NameInput => div()
            .flex_1()
            .min_w(px(320.0))
            .max_w(px(680.0))
            .pt(px(8.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(widgets::gta_detail_header("BACKUP LABEL"))
            .child(widgets::gta_detail_body(
                "Type an optional label for your next named save snapshot. Leave blank to timestamp automatically.",
            ))
            .child(widgets::gta_detail_body(format!("Folder: {folder_text}")))
            .into_any_element(),
        SaveRow::BackupNow => {
            let pid = port_id.clone();
            div()
                .flex_1()
                .min_w(px(320.0))
                .max_w(px(680.0))
                .pt(px(8.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(widgets::gta_detail_header("BACK UP ACTIVE SAVES"))
                .child(widgets::gta_detail_body(
                    "Snapshots your active save directory into a verified archive stored inside your OceanLauncher save library.",
                ))
                .child(widgets::gta_detail_body(format!("Folder: {folder_text}")))
                .child(
                    widgets::gta_action_button("sv-act-backup", "BACK UP NOW", true, false)
                        .w(px(180.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let name = this.save_name_input.clone();
                            this.capture_save(pid.clone(), name, cx);
                        })),
                )
                .into_any_element()
        }
        SaveRow::ExportZip => {
            let pid = port_id.clone();
            div()
                .flex_1()
                .min_w(px(320.0))
                .max_w(px(680.0))
                .pt(px(8.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(widgets::gta_detail_header("EXPORT ALL SAVES"))
                .child(widgets::gta_detail_body(
                    "Exports your active save files to a portable ZIP archive inside your launcher output folder.",
                ))
                .child(
                    widgets::gta_action_button("sv-act-export", "EXPORT ZIP", true, false)
                        .w(px(160.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.export_saves_zip(pid.clone(), cx);
                        })),
                )
                .into_any_element()
        }
        SaveRow::Named(s) => {
            let sname = s.name.clone();
            let sname_del = s.name.clone();
            let p_res = port_id.clone();
            let p_del = port_id.clone();
            div()
                .flex_1()
                .min_w(px(320.0))
                .max_w(px(680.0))
                .pt(px(8.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(widgets::gta_detail_header(s.name.to_uppercase()))
                .child(widgets::gta_detail_body(s.detail.clone()))
                .child(
                    div()
                        .flex()
                        .gap(px(10.0))
                        .child(
                            widgets::gta_action_button("sv-act-res", "RESTORE", true, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.apply_save_slot(p_res.clone(), sname.clone(), cx);
                                })),
                        )
                        .child(
                            widgets::gta_action_button("sv-act-del", "DELETE", false, true)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.confirm = Some(ConfirmDialog {
                                        title: format!("Delete \"{sname_del}\"?"),
                                        body: "Removes this named save backup permanently.".to_owned(),
                                        confirm_label: "Delete".to_owned(),
                                        danger: true,
                                        action: ConfirmAction::DeleteSaveSlot {
                                            port_id: p_del.clone(),
                                            name: sname_del.clone(),
                                        },
                                    });
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        }
        SaveRow::Auto(a) => {
            let arch_res = a.archive.clone();
            let arch_del = a.archive.clone();
            let p_res = port_id.clone();
            let p_del = port_id.clone();
            div()
                .flex_1()
                .min_w(px(320.0))
                .max_w(px(680.0))
                .pt(px(8.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(widgets::gta_detail_header(a.name.to_uppercase()))
                .child(widgets::gta_detail_body(a.detail.clone()))
                .child(
                    div()
                        .flex()
                        .gap(px(10.0))
                        .child(
                            widgets::gta_action_button("sv-act-ares", "RESTORE", true, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.apply_save_auto(p_res.clone(), arch_res.clone(), cx);
                                })),
                        )
                        .child(
                            widgets::gta_action_button("sv-act-adel", "DELETE", false, true)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.confirm = Some(ConfirmDialog {
                                        title: "Delete automatic backup?".to_owned(),
                                        body: "Removes this automatic backup archive.".to_owned(),
                                        confirm_label: "Delete".to_owned(),
                                        danger: true,
                                        action: ConfirmAction::DeleteSaveAuto {
                                            port_id: p_del.clone(),
                                            archive: arch_del.clone(),
                                        },
                                    });
                                    cx.notify();
                                })),
                        ),
                )
                .into_any_element()
        }
    };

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
                        .id("saves-scroll")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .track_scroll(&app.saves_scroll)
                        .children(list_elements),
                )
                .child(widgets::gta_counter(sel_idx + 1, total)),
        )
        .child(detail)
        .into_any_element()
}

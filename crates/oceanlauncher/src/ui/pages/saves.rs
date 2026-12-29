//! SAVES GTA VI scroll menu — port selector, backup actions, named & automatic backups.

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};

use super::super::app::OceanApp;
use super::super::state::{ConfirmAction, ConfirmDialog, SearchFocus};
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

pub fn handle_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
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

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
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

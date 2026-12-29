//! PORTS GTA VI scroll menu — left hairline list + floating right description & actions.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, div, px, rgb, rgba};

use super::super::app::OceanApp;
use super::super::state::{
    ConfirmAction, ConfirmDialog, PortsFilter, PortsSort, SearchFocus, SettingsSection, Tab,
};
use super::super::theme::{self, colors};
use super::super::widgets;

fn filtered_ports(app: &OceanApp) -> Vec<usize> {
    let query = app.ports_search.trim().to_ascii_lowercase();
    let mut indices: Vec<usize> = app
        .ports
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| match app.ports_filter {
            PortsFilter::All => true,
            PortsFilter::Installed => r.installed,
            PortsFilter::Compatible => r.score.unwrap_or(0) >= 50,
        })
        .filter(|(_, r)| {
            query.is_empty()
                || r.name.to_ascii_lowercase().contains(&query)
                || r.id.to_ascii_lowercase().contains(&query)
                || r.summary.to_ascii_lowercase().contains(&query)
        })
        .map(|(i, _)| i)
        .collect();
    match app.ports_sort {
        PortsSort::Fit => indices.sort_by(|&a, &b| {
            app.ports.rows[b]
                .score
                .unwrap_or(-1)
                .cmp(&app.ports.rows[a].score.unwrap_or(-1))
        }),
        PortsSort::Score => indices
            .sort_by(|&a, &b| app.ports.rows[b].percent.total_cmp(&app.ports.rows[a].percent)),
        PortsSort::Name => indices.sort_by(|&a, &b| {
            app.ports.rows[a]
                .name
                .to_ascii_lowercase()
                .cmp(&app.ports.rows[b].name.to_ascii_lowercase())
        }),
    }
    indices
}

pub fn handle_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    let indices = filtered_ports(app);
    if indices.is_empty() {
        return;
    }
    let cur = app
        .selected_port
        .as_deref()
        .and_then(|id| {
            indices
                .iter()
                .position(|&i| app.ports.rows[i].id.eq_ignore_ascii_case(id))
        })
        .unwrap_or(0);
    match key {
        "up" => {
            let next = cur.saturating_sub(1);
            let id = app.ports.rows[indices[next]].id.clone();
            app.selected_port = Some(id.clone());
            app.saves_port = Some(id);
            app.refresh_runtimes();
            app.ports_scroll.scroll_to_item(next + 3);
            cx.notify();
        }
        "down" => {
            let next = (cur + 1).min(indices.len() - 1);
            let id = app.ports.rows[indices[next]].id.clone();
            app.selected_port = Some(id.clone());
            app.saves_port = Some(id);
            app.refresh_runtimes();
            app.ports_scroll.scroll_to_item(next + 3);
            cx.notify();
        }
        "left" => {
            app.ports_filter = app.ports_filter.step(-1);
            cx.notify();
        }
        "right" => {
            app.ports_filter = app.ports_filter.step(1);
            cx.notify();
        }
        "enter" => {
            let row = &app.ports.rows[indices[cur]];
            let id = row.id.clone();
            let installed = row.installed;
            if app.running_ports.contains(&id) {
                app.stop_port(id, cx);
            } else if installed {
                app.launch_port(id, cx);
            } else {
                app.install_port(id, cx);
            }
        }
        _ => {}
    }
}

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let indices = filtered_ports(app);
    let sel_idx = app
        .selected_port
        .as_deref()
        .and_then(|id| {
            indices
                .iter()
                .position(|&i| app.ports.rows[i].id.eq_ignore_ascii_case(id))
        })
        .unwrap_or(0)
        .min(indices.len().saturating_sub(1));
    let selected = indices.get(sel_idx).map(|&i| &app.ports.rows[i]);

    let mut list_items: Vec<AnyElement> = vec![
        widgets::gta_list_row(
            "pf-step",
            "Filter",
            Some(app.ports_filter.label().to_owned()),
            Some(format!("{} / 3", app.ports_filter.index() + 1)),
            true,
            None,
            false,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.ports_filter = this.ports_filter.step(1);
            cx.notify();
        }))
        .into_any_element(),
        widgets::gta_list_row(
            "ps-step",
            "Sort",
            Some(app.ports_sort.label().to_owned()),
            Some(format!("{} / 3", app.ports_sort.index() + 1)),
            true,
            None,
            false,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.ports_sort = this.ports_sort.step(1);
            cx.notify();
        }))
        .into_any_element(),
        widgets::gta_input_row(
            "ports-search",
            "Search",
            &app.ports_search,
            "Type to filter",
            false,
            app.search_focus == Some(SearchFocus::Ports),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.search_focus = Some(SearchFocus::Ports);
            cx.notify();
        }))
        .into_any_element(),
    ];

    for (pos, &row_idx) in indices.iter().enumerate() {
        let row = &app.ports.rows[row_idx];
        let active = pos == sel_idx;
        let pid = row.id.clone();
        let (status, meta) = if app.running_ports.contains(&row.id) {
            (
                Some("LIVE".to_owned()),
                (!row.installed_ref.is_empty()).then(|| row.installed_ref.clone()),
            )
        } else if row.installed {
            (
                Some("INSTALLED".to_owned()),
                (!row.installed_ref.is_empty()).then(|| row.installed_ref.clone()),
            )
        } else {
            (
                row.score
                    .map(|s| format!("{s} FIT"))
                    .or_else(|| Some("Catalog".to_owned())),
                None,
            )
        };
        list_items.push(
            widgets::gta_list_row(
                format!("port-row-{}", row.id),
                row.name.clone(),
                status,
                meta,
                false,
                None,
                active,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_port = Some(pid.clone());
                this.saves_port = Some(pid.clone());
                this.refresh_runtimes();
                this.save_setting_silent("selectedPort", serde_json::json!(pid));
                cx.notify();
            }))
            .into_any_element(),
        );
    }

    let detail: AnyElement = if let Some(row) = selected {
        let running = app.running_ports.contains(&row.id);
        let pid_main = row.id.clone();
        let pid_opt = row.id.clone();
        let pid_sh = row.id.clone();
        let pid_rep = row.id.clone();
        let pid_dir = row.id.clone();
        let pid_sc = row.id.clone();
        let name_sc = row.name.clone();
        let pid_del = row.id.clone();
        let name_del = row.name.clone();
        let progress = app.port_progress.get(&row.id).copied();

        let status_strip: AnyElement = if row.installed {
            let dot_color = if running {
                colors::ACCENT_CYAN
            } else {
                colors::OK_MINT
            };
            let mut parts: Vec<String> = vec![
                if running { "RUNNING" } else { "INSTALLED" }.to_owned(),
            ];
            if !row.installed_ref.is_empty() {
                parts.push(row.installed_ref.clone());
            }
            if row.shaders_prepared {
                parts.push("SHADERS READY".to_owned());
            }
            if row.runs > 0 {
                parts.push(format!(
                    "{} {}",
                    row.runs,
                    if row.runs == 1 { "run" } else { "runs" }
                ));
            }
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().size(px(6.0)).bg(rgb(dot_color)))
                .child(
                    div()
                        .font_family(theme::display())
                        .text_size(px(12.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(dot_color))
                        .child(parts.join("  ·  ")),
                )
                .into_any_element()
        } else {
            div()
                .font_family(theme::display())
                .text_size(px(12.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::INK_MUTED))
                .child("NOT INSTALLED  ·  AVAILABLE IN CATALOG")
                .into_any_element()
        };

        let installed_section: Option<AnyElement> = row.installed.then(|| {
            let port_path = ocean_services::store::port_dir(
                &app.snapshot.local_root,
                &app.snapshot.settings,
                &row.id,
            );
            let build_label = if row.installed_ref.is_empty() {
                "Local build"
            } else {
                row.installed_ref.as_str()
            };
            let shader_label = if row.shaders_prepared {
                "Prepared"
            } else {
                "Not prepared"
            };

            let ready_runtimes: Vec<(&'static str, String)> = app
                .runtimes
                .iter()
                .filter(|r| r.ready)
                .map(|r| {
                    let files = r
                        .present_files
                        .iter()
                        .map(|f| f.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    (r.kind.name(), files)
                })
                .collect();
            let missing_runtimes: Vec<&'static str> = app
                .runtimes
                .iter()
                .filter(|r| !r.ready)
                .map(|r| r.kind.name())
                .collect();

            div()
                .pt(px(10.0))
                .border_t_1()
                .border_color(rgba(colors::HAIRLINE))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(widgets::gta_detail_header("CURRENTLY INSTALLED"))
                .child(widgets::gta_detail_body(format!(
                    "Build: {build_label}  ·  Shaders: {shader_label}"
                )))
                .child(
                    div()
                        .font_family(theme::mono())
                        .text_size(px(11.5))
                        .text_color(rgb(colors::INK_MUTED))
                        .child(format!("Path: {}", port_path.display())),
                )
                .when(!ready_runtimes.is_empty(), |el| {
                    el.children(ready_runtimes.into_iter().map(|(rt_name, files)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().size(px(6.0)).bg(rgb(colors::OK_MINT)))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(colors::INK_SOFT))
                                    .child(format!("{rt_name}  ·  {files}")),
                            )
                    }))
                })
                .when(!missing_runtimes.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgb(colors::INK_MUTED))
                            .child(format!("Not installed: {}", missing_runtimes.join(", "))),
                    )
                })
                .into_any_element()
        });

        div()
            .id("port-detail-scroll")
            .flex_1()
            .min_w(px(320.0))
            .max_w(px(680.0))
            .min_h(px(0.0))
            .h_full()
            .overflow_y_scroll()
            .pt(px(8.0))
            .pr(px(16.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(widgets::gta_detail_header(row.name.to_uppercase()))
            .child(status_strip)
            .child(widgets::gta_detail_body(if row.summary.trim().is_empty() {
                format!("Repository: {}", row.repo)
            } else {
                row.summary.clone()
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(32.0))
                    .py(px(6.0))
                    .child(widgets::gta_metric(
                        row.score
                            .map(|s| format!("{s}"))
                            .unwrap_or_else(|| "--".to_owned()),
                        "RIG FIT",
                    ))
                    .child(widgets::gta_metric(format!("{:.0}%", row.percent), "PROGRESS"))
                    .child(widgets::gta_metric(
                        format!("{:.0}%", row.stability),
                        "STABILITY",
                    ))
                    .child(widgets::gta_metric(format!("{:.0}G", row.vram_gb), "VRAM TARGET")),
            )
            .when_some(progress, |el, pct| {
                el.child(widgets::gta_bar(
                    if pct < 0.0 { 0.4 } else { (pct / 100.0) as f32 },
                    colors::INK_WHITE,
                    3.0,
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(if running {
                        widgets::gta_action_button("pd-stop", "STOP", false, true).on_click(
                            cx.listener(move |this, _, _, cx| this.stop_port(pid_main.clone(), cx)),
                        )
                    } else if row.installed {
                        widgets::gta_action_button("pd-play", "LAUNCH", true, false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.launch_port(pid_main.clone(), cx);
                            }),
                        )
                    } else {
                        widgets::gta_action_button("pd-install", "INSTALL", true, false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.install_port(pid_main.clone(), cx);
                            }),
                        )
                    })
                    .when(row.installed, |el| {
                        el.child(
                            widgets::gta_action_button("pd-options", "OPTIONS", false, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_options_drawer(&pid_opt, cx);
                                })),
                        )
                        .child(
                            widgets::gta_action_button("pd-runtimes", "RUNTIMES", false, false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_section = SettingsSection::Runtimes;
                                    this.settings_row_idx = 0;
                                    this.select_tab(Tab::Settings, cx);
                                })),
                        )
                        .child(
                            widgets::gta_action_button("pd-shaders", "PREP SHADERS", false, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.prepare_shaders(pid_sh.clone(), cx);
                                })),
                        )
                        .child(
                            widgets::gta_action_button("pd-repair", "REPAIR LINKS", false, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.repair_links(pid_rep.clone(), cx);
                                })),
                        )
                        .child(
                            widgets::gta_action_button("pd-folder", "FOLDER", false, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_port_folder(&pid_dir, cx);
                                })),
                        )
                        .child(
                            widgets::gta_action_button("pd-shortcut", "ADD SHORTCUT", false, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.create_port_shortcut(
                                        pid_sc.clone(),
                                        name_sc.clone(),
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            widgets::gta_action_button("pd-uninstall", "UNINSTALL", false, true)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.confirm = Some(ConfirmDialog {
                                        title: format!("Uninstall {name_del}?"),
                                        body: "Removes the port files from your workspace. Game files and save backups remain untouched.".to_owned(),
                                        confirm_label: "Uninstall".to_owned(),
                                        danger: true,
                                        action: ConfirmAction::UninstallPort(pid_del.clone()),
                                    });
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .when_some(installed_section, |el, section| el.child(section))
            .when(!row.highlights.is_empty(), |el| {
                el.child(
                    div()
                        .pt(px(8.0))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .children(row.highlights.iter().take(5).map(|h| {
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(colors::INK_SOFT))
                                .child(format!("+  {h}"))
                        })),
                )
            })
            .when(!row.blockers.is_empty(), |el| {
                el.child(
                    div()
                        .pt(px(4.0))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .children(row.blockers.iter().take(5).map(|b| {
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(colors::INK_MUTED))
                                .child(format!("−  {b}"))
                        })),
                )
            })
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_w(px(320.0))
            .max_w(px(680.0))
            .pt(px(8.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(widgets::gta_detail_header("NO PORTS"))
            .child(widgets::gta_detail_body(
                "No ports match the current filter. Press Left/Right to switch filter or R to refresh.",
            ))
            .into_any_element()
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
                        .id("ports-scroll")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .track_scroll(&app.ports_scroll)
                        .children(list_items),
                )
                .child(widgets::gta_counter(
                    if indices.is_empty() { 0 } else { sel_idx + 1 },
                    indices.len(),
                )),
        )
        .child(detail)
        .into_any_element()
}

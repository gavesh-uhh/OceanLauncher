//! PLAY front screen — pure full-bleed HD GTA VI wallpaper + one sharp 0px PLAY button.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, div, px, rgb, rgba, svg};

use super::super::app::OceanApp;
use super::super::theme::{self, colors};
use super::super::widgets;

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let active = app.active_port_row().cloned();

    let cta_block: AnyElement = if let Some(row) = active {
        let is_running = app.running_ports.contains(&row.id);
        let pid = row.id.clone();
        let meta = if is_running {
            format!("{}  ·  RUNNING", row.name.to_uppercase())
        } else if !row.installed_ref.is_empty() {
            format!("{}  ·  {}", row.name.to_uppercase(), row.installed_ref.to_uppercase())
        } else {
            row.name.to_uppercase()
        };
        let label = if is_running {
            "STOP"
        } else if row.installed {
            "PLAY"
        } else {
            "INSTALL"
        };
        let progress = app.port_progress.get(&row.id).copied();

        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .when(is_running, |el| {
                        el.child(div().size(px(8.0)).bg(rgb(colors::ACCENT_CYAN)))
                    })
                    .child(
                        div()
                            .font_family(theme::display())
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(colors::INK_SOFT))
                            .child(meta),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        widgets::gta_play_cta("front-play-cta", label, is_running).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if is_running {
                                    this.stop_port(pid.clone(), cx);
                                } else if row.installed {
                                    this.launch_port(pid.clone(), cx);
                                } else {
                                    this.install_port(pid.clone(), cx);
                                }
                            }),
                        ),
                    )
                    .when(app.controller_connected, |el| {
                        el.child(
                            div()
                                .id("front-controller-badge")
                                .aria_label("Controller connected")
                                .h(px(48.0))
                                .px(px(14.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .bg(rgba(colors::TAB_INACTIVE_BG))
                                .border_1()
                                .border_color(rgba(colors::HAIRLINE_STRONG))
                                .child(
                                    svg()
                                        .path("icons/controller.svg")
                                        .size(px(22.0))
                                        .text_color(rgb(colors::INK_WHITE)),
                                )
                                .child(div().size(px(5.0)).bg(rgb(colors::ACCENT_CYAN))),
                        )
                    }),
            )
            .when_some(progress, |el, pct| {
                el.child(
                    div()
                        .w(px(220.0))
                        .child(widgets::gta_bar(
                            if pct < 0.0 { 0.4 } else { (pct / 100.0) as f32 },
                            colors::INK_WHITE,
                            3.0,
                        )),
                )
            })
            .into_any_element()
    } else {
        widgets::gta_play_cta("front-ports-cta", "SELECT PORT", false)
            .on_click(cx.listener(|this, _, _, cx| {
                this.select_tab(super::super::state::Tab::Ports, cx);
            }))
            .into_any_element()
    };

    // Completely open full-bleed wallpaper; only the sharp white PLAY button floats bottom-left.
    div()
        .size_full()
        .px(px(48.0))
        .pb(px(34.0))
        .flex()
        .items_end()
        .justify_start()
        .child(cta_block)
        .into_any_element()
}

//! PLAY front screen — pure full-bleed HD GTA VI wallpaper + one sharp 0px PLAY button.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, bounce, div, ease_in_out, px,
    rgb, svg,
};
use ocean_platform::ControllerKind;

use super::super::app::OceanApp;
use super::super::theme::{self, colors};
use super::super::widgets;

fn controller_icon_path(kind: ControllerKind) -> &'static str {
    match kind {
        ControllerKind::DualShock => "icons/controller-dualshock.svg",
        ControllerKind::DualSense => "icons/controller-dualsense.svg",
        ControllerKind::Xbox => "icons/controller-xbox.svg",
        ControllerKind::Nintendo => "icons/controller-switch.svg",
        ControllerKind::Generic => "icons/controller-generic.svg",
    }
}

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
                    .gap(px(18.0))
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
                    .when_some(app.controller, |el, kind| {
                        el.child(
                            div()
                                .id("front-controller-icon")
                                .aria_label(format!("{} connected", kind.label()))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path(controller_icon_path(kind))
                                        .size(px(30.0))
                                        .text_color(rgb(colors::INK_WHITE)),
                                )
                                .with_animation(
                                    "controller-pulse",
                                    Animation::new(Duration::from_millis(2400))
                                        .repeat()
                                        .with_easing(bounce(ease_in_out))
                                        .with_max_fps(30.0),
                                    |el, t| el.opacity(1.0 - 0.40 * t),
                                ),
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

    // Completely open full-bleed wallpaper; empty areas drag the window, while PLAY stays crisp and clickable.
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .id("play-wallpaper-drag")
                .flex_1()
                .w_full()
                .window_control_area(gpui::WindowControlArea::Drag),
        )
        .child(
            div()
                .w_full()
                .px(px(48.0))
                .pb(px(34.0))
                .flex()
                .items_end()
                .child(cta_block)
                .child(
                    div()
                        .id("play-bottom-drag")
                        .flex_1()
                        .h(px(80.0))
                        .window_control_area(gpui::WindowControlArea::Drag),
                ),
        )
        .into_any_element()
}

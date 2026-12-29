//! CONSOLE full-screen blurred GTA VI telemetry & log view (zero dark side drawer).

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px, rgb, rgba};

use super::app::OceanApp;
use super::theme::{self, colors};
use super::widgets;

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let snap = ocean_services::console::snapshot();
    let is_running = snap.as_ref().is_some_and(|s| s.running);

    let mut lines: Vec<String> = if let Some(s) = &snap {
        s.lines.iter().rev().take(180).rev().cloned().collect()
    } else {
        app.log_lines.iter().rev().take(180).rev().cloned().collect()
    };
    if lines.is_empty() {
        lines.push("No live output yet. Launch a port to stream logs and frame telemetry.".to_owned());
    }

    let left_col = div()
        .flex_1()
        .min_w(px(400.0))
        .max_w(px(860.0))
        .h_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(widgets::gta_detail_header(if is_running {
            "LIVE OUTPUT STREAM"
        } else {
            "OUTPUT LOG"
        }))
        .child(
            div()
                .id("con-scroll")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .pr(px(12.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .children(lines.into_iter().map(|line| {
                    let color = if line.contains("ERROR") || line.contains("fail") {
                        colors::DANGER_RED
                    } else if line.contains("WARN") {
                        colors::WARN_AMBER
                    } else {
                        colors::INK_SOFT
                    };
                    div()
                        .font_family(theme::mono())
                        .text_size(px(11.5))
                        .text_color(rgb(color))
                        .child(line)
                })),
        );

    let right_col = if let Some(s) = &snap {
        let fps_vals = s.fps_samples.clone();
        let fps_max = s.fps_max.max(60.0);
        let pid = s.port_id.clone();

        div()
            .w(px(360.0))
            .max_w(px(400.0))
            .flex_shrink_0()
            .pt(px(8.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(widgets::gta_detail_header(s.port_name.to_uppercase()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(28.0))
                    .child(widgets::gta_metric(
                        if s.fps_current > 0.0 {
                            format!("{:.1}", s.fps_current)
                        } else {
                            "--".to_owned()
                        },
                        "FPS NOW",
                    ))
                    .child(widgets::gta_metric(
                        if s.fps_avg > 0.0 {
                            format!("{:.1}", s.fps_avg)
                        } else {
                            "--".to_owned()
                        },
                        "AVG FPS",
                    ))
                    .child(widgets::gta_metric(
                        if s.fps_low1 > 0.0 {
                            format!("{:.0}", s.fps_low1)
                        } else {
                            "--".to_owned()
                        },
                        "1% LOW",
                    ))
                    .child(widgets::gta_metric(format!("{:.0}%", s.cpu_percent), "CPU"))
                    .child(widgets::gta_metric(format!("{:.1}G", s.vram_used_gb), "VRAM"))
                    .child(widgets::gta_metric(format!("{:.1}G", s.ram_used_gb), "RAM")),
            )
            .when(fps_vals.len() >= 2, |el| {
                el.child(
                    div()
                        .pt(px(6.0))
                        .border_t_1()
                        .border_color(rgba(colors::HAIRLINE))
                        .child(widgets::gta_line_chart(
                            vec![(fps_vals, colors::ACCENT_CYAN, 2.0)],
                            fps_max,
                            96.0,
                        )),
                )
            })
            .child(widgets::gta_detail_body(format!(
                "{} lines  ·  {} warnings  ·  {} errors",
                s.line_count, s.warn_count, s.error_count
            )))
            .when(is_running, |el| {
                el.child(
                    widgets::gta_action_button("con-stop", "STOP GAME", false, true)
                        .w(px(160.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.stop_port(pid.clone(), cx);
                        })),
                )
            })
    } else {
        div()
            .w(px(360.0))
            .max_w(px(400.0))
            .flex_shrink_0()
            .pt(px(8.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(widgets::gta_detail_header("TELEMETRY"))
            .child(widgets::gta_detail_body(
                "Launch any installed port from the PLAY screen to stream live frame rate, 1% lows, CPU, RAM and VRAM metrics here.",
            ))
    };

    div()
        .w_full()
        .max_w(px(1380.0))
        .h_full()
        .px(px(48.0))
        .pt(px(16.0))
        .flex()
        .gap(px(48.0))
        .child(left_col)
        .child(right_col)
        .into_any_element()
}

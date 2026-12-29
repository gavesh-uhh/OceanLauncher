//! CONSOLE full-screen blurred GTA VI telemetry, log stream, and crash analyzer.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, div, px, rgb, rgba};
use ocean_services::log_analyzer::{self, FindingSeverity};

use super::app::OceanApp;
use super::theme::{self, colors};
use super::widgets;

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let snap = ocean_services::console::snapshot();
    let is_running = snap.as_ref().is_some_and(|s| s.running);
    let has_launch_log = app.active_port_row().is_some_and(|r| {
        log_analyzer::find_latest_launch_log(
            &app.snapshot.local_root,
            &app.snapshot.settings,
            &r.id,
        )
        .is_some()
    });

    let mut lines: Vec<String> = if let Some(s) = &snap {
        s.lines.iter().rev().take(180).rev().cloned().collect()
    } else {
        app.log_lines.iter().rev().take(180).rev().cloned().collect()
    };
    if lines.is_empty() {
        lines.push(
            "No live output yet. Launch a port to stream logs and frame telemetry.".to_owned(),
        );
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

    let mut action_btns = div().flex().flex_wrap().gap(px(10.0)).child(
        widgets::gta_action_button("con-analyze", "ANALYZE LOG", !is_running, false).on_click(
            cx.listener(|this, _, _, cx| {
                this.analyze_current_log(cx);
            }),
        ),
    );
    if has_launch_log {
        action_btns = action_btns.child(
            widgets::gta_action_button("con-open-log", "OPEN LAUNCH.LOG", false, false).on_click(
                cx.listener(|this, _, _, cx| {
                    this.open_latest_launch_log(cx);
                }),
            ),
        );
    }
    if is_running && let Some(s) = &snap {
        let pid = s.port_id.clone();
        action_btns = action_btns.child(
            widgets::gta_action_button("con-stop", "STOP GAME", false, true).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.stop_port(pid.clone(), cx);
                }),
            ),
        );
    }

    let mut right_col = div()
        .id("con-right-scroll")
        .w(px(380.0))
        .max_w(px(420.0))
        .flex_shrink_0()
        .h_full()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .pt(px(8.0))
        .pr(px(8.0))
        .flex()
        .flex_col()
        .gap(px(16.0));

    if let Some(s) = &snap {
        let fps_vals = s.fps_samples.clone();
        let fps_max = s.fps_max.max(60.0);

        right_col = right_col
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
            )));
    } else {
        right_col = right_col
            .child(widgets::gta_detail_header("TELEMETRY"))
            .child(widgets::gta_detail_body(
                "Launch any installed port from the PLAY screen to stream live frame rate, 1% lows, CPU, RAM and VRAM metrics here.",
            ));
    }

    right_col = right_col.child(action_btns);

    if let Some(analysis) = &app.log_analysis {
        let mut diag = div()
            .pt(px(10.0))
            .border_t_1()
            .border_color(rgba(colors::HAIRLINE))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(widgets::gta_detail_header("DIAGNOSIS"))
            .child(widgets::gta_detail_body(format!(
                "{} lines scanned  ·  {} errors  ·  {} warnings",
                analysis.total_lines, analysis.error_lines, analysis.warn_lines
            )));

        if analysis.findings.is_empty() {
            diag = diag.child(widgets::gta_detail_body(
                "No log output available to analyze yet.",
            ));
        } else {
            for finding in &analysis.findings {
                let (tag, color) = match finding.severity {
                    FindingSeverity::Error => ("ERROR", colors::DANGER_RED),
                    FindingSeverity::Warning => ("WARN", colors::WARN_AMBER),
                    FindingSeverity::Info => ("OK", colors::ACCENT_CYAN),
                };
                diag = diag.child(
                    div()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(rgba(colors::HAIRLINE))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .font_family(theme::display())
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(color))
                                        .child(tag),
                                )
                                .child(
                                    div()
                                        .font_family(theme::display())
                                        .text_size(px(12.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(colors::INK_WHITE))
                                        .child(finding.title),
                                ),
                        )
                        .child(
                            div()
                                .font_family(theme::mono())
                                .text_size(px(10.5))
                                .text_color(rgb(colors::INK_MUTED))
                                .child(finding.detail.clone()),
                        )
                        .child(
                            div()
                                .font_family(theme::body())
                                .text_size(px(12.0))
                                .text_color(rgb(colors::INK_SOFT))
                                .child(format!("Fix: {}", finding.fix)),
                        ),
                );
            }
        }
        right_col = right_col.child(diag);
    }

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

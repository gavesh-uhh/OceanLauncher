//! SESSIONS GTA VI scroll menu — clean hairline history + floating telemetry curves,
//! baseline compare deltas, and plain-English bottleneck hints.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, div, px, rgb, rgba};
use ocean_services::sessions::{self, BottleneckSeverity};

use super::super::app::OceanApp;
use super::super::theme::{self, colors};
use super::super::widgets;

pub fn handle_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    let total = app.sessions.reports.len();
    if total == 0 {
        return;
    }
    let cur = app
        .selected_session
        .as_deref()
        .and_then(|k| app.sessions.reports.iter().position(|r| r.key == k))
        .unwrap_or(0);
    match key {
        "up" => {
            let next = cur.saturating_sub(1);
            app.selected_session = Some(app.sessions.reports[next].key.clone());
            app.sessions_scroll.scroll_to_item(next);
            cx.notify();
        }
        "down" => {
            let next = (cur + 1).min(total - 1);
            app.selected_session = Some(app.sessions.reports[next].key.clone());
            app.sessions_scroll.scroll_to_item(next);
            cx.notify();
        }
        "b" => {
            let key = app.sessions.reports[cur].key.clone();
            if app.compare_baseline_session.as_deref() == Some(key.as_str()) {
                app.compare_baseline_session = None;
                app.show_toast("Cleared baseline session", true, cx);
            } else {
                app.compare_baseline_session = Some(key);
                app.show_toast("Pinned session as compare baseline", true, cx);
            }
        }
        _ => {}
    }
}

fn delta_metric(value: String, label: &'static str, good: bool, neutral: bool) -> AnyElement {
    let color = if neutral {
        colors::INK_SOFT
    } else if good {
        colors::OK_MINT
    } else {
        colors::ACCENT_CORAL
    };
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .font_family(theme::display())
                .text_size(px(19.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(color))
                .child(value),
        )
        .child(
            div()
                .font_family(theme::display())
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::INK_MUTED))
                .child(label),
        )
        .into_any_element()
}

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let total = app.sessions.reports.len();
    let sel_idx = app
        .selected_session
        .as_deref()
        .and_then(|k| app.sessions.reports.iter().position(|r| r.key == k))
        .unwrap_or(0)
        .min(total.saturating_sub(1));
    let selected = app.sessions.reports.get(sel_idx);
    let baseline = app
        .compare_baseline_session
        .as_deref()
        .and_then(|k| app.sessions.reports.iter().find(|r| r.key == k));

    let list_items = app.sessions.reports.iter().take(40).enumerate().map(|(i, s)| {
        let active = i == sel_idx;
        let is_base = app.compare_baseline_session.as_deref() == Some(s.key.as_str());
        let key = s.key.clone();
        let meta = if is_base {
            format!("BASE · {}", s.duration_text)
        } else {
            s.duration_text.clone()
        };
        widgets::gta_list_row(
            format!("sess-row-{}", s.key),
            format!("{}  {}", s.port_name, s.build),
            Some(format!("{:.1} FPS", s.avg_fps)),
            Some(meta),
            false,
            None,
            active,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.selected_session = Some(key.clone());
            cx.notify();
        }))
    });

    let detail: AnyElement = if let Some(s) = selected {
        let fps_vals: Vec<f64> = s.samples.iter().map(|p| p.fps).collect();
        let low1_vals: Vec<f64> = s.samples.iter().map(|p| p.low1.unwrap_or(p.fps)).collect();
        let fps_max = fps_vals.iter().copied().fold(60.0_f64, f64::max);
        let cpu_vals: Vec<f64> = s.system_samples.iter().map(|p| p.cpu).collect();
        let ram_vals: Vec<f64> = s.system_samples.iter().map(|p| p.ram).collect();

        let is_pinned = baseline.is_some_and(|b| b.key == s.key);
        let compare = baseline
            .filter(|b| b.key != s.key)
            .map(|b| sessions::compare_pair(s, b));
        let bottleneck = sessions::diagnose_bottleneck(s);
        let bottleneck_color = match bottleneck.severity {
            BottleneckSeverity::Good => colors::OK_MINT,
            BottleneckSeverity::Warn => colors::WARN_AMBER,
            BottleneckSeverity::Critical => colors::DANGER_RED,
        };
        let sel_key = s.key.clone();

        let mut action_row = div().flex().flex_wrap().items_center().gap(px(10.0)).child(
            widgets::gta_action_button(
                "sess-pin-baseline",
                if is_pinned {
                    "CLEAR BASELINE"
                } else {
                    "PIN AS BASELINE"
                },
                !is_pinned,
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.compare_baseline_session.as_deref() == Some(sel_key.as_str()) {
                    this.compare_baseline_session = None;
                    this.show_toast("Cleared baseline session", true, cx);
                } else {
                    this.compare_baseline_session = Some(sel_key.clone());
                    this.show_toast("Pinned session as compare baseline", true, cx);
                }
            })),
        );
        if is_pinned {
            action_row = action_row.child(widgets::gta_detail_body(
                "Select another session to view side-by-side deltas.",
            ));
        } else if baseline.is_some() {
            action_row = action_row.child(
                widgets::gta_action_button("sess-clear-baseline", "CLEAR COMPARE", false, false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.compare_baseline_session = None;
                        cx.notify();
                    })),
            );
        }

        div()
            .id("sess-detail-scroll")
            .flex_1()
            .min_w(px(320.0))
            .max_w(px(720.0))
            .min_h(px(0.0))
            .h_full()
            .overflow_y_scroll()
            .pt(px(8.0))
            .pr(px(16.0))
            .flex()
            .flex_col()
            .gap(px(18.0))
            .child(widgets::gta_detail_header(format!(
                "{}  ·  {}",
                s.port_name.to_uppercase(),
                s.started_text.to_uppercase()
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(30.0))
                    .child(widgets::gta_metric(format!("{:.1}", s.avg_fps), "AVG FPS"))
                    .child(widgets::gta_metric(format!("{:.1}", s.median_fps), "MEDIAN"))
                    .child(widgets::gta_metric(format!("{:.0}", s.low5_fps), "5% LOW"))
                    .child(widgets::gta_metric(format!("{:.0}", s.low1_fps), "1% LOW"))
                    .child(widgets::gta_metric(
                        format!("{:.1}G", s.peak_vram_gb),
                        "PEAK VRAM",
                    )),
            )
            .child(action_row)
            .when_some(compare, |el, cmp| {
                el.child(
                    div()
                        .pt(px(10.0))
                        .border_t_1()
                        .border_color(rgba(colors::HAIRLINE))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(widgets::gta_detail_body(format!(
                            "Compared to baseline: {}",
                            cmp.baseline_label
                        )))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(26.0))
                                .child(delta_metric(
                                    format!("{:+.1}", cmp.avg_fps_delta),
                                    "AVG FPS",
                                    cmp.avg_fps_delta > 0.0,
                                    cmp.avg_fps_delta.abs() < 0.05,
                                ))
                                .child(delta_metric(
                                    format!("{:+.1}", cmp.median_fps_delta),
                                    "MEDIAN",
                                    cmp.median_fps_delta > 0.0,
                                    cmp.median_fps_delta.abs() < 0.05,
                                ))
                                .child(delta_metric(
                                    format!("{:+.1}", cmp.low5_fps_delta),
                                    "5% LOW",
                                    cmp.low5_fps_delta > 0.0,
                                    cmp.low5_fps_delta.abs() < 0.05,
                                ))
                                .child(delta_metric(
                                    format!("{:+.1}", cmp.low1_fps_delta),
                                    "1% LOW",
                                    cmp.low1_fps_delta > 0.0,
                                    cmp.low1_fps_delta.abs() < 0.05,
                                ))
                                .child(delta_metric(
                                    format!("{:+.0}%", cmp.cpu_delta),
                                    "CPU",
                                    cmp.cpu_delta < 0.0,
                                    cmp.cpu_delta.abs() < 0.5,
                                ))
                                .child(delta_metric(
                                    format!("{:+.1}G", cmp.vram_delta_gb),
                                    "PEAK VRAM",
                                    cmp.vram_delta_gb < 0.0,
                                    cmp.vram_delta_gb.abs() < 0.05,
                                )),
                        ),
                )
            })
            .child(
                div()
                    .pt(px(10.0))
                    .border_t_1()
                    .border_color(rgba(colors::HAIRLINE))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().size(px(6.0)).bg(rgb(bottleneck_color)))
                            .child(
                                div()
                                    .font_family(theme::display())
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(bottleneck_color))
                                    .child(format!("BOTTLENECK  ·  {}", bottleneck.label)),
                            ),
                    )
                    .child(widgets::gta_detail_body(bottleneck.summary))
                    .child(widgets::gta_detail_body(format!("Hint: {}", bottleneck.advice))),
            )
            .when(fps_vals.len() >= 2, |el| {
                el.child(
                    div()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(rgba(colors::HAIRLINE))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(widgets::gta_detail_body("Frame rate  (cyan avg · coral 1% low)"))
                        .child(widgets::gta_line_chart(
                            vec![
                                (fps_vals, colors::ACCENT_CYAN, 2.0),
                                (low1_vals, colors::ACCENT_CORAL, 1.5),
                            ],
                            fps_max,
                            110.0,
                        )),
                )
            })
            .when(cpu_vals.len() >= 2, |el| {
                el.child(
                    div()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(rgba(colors::HAIRLINE))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(widgets::gta_detail_body("System load  (amber CPU % · mint RAM %)"))
                        .child(widgets::gta_line_chart(
                            vec![
                                (cpu_vals, colors::WARN_AMBER, 1.8),
                                (ram_vals, colors::OK_MINT, 1.8),
                            ],
                            100.0,
                            80.0,
                        )),
                )
            })
            .when(!s.bands.is_empty(), |el| {
                el.child(
                    div()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(rgba(colors::HAIRLINE))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .children(s.bands.iter().map(|b| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .w(px(54.0))
                                        .font_family(theme::mono())
                                        .text_size(px(11.5))
                                        .text_color(rgb(colors::INK_SOFT))
                                        .child(b.label.clone()),
                                )
                                .child(
                                    div().flex_1().child(widgets::gta_bar(
                                        (b.percent / 100.0) as f32,
                                        colors::INK_WHITE,
                                        6.0,
                                    )),
                                )
                                .child(
                                    div()
                                        .w(px(44.0))
                                        .flex()
                                        .justify_end()
                                        .font_family(theme::mono())
                                        .text_size(px(11.5))
                                        .text_color(rgb(colors::INK_MUTED))
                                        .child(format!("{:.0}%", b.percent)),
                                )
                        })),
                )
            })
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_w(px(320.0))
            .max_w(px(720.0))
            .pt(px(8.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(widgets::gta_detail_header("NO SESSIONS"))
            .child(widgets::gta_detail_body(
                "No session telemetry recorded yet. Launch a port to capture frame rate, 1% lows, CPU and VRAM graphs.",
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
                .w(px(460.0))
                .min_w(px(340.0))
                .max_w(px(500.0))
                .flex_shrink_0()
                .h_full()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .id("sessions-scroll")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .track_scroll(&app.sessions_scroll)
                        .children(list_items),
                )
                .child(widgets::gta_counter(
                    if total == 0 { 0 } else { sel_idx + 1 },
                    total,
                )),
        )
        .child(detail)
        .into_any_element()
}

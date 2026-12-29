//! SESSIONS GTA VI scroll menu — clean hairline history + floating telemetry curves.

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px, rgb, rgba};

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
        _ => {}
    }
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

    let list_items = app.sessions.reports.iter().take(40).enumerate().map(|(i, s)| {
        let active = i == sel_idx;
        let key = s.key.clone();
        widgets::gta_list_row(
            format!("sess-row-{}", s.key),
            format!("{}  {}", s.port_name, s.build),
            Some(format!("{:.1} FPS", s.avg_fps)),
            Some(s.duration_text.clone()),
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

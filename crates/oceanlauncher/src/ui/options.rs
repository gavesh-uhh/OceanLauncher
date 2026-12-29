//! OPTIONS full-screen blurred GTA VI scroll menu (replaces side drawer).

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};
use serde_json::{Map, Value};
use ocean_core::recipe::FlagSpec;
use ocean_services::option_menu;

use super::app::OceanApp;
use super::state::SearchFocus;
use super::widgets;

#[derive(Debug, Clone)]
pub struct OptionsState {
    pub port_id: String,
    pub port_name: String,
    pub flags: Vec<FlagSpec>,
    pub options: Map<String, Value>,
    pub dirty: bool,
}

pub fn activate_selected_row(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    let Some((flag_key, is_toggle, has_choices, cur_val)) = app.options_state.as_ref().and_then(|st| {
        let flag = st.flags.get(app.options_row_idx)?;
        let (_checked, val) = option_menu::resolve_state(flag, &st.options);
        Some((
            flag.key.clone(),
            option_menu::is_toggle(flag),
            option_menu::choices_for(flag).map(|c| c.to_vec()),
            val,
        ))
    }) else {
        return;
    };

    if is_toggle {
        app.toggle_option_flag(&flag_key, cx);
    } else if let Some(choices) = has_choices {
        if !choices.is_empty() {
            let cur_idx = cur_val
                .as_deref()
                .and_then(|v| choices.iter().position(|c| c.value == v))
                .unwrap_or(0);
            let delta: isize = if key == "left" { -1 } else { 1 };
            let next = (cur_idx as isize + delta).rem_euclid(choices.len() as isize) as usize;
            let val = choices[next].value.to_owned();
            app.set_option_choice(&flag_key, &val, cx);
        }
    } else if key == "enter" {
        app.search_focus = Some(SearchFocus::OptionEdit(flag_key));
        cx.notify();
    } else {
        app.toggle_option_flag(&flag_key, cx);
    }
}

pub fn render(app: &OceanApp, state: &OptionsState, cx: &mut Context<OceanApp>) -> AnyElement {
    let total = state.flags.len();
    let sel_idx = app.options_row_idx.min(total.saturating_sub(1));

    let rows: Vec<AnyElement> = state
        .flags
        .iter()
        .enumerate()
        .map(|(i, flag)| {
            let selected = i == sel_idx;
            let key = flag.key.clone();
            let (checked, current_val) = option_menu::resolve_state(flag, &state.options);
            let is_toggle = option_menu::is_toggle(flag);
            let choices = option_menu::choices_for(flag);
            let label = if flag.label.trim().is_empty() {
                flag.key.clone()
            } else {
                flag.label.clone()
            };
            let typing = matches!(&app.search_focus, Some(SearchFocus::OptionEdit(k)) if k == &key);

            if is_toggle {
                widgets::gta_list_row(
                    format!("opt-row-{key}"),
                    label,
                    None,
                    None,
                    false,
                    Some(checked),
                    selected,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.options_row_idx = i;
                    this.toggle_option_flag(&key, cx);
                }))
                .into_any_element()
            } else if let Some(list) = choices {
                let c_idx = current_val
                    .as_deref()
                    .and_then(|v| list.iter().position(|c| c.value == v))
                    .unwrap_or(0);
                let val_label = list
                    .get(c_idx)
                    .map(|c| c.label.to_owned())
                    .unwrap_or_else(|| "Default".to_owned());
                let next_val = list
                    .get((c_idx + 1) % list.len().max(1))
                    .map(|c| c.value.to_owned())
                    .unwrap_or_default();
                widgets::gta_list_row(
                    format!("opt-row-{key}"),
                    label,
                    Some(val_label),
                    Some(format!("{} / {}", c_idx + 1, list.len())),
                    true,
                    None,
                    selected,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.options_row_idx = i;
                    this.set_option_choice(&key, &next_val, cx);
                }))
                .into_any_element()
            } else {
                let val_str = current_val.unwrap_or_default();
                widgets::gta_input_row(
                    format!("opt-row-{key}"),
                    label,
                    &val_str,
                    "Type value",
                    selected,
                    typing,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.options_row_idx = i;
                    this.search_focus = Some(SearchFocus::OptionEdit(key.clone()));
                    cx.notify();
                }))
                .into_any_element()
            }
        })
        .collect();

    let active_flag = state.flags.get(sel_idx);
    let detail_title = active_flag
        .map(|f| {
            if f.label.trim().is_empty() {
                f.key.to_uppercase()
            } else {
                f.label.to_uppercase()
            }
        })
        .unwrap_or_else(|| state.port_name.to_uppercase());
    let detail_body = active_flag
        .map(|f| {
            if f.desc.trim().is_empty() {
                format!("Environment key: {}", f.key)
            } else {
                f.desc.clone()
            }
        })
        .unwrap_or_else(|| "No configurable launch flags found for this port.".to_owned());
    let detail_key = active_flag.map(|f| f.key.clone()).unwrap_or_default();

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
                .w(px(500.0))
                .min_w(px(360.0))
                .max_w(px(540.0))
                .flex_shrink_0()
                .h_full()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .id("opt-scroll")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .track_scroll(&app.options_scroll)
                        .children(rows),
                )
                .child(widgets::gta_counter(sel_idx + 1, total)),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(320.0))
                .max_w(px(680.0))
                .pt(px(8.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(widgets::gta_detail_header(detail_title))
                .child(widgets::gta_detail_body(detail_body))
                .when(!detail_key.is_empty(), |el| {
                    el.child(widgets::gta_detail_body(format!("Variable: {detail_key}")))
                })
                .child(
                    div()
                        .pt(px(12.0))
                        .flex()
                        .gap(px(10.0))
                        .child(
                            widgets::gta_action_button("opt-save", "SAVE CHANGES", true, false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_options_drawer(cx);
                                })),
                        )
                        .child(
                            widgets::gta_action_button("opt-cancel", "DISCARD", false, false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.options_state = None;
                                    this.search_focus = None;
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .into_any_element()
}

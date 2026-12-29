//! Authentic GTA VI in-game UI widgets — strictly 0px sharp geometry (except pill toggle).

use gpui::prelude::*;
use gpui::{
    AnyElement, Div, FontWeight, PathBuilder, Role, SharedString, Stateful, canvas, div,
    linear_color_stop, linear_gradient, point, px, rgb, rgba,
};

use super::theme::{self, colors};

/// Sharp 0px GTA VI tab button matching the real pause/settings screen.
pub fn gta_tab(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(id.into())
        .role(Role::Tab)
        .aria_label(label.clone())
        .cursor_pointer()
        .h(px(26.0))
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if active {
            rgb(colors::INK_WHITE)
        } else {
            rgba(colors::TAB_INACTIVE_BG)
        })
        .font_family(theme::display())
        .text_size(px(12.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(if active {
            colors::INK_DARK
        } else {
            colors::INK_WHITE
        }))
        .hover(|s| {
            if active {
                s
            } else {
                s.bg(rgba(colors::TAB_INACTIVE_HOVER))
            }
        })
        .child(label)
}

/// Iconic 0px sharp solid-white PLAY button for the front wallpaper screen.
pub fn gta_play_cta(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    is_danger: bool,
) -> Stateful<Div> {
    let label = label.into();
    let (bg, fg) = if is_danger {
        (colors::DANGER_RED, colors::INK_WHITE)
    } else {
        (colors::INK_WHITE, colors::INK_DARK)
    };
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(label.clone())
        .cursor_pointer()
        .h(px(48.0))
        .px(px(52.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .font_family(theme::display())
        .text_size(px(20.0))
        .font_weight(FontWeight::BOLD)
        .hover(|s| s.opacity(0.90))
        .active(|s| s.opacity(0.74))
        .child(label)
}

/// Sharp 0px GTA VI action row / button inside right-hand detail menus.
pub fn gta_action_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    primary: bool,
    danger: bool,
) -> Stateful<Div> {
    let label = label.into();
    let (bg, fg) = if danger {
        (rgba(0xFF547033), colors::INK_WHITE)
    } else if primary {
        (rgba(0xFFFFFFFF), colors::INK_DARK)
    } else {
        (rgba(colors::TAB_INACTIVE_BG), colors::INK_WHITE)
    };
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(label.clone())
        .cursor_pointer()
        .h(px(36.0))
        .px(px(18.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(bg)
        .border_1()
        .border_color(if danger {
            rgba(0xFF5470AA)
        } else if primary {
            rgb(colors::INK_WHITE)
        } else {
            rgba(colors::HAIRLINE)
        })
        .font_family(theme::display())
        .text_size(px(13.0))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(fg))
        .hover(|s| {
            if primary {
                s.opacity(0.88)
            } else {
                s.bg(rgba(colors::TAB_INACTIVE_HOVER))
                    .border_color(rgba(colors::HAIRLINE_STRONG))
            }
        })
        .active(|s| s.opacity(0.72))
        .child(label)
}

/// The signature GTA VI `Off / On` pill switch — the single rounded element matching the real UI.
pub fn gta_toggle(on: bool, row_selected: bool) -> Div {
    let (track_bg, knob_bg) = if row_selected {
        if on {
            (rgb(colors::INK_DARK), rgb(colors::INK_WHITE))
        } else {
            (rgba(0x160A1D28), rgb(colors::INK_WHITE))
        }
    } else if on {
        (rgba(colors::TOGGLE_ON_BG), rgb(colors::VICE_PLUM_MID))
    } else {
        (rgba(colors::TOGGLE_OFF_BG), rgba(0xFFFFFFCC))
    };

    let mut track = div()
        .w(px(40.0))
        .h(px(20.0))
        .p(px(2.0))
        .rounded(px(999.0))
        .bg(track_bg)
        .border_1()
        .border_color(if row_selected {
            rgba(0x160A1D55)
        } else {
            rgba(colors::HAIRLINE_STRONG)
        })
        .flex()
        .items_center()
        .justify_start();
    if on {
        track = track.justify_end();
    }
    track.child(div().size(px(14.0)).rounded(px(999.0)).bg(knob_bg))
}

/// Authentic 0px GTA VI scroll-menu row:
/// - Unselected: transparent + crisp 1px bottom hairline + white ink.
/// - Selected: solid pure-white 0px bar fading slightly on the right + dark ink.
pub fn gta_list_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    value: Option<String>,
    counter: Option<String>,
    has_arrows: bool,
    toggle: Option<bool>,
    selected: bool,
) -> Stateful<Div> {
    let label = label.into();
    let fg = if selected {
        colors::INK_DARK
    } else {
        colors::INK_WHITE
    };
    let fg_muted = if selected {
        colors::INK_DARK_MUTED
    } else {
        colors::INK_MUTED
    };

    let mut right = div().flex().items_center().gap(px(14.0));
    if let Some(val) = value {
        right = right.child(
            div()
                .font_family(theme::body())
                .text_size(px(14.5))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgb(fg))
                .child(val),
        );
    }
    if let Some(cnt) = counter {
        right = right.child(
            div()
                .font_family(theme::mono())
                .text_size(px(12.0))
                .text_color(rgb(fg_muted))
                .child(cnt),
        );
    }
    if has_arrows {
        right = right.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .font_family(theme::display())
                .text_size(px(14.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(fg_muted))
                .child("<")
                .child(">"),
        );
    }
    if let Some(on) = toggle {
        right = right.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .font_family(theme::body())
                        .text_size(px(14.0))
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(rgb(fg))
                        .child(if on { "On" } else { "Off" }),
                )
                .child(gta_toggle(on, selected)),
        );
    }

    let mut row = div()
        .id(id.into())
        .role(Role::Button)
        .cursor_pointer()
        .w_full()
        .h(px(44.0))
        .flex_shrink_0()
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0));

    if selected {
        row = row.bg(linear_gradient(
            90.0,
            linear_color_stop(rgb(colors::INK_WHITE), 0.0),
            linear_color_stop(rgba(colors::WHITE_BAR_EDGE), 1.0),
        ));
    } else {
        row = row
            .border_b_1()
            .border_color(rgba(colors::HAIRLINE))
            .hover(|s| s.bg(rgba(colors::ROW_HOVER_BG)));
    }

    row.child(
        div()
            .font_family(theme::body())
            .text_size(px(15.0))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(rgb(fg))
            .child(label),
    )
    .child(right)
}

/// Floating right-hand description header (zero card/box, uppercase condensed + 1px hairline).
pub fn gta_detail_header(title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .font_family(theme::display())
                .text_size(px(20.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::INK_WHITE))
                .child(title.into()),
        )
        .child(div().w_full().h(px(1.0)).bg(rgba(colors::HAIRLINE_STRONG)))
}

/// Floating right-hand description paragraph.
pub fn gta_detail_body(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(theme::body())
        .text_size(px(14.5))
        .line_height(gpui::relative(1.45))
        .text_color(rgb(colors::INK_SOFT))
        .child(text.into())
}

/// Tabular bottom-left list counter (exact `21 / 25` style from GTA VI screenshot).
pub fn gta_counter(current: usize, total: usize) -> Div {
    let shown = if total == 0 { 0 } else { current.min(total) };
    div()
        .font_family(theme::mono())
        .text_size(px(12.5))
        .text_color(rgb(colors::INK_SOFT))
        .child(format!("{shown}  /  {total}"))
}

/// Compact keycap badge for tabs (`[Q]`, `[E]`) and bottom-right prompts.
pub fn gta_keycap(key: &'static str) -> Div {
    div()
        .px(px(6.0))
        .py(px(1.5))
        .border_1()
        .border_color(rgba(colors::HAIRLINE_STRONG))
        .bg(rgba(colors::KEYCAP_BG))
        .font_family(theme::display())
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(colors::INK_WHITE))
        .child(key)
}

/// Clickable bottom-right GTA VI prompt item (e.g. `OPTIONS [O]`).
pub fn gta_prompt(
    id: impl Into<SharedString>,
    label: &'static str,
    key: &'static str,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .role(Role::Button)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(6.0))
        .opacity(0.92)
        .hover(|s| s.opacity(1.0))
        .child(
            div()
                .font_family(theme::display())
                .text_size(px(12.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::INK_WHITE))
                .child(label),
        )
        .child(gta_keycap(key))
}

/// Sharp 0px inline search/text row inside GTA VI scroll menus.
pub fn gta_input_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    value: &str,
    placeholder: impl Into<SharedString>,
    selected: bool,
    typing: bool,
) -> Stateful<Div> {
    let display_val = if value.is_empty() {
        placeholder.into().to_string()
    } else {
        value.to_owned()
    };
    let val_text = if typing {
        format!("{display_val}_")
    } else {
        display_val
    };
    let fg = if selected {
        colors::INK_DARK
    } else {
        colors::INK_WHITE
    };
    let val_fg = if selected {
        if value.is_empty() && !typing {
            colors::INK_DARK_MUTED
        } else {
            colors::INK_DARK
        }
    } else if value.is_empty() && !typing {
        colors::INK_MUTED
    } else {
        colors::INK_WHITE
    };

    let mut row = div()
        .id(id.into())
        .role(Role::Button)
        .cursor_text()
        .w_full()
        .h(px(44.0))
        .flex_shrink_0()
        .px(px(14.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0));
    if selected {
        row = row.bg(linear_gradient(
            90.0,
            linear_color_stop(rgb(colors::INK_WHITE), 0.0),
            linear_color_stop(rgba(colors::WHITE_BAR_EDGE), 1.0),
        ));
    } else {
        row = row.border_b_1().border_color(rgba(colors::HAIRLINE));
    }
    row.child(
        div()
            .font_family(theme::body())
            .text_size(px(15.0))
            .font_weight(if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(rgb(fg))
            .child(label.into()),
    )
    .child(
        div()
            .font_family(theme::mono())
            .text_size(px(12.5))
            .text_color(rgb(val_fg))
            .child(val_text),
    )
}

/// Sharp 0px horizontal progress bar floating over blurred artwork.
pub fn gta_bar(ratio: f32, fill: u32, height_px: f32) -> Div {
    let pct = ratio.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(height_px))
        .bg(rgba(colors::HAIRLINE))
        .child(div().h_full().w(gpui::relative(pct)).bg(rgb(fill)))
}

/// Clean floating metric block (zero card box).
pub fn gta_metric(value: impl Into<SharedString>, label: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .font_family(theme::display())
                .text_size(px(24.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::INK_WHITE))
                .child(value.into()),
        )
        .child(
            div()
                .font_family(theme::display())
                .text_size(px(10.5))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::INK_MUTED))
                .child(label),
        )
}

/// Minimalist transparent hardware-canvas line chart floating over the blurred backdrop.
pub fn gta_line_chart(
    series: Vec<(Vec<f64>, u32, f32)>,
    max_y: f64,
    height_px: f32,
) -> AnyElement {
    let max_val = max_y.max(1.0);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            if width <= 4.0 || height <= 4.0 {
                return;
            }
            let origin = bounds.origin;
            let at = |x: f32, y: f32| origin + point(px(x), px(y));

            let mut grid = PathBuilder::stroke(px(1.0));
            for i in 1..=2 {
                let y = height * (i as f32 / 3.0);
                grid.move_to(at(0.0, y));
                grid.line_to(at(width, y));
            }
            if let Ok(path) = grid.build() {
                window.paint_path(path, rgba(0xFFFFFF26));
            }

            for (vals, color, thickness) in &series {
                if vals.len() < 2 {
                    continue;
                }
                let mut builder = PathBuilder::stroke(px(*thickness));
                for (i, v) in vals.iter().enumerate() {
                    let x = i as f32 / (vals.len() - 1) as f32 * width;
                    let norm = (*v / max_val).clamp(0.0, 1.0) as f32;
                    let y = height - 4.0 - norm * (height - 8.0);
                    if i == 0 {
                        builder.move_to(at(x, y));
                    } else {
                        builder.line_to(at(x, y));
                    }
                }
                if let Ok(path) = builder.build() {
                    window.paint_path(path, rgb(*color));
                }
            }
        },
    )
    .w_full()
    .h(px(height_px))
    .into_any_element()
}

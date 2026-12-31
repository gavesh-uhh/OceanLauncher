//! GALLERY — 3-column GTA VI masonry photo grid + right-hand floating inspector & share controls.
//! Automatically extracts embedded JPEGs from in-game phone `ASAV` containers and PNG screenshots.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, div, img, linear_color_stop, linear_gradient, px,
    rgb, rgba,
};
use ocean_services::gallery::{self, GalleryPhoto, PhotoSourceKind};

use super::super::app::OceanApp;
use super::super::theme::{self, colors};
use super::super::widgets;

const MASONRY_COLS: usize = 3;
const TILE_GAP: f32 = 10.0;
const BASE_COL_W: f32 = 250.0;

pub fn handle_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    let total = app.gallery_photos.len();
    if total == 0 {
        return;
    }
    let next = match key {
        "left" => Some(app.gallery_idx.saturating_sub(1)),
        "right" => Some((app.gallery_idx + 1).min(total - 1)),
        "up" => Some(app.gallery_idx.saturating_sub(MASONRY_COLS)),
        "down" => Some((app.gallery_idx + MASONRY_COLS).min(total - 1)),
        "x" => {
            app.export_selected_photo(cx);
            None
        }
        "enter" => {
            app.open_selected_photo_external(cx);
            None
        }
        _ => None,
    };
    if let Some(idx) = next {
        app.gallery_idx = idx;
        app.ensure_gallery_photo_decoded(idx, cx);
        cx.notify();
    }
}

fn format_bytes(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

fn tile_height(idx: usize, photo: &GalleryPhoto) -> f32 {
    if photo.width > 0 && photo.height > 0 {
        let ratio = photo.height as f32 / photo.width as f32;
        // Uniform 16:9 phone camera shots get subtle editorial masonry rhythm; other ratios use true aspect.
        let is_16_9 = (ratio - (9.0 / 16.0)).abs() < 0.04;
        if is_16_9 {
            return match idx % 5 {
                0 => 190.0,
                2 => 162.0,
                _ => 140.0,
            };
        }
        (BASE_COL_W * ratio).clamp(128.0, 260.0)
    } else {
        152.0
    }
}

fn pack_masonry<'a>(photos: &'a [GalleryPhoto]) -> [Vec<(usize, &'a GalleryPhoto, f32)>; MASONRY_COLS] {
    let mut cols: [Vec<(usize, &'a GalleryPhoto, f32)>; MASONRY_COLS] = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let mut heights = [0.0_f32; MASONRY_COLS];

    for (idx, photo) in photos.iter().enumerate() {
        let target_col = (0..MASONRY_COLS)
            .min_by(|&a, &b| heights[a].total_cmp(&heights[b]))
            .unwrap_or(0);
        let h = tile_height(idx, photo);
        cols[target_col].push((idx, photo, h));
        heights[target_col] += h + TILE_GAP;
    }

    cols
}

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let total = app.gallery_photos.len();
    let sel_idx = app.gallery_idx.min(total.saturating_sub(1));
    let selected = app.gallery_photos.get(sel_idx);

    let grid_area: AnyElement = if total == 0 {
        let folder = gallery::default_larp_data_dir()
            .map(|d| d.join("7952987A").join("storage").display().to_string())
            .unwrap_or_else(|| "Not available on this OS".to_owned());
        div()
            .flex_1()
            .min_w(px(420.0))
            .max_w(px(860.0))
            .pt(px(16.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(widgets::gta_detail_header(if app.gallery_loading {
                "SCANNING PHOTOS..."
            } else {
                "NO PHOTOS FOUND"
            }))
            .child(widgets::gta_detail_body(
                "Take photos using the in-game phone camera or save screenshots to browse, copy, and export them here.",
            ))
            .child(
                div()
                    .font_family(theme::mono())
                    .text_size(px(11.5))
                    .text_color(rgb(colors::INK_MUTED))
                    .child(format!("Checked: {folder}")),
            )
            .child(
                widgets::gta_action_button("gal-refresh-empty", "RESCAN", true, false)
                    .w(px(140.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reload_gallery_async(cx);
                    })),
            )
            .into_any_element()
    } else {
        let packed = pack_masonry(&app.gallery_photos);
        let columns = packed.into_iter().map(|col_items| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(TILE_GAP))
                .children(col_items.into_iter().map(|(idx, photo, h)| {
                    let active = idx == sel_idx;
                    let thumb = app.gallery_decoded.get(&photo.id).cloned();
                    let tag = photo.source_kind.short_tag();
                    let res = if photo.width > 0 && photo.height > 0 {
                        format!("{}x{}", photo.width, photo.height)
                    } else {
                        String::new()
                    };

                    let mut tile = div()
                        .id(format!("gal-tile-{}", photo.id))
                        .relative()
                        .cursor_pointer()
                        .w_full()
                        .h(px(h))
                        .bg(rgba(0x0B050FBB))
                        .overflow_hidden()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.gallery_idx = idx;
                            this.ensure_gallery_photo_decoded(idx, cx);
                            cx.notify();
                        }));

                    if active {
                        tile = tile.border_2().border_color(rgb(colors::INK_WHITE));
                    } else {
                        tile = tile
                            .border_1()
                            .border_color(rgba(colors::HAIRLINE))
                            .hover(|s| s.border_color(rgba(colors::HAIRLINE_STRONG)));
                    }

                    tile = tile.child(if let Some(handle) = thumb {
                        img(handle)
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .into_any_element()
                    } else {
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(theme::mono())
                            .text_size(px(10.5))
                            .text_color(rgb(colors::INK_MUTED))
                            .child("Loading...")
                            .into_any_element()
                    });

                    tile = tile.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(40.0))
                            .px(px(8.0))
                            .pb(px(5.0))
                            .bg(linear_gradient(
                                0.0,
                                linear_color_stop(rgba(0x08040CCC), 0.0),
                                linear_color_stop(rgba(0x08040C00), 1.0),
                            ))
                            .flex()
                            .items_end()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(theme::display())
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(if active {
                                        colors::INK_WHITE
                                    } else {
                                        colors::INK_SOFT
                                    }))
                                    .child(tag),
                            )
                            .child(
                                div()
                                    .font_family(theme::mono())
                                    .text_size(px(9.5))
                                    .text_color(rgb(colors::INK_MUTED))
                                    .child(res),
                            ),
                    );

                    tile
                }))
        });

        div()
            .flex_1()
            .min_w(px(480.0))
            .max_w(px(860.0))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .id("gallery-scroll")
                    .w_full()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .track_scroll(&app.gallery_scroll)
                    .pr(px(10.0))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_start()
                            .gap(px(TILE_GAP))
                            .children(columns),
                    ),
            )
            .child(widgets::gta_counter(sel_idx + 1, total))
            .into_any_element()
    };

    let inspector: Option<AnyElement> = selected.map(|photo| {
        let preview = app.gallery_decoded.get(&photo.id).cloned();
        let is_phone = photo.source_kind == PhotoSourceKind::PhoneCamera;
        let (out_w, out_h) = gallery::enhanced_dimensions(photo);
        let mut meta_parts = vec![photo.source_kind.label().to_owned()];
        if photo.width > 0 && photo.height > 0 {
            if out_w > photo.width {
                meta_parts.push(format!(
                    "{} x {} (exports {} x {})",
                    photo.width, photo.height, out_w, out_h
                ));
            } else {
                meta_parts.push(format!("{} x {}", photo.width, photo.height));
            }
        }
        meta_parts.push(photo.created_text.clone());
        if let Some(gt) = &photo.game_time_text {
            meta_parts.push(gt.clone());
        }
        meta_parts.push(format_bytes(photo.image_bytes_len));

        let storage_note = match photo.source_kind {
            PhotoSourceKind::PhoneCamera => format!("Container: {}", photo.path.display()),
            PhotoSourceKind::Screenshot => format!("File: {}", photo.path.display()),
        };

        div()
            .id("gallery-inspector-scroll")
            .w(px(380.0))
            .max_w(px(420.0))
            .flex_shrink_0()
            .h_full()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .pt(px(4.0))
            .pr(px(8.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(widgets::gta_detail_header(photo.title.to_uppercase()))
            .child(
                div()
                    .w_full()
                    .h(px(214.0))
                    .bg(rgba(0x0B050FBB))
                    .border_1()
                    .border_color(rgba(colors::HAIRLINE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .child(if let Some(handle) = preview {
                        img(handle)
                            .size_full()
                            .object_fit(ObjectFit::Contain)
                            .into_any_element()
                    } else {
                        div()
                            .font_family(theme::mono())
                            .text_size(px(11.5))
                            .text_color(rgb(colors::INK_MUTED))
                            .child("Decoding preview...")
                            .into_any_element()
                    }),
            )
            .child(widgets::gta_detail_body(meta_parts.join("  ·  ")))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(
                        widgets::gta_action_button("gal-copy", "COPY TO CLIPBOARD", true, false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_selected_photo_clipboard(cx);
                            })),
                    )
                    .child(
                        widgets::gta_action_button("gal-export", "EXPORT PNG", false, false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_selected_photo(cx);
                            })),
                    )
                    .when(is_phone, |el| {
                        el.child(
                            widgets::gta_action_button("gal-export-raw", "EXPORT RAW", false, false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.export_selected_photo_raw(cx);
                                })),
                        )
                    })
                    .child(
                        widgets::gta_action_button("gal-open", "OPEN IN PHOTOS", false, false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_selected_photo_external(cx);
                            })),
                    )
                    .child(
                        widgets::gta_action_button(
                            "gal-export-all",
                            format!("EXPORT ALL ({total})"),
                            false,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_all_gallery_photos(cx);
                        })),
                    )
                    .child(
                        widgets::gta_action_button("gal-folder", "SOURCE FOLDER", false, false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_gallery_source_folder(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(rgba(colors::HAIRLINE))
                    .font_family(theme::mono())
                    .text_size(px(10.5))
                    .text_color(rgb(colors::INK_MUTED))
                    .child(storage_note),
            )
            .child(widgets::gta_detail_body(format!(
                "Export: {}",
                gallery::suggested_filename(photo)
            )))
            .into_any_element()
    });

    div()
        .w_full()
        .max_w(px(1380.0))
        .h_full()
        .px(px(48.0))
        .pt(px(14.0))
        .flex()
        .gap(px(40.0))
        .child(grid_area)
        .when_some(inspector, |el, panel| el.child(panel))
        .into_any_element()
}

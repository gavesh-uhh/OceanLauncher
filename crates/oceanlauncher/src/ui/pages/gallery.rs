//! GALLERY GTA VI scroll menu — view, copy-to-clipboard, open, and export in-game phone photos
//! and screenshots straight out of the game's storage containers.

use gpui::prelude::*;
use gpui::{AnyElement, Context, ObjectFit, div, img, px, rgb, rgba};
use ocean_services::gallery::{self, PhotoSourceKind};

use super::super::app::OceanApp;
use super::super::theme::{self, colors};
use super::super::widgets;

pub fn handle_key(app: &mut OceanApp, key: &str, cx: &mut Context<OceanApp>) {
    let total = app.gallery_photos.len();
    if total == 0 {
        return;
    }
    match key {
        "up" => {
            app.gallery_idx = app.gallery_idx.saturating_sub(1);
            app.gallery_scroll.scroll_to_item(app.gallery_idx);
            app.ensure_gallery_photo_decoded(app.gallery_idx, cx);
            if app.gallery_idx > 0 {
                app.ensure_gallery_photo_decoded(app.gallery_idx - 1, cx);
            }
            cx.notify();
        }
        "down" => {
            app.gallery_idx = (app.gallery_idx + 1).min(total - 1);
            app.gallery_scroll.scroll_to_item(app.gallery_idx);
            app.ensure_gallery_photo_decoded(app.gallery_idx, cx);
            if app.gallery_idx + 1 < total {
                app.ensure_gallery_photo_decoded(app.gallery_idx + 1, cx);
            }
            cx.notify();
        }
        "x" => app.export_selected_photo(cx),
        "enter" => app.open_selected_photo_external(cx),
        _ => {}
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

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let total = app.gallery_photos.len();
    let sel_idx = app.gallery_idx.min(total.saturating_sub(1));
    let selected = app.gallery_photos.get(sel_idx);

    let list_items = app.gallery_photos.iter().enumerate().map(|(i, photo)| {
        let active = i == sel_idx;
        let meta = if photo.width > 0 && photo.height > 0 {
            format!("{}x{}", photo.width, photo.height)
        } else {
            photo.created_text.clone()
        };
        widgets::gta_list_row(
            format!("gal-row-{}", photo.id),
            photo.title.clone(),
            Some(photo.source_kind.short_tag().to_owned()),
            Some(meta),
            false,
            None,
            active,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.gallery_idx = i;
            this.ensure_gallery_photo_decoded(i, cx);
            if i + 1 < this.gallery_photos.len() {
                this.ensure_gallery_photo_decoded(i + 1, cx);
            }
            cx.notify();
        }))
    });

    let detail: AnyElement = if let Some(photo) = selected {
        let preview = app.gallery_decoded.get(&photo.id).cloned();
        let export_label = if photo.extension() == "png" {
            "EXPORT PNG"
        } else {
            "EXPORT JPG"
        };
        let mut meta_parts = vec![photo.source_kind.label().to_owned()];
        if photo.width > 0 && photo.height > 0 {
            meta_parts.push(format!("{} x {}", photo.width, photo.height));
        }
        meta_parts.push(photo.created_text.clone());
        if let Some(gt) = &photo.game_time_text {
            meta_parts.push(gt.clone());
        }
        meta_parts.push(format_bytes(photo.image_bytes_len));

        let storage_note = match photo.source_kind {
            PhotoSourceKind::PhoneCamera => {
                format!("Container: {}", photo.path.display())
            }
            PhotoSourceKind::Screenshot => {
                format!("File: {}", photo.path.display())
            }
        };

        let preview_box = div()
            .w_full()
            .h(px(340.0))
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
                    .text_size(px(12.0))
                    .text_color(rgb(colors::INK_MUTED))
                    .child("Decoding preview...")
                    .into_any_element()
            });

        let actions = div()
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
                widgets::gta_action_button("gal-export", export_label, false, false).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.export_selected_photo(cx);
                    }),
                ),
            )
            .child(
                widgets::gta_action_button("gal-open", "OPEN IN PHOTOS", false, false).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.open_selected_photo_external(cx);
                    }),
                ),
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
                widgets::gta_action_button("gal-folder", "SOURCE FOLDER", false, false).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.open_gallery_source_folder(cx);
                    }),
                ),
            );

        div()
            .id("gallery-detail-scroll")
            .flex_1()
            .min_w(px(360.0))
            .max_w(px(760.0))
            .min_h(px(0.0))
            .h_full()
            .overflow_y_scroll()
            .pt(px(8.0))
            .pr(px(16.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(widgets::gta_detail_header(photo.title.to_uppercase()))
            .child(preview_box)
            .child(widgets::gta_detail_body(meta_parts.join("  ·  ")))
            .child(actions)
            .child(
                div()
                    .pt(px(6.0))
                    .border_t_1()
                    .border_color(rgba(colors::HAIRLINE))
                    .font_family(theme::mono())
                    .text_size(px(11.0))
                    .text_color(rgb(colors::INK_MUTED))
                    .child(storage_note),
            )
            .child(widgets::gta_detail_body(format!(
                "Export filename: {}",
                gallery::suggested_filename(photo)
            )))
            .into_any_element()
    } else {
        let folder = gallery::default_larp_data_dir()
            .map(|d| d.join("7952987A").join("storage").display().to_string())
            .unwrap_or_else(|| "Not available on this OS".to_owned());
        div()
            .flex_1()
            .min_w(px(360.0))
            .max_w(px(760.0))
            .pt(px(8.0))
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
                widgets::gta_action_button("gal-refresh", "RESCAN", true, false)
                    .w(px(140.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reload_gallery_async(cx);
                    })),
            )
            .into_any_element()
    };

    div()
        .w_full()
        .max_w(px(1380.0))
        .h_full()
        .px(px(48.0))
        .pt(px(16.0))
        .flex()
        .gap(px(48.0))
        .child(
            div()
                .w(px(440.0))
                .min_w(px(320.0))
                .max_w(px(480.0))
                .flex_shrink_0()
                .h_full()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .id("gallery-scroll")
                        .w_full()
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .track_scroll(&app.gallery_scroll)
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

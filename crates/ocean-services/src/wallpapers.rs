//! Pure-safe-Rust GTA VI wallpaper downloader and Vice-plum / PLAY-bottom blur generator.
//!
//! Fetches the 6 official HD artworks directly from Rockstar Games on first launch
//! so GitHub releases work out of the box with zero Python or manual scripts.

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
use ocean_core::settings::Settings;

use crate::{net, store};

pub const BASE_URL: &str = "https://www.rockstargames.com/VI/_next/static/media/";
pub const TARGET_W: u32 = 1920;
pub const TARGET_H: u32 = 1080;
const BLUR_OUT_W: u32 = 960;
const BLUR_OUT_H: u32 = 540;
const BLUR_WORK_W: u32 = 480;
const BLUR_WORK_H: u32 = 270;

const BROWSER_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0 Safari/537.36";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallpaperSource {
    pub id: &'static str,
    pub filename: &'static str,
}

pub const SOURCES: [WallpaperSource; 6] = [
    WallpaperSource {
        id: "wall_01",
        filename: "desktop.00.5pzu2sm-z4.jpg",
    },
    WallpaperSource {
        id: "wall_02",
        filename: "desktop.0iky3x6.hl8fo.jpg",
    },
    WallpaperSource {
        id: "wall_03",
        filename: "an-extended-look.0ijbsha5fo1te.jpg",
    },
    WallpaperSource {
        id: "wall_04",
        filename: "launch-trailer.0.fbrrtu5j-9_.jpg",
    },
    WallpaperSource {
        id: "wall_05",
        filename: "poster_full.0az_iud2g3y4j.jpg",
    },
    WallpaperSource {
        id: "wall_06",
        filename: "Vintage_Vice_City_Pack_Bg.0sr9f_qpgzybu.jpg",
    },
];

/// Returns sources ordered with `wall_03` first (the default front-screen artwork).
pub fn fetch_order() -> [WallpaperSource; 6] {
    [
        SOURCES[2],
        SOURCES[0],
        SOURCES[1],
        SOURCES[3],
        SOURCES[4],
        SOURCES[5],
    ]
}

/// Writable wallpaper cache folder (`<local_root>/wallpapers`, works in portable mode too).
pub fn wallpapers_dir(local_root: &Path) -> PathBuf {
    local_root.join("wallpapers")
}

/// Returns `true` when `{id}.jpg`, `{id}_blur.jpg`, and `{id}_play_blur.png` all exist in `dir`.
pub fn has_wallpaper_set(dir: &Path, id: &str) -> bool {
    dir.join(format!("{id}.jpg")).is_file()
        && dir.join(format!("{id}_blur.jpg")).is_file()
        && dir.join(format!("{id}_play_blur.png")).is_file()
}

/// Center-crops `img` to 16:9 and scales it to `1920x1080`.
pub fn center_crop_16_9(img: &DynamicImage) -> RgbImage {
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let target_ratio = f64::from(TARGET_W) / f64::from(TARGET_H);
    let ratio = f64::from(w) / f64::from(h.max(1));

    let cropped = if ratio > target_ratio {
        let new_w = ((f64::from(h) * target_ratio).round() as u32).clamp(1, w);
        let left = (w - new_w) / 2;
        image::imageops::crop_imm(&rgb, left, 0, new_w, h).to_image()
    } else if ratio < target_ratio {
        let new_h = ((f64::from(w) / target_ratio).round() as u32).clamp(1, h);
        let top = (h - new_h) / 2;
        image::imageops::crop_imm(&rgb, 0, top, w, new_h).to_image()
    } else {
        rgb
    };

    image::imageops::resize(&cropped, TARGET_W, TARGET_H, FilterType::CatmullRom)
}

/// Safe O(1)-per-pixel separable box blur; 3 passes closely approximate a Gaussian blur.
fn box_blur_rgb(src: &RgbImage, radius: usize, passes: usize) -> RgbImage {
    let (w, h) = src.dimensions();
    let wi = w as usize;
    let hi = h as usize;
    if wi == 0 || hi == 0 || radius == 0 || passes == 0 {
        return src.clone();
    }

    let mut cur = src.clone().into_raw();
    let mut tmp = vec![0u8; cur.len()];
    let denom = (radius * 2 + 1) as u32;

    for _ in 0..passes {
        // Horizontal pass
        for y in 0..hi {
            let row = y * wi * 3;
            let mut sum_r: u32 = 0;
            let mut sum_g: u32 = 0;
            let mut sum_b: u32 = 0;
            for k in 0..denom as usize {
                let x = (k as isize - radius as isize).clamp(0, (wi - 1) as isize) as usize;
                let idx = row + x * 3;
                sum_r += u32::from(cur[idx]);
                sum_g += u32::from(cur[idx + 1]);
                sum_b += u32::from(cur[idx + 2]);
            }
            for x in 0..wi {
                let out_idx = row + x * 3;
                tmp[out_idx] = (sum_r / denom) as u8;
                tmp[out_idx + 1] = (sum_g / denom) as u8;
                tmp[out_idx + 2] = (sum_b / denom) as u8;

                let old_x = (x as isize - radius as isize).clamp(0, (wi - 1) as isize) as usize;
                let new_x = (x as isize + radius as isize + 1).clamp(0, (wi - 1) as isize) as usize;
                let old_i = row + old_x * 3;
                let new_i = row + new_x * 3;
                sum_r = sum_r + u32::from(cur[new_i]) - u32::from(cur[old_i]);
                sum_g = sum_g + u32::from(cur[new_i + 1]) - u32::from(cur[old_i + 1]);
                sum_b = sum_b + u32::from(cur[new_i + 2]) - u32::from(cur[old_i + 2]);
            }
        }

        // Vertical pass
        for x in 0..wi {
            let mut sum_r: u32 = 0;
            let mut sum_g: u32 = 0;
            let mut sum_b: u32 = 0;
            for k in 0..denom as usize {
                let y = (k as isize - radius as isize).clamp(0, (hi - 1) as isize) as usize;
                let idx = (y * wi + x) * 3;
                sum_r += u32::from(tmp[idx]);
                sum_g += u32::from(tmp[idx + 1]);
                sum_b += u32::from(tmp[idx + 2]);
            }
            for y in 0..hi {
                let out_idx = (y * wi + x) * 3;
                cur[out_idx] = (sum_r / denom) as u8;
                cur[out_idx + 1] = (sum_g / denom) as u8;
                cur[out_idx + 2] = (sum_b / denom) as u8;

                let old_y = (y as isize - radius as isize).clamp(0, (hi - 1) as isize) as usize;
                let new_y = (y as isize + radius as isize + 1).clamp(0, (hi - 1) as isize) as usize;
                let old_i = (old_y * wi + x) * 3;
                let new_i = (new_y * wi + x) * 3;
                sum_r = sum_r + u32::from(tmp[new_i]) - u32::from(tmp[old_i]);
                sum_g = sum_g + u32::from(tmp[new_i + 1]) - u32::from(tmp[old_i + 1]);
                sum_b = sum_b + u32::from(tmp[new_i + 2]) - u32::from(tmp[old_i + 2]);
            }
        }
    }

    RgbImage::from_raw(w, h, cur).expect("buffer size unchanged")
}

/// Builds the 960x540 frosted Vice-plum blurred backdrop used behind every menu tab.
pub fn make_blur_backdrop(sharp: &RgbImage) -> RgbImage {
    let small = image::imageops::resize(sharp, BLUR_WORK_W, BLUR_WORK_H, FilterType::Triangle);
    let mut blurred = box_blur_rgb(&small, 9, 3);

    // Match scripts/fetch-wallpapers.py diagonal Vice plum-magenta gradient:
    // Bottom-left (52, 22, 68) -> Mid (112, 48, 114) -> Top-right (164, 76, 154)
    let c0 = [52.0_f32, 22.0, 68.0];
    let c1 = [112.0_f32, 48.0, 114.0];
    let c2 = [164.0_f32, 76.0, 154.0];

    let (w, h) = blurred.dimensions();
    let wm = (w.saturating_sub(1)).max(1) as f32;
    let hm = (h.saturating_sub(1)).max(1) as f32;

    for (x, y, px) in blurred.enumerate_pixels_mut() {
        // Brightness 0.82
        let r0 = f32::from(px[0]) * 0.82;
        let g0 = f32::from(px[1]) * 0.82;
        let b0 = f32::from(px[2]) * 0.82;

        // Saturation 1.18 (luma coefficients matching PIL ImageEnhance.Color)
        let luma = 0.299 * r0 + 0.587 * g0 + 0.114 * b0;
        let r1 = (luma + (r0 - luma) * 1.18).clamp(0.0, 255.0);
        let g1 = (luma + (g0 - luma) * 1.18).clamp(0.0, 255.0);
        let b1 = (luma + (b0 - luma) * 1.18).clamp(0.0, 255.0);

        let nx = x as f32 / wm;
        let ny = 1.0 - (y as f32 / hm);
        let t = 0.55 * nx + 0.45 * ny;
        let (gr, gg, gb) = if t < 0.5 {
            let u = t * 2.0;
            (
                c0[0] + (c1[0] - c0[0]) * u,
                c0[1] + (c1[1] - c0[1]) * u,
                c0[2] + (c1[2] - c0[2]) * u,
            )
        } else {
            let u = (t - 0.5) * 2.0;
            (
                c1[0] + (c2[0] - c1[0]) * u,
                c1[1] + (c2[1] - c1[1]) * u,
                c1[2] + (c2[2] - c1[2]) * u,
            )
        };

        // Blend frosted Vice plum-magenta atmospheric tint (~62%)
        let alpha = 0.62;
        let r = (r1 * (1.0 - alpha) + gr * alpha).round().clamp(0.0, 255.0) as u8;
        let g = (g1 * (1.0 - alpha) + gg * alpha).round().clamp(0.0, 255.0) as u8;
        let b = (b1 * (1.0 - alpha) + gb * alpha).round().clamp(0.0, 255.0) as u8;
        *px = Rgb([r, g, b]);
    }

    image::imageops::resize(&blurred, BLUR_OUT_W, BLUR_OUT_H, FilterType::Triangle)
}

/// Builds the 960x540 RGBA blurred-black bottom gradient overlay for the PLAY front screen.
pub fn make_play_blur_overlay(sharp: &RgbImage) -> RgbaImage {
    let small = image::imageops::resize(sharp, BLUR_WORK_W, BLUR_WORK_H, FilterType::Triangle);
    let mut blurred = box_blur_rgb(&small, 5, 3);

    // Brightness 0.28 blended 0.76 with (5, 5, 8)
    for px in blurred.pixels_mut() {
        let r = (f32::from(px[0]) * 0.28 * 0.24 + 5.0 * 0.76)
            .round()
            .clamp(0.0, 255.0) as u8;
        let g = (f32::from(px[1]) * 0.28 * 0.24 + 5.0 * 0.76)
            .round()
            .clamp(0.0, 255.0) as u8;
        let b = (f32::from(px[2]) * 0.28 * 0.24 + 8.0 * 0.76)
            .round()
            .clamp(0.0, 255.0) as u8;
        *px = Rgb([r, g, b]);
    }

    let upscaled = image::imageops::resize(&blurred, BLUR_OUT_W, BLUR_OUT_H, FilterType::Triangle);
    let mut out = RgbaImage::new(BLUR_OUT_W, BLUR_OUT_H);
    let hm = (BLUR_OUT_H - 1) as f32;

    for y in 0..BLUR_OUT_H {
        let ny = y as f32 / hm;
        let a = if ny <= 0.50 {
            0u8
        } else if ny < 0.88 {
            let t = (ny - 0.50) / 0.38;
            let s = t * t * (3.0 - 2.0 * t);
            (s.powf(1.35) * 246.0).round().clamp(0.0, 255.0) as u8
        } else {
            let t = (ny - 0.88) / 0.12;
            let s = t * t * (3.0 - 2.0 * t);
            (246.0 + s * 6.0).round().clamp(0.0, 255.0) as u8
        };
        for x in 0..BLUR_OUT_W {
            let p = upscaled.get_pixel(x, y);
            out.put_pixel(x, y, Rgba([p[0], p[1], p[2], a]));
        }
    }

    out
}

fn encode_jpeg(img: &RgbImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut buf, quality);
    enc.encode(img.as_raw(), img.width(), img.height(), ColorType::Rgb8.into())
        .map_err(|e| format!("JPEG encode failed: {e}"))?;
    Ok(buf)
}

fn encode_png_rgba(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let enc = PngEncoder::new(Cursor::new(&mut buf));
    enc.write_image(img.as_raw(), img.width(), img.height(), ColorType::Rgba8.into())
        .map_err(|e| format!("PNG encode failed: {e}"))?;
    Ok(buf)
}

/// Decodes `raw_image` and atomically writes `{id}.jpg`, `{id}_blur.jpg`, and `{id}_play_blur.png`.
pub fn generate_wallpaper_set_from_bytes(
    out_dir: &Path,
    id: &str,
    raw_image: &[u8],
) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let decoded = image::load_from_memory(raw_image)
        .map_err(|e| format!("Decoding {id} image failed: {e}"))?;

    let sharp = center_crop_16_9(&decoded);
    let sharp_bytes = encode_jpeg(&sharp, 90)?;
    store::atomic_write(&out_dir.join(format!("{id}.jpg")), &sharp_bytes)
        .map_err(|e| e.to_string())?;

    let blur = make_blur_backdrop(&sharp);
    let blur_bytes = encode_jpeg(&blur, 86)?;
    store::atomic_write(&out_dir.join(format!("{id}_blur.jpg")), &blur_bytes)
        .map_err(|e| e.to_string())?;

    let play_blur = make_play_blur_overlay(&sharp);
    let play_blur_bytes = encode_png_rgba(&play_blur)?;
    store::atomic_write(&out_dir.join(format!("{id}_play_blur.png")), &play_blur_bytes)
        .map_err(|e| e.to_string())?;

    Ok(())
}

/// Downloads a single wallpaper source from Rockstar Games and generates all 3 files.
pub fn fetch_one(
    out_dir: &Path,
    source: WallpaperSource,
    settings: Option<&Settings>,
) -> Result<(), String> {
    let url = format!("{BASE_URL}{}", source.filename);
    let resp = net::agent(settings)
        .get(&url)
        .timeout(Duration::from_secs(30))
        .set("User-Agent", BROWSER_UA)
        .call()
        .map_err(|e| format!("Downloading {}: {e}", source.id))?;

    let mut raw = Vec::new();
    resp.into_reader()
        .take(32 * 1024 * 1024)
        .read_to_end(&mut raw)
        .map_err(|e| format!("Reading {}: {e}", source.id))?;

    generate_wallpaper_set_from_bytes(out_dir, source.id, &raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ocean-wall-{tag}-{}-{}",
            std::process::id(),
            store::now_unix()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn fetch_order_prioritizes_wall_03_first() {
        let order = fetch_order();
        assert_eq!(order.len(), 6);
        assert_eq!(order[0].id, "wall_03");
        let mut ids: Vec<&str> = order.iter().map(|s| s.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 6);
    }

    #[test]
    fn generates_sharp_blur_and_play_overlay_with_exact_dimensions() {
        let dir = temp_dir("gen");
        let mut synthetic = RgbImage::new(320, 200);
        for (x, y, p) in synthetic.enumerate_pixels_mut() {
            *p = Rgb([(x % 255) as u8, (y % 255) as u8, 180]);
        }
        let mut png_bytes = Vec::new();
        PngEncoder::new(Cursor::new(&mut png_bytes))
            .write_image(synthetic.as_raw(), 320, 200, ColorType::Rgb8.into())
            .unwrap();

        generate_wallpaper_set_from_bytes(&dir, "wall_03", &png_bytes).unwrap();
        assert!(has_wallpaper_set(&dir, "wall_03"));

        let sharp = image::open(dir.join("wall_03.jpg")).unwrap();
        assert_eq!((sharp.width(), sharp.height()), (TARGET_W, TARGET_H));

        let blur = image::open(dir.join("wall_03_blur.jpg")).unwrap();
        assert_eq!((blur.width(), blur.height()), (BLUR_OUT_W, BLUR_OUT_H));

        let play = image::open(dir.join("wall_03_play_blur.png"))
            .unwrap()
            .to_rgba8();
        assert_eq!((play.width(), play.height()), (BLUR_OUT_W, BLUR_OUT_H));
        assert_eq!(play.get_pixel(10, 0)[3], 0, "top half must be transparent");
        assert!(
            play.get_pixel(10, BLUR_OUT_H - 1)[3] >= 245,
            "bottom edge must be near-opaque dark blur"
        );

        let _ = fs::remove_dir_all(dir);
    }
}

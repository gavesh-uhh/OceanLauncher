//! Discovery, preview extraction, export, and clipboard sharing for GTA VI in-game photos.
//!
//! Reads:
//! - In-game phone camera photos stored inside `<larp_data>/7952987A/storage/GA*` (`ASAV`
//!   containers holding an unencrypted embedded JPEG plus `JSON` / `TITL` metadata chunks).
//! - Direct PNG/JPEG screenshots stored inside `<larp_data>/screenshots/`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::Value;

use crate::{presets, store};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoSourceKind {
    PhoneCamera,
    Screenshot,
}

impl PhotoSourceKind {
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::PhoneCamera => "PHONE",
            Self::Screenshot => "SHOT",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PhoneCamera => "In-Game Phone Camera",
            Self::Screenshot => "Screenshot",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryPhoto {
    pub id: String,
    pub title: String,
    pub source_kind: PhotoSourceKind,
    pub path: PathBuf,
    pub created_unix: i64,
    pub created_text: String,
    pub game_time_text: Option<String>,
    pub width: u32,
    pub height: u32,
    pub image_bytes_len: usize,
    pub jpeg_offset: Option<usize>,
    pub jpeg_len: Option<usize>,
}

impl GalleryPhoto {
    pub fn extension(&self) -> &'static str {
        match self.source_kind {
            PhotoSourceKind::PhoneCamera => "jpg",
            PhotoSourceKind::Screenshot => {
                if self
                    .path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("png"))
                {
                    "png"
                } else {
                    "jpg"
                }
            }
        }
    }
}

/// Resolves `%LOCALAPPDATA%\larp\data` (derived from the game's `settings.ini` path).
pub fn default_larp_data_dir() -> Option<PathBuf> {
    let ini = presets::game_settings_ini_path()?;
    // <local>/larp/data/7952987A/settings.ini -> <local>/larp/data
    ini.parent()?.parent().map(Path::to_path_buf)
}

/// Discovers phone photos and screenshots in the default `%LOCALAPPDATA%\larp\data` folder.
pub fn discover_photos() -> Vec<GalleryPhoto> {
    match default_larp_data_dir() {
        Some(dir) => discover_photos_in(&dir),
        None => Vec::new(),
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if start >= haystack.len() || needle.is_empty() || haystack.len() - start < needle.len() {
        return None;
    }
    haystack[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|pos| start + pos)
}

fn read_chunk_string(data: &[u8], marker: &[u8], start: usize) -> Option<String> {
    let pos = find_bytes(data, marker, start)?;
    let len_bytes = data.get(pos + 4..pos + 8)?;
    let len = u32::from_le_bytes(len_bytes.try_into().ok()?) as usize;
    let body_end = pos.checked_add(8)?.checked_add(len)?;
    let body = data.get(pos + 8..body_end)?;
    let nul = body.iter().position(|&b| b == 0).unwrap_or(body.len());
    let text = std::str::from_utf8(&body[..nul]).ok()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn format_unix_short(unix: i64) -> String {
    if unix <= 0 {
        return "Unknown date".to_owned();
    }
    store::iso_seconds(unix).replace('T', " ").chars().take(16).collect()
}

fn file_mtime_unix(path: &Path) -> i64 {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn parse_asav_phone_photo(path: &Path) -> Option<GalleryPhoto> {
    let data = fs::read(path).ok()?;
    if data.len() < 410 || !data.starts_with(b"ASAV") {
        return None;
    }
    let soi = find_bytes(&data, &[0xFF, 0xD8, 0xFF], 0)?;

    // Read JSON metadata chunk after the JPEG data if present.
    let json_text = read_chunk_string(&data, b"JSON", soi);
    let json_val: Option<Value> = json_text
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok());

    let json_size = json_val
        .as_ref()
        .and_then(|v| v.get("size"))
        .and_then(Value::as_u64)
        .map(|n| n as usize);

    let jpeg_len = if let Some(sz) = json_size
        && soi.checked_add(sz).is_some_and(|end| {
            end <= data.len() && data[end - 2..end] == [0xFF, 0xD9]
        })
    {
        sz
    } else {
        let eoi = find_bytes(&data, &[0xFF, 0xD9], soi + 3)?;
        eoi + 2 - soi
    };

    if jpeg_len < 64 {
        return None;
    }

    let (mut width, mut height) = json_val
        .as_ref()
        .map(|v| {
            (
                v.get("width").and_then(Value::as_u64).unwrap_or(0) as u32,
                v.get("height").and_then(Value::as_u64).unwrap_or(0) as u32,
            )
        })
        .unwrap_or((0, 0));
    if (width == 0 || height == 0)
        && let Ok(img) = image::load_from_memory(&data[soi..soi + jpeg_len])
    {
        width = img.width();
        height = img.height();
    }

    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("photo")
        .to_owned();
    let uid = json_val
        .as_ref()
        .and_then(|v| v.get("uid"))
        .and_then(Value::as_u64)
        .map(|n| n.to_string())
        .unwrap_or_else(|| {
            stem.rsplit_once('_')
                .map(|(_, tail)| tail.to_owned())
                .unwrap_or_else(|| stem.clone())
        });

    let title = read_chunk_string(&data, b"TITL", soi)
        .unwrap_or_else(|| format!("Phone Photo #{uid}"));

    let created_unix = json_val
        .as_ref()
        .and_then(|v| v.get("creat"))
        .and_then(Value::as_i64)
        .filter(|&t| t > 0)
        .unwrap_or_else(|| file_mtime_unix(path));

    let game_time_text = json_val.as_ref().and_then(|v| {
        let t = v.get("time")?;
        let h = t.get("hour").and_then(Value::as_u64)?;
        let m = t.get("minute").and_then(Value::as_u64)?;
        Some(format!("{h:02}:{m:02} in-game"))
    });

    Some(GalleryPhoto {
        id: format!("phone:{uid}"),
        title,
        source_kind: PhotoSourceKind::PhoneCamera,
        path: path.to_path_buf(),
        created_unix,
        created_text: format_unix_short(created_unix),
        game_time_text,
        width,
        height,
        image_bytes_len: jpeg_len,
        jpeg_offset: Some(soi),
        jpeg_len: Some(jpeg_len),
    })
}

fn parse_screenshot(path: &Path) -> Option<GalleryPhoto> {
    let ext = path.extension().and_then(|e| e.to_str())?;
    if !matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg"
    ) {
        return None;
    }
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let (width, height) = image::image_dimensions(path).unwrap_or((0, 0));
    let name = path.file_name().and_then(|n| n.to_str())?.to_owned();
    let stem = path.file_stem().and_then(|n| n.to_str()).unwrap_or(&name);
    let created_unix = file_mtime_unix(path);

    Some(GalleryPhoto {
        id: format!("shot:{name}"),
        title: stem.to_owned(),
        source_kind: PhotoSourceKind::Screenshot,
        path: path.to_path_buf(),
        created_unix,
        created_text: format_unix_short(created_unix),
        game_time_text: None,
        width,
        height,
        image_bytes_len: meta.len() as usize,
        jpeg_offset: None,
        jpeg_len: None,
    })
}

/// Discovers all phone photos and screenshots under `larp_data_dir`, newest first.
/// Deduplicates matching phone camera `uid` pairs by keeping the largest resolution (`GA411`/`GA412`).
pub fn discover_photos_in(larp_data_dir: &Path) -> Vec<GalleryPhoto> {
    let mut phone_by_uid: BTreeMap<String, GalleryPhoto> = BTreeMap::new();
    let storage_dir = larp_data_dir.join("7952987A").join("storage");
    if let Ok(entries) = fs::read_dir(&storage_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(photo) = parse_asav_phone_photo(&path) else {
                continue;
            };
            let pixels = u64::from(photo.width) * u64::from(photo.height);
            let replace = match phone_by_uid.get(&photo.id) {
                None => true,
                Some(existing) => {
                    let old_pixels = u64::from(existing.width) * u64::from(existing.height);
                    pixels > old_pixels
                        || (pixels == old_pixels && photo.image_bytes_len > existing.image_bytes_len)
                }
            };
            if replace {
                phone_by_uid.insert(photo.id.clone(), photo);
            }
        }
    }

    let mut photos: Vec<GalleryPhoto> = phone_by_uid.into_values().collect();
    let shots_dir = larp_data_dir.join("screenshots");
    if let Ok(entries) = fs::read_dir(&shots_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(shot) = parse_screenshot(&path) {
                photos.push(shot);
            }
        }
    }

    photos.sort_by(|a, b| {
        b.created_unix
            .cmp(&a.created_unix)
            .then_with(|| b.id.cmp(&a.id))
    });
    photos
}

/// Extracts standalone `.jpg` or `.png` bytes for a photo.
pub fn extract_image_bytes(photo: &GalleryPhoto) -> Result<Vec<u8>, String> {
    let data = fs::read(&photo.path).map_err(|e| format!("{}: {e}", photo.path.display()))?;
    match (photo.jpeg_offset, photo.jpeg_len) {
        (Some(off), Some(len)) => {
            let end = off
                .checked_add(len)
                .ok_or_else(|| "Invalid embedded JPEG range".to_owned())?;
            let slice = data
                .get(off..end)
                .ok_or_else(|| "Embedded JPEG range exceeds file size".to_owned())?;
            Ok(slice.to_vec())
        }
        _ => Ok(data),
    }
}

/// Returns the target export dimensions (2x upscale for phone photos / sub-1600px captures).
pub fn enhanced_dimensions(photo: &GalleryPhoto) -> (u32, u32) {
    if photo.width == 0 || photo.height == 0 {
        return (photo.width, photo.height);
    }
    if photo.source_kind == PhotoSourceKind::PhoneCamera || photo.width < 1600 {
        let mut out_w = photo.width.saturating_mul(2);
        let mut out_h = photo.height.saturating_mul(2);
        if out_w > 2560 {
            out_h = ((u64::from(out_h) * 2560) / u64::from(out_w.max(1))).max(1) as u32;
            out_w = 2560;
        }
        (out_w, out_h)
    } else {
        (photo.width, photo.height)
    }
}

/// Decodes and enhances a photo (2x Lanczos3 upscale + thresholded unsharp mask for phone shots).
pub fn render_enhanced_image(photo: &GalleryPhoto) -> Result<image::RgbImage, String> {
    let raw = extract_image_bytes(photo)?;
    let rgb = image::load_from_memory(&raw)
        .map_err(|e| format!("Failed decoding photo: {e}"))?
        .to_rgb8();

    if photo.source_kind == PhotoSourceKind::PhoneCamera || rgb.width() < 1600 {
        let mut out_w = rgb.width().saturating_mul(2);
        let mut out_h = rgb.height().saturating_mul(2);
        if out_w > 2560 {
            out_h = ((u64::from(out_h) * 2560) / u64::from(out_w.max(1))).max(1) as u32;
            out_w = 2560;
        }
        let upscaled =
            image::imageops::resize(&rgb, out_w, out_h, image::imageops::FilterType::Lanczos3);
        Ok(image::imageops::unsharpen(&upscaled, 1.05, 5))
    } else {
        Ok(rgb)
    }
}

/// Encodes enhanced photo bytes as lossless PNG (`as_png = true`) or Q96 JPEG (`as_png = false`).
pub fn extract_enhanced_bytes(photo: &GalleryPhoto, as_png: bool) -> Result<Vec<u8>, String> {
    if photo.source_kind == PhotoSourceKind::Screenshot
        && photo.width >= 1600
        && ((as_png && photo.extension() == "png") || (!as_png && photo.extension() == "jpg"))
    {
        return extract_image_bytes(photo);
    }

    let enhanced = render_enhanced_image(photo)?;
    let mut out = Vec::new();
    if as_png {
        use image::ImageEncoder;
        image::codecs::png::PngEncoder::new(std::io::Cursor::new(&mut out))
            .write_image(
                enhanced.as_raw(),
                enhanced.width(),
                enhanced.height(),
                image::ColorType::Rgb8.into(),
            )
            .map_err(|e| format!("PNG encode failed: {e}"))?;
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 96)
            .encode(
                enhanced.as_raw(),
                enhanced.width(),
                enhanced.height(),
                image::ColorType::Rgb8.into(),
            )
            .map_err(|e| format!("JPEG encode failed: {e}"))?;
    }
    Ok(out)
}

/// Builds a clean lossless filename for exporting or sharing `photo`.
pub fn suggested_filename(photo: &GalleryPhoto) -> String {
    match photo.source_kind {
        PhotoSourceKind::PhoneCamera => {
            let raw_uid = photo.id.strip_prefix("phone:").unwrap_or(&photo.id);
            let safe: String = raw_uid
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            let tag = if safe.is_empty() { "photo" } else { &safe };
            format!("GTAVI_Photo_{tag}.png")
        }
        PhotoSourceKind::Screenshot => photo
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("GTAVI_Screenshot.{}", photo.extension())),
    }
}

/// Builds the filename for exporting the untouched original container bytes.
pub fn suggested_raw_filename(photo: &GalleryPhoto) -> String {
    match photo.source_kind {
        PhotoSourceKind::PhoneCamera => {
            let raw_uid = photo.id.strip_prefix("phone:").unwrap_or(&photo.id);
            let safe: String = raw_uid
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            let tag = if safe.is_empty() { "photo" } else { &safe };
            format!("GTAVI_Photo_{tag}_raw.jpg")
        }
        PhotoSourceKind::Screenshot => photo
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("GTAVI_Screenshot.{}", photo.extension())),
    }
}

/// Exports the enhanced photo: lossless PNG by default, or Q96 JPEG when `.jpg`/`.jpeg` is chosen.
pub fn export_photo(photo: &GalleryPhoto, dest_path: &Path) -> Result<PathBuf, String> {
    let as_png = !dest_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    let bytes = extract_enhanced_bytes(photo, as_png)?;
    store::atomic_write(dest_path, &bytes).map_err(|e| e.to_string())?;
    Ok(dest_path.to_path_buf())
}

/// Exports the untouched original JPEG/PNG bytes directly from the game container or file.
pub fn export_photo_raw(photo: &GalleryPhoto, dest_path: &Path) -> Result<PathBuf, String> {
    let bytes = extract_image_bytes(photo)?;
    store::atomic_write(dest_path, &bytes).map_err(|e| e.to_string())?;
    Ok(dest_path.to_path_buf())
}

pub fn export_all_photos(photos: &[GalleryPhoto], dest_dir: &Path) -> Result<usize, String> {
    fs::create_dir_all(dest_dir).map_err(|e| format!("{}: {e}", dest_dir.display()))?;
    let mut count = 0usize;
    for photo in photos {
        let dest = dest_dir.join(suggested_filename(photo));
        export_photo(photo, &dest)?;
        count += 1;
    }
    Ok(count)
}

fn cache_photo(local_root: &Path, photo: &GalleryPhoto) -> Result<PathBuf, String> {
    let cache_dir = local_root.join("gallery-cache");
    fs::create_dir_all(&cache_dir).map_err(|e| format!("{}: {e}", cache_dir.display()))?;
    let dest = cache_dir.join(suggested_filename(photo));
    export_photo(photo, &dest)
}

pub fn open_photo_in_viewer(local_root: &Path, photo: &GalleryPhoto) -> Result<PathBuf, String> {
    let cached = cache_photo(local_root, photo)?;
    ocean_platform::open_path(&cached)?;
    Ok(cached)
}

/// Copies the photo image to the OS clipboard so the user can paste (`Ctrl+V`) into Discord/chat.
pub fn copy_photo_to_clipboard(local_root: &Path, photo: &GalleryPhoto) -> Result<(), String> {
    let cached = cache_photo(local_root, photo)?;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        let script = "Add-Type -AssemblyName System.Windows.Forms,System.Drawing;\
$img=[System.Drawing.Image]::FromFile($env:OCEAN_IMG);\
try{[System.Windows.Forms.Clipboard]::SetImage($img)}finally{$img.Dispose()}";
        let status = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-STA",
                "-Command",
                script,
            ])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .env("OCEAN_IMG", &cached)
            .status()
            .map_err(|e| format!("Could not run clipboard helper: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("Clipboard copy failed.".to_owned())
        }
    }

    #[cfg(target_os = "linux")]
    {
        let mime = if photo.extension() == "png" {
            "image/png"
        } else {
            "image/jpeg"
        };
        let status = std::process::Command::new("xclip")
            .args(["-selection", "clipboard", "-t", mime, "-i"])
            .arg(&cached)
            .status();
        match status {
            Ok(s) if s.success() => Ok(()),
            _ => Err("Install xclip to copy images to clipboard on Linux.".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::jpeg::JpegEncoder;
    use image::codecs::png::PngEncoder;
    use image::{ColorType, ImageEncoder, Rgb, RgbImage};
    use std::io::Cursor;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ocean-gallery-{tag}-{}-{}",
            std::process::id(),
            store::now_unix()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_jpeg(w: u32, h: u32) -> Vec<u8> {
        let mut img = RgbImage::new(w, h);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Rgb([(x % 255) as u8, (y % 255) as u8, 120]);
        }
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 80)
            .encode(img.as_raw(), w, h, ColorType::Rgb8.into())
            .unwrap();
        out
    }

    fn make_asav(uid: u64, w: u32, h: u32, creat: i64, title: &str) -> Vec<u8> {
        let jpeg = make_jpeg(w, h);
        let mut buf = vec![0u8; 396];
        buf[..4].copy_from_slice(b"ASAV");
        buf[384..388].copy_from_slice(b"JPEG");
        buf.extend_from_slice(&jpeg);
        buf.extend_from_slice(&[0u8; 32]);

        let json = format!(
            r#"{{"uid":{uid},"time":{{"hour":18,"minute":30,"second":0,"day":5,"month":8,"year":2019}},"creat":{creat},"width":{w},"height":{h},"size":{}}}"#,
            jpeg.len()
        );
        buf.extend_from_slice(b"JSON");
        buf.extend_from_slice(&(json.len() as u32).to_le_bytes());
        buf.extend_from_slice(json.as_bytes());

        buf.extend_from_slice(b"TITL");
        buf.extend_from_slice(&(title.len() as u32).to_le_bytes());
        buf.extend_from_slice(title.as_bytes());
        buf.extend_from_slice(b"JEND");
        buf
    }

    #[test]
    fn discovers_deduplicates_extracts_and_exports_photos() {
        let root = temp_dir("discover");
        let storage = root.join("7952987A").join("storage");
        let shots = root.join("screenshots");
        fs::create_dir_all(&storage).unwrap();
        fs::create_dir_all(&shots).unwrap();

        // Thumbnail (536x536) and full photo (960x536) sharing uid 1104669214
        fs::write(
            storage.join("GA811_1104669214"),
            make_asav(1104669214, 100, 100, 1_798_231_491, "Beach"),
        )
        .unwrap();
        fs::write(
            storage.join("GA411_1104669214"),
            make_asav(1104669214, 240, 134, 1_798_231_491, "Beach Sunset"),
        )
        .unwrap();

        // Screenshot PNG
        let shot_img = RgbImage::from_pixel(160, 90, Rgb([20, 40, 80]));
        let mut png = Vec::new();
        PngEncoder::new(Cursor::new(&mut png))
            .write_image(shot_img.as_raw(), 160, 90, ColorType::Rgb8.into())
            .unwrap();
        fs::write(shots.join("photo-test.png"), &png).unwrap();

        let photos = discover_photos_in(&root);
        assert_eq!(photos.len(), 2, "GA411 and GA811 must dedupe to 1 phone photo");

        let phone = photos
            .iter()
            .find(|p| p.source_kind == PhotoSourceKind::PhoneCamera)
            .unwrap();
        assert_eq!(phone.title, "Beach Sunset");
        assert_eq!((phone.width, phone.height), (240, 134));
        assert_eq!(phone.game_time_text.as_deref(), Some("18:30 in-game"));
        assert_eq!(suggested_filename(phone), "GTAVI_Photo_1104669214.png");
        assert_eq!(suggested_raw_filename(phone), "GTAVI_Photo_1104669214_raw.jpg");
        assert_eq!(enhanced_dimensions(phone), (480, 268));

        let jpg_bytes = extract_image_bytes(phone).unwrap();
        assert!(jpg_bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert!(jpg_bytes.ends_with(&[0xFF, 0xD9]));
        let decoded = image::load_from_memory(&jpg_bytes).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (240, 134));

        // Enhanced PNG export (2x Lanczos3 + unsharp)
        let export_dir = root.join("exported");
        let n = export_all_photos(&photos, &export_dir).unwrap();
        assert_eq!(n, 2);
        let enhanced_png = image::open(export_dir.join("GTAVI_Photo_1104669214.png")).unwrap();
        assert_eq!((enhanced_png.width(), enhanced_png.height()), (480, 268));
        assert!(export_dir.join("photo-test.png").is_file());

        // Enhanced Q96 JPEG export
        let enhanced_jpg_path = export_dir.join("phone_hq.jpg");
        export_photo(phone, &enhanced_jpg_path).unwrap();
        let enhanced_jpg = image::open(&enhanced_jpg_path).unwrap();
        assert_eq!((enhanced_jpg.width(), enhanced_jpg.height()), (480, 268));

        // Raw untouched export preserves original JPEG bytes
        let raw_path = export_dir.join(suggested_raw_filename(phone));
        export_photo_raw(phone, &raw_path).unwrap();
        assert_eq!(fs::read(&raw_path).unwrap(), jpg_bytes);

        let _ = fs::remove_dir_all(root);
    }
}

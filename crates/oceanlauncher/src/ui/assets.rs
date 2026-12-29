//! Embedded SVG icons + Data/wallpapers resolver for OceanLauncher.

use gpui::{AssetSource, RenderImage, SharedString};
use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn embedded_icon(path: &str) -> Option<&'static [u8]> {
    match path {
        "icons/alert.svg" => Some(include_bytes!("../../assets/icons/alert.svg")),
        "icons/arrow-left.svg" => Some(include_bytes!("../../assets/icons/arrow-left.svg")),
        "icons/arrow-up-right.svg" => Some(include_bytes!("../../assets/icons/arrow-up-right.svg")),
        "icons/check.svg" => Some(include_bytes!("../../assets/icons/check.svg")),
        "icons/controller-dualshock.svg" => {
            Some(include_bytes!("../../assets/icons/controller-dualshock.svg"))
        }
        "icons/controller-dualsense.svg" => {
            Some(include_bytes!("../../assets/icons/controller-dualsense.svg"))
        }
        "icons/controller-xbox.svg" => Some(include_bytes!("../../assets/icons/controller-xbox.svg")),
        "icons/controller-switch.svg" => {
            Some(include_bytes!("../../assets/icons/controller-switch.svg"))
        }
        "icons/controller-generic.svg" => {
            Some(include_bytes!("../../assets/icons/controller-generic.svg"))
        }
        "icons/download.svg" => Some(include_bytes!("../../assets/icons/download.svg")),
        "icons/folder.svg" => Some(include_bytes!("../../assets/icons/folder.svg")),
        "icons/github.svg" => Some(include_bytes!("../../assets/icons/github.svg")),
        "icons/lightbulb.svg" => Some(include_bytes!("../../assets/icons/lightbulb.svg")),
        "icons/monitor.svg" => Some(include_bytes!("../../assets/icons/monitor.svg")),
        "icons/package.svg" => Some(include_bytes!("../../assets/icons/package.svg")),
        "icons/pin.svg" => Some(include_bytes!("../../assets/icons/pin.svg")),
        "icons/play.svg" => Some(include_bytes!("../../assets/icons/play.svg")),
        "icons/plus.svg" => Some(include_bytes!("../../assets/icons/plus.svg")),
        "icons/ports.svg" => Some(include_bytes!("../../assets/icons/ports.svg")),
        "icons/refresh.svg" => Some(include_bytes!("../../assets/icons/refresh.svg")),
        "icons/save.svg" => Some(include_bytes!("../../assets/icons/save.svg")),
        "icons/star.svg" => Some(include_bytes!("../../assets/icons/star.svg")),
        "icons/trash.svg" => Some(include_bytes!("../../assets/icons/trash.svg")),
        "icons/win-close.svg" => Some(include_bytes!("../../assets/icons/win-close.svg")),
        "icons/win-maximize.svg" => Some(include_bytes!("../../assets/icons/win-maximize.svg")),
        "icons/win-minimize.svg" => Some(include_bytes!("../../assets/icons/win-minimize.svg")),
        "icons/win-restore.svg" => Some(include_bytes!("../../assets/icons/win-restore.svg")),
        "icons/wrench.svg" => Some(include_bytes!("../../assets/icons/wrench.svg")),
        _ => None,
    }
}

/// Decodes a local JPEG/PNG into a GPUI `RenderImage` (BGRA pixel order).
pub fn decode_render_image(path: &Path) -> Option<Arc<RenderImage>> {
    let mut buf = image::open(path).ok()?.to_rgba8();
    // GPUI expects BGRA pixels inside RenderImage.
    for px in buf.as_mut().chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(buf)])))
}

/// Paths for a single wallpaper theme: sharp 1080p, menu plum-blur, and PLAY blurred-black overlay.
#[derive(Debug, Clone)]
pub struct WallpaperPaths {
    pub sharp: PathBuf,
    pub menu_blur: PathBuf,
    pub play_blur: Option<PathBuf>,
}

/// Discovers wallpaper sets inside `<base>/Data/wallpapers`.
pub fn discover_wallpapers(base: &Path) -> Vec<WallpaperPaths> {
    discover_in_dir(&base.join("Data").join("wallpapers"))
}

/// Discovers wallpaper sets across `<assets_base>/Data/wallpapers` and `<local_root>/wallpapers`,
/// preferring packaged/dev copies and filling any missing stems from the writable local cache.
pub fn discover_wallpapers_with_fallback(assets_base: &Path, local_root: &Path) -> Vec<WallpaperPaths> {
    use std::collections::BTreeMap;
    let mut by_stem: BTreeMap<String, WallpaperPaths> = BTreeMap::new();
    for dir in [
        assets_base.join("Data").join("wallpapers"),
        local_root.join("wallpapers"),
    ] {
        for item in discover_in_dir(&dir) {
            let stem = item
                .sharp
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !stem.is_empty() {
                by_stem.entry(stem).or_insert(item);
            }
        }
    }
    by_stem.into_values().collect()
}

fn discover_in_dir(dir: &Path) -> Vec<WallpaperPaths> {
    let mut sharp_files: Vec<PathBuf> = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("png"))
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| !s.ends_with("_blur") && !s.ends_with("_play_blur"))
        })
        .collect();
    sharp_files.sort();
    sharp_files
        .into_iter()
        .map(|sharp| {
            let stem = sharp.file_stem().and_then(|s| s.to_str()).unwrap_or("wall");
            let ext = sharp.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
            let blur_cand = dir.join(format!("{stem}_blur.{ext}"));
            let menu_blur = if blur_cand.is_file() {
                blur_cand
            } else {
                sharp.clone()
            };
            let play_cand = dir.join(format!("{stem}_play_blur.png"));
            let play_blur = play_cand.is_file().then_some(play_cand);
            WallpaperPaths {
                sharp,
                menu_blur,
                play_blur,
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct OceanAssets {
    base: PathBuf,
}

impl OceanAssets {
    pub fn new(base: impl Into<PathBuf>) -> Self {
        Self { base: base.into() }
    }

    fn resolve(&self, path: &str) -> Option<PathBuf> {
        let p = Path::new(path);
        if p.is_file() {
            return Some(p.to_path_buf());
        }
        for folder in [self.base.join("Data"), self.base.clone()] {
            let candidate = folder.join(path);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        None
    }
}

impl AssetSource for OceanAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = embedded_icon(path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        let Some(file) = self.resolve(path) else {
            return Ok(None);
        };
        fs::read(&file)
            .map(|bytes| Some(Cow::Owned(bytes)))
            .map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

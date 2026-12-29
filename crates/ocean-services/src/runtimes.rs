//! Detection and DLL import manager for upscaler and frame-generation runtimes.
//!
//! Scans the active port's `app\` subfolders (`dlss`, `fsr`, `xess`, `streamline`, `mfg`)
//! and safely copies user-supplied `.dll` files into place while updating `options.json`.

use std::fs;
use std::path::{Path, PathBuf};

use ocean_core::settings::Settings;
use serde_json::Value;

use crate::store;
use crate::ServiceError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeKind {
    Dlss,
    Fsr,
    Xess,
    Streamline,
    MfgUnlocker,
}

impl RuntimeKind {
    pub const ALL: [Self; 5] = [
        Self::Dlss,
        Self::Fsr,
        Self::Xess,
        Self::Streamline,
        Self::MfgUnlocker,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Dlss => "dlss",
            Self::Fsr => "fsr",
            Self::Xess => "xess",
            Self::Streamline => "streamline",
            Self::MfgUnlocker => "mfg",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dlss => "DLSS Upscaling",
            Self::Fsr => "AMD FSR 3 / DX12",
            Self::Xess => "Intel XeSS",
            Self::Streamline => "NVIDIA Streamline",
            Self::MfgUnlocker => "MFG Unlocker (3x/4x)",
        }
    }

    pub fn folder_name(self) -> &'static str {
        self.id()
    }

    pub fn env_key(self) -> &'static str {
        match self {
            Self::Dlss => "LARP_DLSS_PATH",
            Self::Fsr => "LARP_FSR_PATH",
            Self::Xess => "LARP_XESS_PATH",
            Self::Streamline => "LARP_STREAMLINE_DIR",
            Self::MfgUnlocker => "LARP_MFG_UNLOCKER",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Dlss => "NVIDIA DLSS Super Resolution, Ray Reconstruction, and Reflex 2 Warp libraries.",
            Self::Fsr => "AMD FidelityFX DX12 loader, upscaler, and frame generation libraries.",
            Self::Xess => "Intel XeSS upscaling and frame generation runtime libraries.",
            Self::Streamline => "NVIDIA Streamline interposer and plugins required for DLSS Frame Generation and Reflex.",
            Self::MfgUnlocker => "Enables 3x and 4x DLSS multi-frame generation on supported RTX GPUs.",
        }
    }

    pub fn required_files(self) -> &'static [&'static str] {
        match self {
            Self::Dlss => &["nvngx_dlss.dll"],
            Self::Fsr => &["amd_fidelityfx_loader_dx12.dll"],
            Self::Xess => &["libxess.dll"],
            Self::Streamline => &["sl.interposer.dll"],
            Self::MfgUnlocker => &["MFGUnlocker.dll"],
        }
    }

    pub fn optional_files(self) -> &'static [&'static str] {
        match self {
            Self::Dlss => &["nvngx_dlssd.dll", "nvngx_latewarp.dll"],
            Self::Fsr => &[
                "amd_fidelityfx_upscaler_dx12.dll",
                "amd_fidelityfx_framegeneration_dx12.dll",
            ],
            Self::Xess => &["libxess_fg.dll", "libxell.dll"],
            Self::Streamline => &["sl.dlss_g.dll", "sl.reflex.dll", "sl.common.dll"],
            Self::MfgUnlocker => &[],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeFile {
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeStatus {
    pub kind: RuntimeKind,
    pub folder_path: PathBuf,
    pub present_files: Vec<RuntimeFile>,
    pub missing_required: Vec<String>,
    pub ready: bool,
}

pub fn format_file_size(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.2} GB", bytes as f64 / (1u64 << 30) as f64)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64)
    } else if bytes >= 1 << 10 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Scans `<app_dir>/{dlss,fsr,xess,streamline,mfg}` for `.dll` runtime files.
pub fn scan_port_runtimes(app_dir: &Path) -> Vec<RuntimeStatus> {
    RuntimeKind::ALL
        .into_iter()
        .map(|kind| {
            let folder_path = app_dir.join(kind.folder_name());
            let mut present_files = Vec::new();

            if let Ok(entries) = fs::read_dir(&folder_path) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }
                    let is_dll = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("dll"));
                    if !is_dll {
                        continue;
                    }
                    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                        continue;
                    };
                    let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    present_files.push(RuntimeFile {
                        name: name.to_owned(),
                        size_bytes,
                    });
                }
            }

            present_files.sort_by(|a, b| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            });

            let missing_required: Vec<String> = kind
                .required_files()
                .iter()
                .filter(|req| {
                    !present_files
                        .iter()
                        .any(|f| f.name.eq_ignore_ascii_case(req))
                })
                .map(|s| (*s).to_owned())
                .collect();

            let ready = if kind == RuntimeKind::Streamline {
                missing_required.is_empty() || !present_files.is_empty()
            } else {
                missing_required.is_empty()
            };

            RuntimeStatus {
                kind,
                folder_path,
                present_files,
                missing_required,
                ready,
            }
        })
        .collect()
}

/// Copies selected `.dll` files into `<port_app>/<runtime_folder>/` and updates `options.json`.
pub fn import_runtime_dlls(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    kind: RuntimeKind,
    sources: &[PathBuf],
) -> Result<Vec<String>, ServiceError> {
    if sources.is_empty() {
        return Err(ServiceError::Invalid("No DLL files selected.".to_owned()));
    }
    for src in sources {
        if !src.is_file() {
            return Err(ServiceError::Invalid(format!(
                "Selected file does not exist: {}",
                src.display()
            )));
        }
        let is_dll = src
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("dll"));
        if !is_dll {
            return Err(ServiceError::Invalid(format!(
                "Only .dll runtime files are supported: {}",
                src.display()
            )));
        }
    }

    let app_dir = store::app_dir(local_root, settings, port_id);
    let dest_dir = app_dir.join(kind.folder_name());
    fs::create_dir_all(&dest_dir).map_err(|source| ServiceError::Io {
        path: dest_dir.clone(),
        source,
    })?;

    let mut copied = Vec::with_capacity(sources.len());
    for src in sources {
        let Some(file_name) = src.file_name().and_then(|n| n.to_str()) else {
            return Err(ServiceError::Invalid(format!(
                "Invalid filename: {}",
                src.display()
            )));
        };
        let dest = dest_dir.join(file_name);
        fs::copy(src, &dest).map_err(|source| ServiceError::Io {
            path: dest.clone(),
            source,
        })?;
        copied.push(file_name.to_owned());
    }

    let mut options = store::load_options(local_root, settings, port_id);
    let env_key = kind.env_key();
    let env_val = if kind == RuntimeKind::MfgUnlocker {
        dest_dir.join("MFGUnlocker.dll").to_string_lossy().into_owned()
    } else {
        dest_dir.to_string_lossy().into_owned()
    };
    options.insert(env_key.to_owned(), Value::String("1".to_owned()));
    options.insert(format!("{env_key}:value"), Value::String(env_val));
    store::save_options(local_root, settings, port_id, &options)?;
    store::sync_port_flags_json(local_root, settings, port_id, &options);

    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ocean-runtimes-{tag}-{}-{}",
            std::process::id(),
            store::now_unix()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scans_missing_partial_and_ready_runtimes() {
        let root = temp_dir("scan");
        let app = root.join("app");
        fs::create_dir_all(app.join("dlss")).unwrap();
        fs::write(app.join("dlss").join("nvngx_dlss.dll"), vec![0u8; 2048]).unwrap();
        fs::write(app.join("dlss").join("nvngx_dlssd.dll"), vec![0u8; 1024]).unwrap();

        fs::create_dir_all(app.join("streamline")).unwrap();
        fs::write(app.join("streamline").join("sl.common.dll"), vec![0u8; 512]).unwrap();

        let statuses = scan_port_runtimes(&app);
        assert_eq!(statuses.len(), 5);

        let dlss = statuses.iter().find(|s| s.kind == RuntimeKind::Dlss).unwrap();
        assert!(dlss.ready);
        assert!(dlss.missing_required.is_empty());
        assert_eq!(dlss.present_files.len(), 2);

        let fsr = statuses.iter().find(|s| s.kind == RuntimeKind::Fsr).unwrap();
        assert!(!fsr.ready);
        assert_eq!(fsr.missing_required, vec!["amd_fidelityfx_loader_dx12.dll"]);

        let sl = statuses
            .iter()
            .find(|s| s.kind == RuntimeKind::Streamline)
            .unwrap();
        assert!(sl.ready);
        assert_eq!(sl.present_files.len(), 1);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn imports_dll_and_updates_options_json() {
        let root = temp_dir("import");
        let local_root = root.join("local");
        let ports_root = root.join("ports");
        fs::create_dir_all(&local_root).unwrap();
        fs::create_dir_all(&ports_root).unwrap();

        let mut settings = Settings::default();
        settings.set("installDir", Value::String(ports_root.to_string_lossy().into_owned()));

        let src_dll = root.join("nvngx_dlss.dll");
        fs::write(&src_dll, b"fake-dll").unwrap();

        let copied =
            import_runtime_dlls(&local_root, &settings, "vodka", RuntimeKind::Dlss, &[src_dll])
                .unwrap();
        assert_eq!(copied, vec!["nvngx_dlss.dll"]);

        let dest = store::app_dir(&local_root, &settings, "vodka")
            .join("dlss")
            .join("nvngx_dlss.dll");
        assert!(dest.is_file());

        let opts = store::load_options(&local_root, &settings, "vodka");
        assert_eq!(opts.get("LARP_DLSS_PATH").and_then(Value::as_str), Some("1"));
        assert!(
            opts.get("LARP_DLSS_PATH:value")
                .and_then(Value::as_str)
                .is_some_and(|v| v.ends_with("dlss"))
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_empty_or_non_dll_import() {
        let root = temp_dir("reject");
        let local_root = root.join("local");
        let settings = Settings::default();
        assert!(import_runtime_dlls(&local_root, &settings, "vodka", RuntimeKind::Fsr, &[]).is_err());

        let txt = root.join("readme.txt");
        fs::write(&txt, b"nope").unwrap();
        assert!(
            import_runtime_dlls(&local_root, &settings, "vodka", RuntimeKind::Fsr, &[txt]).is_err()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn formats_file_sizes() {
        assert_eq!(format_file_size(512), "512 B");
        assert_eq!(format_file_size(2048), "2 KB");
        assert_eq!(format_file_size(5 * 1024 * 1024), "5.0 MB");
    }
}

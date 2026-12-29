//! Desktop shortcut creation and naming rules for launching ports silently via OceanLauncher.

use std::path::{Path, PathBuf};

use crate::store;
use crate::ServiceError;

/// Maximum launcher display-name length kept inside parentheses.
pub const MAX_LAUNCHER_NAME_CHARS: usize = 14;

/// Formats the desktop shortcut name:
/// - `Play GTA VI (<Name>)` when the trimmed name fits within [`MAX_LAUNCHER_NAME_CHARS`]
/// - `Play GTA VI` when empty or too long
pub fn shortcut_name(port_name: &str) -> String {
    let trimmed = port_name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_LAUNCHER_NAME_CHARS {
        "Play GTA VI".to_owned()
    } else {
        format!("Play GTA VI ({trimmed})")
    }
}

/// Builds the silent background launch CLI arguments passed to `oceanlauncher.exe`.
pub fn shortcut_args(port_id: &str) -> String {
    let id = port_id.trim();
    if id.chars().any(char::is_whitespace) {
        format!("--launch \"{id}\"")
    } else {
        format!("--launch {id}")
    }
}

/// Persists the embedded shortcut `.ico` into `<local_root>/icons/gtavi-shortcut.ico`.
pub fn install_shortcut_icon(local_root: &Path, ico_bytes: &[u8]) -> Result<PathBuf, ServiceError> {
    let path = local_root.join("icons").join("gtavi-shortcut.ico");
    store::atomic_write(&path, ico_bytes)?;
    Ok(path)
}

/// Creates a desktop shortcut pointing at `exe_path --launch <port_id>` with the GTA VI icon.
pub fn create_port_shortcut(
    local_root: &Path,
    exe_path: &Path,
    port_id: &str,
    port_name: &str,
    ico_bytes: &[u8],
) -> Result<PathBuf, String> {
    let icon_path = install_shortcut_icon(local_root, ico_bytes).map_err(|e| e.to_string())?;
    let working_dir = exe_path.parent().unwrap_or(local_root);
    let name = shortcut_name(port_name);
    let args = shortcut_args(port_id);
    ocean_platform::create_desktop_shortcut_with_icon(
        &name,
        exe_path,
        &args,
        working_dir,
        Some(&icon_path),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn formats_shortcut_name_with_length_limit() {
        assert_eq!(shortcut_name("VODKA"), "Play GTA VI (VODKA)");
        assert_eq!(shortcut_name("  ReVive  "), "Play GTA VI (ReVive)");
        assert_eq!(shortcut_name("12345678901234"), "Play GTA VI (12345678901234)");
        assert_eq!(shortcut_name("123456789012345"), "Play GTA VI");
        assert_eq!(shortcut_name("larp-more-better"), "Play GTA VI");
        assert_eq!(shortcut_name(""), "Play GTA VI");
        assert_eq!(shortcut_name("   "), "Play GTA VI");
    }

    #[test]
    fn formats_shortcut_args() {
        assert_eq!(shortcut_args("vodka"), "--launch vodka");
        assert_eq!(shortcut_args(" my port "), "--launch \"my port\"");
    }

    #[test]
    fn installs_shortcut_icon_atomically() {
        let dir = std::env::temp_dir().join(format!(
            "ocean-shortcut-test-{}-{}",
            std::process::id(),
            store::now_unix()
        ));
        let _ = fs::remove_dir_all(&dir);
        let bytes = b"\x00\x00\x01\x00fake-ico";
        let path = install_shortcut_icon(&dir, bytes).unwrap();
        assert_eq!(fs::read(&path).unwrap(), bytes);
        let _ = fs::remove_dir_all(&dir);
    }
}

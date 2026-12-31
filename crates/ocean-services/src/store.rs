//! Persistent local state shared by every runtime action: settings, port state, prefs, atomic writes.

use crate::ServiceError;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use ocean_core::recipe::Recipe;
use ocean_core::settings::Settings;

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|span| span.as_secs() as i64)
        .unwrap_or(0)
}

/// UTC timestamp in the same shape C# wrote (`2026-12-20T12:34:56.789Z`).
pub fn now_iso() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|span| span.as_millis() as i64)
        .unwrap_or(0);
    let seconds = millis.div_euclid(1000);
    let ms = millis.rem_euclid(1000);
    format!("{}.{:03}Z", iso_seconds(seconds), ms)
}

pub fn iso_seconds(unix: i64) -> String {
    let days = unix.div_euclid(86400);
    let rem = unix.rem_euclid(86400);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if month <= 2 { 1 } else { 0 };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Unix seconds from the ISO forms C# and Python wrote.
pub fn parse_iso_unix(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.len() < 19 {
        return None;
    }
    if let Ok(number) = raw.parse::<i64>() {
        return Some(number);
    }
    let year: i64 = raw.get(0..4)?.parse().ok()?;
    let month: i64 = raw.get(5..7)?.parse().ok()?;
    let day: i64 = raw.get(8..10)?.parse().ok()?;
    let hour: i64 = raw.get(11..13)?.parse().ok()?;
    let minute: i64 = raw.get(14..16)?.parse().ok()?;
    let second: i64 = raw.get(17..19)?.parse().ok()?;
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hour * 3600 + minute * 60 + second)
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), ServiceError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| ServiceError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or(""),
        std::process::id()
    ));
    let io = |source| ServiceError::Io {
        path: path.to_path_buf(),
        source,
    };
    {
        let mut file = fs::File::create(&tmp).map_err(io)?;
        file.write_all(bytes).map_err(io)?;
        file.sync_all().map_err(io)?;
    }
    if path.exists() {
        #[cfg(target_os = "windows")]
        {
            let _ = fs::remove_file(path);
        }
    }
    fs::rename(&tmp, path).map_err(|error| {
        let _ = fs::remove_file(&tmp);
        io(error)
    })
}

pub fn read_json(path: &Path) -> Option<Value> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()
}

pub fn settings_path(local_root: &Path) -> PathBuf {
    local_root.join("settings.json")
}

/// Reads settings, falling back to `.bak` only when `settings.json` exists and is corrupt/unreadable.
/// A missing `settings.json` intentionally returns empty settings so deleting it resets first-run setup.
pub fn load_settings(local_root: &Path) -> Settings {
    let path = settings_path(local_root);
    match fs::read_to_string(&path) {
        Ok(raw) => {
            if let Ok(settings) = Settings::parse(&raw) {
                return settings;
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Settings::empty();
        }
        Err(_) => {}
    }
    let backup = local_root.join("settings.json.bak");
    fs::read_to_string(&backup)
        .ok()
        .and_then(|raw| Settings::parse(&raw).ok())
        .unwrap_or_default()
}

pub fn save_settings(local_root: &Path, settings: &Settings) -> Result<(), ServiceError> {
    let path = settings_path(local_root);
    if let Ok(existing) = fs::read(&path) {
        let _ = fs::write(local_root.join("settings.json.bak"), existing);
    }
    atomic_write(&path, settings.to_json_pretty().as_bytes())
}

/// Writes one settings key and saves the whole document losslessly.
pub fn set_setting(local_root: &Path, key: &str, value: Value) -> Result<Settings, ServiceError> {
    let mut settings = load_settings(local_root);
    settings.set(key, value);
    save_settings(local_root, &settings)?;
    Ok(settings)
}

pub fn port_dir(local_root: &Path, settings: &Settings, id: &str) -> PathBuf {
    crate::ports::workspace_path(local_root, settings).join(id.trim())
}

pub fn app_dir(local_root: &Path, settings: &Settings, id: &str) -> PathBuf {
    port_dir(local_root, settings, id).join("app")
}

pub fn game_dir(local_root: &Path, settings: &Settings, id: &str) -> PathBuf {
    port_dir(local_root, settings, id).join("game")
}

pub fn archive_dir(local_root: &Path, settings: &Settings, id: &str) -> PathBuf {
    port_dir(local_root, settings, id).join("archive")
}

pub fn logs_dir(local_root: &Path, settings: &Settings, id: &str) -> PathBuf {
    port_dir(local_root, settings, id).join("logs")
}

pub fn ensure_port_dirs(local_root: &Path, settings: &Settings, id: &str) -> Vec<PathBuf> {
    let dirs = [
        app_dir(local_root, settings, id),
        game_dir(local_root, settings, id),
        archive_dir(local_root, settings, id),
        logs_dir(local_root, settings, id),
    ];
    for dir in &dirs {
        let _ = fs::create_dir_all(dir);
    }
    dirs.to_vec()
}

pub fn output_root(local_root: &Path, settings: &Settings) -> PathBuf {
    settings
        .string("outputFolder")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| local_root.join("output"))
}

pub fn reports_dir(local_root: &Path, settings: &Settings) -> PathBuf {
    output_root(local_root, settings).join("reports")
}

pub fn save_exports_dir(local_root: &Path, settings: &Settings) -> PathBuf {
    output_root(local_root, settings).join("saves")
}

pub fn shared_saves_dir(local_root: &Path, settings: &Settings) -> PathBuf {
    output_root(local_root, settings).join("shared-saves")
}

/// Expands `%VARS%` and `~` in a user- or recipe-supplied path.
pub fn expand_env(raw: &str) -> String {
    let mut out = raw.trim().to_owned();
    if let Some(rest) = out.strip_prefix("~/").or_else(|| out.strip_prefix("~\\")) {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_default();
        out = format!("{home}/{rest}");
    }
    for (key, value) in [
        ("%LOCALAPPDATA%", std::env::var("LOCALAPPDATA").ok()),
        ("%APPDATA%", std::env::var("APPDATA").ok()),
        ("%USERPROFILE%", std::env::var("USERPROFILE").ok()),
        ("%HOME%", std::env::var("HOME").ok()),
        ("%DOCUMENTS%", documents_dir()),
        (
            "%TEMP%",
            std::env::var("TEMP").or_else(|_| std::env::var("TMP")).ok(),
        ),
    ] {
        if let Some(value) = value {
            out = replace_ignore_case(&out, key, &value);
        }
    }
    // Expand any remaining %NAME% from the environment.
    let mut result = String::new();
    let mut rest = out.as_str();
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%')
            && end > 0
            && !after[..end].contains(['/', '\\', ' '])
        {
            let name = &after[..end];
            if let Ok(value) = std::env::var(name) {
                result.push_str(&rest[..start]);
                result.push_str(&value);
                rest = &after[end + 1..];
                continue;
            }
        }
        result.push_str(&rest[..start + 1]);
        rest = after;
    }
    result.push_str(rest);
    result
}

fn replace_ignore_case(text: &str, needle: &str, value: &str) -> String {
    let lower = text.to_lowercase();
    let needle_lower = needle.to_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while let Some(found) = lower[index..].find(&needle_lower) {
        let at = index + found;
        out.push_str(&text[index..at]);
        out.push_str(value);
        index = at + needle.len();
    }
    out.push_str(&text[index..]);
    out
}

fn documents_dir() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        std::env::var("USERPROFILE")
            .ok()
            .map(|profile| format!("{profile}\\Documents"))
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var("HOME")
            .ok()
            .map(|home| format!("{home}/Documents"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PortPrefs {
    pub active_preset: String,
    pub presets: Vec<Value>,
    pub env: std::collections::BTreeMap<String, String>,
    pub args: String,
    pub shader_exe: String,
    pub shader_args: String,
}

pub fn prefs_path(local_root: &Path, settings: &Settings, id: &str) -> PathBuf {
    port_dir(local_root, settings, id).join("prefs.json")
}

pub fn load_prefs(local_root: &Path, settings: &Settings, id: &str) -> PortPrefs {
    let path = prefs_path(local_root, settings, id);
    if let Some(value) = read_json(&path)
        && let Ok(prefs) = serde_json::from_value::<PortPrefs>(value)
    {
        return prefs;
    }
    if path.is_file() {
        let _ = fs::rename(&path, path.with_extension("json.bak"));
    }
    PortPrefs::default()
}

pub fn save_prefs(
    local_root: &Path,
    settings: &Settings,
    id: &str,
    prefs: &PortPrefs,
) -> Result<(), ServiceError> {
    let text = serde_json::to_string_pretty(prefs).unwrap_or_else(|_| "{}".to_owned());
    atomic_write(&prefs_path(local_root, settings, id), text.as_bytes())
}

pub fn state_path(local_root: &Path, settings: &Settings, id: &str) -> PathBuf {
    port_dir(local_root, settings, id).join("state.json")
}

pub fn load_state(local_root: &Path, settings: &Settings, id: &str) -> Value {
    read_json(&state_path(local_root, settings, id)).unwrap_or_else(|| Value::Object(Map::new()))
}

pub fn save_state(
    local_root: &Path,
    settings: &Settings,
    id: &str,
    state: &Value,
) -> Result<(), ServiceError> {
    let text = serde_json::to_string_pretty(state).unwrap_or_else(|_| "{}".to_owned());
    atomic_write(&state_path(local_root, settings, id), text.as_bytes())
}

/// Updates keys in `state.json` while preserving everything else.
pub fn update_state(
    local_root: &Path,
    settings: &Settings,
    id: &str,
    keys: &[(&str, Value)],
) -> Result<Value, ServiceError> {
    let mut state = load_state(local_root, settings, id);
    if !state.is_object() {
        state = Value::Object(Map::new());
    }
    let object = state.as_object_mut().expect("object just ensured");
    for (key, value) in keys {
        if value.is_null() {
            object.remove(*key);
        } else {
            object.insert((*key).to_owned(), value.clone());
        }
    }
    save_state(local_root, settings, id, &state)?;
    Ok(state)
}

pub fn load_options(local_root: &Path, settings: &Settings, id: &str) -> Map<String, Value> {
    read_json(&port_dir(local_root, settings, id).join("options.json"))
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

pub fn save_options(
    local_root: &Path,
    settings: &Settings,
    id: &str,
    options: &Map<String, Value>,
) -> Result<(), ServiceError> {
    let text = serde_json::to_string_pretty(options).unwrap_or_else(|_| "{}".to_owned());
    atomic_write(
        &port_dir(local_root, settings, id).join("options.json"),
        text.as_bytes(),
    )
}

pub fn load_port_flags(
    local_root: &Path,
    settings: &Settings,
    id: &str,
) -> Vec<ocean_core::recipe::FlagSpec> {
    let path = port_dir(local_root, settings, id).join("flags.json");
    let Some(Value::Array(items)) = read_json(&path) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| serde_json::from_value::<ocean_core::recipe::FlagSpec>(item).ok())
        .filter(|flag| !flag.key.trim().is_empty())
        .collect()
}

fn non_empty_json_value(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::String(s) => !s.trim().is_empty(),
        _ => true,
    }
}

/// Returns the merged flag definitions for a port: shipped recipe flags overlaid with
/// `<port_dir>/flags.json` (which carries live values and `isChecked` defaults).
pub fn effective_flags(
    local_root: &Path,
    settings: &Settings,
    id: &str,
    recipe: Option<&Recipe>,
) -> Vec<ocean_core::recipe::FlagSpec> {
    let mut out = recipe.map(|r| r.flags.clone()).unwrap_or_default();
    for local in load_port_flags(local_root, settings, id) {
        if let Some(existing) = out
            .iter_mut()
            .find(|f| f.key.trim().eq_ignore_ascii_case(local.key.trim()))
        {
            if non_empty_json_value(&local.value) {
                existing.value = local.value;
            }
            if non_empty_json_value(&local.default) {
                existing.default = local.default;
            }
            if !local.off_value.is_null() {
                existing.off_value = local.off_value;
            }
            if let Some(checked) = local.extra.get("isChecked") {
                existing.extra.insert("isChecked".to_owned(), checked.clone());
            }
            if existing.label.trim().is_empty() && !local.label.trim().is_empty() {
                existing.label = local.label;
            }
            if existing.desc.trim().is_empty() && !local.desc.trim().is_empty() {
                existing.desc = local.desc;
            }
        } else {
            out.push(local);
        }
    }
    out
}

/// Syncs `isChecked` and `value` fields in `<port_dir>/flags.json` (when present) from `options.json`.
pub fn sync_port_flags_json(
    local_root: &Path,
    settings: &Settings,
    id: &str,
    options: &Map<String, Value>,
) {
    let path = port_dir(local_root, settings, id).join("flags.json");
    let Some(Value::Array(mut items)) = read_json(&path) else {
        return;
    };
    let mut changed = false;
    for item in &mut items {
        let Some(obj) = item.as_object_mut() else {
            continue;
        };
        let Some(key) = obj.get("key").and_then(Value::as_str).map(str::to_owned) else {
            continue;
        };
        if let Some(stored) = options.get(&key) {
            let on = match stored {
                Value::String(s) => s.trim() == "1" || s.eq_ignore_ascii_case("true"),
                Value::Bool(b) => *b,
                Value::Number(n) => n.as_i64() == Some(1),
                _ => false,
            };
            if obj.get("isChecked").and_then(Value::as_bool) != Some(on) {
                obj.insert("isChecked".to_owned(), Value::Bool(on));
                changed = true;
            }
        }
        let val_key = format!("{key}:value");
        if let Some(val) = options.get(&val_key) {
            if obj.get("value") != Some(val) {
                obj.insert("value".to_owned(), val.clone());
                changed = true;
            }
        }
    }
    if changed
        && let Ok(text) = serde_json::to_string_pretty(&Value::Array(items))
    {
        let _ = atomic_write(&path, text.as_bytes());
    }
}

/// Looks up the recipe for a port, preferring runners (they carry the shipped recipe).
pub fn recipe_for_id(catalog: &crate::catalog::Catalog, id: &str) -> Option<Recipe> {
    let id = id.trim();
    catalog
        .runners
        .iter()
        .find(|runner| runner.id.eq_ignore_ascii_case(id))
        .map(|runner| runner.recipe.clone())
        .filter(|recipe| !recipe.id.is_empty())
        .or_else(|| {
            catalog
                .recipes
                .iter()
                .find(|recipe| recipe.id.eq_ignore_ascii_case(id))
                .cloned()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_round_trips() {
        let raw = "2026-12-20T12:34:56.789Z";
        let parsed = parse_iso_unix(raw).unwrap();
        assert_eq!(iso_seconds(parsed), "2026-12-20T12:34:56");
        assert!(parse_iso_unix("2026-12-20T12:34:56").is_some());
    }

    #[test]
    fn expand_env_replaces_known_and_unknown_tokens() {
        let temp = std::env::var("TEMP").unwrap_or_default();
        assert!(expand_env("%TEMP%/x").starts_with(&temp.replace('/', "\\")) || temp.is_empty());
        assert_eq!(expand_env("%VL_NO_SUCH_VAR%/x"), "%VL_NO_SUCH_VAR%/x");
    }

    #[test]
    fn load_settings_does_not_resurrect_backup_when_missing() {
        let dir = std::env::temp_dir().join(format!(
            "ocean_store_bak_test_{}_{}",
            std::process::id(),
            now_unix()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let bak_json = r#"{"gameFolder":"C:\\FakeGame"}"#;
        fs::write(dir.join("settings.json.bak"), bak_json).unwrap();

        let missing = load_settings(&dir);
        assert_eq!(missing.game_folder(), None);

        fs::write(dir.join("settings.json"), "{ not valid json").unwrap();
        let corrupt = load_settings(&dir);
        assert_eq!(corrupt.game_folder(), Some(r"C:\FakeGame"));

        let _ = fs::remove_dir_all(&dir);
    }
}

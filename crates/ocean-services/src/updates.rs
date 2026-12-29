//! In-app self-update check against the OceanLauncher GitHub Releases API.

use std::cmp::Ordering;
use std::time::Duration;

use ocean_core::settings::Settings;
use serde_json::Value;

use crate::net;

pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/gavesh-uhh/OceanLauncher/releases/latest";
pub const RELEASES_PAGE_URL: &str =
    "https://github.com/gavesh-uhh/OceanLauncher/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Parses `v0.1.2`, `0.1.2`, `0.2`, or `v1.0.0-beta.1`.
pub fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    let no_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let no_build = no_v.split('+').next()?;
    let (core, pre) = match no_build.split_once('-') {
        Some((c, p)) if !p.trim().is_empty() => (c, Some(p.trim().to_owned())),
        Some((c, _)) => (c, None),
        None => (no_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = match parts.next() {
        Some(p) => p.parse::<u64>().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub tag: String,
    pub release_name: String,
    pub html_url: String,
    pub notes_preview: String,
    pub has_update: bool,
}

fn trim_notes_preview(raw: &str) -> String {
    let joined: String = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(2)
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = joined.chars();
    let preview: String = chars.by_ref().take(180).collect();
    if chars.next().is_some() {
        format!("{}...", preview.trim_end())
    } else {
        preview
    }
}

pub fn parse_release_json(body: &str, current_version: &str) -> Result<UpdateInfo, String> {
    let value: Value = serde_json::from_str(body.trim_start_matches('\u{feff}'))
        .map_err(|err| format!("Invalid GitHub release response: {err}"))?;
    if value.get("draft").and_then(Value::as_bool).unwrap_or(false) {
        return Err("Latest release entry is a draft.".to_owned());
    }
    let tag = value
        .get("tag_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "GitHub release response is missing tag_name.".to_owned())?
        .to_owned();
    let latest_version = tag
        .strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(&tag)
        .to_owned();
    let release_name = value
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&tag)
        .to_owned();
    let html_url = value
        .get("html_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(RELEASES_PAGE_URL)
        .to_owned();
    let notes_preview = value
        .get("body")
        .and_then(Value::as_str)
        .map(trim_notes_preview)
        .unwrap_or_default();
    let has_update = is_newer_version(&tag, current_version);

    Ok(UpdateInfo {
        current_version: current_version.to_owned(),
        latest_version,
        tag,
        release_name,
        html_url,
        notes_preview,
        has_update,
    })
}

pub fn check_latest_release(
    settings: Option<&Settings>,
    current_version: &str,
) -> Result<UpdateInfo, String> {
    let body = net::get_text_short(RELEASES_API_URL, settings, Duration::from_secs(8))?;
    parse_release_json(&body, current_version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_handles_prefixes_and_prerelease() {
        assert!(is_newer_version("0.1.2", "0.1.1"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(is_newer_version("0.1.1", "0.1.1-beta.1"));
        assert!(!is_newer_version("0.1.1", "0.1.1"));
        assert!(!is_newer_version("v0.1.0", "0.1.1"));
        assert!(!is_newer_version("0.1.1-alpha.1", "0.1.1"));
        assert!(!is_newer_version("not-a-version", "0.1.1"));
    }

    #[test]
    fn parses_release_json_and_trims_preview() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "name": "OceanLauncher 0.2.0",
            "html_url": "https://github.com/gavesh-uhh/OceanLauncher/releases/tag/v0.2.0",
            "draft": false,
            "body": "First line of notes.\n\nSecond line of notes.\nThird line ignored."
        }"#;
        let info = parse_release_json(json, "0.1.1").unwrap();
        assert!(info.has_update);
        assert_eq!(info.latest_version, "0.2.0");
        assert_eq!(info.tag, "v0.2.0");
        assert_eq!(info.notes_preview, "First line of notes. Second line of notes.");
    }

    #[test]
    fn rejects_draft_or_missing_tag() {
        assert!(parse_release_json(r#"{"draft":true,"tag_name":"v0.2.0"}"#, "0.1.1").is_err());
        assert!(parse_release_json(r#"{"name":"empty"}"#, "0.1.1").is_err());
    }
}

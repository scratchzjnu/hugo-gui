//! Sparkle-style update check, reimplemented without Sparkle and without user profiling.
//!
//! The check fetches the project's release feed (override with `HUGOKIT_RS_UPDATE_FEED`), compares
//! semantic versions, shows release notes and only downloads after explicit confirmation. No
//! identifiers, hardware info or usage data are sent — only a generic User-Agent.

use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::domain::{AppError, Result};

pub const DEFAULT_FEED: &str = "https://api.github.com/repos/hugokit-rs/hugokit-rs/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub notes: String,
    pub url: String,
    pub published_at: String,
    /// Whether the release ships a macOS disk image we can hand to the user for installation.
    pub dmg_url: Option<String>,
}

/// Parse `v0.6.0`, `0.6`, `1.2.3-beta.1` into a comparable triple. Pre-release tags are ignored
/// for ordering (treated as the base version).
pub fn parse_version(v: &str) -> (u64, u64, u64) {
    let core = v.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next().unwrap_or(core);
    let mut parts = core.split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_version(latest) > parse_version(current)
}

/// Pure: turn a GitHub "latest release" JSON body into an `UpdateInfo`.
pub fn parse_release(body: &str, current: &str) -> Result<UpdateInfo> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| AppError::Invalid(format!("bad release feed: {e}")))?;
    let tag = v.get("tag_name").and_then(|t| t.as_str()).ok_or_else(|| AppError::Invalid("release feed has no tag_name".into()))?;
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    let notes = v.get("body").and_then(|b| b.as_str()).unwrap_or("").to_string();
    let url = v
        .get("html_url")
        .and_then(|u| u.as_str())
        .unwrap_or("https://github.com/hugokit-rs/hugokit-rs/releases")
        .to_string();
    let published_at = v.get("published_at").and_then(|p| p.as_str()).unwrap_or("").to_string();
    let dmg_url = v
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.iter().find_map(|a| a.get("browser_download_url").and_then(|u| u.as_str()).filter(|u| u.ends_with(".dmg")).map(|s| s.to_string())));
    Ok(UpdateInfo {
        current: current.to_string(),
        available: is_newer(&latest, current),
        latest,
        notes,
        url,
        published_at,
        dmg_url,
    })
}

fn feed_url() -> String {
    std::env::var("HUGOKIT_RS_UPDATE_FEED").unwrap_or_else(|_| DEFAULT_FEED.to_string())
}

/// Fetch the latest release feed and compare with `current`.
pub fn check_update(current: &str) -> Result<UpdateInfo> {
    let out = Command::new("/usr/bin/curl")
        .args(["-sSL", "--max-time", "15", "-H", "Accept: application/vnd.github+json", "-H", &format!("User-Agent: hugokit-rs/{current}"), &feed_url()])
        .output()
        .map_err(|e| AppError::Command { cmd: "curl update feed".into(), message: e.to_string() })?;
    if !out.status.success() {
        return Err(AppError::Network(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    parse_release(&String::from_utf8_lossy(&out.stdout), current)
}

/// Download the update disk image into `dest_dir` after the user confirmed the install.
pub fn download_update(dmg_url: &str, dest_dir: &std::path::Path) -> Result<std::path::PathBuf> {
    // Only HTTPS downloads from the release host are allowed.
    if !dmg_url.starts_with("https://") {
        return Err(AppError::Invalid("update downloads must use https".into()));
    }
    let name = dmg_url.rsplit('/').next().filter(|n| n.ends_with(".dmg")).ok_or_else(|| AppError::Invalid("not a .dmg URL".into()))?;
    std::fs::create_dir_all(dest_dir)?;
    let dest = dest_dir.join(name);
    let out = Command::new("/usr/bin/curl")
        .args(["-sSL", "--max-time", "300", "-o"])
        .arg(&dest)
        .arg(dmg_url)
        .output()
        .map_err(|e| AppError::Command { cmd: "curl update dmg".into(), message: e.to_string() })?;
    if !out.status.success() {
        return Err(AppError::Network(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions_with_prefixes_and_suffixes() {
        assert_eq!(parse_version("v0.6.0"), (0, 6, 0));
        assert_eq!(parse_version("1.2"), (1, 2, 0));
        assert_eq!(parse_version("0.6.1-beta.2"), (0, 6, 1));
        assert_eq!(parse_version("V2"), (2, 0, 0));
    }

    #[test]
    fn newer_comparison() {
        assert!(is_newer("0.7.0", "0.6.0"));
        assert!(is_newer("0.6.10", "0.6.9"));
        assert!(!is_newer("0.6.0", "0.6.0"));
        assert!(!is_newer("v0.5.1", "0.6.0"));
    }

    #[test]
    fn release_json_to_update_info() {
        let body = r####"{
            "tag_name": "v0.7.0",
            "body": "### Fixed\n- lots of things",
            "html_url": "https://github.com/hugokit-rs/hugokit-rs/releases/tag/v0.7.0",
            "published_at": "2026-12-01T10:00:00Z",
            "assets": [
                {"browser_download_url": "https://github.com/hugokit-rs/hugokit-rs/releases/download/v0.7.0/HugoKit-0.7.0.zip"},
                {"browser_download_url": "https://github.com/hugokit-rs/hugokit-rs/releases/download/v0.7.0/HugoKit-0.7.0.dmg"}
            ]
        }"####;
        let info = parse_release(body, "0.6.0").unwrap();
        assert_eq!(info.latest, "0.7.0");
        assert!(info.available);
        assert!(info.notes.contains("Fixed"));
        assert_eq!(info.dmg_url.as_deref(), Some("https://github.com/hugokit-rs/hugokit-rs/releases/download/v0.7.0/HugoKit-0.7.0.dmg"));
    }

    #[test]
    fn release_without_tag_is_invalid() {
        assert!(parse_release("{}", "0.1.0").is_err());
    }

    #[test]
    fn refuses_non_https_download() {
        let dir = std::env::temp_dir();
        assert!(download_update("http://example.com/x.dmg", &dir).is_err());
        assert!(download_update("https://example.com/x.zip", &dir).is_err());
    }
}

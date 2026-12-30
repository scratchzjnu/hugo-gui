use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::domain::Result;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HugoInfo {
    pub path: String,
    pub version: String,
    pub extended: bool,
    pub with_deploy: bool,
    pub os: String,
    pub arch: String,
    pub raw: String,
}

/// Detection order mirrors HugoKit exactly.
pub const CANDIDATE_PATHS: &[&str] = &[
    "/opt/homebrew/bin/hugo",
    "/usr/local/bin/hugo",
    "/usr/bin/hugo",
    "/home/linuxbrew/.linuxbrew/bin/hugo",
    "~/.local/bin/hugo",
];

pub fn candidate_paths() -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    CANDIDATE_PATHS
        .iter()
        .map(|p| {
            if let Some(rest) = p.strip_prefix("~/") {
                home.join(rest)
            } else {
                PathBuf::from(p)
            }
        })
        .collect()
}

/// Parse `hugo version` output.
/// Example: `hugo v0.160.1+extended+withdeploy darwin/amd64 BuildDate=... VendorInfo=Homebrew`
pub fn parse_version(output: &str) -> Option<HugoInfo> {
    let line = output.lines().find(|l| l.trim_start().starts_with("hugo v"))?;
    let parts: Vec<&str> = line.split_whitespace().collect();
    let ver_token = parts.get(1)?;
    let version = ver_token.strip_prefix('v')?.split('+').next()?.to_string();
    let extended = ver_token.contains("+extended");
    let with_deploy = ver_token.contains("+withdeploy");
    let target = parts.get(2)?;
    let (os, arch) = target.split_once('/')?;
    Some(HugoInfo {
        path: String::new(),
        version,
        extended,
        with_deploy,
        os: os.to_string(),
        arch: arch.to_string(),
        raw: line.to_string(),
    })
}

pub fn info_for_binary(path: &Path) -> Result<Option<HugoInfo>> {
    if !path.is_file() {
        return Ok(None);
    }
    let out = Command::new(path).arg("version").output()?;
    if !out.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut info = match parse_version(&text) {
        Some(i) => i,
        None => return Ok(None),
    };
    info.path = path.to_string_lossy().to_string();
    Ok(Some(info))
}

pub fn which_hugo() -> Option<PathBuf> {
    let out = Command::new("/usr/bin/which").arg("hugo").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(PathBuf::from(s)) }
}

pub fn detect_hugo() -> Option<HugoInfo> {
    for path in candidate_paths() {
        if let Ok(Some(info)) = info_for_binary(&path) {
            return Some(info);
        }
    }
    let path = which_hugo()?;
    info_for_binary(&path).ok().flatten()
}

pub fn has_homebrew() -> bool {
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .iter()
        .any(|p| Path::new(p).is_file())
        || Command::new("/usr/bin/which")
            .arg("brew")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
}

pub fn has_dart_sass(hugo_dir: &Path) -> bool {
    let local = hugo_dir.join("sass");
    if local.is_file() {
        return true;
    }
    Command::new("/usr/bin/which")
        .arg("sass")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn hugo_install_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("/"))
        .join(".local/bin")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_extended_version_line() {
        let info = parse_version("hugo v0.160.1+extended+withdeploy darwin/arm64 BuildDate=2026-04-08T14:02:42Z VendorInfo=Homebrew").unwrap();
        assert_eq!(info.version, "0.160.1");
        assert!(info.extended);
        assert!(info.with_deploy);
        assert_eq!(info.os, "darwin");
        assert_eq!(info.arch, "arm64");
    }

    #[test]
    fn parses_standard_version_line() {
        let info = parse_version("hugo v0.146.0 darwin/amd64 BuildDate=unknown").unwrap();
        assert_eq!(info.version, "0.146.0");
        assert!(!info.extended);
        assert_eq!(info.arch, "amd64");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_version("command not found").is_none());
    }
}

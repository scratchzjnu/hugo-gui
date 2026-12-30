use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::config::edit::{apply_fields, load_config, save_config};
use crate::domain::{AppError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeInfo {
    pub name: String,
    pub exists_on_disk: bool,
    pub active: bool,
}

pub fn configured_themes(site_root: &Path) -> Vec<String> {
    let Ok(doc) = load_config(site_root) else { return Vec::new() };
    match doc.parsed.get("theme") {
        Some(serde_json::Value::String(s)) => vec![s.clone()],
        Some(serde_json::Value::Array(items)) => items.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
        _ => Vec::new(),
    }
}

pub fn list_themes(site_root: &Path) -> Vec<ThemeInfo> {
    let configured = configured_themes(site_root);
    let mut names: Vec<String> = configured.clone();
    if let Ok(entries) = fs::read_dir(site_root.join("themes")) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                let n = e.file_name().to_string_lossy().to_string();
                if !names.contains(&n) { names.push(n); }
            }
        }
    }
    names
        .into_iter()
        .map(|name| ThemeInfo {
            exists_on_disk: site_root.join("themes").join(&name).is_dir(),
            active: configured.first().map(|t| t == &name).unwrap_or(false),
            name,
        })
        .collect()
}

pub fn validate_theme_name(name: &str) -> Result<()> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(AppError::Invalid("theme name may only contain letters, numbers and hyphens".into()));
    }
    Ok(())
}

pub fn new_blank_theme(site_root: &Path, name: &str, include_placeholder: bool, set_active: bool) -> Result<()> {
    validate_theme_name(name)?;
    let hugo = crate::hugo::detect::detect_hugo().ok_or(AppError::HugoNotFound)?;
    if site_root.join("themes").join(name).exists() {
        return Err(AppError::Conflict(format!("theme {name} already exists")));
    }
    let out = Command::new(&hugo.path)
        .current_dir(site_root)
        .args(["new", "theme", name])
        .output()?;
    if !out.status.success() {
        return Err(AppError::Command {
            cmd: "hugo new theme".into(),
            message: String::from_utf8_lossy(&out.stderr).to_string(),
        });
    }
    let theme_dir = site_root.join("themes").join(name);
    if !include_placeholder {
        let content = theme_dir.join("content");
        if content.exists() {
            fs::remove_dir_all(content)?;
        }
    }
    if set_active {
        let doc = load_config(site_root)?;
        let mut u = BTreeMap::new();
        u.insert("theme".to_string(), name.to_string());
        let new_raw = apply_fields(&doc, &u)?;
        save_config(site_root, &doc.raw, &new_raw)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateFile {
    pub path: String,       // relative to layouts/, e.g. _default/single.html
    pub source: String,     // "project" or theme name
    pub group: String,      // first path segment
}

fn collect_layouts(root: &Path, source: &str, out: &mut BTreeMap<String, TemplateFile>) {
    if !root.exists() { return; }
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() { continue; }
        let rel = entry.path().strip_prefix(root).unwrap_or(entry.path());
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        let group = rel_str.split('/').next().unwrap_or("").to_string();
        // Project files win: only insert if not already present.
        out.entry(rel_str.clone()).or_insert(TemplateFile {
            path: rel_str,
            source: source.to_string(),
            group,
        });
    }
}

/// Merge project layouts/ with every theme's layouts/; project takes precedence.
pub fn template_tree(site_root: &Path) -> Vec<TemplateFile> {
    let mut map: BTreeMap<String, TemplateFile> = BTreeMap::new();
    collect_layouts(&site_root.join("layouts"), "project", &mut map);
    let themes = configured_themes(site_root);
    let mut all_themes = themes.clone();
    if let Ok(entries) = fs::read_dir(site_root.join("themes")) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                let n = e.file_name().to_string_lossy().to_string();
                if !all_themes.contains(&n) { all_themes.push(n); }
            }
        }
    }
    for theme in all_themes {
        collect_layouts(&site_root.join("themes").join(&theme).join("layouts"), &theme, &mut map);
    }
    map.into_values().collect()
}

/// Partials, shortcodes and baseof render only within another template → fall back to home page.
pub fn preview_falls_back_to_home(layout_path: &str) -> bool {
    let p = layout_path.to_lowercase();
    p.starts_with("partials/")
        || p.starts_with("shortcodes/")
        || p.ends_with("baseof.html")
        || p.contains("/partials/")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkAction {
    KeepInPanel,
    OpenExternal,
    Block,
}

/// Template Preview link policy: keep same-origin preview links inside the panel,
/// external http(s) links go to the system browser, other local ports and custom schemes are blocked.
pub fn classify_preview_link(href: &str, preview_origin: &str) -> LinkAction {
    let lower = href.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        if lower.starts_with(&preview_origin.to_lowercase()) {
            return LinkAction::KeepInPanel;
        }
        let rest = lower.split_once("://").map(|x| x.1).unwrap_or("");
        let host = rest.split('/').next().unwrap_or("");
        let is_local = host.starts_with("localhost") || host.starts_with("127.0.0.1");
        if is_local { LinkAction::Block } else { LinkAction::OpenExternal }
    } else if lower.starts_with("mailto:") || lower.starts_with('#') || lower.starts_with('/') {
        if lower.starts_with('#') || lower.starts_with('/') { LinkAction::KeepInPanel } else { LinkAction::OpenExternal }
    } else if href.contains(':') {
        LinkAction::Block
    } else {
        LinkAction::KeepInPanel
    }
}

pub fn theme_path(site_root: &Path, name: &str) -> PathBuf {
    site_root.join("themes").join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_theme_names() {
        assert!(validate_theme_name("my-theme").is_ok());
        assert!(validate_theme_name("../evil").is_err());
        assert!(validate_theme_name("has space").is_err());
    }

    #[test]
    fn merges_template_tree_with_project_precedence() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("hugo.toml"), "theme = \"demo\"\n").unwrap();
        fs::create_dir_all(root.join("layouts/_default")).unwrap();
        fs::create_dir_all(root.join("themes/demo/layouts/_default")).unwrap();
        fs::write(root.join("layouts/_default/single.html"), "project").unwrap();
        fs::write(root.join("themes/demo/layouts/_default/single.html"), "theme").unwrap();
        fs::write(root.join("themes/demo/layouts/index.html"), "theme index").unwrap();
        let tree = template_tree(root);
        let single = tree.iter().find(|t| t.path == "_default/single.html").unwrap();
        assert_eq!(single.source, "project");
        let index = tree.iter().find(|t| t.path == "index.html").unwrap();
        assert_eq!(index.source, "demo");
    }

    #[test]
    fn preview_fallback_and_link_policy() {
        assert!(preview_falls_back_to_home("partials/head.html"));
        assert!(preview_falls_back_to_home("shortcodes/note.html"));
        assert!(preview_falls_back_to_home("_default/baseof.html"));
        assert!(!preview_falls_back_to_home("_default/single.html"));
        assert_eq!(classify_preview_link("http://localhost:1313/posts/a/", "http://localhost:1313"), LinkAction::KeepInPanel);
        assert_eq!(classify_preview_link("https://example.com/x", "http://localhost:1313"), LinkAction::OpenExternal);
        assert_eq!(classify_preview_link("http://localhost:9999/x", "http://localhost:1313"), LinkAction::Block);
        assert_eq!(classify_preview_link("javascript:alert(1)", "http://localhost:1313"), LinkAction::Block);
    }
}

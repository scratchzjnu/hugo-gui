use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::domain::error::{AppError, Result};
use crate::domain::paths::app_support_dir;

pub const CONFIG_FILES: &[&str] = &[
    "hugo.toml", "hugo.yaml", "hugo.yml", "hugo.json",
    "config.toml", "config.yaml", "config.yml", "config.json",
];

pub const EXPECTED_DIRS: &[&str] = &["content", "layouts", "themes", "archetypes", "static"];

pub const SKIP_SCAN_DIRS: &[&str] = &[
    "public", "resources", "themes", "archetypes", ".git", "node_modules", ".build", "vendor",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigLocation {
    /// Path relative to site root: a config file or `config` directory.
    pub relative: String,
    pub is_directory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteValidation {
    pub valid: bool,
    pub config: Option<ConfigLocation>,
    pub warning: Option<String>,
}

pub fn detect_config(root: &Path) -> Option<ConfigLocation> {
    for name in CONFIG_FILES {
        if root.join(name).is_file() {
            return Some(ConfigLocation { relative: (*name).to_string(), is_directory: false });
        }
    }
    if root.join("config").is_dir() {
        return Some(ConfigLocation { relative: "config".to_string(), is_directory: true });
    }
    None
}

pub fn validate_site(root: &Path) -> SiteValidation {
    match detect_config(root) {
        None => SiteValidation { valid: false, config: None, warning: None },
        Some(config) => {
            let has_dir = EXPECTED_DIRS.iter().any(|d| root.join(d).is_dir());
            let warning = if has_dir {
                None
            } else {
                Some("Config found, but looks incomplete".to_string())
            };
            SiteValidation { valid: true, config: Some(config), warning }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteRecord {
    pub id: String,
    pub name: String,
    pub path: String,
    pub pinned: bool,
    pub group: Option<String>,
    pub emoji: Option<String>,
    pub archived: bool,
    pub last_page: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RegistryData {
    pub sites: Vec<SiteRecord>,
    pub watched_folders: Vec<String>,
}

pub struct SiteRegistry {
    pub data: RegistryData,
    file: PathBuf,
}

impl SiteRegistry {
    pub fn empty() -> Self {
        Self { data: RegistryData::default(), file: app_support_dir().join("sites.json") }
    }

    pub fn load() -> Result<Self> {
        let file = app_support_dir().join("sites.json");
        let data = if file.exists() {
            serde_json::from_slice(&fs::read(&file)?)?
        } else {
            RegistryData::default()
        };
        Ok(Self { data, file })
    }

    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&self.file, serde_json::to_vec_pretty(&self.data)?)?;
        Ok(())
    }

    pub fn add_site(&mut self, path: &Path) -> Result<(SiteRecord, SiteValidation)> {
        let resolved = path.canonicalize()?;
        let validation = validate_site(&resolved);
        if !validation.valid {
            return Err(AppError::NotAHugoSite(resolved.display().to_string()));
        }
        let id = site_id(&resolved);
        if let Some(existing) = self.data.sites.iter().find(|s| s.id == id) {
            return Ok((existing.clone(), validation));
        }
        let record = SiteRecord {
            id,
            name: resolved.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Site".into()),
            path: resolved.to_string_lossy().to_string(),
            pinned: false,
            group: None,
            emoji: None,
            archived: false,
            last_page: None,
        };
        self.data.sites.push(record.clone());
        self.save()?;
        Ok((record, validation))
    }

    pub fn remove_site(&mut self, id: &str) -> Result<()> {
        self.data.sites.retain(|s| s.id != id);
        self.save()
    }

    /// Scan a parent folder up to 3 levels deep, skipping known non-site directories.
    pub fn watch_folder(&mut self, root: &Path) -> Result<Vec<SiteRecord>> {
        let resolved = root.canonicalize()?;
        if !self.data.watched_folders.contains(&resolved.to_string_lossy().to_string()) {
            self.data.watched_folders.push(resolved.to_string_lossy().to_string());
        }
        let mut added = Vec::new();
        for entry in WalkDir::new(&resolved)
            .min_depth(1)
            .max_depth(3)
            .into_iter()
            .filter_entry(|e| {
                !e.file_name().to_string_lossy().starts_with('.')
                    && !SKIP_SCAN_DIRS.contains(&e.file_name().to_string_lossy().as_ref())
            })
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_dir() {
                continue;
            }
            if let Ok((rec, _)) = self.add_site(entry.path()) {
                added.push(rec);
            }
        }
        self.save()?;
        Ok(added)
    }

    pub fn rescan(&mut self) -> Result<Vec<SiteRecord>> {
        let folders = self.data.watched_folders.clone();
        let mut added = Vec::new();
        for f in folders {
            added.extend(self.watch_folder(Path::new(&f))?);
        }
        Ok(added)
    }
}

pub fn site_id(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(path.to_string_lossy().as_bytes());
    hex::encode(&h.finalize()[..12])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SiteTemplate {
    HugoKitStarter,
    Blank { config_format: String },
}

pub fn create_site(
    name: &str,
    parent: &Path,
    template: &SiteTemplate,
    git_init: bool,
) -> Result<PathBuf> {
    create_site_with_options(name, parent, template, git_init, &crate::domain::starter::StarterOptions::default())
}

/// Like [`create_site`] but lets the Starter sections (blog/projects/about/theme toggle/tags) be toggled.
pub fn create_site_with_options(
    name: &str,
    parent: &Path,
    template: &SiteTemplate,
    git_init: bool,
    starter_options: &crate::domain::starter::StarterOptions,
) -> Result<PathBuf> {
    if name.is_empty() || name.contains('/') || name.contains('\\') {
        return Err(AppError::Invalid("invalid site name".into()));
    }
    let hugo = crate::hugo::detect::detect_hugo().ok_or(AppError::HugoNotFound)?;
    let target = parent.join(name);
    if target.exists() {
        return Err(AppError::Conflict(format!("{} already exists", target.display())));
    }
    let staging = tempfile::tempdir()?;
    let staged_site = staging.path().join(name);
    let mut cmd = Command::new(&hugo.path);
    cmd.args(["new", "site", name]).current_dir(staging.path());
    if let SiteTemplate::Blank { config_format } = template {
        cmd.arg("--format").arg(config_format);
    }
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(AppError::Command {
            cmd: "hugo new site".into(),
            message: String::from_utf8_lossy(&out.stderr).to_string(),
        });
    }
    // Create welcome content and essential dirs for Blank.
    let content_dir = staged_site.join("content");
    fs::create_dir_all(&content_dir)?;
    fs::write(
        content_dir.join("_index.md"),
        format!("---\ntitle: \"{name}\"\n---\n\nWelcome to your new Hugo site.\n"),
    )?;
    if matches!(template, SiteTemplate::HugoKitStarter) {
        write_starter_files_with(&staged_site, name, starter_options)?;
    }
    if git_init {
        let out = Command::new("git").args(["init", "-q"]).current_dir(&staged_site).output()?;
        if !out.status.success() {
            return Err(AppError::Command {
                cmd: "git init".into(),
                message: String::from_utf8_lossy(&out.stderr).to_string(),
            });
        }
    }
    fs::rename(&staged_site, &target)?;
    Ok(target)
}

/// Lay down the embedded HugoKit Starter: config, layouts (baseof/single/list/index/404/archives +
/// head/seo/header/footer/search partials), static assets (CSS with dark mode, JS theme toggle and
/// Cmd+K search), JSON search index, llms.txt, robots.txt and optional sections.
fn write_starter_files_with(site: &Path, name: &str, opts: &crate::domain::starter::StarterOptions) -> Result<()> {
    use crate::domain::starter;
    for (rel, body) in starter::FILES {
        let path = site.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, body)?;
    }
    fs::write(site.join("hugo.toml"), starter::render_config(name, opts))?;
    if opts.about {
        let (rel, body) = starter::ABOUT_FILE;
        let path = site.join(rel);
        if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
        fs::write(path, body)?;
    }
    for (rel, body) in starter::optional_sections(opts) {
        let path = site.join(rel);
        if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
        fs::write(path, body)?;
    }
    let content_dir = site.join("content");
    fs::create_dir_all(&content_dir)?;
    fs::write(content_dir.join("_index.md"), starter::home_content(name))?;
    let _ = fs::create_dir_all(site.join("archetypes"));
    let _ = fs::write(site.join("archetypes/default.md"), "+++\ntitle = \"{{ replace .File.ContentBaseName \"-\" \" \" | title }}\"\ndate = {{ .Date }}\ndraft = true\n+++\n");
    Ok(())
}

pub fn import_from_git(url: &str, parent: &Path) -> Result<PathBuf> {
    if !url.starts_with("https://github.com/") && !url.starts_with("git@") {
        return Err(AppError::Invalid("unsupported Git URL".into()));
    }
    let repo_name = url
        .trim_end_matches(".git")
        .rsplit('/')
        .next()
        .unwrap_or("site")
        .to_string();
    let target = parent.join(repo_name);
    let out = Command::new("git")
        .args(["clone", "--recurse-submodules", url, target.to_str().unwrap_or("")])
        .output()?;
    if !out.status.success() {
        return Err(AppError::Command {
            cmd: "git clone".into(),
            message: String::from_utf8_lossy(&out.stderr).to_string(),
        });
    }
    Ok(target)
}

/// Ensure `.hugokit/` and `public/` stay out of Git.
pub fn ensure_gitignore(site_root: &Path) -> Result<()> {
    let path = site_root.join(".gitignore");
    let mut content = if path.exists() { fs::read_to_string(&path)? } else { String::new() };
    let mut changed = false;
    for line in [".hugokit/", "public/"] {
        if !content.lines().any(|l| l.trim() == line) {
            if !content.is_empty() && !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(line);
            content.push('\n');
            changed = true;
        }
    }
    if changed {
        fs::write(path, content)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_hugo_configs() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!validate_site(dir.path()).valid);
        fs::write(dir.path().join("hugo.yaml"), "title: test\n").unwrap();
        let v = validate_site(dir.path());
        assert!(v.valid);
        assert_eq!(v.config.unwrap().relative, "hugo.yaml");
        assert_eq!(v.warning.unwrap(), "Config found, but looks incomplete");
        fs::create_dir(dir.path().join("content")).unwrap();
        assert!(validate_site(dir.path()).warning.is_none());
    }

    #[test]
    fn watch_folder_scans_three_levels_and_skips_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for p in ["a/site1", "a/b/site2", "a/b/c/site3", "a/b/c/d/too-deep", "public/fake", "themes/fake"] {
            let full = root.join(p);
            fs::create_dir_all(&full).unwrap();
            fs::write(full.join("hugo.toml"), "title='x'\n").unwrap();
        }
        let mut reg = SiteRegistry { data: RegistryData::default(), file: root.join("reg.json") };
        let found = reg.watch_folder(root).unwrap();
        let names: Vec<String> = found.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names.len(), 2);
        assert!(names.contains(&"site1".into()));
        assert!(names.contains(&"site2".into()));
        assert!(!names.contains(&"site3".into()));
        assert!(!names.contains(&"too-deep".into()));
        assert!(!names.contains(&"fake".into()));
    }

    #[test]
    fn gitignore_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        ensure_gitignore(dir.path()).unwrap();
        ensure_gitignore(dir.path()).unwrap();
        let s = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert_eq!(s.matches(".hugokit/").count(), 1);
    }
}

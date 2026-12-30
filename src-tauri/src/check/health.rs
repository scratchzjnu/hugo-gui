use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::SystemTime;

use regex::Regex;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::check::build::{build_isolated, output_dir, BuildOutcome};
use crate::config::edit::load_config;
use crate::content::media::{MEDIA_EXTENSIONS, IMAGE_EXTENSIONS};
use crate::content::pages::{scan_pages, taxonomy_variants};
use crate::domain::Result;
use crate::hugo::command::BuildOptions;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Note,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    pub detail: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BuildStats {
    pub html_pages: usize,
    pub asset_bytes: u64,
    pub build_seconds: f64,
    pub trend: Vec<f64>,
    pub last_build_ok: bool,
    pub hugo_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckReport {
    pub score: Option<u32>,
    pub findings: Vec<Finding>,
    pub stats: BuildStats,
    pub built: bool,
    pub command: String,
    pub build_errors: Vec<String>,
}

impl CheckReport {
    pub fn count(&self, s: Severity) -> usize {
        self.findings.iter().filter(|f| f.severity == s).count()
    }
}

pub fn compute_score(findings: &[Finding], built: bool) -> Option<u32> {
    if !built { return None; }
    let mut score: i64 = 100;
    for f in findings {
        score -= match f.severity { Severity::Error => 10, Severity::Warning => 5, Severity::Note => 2 };
    }
    Some(score.max(0) as u32)
}

fn html_files(root: &Path) -> Vec<std::path::PathBuf> {
    if !root.exists() { return Vec::new(); }
    WalkDir::new(root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && e.path().extension().and_then(|x| x.to_str()) == Some("html"))
        .map(|e| e.into_path())
        .collect()
}

fn assets_bytes(root: &Path) -> u64 {
    if !root.exists() { return 0; }
    WalkDir::new(root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

fn config_base_url(site_root: &Path) -> Option<String> {
    let doc = load_config(site_root).ok()?;
    doc.parsed
        .get("baseURL")
        .or_else(|| doc.parsed.get("baseurl"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn theme_submodule_empty(site_root: &Path) -> Vec<String> {
    let mut empty = Vec::new();
    let Ok(doc) = load_config(site_root) else { return empty };
    let themes: Vec<String> = match doc.parsed.get("theme") {
        Some(serde_json::Value::String(s)) => vec![s.clone()],
        Some(serde_json::Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    };
    for t in themes {
        let dir = site_root.join("themes").join(&t);
        let is_empty = !dir.exists() || fs::read_dir(&dir).map(|mut it| it.next().is_none()).unwrap_or(true);
        if is_empty && site_root.join(".gitmodules").exists() {
            empty.push(t);
        }
    }
    empty
}

fn git_output(site_root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").current_dir(site_root).args(args).output().ok()?;
    if !out.status.success() { return None; }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Run a full isolated build and produce the Check report (Health + Preflight findings).
pub fn run_check(site_root: &Path, opts: &BuildOptions) -> Result<CheckReport> {
    let outcome: BuildOutcome = build_isolated(site_root, opts)?;
    let mut findings: Vec<Finding> = Vec::new();

    if !outcome.success {
        let errors: Vec<String> = outcome
            .stderr
            .lines()
            .chain(outcome.stdout.lines())
            .filter(|l| l.contains("ERROR") || l.to_lowercase().contains("error"))
            .map(|l| l.to_string())
            .take(20)
            .collect();
        findings.push(Finding {
            id: "build".into(),
            severity: Severity::Error,
            title: "Hugo can't build the site".into(),
            detail: if errors.is_empty() { outcome.stderr.chars().take(600).collect() } else { errors.join("\n") },
            file: None,
            line: None,
            fix: None,
        });
        let stats = BuildStats { build_seconds: outcome.duration_secs, last_build_ok: false, ..Default::default() };
        return Ok(CheckReport {
            score: None,
            findings,
            stats,
            built: false,
            command: outcome.command.clone(),
            build_errors: errors,
        });
    }

    let out_dir = output_dir(site_root);

    // baseURL checks
    match config_base_url(site_root) {
        None => findings.push(Finding {
            id: "baseurl-missing".into(),
            severity: Severity::Error,
            title: "baseURL is missing".into(),
            detail: "Set the site's address in Site › Config, or through the publish target.".into(),
            file: Some("hugo.toml".into()),
            line: None,
            fix: Some("baseurl".into()),
        }),
        Some(url) => {
            let lower = url.to_lowercase();
            if lower.contains("localhost") || lower.contains("127.0.0.1") {
                findings.push(Finding {
                    id: "baseurl-localhost".into(),
                    severity: Severity::Error,
                    title: "baseURL points at localhost".into(),
                    detail: format!("baseURL is {url}. Set the site's public address."),
                    file: Some("hugo.toml".into()),
                    line: None,
                    fix: Some("baseurl".into()),
                });
            } else if !url.ends_with('/') {
                findings.push(Finding {
                    id: "baseurl-slash".into(),
                    severity: Severity::Note,
                    title: "baseURL has no slash at the end".into(),
                    detail: format!("baseURL is {url}; Hugo expects a trailing slash."),
                    file: Some("hugo.toml".into()),
                    line: None,
                    fix: None,
                });
            }
        }
    }

    for t in theme_submodule_empty(site_root) {
        findings.push(Finding {
            id: "theme-submodule".into(),
            severity: Severity::Error,
            title: "Theme submodule folder is empty".into(),
            detail: format!("themes/{t} is an empty Git submodule."),
            file: Some(format!("themes/{t}")),
            line: None,
            fix: Some("submodule".into()),
        });
    }

    for w in &outcome.warnings {
        if w.to_lowercase().contains("raw html") {
            findings.push(Finding {
                id: "raw-html".into(),
                severity: Severity::Warning,
                title: "Raw HTML omitted from Markdown".into(),
                detail: w.clone(),
                file: None,
                line: None,
                fix: Some("raw-html".into()),
            });
        } else {
            findings.push(Finding {
                id: "hugo-warning".into(),
                severity: Severity::Warning,
                title: "Hugo warning".into(),
                detail: w.clone(),
                file: None,
                line: None,
                fix: None,
            });
        }
    }
    for d in &outcome.deprecations {
        findings.push(Finding {
            id: "deprecation".into(),
            severity: Severity::Warning,
            title: "Deprecation warning".into(),
            detail: d.clone(),
            file: None,
            line: None,
            fix: None,
        });
    }

    // Asset / link checks across built HTML (first 50 pages).
    let base_url = config_base_url(site_root).unwrap_or_default();
    let subpath = subpath_of(&base_url);
    let htm = html_files(&out_dir);
    let re_attr = Regex::new(r#"(?:href|src)="([^"]+)""#).unwrap();
    let re_img = Regex::new(r#"!\[\]\(([^)]+)\)"#).unwrap();
    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for page in htm.iter().take(50) {
        let html = fs::read_to_string(page).unwrap_or_default();
        for cap in re_attr.captures_iter(&html) {
            let href = &cap[1];
            if href.starts_with('#') || href.starts_with("mailto:") || href.starts_with("javascript:") { continue; }
            let path_part = href.split(['#', '?']).next().unwrap_or("").to_string();
            if path_part.is_empty() { continue; }
            let rel = if let Some(stripped) = path_part.strip_prefix(&subpath) {
                stripped.trim_start_matches('/').to_string()
            } else if path_part.starts_with('/') {
                // Root-anchored path escaping a subpath deployment
                if !subpath.is_empty() {
                    findings.push(Finding {
                        id: "path-outside-subpath".into(),
                        severity: Severity::Error,
                        title: "Asset path outside the site's subpath".into(),
                        detail: format!("{path_part} does not start with the subpath {subpath}"),
                        file: page.strip_prefix(&out_dir).ok().map(|p| p.to_string_lossy().to_string()),
                        line: None,
                        fix: None,
                    });
                }
                path_part.trim_start_matches('/').to_string()
            } else {
                continue;
            };
            if rel.is_empty() || rel.contains("://") { continue; }
            let target = out_dir.join(&rel);
            let exists = target.exists() || out_dir.join(&rel).with_extension("html").exists() || out_dir.join(&rel).join("index.html").exists();
            if !exists {
                missing.entry(path_part).or_default().push(
                    page.strip_prefix(&out_dir).map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
                );
            }
        }
    }
    for (path, pages) in missing {
        let is_asset = path.contains('.') && !path.ends_with(".html");
        findings.push(Finding {
            id: if is_asset { "missing-asset".into() } else { "broken-link".into() },
            severity: if is_asset { Severity::Error } else { Severity::Warning },
            title: if is_asset { "Page asks for a file that isn't in the build".into() } else { "Broken internal link".into() },
            detail: format!("{path} — used on {} page(s), e.g. {}", pages.len(), pages.first().cloned().unwrap_or_default()),
            file: pages.first().cloned(),
            line: None,
            fix: if is_asset { Some("remove-missing-asset".into()) } else { None },
        });
    }

    // Content-level checks
    let pages = scan_pages(site_root)?;
    let mut no_title = 0;
    let mut no_date = 0;
    let mut no_draft = 0;
    let mut drafts = 0;
    for p in &pages {
        let doc = fs::read_to_string(site_root.join(&p.path)).unwrap_or_default();
        if !doc.contains("title") || p.title.trim().is_empty() { no_title += 1; }
        if p.date.is_none() { no_date += 1; }
        if !doc.lines().any(|l| l.trim_start().starts_with("draft")) { no_draft += 1; }
        if p.draft { drafts += 1; }
        for cap in re_img.captures_iter(&doc) {
            // `![](foo)` → missing alt text
            if cap[0].starts_with("![](") {
                findings.push(Finding {
                    id: "missing-alt".into(),
                    severity: Severity::Warning,
                    title: "Image missing alt text".into(),
                    detail: format!("{}: {}", p.path, &cap[0]),
                    file: Some(p.path.clone()),
                    line: None,
                    fix: None,
                });
                break;
            }
        }
    }
    if no_title > 0 {
        findings.push(Finding {
            id: "missing-title".into(),
            severity: Severity::Warning,
            title: "Pages lack a title".into(),
            detail: format!("{no_title} page(s)"),
            file: None,
            line: None,
            fix: None,
        });
    }
    if no_date > 0 {
        findings.push(Finding {
            id: "missing-date".into(),
            severity: Severity::Note,
            title: "Pages lack a date field".into(),
            detail: format!("{no_date} page(s)"),
            file: None,
            line: None,
            fix: None,
        });
    }
    if no_draft > 0 {
        findings.push(Finding {
            id: "missing-draft".into(),
            severity: Severity::Note,
            title: "Pages lack a draft field".into(),
            detail: format!("{no_draft} page(s)"),
            file: None,
            line: None,
            fix: None,
        });
    }
    if !pages.is_empty() && drafts * 2 > pages.len() {
        findings.push(Finding {
            id: "draft-ratio".into(),
            severity: Severity::Note,
            title: "High share of drafts".into(),
            detail: format!("{drafts} of {} pages are drafts", pages.len()),
            file: None,
            line: None,
            fix: None,
        });
    }

    // Large images
    for root in ["static", "assets"] {
        let dir = site_root.join(root);
        if !dir.exists() { continue; }
        for e in WalkDir::new(&dir).into_iter().filter_map(|e| e.ok()) {
            if !e.file_type().is_file() { continue; }
            let ext = e.path().extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
            if !IMAGE_EXTENSIONS.contains(&ext.as_str()) { continue; }
            if let Ok(m) = e.metadata() {
                if m.len() > 500 * 1024 {
                    findings.push(Finding {
                        id: "large-image".into(),
                        severity: Severity::Warning,
                        title: "Large image".into(),
                        detail: format!("{} is {} KB (limit 500 KB)", e.path().strip_prefix(site_root).unwrap_or(e.path()).display(), m.len() / 1024),
                        file: e.path().strip_prefix(site_root).ok().map(|p| p.to_string_lossy().to_string()),
                        line: None,
                        fix: None,
                    });
                }
            }
        }
    }

    // Favicon
    let favicon = ["static", "assets"].iter().any(|r| {
        ["favicon.ico", "favicon.png", "favicon.svg"].iter().any(|f| site_root.join(r).join(f).exists())
    });
    if !favicon {
        findings.push(Finding {
            id: "no-favicon".into(),
            severity: Severity::Warning,
            title: "No favicon".into(),
            detail: "Add favicon.ico, favicon.png or favicon.svg in static/ or assets/".into(),
            file: None,
            line: None,
            fix: None,
        });
    }
    // Suppress unused MEDIA_EXTENSIONS warning
    let _ = MEDIA_EXTENSIONS;

    // Deprecated config keys
    if let Ok(doc) = load_config(site_root) {
        if let Some(obj) = doc.parsed.as_object() {
            for key in ["pygmentsStyle", "pygmentsCodeFences", "blackfriday", "canonifyURLs", "metaDataFormat"] {
                if obj.contains_key(key) {
                    findings.push(Finding {
                        id: "deprecated-config-key".into(),
                        severity: Severity::Warning,
                        title: "Deprecated config key".into(),
                        detail: format!("{key} is deprecated in Hugo"),
                        file: Some(doc.relative_path.clone()),
                        line: None,
                        fix: None,
                    });
                }
            }
        }
    }

    // Taxonomy spelling variants
    for (_canonical, variants) in taxonomy_variants(site_root)? {
        findings.push(Finding {
            id: "taxonomy-variant".into(),
            severity: Severity::Warning,
            title: "Tag or category spelled in several ways".into(),
            detail: variants.join(" / "),
            file: None,
            line: None,
            fix: Some(format!("taxonomy:{}", variants.join("|"))),
        });
    }

    // Templates using .Site.IsServer
    let layouts = site_root.join("layouts");
    if layouts.exists() {
        for e in WalkDir::new(&layouts).into_iter().filter_map(|e| e.ok()) {
            if !e.file_type().is_file() { continue; }
            if let Ok(text) = fs::read_to_string(e.path()) {
                if text.contains(".Site.IsServer") {
                    findings.push(Finding {
                        id: "site-isserver".into(),
                        severity: Severity::Warning,
                        title: "Templates use .Site.IsServer".into(),
                        detail: "Replace .Site.IsServer with hugo.IsServer".into(),
                        file: e.path().strip_prefix(site_root).ok().map(|p| p.to_string_lossy().to_string()),
                        line: None,
                        fix: Some("site-isserver".into()),
                    });
                }
            }
        }
    }

    // Config keys under the wrong TOML table: known top-level keys found under params.
    if let Ok(doc) = load_config(site_root) {
        if let Some(params) = doc.parsed.get("params").and_then(|p| p.as_object()) {
            for (k, _) in params {
                if ["baseURL", "title", "theme", "languageCode", "locale"].contains(&k.as_str()) {
                    findings.push(Finding {
                        id: "config-wrong-table".into(),
                        severity: Severity::Warning,
                        title: "Config key under the wrong table".into(),
                        detail: format!("params.{k} belongs at the top level of the config"),
                        file: Some(doc.relative_path.clone()),
                        line: None,
                        fix: Some("config-wrong-table".into()),
                    });
                }
            }
        }
    }

    // Pagefind stale index
    let index_dir = site_root.join("static/pagefind");
    if index_dir.exists() {
        if let Some(idx_mtime) = latest_mtime(&index_dir) {
            let newer = pages.iter().any(|p| {
                fs::metadata(site_root.join(&p.path)).and_then(|m| m.modified()).map(|t| t > idx_mtime).unwrap_or(false)
            });
            if newer {
                findings.push(Finding {
                    id: "pagefind-stale".into(),
                    severity: Severity::Note,
                    title: "Search index may be stale".into(),
                    detail: "A page is newer than the Pagefind index".into(),
                    file: None,
                    line: None,
                    fix: None,
                });
            }
        }
    }

    // Git notes
    if let Some(status) = git_output(site_root, &["status", "--porcelain"]) {
        if !status.is_empty() {
            findings.push(Finding {
                id: "git-uncommitted".into(),
                severity: Severity::Note,
                title: "Changes are not committed".into(),
                detail: format!("{} changed file(s)", status.lines().count()),
                file: None,
                line: None,
                fix: None,
            });
        }
        if let Some(ahead) = git_output(site_root, &["rev-list", "--count", "@{u}..HEAD"]) {
            if ahead.parse::<u32>().unwrap_or(0) > 0 {
                findings.push(Finding {
                    id: "git-unpushed".into(),
                    severity: Severity::Note,
                    title: "Commits are not pushed".into(),
                    detail: format!("{ahead} commit(s) ahead of upstream"),
                    file: None,
                    line: None,
                    fix: None,
                });
            }
        }
    }

    // Build time regression: > 2x recent average
    let mut trend = load_build_trend(site_root);
    if !trend.is_empty() {
        let avg: f64 = trend.iter().sum::<f64>() / trend.len() as f64;
        if avg > 0.05 && outcome.duration_secs > avg * 2.0 {
            findings.push(Finding {
                id: "build-regression".into(),
                severity: Severity::Warning,
                title: "Build time regression".into(),
                detail: format!("Last build took {:.2}s, more than twice the recent average of {:.2}s", outcome.duration_secs, avg),
                file: None,
                line: None,
                fix: None,
            });
        }
    }
    trend.push(outcome.duration_secs);
    if trend.len() > 14 { trend.remove(0); }
    save_build_trend(site_root, &trend);

    findings.sort_by_key(|f| match f.severity { Severity::Error => 0, Severity::Warning => 1, Severity::Note => 2 });
    let score = compute_score(&findings, true);
    let stats = BuildStats {
        html_pages: htm.len(),
        asset_bytes: assets_bytes(&out_dir),
        build_seconds: outcome.duration_secs,
        trend,
        last_build_ok: true,
        hugo_version: crate::hugo::detect::detect_hugo().map(|h| h.version),
    };
    Ok(CheckReport { score, findings, stats, built: true, command: outcome.command, build_errors: vec![] })
}

fn subpath_of(base_url: &str) -> String {
    let without_scheme = base_url.split("://").nth(1).unwrap_or(base_url);
    match without_scheme.find('/') {
        Some(idx) => without_scheme[idx..].to_string(),
        None => String::new(),
    }
}

fn latest_mtime(dir: &Path) -> Option<SystemTime> {
    WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .max()
}

fn trend_file(site_root: &Path) -> std::path::PathBuf {
    site_root.join(".hugokit/build-trend.json")
}

fn load_build_trend(site_root: &Path) -> Vec<f64> {
    fs::read(trend_file(site_root))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_build_trend(site_root: &Path, trend: &[f64]) {
    if let Some(parent) = trend_file(site_root).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(trend_file(site_root), serde_json::to_vec(trend).unwrap_or_default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_rules_match_hugo_kit() {
        let f = |s| Finding { id: "x".into(), severity: s, title: String::new(), detail: String::new(), file: None, line: None, fix: None };
        assert_eq!(compute_score(&[], true), Some(100));
        assert_eq!(compute_score(&[f(Severity::Error)], true), Some(90));
        assert_eq!(compute_score(&[f(Severity::Warning)], true), Some(95));
        assert_eq!(compute_score(&[f(Severity::Note)], true), Some(98));
        let many = vec![f(Severity::Error); 12];
        assert_eq!(compute_score(&many, true), Some(0));
        assert_eq!(compute_score(&[], false), None);
    }

    #[test]
    fn extracts_subpath() {
        assert_eq!(subpath_of("https://you.github.io/"), "/");
        assert_eq!(subpath_of("https://you.github.io/my-blog/"), "/my-blog/");
        assert_eq!(subpath_of("https://example.com/"), "/");
    }
}

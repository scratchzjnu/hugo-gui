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

/// The actual main config filename for finding locations (never hardcode hugo.toml).
fn config_file_label(site_root: &Path) -> Option<String> {
    crate::check::fixes::config_file_path(site_root)
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
}

fn config_base_url_findings(site_root: &Path) -> Vec<Finding> {
    let mut findings = Vec::new();
    match config_base_url(site_root) {
        None => findings.push(Finding {
            id: "baseurl-missing".into(),
            severity: Severity::Error,
            title: "baseURL is missing".into(),
            detail: "Set the site's address in Site › Config, or through the publish target.".into(),
            file: config_file_label(site_root),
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
                    file: config_file_label(site_root),
                    line: None,
                    fix: Some("baseurl".into()),
                });
            } else if !url.ends_with('/') {
                findings.push(Finding {
                    id: "baseurl-slash".into(),
                    severity: Severity::Note,
                    title: "baseURL has no slash at the end".into(),
                    detail: format!("baseURL is {url}; Hugo expects a trailing slash."),
                    file: config_file_label(site_root),
                    line: None,
                    fix: None,
                });
            }
        }
    }
    findings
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

/// Parse `owner/repo` out of a GitHub remote URL (https, scp-style or ssh://).
fn parse_github_remote(url: &str) -> Option<(String, String)> {
    let u = url.trim().trim_end_matches('/');
    let rest = u
        .strip_prefix("git@github.com:")
        .or_else(|| u.strip_prefix("ssh://git@github.com/"))
        .or_else(|| u.strip_prefix("https://github.com/"))
        .or_else(|| u.strip_prefix("http://github.com/"))?;
    let rest = rest.trim_end_matches(".git");
    let (owner, repo) = rest.split_once('/')?;
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return None;
    }
    Some((owner.to_string(), repo.to_string()))
}

/// The URL GitHub Pages serves for `owner/repo`.
fn expected_pages_url(owner: &str, repo: &str) -> String {
    let owner_l = owner.to_lowercase();
    if repo.eq_ignore_ascii_case(&format!("{owner_l}.github.io")) {
        format!("https://{owner_l}.github.io/")
    } else {
        format!("https://{owner_l}.github.io/{repo}/")
    }
}

fn url_host(url: &str) -> String {
    url.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("").to_lowercase()
}

fn normalize_url(url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    format!("{trimmed}/")
}

/// Literal branch names listed under `on.push.branches` in a workflow file.
/// Returns None when the list is absent or uses an expression (cannot be checked offline).
pub fn workflow_push_branches(yaml: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = yaml.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        let rest = if let Some(r) = t.strip_prefix("branches:") {
            r.trim()
        } else if let Some(r) = t.strip_prefix("- ") {
            // block list directly under `branches:`
            if i > 0 && lines[..i].iter().rev().find(|l| !l.trim().is_empty()).map(|l| l.trim() == "branches:").unwrap_or(false) {
                r.trim()
            } else {
                continue;
            }
        } else {
            continue;
        };
        if let Some(inner) = rest.strip_prefix('[') {
            let inner = inner.trim_end_matches(']');
            if inner.contains("${{") {
                return None;
            }
            let names: Vec<String> = inner
                .split(',')
                .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
                .filter(|s| !s.is_empty())
                .collect();
            return if names.is_empty() { None } else { Some(names) };
        }
        if rest.starts_with('$') || rest.is_empty() {
            continue;
        }
        // Block list: collect following `- name` entries.
        let mut names = vec![rest.trim_matches(|c| c == '"' || c == '\'').to_string()];
        for l in lines.iter().skip(i + 1) {
            let lt = l.trim();
            if let Some(item) = lt.strip_prefix("- ") {
                let name = item.trim().trim_matches(|c| c == '"' || c == '\'');
                if name.contains("${{") {
                    return None;
                }
                names.push(name.to_string());
            } else if !lt.is_empty() {
                break;
            }
        }
        return Some(names);
    }
    None
}

/// Config-level lint that must run even when the Hugo build fails: unparsable TOML,
/// YAML values that need quoting, and leftover LibSass transpiler references.
fn config_lint_findings(site_root: &Path) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(path) = crate::check::fixes::config_file_path(site_root) {
        let rel = path.strip_prefix(site_root).unwrap_or(&path).to_string_lossy().to_string();
        if let Ok(raw) = fs::read_to_string(&path) {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
            if ext == "toml" && raw.parse::<toml_edit::DocumentMut>().is_err() && crate::check::fixes::repair_toml_syntax(&raw).is_some() {
                out.push(Finding {
                    id: "config-syntax".into(),
                    severity: Severity::Error,
                    title: "Config syntax: unclosed bracket or repeated table".into(),
                    detail: format!("{rel} does not parse as TOML. A duplicate table header or an unclosed [table] / array can be repaired automatically."),
                    file: Some(rel.clone()),
                    line: None,
                    fix: Some("config-syntax".into()),
                });
            }
            if (ext == "yaml" || ext == "yml") && crate::check::fixes::needs_yaml_quotes(&raw) {
                out.push(Finding {
                    id: "yaml-quotes".into(),
                    severity: Severity::Warning,
                    title: "YAML value needs quotes".into(),
                    detail: format!("{rel} has a value containing ': ' or a reserved leading character; YAML will mis-read it unless quoted."),
                    file: Some(rel.clone()),
                    line: None,
                    fix: Some("yaml-quotes".into()),
                });
            }
            if raw.to_lowercase().contains("libsass") {
                out.push(Finding {
                    id: "libsass".into(),
                    severity: Severity::Warning,
                    title: "LibSass transpiler was removed from Hugo".into(),
                    detail: format!("{rel} references libsass; switch the transpiler to dartsass."),
                    file: Some(rel.clone()),
                    line: None,
                    fix: Some("libsass".into()),
                });
            }
        }
    }
    // YAML front matter needing quotes + LibSass in templates.
    let mut yaml_pages = 0usize;
    let mut first_page: Option<String> = None;
    let content = site_root.join("content");
    if content.exists() {
        for e in WalkDir::new(&content).into_iter().filter_map(|e| e.ok()) {
            if !e.file_type().is_file() {
                continue;
            }
            let ext = e.path().extension().and_then(|x| x.to_str()).unwrap_or("");
            if !["md", "markdown", "html"].contains(&ext) {
                continue;
            }
            let Ok(text) = fs::read_to_string(e.path()) else { continue };
            if let Some(fm) = crate::content::frontmatter::split_front_matter(&text) {
                if fm.format == crate::content::frontmatter::FmFormat::Yaml && crate::check::fixes::needs_yaml_quotes(&fm.inner) {
                    yaml_pages += 1;
                    if first_page.is_none() {
                        first_page = e.path().strip_prefix(site_root).ok().map(|p| p.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    if yaml_pages > 0 {
        out.push(Finding {
            id: "yaml-quotes".into(),
            severity: Severity::Warning,
            title: "YAML front matter value needs quotes".into(),
            detail: format!("{yaml_pages} page(s) have a ':' inside an unquoted YAML value"),
            file: first_page,
            line: None,
            fix: Some("yaml-quotes".into()),
        });
    }
    let layouts = site_root.join("layouts");
    let mut libsass_layout: Option<String> = None;
    if layouts.exists() {
        for e in WalkDir::new(&layouts).into_iter().filter_map(|e| e.ok()) {
            if !e.file_type().is_file() {
                continue;
            }
            if let Ok(text) = fs::read_to_string(e.path()) {
                if text.to_lowercase().contains("libsass") {
                    libsass_layout = e.path().strip_prefix(site_root).ok().map(|p| p.to_string_lossy().to_string());
                    break;
                }
            }
        }
    }
    if let Some(file) = libsass_layout {
        if !out.iter().any(|f| f.id == "libsass") {
            out.push(Finding {
                id: "libsass".into(),
                severity: Severity::Warning,
                title: "LibSass transpiler was removed from Hugo".into(),
                detail: "A template asks for the libsass transpiler; switch it to dartsass.".into(),
                file: Some(file),
                line: None,
                fix: Some("libsass".into()),
            });
        }
    }
    out
}

/// Read-only publishing checks derived from local git state and the workflow file.
fn github_publish_findings(site_root: &Path, base_url: Option<&str>) -> Vec<Finding> {
    let mut out = Vec::new();
    let remote = git_output(site_root, &["remote", "get-url", "origin"]);
    let remote_gh = remote.as_deref().and_then(parse_github_remote);

    if let (Some(base), Some((owner, repo))) = (base_url, &remote_gh) {
        let expected = expected_pages_url(owner, repo);
        let host = url_host(base);
        if host.ends_with(".github.io") && normalize_url(base) != expected {
            out.push(Finding {
                id: "github-pages-url-mismatch".into(),
                severity: Severity::Warning,
                title: "baseURL does not match the GitHub Pages address of this repository".into(),
                detail: format!("baseURL is {base}, but {owner}/{repo} is served at {expected}"),
                file: config_file_label(site_root),
                line: None,
                fix: None,
            });
        }
    }
    if let (Some(base), Some(url)) = (base_url, &remote) {
        if url_host(base).ends_with(".github.io") && remote_gh.is_none() {
            out.push(Finding {
                id: "github-remote-mismatch".into(),
                severity: Severity::Warning,
                title: "Git would push to a different host than GitHub".into(),
                detail: format!("baseURL is on GitHub Pages, but origin is {url}"),
                file: Some(".git/config".into()),
                line: None,
                fix: None,
            });
        }
    }
    if let Ok(wf) = fs::read_to_string(site_root.join(crate::publish::github::WORKFLOW_PATH)) {
        let has_gh_pages = git_output(site_root, &["branch", "--list", "gh-pages"]).map(|s| !s.is_empty()).unwrap_or(false)
            || git_output(site_root, &["branch", "-r", "--list", "*/gh-pages"]).map(|s| !s.is_empty()).unwrap_or(false);
        if has_gh_pages {
            out.push(Finding {
                id: "github-workflow-conflict".into(),
                severity: Severity::Warning,
                title: "Workflow and gh-pages branch compete to publish".into(),
                detail: "A GitHub Actions workflow deploys the site while a gh-pages branch also exists. Either remove the managed workflow to publish from the gh-pages branch (workflow-conflict), or keep Actions and archive the local gh-pages branch (workflow-conflict-actions).".into(),
                file: Some(crate::publish::github::WORKFLOW_PATH.into()),
                line: None,
                fix: Some("workflow-conflict".into()),
            });
        }
        if let Some(branch) = git_output(site_root, &["rev-parse", "--abbrev-ref", "HEAD"]) {
            if branch != "HEAD" {
                if let Some(branches) = workflow_push_branches(&wf) {
                    if !branches.iter().any(|b| b == &branch) {
                        out.push(Finding {
                            id: "github-branch-mismatch".into(),
                            severity: Severity::Warning,
                            title: "Current branch is not deployed by the workflow".into(),
                            detail: format!("The workflow runs on {} but the current branch is {branch}", branches.join(", ")),
                            file: Some(crate::publish::github::WORKFLOW_PATH.into()),
                            line: None,
                            fix: None,
                        });
                    }
                }
            }
        }
    }
    out
}

/// Run a full isolated build and produce the Check report (Health + Preflight findings).
pub fn run_check(site_root: &Path, opts: &BuildOptions) -> Result<CheckReport> {
    let outcome: BuildOutcome = build_isolated(site_root, opts)?;
    let mut findings: Vec<Finding> = Vec::new();
    // Config lint runs before the build verdict so that a config that fails to parse
    // still reports its repairable cause.
    findings.extend(config_lint_findings(site_root));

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

    findings.extend(config_base_url_findings(site_root));
    findings.extend(github_publish_findings(site_root, config_base_url(site_root).as_deref()));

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
    site_root.join(".hugokit/build/trend.json")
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
    fn parses_github_remotes_and_pages_urls() {
        assert_eq!(parse_github_remote("git@github.com:alice/blog.git"), Some(("alice".into(), "blog".into())));
        assert_eq!(parse_github_remote("https://github.com/alice/blog"), Some(("alice".into(), "blog".into())));
        assert_eq!(parse_github_remote("ssh://git@github.com/alice/alice.github.io.git"), Some(("alice".into(), "alice.github.io".into())));
        assert_eq!(parse_github_remote("https://gitlab.com/alice/blog.git"), None);
        assert_eq!(expected_pages_url("alice", "blog"), "https://alice.github.io/blog/");
        assert_eq!(expected_pages_url("alice", "alice.github.io"), "https://alice.github.io/");
    }

    #[test]
    fn workflow_branches_are_read_literally_and_expressions_are_skipped() {
        let literal = "on:\n  push:\n    branches: [main, \"release\"]\n  workflow_dispatch:\n";
        assert_eq!(workflow_push_branches(literal), Some(vec!["main".to_string(), "release".to_string()]));
        let block = "on:\n  push:\n    branches:\n      - main\n      - dev\n";
        assert_eq!(workflow_push_branches(block), Some(vec!["main".to_string(), "dev".to_string()]));
        let expr = "on:\n  push:\n    branches: [\"${{ github.event.repository.default_branch }}\"]\n";
        assert_eq!(workflow_push_branches(expr), None);
        assert_eq!(workflow_push_branches("name: x\n"), None);
    }

    #[test]
    fn github_findings_cover_url_conflict_and_branch_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let out = Command::new("git").current_dir(root).args(args).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        };
        git(&["init", "-q", "-b", "main"]);
        fs::write(root.join("a.txt"), "x").unwrap();
        git(&["-c", "user.email=t@e.com", "-c", "user.name=T", "add", "."]);
        git(&["-c", "user.email=t@e.com", "-c", "user.name=T", "commit", "-q", "-m", "init"]);
        git(&["remote", "add", "origin", "git@github.com:alice/blog.git"]);
        // gh-pages branch exists + managed workflow present → conflict finding with fix.
        git(&["branch", "gh-pages"]);
        fs::create_dir_all(root.join(".github/workflows")).unwrap();
        fs::write(root.join(crate::publish::github::WORKFLOW_PATH), "name: Deploy\non:\n  push:\n    branches: [other]\n").unwrap();

        let f = github_publish_findings(root, Some("https://alice.github.io/blog/"));
        assert!(!f.iter().any(|x| x.id == "github-pages-url-mismatch"), "matching URL must not warn: {f:?}");
        assert!(f.iter().any(|x| x.id == "github-workflow-conflict" && x.fix.as_deref() == Some("workflow-conflict")));
        assert!(f.iter().any(|x| x.id == "github-branch-mismatch"), "workflow deploys `other`, current branch is main");

        // Wrong Pages URL and non-GitHub origin.
        let f = github_publish_findings(root, Some("https://alice.github.io/other/"));
        assert!(f.iter().any(|x| x.id == "github-pages-url-mismatch"));
        git(&["remote", "set-url", "origin", "https://gitlab.com/alice/blog.git"]);
        let f = github_publish_findings(root, Some("https://alice.github.io/blog/"));
        assert!(f.iter().any(|x| x.id == "github-remote-mismatch"));
    }

    #[test]
    fn config_lint_repairs_only_what_it_can_verify() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("hugo.toml"), "title = \"A\"\n[params\n").unwrap();
        let f = config_lint_findings(root);
        assert!(f.iter().any(|x| x.id == "config-syntax" && x.fix.as_deref() == Some("config-syntax")));
        // Valid config → no finding.
        fs::write(root.join("hugo.toml"), "title = \"A\"\n").unwrap();
        assert!(config_lint_findings(root).is_empty());
        // LibSass in a template is reported and fixable.
        fs::create_dir_all(root.join("layouts")).unwrap();
        fs::write(root.join("layouts/index.html"), "{{ toCSS (dict \"transpiler\" \"libsass\") }}").unwrap();
        let f = config_lint_findings(root);
        assert!(f.iter().any(|x| x.id == "libsass" && x.fix.as_deref() == Some("libsass")));
    }

    #[test]
    fn findings_name_the_actual_config_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("hugo.yaml"), "title: A\nbaseURL: https://example.com\n").unwrap();
        let f = config_base_url_findings(root);
        let slash = f.iter().find(|x| x.id == "baseurl-slash").expect("baseurl-slash finding");
        assert_eq!(slash.file.as_deref(), Some("hugo.yaml"));
    }

    #[test]
    fn extracts_subpath() {
        assert_eq!(subpath_of("https://you.github.io/"), "/");
        assert_eq!(subpath_of("https://you.github.io/my-blog/"), "/my-blog/");
        assert_eq!(subpath_of("https://example.com/"), "/");
    }
}

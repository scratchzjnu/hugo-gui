use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex::Regex;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::config::edit::{diff_lines, load_config};
use crate::content::frontmatter::{set_fields, split_front_matter, FmValue};
use crate::domain::paths::safe_join;
use crate::domain::snapshot::SnapshotStore;
use crate::domain::{AppError, Result};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FixContext {
    pub base_url: Option<String>,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixFile {
    pub path: String,
    pub diff: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixPreview {
    pub fix_id: String,
    pub files: Vec<FixFile>,
}

fn preview(fix_id: &str, changes: &[(PathBuf, String, String)]) -> FixPreview {
    FixPreview {
        fix_id: fix_id.to_string(),
        files: changes
            .iter()
            .map(|(p, before, after)| FixFile { path: p.to_string_lossy().to_string(), diff: diff_lines(before, after) })
            .collect(),
    }
}

fn layout_files(site_root: &Path) -> Vec<(String, String)> {
    let dir = site_root.join("layouts");
    if !dir.exists() { return Vec::new(); }
    WalkDir::new(&dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| {
            let rel = e.path().strip_prefix(site_root).ok()?.to_string_lossy().to_string();
            let text = fs::read_to_string(e.path()).ok()?;
            Some((rel, text))
        })
        .collect()
}

fn set_base_url_toml(raw: &str, url: &str) -> String {
    let re = Regex::new(r#"(?m)^(\s*baseURL\s*=\s*)"[^"]*""#).unwrap();
    if re.is_match(raw) {
        re.replace(raw, format!("${{1}}\"{url}\"")).to_string()
    } else {
        format!("baseURL = \"{url}\"\n{raw}")
    }
}

fn set_base_url_yaml(raw: &str, url: &str) -> String {
    let re = Regex::new(r#"(?m)^(baseURL\s*:\s*).*$"#).unwrap();
    if re.is_match(raw) {
        re.replace(raw, format!("${{1}}{url}")).to_string()
    } else {
        format!("baseURL: {url}\n{raw}")
    }
}

fn plan_fix(site_root: &Path, fix_id: &str, ctx: &FixContext) -> Result<Vec<(PathBuf, String, String)>> {
    let mut changes: Vec<(PathBuf, String, String)> = Vec::new();
    match fix_id {
        "baseurl" => {
            let url = ctx
                .base_url
                .as_ref()
                .ok_or_else(|| AppError::Invalid("No target address is known; set it in Site › Config".into()))?;
            let doc = load_config(site_root)?;
            if doc.is_config_dir {
                return Err(AppError::Invalid("edit the files in config/ by hand".into()));
            }
            let after = match doc.format {
                crate::config::edit::ConfigFormat::Toml => set_base_url_toml(&doc.raw, url),
                _ => set_base_url_yaml(&doc.raw, url),
            };
            changes.push((PathBuf::from(&doc.relative_path), doc.raw.clone(), after));
        }
        "site-isserver" => {
            for (rel, text) in layout_files(site_root) {
                if text.contains(".Site.IsServer") {
                    changes.push((PathBuf::from(&rel), text.clone(), text.replace(".Site.IsServer", "hugo.IsServer")));
                }
            }
        }
        "root-paths" => {
            let re = Regex::new(r#""/([A-Za-z0-9_\-./]+\.(?:js|css|png|jpe?g|svg|woff2?|ico|webp))[^"]*""#).unwrap();
            for (rel, text) in layout_files(site_root) {
                let after = re.replace_all(&text, |caps: &regex::Captures| {
                    format!("{{{{ \"{}\" | relURL }}}}", &caps[1])
                }).to_string();
                if after != text {
                    changes.push((PathBuf::from(&rel), text, after));
                }
            }
        }
        "raw-html" => {
            let doc = load_config(site_root)?;
            if doc.is_config_dir { return Err(AppError::Invalid("edit config/ by hand".into())); }
            let m = doc.raw.lines().any(|l| l.trim_start().starts_with("ignoreLogs"));
            if m { return Ok(changes); }
            let after = format!("ignoreLogs = [\"warning-goldmark-raw-html\"]\n{}", doc.raw);
            changes.push((PathBuf::from(&doc.relative_path), doc.raw.clone(), after));
        }
        "missing-layouts" => {
            let needed = [
                ("layouts/index.html", "<!doctype html>\n<html>\n<head><meta charset=\"utf-8\"><title>{{ .Site.Title }}</title></head>\n<body>{{ .Content }}</body>\n</html>\n"),
                ("layouts/_default/single.html", "<!doctype html>\n<html>\n<head><meta charset=\"utf-8\"><title>{{ .Title }}</title></head>\n<body><h1>{{ .Title }}</h1>{{ .Content }}</body>\n</html>\n"),
                ("layouts/_default/list.html", "<!doctype html>\n<html>\n<head><meta charset=\"utf-8\"><title>{{ .Title }}</title></head>\n<body><h1>{{ .Title }}</h1>{{ range .Pages }}<article><a href=\"{{ .RelPermalink }}\">{{ .Title }}</a></article>{{ end }}</body>\n</html>\n"),
            ];
            for (rel, content) in needed {
                let p = site_root.join(rel);
                if !p.exists() {
                    changes.push((PathBuf::from(rel), String::new(), content.to_string()));
                }
            }
        }
        "config-wrong-table" => {
            let doc = load_config(site_root)?;
            if doc.is_config_dir { return Err(AppError::Invalid("edit config/ by hand".into())); }
            let parsed = &doc.parsed;
            if let Some(params) = parsed.get("params").and_then(|p| p.as_object()) {
                let mut after = doc.raw.clone();
                let mut moved = Vec::new();
                for key in ["baseURL", "title", "theme", "languageCode", "locale"] {
                    if params.contains_key(key) {
                        after = after.replace(&format!("{key} = "), &format!("hugo_kit_placeholder_{key} = "));
                        moved.push(key);
                    }
                }
                if !moved.is_empty() {
                    let mut prefix = String::new();
                    for key in &moved {
                        let val = params.get(*key).and_then(|v| v.as_str()).unwrap_or("");
                        prefix.push_str(&format!("{key} = \"{val}\"\n"));
                        after = after.replace(&format!("hugo_kit_placeholder_{key} = "), &format!("params_{key} = "));
                    }
                    after = format!("{prefix}{after}");
                }
                if after != doc.raw {
                    changes.push((PathBuf::from(&doc.relative_path), doc.raw.clone(), after));
                }
            }
        }
        id if id.starts_with("taxonomy:") => {
            let variants: Vec<&str> = id.trim_start_matches("taxonomy:").split('|').collect();
            let canonical = variants.first().cloned().unwrap_or_default();
            for page in crate::content::pages::scan_pages(site_root)? {
                let full = site_root.join(&page.path);
                let text = fs::read_to_string(&full)?;
                let mut changed = false;
                for key in ["tags", "categories"] {
                    let list = if key == "tags" { &page.tags } else { &page.categories };
                    if let Some(v) = list.iter().find(|v| variants.iter().any(|x| x.eq_ignore_ascii_case(v))) {
                        let _ = v;
                        changed = true;
                    }
                }
                if changed {
                    let mut u = BTreeMap::new();
                    if page.tags.iter().any(|t| variants.iter().any(|v| v.eq_ignore_ascii_case(t))) {
                        let fixed: Vec<String> = page.tags.iter().map(|t| if variants.iter().any(|v| v.eq_ignore_ascii_case(t)) { canonical.to_string() } else { t.clone() }).collect();
                        u.insert("tags".into(), FmValue::List(fixed));
                    }
                    if page.categories.iter().any(|t| variants.iter().any(|v| v.eq_ignore_ascii_case(t))) {
                        let fixed: Vec<String> = page.categories.iter().map(|t| if variants.iter().any(|v| v.eq_ignore_ascii_case(t)) { canonical.to_string() } else { t.clone() }).collect();
                        u.insert("categories".into(), FmValue::List(fixed));
                    }
                    let after = set_fields(&text, &u)?;
                    changes.push((PathBuf::from(&page.path), text, after));
                }
            }
        }
        "date-format" => {
            let rel = ctx.file.clone().ok_or_else(|| AppError::Invalid("no file given".into()))?;
            let full = safe_join(site_root, Path::new(&rel))?;
            let text = fs::read_to_string(&full)?;
            let fm = split_front_matter(&text).ok_or_else(|| AppError::Invalid("no front matter".into()))?;
            let re = Regex::new(r"(\d{1,2})/(\d{1,2})/(\d{4})").unwrap();
            let convert = |line: &str| -> String {
                re.replace_all(line, |c: &regex::Captures| {
                    let d: u32 = c[1].parse().unwrap_or(0);
                    let m: u32 = c[2].parse().unwrap_or(0);
                    // Ambiguous (both ≤ 12) → leave to user.
                    if d <= 12 && m <= 12 { return c[0].to_string(); }
                    format!("{}-{:02}-{:02}", &c[3], m, d)
                }).to_string()
            };
            let after_inner = fm.inner.lines().map(convert).collect::<Vec<_>>().join("\n");
            let after = if after_inner == fm.inner.trim_end_matches('\n') {
                text.clone()
            } else {
                format!("{}{}{}{}", &text[..fm.start], after_inner, if fm.inner.ends_with('\n') { "\n" } else { "" }, &text[fm.end..])
            };
            if after != text {
                changes.push((PathBuf::from(&rel), text, after));
            }
        }
        "remove-missing-asset" => {
            let detail = ctx.detail.as_deref().ok_or_else(|| AppError::Invalid("missing asset path unknown".into()))?;
            let asset = detail.split(" — ").next().unwrap_or(detail).trim().to_string();
            let pat = format!(
                r#"(?is)<(?:link|script|img)\b[^>]*(?:href|src)\s*=\s*"[^"]*{}[^"]*"[^>]*>(?:\s*</script>)?"#,
                regex::escape(&asset)
            );
            let re = Regex::new(&pat).map_err(|e| AppError::Invalid(e.to_string()))?;
            for (rel, text) in layout_files(site_root) {
                if !text.contains(&asset) { continue; }
                let after = re.replace_all(&text, "").to_string();
                if after != text {
                    changes.push((PathBuf::from(rel), text, after));
                }
            }
            if changes.is_empty() {
                return Err(AppError::Invalid(format!("no template tag references {asset}")));
            }
        }
        "submodule" => {
            let out = Command::new("git")
                .current_dir(site_root)
                .args(["submodule", "update", "--init", "--recursive"])
                .output()?;
            if !out.status.success() {
                return Err(AppError::Command { cmd: "git submodule update".into(), message: String::from_utf8_lossy(&out.stderr).to_string() });
            }
        }
        other => return Err(AppError::Invalid(format!("unknown fix: {other}"))),
    }
    Ok(changes)
}

pub fn preview_fix(site_root: &Path, fix_id: &str, ctx: &FixContext) -> Result<FixPreview> {
    let changes = plan_fix(site_root, fix_id, ctx)?;
    Ok(preview(fix_id, &changes))
}

/// Apply a fix: preview first via `plan_fix`, then write all files as one snapshotted operation.
pub fn apply_fix(site_root: &Path, fix_id: &str, ctx: &FixContext) -> Result<FixPreview> {
    let changes = plan_fix(site_root, fix_id, ctx)?;
    if changes.is_empty() {
        return Ok(preview(fix_id, &changes));
    }
    let store = SnapshotStore::default();
    let writes: Vec<(PathBuf, Vec<u8>)> = changes.iter().map(|(p, _, after)| (p.clone(), after.clone().into_bytes())).collect();
    // For new files, write_batch handles before=None; diff shown here.
    store.write_batch(site_root, &writes, &format!("Fix: {fix_id}"))?;
    Ok(preview(fix_id, &changes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseurl_fix_rewrites_only_the_line() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("hugo.toml"), "# keep\ntitle = \"A\"\nbaseURL = \"http://localhost:1313/\"\n").unwrap();
        let ctx = FixContext { base_url: Some("https://example.com/".into()), ..Default::default() };
        let p = preview_fix(dir.path(), "baseurl", &ctx).unwrap();
        assert_eq!(p.files.len(), 1);
        apply_fix(dir.path(), "baseurl", &ctx).unwrap();
        let out = fs::read_to_string(dir.path().join("hugo.toml")).unwrap();
        assert!(out.contains("baseURL = \"https://example.com/\""));
        assert!(out.contains("# keep"));
    }

    #[test]
    fn site_isserver_fix_replaces_in_layouts() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("layouts")).unwrap();
        fs::write(dir.path().join("layouts/index.html"), "{{ if .Site.IsServer }}x{{ end }}").unwrap();
        let p = preview_fix(dir.path(), "site-isserver", &FixContext::default()).unwrap();
        assert!(p.files[0].diff.contains("hugo.IsServer"));
        apply_fix(dir.path(), "site-isserver", &FixContext::default()).unwrap();
        assert!(fs::read_to_string(dir.path().join("layouts/index.html")).unwrap().contains("hugo.IsServer"));
    }

    #[test]
    fn root_paths_fix_wraps_relurl() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("layouts")).unwrap();
        fs::write(dir.path().join("layouts/index.html"), "<script src=\"/js/app.js\"></script>").unwrap();
        apply_fix(dir.path(), "root-paths", &FixContext::default()).unwrap();
        let out = fs::read_to_string(dir.path().join("layouts/index.html")).unwrap();
        assert!(out.contains("{{ \"js/app.js\" | relURL }}"));
    }

    #[test]
    fn ambiguous_dates_are_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.md"), "---\ndate: 01/02/2026\n---\n").unwrap();
        let ctx = FixContext { file: Some("a.md".into()), ..Default::default() };
        let p = preview_fix(dir.path(), "date-format", &ctx).unwrap();
        assert!(p.files.is_empty());
        fs::write(dir.path().join("a.md"), "---\ndate: 31/12/2026\n---\n").unwrap();
        apply_fix(dir.path(), "date-format", &ctx).unwrap();
        assert!(fs::read_to_string(dir.path().join("a.md")).unwrap().contains("2026-12-31"));
    }

    #[test]
    fn remove_missing_asset_strips_the_dangling_tag() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("layouts/_default")).unwrap();
        fs::write(
            root.join("layouts/_default/baseof.html"),
            "<head><link rel=\"stylesheet\" href=\"/css/gone.css\"><link rel=\"stylesheet\" href=\"/css/ok.css\"></head><body><script src=\"/js/gone.js\"></script></body>",
        ).unwrap();
        let ctx = FixContext { detail: Some("/css/gone.css — used on 3 page(s)".into()), ..Default::default() };
        let changes = plan_fix(root, "remove-missing-asset", &ctx).unwrap();
        assert_eq!(changes.len(), 1);
        let after = &changes[0].2;
        assert!(!after.contains("gone.css"));
        assert!(after.contains("/css/ok.css"), "other tags must be untouched: {after}");
        let ctx_js = FixContext { detail: Some("/js/gone.js — used on 1 page(s)".into()), ..Default::default() };
        let changes_js = plan_fix(root, "remove-missing-asset", &ctx_js).unwrap();
        assert!(!changes_js[0].2.contains("<script src"));
        assert!(plan_fix(root, "remove-missing-asset", &FixContext::default()).is_err());
    }
}

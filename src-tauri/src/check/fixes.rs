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
    /// Human-readable explanation for fixes that act outside the snapshot store (e.g. branch rename).
    #[serde(default)]
    pub note: Option<String>,
}

fn preview(fix_id: &str, changes: &[(PathBuf, String, String)]) -> FixPreview {
    FixPreview {
        fix_id: fix_id.to_string(),
        files: changes
            .iter()
            .map(|(p, before, after)| FixFile { path: p.to_string_lossy().to_string(), diff: diff_lines(before, after) })
            .collect(),
        note: None,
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

/// The site's main config file (first match in Hugo's precedence order).
pub fn config_file_path(site_root: &Path) -> Option<PathBuf> {
    for name in ["hugo.toml", "hugo.yaml", "hugo.yml", "config.toml", "config.yaml", "config.yml", "hugo.json", "config.json"] {
        let p = site_root.join(name);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn looks_like_key_value(trimmed: &str) -> bool {
    let re = Regex::new(r#"^[A-Za-z0-9_.\-"']+\s*="#).unwrap();
    re.is_match(trimmed)
}

fn opens_array(line: &str) -> bool {
    let re = Regex::new(r#"^\s*[A-Za-z0-9_.\-"']+\s*=\s*\["#).unwrap();
    if !re.is_match(line) {
        return false;
    }
    // `[` opens an array that is not closed on the same line.
    let after = line.split_once('[').map(|(_, r)| r).unwrap_or("");
    !after.contains(']')
}

/// Repair the two classic TOML config mistakes Hugo refuses to parse: a table header
/// repeated verbatim (`[params]` twice) and a table/array left unclosed (`[params`,
/// `tags = ["a", "b"`). The repaired text is only returned if it actually parses.
pub fn repair_toml_syntax(raw: &str) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let lines: Vec<&str> = raw.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        if t.starts_with('[') {
            let mut header = t.to_string();
            if header.starts_with("[[") {
                if !header.ends_with("]]") {
                    header.push_str("]]");
                }
            } else if !header.ends_with(']') {
                header.push(']');
            }
            let key: String = header.chars().filter(|c| !c.is_whitespace()).collect();
            if seen.insert(key) {
                out.push(header);
            }
            i += 1;
            continue;
        }
        if opens_array(line) {
            let mut block = vec![line.to_string()];
            let mut closed = false;
            let mut j = i + 1;
            while j < lines.len() {
                let l = lines[j];
                let lt = l.trim();
                if looks_like_key_value(lt) || lt.starts_with('[') {
                    break;
                }
                block.push(l.to_string());
                if lt.contains(']') {
                    closed = true;
                    j += 1;
                    break;
                }
                j += 1;
            }
            if !closed {
                if let Some(last) = block.last_mut() {
                    let trimmed = last.trim_end().trim_end_matches(',').to_string();
                    *last = format!("{trimmed}]");
                }
            }
            out.extend(block);
            i = j;
            continue;
        }
        out.push(line.to_string());
        i += 1;
    }
    let mut repaired = out.join("\n");
    if raw.ends_with('\n') {
        repaired.push('\n');
    }
    if repaired == raw {
        return None;
    }
    repaired.parse::<toml_edit::DocumentMut>().ok().map(|_| repaired)
}

/// Quote a top-level YAML scalar that would otherwise be mis-parsed (contains `: `,
/// starts with a reserved indicator, or trails a ` #` comment after an unsafe value).
fn quote_yaml_line(line: &str) -> Option<String> {
    if line.starts_with(char::is_whitespace) {
        return None;
    }
    let re = Regex::new(r#"^([A-Za-z0-9_][A-Za-z0-9_-]*:[ \t]+)(.*)$"#).unwrap();
    let caps = re.captures(line)?;
    let prefix = &caps[1];
    let rest = &caps[2];
    if rest.starts_with('"') || rest.starts_with('\'') || rest.starts_with('[') || rest.starts_with('{') || rest.starts_with('|') || rest.starts_with('>') {
        return None;
    }
    let (value, comment) = match rest.find(" #") {
        Some(idx) => (&rest[..idx], Some(&rest[idx..])),
        None => (rest, None),
    };
    let v = value.trim_end();
    if v.is_empty() {
        return None;
    }
    let needs = v.contains(": ") || v.starts_with('%') || v.starts_with('@') || v.starts_with('`');
    if !needs {
        return None;
    }
    let quoted = format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
    Some(format!("{prefix}{quoted}{}", comment.unwrap_or("")))
}

/// Apply `quote_yaml_line` to every line of a YAML document; None if nothing changes.
fn quote_yaml_block(text: &str) -> Option<String> {
    let mut changed = false;
    let mapped: Vec<String> = text
        .lines()
        .map(|l| match quote_yaml_line(l) {
            Some(q) => {
                changed = true;
                q
            }
            None => l.to_string(),
        })
        .collect();
    if !changed {
        return None;
    }
    let mut out = mapped.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

fn replace_libsass(text: &str) -> String {
    let re = Regex::new(r"(?i)libsass").unwrap();
    re.replace_all(text, "dartsass").to_string()
}

/// True when a YAML block has at least one scalar the `yaml-quotes` fix would quote.
pub fn needs_yaml_quotes(text: &str) -> bool {
    quote_yaml_block(text).is_some()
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
        "config-syntax" => {
            let path = config_file_path(site_root).ok_or_else(|| AppError::Invalid("no config file found".into()))?;
            let raw = fs::read_to_string(&path)?;
            let rel = path.strip_prefix(site_root).unwrap_or(&path).to_string_lossy().to_string();
            let is_toml = path.extension().and_then(|e| e.to_str()) == Some("toml");
            if !is_toml {
                return Err(AppError::Invalid("only TOML configs can be repaired automatically".into()));
            }
            let repaired = repair_toml_syntax(&raw).ok_or_else(|| AppError::Invalid("could not repair the config automatically".into()))?;
            changes.push((PathBuf::from(rel), raw, repaired));
        }
        "yaml-quotes" => {
            if let Some(path) = config_file_path(site_root) {
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                if ext == "yaml" || ext == "yml" {
                    let raw = fs::read_to_string(&path)?;
                    if let Some(after) = quote_yaml_block(&raw) {
                        let rel = path.strip_prefix(site_root).unwrap_or(&path).to_string_lossy().to_string();
                        changes.push((PathBuf::from(rel), raw, after));
                    }
                }
            }
            // Walk content/ directly: pages whose front matter is currently invalid
            // YAML (the very thing this fix repairs) would not pass `scan_pages`.
            let content_dir = site_root.join("content");
            if content_dir.exists() {
                for entry in WalkDir::new(&content_dir).into_iter().filter_map(|e| e.ok()) {
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    let ext = entry.path().extension().and_then(|e| e.to_str()).unwrap_or("");
                    if !["md", "markdown", "html"].contains(&ext) {
                        continue;
                    }
                    let rel = entry.path().strip_prefix(site_root).unwrap_or(entry.path()).to_string_lossy().to_string();
                    let text = fs::read_to_string(entry.path())?;
                    let Some(fm) = split_front_matter(&text) else { continue };
                    if fm.format != crate::content::frontmatter::FmFormat::Yaml {
                        continue;
                    }
                    let Some(inner_after) = quote_yaml_block(&fm.inner) else { continue };
                    let after = format!(
                        "{}{}{}{}",
                        &text[..fm.start],
                        inner_after.trim_end_matches('\n'),
                        if fm.inner.ends_with('\n') { "\n" } else { "" },
                        &text[fm.end..]
                    );
                    if after != text {
                        changes.push((PathBuf::from(rel), text, after));
                    }
                }
            }
        }
        "libsass" => {
            if let Some((rel, raw)) = config_file_path(site_root).map(|p| (p.clone(), fs::read_to_string(&p))) {
                let raw = raw?;
                let after = replace_libsass(&raw);
                if after != raw {
                    let rel = rel.strip_prefix(site_root).unwrap_or(&rel).to_string_lossy().to_string();
                    changes.push((PathBuf::from(rel), raw, after));
                }
            }
            for (rel, text) in layout_files(site_root) {
                let after = replace_libsass(&text);
                if after != text {
                    changes.push((PathBuf::from(rel), text, after));
                }
            }
        }
        "workflow-conflict" => {
            // Switch deployment to the gh-pages branch: disable the managed workflow.
            let wf = site_root.join(crate::publish::github::WORKFLOW_PATH);
            if !wf.exists() {
                return Err(AppError::Invalid("no managed workflow to disable".into()));
            }
            let existing = fs::read_to_string(&wf)?;
            if !existing.contains(crate::publish::github::WORKFLOW_MARKER) {
                return Err(AppError::Conflict("The existing GitHub Actions workflow is not managed by HugoKit".into()));
            }
            // Empty `after` marks a deletion; apply_fix removes the file via a snapshot.
            changes.push((PathBuf::from(crate::publish::github::WORKFLOW_PATH), existing, String::new()));
        }
        other => return Err(AppError::Invalid(format!("unknown fix: {other}"))),
    }
    Ok(changes)
}

/// Second direction for the workflow / gh-pages conflict: keep GitHub Actions and
/// archive the local `gh-pages` branch instead of deleting the workflow.
pub const WORKFLOW_CONFLICT_ACTIONS: &str = "workflow-conflict-actions";

fn git_checked(site_root: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").current_dir(site_root).args(args).output()?;
    if !out.status.success() {
        return Err(AppError::Command {
            cmd: format!("git {}", args.join(" ")),
            message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn preview_workflow_conflict_actions(site_root: &Path) -> Result<FixPreview> {
    let wf = site_root.join(crate::publish::github::WORKFLOW_PATH);
    if !wf.exists() {
        return Err(AppError::Invalid("no managed workflow found".into()));
    }
    if !fs::read_to_string(&wf)?.contains(crate::publish::github::WORKFLOW_MARKER) {
        return Err(AppError::Conflict("The existing GitHub Actions workflow is not managed by HugoKit".into()));
    }
    let local = git_checked(site_root, &["branch", "--list", "gh-pages"])?;
    if local.is_empty() {
        return Err(AppError::Conflict(
            "The gh-pages branch only exists on the remote; delete it on GitHub before keeping GitHub Actions. No files were changed.".into(),
        ));
    }
    Ok(FixPreview {
        fix_id: WORKFLOW_CONFLICT_ACTIONS.into(),
        files: Vec::new(),
        note: Some("Keep the GitHub Actions workflow and rename the local gh-pages branch to gh-pages-archive (undo with: git branch -m gh-pages-archive gh-pages).".into()),
    })
}

fn apply_workflow_conflict_actions(site_root: &Path) -> Result<FixPreview> {
    let p = preview_workflow_conflict_actions(site_root)?;
    if !git_checked(site_root, &["branch", "--list", "gh-pages-archive"])?.is_empty() {
        return Err(AppError::Conflict("A local gh-pages-archive branch already exists; rename or delete it first.".into()));
    }
    git_checked(site_root, &["branch", "-m", "gh-pages", "gh-pages-archive"])?;
    Ok(p)
}

pub fn preview_fix(site_root: &Path, fix_id: &str, ctx: &FixContext) -> Result<FixPreview> {
    if fix_id == WORKFLOW_CONFLICT_ACTIONS {
        return preview_workflow_conflict_actions(site_root);
    }
    let changes = plan_fix(site_root, fix_id, ctx)?;
    Ok(preview(fix_id, &changes))
}

/// Apply a fix: preview first via `plan_fix`, then write all files as one snapshotted operation.
pub fn apply_fix(site_root: &Path, fix_id: &str, ctx: &FixContext) -> Result<FixPreview> {
    if fix_id == WORKFLOW_CONFLICT_ACTIONS {
        return apply_workflow_conflict_actions(site_root);
    }
    let changes = plan_fix(site_root, fix_id, ctx)?;
    if changes.is_empty() {
        return Ok(preview(fix_id, &changes));
    }
    let store = SnapshotStore::default();
    // An empty `after` for an existing file is a deletion (snapshotted, restorable).
    let deletes: Vec<(PathBuf, String)> = changes
        .iter()
        .filter(|(p, before, after)| after.is_empty() && !before.is_empty() && site_root.join(p).exists())
        .map(|(p, _, _)| (p.clone(), format!("Fix: {fix_id}")))
        .collect();
    let writes: Vec<(PathBuf, Vec<u8>)> = changes
        .iter()
        .filter(|(_, _, after)| !after.is_empty())
        .map(|(p, _, after)| (p.clone(), after.clone().into_bytes()))
        .collect();
    if !writes.is_empty() {
        store.write_batch(site_root, &writes, &format!("Fix: {fix_id}"))?;
    }
    for (rel, label) in deletes {
        store.delete_file(site_root, &rel, &label)?;
    }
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
    fn config_syntax_fix_closes_brackets_and_drops_duplicate_tables() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(
            root.join("hugo.toml"),
            "title = \"A\"\n[params\n[params]\na = 1\n[params]\nb = 2\n[menu]\nmain = [\n  { name = \"x\", url = \"/x/\" },\n",
        )
        .unwrap();
        let p = preview_fix(root, "config-syntax", &FixContext::default()).unwrap();
        assert_eq!(p.files.len(), 1);
        apply_fix(root, "config-syntax", &FixContext::default()).unwrap();
        let out = fs::read_to_string(root.join("hugo.toml")).unwrap();
        // Parses as TOML again and still carries every key.
        let doc: toml_edit::DocumentMut = out.parse().unwrap();
        assert_eq!(doc["params"]["a"].as_integer(), Some(1));
        assert_eq!(doc["params"]["b"].as_integer(), Some(2));
        assert!(doc["menu"]["main"].is_array(), "{out}");
        assert_eq!(out.matches("[params]").count(), 1, "duplicate [params] headers collapse to one: {out}");
    }

    #[test]
    fn yaml_quotes_fix_wraps_colon_values_but_keeps_comments() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("hugo.yaml"), "baseURL: \"https://e.com/\"\ntitle: Tips: tricks # note\ndescription: plain words\n").unwrap();
        fs::create_dir_all(root.join("content")).unwrap();
        fs::write(root.join("content/a.md"), "---\ntitle: A: B\ndraft: false\n---\nbody\n").unwrap();
        fs::write(root.join("content/b.md"), "+++\ntitle = \"A: B\"\n+++\nbody\n").unwrap();
        let p = preview_fix(root, "yaml-quotes", &FixContext::default()).unwrap();
        assert_eq!(p.files.len(), 2, "TOML front matter stays untouched: {:?}", p.files.iter().map(|f| &f.path).collect::<Vec<_>>());
        apply_fix(root, "yaml-quotes", &FixContext::default()).unwrap();
        let cfg = fs::read_to_string(root.join("hugo.yaml")).unwrap();
        assert!(cfg.contains("title: \"Tips: tricks\" # note"), "{cfg}");
        assert!(cfg.contains("description: plain words"));
        let a = fs::read_to_string(root.join("content/a.md")).unwrap();
        assert!(a.contains("title: \"A: B\""), "{a}");
        // A clean site has nothing to change.
        assert!(preview_fix(root, "yaml-quotes", &FixContext::default()).unwrap().files.is_empty());
    }

    #[test]
    fn libsass_fix_switches_transpiler_to_dartsass() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("layouts")).unwrap();
        fs::write(root.join("hugo.toml"), "title = \"A\"\n").unwrap();
        fs::write(
            root.join("layouts/index.html"),
            "{{ $css := resources.Get \"sass/main.scss\" | toCSS (dict \"transpiler\" \"libsass\") }}",
        )
        .unwrap();
        apply_fix(root, "libsass", &FixContext::default()).unwrap();
        let out = fs::read_to_string(root.join("layouts/index.html")).unwrap();
        assert!(out.contains("\"dartsass\""), "{out}");
        assert!(!out.to_lowercase().contains("libsass"));
    }

    #[test]
    fn workflow_conflict_fix_disables_managed_workflow_and_is_restorable() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".github/workflows")).unwrap();
        fs::write(root.join(crate::publish::github::WORKFLOW_PATH), format!("name: Deploy\n# {}\n", crate::publish::github::WORKFLOW_MARKER)).unwrap();
        let p = preview_fix(root, "workflow-conflict", &FixContext::default()).unwrap();
        assert!(p.files[0].diff.contains("-name: Deploy"));
        apply_fix(root, "workflow-conflict", &FixContext::default()).unwrap();
        assert!(!root.join(crate::publish::github::WORKFLOW_PATH).exists());
        // Restoring the snapshot brings the workflow back.
        let store = SnapshotStore::default();
        let op = store.list_operations(root).unwrap().into_iter().next().unwrap();
        store.restore(root, &op.id).unwrap();
        assert!(root.join(crate::publish::github::WORKFLOW_PATH).exists());
    }

    #[test]
    fn workflow_conflict_actions_keeps_workflow_and_archives_gh_pages() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let out = Command::new("git").current_dir(root).args(args).output().unwrap();
            assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        git(&["init", "-q"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["config", "user.name", "T"]);
        fs::create_dir_all(root.join(".github/workflows")).unwrap();
        let wf = format!("name: Deploy\n# {}\n", crate::publish::github::WORKFLOW_MARKER);
        fs::write(root.join(crate::publish::github::WORKFLOW_PATH), &wf).unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "init"]);
        git(&["branch", "gh-pages"]);

        let p = preview_fix(root, WORKFLOW_CONFLICT_ACTIONS, &FixContext::default()).unwrap();
        assert!(p.files.is_empty());
        assert!(p.note.as_deref().unwrap_or("").contains("gh-pages-archive"));
        apply_fix(root, WORKFLOW_CONFLICT_ACTIONS, &FixContext::default()).unwrap();
        assert_eq!(git(&["branch", "--list", "gh-pages"]), "");
        assert!(git(&["branch", "--list", "gh-pages-archive"]).contains("gh-pages-archive"));
        assert_eq!(fs::read_to_string(root.join(crate::publish::github::WORKFLOW_PATH)).unwrap(), wf);
        // A second run has nothing left to archive.
        assert!(apply_fix(root, WORKFLOW_CONFLICT_ACTIONS, &FixContext::default()).is_err());
    }

    #[test]
    fn workflow_conflict_actions_refuses_foreign_workflow() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".github/workflows")).unwrap();
        fs::write(root.join(crate::publish::github::WORKFLOW_PATH), "name: Theirs\n").unwrap();
        assert!(preview_fix(root, WORKFLOW_CONFLICT_ACTIONS, &FixContext::default()).is_err());
    }

    #[test]
    fn foreign_workflow_conflict_fix_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(".github/workflows")).unwrap();
        fs::write(root.join(crate::publish::github::WORKFLOW_PATH), "name: Theirs\n").unwrap();
        assert!(preview_fix(root, "workflow-conflict", &FixContext::default()).is_err());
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

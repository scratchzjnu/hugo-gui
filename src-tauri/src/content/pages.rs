use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

use crate::content::frontmatter::{front_matter_keys, get_field, set_fields, split_front_matter, FmValue};
use crate::domain::paths::safe_join;
use crate::domain::snapshot::SnapshotStore;
use crate::domain::{AppError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub path: String,
    /// Site-relative URL path the local Hugo server serves this page at, e.g. `/news/hello/`.
    pub url: String,
    pub section: String,
    pub title: String,
    pub date: Option<String>,
    pub draft: bool,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub categories: Vec<String>,
    pub publish_date: Option<String>,
    pub expiry_date: Option<String>,
    pub weight: Option<i32>,
    pub is_section_landing: bool,
    pub is_leaf_bundle: bool,
    pub bundle_resources: Vec<String>,
    pub word_count: usize,
    pub char_count: usize,
    pub reading_time_minutes: usize,
    pub modified: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub path: String,
    pub title: String,
    pub excerpt: Option<String>,
    pub line: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heading {
    pub level: usize,
    pub text: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backlink {
    pub from_path: String,
    pub line: usize,
    pub text: String,
}

fn parse_list(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "[]" { return Vec::new(); }
    let inner = trimmed.trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn body_of(doc: &str) -> &str {
    match split_front_matter(doc) {
        Some(fm) => &doc[fm.end.min(doc.len())..],
        None => doc,
    }
}

fn is_cjk_char(c: char) -> bool {
    matches!(c as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF
        | 0x3040..=0x30FF | 0xAC00..=0xD7AF)
}

/// CJK-aware word count: each CJK ideogram/kana/hangul counts as one word, Latin
/// runs split on whitespace/punctuation. Reading time: 300 CJK chars or 200 Latin
/// words per minute.
pub fn count_words(body: &str) -> (usize, usize, usize) {
    let chars = body.chars().count();
    let mut cjk = 0usize;
    let mut latin = 0usize;
    let mut in_latin = false;
    for c in body.chars() {
        if is_cjk_char(c) {
            if in_latin { latin += 1; in_latin = false; }
            cjk += 1;
        } else if c.is_alphanumeric() {
            in_latin = true;
        } else {
            if in_latin { latin += 1; in_latin = false; }
        }
    }
    if in_latin { latin += 1; }
    let words = cjk + latin;
    let minutes = ((cjk as f64 / 300.0) + (latin as f64 / 200.0)).ceil() as usize;
    (words, chars, minutes)
}

/// Site-relative URL path (`/news/hello/`) of a content file under Hugo's default pretty-URL rules:
///
/// - `content/<dir>/<name>.md` → `/<dir>/<name>/` (only the final extension is stripped, so
///   `26.10-report.md` stays `26.10-report`, not `26`);
/// - section landing `_index.md` and leaf bundles `<dir>/index.md` → the directory URL;
/// - front matter `slug` replaces the last segment, explicit `url` wins outright.
///
/// The path is lower-cased like Hugo does by default (`disablePathToLower` is off).
pub fn page_url_path(rel_path: &str, text: &str) -> String {
    let rel = rel_path.replace('\\', "/");
    let rel = rel.trim_start_matches("./").trim_start_matches('/');
    let rel = rel.strip_prefix("content/").unwrap_or(rel);
    if let Some(u) = get_field(text, "url") {
        let u = u.trim().trim_matches('/');
        if !u.is_empty() {
            let s = format!("/{u}");
            // An explicit `url` is taken as written when it ends in a file, else as a directory.
            return if s.ends_with(".html") || s.ends_with(".xml") || s.ends_with(".htm") { s } else { format!("{}/", s.trim_end_matches('/')) };
        }
    }
    let mut segments: Vec<String> = rel.split('/').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
    let file = segments.pop().unwrap_or_default();
    let stem = match file.rsplit_once('.') {
        Some((before, ext)) if !ext.is_empty() && !ext.contains('/') && CONTENT_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) => before.to_string(),
        _ => file.clone(),
    };
    match stem.as_str() {
        "_index" | "index" => {}
        _ => {
            let slug = get_field(text, "slug").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            segments.push(slug.unwrap_or(stem));
        }
    }
    let path = segments.join("/").to_lowercase();
    if path.is_empty() { "/".to_string() } else { format!("/{path}/") }
}

fn page_from_file(site_root: &Path, rel: &Path) -> Option<Page> {
    let full = safe_join(site_root, rel).ok()?;
    let text = fs::read_to_string(&full).ok()?;
    let name = rel.file_name()?.to_string_lossy().to_string();
    let stem = name.split('.').next().unwrap_or(&name).to_string();
    let is_section_landing = stem == "_index";
    let is_leaf_bundle = stem == "index" && rel.parent().and_then(|p| p.file_name()).is_some()
        && rel.parent() != Some(Path::new("content"));
    let section = rel
        .strip_prefix("content")
        .ok()?
        .parent()
        .map(|p| p.to_string_lossy().trim_start_matches('/').to_string())
        .unwrap_or_default();
    let title = get_field(&text, "title")
        .or_else(|| if is_leaf_bundle { rel.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()) } else { None })
        .unwrap_or_else(|| stem.replace('-', " "));
    let body = body_of(&text);
    let (word_count, char_count, reading_time_minutes) = count_words(body);
    let mut bundle_resources = Vec::new();
    if is_leaf_bundle {
        if let Some(dir) = full.parent() {
            if let Ok(entries) = fs::read_dir(dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_file() && p != full {
                        bundle_resources.push(p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                    }
                }
            }
        }
    }
    bundle_resources.sort();
    let modified = fs::metadata(&full)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let rel_string = rel.to_string_lossy().replace('\\', "/");
    Some(Page {
        url: page_url_path(&rel_string, &text),
        path: rel_string,
        section,
        title,
        date: get_field(&text, "date"),
        draft: get_field(&text, "draft").map(|d| d == "true").unwrap_or(false),
        description: get_field(&text, "description"),
        tags: get_field(&text, "tags").map(|s| parse_list(&s)).unwrap_or_default(),
        categories: get_field(&text, "categories").map(|s| parse_list(&s)).unwrap_or_default(),
        publish_date: get_field(&text, "publishDate"),
        expiry_date: get_field(&text, "expiryDate"),
        weight: get_field(&text, "weight").and_then(|w| w.parse().ok()),
        is_section_landing,
        is_leaf_bundle,
        bundle_resources,
        word_count,
        char_count,
        reading_time_minutes,
        modified,
    })
}

const CONTENT_EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd", "html", "htm", "adoc", "asciidoc", "org", "rst", "pandoc"];

pub fn scan_pages(site_root: &Path) -> Result<Vec<Page>> {
    let content = site_root.join("content");
    if !content.exists() {
        return Ok(Vec::new());
    }
    let mut pages = Vec::new();
    let root = safe_join(site_root, Path::new("content"))?;
    for entry in WalkDir::new(&root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() { continue; }
        let ext = entry.path().extension().and_then(|e| e.to_str()).unwrap_or("");
        if !CONTENT_EXTENSIONS.contains(&ext) { continue; }
        let rel = entry.path().strip_prefix(site_root).unwrap_or(entry.path());
        if let Some(page) = page_from_file(site_root, rel) {
            pages.push(page);
        }
    }
    pages.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.path.cmp(&b.path)));
    Ok(pages)
}

fn fold(s: &str) -> String {
    s.nfkd().filter(|c| !unicode_normalization::char::is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// Substring phrase search over title, section, path and full text; ignores case and diacritics.
pub fn search_pages(site_root: &Path, pages: &[Page], query: &str) -> Vec<SearchHit> {
    let q = fold(query.trim());
    if q.is_empty() { return Vec::new(); }
    let mut hits = Vec::new();
    for page in pages {
        let doc = fs::read_to_string(site_root.join(&page.path)).unwrap_or_default();
        let body = body_of(&doc);
        if fold(&page.title).contains(&q)
            || fold(&page.section).contains(&q)
            || fold(&page.path).contains(&q)
        {
            hits.push(SearchHit { path: page.path.clone(), title: page.title.clone(), excerpt: None, line: None });
            continue;
        }
        let folded_body = fold(body);
        if let Some(pos) = folded_body.find(&q) {
            // Mapping folded byte offset back to original lines is approximate; use line-by-line fold.
            let mut excerpt = None;
            let mut line_no = None;
            for (idx, line) in body.lines().enumerate() {
                if fold(line).contains(&q) {
                    line_no = Some(idx + 1);
                    excerpt = Some(line.chars().take(160).collect());
                    break;
                }
            }
            let _ = pos;
            hits.push(SearchHit {
                path: page.path.clone(),
                title: page.title.clone(),
                excerpt,
                line: line_no,
            });
        }
    }
    hits
}

pub fn outline(body: &str) -> Vec<Heading> {
    let lines: Vec<&str> = body.lines().collect();
    let mut headings = Vec::new();
    let mut in_fence = false;
    let mut idx = 0;
    while idx < lines.len() {
        let line = lines[idx];
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            idx += 1;
            continue;
        }
        if in_fence { idx += 1; continue; }
        let hashes = trimmed.bytes().take_while(|b| *b == b'#').count();
        if hashes > 0 && hashes <= 6 && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            headings.push(Heading {
                level: hashes,
                text: trimmed[hashes..].trim().to_string(),
                line: idx + 1,
            });
            idx += 1;
            continue;
        }
        // Setext headings: a plain text line underlined by `===` (level 1) or `---` (level 2).
        if let Some(next) = lines.get(idx + 1) {
            let text = line.trim();
            let underline = next.trim();
            let is_eq = underline.len() >= 2 && underline.bytes().all(|b| b == b'=');
            let is_dash = underline.len() >= 2 && underline.bytes().all(|b| b == b'-');
            let plain = !text.is_empty()
                && !line.starts_with("    ")
                && !line.starts_with('\t')
                && !text.starts_with('#')
                && !text.starts_with('>')
                && !text.starts_with('-')
                && !text.starts_with('*')
                && !text.starts_with('+')
                && !text.starts_with('|')
                && !text.starts_with("{{");
            if plain && (is_eq || is_dash) {
                headings.push(Heading { level: if is_eq { 1 } else { 2 }, text: text.to_string(), line: idx + 1 });
                idx += 2;
                continue;
            }
        }
        idx += 1;
    }
    headings
}

/// Shortcode names available to the site: `layouts/shortcodes/*` plus every theme's.
pub fn site_shortcodes(site_root: &Path) -> Vec<String> {
    site_shortcode_specs(site_root).into_iter().map(|s| s.name).collect()
}

/// One parameter a shortcode reads via `.Get`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShortcodeParam {
    /// Named parameter (`"src"`) or zero-based positional index (`"0"`).
    pub name: String,
    pub positional: bool,
}

/// A shortcode template plus the parameters it reads, for completion hints.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShortcodeSpec {
    pub name: String,
    pub params: Vec<ShortcodeParam>,
}

/// Extract `.Get "name"` and `.Get 0` calls from a shortcode template, in source order.
pub fn shortcode_params(source: &str) -> Vec<ShortcodeParam> {
    let re = regex::Regex::new(r#"\.Get\s+(?:"([^"]+)"|(\d+))"#).unwrap();
    let mut out: Vec<ShortcodeParam> = Vec::new();
    for cap in re.captures_iter(source) {
        let param = if let Some(named) = cap.get(1) {
            ShortcodeParam { name: named.as_str().trim().to_string(), positional: false }
        } else {
            ShortcodeParam { name: cap[2].to_string(), positional: true }
        };
        if param.name.is_empty() || out.contains(&param) {
            continue;
        }
        out.push(param);
    }
    out
}

/// Every shortcode visible to the site with its parameters. Project
/// `layouts/shortcodes` wins over themes (themes in name order); dotfiles skipped.
pub fn site_shortcode_specs(site_root: &Path) -> Vec<ShortcodeSpec> {
    let mut dirs = vec![site_root.join("layouts/shortcodes")];
    let mut theme_dirs: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(site_root.join("themes")) {
        for entry in rd.flatten() {
            if entry.path().is_dir() {
                theme_dirs.push(entry.path().join("layouts/shortcodes"));
            }
        }
    }
    theme_dirs.sort();
    dirs.extend(theme_dirs);
    let mut specs: BTreeMap<String, ShortcodeSpec> = BTreeMap::new();
    for dir in dirs {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
            if stem.starts_with('.') || specs.contains_key(stem) {
                continue;
            }
            let source = fs::read_to_string(&p).unwrap_or_default();
            specs.insert(
                stem.to_string(),
                ShortcodeSpec { name: stem.to_string(), params: shortcode_params(&source) },
            );
        }
    }
    specs.into_values().collect()
}

/// Backlinks from `ref`/`relref` shortcodes and relative Markdown links to content files.
pub fn find_backlinks(site_root: &Path, target_rel: &str) -> Result<Vec<Backlink>> {
    let target = target_rel.replace('\\', "/");
    let target_stem = Path::new(&target).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let re_shortcode = regex::Regex::new(r#"\{\{[<%]\s*(?:ref|relref)\s+[^}]*"([^"]+)""#).unwrap();
    let re_md = regex::Regex::new(r"\[[^\]]*\]\(([^)\s]+)\)").unwrap();
    let mut out = Vec::new();
    let pages = scan_pages(site_root)?;
    for (idx, page) in pages.iter().enumerate() {
        if idx >= 2000 { break; }
        let doc = fs::read_to_string(site_root.join(&page.path)).unwrap_or_default();
        for (line_idx, line) in doc.lines().enumerate() {
            let mut matched = false;
            for cap in re_shortcode.captures_iter(line) {
                let dest = &cap[1];
                if dest.contains(&target_stem) || dest == target { matched = true; }
            }
            for cap in re_md.captures_iter(line) {
                let dest = &cap[1];
                if dest.contains(".md") && (dest.contains(&target_stem) || dest.ends_with(&target)) {
                    matched = true;
                }
            }
            if matched {
                out.push(Backlink { from_path: page.path.clone(), line: line_idx + 1, text: line.trim().to_string() });
            }
        }
    }
    Ok(out)
}

pub fn create_page(site_root: &Path, title: &str, section: Option<&str>, archetype: Option<&str>) -> Result<String> {
    let hugo = crate::hugo::detect::detect_hugo().ok_or(AppError::HugoNotFound)?;
    let slug: String = fold(title).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>().trim_matches('-').to_string();
    let slug = if slug.is_empty() { "untitled".to_string() } else { slug };
    let rel = match section {
        Some(s) if !s.trim().is_empty() => format!("content/{}/{}.md", s.trim_matches('/'), slug),
        _ => format!("content/{slug}.md"),
    };
    let mut args = vec!["new".to_string(), "content".to_string(), rel.clone()];
    if let Some(a) = archetype {
        args.push("--kind".into());
        args.push(a.into());
    }
    let out = Command::new(&hugo.path).current_dir(site_root).args(&args).output()?;
    if !out.status.success() {
        return Err(AppError::Command {
            cmd: "hugo new content".into(),
            message: String::from_utf8_lossy(&out.stderr).to_string(),
        });
    }
    // Set title without touching other front matter (byte-faithful).
    let full = safe_join(site_root, Path::new(&rel))?;
    if full.exists() {
        let text = fs::read_to_string(&full)?;
        let mut u = BTreeMap::new();
        u.insert("title".to_string(), FmValue::String(title.to_string()));
        let updated = set_fields(&text, &u).unwrap_or(text);
        let store = SnapshotStore::default();
        store.write_file(site_root, Path::new(&rel), updated.as_bytes(), "New Page")?;
    }
    Ok(rel)
}

pub fn set_custom_order(site_root: &Path, section: &str, ordered: &[String]) -> Result<()> {
    let store = SnapshotStore::default();
    let mut writes = Vec::new();
    for (idx, rel) in ordered.iter().enumerate() {
        let weight = (idx + 1) * 10;
        let path = safe_join(site_root, Path::new(rel))?;
        let text = fs::read_to_string(&path)?;
        let mut u = BTreeMap::new();
        u.insert("weight".to_string(), FmValue::Number(weight as f64));
        let updated = set_fields(&text, &u)?;
        writes.push((PathBuf::from(rel), updated.into_bytes()));
    }
    let _ = section;
    store.write_batch(site_root, &writes, &format!("Custom order ({})", section))?;
    Ok(())
}

pub fn batch_edit(
    site_root: &Path,
    paths: &[String],
    draft: Option<bool>,
    add_tags: &[String],
    remove_tags: &[String],
) -> Result<()> {
    let store = SnapshotStore::default();
    let mut writes = Vec::new();
    for rel in paths {
        let full = safe_join(site_root, Path::new(rel))?;
        let text = fs::read_to_string(&full)?;
        let mut u = BTreeMap::new();
        if let Some(d) = draft {
            u.insert("draft".into(), FmValue::Bool(d));
        }
        if !add_tags.is_empty() || !remove_tags.is_empty() {
            let mut tags = get_field(&text, "tags").map(|s| parse_list(&s)).unwrap_or_default();
            tags.retain(|t| !remove_tags.iter().any(|r| r.eq_ignore_ascii_case(t)));
            for t in add_tags {
                if !tags.iter().any(|existing| existing.eq_ignore_ascii_case(t)) {
                    tags.push(t.clone());
                }
            }
            u.insert("tags".into(), FmValue::List(tags));
        }
        if !u.is_empty() {
            writes.push((PathBuf::from(rel), set_fields(&text, &u)?.into_bytes()));
        }
    }
    store.write_batch(site_root, &writes, "Batch edit")?;
    Ok(())
}

pub fn rename_taxonomy(site_root: &Path, kind: &str, from: &str, to: &str) -> Result<Vec<String>> {
    if kind != "tags" && kind != "categories" {
        return Err(AppError::Invalid("taxonomy must be tags or categories".into()));
    }
    let store = SnapshotStore::default();
    let mut writes = Vec::new();
    for page in scan_pages(site_root)? {
        let full = safe_join(site_root, Path::new(&page.path))?;
        let text = fs::read_to_string(&full)?;
        let mut values = if kind == "tags" { page.tags.clone() } else { page.categories.clone() };
        if !values.iter().any(|v| v.eq_ignore_ascii_case(from)) { continue; }
        for v in &mut values {
            if v.eq_ignore_ascii_case(from) { *v = to.to_string(); }
        }
        let mut u = BTreeMap::new();
        u.insert(kind.to_string(), FmValue::List(values));
        writes.push((PathBuf::from(&page.path), set_fields(&text, &u)?.into_bytes()));
    }
    let affected: Vec<String> = writes.iter().map(|(p, _)| p.to_string_lossy().to_string()).collect();
    store.write_batch(site_root, &writes, &format!("Rename {kind}: {from} → {to}"))?;
    Ok(affected)
}

pub fn taxonomy_variants(site_root: &Path) -> Result<Vec<(String, Vec<String>)>> {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for page in scan_pages(site_root)? {
        for tag in page.tags.into_iter().chain(page.categories) {
            groups.entry(fold(&tag)).or_default().push(tag);
        }
    }
    Ok(groups
        .into_values()
        .filter(|variants| {
            let mut uniq: Vec<String> = variants.to_vec();
            uniq.sort();
            uniq.dedup();
            uniq.len() > 1
        })
        .map(|mut v| { v.sort(); v.dedup(); (v[0].clone(), v) })
        .collect())
}

pub fn existing_taxonomy_values(site_root: &Path, kind: &str) -> Result<Vec<String>> {
    let mut values = std::collections::BTreeSet::new();
    for page in scan_pages(site_root)? {
        let list = if kind == "tags" { page.tags } else { page.categories };
        for v in list { values.insert(v); }
    }
    Ok(values.into_iter().collect())
}

pub fn front_matter_field_names(site_root: &Path, rel: &str) -> Vec<String> {
    let p = site_root.join(rel);
    fs::read_to_string(p).map(|s| front_matter_keys(&s)).unwrap_or_default()
}


// ---------- page operations (copy / translate / archetype / album) ----------

fn slug_from(name: &str) -> String {
    let slug: String = fold(name).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() { "untitled".to_string() } else { slug }
}

fn files_in_dir(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in WalkDir::new(dir).sort_by_file_name() {
        let entry = entry.map_err(|e| AppError::Invalid(e.to_string()))?;
        if entry.file_type().is_file() {
            out.push(entry.path().to_path_buf());
        }
    }
    Ok(out)
}

/// Duplicate a page (or a whole leaf bundle) next to the original as `<name>-copy`.
pub fn copy_page(site_root: &Path, rel: &str) -> Result<String> {
    let rel_path = PathBuf::from(rel);
    let src = safe_join(site_root, &rel_path)?;
    if !src.is_file() { return Err(AppError::Invalid(format!("not a page: {rel}"))); }
    let parent = rel_path.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = rel_path.file_stem().and_then(|s| s.to_str()).unwrap_or("page").to_string();
    let is_bundle = stem.eq_ignore_ascii_case("index");
    let base_name = if is_bundle {
        parent.file_name().and_then(|n| n.to_str()).unwrap_or("album").to_string()
    } else { stem.clone() };
    let store = SnapshotStore::default();
    for n in 1..1000 {
        let suffix = if n == 1 { "-copy".to_string() } else { format!("-copy-{n}") };
        let new_base = format!("{base_name}{suffix}");
        if is_bundle {
            let new_dir_rel = parent.parent().map(|p| p.join(&new_base)).unwrap_or_else(|| PathBuf::from(&new_base));
            if site_root.join(&new_dir_rel).exists() { continue; }
            let src_dir = src.parent().ok_or_else(|| AppError::Invalid("bundle has no parent".into()))?.to_path_buf();
            let mut writes: Vec<(PathBuf, Vec<u8>)> = Vec::new();
            for f in files_in_dir(&src_dir)? {
                let inner = f.strip_prefix(&src_dir).map_err(|e| AppError::Invalid(e.to_string()))?.to_path_buf();
                writes.push((new_dir_rel.join(inner), fs::read(&f)?));
            }
            store.write_batch(site_root, &writes, "Copy Page")?;
            return Ok(new_dir_rel.join(rel_path.file_name().unwrap()).to_string_lossy().replace('\\', "/"));
        }
        let ext = rel_path.extension().and_then(|e| e.to_str()).unwrap_or("md");
        let new_rel = parent.join(format!("{new_base}.{ext}"));
        if site_root.join(&new_rel).exists() { continue; }
        let bytes = fs::read(&src)?;
        store.write_file(site_root, &new_rel, &bytes, "Copy Page")?;
        return Ok(new_rel.to_string_lossy().replace('\\', "/"));
    }
    Err(AppError::Conflict("too many copies".into()))
}

/// Create a translated sibling using Hugo's `<name>.<lang>.md` filename convention.
pub fn translate_page(site_root: &Path, rel: &str, lang: &str) -> Result<String> {
    let lang = lang.trim().to_lowercase();
    if lang.is_empty() || !lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(AppError::Invalid("language code must be letters and dashes (e.g. fr, pt-br)".into()));
    }
    let rel_path = PathBuf::from(rel);
    let src = safe_join(site_root, &rel_path)?;
    if !src.is_file() { return Err(AppError::Invalid(format!("not a page: {rel}"))); }
    let stem = rel_path.file_stem().and_then(|s| s.to_str()).unwrap_or("page");
    let ext = rel_path.extension().and_then(|e| e.to_str()).unwrap_or("md");
    let parent = rel_path.parent().map(Path::to_path_buf).unwrap_or_default();
    let new_rel = parent.join(format!("{stem}.{lang}.{ext}"));
    if site_root.join(&new_rel).exists() {
        return Err(AppError::Conflict(format!("{} already exists", new_rel.display())));
    }
    let bytes = fs::read(&src)?;
    let store = SnapshotStore::default();
    store.write_file(site_root, &new_rel, &bytes, "Translate Page")?;
    Ok(new_rel.to_string_lossy().replace('\\', "/"))
}

fn archetype_text(doc: &str) -> String {
    let fmt = split_front_matter(doc).map(|f| f.format).unwrap_or(crate::content::frontmatter::FmFormat::Toml);
    let keys = front_matter_keys(doc);
    let extras: Vec<String> = keys.iter().filter(|k| !matches!(k.as_str(), "title" | "date" | "draft")).cloned().collect();
    let mut out = String::new();
    match fmt {
        crate::content::frontmatter::FmFormat::Yaml => {
            out.push_str("---\ntitle: \"{{ replace .File.ContentBaseName \"-\" \" \" | title }}\"\ndate: {{ .Date }}\ndraft: true\n");
            for k in &extras { out.push_str(&format!("{k}: []\n")); }
            out.push_str("---\n");
        }
        crate::content::frontmatter::FmFormat::Json => {
            let mut obj = serde_json::Map::new();
            obj.insert("title".into(), serde_json::json!("{{ replace .File.ContentBaseName \"-\" \" \" | title }}"));
            obj.insert("date".into(), serde_json::json!("{{ .Date }}"));
            obj.insert("draft".into(), serde_json::json!(true));
            for k in &extras { obj.insert(k.clone(), serde_json::json!([])); }
            out.push_str(&serde_json::to_string_pretty(&serde_json::Value::Object(obj)).unwrap_or_default());
            out.push('\n');
        }
        crate::content::frontmatter::FmFormat::Toml => {
            out.push_str("+++\ntitle = \"{{ replace .File.ContentBaseName \"-\" \" \" | title }}\"\ndate = {{ .Date }}\ndraft = true\n");
            for k in &extras { out.push_str(&format!("{k} = []\n")); }
            out.push_str("+++\n");
        }
    }
    out
}

/// Persist the shape of an existing page's front matter as `archetypes/<name>.md`.
pub fn save_as_archetype(site_root: &Path, rel: &str, name: &str) -> Result<String> {
    let name = name.trim().trim_end_matches(".md");
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(AppError::Invalid("archetype name must use letters, digits, dashes or underscores".into()));
    }
    let text = fs::read_to_string(safe_join(site_root, Path::new(rel))?)?;
    let dest_rel = PathBuf::from("archetypes").join(format!("{name}.md"));
    let body = archetype_text(&text);
    let store = SnapshotStore::default();
    store.write_file(site_root, &dest_rel, body.as_bytes(), "Save Archetype")?;
    Ok(dest_rel.to_string_lossy().replace('\\', "/"))
}

/// Create a new album: `content/<slug>/_index.md` so images can be dropped beside it.
pub fn new_album(site_root: &Path, name: &str) -> Result<String> {
    let title = name.trim();
    if title.is_empty() { return Err(AppError::Invalid("album name is required".into())); }
    let slug = slug_from(title);
    let rel = PathBuf::from("content").join(&slug).join("_index.md");
    if site_root.join(&rel).exists() {
        return Err(AppError::Conflict(format!("{} already exists", rel.display())));
    }
    let text = format!("+++\ntitle = \"{}\"\ndate = {}\ndraft = false\n+++\n", title.replace('"', "\\\""), chrono::Local::now().format("%Y-%m-%d"));
    let store = SnapshotStore::default();
    store.write_file(site_root, &rel, text.as_bytes(), "New Album")?;
    Ok(rel.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod op_tests {
    use super::*;

    fn seeded() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("content/posts")).unwrap();
        fs::write(root.join("content/posts/hello.md"), "+++\ntitle = \"Hello\"\ntags = [\"a\"]\n+++\n\nBody text\n").unwrap();
        dir
    }

    #[test]
    fn copy_page_creates_unique_siblings() {
        let dir = seeded();
        let root = dir.path();
        let first = copy_page(root, "content/posts/hello.md").unwrap();
        let second = copy_page(root, "content/posts/hello.md").unwrap();
        assert_eq!(first, "content/posts/hello-copy.md");
        assert_eq!(second, "content/posts/hello-copy-2.md");
        assert_eq!(fs::read_to_string(root.join(&first)).unwrap(), fs::read_to_string(root.join("content/posts/hello.md")).unwrap());
    }

    #[test]
    fn copy_leaf_bundle_copies_resources() {
        let dir = seeded();
        let root = dir.path();
        fs::create_dir_all(root.join("content/trip")).unwrap();
        fs::write(root.join("content/trip/index.md"), "+++\ntitle = \"Trip\"\n+++\nphoto\n").unwrap();
        fs::write(root.join("content/trip/beach.jpg"), b"\xff\xd8\xff").unwrap();
        let new_index = copy_page(root, "content/trip/index.md").unwrap();
        assert_eq!(new_index, "content/trip-copy/index.md");
        assert!(root.join("content/trip-copy/beach.jpg").exists());
    }

    #[test]
    fn translate_page_uses_hugo_language_suffix() {
        let dir = seeded();
        let root = dir.path();
        let rel = translate_page(root, "content/posts/hello.md", "fr").unwrap();
        assert_eq!(rel, "content/posts/hello.fr.md");
        assert!(translate_page(root, "content/posts/hello.md", "fr").is_err());
        assert!(translate_page(root, "content/posts/hello.md", "../evil").is_err());
    }

    #[test]
    fn archetype_from_page_keeps_fields_sorted() {
        let dir = seeded();
        let root = dir.path();
        let rel = save_as_archetype(root, "content/posts/hello.md", "post").unwrap();
        assert_eq!(rel, "archetypes/post.md");
        let text = fs::read_to_string(root.join("archetypes/post.md")).unwrap();
        assert!(text.contains("title = \"{{ replace .File.ContentBaseName"));
        assert!(text.contains("tags = []"));
        assert!(text.contains("{{ .Date }}"));
        assert!(save_as_archetype(root, "content/posts/hello.md", "../bad").is_err());
    }

    #[test]
    fn new_album_creates_section_index() {
        let dir = seeded();
        let root = dir.path();
        let rel = new_album(root, "Summer Trip 2026").unwrap();
        assert_eq!(rel, "content/summer-trip-2026/_index.md");
        let text = fs::read_to_string(root.join(&rel)).unwrap();
        assert!(text.contains("title = \"Summer Trip 2026\""));
        assert!(new_album(root, "Summer Trip 2026").is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_recognises_setext_headings_only_when_underlined() {
        let body = "# ATX\n\nSetext One\n==========\n\nSetext Two\n----------\n\nparagraph\n\n---\n\n- list item\n---\n";
        let h = outline(body);
        let titles: Vec<(usize, &str)> = h.iter().map(|x| (x.level, x.text.as_str())).collect();
        assert_eq!(titles, vec![(1, "ATX"), (1, "Setext One"), (2, "Setext Two")], "got {titles:?}");
        assert_eq!(h[1].line, 3);
    }

    #[test]
    fn site_shortcodes_lists_layouts_and_themes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("layouts/shortcodes")).unwrap();
        fs::create_dir_all(root.join("themes/ananke/layouts/shortcodes")).unwrap();
        fs::write(root.join("layouts/shortcodes/notice.html"), "x").unwrap();
        fs::write(root.join("layouts/shortcodes/.DS_Store"), "x").unwrap();
        fs::write(root.join("themes/ananke/layouts/shortcodes/badge.html"), "x").unwrap();
        fs::write(root.join("themes/ananke/layouts/shortcodes/.hidden"), "x").unwrap();
        assert_eq!(site_shortcodes(root), vec!["badge".to_string(), "notice".to_string()]);
    }

    #[test]
    fn shortcode_params_reads_named_and_positional_gets_in_order() {
        let source = r#"{{ if .IsNamedParams }}{{ .Get "src" }} {{ .Get "alt" }} {{ .Get "src" }}
{{ else }}{{ .Get 0 }} {{ .Get 1 }}{{ end }} {{ .Get "caption" }}"#;
        let params = shortcode_params(source);
        let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["src", "alt", "0", "1", "caption"]);
        assert!(params[2].positional && params[3].positional);
        assert!(!params[0].positional);
        // Templates without any .Get yield no params.
        assert!(shortcode_params("<div class=\"notice\">{{ .Inner }}</div>").is_empty());
    }

    #[test]
    fn site_shortcode_specs_prefers_project_layout_over_theme() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("layouts/shortcodes")).unwrap();
        fs::create_dir_all(root.join("themes/ananke/layouts/shortcodes")).unwrap();
        fs::create_dir_all(root.join("themes/paper/layouts/shortcodes")).unwrap();
        fs::write(root.join("layouts/shortcodes/notice.html"), r#"{{ .Get "type" }}{{ .Get 0 }}"#).unwrap();
        fs::write(root.join("themes/ananke/layouts/shortcodes/notice.html"), r#"{{ .Get "ignored" }}"#).unwrap();
        fs::write(root.join("themes/ananke/layouts/shortcodes/badge.html"), r#"{{ .Get "label" }}"#).unwrap();
        fs::write(root.join("themes/paper/layouts/shortcodes/badge.html"), r#"{{ .Get "other" }}"#).unwrap();
        let specs = site_shortcode_specs(root);
        assert_eq!(specs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["badge", "notice"]);
        // The project's notice overrides the theme's, and ananke sorts before paper.
        assert_eq!(specs[1].params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["type", "0"]);
        assert_eq!(specs[0].params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["label"]);
    }

    #[test]
    fn outline_ignores_fenced_code_and_hashtags() {
        let body = "# Title\n\n```md\n# not a heading\n```\n\n## Section\n#hashtag\n";
        let h = outline(body);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].text, "Title");
        assert_eq!(h[1].level, 2);
    }

    #[test]
    fn search_ignores_diacritics_and_matches_phrase() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("content")).unwrap();
        fs::write(root.join("content/a.md"), "+++\ntitle = \"Åben\"\n+++\nhello world\n").unwrap();
        fs::write(root.join("content/b.md"), "+++\ntitle = \"Other\"\n+++\njust hello\n").unwrap();
        let pages = scan_pages(root).unwrap();
        let hits = search_pages(root, &pages, "aben");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "content/a.md");
        let phrase = search_pages(root, &pages, "hello world");
        assert_eq!(phrase.len(), 1);
    }

    #[test]
    fn finds_backlinks_from_relref_and_md() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("content/posts")).unwrap();
        fs::write(root.join("content/posts/target.md"), "+++\ntitle = \"Target\"\n+++\nbody\n").unwrap();
        fs::write(root.join("content/posts/a.md"), "+++\ntitle = \"A\"\n+++\n{{< relref \"posts/target.md\" >}}\n[link](../posts/target.md)\n").unwrap();
        let links = find_backlinks(root, "content/posts/target.md").unwrap();
        assert_eq!(links.len(), 2);
        assert_eq!(links[0].line, 4);
        assert_eq!(links[1].line, 5);
    }

    #[test]
    fn page_url_follows_hugo_pretty_urls_and_front_matter_overrides() {
        // Regular page: only the final extension is stripped — a dated name keeps its dots and digits.
        assert_eq!(page_url_path("content/news/26.10-yueqing-teacher-training-phase2.md", "+++\ntitle = \"x\"\n+++\n"), "/news/26.10-yueqing-teacher-training-phase2/");
        assert_eq!(page_url_path("content/posts/hello-world.md", "+++\ntitle = \"x\"\n+++\n"), "/posts/hello-world/");
        assert_eq!(page_url_path("content/about.md", ""), "/about/");
        // Section landings and leaf bundles resolve to their directory; the home page is the root.
        assert_eq!(page_url_path("content/news/_index.md", "---\ntitle: News\n---\n"), "/news/");
        assert_eq!(page_url_path("content/_index.md", "+++\ntitle = \"Home\"\n+++\n"), "/");
        assert_eq!(page_url_path("content/trip/index.md", "+++\ntitle = \"Trip\"\n+++\n"), "/trip/");
        // slug replaces the last segment; an explicit url wins outright (both front matter formats).
        assert_eq!(page_url_path("content/posts/a-post.md", "---\ntitle: A\nslug: \"short-name\"\n---\n"), "/posts/short-name/");
        assert_eq!(page_url_path("content/posts/a-post.md", "+++\nslug = \"short-name\"\n+++\n"), "/posts/short-name/");
        assert_eq!(page_url_path("content/posts/a-post.md", "---\ntitle: A\nurl: \"/go/deep-dive/\"\n---\n"), "/go/deep-dive/");
        assert_eq!(page_url_path("content/posts/a-post.md", "---\nurl: /legacy.html\n---\n"), "/legacy.html");
        // Paths are lower-cased like Hugo's default (disablePathToLower is off).
        assert_eq!(page_url_path("content/Posts/Hello-World.md", ""), "/posts/hello-world/");
    }

    #[test]
    fn scan_pages_records_the_served_url_for_every_page() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("content/news")).unwrap();
        fs::write(root.join("content/news/26.10-report.md"), "+++\ntitle = \"R\"\n+++\nbody\n").unwrap();
        fs::write(root.join("content/news/_index.md"), "---\ntitle: News\n---\n").unwrap();
        let pages = scan_pages(root).unwrap();
        let by_path = |p: &str| pages.iter().find(|x| x.path == p).map(|x| x.url.clone()).unwrap();
        assert_eq!(by_path("content/news/26.10-report.md"), "/news/26.10-report/");
        assert_eq!(by_path("content/news/_index.md"), "/news/");
    }

    #[test]
    fn taxonomy_variants_detects_case_drift() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("content")).unwrap();
        fs::write(root.join("content/a.md"), "+++\ntitle = \"A\"\ntags = [\"Attention\"]\n+++\n").unwrap();
        fs::write(root.join("content/b.md"), "+++\ntitle = \"B\"\ntags = [\"attention\"]\n+++\n").unwrap();
        let v = taxonomy_variants(root).unwrap();
        assert_eq!(v.len(), 1);
        assert!(v[0].1.contains(&"Attention".to_string()));
        assert!(v[0].1.contains(&"attention".to_string()));
    }

    #[test]
    fn count_words_handles_cjk_and_mixed_text() {
        assert_eq!(count_words("人工智能改变教育"), (8, 8, 1));
        assert_eq!(count_words("Hugo 与 教育"), (4, 9, 1));
        assert_eq!(count_words("one two three"), (3, 13, 1));
    }
}

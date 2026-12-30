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

pub fn count_words(body: &str) -> (usize, usize, usize) {
    let chars = body.chars().count();
    let words = body.split_whitespace().count();
    // ~200 words per minute
    let minutes = words.div_ceil(200);
    (words, chars, minutes)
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
    Some(Page {
        path: rel.to_string_lossy().to_string(),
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
    let mut headings = Vec::new();
    let mut in_fence = false;
    for (idx, line) in body.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence { continue; }
        let hashes = trimmed.bytes().take_while(|b| *b == b'#').count();
        if hashes > 0 && hashes <= 6 && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            headings.push(Heading {
                level: hashes,
                text: trimmed[hashes..].trim().to_string(),
                line: idx + 1,
            });
        }
    }
    headings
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

#[cfg(test)]
mod tests {
    use super::*;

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
}

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::domain::paths::safe_join;
use crate::domain::snapshot::SnapshotStore;
use crate::domain::{AppError, Result};

pub const MEDIA_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "svg", "heic", "heif",
    "mp4", "mov", "webm", "mp3", "m4a", "wav", "ogg", "pdf",
];
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "avif", "svg", "heic", "heif"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub path: String,
    pub name: String,
    pub album: String,
    pub kind: String,
    pub size: u64,
    pub is_image: bool,
    pub modified: u64,
}

/// One place where a media file is referenced (USED BY).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MediaUsage {
    pub path: String,
    pub category: String,
}

fn ext_of(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

pub fn scan_media(site_root: &Path) -> Result<Vec<MediaItem>> {
    let mut items = Vec::new();
    for root_name in ["content", "static", "assets"] {
        let root = site_root.join(root_name);
        if !root.exists() { continue; }
        let safe = safe_join(site_root, Path::new(root_name))?;
        for entry in WalkDir::new(&safe)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() { continue; }
            let ext = ext_of(entry.path());
            if !MEDIA_EXTENSIONS.contains(&ext.as_str()) { continue; }
            let rel = entry.path().strip_prefix(site_root).unwrap_or(entry.path());
            let rel_str = rel.to_string_lossy().to_string();
            let album = if root_name == "content" {
                rel.parent()
                    .and_then(|p| p.strip_prefix("content").ok())
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| "(shared)".into())
            } else {
                rel.parent()
                    .and_then(|p| p.strip_prefix(root_name).ok())
                    .map(|p| format!("{root_name}/{}", p.to_string_lossy()))
                    .unwrap_or_else(|| root_name.to_string())
            };
            let kind = if IMAGE_EXTENSIONS.contains(&ext.as_str()) { "image" } else { "file" };
            items.push(MediaItem {
                path: rel_str,
                name: entry.path().file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                album,
                kind: kind.to_string(),
                size: entry.metadata().map(|m| m.len()).unwrap_or(0),
                is_image: kind == "image",
                modified: entry.metadata().ok().and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs()).unwrap_or(0),
            });
        }
    }
    items.sort_by(|a, b| a.album.cmp(&b.album).then_with(|| a.path.cmp(&b.path)));
    Ok(items)
}

/// Convert HEIC to JPEG using macOS `sips`; return the converted path.
pub fn convert_heic_to_jpeg(path: &Path) -> Result<PathBuf> {
    if ext_of(path) != "heic" && ext_of(path) != "heif" {
        return Ok(path.to_path_buf());
    }
    let jpeg = path.with_extension("jpg");
    let out = Command::new("/usr/bin/sips")
        .args(["-s", "format", "jpeg", path.to_str().unwrap_or(""), "--out", jpeg.to_str().unwrap_or("")])
        .output()?;
    if !out.status.success() {
        return Err(AppError::Command {
            cmd: "sips".into(),
            message: String::from_utf8_lossy(&out.stderr).to_string(),
        });
    }
    Ok(jpeg)
}

/// Place an added file, skipping duplicates and numbering collisions.
pub fn add_media_file(site_root: &Path, source: &Path, rel_dir: &str) -> Result<String> {
    let safe_dir = safe_join(site_root, Path::new(rel_dir))?;
    fs::create_dir_all(&safe_dir)?;
    let source = convert_heic_to_jpeg(source)?;
    let name = source.file_name().ok_or_else(|| AppError::Invalid("no file name".into()))?;
    let stem = source.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = source.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    let mut target = safe_dir.join(name);
    let mut n = 1;
    while target.exists() {
        if fs::read(&target).ok() == fs::read(&source).ok() {
            return Ok(target.strip_prefix(site_root).unwrap_or(&target).to_string_lossy().to_string());
        }
        target = safe_dir.join(format!("{stem}-{n}.{ext}"));
        n += 1;
    }
    fs::copy(&source, &target)?;
    Ok(target.strip_prefix(site_root).unwrap_or(&target).to_string_lossy().to_string())
}

/// Destination for an image dropped into a page's text (ADR-aligned with HugoKit).
pub fn image_drop_dir(page_rel: &str) -> String {
    let p = Path::new(page_rel);
    if p.file_stem().and_then(|s| s.to_str()) == Some("index") {
        // Leaf bundle: beside page.
        p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_else(|| "content".into())
    } else {
        "static/media".to_string()
    }
}

/// Rename a media file and update references in pages that use it (single snapshot operation).
pub fn rename_media(site_root: &Path, from_rel: &str, new_name: &str) -> Result<Vec<String>> {
    let from = safe_join(site_root, Path::new(from_rel))?;
    if !from.exists() { return Err(AppError::Invalid("media file not found".into())); }
    if new_name.contains('/') || new_name.contains('\\') || new_name.is_empty() {
        return Err(AppError::Invalid("invalid media name".into()));
    }
    let to = from.with_file_name(new_name);
    let to_rel = to.strip_prefix(site_root).unwrap_or(&to).to_string_lossy().to_string();
    let old_name = from.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();

    let mut writes: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let content_dir = site_root.join("content");
    if content_dir.exists() {
        for entry in WalkDir::new(&content_dir).into_iter().filter_map(|e| e.ok()) {
            if !entry.file_type().is_file() { continue; }
            let ext = ext_of(entry.path());
            if !["md", "markdown", "html"].contains(&ext.as_str()) { continue; }
            let text = fs::read_to_string(entry.path())?;
            if text.contains(&old_name) {
                let updated = text.replace(&old_name, new_name);
                let rel = entry.path().strip_prefix(site_root).unwrap_or(entry.path());
                writes.push((rel.to_path_buf(), updated.into_bytes()));
            }
        }
    }
    // Write page updates first with a snapshot; then rename the file.
    let store = SnapshotStore::default();
    store.write_batch(site_root, &writes, &format!("Rename media {old_name} → {new_name}"))?;
    fs::rename(&from, &to)?;
    let mut affected: Vec<String> = writes.iter().map(|(p, _)| p.to_string_lossy().to_string()).collect();
    affected.push(to_rel);
    Ok(affected)
}

pub fn pages_using_media(site_root: &Path, media_rel: &str) -> Result<Vec<String>> {
    Ok(media_usage_details(site_root, media_rel)?.into_iter().map(|u| u.path).collect())
}

/// Find every reference to `media_rel` across content, templates, data and config files.
/// Hugo assets are commonly referenced from theme layouts or hugo.yaml, not only from content.
pub fn media_usage_details(site_root: &Path, media_rel: &str) -> Result<Vec<MediaUsage>> {
    let name = Path::new(media_rel).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if name.is_empty() { return Ok(Vec::new()); }
    let mut roots: Vec<PathBuf> = Vec::new();
    for dir in ["content", "layouts", "themes", "data", "config"] {
        let p = site_root.join(dir);
        if p.exists() { roots.push(p); }
    }
    // Root-level config files: hugo.yaml/toml/json, config.yaml/toml/json.
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(site_root) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() { continue; }
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if (fname.starts_with("hugo.") || fname.starts_with("config."))
                && matches!(ext_of(&p).as_str(), "yaml" | "yml" | "toml" | "json") {
                files.push(p);
            }
        }
    }
    for root in &roots {
        for entry in WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let n = e.file_name().to_string_lossy();
                !n.starts_with('.') && !matches!(n.as_ref(), "public" | "node_modules" | "resources" | ".hugokit")
            })
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() { files.push(entry.path().to_path_buf()); }
        }
    }
    let mut found: Vec<MediaUsage> = Vec::new();
    for file in files {
        let rel = file.strip_prefix(site_root).unwrap_or(&file).to_string_lossy().to_string();
        let text = match fs::read_to_string(&file) { Ok(t) => t, Err(_) => continue };
        if !text.contains(&name) || found.iter().any(|u| u.path == rel) { continue; }
        let category = if rel.starts_with("content/") || rel == "content" {
            "page"
        } else if rel.starts_with("hugo.") || rel.starts_with("config.") || rel.starts_with("config/") || rel.starts_with("data/") {
            "config"
        } else {
            "template"
        };
        found.push(MediaUsage { path: rel, category: category.to_string() });
    }
    found.sort_by(|a, b| a.category.cmp(&b.category).then_with(|| a.path.cmp(&b.path)));
    Ok(found)
}

pub fn media_reference(rel: &str) -> String {
    let name = Path::new(rel).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let ext = ext_of(Path::new(rel));
    if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        format!("![]({name})")
    } else {
        format!("[{name}]({name})")
    }
}

/// One file imported from a Finder drag-and-drop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedMedia {
    pub source: String,
    /// Site-relative path of the (possibly HEIC→JPEG converted) file.
    pub path: String,
    /// Markdown to insert into the page that received the drop ("" for library drops).
    pub reference: String,
}

fn reference_for(rel: &str, in_bundle: bool) -> String {
    let name = Path::new(rel).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let ext = ext_of(Path::new(rel));
    let target = if in_bundle {
        name.clone()
    } else {
        format!("/{}", rel.strip_prefix("static/").unwrap_or(rel))
    };
    if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        format!("![]({target})")
    } else {
        format!("[{name}]({target})")
    }
}

/// Import files dropped from Finder. With `page_rel`, files go where that page's
/// images belong (beside `index.md` for a leaf bundle, otherwise `static/media`) and
/// `reference` is the Markdown to insert at the caret. Without it, files go to the
/// media library (`static/media`). Directories and non-files are skipped.
pub fn import_dropped(site_root: &Path, sources: &[PathBuf], page_rel: Option<&str>) -> Result<Vec<ImportedMedia>> {
    let mut out = Vec::new();
    let in_bundle = page_rel.map(|p| Path::new(p).file_stem().and_then(|s| s.to_str()) == Some("index")).unwrap_or(false);
    let dir = match page_rel {
        Some(p) => image_drop_dir(p),
        None => "static/media".to_string(),
    };
    for src in sources {
        // Folders are imported as a whole: every (non-hidden) file inside, recursively.
        let mut files: Vec<PathBuf> = if src.is_dir() {
            WalkDir::new(src)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file())
                .map(|e| e.into_path())
                .collect()
        } else if src.is_file() {
            vec![src.clone()]
        } else {
            continue;
        };
        files.sort();
        for file in files {
            let rel = add_media_file(site_root, &file, &dir)?;
            let reference = if page_rel.is_some() { reference_for(&rel, in_bundle) } else { String::new() };
            out.push(ImportedMedia { source: file.to_string_lossy().to_string(), path: rel, reference });
        }
    }
    Ok(out)
}

pub fn taxonomy_counts(site_root: &Path) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    if let Ok(pages) = crate::content::pages::scan_pages(site_root) {
        for p in pages {
            for t in p.tags { *counts.entry(t).or_insert(0) += 1; }
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_files_import_to_library_or_beside_the_page() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("site");
        fs::create_dir_all(root.join("content/posts/hello")).unwrap();
        fs::write(root.join("content/posts/hello/index.md"), "---\ntitle: Hello\n---\n").unwrap();
        let a = dir.path().join("a.png");
        let b = dir.path().join("b.pdf");
        fs::write(&a, b"png").unwrap();
        fs::write(&b, b"pdf").unwrap();

        // Library drop: static/media, no markdown.
        let both = [a.clone(), b.clone()];
        let lib = import_dropped(&root, &both, None).unwrap();
        assert_eq!(lib.len(), 2);
        assert_eq!(lib[0].path, "static/media/a.png");
        assert!(lib[0].reference.is_empty());
        assert!(root.join("static/media/a.png").exists());

        // Drop onto a leaf bundle page: file lands beside index.md, relative reference.
        let bundle = import_dropped(&root, std::slice::from_ref(&a), Some("content/posts/hello/index.md")).unwrap();
        assert_eq!(bundle[0].path, "content/posts/hello/a.png");
        assert_eq!(bundle[0].reference, "![](a.png)");
        assert!(root.join("content/posts/hello/a.png").exists());

        // Drop onto a regular page: static/media + root-relative reference.
        let regular = import_dropped(&root, std::slice::from_ref(&b), Some("content/posts/hello.md")).unwrap();
        assert_eq!(regular[0].path, "static/media/b.pdf");
        assert_eq!(regular[0].reference, "[b.pdf](/media/b.pdf)");

        // Re-dropping an identical file does not duplicate.
        let again = import_dropped(&root, std::slice::from_ref(&a), None).unwrap();
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].path, "static/media/a.png");

        // Dropping a folder imports every file inside it, recursively, skipping hidden files.
        let folder = dir.path().join("trip");
        fs::create_dir_all(folder.join("day2")).unwrap();
        fs::write(folder.join("cover.png"), b"cover").unwrap();
        fs::write(folder.join("day2/street.png"), b"street").unwrap();
        fs::write(folder.join(".DS_Store"), b"junk").unwrap();
        let rec = import_dropped(&root, std::slice::from_ref(&folder), None).unwrap();
        let paths: Vec<&str> = rec.iter().map(|m| m.path.as_str()).collect();
        assert_eq!(paths, vec!["static/media/cover.png", "static/media/street.png"], "got {paths:?}");
        assert!(root.join("static/media/cover.png").exists());
        assert!(root.join("static/media/street.png").exists());
        assert!(!root.join("static/media/.DS_Store").exists());
    }

    #[test]
    fn image_drop_dir_distinguishes_bundles() {
        assert_eq!(image_drop_dir("content/posts/hello/index.md"), "content/posts/hello");
        assert_eq!(image_drop_dir("content/posts/hello.md"), "static/media");
    }

    #[test]
    fn add_media_numbers_collisions_and_skips_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("site");
        fs::create_dir_all(&root).unwrap();
        let src = dir.path().join("photo.png");
        fs::write(&src, b"img1").unwrap();
        let a = add_media_file(&root, &src, "static/media").unwrap();
        assert_eq!(a, "static/media/photo.png");
        let b = add_media_file(&root, &src, "static/media").unwrap();
        assert_eq!(b, "static/media/photo.png"); // duplicate skipped
        fs::write(&src, b"img2").unwrap();
        let c = add_media_file(&root, &src, "static/media").unwrap();
        assert_eq!(c, "static/media/photo-1.png");
    }

    #[test]
    fn rename_media_updates_page_refs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("site");
        fs::create_dir_all(root.join("content")).unwrap();
        fs::create_dir_all(root.join("static/media")).unwrap();
        fs::write(root.join("static/media/a.png"), b"img").unwrap();
        fs::write(root.join("content/p.md"), "+++\ntitle = \"P\"\n+++\n![](a.png)\n").unwrap();
        let affected = rename_media(&root, "static/media/a.png", "b.png").unwrap();
        assert_eq!(affected.len(), 2);
        assert!(fs::read_to_string(root.join("content/p.md")).unwrap().contains("![](b.png)"));
        assert!(root.join("static/media/b.png").exists());
    }

    #[test]
    fn media_usage_details_covers_content_template_and_config() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("content/posts")).unwrap();
        fs::create_dir_all(root.join("themes/t/layouts/partials")).unwrap();
        fs::write(root.join("content/posts/a.md"), "![](logo.png)").unwrap();
        fs::write(root.join("themes/t/layouts/partials/header.html"), "<img src=\"/images/logo.png\">").unwrap();
        fs::write(root.join("hugo.yaml"), "params:\n  logo: logo.png\n").unwrap();
        let u = media_usage_details(root, "static/images/logo.png").unwrap();
        assert_eq!(u, vec![
            MediaUsage { path: "hugo.yaml".into(), category: "config".into() },
            MediaUsage { path: "content/posts/a.md".into(), category: "page".into() },
            MediaUsage { path: "themes/t/layouts/partials/header.html".into(), category: "template".into() },
        ]);
    }
}

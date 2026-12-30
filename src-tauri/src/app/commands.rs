use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as SysCommand;
use std::sync::Arc;

use serde_json::{json, Value};
use tauri::State;

use crate::app::diagnostics;
use crate::app::platform::{self, NotifyEvent};
use crate::app::reference;
use crate::app::update;
use crate::app::urlscheme::{self, UrlAction};
use crate::app::state::{AppState, AppSettings, SiteSettings};
use crate::check::fixes::{apply_fix, preview_fix, FixContext};
use crate::check::health::{run_check, CheckReport};
use crate::config::edit;
use crate::config::theme;
use crate::content::frontmatter::{get_field, set_fields, FmValue};
use crate::content::media;
use crate::content::pages;
use crate::domain::site::{self, SiteTemplate};
use crate::domain::snapshot::{Operation, SnapshotSettings};
use crate::hugo::command::{BuildOptions, ServerOptions};
use crate::hugo::detect;
use crate::hugo::install;
use crate::hugo::log::LogEntry;
use crate::hugo::server::ServerState;
use crate::publish::github;
use crate::publish::manifest;
use crate::publish::sftp;
use crate::publish::{active_targets, PublishTarget, TargetKind};

type St<'a> = State<'a, Arc<AppState>>;

fn site_display_name(state: &AppState, site_id: &str) -> String {
    state
        .registry
        .lock()
        .ok()
        .and_then(|r| r.data.sites.iter().find(|s| s.id == site_id).map(|s| s.name.clone()))
        .unwrap_or_else(|| site_id.to_string())
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn read_file(site_root: &Path, rel: &str) -> Result<String, String> {
    let path = crate::domain::paths::safe_join(site_root, Path::new(rel)).map_err(err)?;
    fs::read_to_string(path).map_err(err)
}

// ---------- Hugo ----------

#[tauri::command]
pub fn hugo_detect() -> Value {
    match detect::detect_hugo() {
        Some(h) => json!({ "found": true, "info": h, "homebrew": detect::has_homebrew(), "app_version": env!("CARGO_PKG_VERSION") }),
        None => json!({ "found": false, "homebrew": detect::has_homebrew(), "command": "brew install hugo", "docs": "https://gohugo.io/installation/macos/", "app_version": env!("CARGO_PKG_VERSION") }),
    }
}

#[tauri::command]
pub fn hugo_install() -> Result<Value, String> {
    let outcome = install::install_hugo().map_err(err)?;
    Ok(json!(outcome))
}

#[tauri::command]
pub fn hugo_ensure_sass() -> Result<String, String> {
    let hugo = detect::detect_hugo();
    install::ensure_dart_sass(hugo.as_ref().map(|h| Path::new(&h.path))).map(|p| p.to_string_lossy().to_string()).map_err(err)
}

// ---------- Sites ----------

#[tauri::command]
pub fn list_sites(state: St<'_>) -> Result<Value, String> {
    let reg = state.registry.lock().map_err(err)?;
    let mut out = Vec::new();
    for s in &reg.data.sites {
        let v = site::validate_site(Path::new(&s.path));
        let page_count = crate::content::pages::scan_pages(Path::new(&s.path)).map(|p| p.len()).unwrap_or(0);
        let drafts = crate::content::pages::scan_pages(Path::new(&s.path)).map(|p| p.iter().filter(|x| x.draft).count()).unwrap_or(0);
        let settings = state.site_settings(&s.id);
        out.push(json!({
            "record": s, "valid": v.valid, "warning": v.warning,
            "pages": page_count, "drafts": drafts,
            "active_targets": settings.targets.len(),
        }));
    }
    Ok(json!({ "sites": out, "watched_folders": reg.data.watched_folders }))
}

#[tauri::command]
pub fn add_site(state: St<'_>, path: String) -> Result<Value, String> {
    let mut reg = state.registry.lock().map_err(err)?;
    let (rec, validation) = reg.add_site(Path::new(&path)).map_err(err)?;
    Ok(json!({ "site": rec, "validation": validation }))
}

#[tauri::command]
pub fn watch_folder(state: St<'_>, path: String) -> Result<Value, String> {
    let mut reg = state.registry.lock().map_err(err)?;
    let added = reg.watch_folder(Path::new(&path)).map_err(err)?;
    Ok(json!({ "added": added }))
}

#[tauri::command]
pub fn rescan_folders(state: St<'_>) -> Result<Value, String> {
    let mut reg = state.registry.lock().map_err(err)?;
    let added = reg.rescan().map_err(err)?;
    Ok(json!({ "added": added }))
}

#[tauri::command]
pub fn create_site(parent: String, name: String, starter: bool, config_format: Option<String>, git_init: bool, starter_options: Option<crate::domain::starter::StarterOptions>, state: St<'_>) -> Result<Value, String> {
    let template = if starter {
        SiteTemplate::HugoKitStarter
    } else {
        SiteTemplate::Blank { config_format: config_format.unwrap_or_else(|| "toml".into()) }
    };
    let starter_options = starter_options.unwrap_or_default();
    let path = site::create_site_with_options(&name, Path::new(&parent), &template, git_init, &starter_options).map_err(err)?;
    state.registry.lock().map_err(err)?.add_site(&path).map_err(err)?;
    Ok(json!({ "path": path }))
}

#[tauri::command]
pub fn import_git_site(url: String, parent: String, state: St<'_>) -> Result<Value, String> {
    let path = site::import_from_git(&url, Path::new(&parent)).map_err(err)?;
    let (rec, validation) = state.registry.lock().map_err(err)?.add_site(&path).map_err(err)?;
    Ok(json!({ "site": rec, "validation": validation }))
}

#[tauri::command]
pub async fn remove_site(state: St<'_>, id: String) -> Result<(), String> {
    state.registry.lock().map_err(err)?.remove_site(&id).map_err(err)?;
    let _ = state.servers.stop(id.as_str()).await;
    Ok(())
}

#[tauri::command]
pub fn update_site_record(state: St<'_>, id: String, pinned: Option<bool>, group: Option<String>, emoji: Option<String>, archived: Option<bool>, last_page: Option<String>) -> Result<(), String> {
    let mut reg = state.registry.lock().map_err(err)?;
    if let Some(s) = reg.data.sites.iter_mut().find(|s| s.id == id) {
        if let Some(p) = pinned { s.pinned = p; }
        if let Some(g) = group { s.group = if g.is_empty() { None } else { Some(g) }; }
        if let Some(e) = emoji { s.emoji = if e.is_empty() { None } else { Some(e) }; }
        if let Some(a) = archived { s.archived = a; }
        if let Some(lp) = last_page { s.last_page = Some(lp); }
    }
    reg.save().map_err(err)?;
    Ok(())
}

// ---------- Server ----------

#[tauri::command]
pub async fn server_state(state: St<'_>, site_id: String) -> Result<ServerState, String> {
    Ok(state.servers.state(&site_id).await)
}

#[tauri::command]
pub async fn start_server(state: St<'_>, site_id: String) -> Result<ServerState, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    // SCSS sites need Dart Sass; fetch it next to Hugo on first use (best effort).
    let sass_root = root.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || crate::hugo::install::ensure_sass_for_site(&sass_root)).await;
    let opts = state.site_settings(&site_id).server;
    let result = state.servers.start(&site_id, &root, opts).await.map_err(err)?;
    if let ServerState::Running { port, .. } = &result {
        let name = site_display_name(&state, &site_id);
        platform::notify_event(
            &state,
            NotifyEvent::ServerStarted,
            "HugoKit RS",
            &format!("{name} is running at http://localhost:{port}/"),
        );
    }
    state.save();
    Ok(result)
}

#[tauri::command]
pub async fn stop_server(state: St<'_>, site_id: String) -> Result<(), String> {
    state.servers.stop(&site_id).await.map_err(err)
}

#[tauri::command]
pub async fn restart_server(state: St<'_>, site_id: String) -> Result<ServerState, String> {
    let _ = state.servers.stop(&site_id).await;
    start_server(state, site_id).await
}

#[tauri::command]
pub fn get_site_settings(state: St<'_>, site_id: String) -> SiteSettings {
    state.site_settings(&site_id)
}

#[tauri::command]
pub async fn set_server_options(state: St<'_>, site_id: String, options: ServerOptions) -> Result<(), String> {
    state.update_site_settings(&site_id, |s| s.server = options.clone());
    // Changing port/flags while the server runs restarts it with the new options.
    if matches!(state.servers.state(&site_id).await, ServerState::Running { .. }) {
        let root = state.site_root(&site_id).ok_or("site not found")?;
        let _ = state.servers.stop(&site_id).await;
        let _ = state.servers.start(&site_id, &root, options).await;
    }
    Ok(())
}

/// Called by the UI poll loop: drains sites whose managed server exited on its own and raises the
/// "server stopped unexpectedly" notification for each one that is still opted in.
#[tauri::command]
pub fn poll_server_notifications(state: St<'_>) -> Vec<String> {
    let exited = state.servers.take_unexpected_exits();
    for id in &exited {
        let name = site_display_name(&state, id);
        platform::notify_event(&state, NotifyEvent::ServerStoppedUnexpectedly, "HugoKit RS", &format!("{name}: hugo server stopped unexpectedly"));
    }
    exited
}

#[tauri::command]
pub fn set_build_options(state: St<'_>, site_id: String, options: BuildOptions) -> Result<(), String> {
    crate::hugo::command::validate_environment(options.environment.as_deref().unwrap_or("default")).map_err(err)?;
    state.update_site_settings(&site_id, |s| s.build = options);
    Ok(())
}

// ---------- Logs ----------

#[tauri::command]
pub fn logs(state: St<'_>, errors_only: Option<bool>) -> Vec<LogEntry> {
    state.logs.entries(errors_only.unwrap_or(false))
}

#[tauri::command]
pub fn log_stats(state: St<'_>) -> Value {
    json!({ "errors": state.logs.error_count(), "total": state.logs.entries(false).len() })
}

#[tauri::command]
pub fn clear_logs(state: St<'_>) {
    state.logs.clear();
}

#[tauri::command]
pub fn export_logs(state: St<'_>, errors_only: bool) -> String {
    state.logs.export_text(errors_only)
}

// ---------- Pages ----------

#[tauri::command]
pub fn scan_pages_cmd(state: St<'_>, site_id: String) -> Result<Vec<pages::Page>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::scan_pages(&root).map_err(err)
}

#[tauri::command]
pub fn search_pages_cmd(state: St<'_>, site_id: String, query: String) -> Result<Vec<pages::SearchHit>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let pages = pages::scan_pages(&root).map_err(err)?;
    Ok(pages::search_pages(&root, &pages, &query))
}

#[tauri::command]
pub fn read_page(state: St<'_>, site_id: String, path: String) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let text = read_file(&root, &path)?;
    let meta = pages::scan_pages(&root).map_err(err)?.into_iter().find(|p| p.path == path);
    Ok(json!({ "text": text, "meta": meta, "fields": meta_fields(&text) }))
}

fn meta_fields(text: &str) -> Value {
    let keys = crate::content::frontmatter::front_matter_keys(text);
    let mut map = serde_json::Map::new();
    for k in keys {
        map.insert(k.clone(), json!(get_field(text, &k)));
    }
    Value::Object(map)
}

#[tauri::command]
pub fn save_page(state: St<'_>, site_id: String, path: String, text: String) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let op = state.snapshots.write_file(&root, Path::new(&path), text.as_bytes(), "Save page").map_err(err)?;
    Ok(json!({ "operation": op.id }))
}

#[tauri::command]
pub fn save_front_matter(state: St<'_>, site_id: String, path: String, updates: BTreeMap<String, FmValue>) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let text = read_file(&root, &path)?;
    let mut u = updates;
    let has_lastmod = text.lines().any(|l| l.trim_start().starts_with("lastmod"));
    if has_lastmod {
        u.insert("lastmod".into(), FmValue::Date(chrono::Local::now().format("%Y-%m-%d").to_string()));
    }
    let updated = set_fields(&text, &u).map_err(err)?;
    if updated == text {
        return Ok(json!({ "changed": false }));
    }
    let op = state.snapshots.write_file(&root, Path::new(&path), updated.as_bytes(), "Edit front matter").map_err(err)?;
    Ok(json!({ "changed": true, "operation": op.id, "text": updated }))
}

#[tauri::command]
pub fn create_page_cmd(state: St<'_>, site_id: String, title: String, section: Option<String>, archetype: Option<String>) -> Result<String, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::create_page(&root, &title, section.as_deref(), archetype.as_deref()).map_err(err)
}

#[tauri::command]
pub fn delete_page(state: St<'_>, site_id: String, path: String) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let full = crate::domain::paths::safe_join(&root, Path::new(&path)).map_err(err)?;
    // Snapshot before moving to Trash.
    let _ = state.snapshots.write_file(&root, Path::new(&path), &fs::read(&full).map_err(err)?, "Delete page").map_err(err)?;
    let trash = dirs::home_dir().ok_or("no home")?.join(".Trash");
    let name = full.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "page.md".into());
    let dest = trash.join(format!("{}-{}", chrono::Utc::now().timestamp(), name));
    if trash.exists() {
        fs::rename(&full, dest).map_err(err)?;
    } else {
        fs::remove_file(&full).map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
pub fn rename_page(state: St<'_>, site_id: String, path: String, new_path: String, add_alias: bool) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let from = crate::domain::paths::safe_join(&root, Path::new(&path)).map_err(err)?;
    let to = crate::domain::paths::safe_join(&root, Path::new(&new_path)).map_err(err)?;
    if to.exists() {
        return Err(format!("{} already exists", new_path));
    }
    let mut text = fs::read_to_string(&from).map_err(err)?;
    if add_alias {
        let old_slug = Path::new(&path).file_stem().and_then(|s| s.to_str()).unwrap_or("old").to_string();
        let aliases = vec![format!("/{old_slug}/")];
        let mut u = BTreeMap::new();
        u.insert("aliases".into(), FmValue::List(aliases));
        if let Ok(updated) = set_fields(&text, &u) { text = updated; }
    }
    if let Some(parent) = to.parent() { fs::create_dir_all(parent).map_err(err)?; }
    let op = state.snapshots.write_file(&root, Path::new(&new_path), text.as_bytes(), "Rename page").map_err(err)?;
    if from.exists() { fs::remove_file(&from).map_err(err)?; }
    let links = pages::find_backlinks(&root, &path).map_err(err)?;
    Ok(json!({ "operation": op.id, "linked_from": links }))
}

#[tauri::command]
pub fn batch_edit_cmd(state: St<'_>, site_id: String, paths: Vec<String>, draft: Option<bool>, add_tags: Vec<String>, remove_tags: Vec<String>) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::batch_edit(&root, &paths, draft, &add_tags, &remove_tags).map_err(err)
}

#[tauri::command]
pub fn custom_order_cmd(state: St<'_>, site_id: String, section: String, ordered: Vec<String>) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::set_custom_order(&root, &section, &ordered).map_err(err)
}

#[tauri::command]
pub fn outline_cmd(state: St<'_>, site_id: String, path: String) -> Result<Vec<pages::Heading>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let text = read_file(&root, &path)?;
    let body = crate::content::frontmatter::split_front_matter(&text).map(|fm| text[fm.end..].to_string()).unwrap_or(text);
    Ok(pages::outline(&body))
}

#[tauri::command]
pub fn site_completions_cmd(state: St<'_>, site_id: String) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let specs = pages::site_shortcode_specs(&root);
    let shortcodes: Vec<String> = specs.iter().map(|s| s.name.clone()).collect();
    let mut params = serde_json::Map::new();
    for spec in specs {
        if spec.params.is_empty() {
            continue;
        }
        let names: Vec<String> = spec
            .params
            .iter()
            .map(|p| if p.positional { format!("#{}", p.name) } else { p.name.clone() })
            .collect();
        params.insert(spec.name, json!(names));
    }
    Ok(json!({ "shortcodes": shortcodes, "params": params }))
}

#[tauri::command]
pub fn backlinks_cmd(state: St<'_>, site_id: String, path: String) -> Result<Vec<pages::Backlink>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::find_backlinks(&root, &path).map_err(err)
}

#[tauri::command]
pub fn taxonomy_values_cmd(state: St<'_>, site_id: String, kind: String) -> Result<Vec<String>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::existing_taxonomy_values(&root, &kind).map_err(err)
}

#[tauri::command]
pub fn taxonomy_variants_cmd(state: St<'_>, site_id: String) -> Result<Vec<(String, Vec<String>)>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::taxonomy_variants(&root).map_err(err)
}

#[tauri::command]
pub fn rename_taxonomy_cmd(state: St<'_>, site_id: String, kind: String, from: String, to: String) -> Result<Vec<String>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::rename_taxonomy(&root, &kind, &from, &to).map_err(err)
}

#[tauri::command]
pub fn page_versions(state: St<'_>, site_id: String, path: String) -> Result<Vec<Operation>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    Ok(state.snapshots.list_operations(&root).map_err(err)?.into_iter().filter(|op| op.changes.iter().any(|c| c.path == path)).collect())
}

#[tauri::command]
pub fn restore_version(state: St<'_>, site_id: String, op_id: String, path: String) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let ops = state.snapshots.list_operations(&root).map_err(err)?;
    let op = ops.into_iter().find(|o| o.id == op_id).ok_or("operation not found")?;
    let change = op.changes.iter().find(|c| c.path == path).ok_or("file not in operation")?;
    let before = match &change.before {
        Some(rel) => fs::read(state.snapshots.operations_dir(&root).join(&op.id).join(rel)).map_err(err)?,
        None => Vec::new(),
    };
    state.snapshots.write_file(&root, Path::new(&path), &before, "Restore version").map_err(err)?;
    Ok(())
}

// ---------- Media ----------

#[tauri::command]
pub fn list_media(state: St<'_>, site_id: String) -> Result<Vec<media::MediaItem>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    media::scan_media(&root).map_err(err)
}

#[tauri::command]
pub fn add_media_cmd(state: St<'_>, site_id: String, source: String, rel_dir: String) -> Result<String, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    media::add_media_file(&root, Path::new(&source), &rel_dir).map_err(err)
}

/// Files dropped from Finder: `page_path` = Some(page) inserts into that page's media
/// location and returns Markdown to insert; None imports into the media library.
#[tauri::command]
pub fn import_media_cmd(state: St<'_>, site_id: String, paths: Vec<String>, page_path: Option<String>) -> Result<Vec<media::ImportedMedia>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let sources: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    media::import_dropped(&root, &sources, page_path.as_deref()).map_err(err)
}

#[tauri::command]
pub fn rename_media_cmd(state: St<'_>, site_id: String, from: String, new_name: String) -> Result<Vec<String>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    media::rename_media(&root, &from, &new_name).map_err(err)
}

#[tauri::command]
pub fn trash_media(state: St<'_>, site_id: String, path: String) -> Result<Vec<String>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let users = media::pages_using_media(&root, &path).map_err(err)?;
    let full = crate::domain::paths::safe_join(&root, Path::new(&path)).map_err(err)?;
    if full.exists() { fs::remove_file(&full).map_err(err)?; }
    Ok(users)
}

#[tauri::command]
pub fn move_media(state: St<'_>, site_id: String, from: String, dest_dir: String) -> Result<String, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let src = crate::domain::paths::safe_join(&root, Path::new(&from)).map_err(err)?;
    let dest = crate::domain::paths::safe_join(&root, Path::new(&dest_dir)).map_err(err)?;
    fs::create_dir_all(&dest).map_err(err)?;
    let target = dest.join(src.file_name().ok_or("bad name")?);
    fs::rename(&src, &target).map_err(err)?;
    Ok(target.strip_prefix(&root).unwrap_or(&target).to_string_lossy().to_string())
}

// ---------- Config ----------

#[tauri::command]
pub fn get_config(state: St<'_>, site_id: String) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let doc = edit::load_config(&root).map_err(err)?;
    Ok(json!({ "doc": doc, "sections": edit::sections(&doc) }))
}

#[tauri::command]
pub fn preview_config(state: St<'_>, site_id: String, updates: BTreeMap<String, String>) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let doc = edit::load_config(&root).map_err(err)?;
    let after = edit::apply_fields(&doc, &updates).map_err(err)?;
    Ok(json!({ "raw": after, "diff": edit::diff_lines(&doc.raw, &after) }))
}

#[tauri::command]
pub fn save_config_cmd(state: St<'_>, site_id: String, expected_raw: String, new_raw: String) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    edit::save_config(&root, &expected_raw, &new_raw).map_err(err)
}

// ---------- History ----------

#[tauri::command]
pub fn list_history(state: St<'_>, site_id: String) -> Result<Vec<Operation>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    state.snapshots.list_operations(&root).map_err(err)
}

#[tauri::command]
pub fn undo_file(state: St<'_>, site_id: String, op_id: String, path: String) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    state.snapshots.undo_file(&root, &op_id, &path).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn restore_operation(state: St<'_>, site_id: String, op_id: String) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    state.snapshots.restore(&root, &op_id).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn set_snapshot_settings(state: St<'_>, site_id: String, settings: SnapshotSettings) -> Result<(), String> {
    state.update_site_settings(&site_id, |s| s.snapshot = settings);
    Ok(())
}

// ---------- Theme / Template Preview ----------

#[tauri::command]
pub fn list_themes_cmd(state: St<'_>, site_id: String) -> Result<Vec<theme::ThemeInfo>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    Ok(theme::list_themes(&root))
}

#[tauri::command]
pub fn new_theme_cmd(state: St<'_>, site_id: String, name: String, include_placeholder: bool, set_active: bool) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    theme::new_blank_theme(&root, &name, include_placeholder, set_active).map_err(err)
}

#[tauri::command]
pub fn template_tree_cmd(state: St<'_>, site_id: String) -> Result<Vec<theme::TemplateFile>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    Ok(theme::template_tree(&root))
}

#[tauri::command]
pub async fn template_preview_info(state: St<'_>, site_id: String, layout: String, page_path: Option<String>) -> Result<Value, String> {
    let state_ref = state.inner();
    let server = state_ref.servers.state(&site_id).await;
    let (origin, running) = match &server {
        ServerState::Running { url, .. } => (url.clone(), true),
        ServerState::ObservingExternal { port, .. } => (format!("http://localhost:{port}/"), true),
        _ => ("http://localhost:1313".to_string(), false),
    };
    let fallback = theme::preview_falls_back_to_home(&layout);
    Ok(json!({
        "running": running, "origin": origin,
        "use_home": fallback,
        "page": if fallback { None } else { page_path },
    }))
}

// ---------- Check ----------

#[tauri::command]
pub fn run_check_cmd(state: St<'_>, site_id: String, force: Option<bool>) -> Result<CheckReport, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let force = force.unwrap_or(false);
    if !force {
        if let Ok(cache) = state.check_cache.lock() {
            if let Some((at, report)) = cache.get(&site_id) {
                if at.elapsed().as_secs() < 60 {
                    return Ok(report.clone());
                }
            }
        }
    }
    let build = state.site_settings(&site_id).build;
    let _ = crate::hugo::install::ensure_sass_for_site(&root);
    let report = run_check(&root, &build).map_err(err)?;
    if let Ok(mut cache) = state.check_cache.lock() {
        cache.insert(site_id.clone(), (std::time::Instant::now(), report.clone()));
    }
    Ok(report)
}

#[tauri::command]
pub fn fix_preview_cmd(state: St<'_>, site_id: String, fix_id: String, ctx: FixContext) -> Result<crate::check::fixes::FixPreview, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    preview_fix(&root, &fix_id, &ctx).map_err(err)
}

#[tauri::command]
pub fn fix_apply_cmd(state: St<'_>, site_id: String, fix_id: String, ctx: FixContext) -> Result<crate::check::fixes::FixPreview, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    apply_fix(&root, &fix_id, &ctx).map_err(err)
}

#[tauri::command]
pub fn copy_diagnostics_cmd(state: St<'_>) -> String {
    diagnostics::build_report(&state)
}

// ---------- Publish ----------

#[tauri::command]
pub fn get_publish_targets(state: St<'_>, site_id: String) -> Vec<PublishTarget> {
    state.site_settings(&site_id).targets
}

#[tauri::command]
pub fn add_target(state: St<'_>, site_id: String, target: PublishTarget) -> Result<(), String> {
    state.update_site_settings(&site_id, |s| s.targets.push(target));
    Ok(())
}

#[tauri::command]
pub fn update_target(state: St<'_>, site_id: String, target: PublishTarget) -> Result<(), String> {
    state.update_site_settings(&site_id, |s| {
        if let Some(t) = s.targets.iter_mut().find(|t| t.id == target.id) { *t = target; }
    });
    Ok(())
}

#[tauri::command]
pub fn remove_target(state: St<'_>, site_id: String, target_id: String) -> Result<(), String> {
    state.update_site_settings(&site_id, |s| s.targets.retain(|t| t.id != target_id));
    if let Some(root) = state.site_root(&site_id) {
        let _ = fs::remove_file(manifest::manifest_path(&root, &target_id));
    }
    Ok(())
}

/// Set a GitHub Pages target up without publishing: git init/origin, .gitignore, baseURL,
/// the managed workflow file, and GitHub Pages switched on when signed in. Returns what
/// was changed so the UI can show it.
#[tauri::command]
pub fn github_prepare_target(state: St<'_>, site_id: String, target_id: String) -> Result<Vec<String>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let settings = state.site_settings(&site_id);
    let target = settings.targets.iter().find(|t| t.id == target_id).ok_or("target not found")?.clone();
    let TargetKind::GitHubPages(g) = &target.kind else { return Err("not a GitHub Pages target".into()) };
    let token = github::load_github_token().map_err(err)?;
    github::prepare_github_target(&root, g, token.as_deref()).map_err(err)
}

#[tauri::command]
pub fn test_target_connection(target: PublishTarget, password: Option<String>) -> Result<String, String> {
    match &target.kind {
        TargetKind::Host(h) => sftp::test_connection(h, password.as_deref(), None).map_err(err),
        TargetKind::GitHubPages(g) => {
            let token = github::load_github_token().map_err(err)?.ok_or("not signed in to GitHub")?;
            github::github_api("GET", &format!("/repos/{}", g.repo), &token).map_err(err)?;
            Ok(format!("Connected to {}", g.repo))
        }
    }
}

fn publish_one(state: &AppState, site_id: &str, target_id: &str, password: Option<String>) -> Result<Value, String> {
    let root = state.site_root(site_id).ok_or("site not found")?;
    let settings = state.site_settings(site_id);
    let target = settings.targets.iter().find(|t| t.id == target_id).ok_or("target not found")?.clone();
    // Step 1: Check (error blocks publish).
    let _ = crate::hugo::install::ensure_sass_for_site(&root);
    let report = run_check(&root, &settings.build).map_err(err)?;
    if report.findings.iter().any(|f| f.severity == crate::check::health::Severity::Error) {
        return Ok(json!({ "stage": "check", "blocked": true, "report": report }));
    }
    match &target.kind {
        TargetKind::GitHubPages(g) => {
            let token = github::load_github_token().map_err(err)?;
            // Prepare first: git init/origin, .gitignore, baseURL, the managed workflow and
            // Pages itself. Without it the Actions strategy pushed a repo with no workflow.
            let result = github::prepare_and_publish_github_pages(&root, g, token.as_deref()).map_err(err)?;
            Ok(json!({ "stage": "done", "result": result }))
        }
        TargetKind::Host(h) => {
            let build_dir = root.join(".hugokit").join(format!("build-{target_id}"));
            let mut opts = settings.build.clone();
            if let Some(url) = &h.public_url { opts.base_url = Some(url.clone()); }
            opts.destination = Some(build_dir.strip_prefix(&root).unwrap_or(&build_dir).to_string_lossy().to_string());
            let args = crate::hugo::command::build_args(&opts).map_err(err)?;
            let hugo = detect::detect_hugo().ok_or("Hugo not found")?;
            let out = SysCommand::new(&hugo.path)
                .current_dir(&root)
                .args(&args)
                .env("PATH", crate::hugo::command::path_with_hugo_dir(&hugo.path))
                .output()
                .map_err(err)?;
            if !out.status.success() {
                return Err(format!("Hugo build failed: {}", String::from_utf8_lossy(&out.stderr)));
            }
            let transport = sftp::SystemTransport { target: h.clone(), password, key_path: None };
            let mut m = sftp::load_target_manifest(&root, target_id);
            let summary = sftp::publish_with_transport(&transport, &mut m, h, &build_dir).map_err(err)?;
            sftp::persist_manifest(&root, target_id, &m).map_err(err)?;
            Ok(json!({ "stage": "done", "summary": summary }))
        }
    }
}

/// Run one publish, record status on the target and raise a native notification.
fn publish_and_record(state: &AppState, site_id: &str, target: &PublishTarget, password: Option<String>) -> Result<Value, String> {
    let res = publish_one(state, site_id, &target.id, password);
    let label = format!("{} ({})", target.display_name(), platform::target_label(&target.kind));
    let blocked = matches!(&res, Ok(v) if v.get("blocked").and_then(Value::as_bool).unwrap_or(false));
    let cancelled = matches!(&res, Err(e) if e.contains("Publish cancelled"));
    let ok = res.is_ok() && !blocked && !cancelled;
    let summary = match &res {
        Err(_) if cancelled => "Cancelled".to_string(),
        Err(e) => format!("Failed: {}", e.chars().take(160).collect::<String>()),
        _ if blocked => "Blocked by site check".to_string(),
        Ok(v) => match v.get("summary") {
            Some(s) if !s.is_null() => format!("Uploaded {} file(s)", s.get("uploaded").and_then(Value::as_u64).unwrap_or(0)),
            _ => "Published".to_string(),
        },
    };
    state.update_site_settings(site_id, |s| {
        if let Some(t) = s.targets.iter_mut().find(|t| t.id == target.id) {
            t.last_status = Some(summary.clone());
            if ok {
                t.last_published_at = Some(chrono::Utc::now().to_rfc3339());
            }
        }
    });
    platform::notify_publish(state, ok, &label, &summary);
    res
}

#[tauri::command]
pub fn publish_target_cmd(state: St<'_>, site_id: String, target_id: String, password: Option<String>) -> Result<Value, String> {
    let target = state
        .site_settings(&site_id)
        .targets
        .iter()
        .find(|t| t.id == target_id)
        .cloned()
        .ok_or("target not found")?;
    crate::publish::cancel::begin();
    publish_and_record(&state, &site_id, &target, password)
}

/// Cancel any in-flight publish: raise the flag and terminate running upload children.
#[tauri::command]
pub fn cancel_publish_cmd() -> Value {
    crate::publish::cancel::cancel();
    json!({ "cancelled": true })
}

#[tauri::command]
pub fn plan_changes_cmd(state: St<'_>, site_id: String, target_id: String, build_dir: Option<String>) -> Result<Vec<manifest::Change>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let settings = state.site_settings(&site_id);
    let target = settings.targets.iter().find(|t| t.id == target_id).ok_or("target not found")?;
    let build = PathBuf::from(build_dir.unwrap_or_else(|| root.join(".hugokit").join("check").to_string_lossy().to_string()));
    match &target.kind {
        TargetKind::Host(h) => sftp::changes_for(&root, &target_id, h, &build).map_err(err),
        TargetKind::GitHubPages(_) => {
            // Source changes since last commit.
            let out = SysCommand::new("git").current_dir(&root).args(["status", "--porcelain"]).output().map_err(err)?;
            Ok(String::from_utf8_lossy(&out.stdout).lines().map(|l| manifest::Change {
                path: l.get(3..).unwrap_or(l).to_string(),
                action: manifest::ChangeAction::Add,
                size: 0,
            }).collect())
        }
    }
}

#[tauri::command]
pub async fn publish_all_cmd(state: St<'_>, site_id: String) -> Result<Value, String> {
    let app_state = state.inner().clone();
    let targets = active_targets(&app_state.site_settings(&site_id).targets);
    if targets.is_empty() {
        return Ok(json!({ "targets": [] }));
    }
    crate::publish::cancel::begin();
    let results = tauri::async_runtime::spawn_blocking(move || {
        std::thread::scope(|scope| {
            let handles: Vec<_> = targets
                .iter()
                .map(|t| {
                    let st: &AppState = &app_state;
                    let sid = site_id.as_str();
                    scope.spawn(move || {
                        let r = publish_and_record(st, sid, t, None);
                        (t.id.clone(), r)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| match h.join() {
                    Ok((id, Ok(v))) => json!({ "target": id, "ok": true, "result": v }),
                    Ok((id, Err(e))) => json!({ "target": id, "ok": false, "error": e }),
                    Err(_) => json!({ "target": "unknown", "ok": false, "error": "publish thread panicked" }),
                })
                .collect::<Vec<Value>>()
        })
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(json!({ "targets": results }))
}

#[tauri::command]
pub fn check_live_cmd(url: String) -> Option<bool> {
    github::check_live(&url)
}

/// Save (or clear) the GitHub OAuth App client id the device flow runs under. GitHub only
/// issues device codes to registered OAuth Apps, so this is the user's own app id.
#[tauri::command]
pub fn github_set_client_id(state: St<'_>, client_id: String) -> Result<(), String> {
    let cleaned = client_id.trim().to_string();
    if let Ok(mut p) = state.persisted.lock() {
        p.app.github_client_id = if cleaned.is_empty() { None } else { Some(cleaned) };
    }
    state.save();
    Ok(())
}

fn github_client_id(state: &AppState) -> Result<String, String> {
    github::client_id_from(state.app_settings().github_client_id.as_deref()).map_err(err)
}

#[tauri::command]
pub fn github_start_auth(state: St<'_>) -> Result<github::DeviceCode, String> {
    let cid = github_client_id(&state)?;
    github::start_device_flow_with(&cid).map_err(err)
}

#[tauri::command]
pub fn github_poll_auth(state: St<'_>, device_code: String, user_code: String, verification_uri: String, interval: u64, expires_in: u64) -> Result<bool, String> {
    let cid = github_client_id(&state)?;
    let d = github::DeviceCode { device_code, user_code, verification_uri, interval, expires_in };
    Ok(github::poll_and_store_with(&cid, &d).map_err(err)?.is_some())
}

#[tauri::command]
pub fn github_account_status(state: St<'_>) -> Result<Value, String> {
    let token = github::load_github_token().map_err(err)?;
    let client_id_set = github::client_id_from(state.app_settings().github_client_id.as_deref()).is_ok();
    match token {
        Some(tok) => match github::signed_in_account(&tok) {
            Ok(acct) => Ok(json!({ "signed_in": true, "login": acct.login, "name": acct.name, "client_id_set": client_id_set })),
            // Keep the token and report the lookup failure separately: a network blip must not
            // look like a signed-out account.
            Err(e) => Ok(json!({ "signed_in": true, "login": Value::Null, "name": Value::Null, "client_id_set": client_id_set, "account_error": e.to_string() })),
        },
        None => {
            // No token yet: an SSH key registered with GitHub still lets publish push over
            // SSH (`git@github.com:…`). Report it so Settings can say so.
            let ssh = github::detect_github_ssh_identity();
            Ok(json!({
                "signed_in": false, "login": Value::Null, "name": Value::Null, "client_id_set": client_id_set,
                "ssh": ssh.map(|i| json!({ "login": i.login, "key_path": i.key_path })),
            }))
        }
    }
}

#[tauri::command]
pub fn github_disconnect() -> Result<(), String> {
    github::keychain_delete(github::KEYCHAIN_ACCOUNT).map_err(err)
}

/// Sign in with a personal access token instead of registering an OAuth App. The token is
/// checked against GitHub (`GET /user`) before it replaces anything in the Keychain, so a
/// bad paste leaves the previous state untouched and reports GitHub's own reason.
#[tauri::command]
pub fn github_sign_in_with_token(token: String) -> Result<Value, String> {
    let acct = github::verify_personal_token(&token).map_err(err)?;
    github::store_github_token(token.trim()).map_err(err)?;
    Ok(json!({ "signed_in": true, "login": acct.login, "name": acct.name }))
}

// ---------- Settings / misc ----------

#[tauri::command]
pub fn get_settings(state: St<'_>) -> AppSettings {
    state.app_settings()
}

#[tauri::command]
pub fn update_settings(app: tauri::AppHandle, state: St<'_>, settings: AppSettings) {
    let show_menu_bar = settings.show_menu_bar_icon;
    if let Ok(mut p) = state.persisted.lock() {
        p.app = settings;
    }
    state.save();
    platform::apply_menu_bar_setting(&app, show_menu_bar);
}

#[tauri::command]
pub fn open_in_default_editor(state: St<'_>, site_id: String, path: String) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let full = crate::domain::paths::safe_join(&root, Path::new(&path)).map_err(err)?;
    SysCommand::new("/usr/bin/open").arg("-t").arg(full).status().map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn reveal_in_finder(state: St<'_>, site_id: String, path: Option<String>) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let target = match path { Some(p) => root.join(p), None => root };
    SysCommand::new("/usr/bin/open").arg("-R").arg(target).status().map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    SysCommand::new("/usr/bin/open").arg(url).status().map_err(err)?;
    Ok(())
}

#[tauri::command]
pub fn clean_public(state: St<'_>, site_id: String) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let public = root.join("public");
    if public.exists() { fs::remove_dir_all(public).map_err(err)?; }
    Ok(())
}

#[tauri::command]
pub fn clear_hugo_cache() -> Result<String, String> {
    let hugo = detect::detect_hugo().ok_or("Hugo not found")?;
    let out = SysCommand::new(&hugo.path).args(["mod", "clean", "--all"]).output().map_err(err)?;
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[tauri::command]
pub fn reference_search(query: Option<String>) -> Vec<reference::ReferenceEntry> {
    reference::search_entries(query.as_deref().unwrap_or(""))
}

#[tauri::command]
pub fn site_overview(state: St<'_>, site_id: String) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let pages = pages::scan_pages(&root).map_err(err)?;
    let drafts = pages.iter().filter(|p| p.draft).count();
    let mut recent: Vec<&pages::Page> = pages.iter().collect();
    recent.sort_by_key(|p| -p.modified);
    let recent: Vec<&pages::Page> = recent.into_iter().take(5).collect();
    let git_changed = SysCommand::new("git")
        .current_dir(&root)
        .args(["status", "--porcelain"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().count())
        .unwrap_or(0);
    Ok(json!({ "pages": pages.len(), "drafts": drafts, "recent": recent, "git_changed": git_changed }))
}

#[tauri::command]
pub async fn on_app_open(state: St<'_>) -> Result<Value, String> {
    let added = state.registry.lock().map_err(err)?.rescan().unwrap_or_default();
    let restore = state.app_settings().restart_servers_on_open;
    let mut restarted = Vec::new();
    if restore {
        let running = {
            let p = state.persisted.lock().map_err(err)?;
            p.running_sites.clone()
        };
        for id in running {
            if let Some(root) = state.site_root(&id) {
                let opts = state.site_settings(&id).server;
                if state.servers.start(&id, &root, opts).await.is_ok() {
                    restarted.push(id);
                }
            }
        }
    }
    let crash_report = state.persisted.lock().ok().and_then(|p| p.crash_report.clone());
    Ok(json!({ "added": added, "restarted": restarted, "crash_report": crash_report }))
}

#[tauri::command]
pub fn clear_crash_report_cmd(state: St<'_>) -> Result<(), String> {
    if let Ok(mut p) = state.persisted.lock() {
        p.crash_report = None;
    }
    state.save();
    Ok(())
}

#[tauri::command]
pub fn open_notification_settings_cmd() -> Result<(), String> {
    platform::open_notification_settings()
}

/// macOS does not expose banner permission per-app to CLI tools; we always degrade gracefully to
/// osascript and tell the UI what to expect.
#[tauri::command]
pub fn notification_permission_status() -> Value {
    json!({
        "status": "osascript",
        "hint": "Notifications are posted through macOS Notification Center (osascript). If banners do not appear, allow notifications for Script Editor or HugoKit RS in System Settings › Notifications.",
        "can_open_settings": true
    })
}

#[tauri::command]
pub fn mark_running_sites(state: St<'_>, ids: Vec<String>) -> Result<(), String> {
    if let Ok(mut p) = state.persisted.lock() {
        p.running_sites = ids;
    }
    state.save();
    Ok(())
}

// ---------- URL scheme ----------

async fn execute_url_action(state: &AppState, action: UrlAction) -> Result<String, String> {
    match action {
        UrlAction::Open => Ok("open".into()),
        UrlAction::StopAll => {
            state.servers.stop_all().await;
            Ok("stopped all servers".into())
        }
        UrlAction::Start(site_id) => start_from_url(state, &site_id).await,
        UrlAction::Stop(site_id) => {
            state.servers.stop(&site_id).await.map_err(err)?;
            Ok(format!("stopped {site_id}"))
        }
        UrlAction::Restart(site_id) => {
            let _ = state.servers.stop(&site_id).await;
            start_from_url(state, &site_id).await.map(|_| format!("restarted {site_id}"))
        }
        UrlAction::Check(site_id) => {
            let root = state.site_root(&site_id).ok_or("site not found")?;
            let opts = state.site_settings(&site_id).build;
            let report = run_check(&root, &opts).map_err(err)?;
            Ok(format!("check score: {}", report.score.map(|s| s.to_string()).unwrap_or_else(|| "n/a".into())))
        }
    }
}

async fn start_from_url(state: &AppState, site_id: &str) -> Result<String, String> {
    let root = state.site_root(site_id).ok_or("site not found")?;
    let opts = state.site_settings(site_id).server;
    let result = state.servers.start(site_id, &root, opts).await.map_err(err)?;
    if let ServerState::Running { port, .. } = &result {
        platform::notify_event(
            state,
            NotifyEvent::ServerStarted,
            "HugoKit RS",
            &format!("{} is running at http://localhost:{port}/", site_display_name(state, site_id)),
        );
    }
    Ok(format!("started {site_id}"))
}

#[tauri::command]
pub async fn handle_url_scheme(state: St<'_>, url: String) -> Result<String, String> {
    let action = urlscheme::parse(&url).ok_or("unsupported hugokit-rs URL")?;
    execute_url_action(&state, action).await
}

#[tauri::command]
pub async fn run_pending_url_actions(state: St<'_>) -> Result<Vec<String>, String> {
    let actions: Vec<UrlAction> = {
        let mut q = state.pending_url_actions.lock().map_err(err)?;
        std::mem::take(&mut *q)
    };
    let mut out = Vec::new();
    for a in actions {
        if let Ok(msg) = execute_url_action(&state, a).await {
            out.push(msg);
        }
    }
    Ok(out)
}

// ---------- Updates ----------

#[tauri::command]
pub fn check_for_update_cmd() -> Result<update::UpdateInfo, String> {
    update::check_update(env!("CARGO_PKG_VERSION")).map_err(err)
}

#[tauri::command]
pub fn download_update_cmd(url: String) -> Result<String, String> {
    let dir = crate::domain::paths::app_support_dir().join("updates");
    let path = update::download_update(&url, &dir).map_err(err)?;
    let _ = SysCommand::new("/usr/bin/open").arg(&path).status();
    Ok(path.to_string_lossy().to_string())
}

/// Written by the webview after it finishes booting (or hits a fatal error). Used by smoke tests
/// and headless verification to prove the UI actually loaded and reached the backend.
#[tauri::command]
pub fn ui_heartbeat(info: String) {
    let path = crate::domain::paths::app_support_dir().join("ui-heartbeat.txt");
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(path, format!("{}\n{info}\n", chrono::Utc::now().to_rfc3339()));
}

// ---------- Page actions: copy / translate / archetype / album ----------

#[tauri::command]
pub fn copy_page_cmd(state: St<'_>, site_id: String, path: String) -> Result<String, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::copy_page(&root, &path).map_err(err)
}

#[tauri::command]
pub fn translate_page_cmd(state: St<'_>, site_id: String, path: String, lang: String) -> Result<String, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::translate_page(&root, &path, &lang).map_err(err)
}

#[tauri::command]
pub fn save_archetype_cmd(state: St<'_>, site_id: String, path: String, name: String) -> Result<String, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::save_as_archetype(&root, &path, &name).map_err(err)
}

#[tauri::command]
pub fn new_album_cmd(state: St<'_>, site_id: String, name: String) -> Result<String, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    pages::new_album(&root, &name).map_err(err)
}

// ---------- LAN preview QR ----------

/// Returns both the loopback URL and, when the server is bound to 0.0.0.0, the LAN URL with an
/// inline SVG QR code so a phone on the same network can open the preview.
#[tauri::command]
pub async fn server_qr_cmd(state: St<'_>, site_id: String) -> Result<Value, String> {
    let settings = state.site_settings(&site_id);
    let current = state.servers.state(&site_id).await;
    let (port, url) = match &current {
        ServerState::Running { port, url, .. } => (*port, url.clone()),
        ServerState::ObservingExternal { port, .. } => (*port, format!("http://localhost:{port}/")),
        _ => (settings.server.port, format!("http://localhost:{}/", settings.server.port)),
    };
    let lan_ip = if settings.server.bind_all { crate::app::qr::lan_ip() } else { None };
    let lan_url = lan_ip.as_ref().map(|ip| format!("http://{ip}:{port}/"));
    let target = lan_url.clone().unwrap_or_else(|| url.clone());
    let svg = crate::app::qr::qr_svg(&target).map_err(err)?;
    Ok(json!({
        "port": port,
        "url": url,
        "bind_all": settings.server.bind_all,
        "lan_url": lan_url,
        "qr_target": target,
        "svg": svg,
    }))
}

/// Open a media file in macOS Quick Look (`qlmanage -p`), matching Space in HugoKit's media grid.
#[tauri::command]
pub fn quick_look_media(state: St<'_>, site_id: String, path: String) -> Result<(), String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let full = crate::domain::paths::safe_join(&root, Path::new(&path)).map_err(err)?;
    if !full.exists() { return Err(format!("{path} not found")); }
    SysCommand::new("/usr/bin/qlmanage")
        .args(["-p", full.to_str().unwrap_or("")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(err)?;
    Ok(())
}

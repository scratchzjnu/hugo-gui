use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as SysCommand;
use std::sync::Arc;

use serde_json::{json, Value};
use tauri::State;

use crate::app::credentials;
use crate::app::diagnostics;
use crate::app::git as gitops;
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
use crate::publish::github::{self, GitHubStrategy};
use crate::publish::local_dir;
use crate::publish::manifest;
use crate::publish::sftp;
use crate::publish::{PublishTarget, SourcePushSettings, TargetKind};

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
    // Clone out of the registry lock first: site_settings() looks the site root up through the
    // same mutex, so holding the guard across the loop would deadlock the whole app.
    let (sites, watched): (Vec<crate::domain::site::SiteRecord>, Vec<String>) = {
        let reg = state.registry.lock().map_err(err)?;
        (reg.data.sites.clone(), reg.data.watched_folders.clone())
    };
    let mut out = Vec::new();
    for s in &sites {
        let v = site::validate_site(Path::new(&s.path));
        let pages = crate::content::pages::scan_pages(Path::new(&s.path)).unwrap_or_default();
        let page_count = pages.len();
        let drafts = pages.iter().filter(|x| x.draft).count();
        let settings = state.site_settings(&s.id);
        out.push(json!({
            "record": s, "valid": v.valid, "warning": v.warning,
            "pages": page_count, "drafts": drafts,
            "active_targets": settings.targets.len(),
        }));
    }
    Ok(json!({ "sites": out, "watched_folders": watched }))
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

/// Admit a site root to the asset-protocol scope (ADR-0009) before its thumbnails load.
#[tauri::command]
pub fn allow_media_scope(app: tauri::AppHandle, state: St<'_>, site_id: String) -> Result<(), String> {
    use tauri::Manager;
    let root = state.site_root(&site_id).ok_or("site not found")?;
    app.asset_protocol_scope().allow_directory(&root, true).map_err(err)?;
    Ok(())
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

/// Pages that reference a media file (USED BY in the media detail panel).
#[tauri::command]
pub fn media_usage(state: St<'_>, site_id: String, path: String) -> Result<Vec<media::MediaUsage>, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    media::media_usage_details(&root, &path).map_err(err)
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
pub fn git_detect() -> gitops::GitInfo {
    gitops::detect_git()
}

fn site_git_auth_for(root: &Path, site_id: &str, source: &SourcePushSettings) -> gitops::GitAuth {
    let token = credentials::get_secret(root, &credentials::account_site_token(site_id)).ok().flatten().filter(|s| !s.trim().is_empty());
    let passphrase = credentials::get_secret(root, &credentials::account_site_passphrase(site_id)).ok().flatten().filter(|s| !s.trim().is_empty());
    let key_path = source.ssh_key_path.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from);
    match (key_path, token) {
        // Priority (ADR-0005): site SSH key > site PAT > system credential.
        (Some(k), _) => gitops::GitAuth { token: None, key_path: Some(k), passphrase },
        (None, Some(t)) => gitops::GitAuth { token: Some(t), key_path: None, passphrase: None },
        (None, None) => gitops::GitAuth::default(),
    }
}

fn github_token_for(root: &Path, site_id: &str) -> Result<Option<String>, String> {
    if let Some(t) = credentials::get_secret(root, &credentials::account_site_token(site_id)).map_err(err)? {
        if !t.trim().is_empty() {
            return Ok(Some(t));
        }
    }
    github::load_github_token().map_err(err)
}

fn source_push_status_value(state: &AppState, site_id: &str) -> Value {
    let root = state.site_root(site_id).unwrap_or_default();
    let sp = state.site_settings(site_id).source_push;
    let (repo, branch) = if root.is_dir() { gitops::resolve_repo_branch(&root, &sp.repo, &sp.branch) } else { (sp.repo.clone(), sp.branch.clone()) };
    let token_loc = credentials::secret_location(&root, &credentials::account_site_token(site_id));
    let pass_loc = credentials::secret_location(&root, &credentials::account_site_passphrase(site_id));
    json!({
        "settings": sp,
        "git": gitops::detect_git(),
        "resolved_repo": repo,
        "resolved_branch": branch,
        "token_saved": token_loc.is_some(),
        "token_location": token_loc,
        "passphrase_saved": pass_loc.is_some(),
        "passphrase_location": pass_loc,
    })
}

#[tauri::command]
pub fn source_push_status(state: St<'_>, site_id: String) -> Value {
    source_push_status_value(&state, &site_id)
}

/// Save the site-level source-push settings; optional token/passphrase go to the credential
/// store (vault by default, Keychain when `use_keychain`).
#[tauri::command]
pub fn save_source_push(state: St<'_>, site_id: String, settings: SourcePushSettings, token: Option<String>, passphrase: Option<String>, use_keychain: Option<bool>) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let mut s = settings;
    s.repo = s.repo.trim().to_string();
    s.branch = s.branch.trim().to_string();
    if s.ssh_key_path.as_deref().map(|v| v.trim().is_empty()).unwrap_or(false) { s.ssh_key_path = None; }
    state.update_site_settings(&site_id, |x| x.source_push = s.clone());
    let kc = use_keychain.unwrap_or(false);
    if let Some(t) = token.filter(|t| !t.trim().is_empty()) {
        credentials::set_secret(&root, &credentials::account_site_token(&site_id), t.trim(), kc).map_err(err)?;
    }
    if let Some(p) = passphrase.filter(|p| !p.is_empty()) {
        credentials::set_secret(&root, &credentials::account_site_passphrase(&site_id), &p, kc).map_err(err)?;
    }
    Ok(source_push_status_value(&state, &site_id))
}

/// Pre-save diagnostic: `git ls-remote` against the repository using the credentials that
/// would be used for a push. Never blocks saving; failures come back as ok=false + guidance.
#[tauri::command]
pub fn diagnose_source_push(state: St<'_>, site_id: String, repo: Option<String>, branch: Option<String>, ssh_key_path: Option<String>, token: Option<String>, passphrase: Option<String>) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let stored = state.site_settings(&site_id).source_push;
    let eff = SourcePushSettings {
        enabled: stored.enabled,
        repo: repo.unwrap_or_else(|| stored.repo.clone()),
        branch: branch.unwrap_or_else(|| stored.branch.clone()),
        ssh_key_path: ssh_key_path.or_else(|| stored.ssh_key_path.clone()),
    };
    let stored_auth = site_git_auth_for(&root, &site_id, &stored);
    let key_path = eff.ssh_key_path.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from);
    let auth = match key_path {
        Some(k) => gitops::GitAuth { token: None, key_path: Some(k), passphrase: passphrase.filter(|p| !p.is_empty()).or(stored_auth.passphrase) },
        None => gitops::GitAuth {
            token: token.filter(|t| !t.trim().is_empty()).map(|t| t.trim().to_string()).or(stored_auth.token),
            key_path: None,
            passphrase: None,
        },
    };
    let d = gitops::diagnose(&root, &eff.repo, &eff.branch, &auth);
    Ok(json!(d))
}

#[tauri::command]
pub fn credential_status(state: St<'_>, site_id: String, target_id: String) -> Value {
    let root = state.site_root(&site_id).unwrap_or_default();
    let pw = credentials::secret_location(&root, &credentials::account_host_password(&target_id));
    let pp = credentials::secret_location(&root, &credentials::account_host_passphrase(&target_id));
    json!({ "password_saved": pw.is_some(), "password_location": pw, "passphrase_saved": pp.is_some(), "passphrase_location": pp })
}

/// Store host password / key passphrase for a target in the site credential vault (or Keychain).
#[tauri::command]
pub fn save_target_credentials(state: St<'_>, site_id: String, target_id: String, password: Option<String>, passphrase: Option<String>, use_keychain: Option<bool>) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let kc = use_keychain.unwrap_or(false);
    if let Some(pw) = password.filter(|s| !s.is_empty()) {
        credentials::set_secret(&root, &credentials::account_host_password(&target_id), &pw, kc).map_err(err)?;
    }
    if let Some(pp) = passphrase.filter(|s| !s.is_empty()) {
        credentials::set_secret(&root, &credentials::account_host_passphrase(&target_id), &pp, kc).map_err(err)?;
    }
    let pw = credentials::secret_location(&root, &credentials::account_host_password(&target_id));
    let pp = credentials::secret_location(&root, &credentials::account_host_passphrase(&target_id));
    Ok(json!({ "password_saved": pw.is_some(), "password_location": pw, "passphrase_saved": pp.is_some(), "passphrase_location": pp }))
}

#[tauri::command]
pub fn test_target_connection(state: St<'_>, site_id: Option<String>, target: PublishTarget, password: Option<String>) -> Result<String, String> {
    let root = site_id.as_deref().and_then(|id| state.site_root(id));
    match &target.kind {
        TargetKind::Host(h) => {
            if h.uses_key() {
                let key = PathBuf::from(h.ssh_key_path.clone().unwrap_or_default());
                return sftp::test_connection(h, None, Some(&key)).map_err(err);
            }
            let mut pw = password.filter(|p| !p.is_empty());
            if pw.is_none() {
                if let Some(r) = &root {
                    pw = credentials::get_secret(r, &credentials::account_host_password(&target.id)).map_err(err)?.filter(|p| !p.is_empty());
                }
            }
            sftp::test_connection(h, pw.as_deref(), None).map_err(err)
        }
        TargetKind::GitHubPages(g) => {
            let token = match &root {
                Some(r) => github_token_for(r, site_id.as_deref().unwrap_or(""))?.ok_or("not signed in to GitHub")?,
                None => github::load_github_token().map_err(err)?.ok_or("not signed in to GitHub")?,
            };
            github::github_api("GET", &format!("/repos/{}", g.repo), &token).map_err(err)?;
            Ok(format!("Connected to {}", g.repo))
        }
        TargetKind::LocalDirectory(l) => {
            let r = root.ok_or("site not found")?;
            let dest = local_dir::destination_dir(&r, l).map_err(err)?;
            Ok(format!("Local folder ready: {}", dest.display()))
        }
        TargetKind::ExternalBuild(_) => Ok("External build needs no connection — it only reminds you that your external CI builds after the source push".into()),
    }
}

#[derive(Clone, Default)]
struct HostCreds {
    password: Option<String>,
    passphrase: Option<String>,
    key_path: Option<String>,
}

fn host_creds(root: &Path, target: &PublishTarget, h: &sftp::HostTarget) -> HostCreds {
    if h.uses_key() {
        HostCreds {
            password: None,
            passphrase: credentials::get_secret(root, &credentials::account_host_passphrase(&target.id)).ok().flatten(),
            key_path: h.ssh_key_path.clone(),
        }
    } else {
        HostCreds {
            password: credentials::get_secret(root, &credentials::account_host_password(&target.id)).ok().flatten(),
            passphrase: None,
            key_path: None,
        }
    }
}

/// Build the site into `.hugokit/build/<target_id>` with the target's Public URL as baseURL.
fn build_for_target(root: &Path, settings: &SiteSettings, target_id: &str, public_url: Option<&str>) -> Result<PathBuf, String> {
    let safe_id: String = target_id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let rel = format!(".hugokit/build/{safe_id}");
    let out_dir = root.join(&rel);
    if out_dir.exists() { fs::remove_dir_all(&out_dir).map_err(err)?; }
    fs::create_dir_all(&out_dir).map_err(err)?;
    let _ = crate::hugo::install::ensure_sass_for_site(root);
    let mut opts = settings.build.clone();
    if let Some(u) = public_url.filter(|u| !u.trim().is_empty()) { opts.base_url = Some(u.to_string()); }
    opts.destination = Some(rel.clone());
    let args = crate::hugo::command::build_args(&opts).map_err(err)?;
    let hugo = detect::detect_hugo().ok_or("Hugo not found")?;
    let out = SysCommand::new(&hugo.path)
        .current_dir(root)
        .args(&args)
        .env("PATH", crate::hugo::command::path_with_hugo_dir(&hugo.path))
        .output()
        .map_err(err)?;
    if !out.status.success() {
        let msg: String = String::from_utf8_lossy(&out.stderr).chars().take(500).collect();
        return Err(format!("Hugo build failed: {msg}"));
    }
    Ok(out_dir)
}

fn target_result(t: &PublishTarget, ok: bool, steps: Vec<String>, message: String, live_ok: Option<bool>, error: Option<String>) -> Value {
    json!({
        "id": t.id, "name": t.display_name(), "kind": t.kind_label(),
        "ok": ok, "steps": steps, "message": message, "live_ok": live_ok, "error": error,
    })
}

/// Run one destination. No status bookkeeping here (the caller records it).
fn execute_target(root: &Path, site_id: &str, settings: &SiteSettings, t: &PublishTarget) -> Value {
    match &t.kind {
        TargetKind::ExternalBuild(e) => {
            if !settings.source_push.enabled {
                return target_result(t, false, vec![], String::new(), None, Some("External build requires \"Push source files to Git remote\" — turn it on under Publishing › Source management".into()));
            }
            let live = e.public_url.as_deref().filter(|u| !u.trim().is_empty()).and_then(github::check_live);
            target_result(t, true, vec!["No action needed — external CI builds after the source push".into()], "Reminder shown · external CI builds from the pushed source".into(), live, None)
        }
        TargetKind::Host(h) => {
            let mut steps = vec!["Built site on this Mac".to_string()];
            let build_dir = match build_for_target(root, settings, &t.id, h.public_url.as_deref()) {
                Ok(d) => d,
                Err(e) => return target_result(t, false, steps, String::new(), None, Some(e)),
            };
            let creds = host_creds(root, t, h);
            let transport = sftp::SystemTransport {
                target: h.clone(),
                password: creds.password,
                key_path: creds.key_path.map(PathBuf::from),
                passphrase: creds.passphrase,
            };
            let mut m = sftp::load_target_manifest(root, &t.id);
            match sftp::publish_with_transport(&transport, &mut m, h, &build_dir) {
                Ok(summary) => {
                    if let Err(e) = sftp::persist_manifest(root, &t.id, &m) { return target_result(t, false, steps, String::new(), None, Some(e.to_string())); }
                    steps.push(format!("Uploaded {} · deleted {}", summary.uploaded, summary.deleted));
                    if !summary.failed_deletes.is_empty() { steps.push(format!("{} delete(s) failed — will retry next time", summary.failed_deletes.len())); }
                    target_result(t, true, steps, format!("Uploaded {} file(s)", summary.uploaded), summary.live_ok, None)
                }
                Err(e) => target_result(t, false, steps, String::new(), None, Some(e.to_string())),
            }
        }
        TargetKind::LocalDirectory(l) => {
            let mut steps = vec!["Built site on this Mac".to_string()];
            let build_dir = match build_for_target(root, settings, &t.id, l.public_url.as_deref()) {
                Ok(d) => d,
                Err(e) => return target_result(t, false, steps, String::new(), None, Some(e)),
            };
            match local_dir::publish(root, &t.id, l, &build_dir) {
                Ok(summary) => {
                    steps.push(summary.message.clone());
                    target_result(t, true, steps, summary.message, summary.live_ok, None)
                }
                Err(e) => target_result(t, false, steps, String::new(), None, Some(e.to_string())),
            }
        }
        TargetKind::GitHubPages(g) => {
            let token = match github_token_for(root, site_id) {
                Ok(tok) => tok,
                Err(e) => return target_result(t, false, vec![], String::new(), None, Some(e)),
            };
            // prepare_and_publish: git init/origin/.gitignore/baseURL/workflow/Pages + build or push.
            match github::prepare_and_publish_github_pages(root, g, token.as_deref()) {
                Ok(res) => target_result(t, res.ok, res.steps, res.message.clone(), res.live_ok, if res.ok { None } else { Some(res.message) }),
                Err(e) => target_result(t, false, vec![], String::new(), None, Some(err(e))),
            }
        }
    }
}

fn check_errors(report: &CheckReport) -> Vec<String> {
    report.findings.iter().filter(|f| f.severity == crate::check::health::Severity::Error).map(|f| format!("{}: {}", f.title, f.detail)).collect()
}

fn selected_targets(settings: &SiteSettings, target_ids: &[String]) -> Vec<PublishTarget> {
    let mut out = Vec::new();
    for id in target_ids {
        if let Some(t) = settings.targets.iter().find(|t| &t.id == id) {
            if !out.iter().any(|x: &PublishTarget| x.id == t.id) { out.push(t.clone()); }
        }
    }
    out
}

fn is_actions_target(t: &PublishTarget) -> bool {
    matches!(&t.kind, TargetKind::GitHubPages(g) if g.strategy == GitHubStrategy::GitHubActions)
}

/// Changes preview for one publish run: Check result, source changes (what gets committed /
/// pushed) and per-destination output changes. Nothing is written or sent.
#[tauri::command]
pub fn plan_publish_cmd(state: St<'_>, site_id: String, target_ids: Vec<String>) -> Result<Value, String> {
    let root = state.site_root(&site_id).ok_or("site not found")?;
    let settings = state.site_settings(&site_id);
    let targets = selected_targets(&settings, &target_ids);
    if targets.is_empty() { return Err("No publish destination selected".into()); }
    let _ = install::ensure_sass_for_site(&root);
    let report = run_check(&root, &settings.build).map_err(err)?;
    let errors = check_errors(&report);
    let check_dir = crate::check::build::output_dir(&root);
    let source = gitops::source_changes(&root);
    let (repo, branch) = gitops::resolve_repo_branch(&root, &settings.source_push.repo, &settings.source_push.branch);
    let mut items = Vec::new();
    for t in &targets {
        let mut item = json!({ "id": t.id, "name": t.display_name(), "kind": t.kind_label() });
        match &t.kind {
            TargetKind::Host(h) => match sftp::changes_for(&root, &t.id, h, &check_dir) {
                Ok(c) => item["changes"] = json!(c),
                Err(e) => item["error"] = json!(e.to_string()),
            },
            TargetKind::LocalDirectory(l) => {
                item["changes"] = json!(local_dir::changes_for(&root, &t.id, l, &check_dir).unwrap_or_default());
                item["path"] = json!(l.path);
            }
            TargetKind::GitHubPages(g) => {
                item["changes"] = json!(source);
                item["strategy"] = json!(g.strategy);
                item["repo"] = json!(g.repo);
                item["branch"] = json!(g.branch);
            }
            TargetKind::ExternalBuild(e) => {
                item["reminder"] = json!("External build performs no build and no upload: after the source push your external CI (e.g. Vercel) builds the site. HugoKit only reminds you.");
                item["public_url"] = json!(e.public_url);
                if !settings.source_push.enabled {
                    item["error"] = json!("External build needs \"Push source files to Git remote\" turned on first");
                }
            }
        }
        items.push(item);
    }
    Ok(json!({
        "check": { "ok": errors.is_empty(), "errors": errors },
        "source": {
            "changes": source,
            "has_git": root.join(".git").exists(),
            "push_enabled": settings.source_push.enabled,
            "repo": repo,
            "branch": branch,
            "push_handled_by_actions": targets.iter().any(is_actions_target),
        },
        "targets": items,
        "show_changes": state.app_settings().show_changes_before_publishing,
    }))
}

/// Execute a publish run: Check → local commit → (source push if enabled) → destinations.
/// Any error in the source push aborts the whole run before a single destination runs.
fn run_publish_inner(state: &AppState, site_id: &str, target_ids: &[String]) -> Result<Value, String> {
    let root = state.site_root(site_id).ok_or("site not found")?;
    let settings = state.site_settings(site_id);
    let targets = selected_targets(&settings, target_ids);
    if targets.is_empty() { return Err("No publish destination selected".into()); }
    gitops::require_git().map_err(err)?;
    crate::publish::cancel::begin();
    let _ = install::ensure_sass_for_site(&root);
    let report = run_check(&root, &settings.build).map_err(err)?;
    let errors = check_errors(&report);
    if !errors.is_empty() {
        return Ok(json!({ "ok": false, "blocked": true, "check_errors": errors, "source": null, "targets": [] }));
    }
    let msg = format!("Publish · {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    let (_made, commit_message) = match gitops::commit_local(&root, &msg) {
        Ok(v) => v,
        Err(e) => return Ok(json!({ "ok": false, "blocked": false, "source": { "commit_ok": false, "commit_message": e.to_string(), "push_status": "skipped", "push_message": "" }, "targets": [] })),
    };
    let mut push_status = "skipped";
    let push_message: String;
    let skip_for_actions = targets.iter().any(is_actions_target);
    if settings.source_push.enabled {
        if skip_for_actions {
            push_status = "handled_by_actions";
            push_message = "The GitHub Actions destination pushes the source itself".into();
        } else {
            let (repo, branch) = gitops::resolve_repo_branch(&root, &settings.source_push.repo, &settings.source_push.branch);
            let auth = site_git_auth_for(&root, site_id, &settings.source_push);
            match gitops::push_source(&root, &repo, &branch, &auth) {
                Ok(out) => {
                    push_status = "pushed";
                    push_message = if out.trim().is_empty() { format!("Pushed to {repo} ({branch})") } else { out };
                }
                Err(e) => {
                    let em = e.to_string();
                    for t in &targets {
                        let summary = "Aborted: source push failed".to_string();
                        state.update_site_settings(site_id, |s| { if let Some(tt) = s.targets.iter_mut().find(|x| x.id == t.id) { tt.last_status = Some(summary.clone()); } });
                    }
                    platform::notify_publish(state, false, &format!("Source push ({repo})"), "failed");
                    return Ok(json!({ "ok": false, "blocked": false, "source": { "commit_ok": true, "commit_message": commit_message, "push_status": "failed", "push_message": em }, "targets": [] }));
                }
            }
        }
    } else {
        push_message = "Source push is off — source was only committed locally".into();
    }
    let mut results = Vec::new();
    for t in &targets {
        let r = execute_target(&root, site_id, &settings, t);
        let ok = r["ok"].as_bool().unwrap_or(false);
        let summary = if ok {
            r["message"].as_str().unwrap_or("Published").to_string()
        } else {
            format!("Failed: {}", r["error"].as_str().unwrap_or("unknown error")).chars().take(160).collect::<String>()
        };
        state.update_site_settings(site_id, |s| {
            if let Some(tt) = s.targets.iter_mut().find(|x| x.id == t.id) {
                tt.last_status = Some(summary.clone());
                if ok { tt.last_published_at = Some(chrono::Utc::now().to_rfc3339()); }
            }
        });
        platform::notify_publish(state, ok, &format!("{} ({})", t.display_name(), t.kind_label()), &summary);
        results.push(r);
    }
    let all_ok = results.iter().all(|r| r["ok"].as_bool().unwrap_or(false));
    Ok(json!({
        "ok": all_ok,
        "blocked": false,
        "source": { "commit_ok": true, "commit_message": commit_message, "push_status": push_status, "push_message": push_message },
        "targets": results,
    }))
}

#[tauri::command]
pub fn run_publish_cmd(state: St<'_>, site_id: String, target_ids: Vec<String>) -> Result<Value, String> {
    run_publish_inner(&state, &site_id, &target_ids)
}

/// Legacy single-target publish (kept for compatibility): goes through the same run pipeline.
#[tauri::command]
pub fn publish_target_cmd(state: St<'_>, site_id: String, target_id: String, password: Option<String>) -> Result<Value, String> {
    if let Some(pw) = password.filter(|p| !p.is_empty()) {
        if let Some(root) = state.site_root(&site_id) {
            let _ = credentials::set_secret(&root, &credentials::account_host_password(&target_id), &pw, false);
        }
    }
    run_publish_inner(&state, &site_id, &[target_id])
}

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
    let build = PathBuf::from(build_dir.unwrap_or_else(|| crate::check::build::output_dir(&root).to_string_lossy().to_string()));
    match &target.kind {
        TargetKind::Host(h) => sftp::changes_for(&root, &target_id, h, &build).map_err(err),
        TargetKind::LocalDirectory(l) => local_dir::changes_for(&root, &target_id, l, &build).map_err(err),
        TargetKind::GitHubPages(_) | TargetKind::ExternalBuild(_) => Ok(gitops::source_changes(&root)),
    }
}

#[tauri::command]
pub async fn publish_all_cmd(state: St<'_>, site_id: String) -> Result<Value, String> {
    let settings = state.site_settings(&site_id);
    let ids: Vec<String> = settings.targets.iter().filter(|t| !t.paused).map(|t| t.id.clone()).collect();
    run_publish_inner(&state, &site_id, &ids)
}

/// Diagnose a candidate site directory (run in the background as soon as the folder is
/// chosen in the Add Site form). Lists problems with fix suggestions and suggested config
/// values; never blocks adding the site.
#[tauri::command]
pub fn diagnose_site_dir(path: String) -> Value {
    let root = PathBuf::from(path.trim());
    let mut findings: Vec<Value> = Vec::new();
    let mut push = |level: &str, message: &str, suggestion: Option<&str>, suggested_config: Option<&str>| {
        findings.push(json!({ "level": level, "message": message, "suggestion": suggestion, "suggested_config": suggested_config }));
    };
    if !root.is_dir() {
        push("error", &format!("Folder not found: {}", root.display()), Some("Choose the folder that contains your Hugo site"), None);
        return json!({ "path": root.to_string_lossy(), "ok": false, "findings": findings });
    }
    let validation = site::validate_site(&root);
    let mut summary = json!({});
    match &validation.config {
        None => {
            push("error", "No Hugo configuration found (hugo.toml / hugo.yaml / hugo.json / config.* or a config/ directory)", Some("Pick the folder that holds your Hugo site, or create a new site here"), Some("baseURL = \"https://example.com/\"\ntitle = \"My Site\"\nlanguageCode = \"zh-CN\""));
        }
        Some(cfg) => {
            push("info", &format!("Hugo configuration recognised: {}", cfg.relative), None, None);
            summary["config"] = json!(cfg.relative);
            if let Ok(doc) = edit::load_config(&root) {
                let base = doc.parsed.get("baseURL").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if base.trim().is_empty() {
                    push("warning", "baseURL is missing — published links and feeds will be wrong", Some("Add a baseURL to your Hugo configuration"), Some("baseURL = \"https://example.com/\""));
                } else if base.contains("localhost") || base.contains("127.0.0.1") {
                    push("warning", &format!("baseURL points to a local address ({base})"), Some("Use the address where the site will actually be served"), Some("baseURL = \"https://example.com/\""));
                } else {
                    push("info", &format!("baseURL: {base}"), None, None);
                }
                summary["base_url"] = json!(base);
                let theme = doc.parsed.get("theme").and_then(|v| v.as_str()).unwrap_or("").to_string();
                summary["theme"] = json!(theme);
                if theme.is_empty() {
                    if !root.join("layouts").is_dir() {
                        push("warning", "No theme configured and no layouts/ folder — Hugo has nothing to render", Some("Set a theme or add layouts"), Some("theme = \"<theme-name>\""));
                    }
                } else if !root.join("themes").join(&theme).is_dir() {
                    let available: Vec<String> = fs::read_dir(root.join("themes")).ok().map(|rd| rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().into_string().ok()).collect()).unwrap_or_default();
                    let hint = if available.is_empty() { format!("Theme \"{theme}\" is not installed under themes/. Install it (git submodule / hugo mod) or set an existing theme") } else { format!("Theme \"{theme}\" is not installed under themes/ — available: {}", available.join(", ")) };
                    let suggested = if available.is_empty() { format!("theme = \"{theme}\"") } else { format!("theme = \"{}\"", available[0]) };
                    push("error", &hint, Some("Install the theme under themes/ or change theme in the config"), Some(&suggested));
                } else {
                    push("info", &format!("Theme found: themes/{theme}"), None, None);
                }
            }
        }
    }
    let hugo = detect::detect_hugo();
    match &hugo {
        Some(h) => { push("info", &format!("Hugo {} at {}", h.version, h.path), None, None); summary["hugo"] = json!(h.version); }
        None => push("error", "Hugo is not installed", Some("Install Hugo (brew install hugo), then re-check"), None),
    }
    let git = gitops::detect_git();
    if git.found {
        push("info", &format!("Git {} at {}", git.version.trim_start_matches("git version "), git.path), None, None);
        summary["git"] = json!(git.version);
    } else {
        push("warning", "Git is not installed — publishing will be blocked until it is", Some("Run `xcode-select --install` in Terminal"), None);
    }
    if root.join(".git").exists() {
        let origin = SysCommand::new("git").current_dir(&root).args(["remote", "get-url", "origin"]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        match &origin {
            Some(o) if !o.is_empty() => push("info", &format!("Git repository detected · origin {o}"), None, None),
            _ => push("warning", "Git repository detected but it has no origin remote", Some("Add one with `git remote add origin <url>` if you plan to push source files"), None),
        }
        summary["origin"] = json!(origin);
    } else {
        push("warning", "Not a Git repository yet — publishing will initialise one and commit your source files", Some("Nothing to do now; publish once or run `git init` yourself"), None);
    }
    if validation.config.is_some() && hugo.is_some() {
        let smoke = crate::check::build::build_isolated(&root, &BuildOptions::default());
        match smoke {
            Ok(out) if out.success => push("info", &format!("Test build succeeded in {:.2}s", out.duration_secs), None, None),
            Ok(out) => {
                let detail: String = format!("{}{}", out.stderr, out.stdout).lines().filter(|l| !l.trim().is_empty()).rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" · ");
                push("error", &format!("Test build failed: {}", detail.chars().take(300).collect::<String>()), Some("Fix the build error above, then re-check"), None);
            }
            Err(e) => push("error", &format!("Test build could not run: {e}"), None, None),
        }
    }
    let has_error = findings.iter().any(|f| f["level"] == "error");
    json!({ "path": root.to_string_lossy(), "ok": !has_error, "findings": findings, "summary": summary })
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
    // QA tour (screen-locked capture runs): stage list consumed by ui/src/main.ts startQaTour().
    let qa_tour = std::env::var("HUGOKIT_QA_TOUR").ok().filter(|v| !v.trim().is_empty());
    Ok(json!({ "added": added, "restarted": restarted, "crash_report": crash_report, "qa_tour": qa_tour }))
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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnose_site_dir_lists_problems_with_suggested_config_values() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // A Hugo config without baseURL or theme and without layouts.
        fs::write(root.join("hugo.toml"), "title = \"Broken\"\n").unwrap();
        let d = diagnose_site_dir(root.to_string_lossy().to_string());
        let findings = d["findings"].as_array().unwrap();
        assert!(findings.iter().any(|f| f["level"] == "warning"), "warnings expected: {findings:?}");
        let text = serde_json::to_string(findings).unwrap();
        assert!(text.contains("baseURL is missing"), "{text}");
        assert!(text.contains("baseURL = \\\"https://example.com/\\\""), "suggested baseURL config missing: {text}");
        assert!(text.contains("No theme configured"), "{text}");
        assert!(text.contains("theme = \\\"<theme-name>\\\""), "suggested theme config missing: {text}");
        assert!(text.contains("Hugo configuration recognised: hugo.toml"), "{text}");
    }

    #[test]
    fn diagnose_site_dir_reports_missing_or_non_hugo_folders() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope");
        let d = diagnose_site_dir(missing.to_string_lossy().to_string());
        assert_eq!(d["ok"], false);
        assert!(serde_json::to_string(&d["findings"]).unwrap().contains("Folder not found"));
        let empty = dir.path().join("empty");
        fs::create_dir_all(&empty).unwrap();
        let d = diagnose_site_dir(empty.to_string_lossy().to_string());
        assert_eq!(d["ok"], false);
        let text = serde_json::to_string(&d["findings"]).unwrap();
        assert!(text.contains("No Hugo configuration found"), "{text}");
        assert!(text.contains("baseURL ="), "should suggest a starter config: {text}");
    }
}

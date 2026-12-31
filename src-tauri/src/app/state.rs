use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::check::health::CheckReport;
use crate::domain::paths::app_support_dir;
use crate::domain::site::SiteRegistry;
use crate::domain::snapshot::{SnapshotSettings, SnapshotStore};
use crate::hugo::command::{BuildOptions, ServerOptions};
use crate::hugo::log::LogStore;
use crate::hugo::server::ServerManager;
use crate::publish::{PublishTarget, SourcePushSettings};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationSettings {
    pub server_started: bool,
    pub server_stopped_unexpectedly: bool,
    pub publish_succeeded: bool,
    pub publish_failed: bool,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self { server_started: true, server_stopped_unexpectedly: true, publish_succeeded: true, publish_failed: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub show_menu_bar_icon: bool,
    pub restart_servers_on_open: bool,
    pub show_changes_before_publishing: bool,
    pub appearance: String,
    pub notifications: NotificationSettings,
    /// Client id of the user's GitHub OAuth App (device flow). GitHub issues device codes only
    /// to registered apps, so a shipped build carries no id; the user pastes theirs in Settings.
    #[serde(default)]
    pub github_client_id: Option<String>,
    /// Left rail collapsed (ADR/UI-SPEC §02): low-frequency navigation, writing/publishing come first.
    #[serde(default)]
    pub rail_collapsed: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            show_menu_bar_icon: true,
            restart_servers_on_open: true,
            show_changes_before_publishing: true,
            appearance: "flat".into(),
            notifications: NotificationSettings::default(),
            github_client_id: None,
            rail_collapsed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[derive(Default)]
pub struct SiteSettings {
    pub server: ServerOptions,
    pub build: BuildOptions,
    pub targets: Vec<PublishTarget>,
    pub snapshot: SnapshotSettings,
    pub template_preview_page: Option<String>,
    /// Axis one of publishing (ADR-0005): push source files to a Git remote on publish.
    #[serde(default)]
    pub source_push: SourcePushSettings,
}


#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Persisted {
    pub app: AppSettings,
    pub sites: HashMap<String, SiteSettings>,
    pub running_sites: Vec<String>,
    pub crash_report: Option<String>,
}

fn settings_file() -> PathBuf {
    app_support_dir().join("settings.json")
}

/// Read `<site>/.hugokit/site.json` — the single source of truth for a site's settings.
fn read_site_settings(root: &Path) -> Option<SiteSettings> {
    fs::read(crate::domain::paths::site_config_file(root))
        .ok()
        .and_then(|b| serde_json::from_slice::<SiteSettings>(&b).ok())
}

fn write_site_settings(root: &Path, settings: &SiteSettings) -> std::io::Result<()> {
    let path = crate::domain::paths::site_config_file(root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(settings).unwrap_or_default())?;
    fs::rename(&tmp, &path)
}

fn copy_dir_all(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            copy_dir_all(&src, &dst)?;
        } else {
            fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// One-time, idempotent migration into the per-site `.hugokit/` layout (ADR-0007):
/// legacy settings from the global settings.json, snapshots from Application Support and
/// manifests from the old flat `.hugokit/ftp-manifest-*.json` location.
pub fn migrate_site_storage(root: &Path, legacy: Option<&SiteSettings>) {
    let config = crate::domain::paths::site_config_file(root);
    if !config.exists() {
        if let Some(s) = legacy {
            let _ = write_site_settings(root, s);
        }
    }
    // Snapshots: Application Support/snapshots/<hash> → <site>/.hugokit/snapshots
    let old_snaps = SnapshotStore::legacy_operations_dir(root);
    let new_snaps = crate::domain::paths::site_snapshots_dir(root);
    if old_snaps.exists() && !new_snaps.exists() && fs::rename(&old_snaps, &new_snaps).is_err() && copy_dir_all(&old_snaps, &new_snaps).is_ok() {
        let _ = fs::remove_dir_all(&old_snaps);
    }
    // Manifests: .hugokit/ftp-manifest-<id>.json → .hugokit/manifests/<id>.json
    let hugokit = crate::domain::paths::site_app_dir(root);
    if let Ok(entries) = fs::read_dir(&hugokit) {
        let manifests = crate::domain::paths::site_manifests_dir(root);
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(rest) = name.strip_prefix("ftp-manifest-") {
                if let Some(id) = rest.strip_suffix(".json") {
                    let _ = fs::create_dir_all(&manifests);
                    let target = manifests.join(format!("{id}.json"));
                    if !target.exists() {
                        let _ = fs::rename(e.path(), &target);
                    }
                }
            }
        }
    }
}

pub struct AppState {
    pub registry: Mutex<SiteRegistry>,
    pub servers: ServerManager,
    pub logs: LogStore,
    pub snapshots: SnapshotStore,
    pub check_cache: Mutex<HashMap<String, (Instant, CheckReport)>>,
    pub persisted: Mutex<Persisted>,
    /// URL-scheme actions captured from the command line, executed after the UI is up.
    pub pending_url_actions: Mutex<Vec<crate::app::urlscheme::UrlAction>>,
}

impl AppState {
    pub fn load() -> Self {
        let mut persisted = fs::read(settings_file())
            .ok()
            .and_then(|b| serde_json::from_slice::<Persisted>(&b).ok())
            .unwrap_or_default();
        // A crash report left behind by the previous run is surfaced once, then removed.
        if let Some(report) = crate::app::platform::take_crash_report() {
            persisted.crash_report = Some(report);
        }
        // ADR-0007: move per-site settings, snapshots and manifests into each site's .hugokit/.
        if let Ok(reg) = SiteRegistry::load() {
            for rec in &reg.data.sites {
                let root = PathBuf::from(&rec.path);
                if root.is_dir() {
                    migrate_site_storage(&root, persisted.sites.get(&rec.id));
                }
            }
            if !persisted.sites.is_empty() {
                persisted.sites.clear();
            }
        }
        let _ = fs::write(settings_file(), serde_json::to_vec_pretty(&persisted).unwrap_or_default());
        let snapshot_settings = persisted
            .sites
            .values()
            .next()
            .map(|s| s.snapshot.clone())
            .unwrap_or_default();
        Self {
            registry: Mutex::new(SiteRegistry::load().unwrap_or_else(|_| SiteRegistry::empty())),
            servers: ServerManager::default(),
            logs: LogStore::default(),
            snapshots: SnapshotStore { settings: snapshot_settings },
            check_cache: Mutex::new(HashMap::new()),
            persisted: Mutex::new(persisted),
            pending_url_actions: Mutex::new(Vec::new()),
        }
    }

    pub fn save(&self) {
        if let Ok(p) = self.persisted.lock() {
            if let Some(parent) = settings_file().parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(settings_file(), serde_json::to_vec_pretty(&*p).unwrap_or_default());
        }
    }

    pub fn app_settings(&self) -> AppSettings {
        self.persisted.lock().map(|p| p.app.clone()).unwrap_or_default()
    }

    /// Site settings live in `<site>/.hugokit/site.json` (ADR-0007); the legacy map in the
    /// global settings.json is only a fallback for sites not yet migrated.
    pub fn site_settings(&self, site_id: &str) -> SiteSettings {
        if let Some(root) = self.site_root(site_id) {
            if let Some(s) = read_site_settings(&root) {
                return s;
            }
            if let Ok(p) = self.persisted.lock() {
                if let Some(s) = p.sites.get(site_id) {
                    return s.clone();
                }
            }
            return SiteSettings::default();
        }
        self.persisted.lock().ok().and_then(|p| p.sites.get(site_id).cloned()).unwrap_or_default()
    }

    pub fn update_site_settings<F: FnOnce(&mut SiteSettings)>(&self, site_id: &str, f: F) {
        if let Some(root) = self.site_root(site_id) {
            let mut current = read_site_settings(&root)
                .or_else(|| self.persisted.lock().ok().and_then(|p| p.sites.get(site_id).cloned()))
                .unwrap_or_default();
            f(&mut current);
            if let Err(e) = write_site_settings(&root, &current) {
                eprintln!("hugokit: could not write {}: {e}", crate::domain::paths::site_config_file(&root).display());
                // Keep the change in memory so the session is not lost even if the disk write failed.
                if let Ok(mut p) = self.persisted.lock() {
                    p.sites.insert(site_id.to_string(), current);
                }
            } else if let Ok(mut p) = self.persisted.lock() {
                p.sites.remove(site_id);
            }
        } else if let Ok(mut p) = self.persisted.lock() {
            let entry = p.sites.entry(site_id.to_string()).or_default();
            f(entry);
        }
        self.save();
    }

    /// Persist the structured workspace config the registry knows (used by tests/migration).
    pub fn save_site_settings_to_disk(&self, site_id: &str) {
        if let Some(root) = self.site_root(site_id) {
            let s = self.site_settings(site_id);
            let _ = write_site_settings(&root, &s);
        }
    }

    pub fn site_root(&self, site_id: &str) -> Option<PathBuf> {
        self.registry
            .lock()
            .ok()?
            .data
            .sites
            .iter()
            .find(|s| s.id == site_id)
            .map(|s| PathBuf::from(&s.path))
    }
}

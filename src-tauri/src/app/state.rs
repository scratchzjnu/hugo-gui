use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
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
use crate::publish::PublishTarget;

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

    pub fn site_settings(&self, site_id: &str) -> SiteSettings {
        self.persisted
            .lock()
            .ok()
            .and_then(|p| p.sites.get(site_id).cloned())
            .unwrap_or_default()
    }

    pub fn update_site_settings<F: FnOnce(&mut SiteSettings)>(&self, site_id: &str, f: F) {
        if let Ok(mut p) = self.persisted.lock() {
            let entry = p.sites.entry(site_id.to_string()).or_default();
            f(entry);
        }
        self.save();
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

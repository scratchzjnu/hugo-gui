pub mod cancel;
pub mod github;
pub mod local_dir;
pub mod manifest;
pub mod sftp;

use serde::{Deserialize, Serialize};

use crate::domain::Result;
use crate::publish::github::{GitHubPagesTarget, PublishResult};

/// Site-level source-push axis (ADR-0005 axis one): whether publishing also pushes the
/// source files to a Git remote. Off by default; the repo defaults to the site's origin.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SourcePushSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub branch: String,
    /// Non-secret path of a site-specific SSH private key (passphrase stays in credentials).
    #[serde(default)]
    pub ssh_key_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LocalDirectoryTarget {
    /// Absolute directory the built site is synced into.
    pub path: String,
    #[serde(default)]
    pub public_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExternalBuildTarget {
    #[serde(default)]
    pub public_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum TargetKind {
    GitHubPages(GitHubPagesTarget),
    Host(sftp::HostTarget),
    LocalDirectory(LocalDirectoryTarget),
    /// Reminder-only destination: no build, no upload, no file changes.
    ExternalBuild(ExternalBuildTarget),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishTarget {
    pub id: String,
    pub name: String,
    pub kind: TargetKind,
    pub paused: bool,
    pub last_status: Option<String>,
    pub last_published_at: Option<String>,
}

impl PublishTarget {
    pub fn display_name(&self) -> String {
        if self.name.is_empty() { "target".into() } else { self.name.clone() }
    }
    pub fn base_url(&self) -> Option<String> {
        match &self.kind {
            TargetKind::GitHubPages(g) => Some(g.base_url.clone()),
            TargetKind::Host(h) => h.public_url.clone(),
            TargetKind::LocalDirectory(l) => l.public_url.clone(),
            TargetKind::ExternalBuild(e) => e.public_url.clone(),
        }
    }
    /// Short label for results and notifications.
    pub fn kind_label(&self) -> &'static str {
        match &self.kind {
            TargetKind::GitHubPages(_) => "GitHub Pages",
            TargetKind::Host(h) => match h.protocol { sftp::Protocol::Sftp => "SFTP", sftp::Protocol::Ftp => "FTP" },
            TargetKind::LocalDirectory(_) => "Local directory",
            TargetKind::ExternalBuild(_) => "External build",
        }
    }
    /// Upload destinations are paused-skipped by Publish to All; external build is only a reminder.
    pub fn is_reminder(&self) -> bool {
        matches!(self.kind, TargetKind::ExternalBuild(_))
    }
}

/// Active targets that Publish to All would send to.
pub fn active_targets(targets: &[PublishTarget]) -> Vec<PublishTarget> {
    targets.iter().filter(|t| !t.paused).cloned().collect()
}

/// Run publishes for several targets in parallel, each with its own result.
pub fn publish_many<F>(targets: &[PublishTarget], f: F) -> Vec<(String, Result<PublishResult>)>
where
    F: Fn(&PublishTarget) -> Result<PublishResult> + Sync,
{
    let results: Vec<(String, Result<PublishResult>)> = std::thread::scope(|s| {
        let handles: Vec<_> = targets
            .iter()
            .map(|t| {
                let f = &f;
                let id = t.id.clone();
                s.spawn(move || (id, f(t)))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| ("unknown".into(), Err(crate::domain::AppError::Invalid("publish thread panicked".into()))))).collect()
    });
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn t(id: &str, paused: bool) -> PublishTarget {
        PublishTarget {
            id: id.into(),
            name: id.into(),
            paused,
            last_status: None,
            last_published_at: None,
            kind: TargetKind::Host(sftp::HostTarget { protocol: sftp::Protocol::Sftp, host: "h".into(), port: 22, user: "u".into(), remote_path: "/".into(), public_url: None, auth: String::new(), ssh_key_path: None }),
        }
    }

    #[test]
    fn paused_targets_are_skipped_by_publish_all() {
        let list = vec![t("a", false), t("b", true)];
        let active = active_targets(&list);
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, "a");
    }

    #[test]
    fn one_failing_target_does_not_stop_others() {
        let list = vec![t("ok", false), t("bad", false)];
        let counter = AtomicU32::new(0);
        let results = publish_many(&list, |target| {
            counter.fetch_add(1, Ordering::SeqCst);
            if target.id == "bad" {
                Err(crate::domain::AppError::Network("boom".into()))
            } else {
                Ok(PublishResult { ok: true, steps: vec![], message: "fine".into(), live_ok: None })
            }
        });
        assert_eq!(results.len(), 2);
        assert!(results.iter().any(|(id, r)| id == "ok" && r.is_ok()));
        assert!(results.iter().any(|(id, r)| id == "bad" && r.is_err()));
    }
}

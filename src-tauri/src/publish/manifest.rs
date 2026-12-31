use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use walkdir::WalkDir;

use crate::domain::Result;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TargetCoordinates {
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub remote_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SyncManifest {
    pub coordinates: Option<TargetCoordinates>,
    /// relative path -> SHA-256 hex
    pub files: BTreeMap<String, String>,
    pub failed_deletes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChangeAction {
    Add,
    Change,
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub action: ChangeAction,
    pub size: u64,
}

pub fn manifest_path(site_root: &Path, target_id: &str) -> PathBuf {
    crate::domain::paths::site_manifests_dir(site_root).join(format!("{target_id}.json"))
}

pub fn load_manifest(site_root: &Path, target_id: &str) -> SyncManifest {
    fs::read(manifest_path(site_root, target_id))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_manifest(site_root: &Path, target_id: &str, manifest: &SyncManifest) -> Result<()> {
    let p = manifest_path(site_root, target_id);
    if let Some(parent) = p.parent() { fs::create_dir_all(parent)?; }
    fs::write(p, serde_json::to_vec_pretty(manifest)?)?;
    Ok(())
}

pub fn hash_file(path: &Path) -> Result<String> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 { break; }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Files excluded from uploads (Finder metadata only; dotfiles like .htaccess/.well-known are kept).
pub fn is_excluded(rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name == ".DS_Store" || name.starts_with("._")
}

pub fn scan_build(build_dir: &Path) -> Result<BTreeMap<String, (String, u64)>> {
    let mut map = BTreeMap::new();
    for e in WalkDir::new(build_dir).into_iter().filter_map(|e| e.ok()) {
        if !e.file_type().is_file() { continue; }
        let rel = e.path().strip_prefix(build_dir).unwrap_or(e.path()).to_string_lossy().replace('\\', "/");
        if is_excluded(&rel) { continue; }
        let hash = hash_file(e.path())?;
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        map.insert(rel, (hash, size));
    }
    Ok(map)
}

/// Compute changes between the last manifest and the new build.
/// When coordinates changed, every file is sent again.
pub fn plan_changes(
    manifest: &SyncManifest,
    coordinates: &TargetCoordinates,
    new_files: &BTreeMap<String, (String, u64)>,
) -> Vec<Change> {
    let same_target = manifest.coordinates.as_ref() == Some(coordinates);
    let mut changes = Vec::new();
    for (path, (hash, size)) in new_files {
        let prev = if same_target { manifest.files.get(path) } else { None };
        match prev {
            None => changes.push(Change { path: path.clone(), action: ChangeAction::Add, size: *size }),
            Some(old) if old != hash => changes.push(Change { path: path.clone(), action: ChangeAction::Change, size: *size }),
            _ => {}
        }
    }
    if same_target {
        for path in manifest.files.keys() {
            if !new_files.contains_key(path) {
                changes.push(Change { path: path.clone(), action: ChangeAction::Delete, size: 0 });
            }
        }
    }
    for path in &manifest.failed_deletes {
        if new_files.contains_key(path) {
            continue;
        }
        if !changes.iter().any(|c| c.path == *path) {
            changes.push(Change { path: path.clone(), action: ChangeAction::Delete, size: 0 });
        }
    }
    // Deletions lead; then added/changed.
    changes.sort_by_key(|c| match c.action { ChangeAction::Delete => 0, ChangeAction::Add => 1, ChangeAction::Change => 2 });
    changes
}

/// Upload order: .htaccess and .htpasswd first so password protection applies before any page arrives.
pub fn upload_order(paths: &[String]) -> Vec<String> {
    let mut out: Vec<String> = paths.to_vec();
    out.sort_by_key(|p| {
        let name = p.rsplit('/').next().unwrap_or(p);
        match name {
            ".htaccess" => 0,
            ".htpasswd" => 1,
            _ => 2,
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coords() -> TargetCoordinates {
        TargetCoordinates { protocol: "sftp".into(), host: "h".into(), port: 22, user: "u".into(), remote_path: "/www".into() }
    }

    #[test]
    fn plan_detects_add_change_delete() {
        let mut m = SyncManifest { coordinates: Some(coords()), ..Default::default() };
        m.files.insert("a.html".into(), "h1".into());
        m.files.insert("old.html".into(), "h2".into());
        let mut new_files = BTreeMap::new();
        new_files.insert("a.html".to_string(), ("h1".to_string(), 1));
        new_files.insert("b.html".to_string(), ("h3".to_string(), 1));
        let changes = plan_changes(&m, &coords(), &new_files);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].action, ChangeAction::Delete);
        assert_eq!(changes[0].path, "old.html");
        assert_eq!(changes[1].action, ChangeAction::Add);
        assert_eq!(changes[1].path, "b.html");

        new_files.insert("a.html".to_string(), ("h9".to_string(), 1));
        let changes = plan_changes(&m, &coords(), &new_files);
        assert!(changes.iter().any(|c| c.path == "a.html" && c.action == ChangeAction::Change));
    }

    #[test]
    fn changed_coordinates_resend_everything() {
        let mut m = SyncManifest { coordinates: Some(coords()), ..Default::default() };
        m.files.insert("a.html".into(), "h1".into());
        let mut c2 = coords();
        c2.remote_path = "/other".into();
        let mut new_files = BTreeMap::new();
        new_files.insert("a.html".to_string(), ("h1".to_string(), 1));
        let changes = plan_changes(&m, &c2, &new_files);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].action, ChangeAction::Add);
    }

    #[test]
    fn upload_order_puts_protection_first() {
        let order = upload_order(&["index.html".into(), "sub/.htpasswd".into(), ".htaccess".into()]);
        assert_eq!(order[0], ".htaccess");
        assert_eq!(order[1], "sub/.htpasswd");
        assert_eq!(order[2], "index.html");
    }

    #[test]
    fn excludes_finder_metadata_only() {
        assert!(is_excluded("a/.DS_Store"));
        assert!(is_excluded("._foo"));
        assert!(!is_excluded(".htaccess"));
        assert!(!is_excluded(".well-known/security.txt"));
    }
}

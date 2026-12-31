//! Local directory destination: build isolated, then incrementally sync into a folder using
//! the same Sync Manifest semantics as FTP/SFTP (only files this app synced before are
//! touched; `.DS_Store`/`._*` excluded; deletes are retried next time).

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::domain::paths::resolve_existing_prefix;
use crate::domain::{AppError, Result};
use crate::publish::github::check_live;
use crate::publish::manifest::{
    load_manifest, plan_changes, save_manifest, scan_build, ChangeAction, TargetCoordinates,
};
use crate::publish::sftp::HostPublishSummary;
use crate::publish::LocalDirectoryTarget;

pub fn coordinates(t: &LocalDirectoryTarget) -> TargetCoordinates {
    TargetCoordinates { protocol: "local".into(), host: "local".into(), port: 0, user: String::new(), remote_path: t.path.clone() }
}

/// Resolve and validate the destination directory: absolute, never the site root itself, an
/// ancestor of the site, or inside the app-managed `.hugokit/`. Created when missing.
pub fn destination_dir(site_root: &Path, t: &LocalDirectoryTarget) -> Result<PathBuf> {
    let raw = t.path.trim();
    if raw.is_empty() {
        return Err(AppError::Invalid("Local directory target has no folder path".into()));
    }
    let given = Path::new(raw);
    if !given.is_absolute() {
        return Err(AppError::Invalid(format!("Local publish directory must be an absolute path: {raw}")));
    }
    let dest = resolve_existing_prefix(given)?;
    let root = resolve_existing_prefix(site_root)?;
    if dest == root || root.starts_with(&dest) {
        return Err(AppError::Invalid("The local publish directory cannot be the site folder itself or one of its parents".into()));
    }
    if dest.starts_with(root.join(".hugokit")) {
        return Err(AppError::Invalid("The local publish directory cannot be inside the app-managed .hugokit folder".into()));
    }
    if dest.exists() && !dest.is_dir() {
        return Err(AppError::Invalid(format!("Not a directory: {raw}")));
    }
    fs::create_dir_all(&dest)?;
    Ok(dest)
}

fn safe_rel(rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        return Err(AppError::PathEscape(rel.to_string()));
    }
    Ok(p.to_path_buf())
}

/// Planned changes for the Changes panel: built files vs. what was last synced here.
pub fn changes_for(site_root: &Path, target_id: &str, t: &LocalDirectoryTarget, build_dir: &Path) -> Result<Vec<crate::publish::manifest::Change>> {
    let manifest = load_manifest(site_root, target_id);
    let files = scan_build(build_dir)?;
    Ok(plan_changes(&manifest, &coordinates(t), &files))
}

/// Copy added/changed files into the directory and remove synced files that disappeared.
pub fn publish(site_root: &Path, target_id: &str, t: &LocalDirectoryTarget, build_dir: &Path) -> Result<HostPublishSummary> {
    let dest = destination_dir(site_root, t)?;
    let mut manifest = load_manifest(site_root, target_id);
    let coordinates = coordinates(t);
    let files = scan_build(build_dir)?;
    let changes = plan_changes(&manifest, &coordinates, &files);
    let mut uploaded = 0usize;
    let mut deleted = 0usize;
    let mut failed_deletes: Vec<String> = Vec::new();
    for c in changes {
        let rel = safe_rel(&c.path)?;
        let target = dest.join(&rel);
        match c.action {
            ChangeAction::Add | ChangeAction::Change => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(build_dir.join(&rel), &target)?;
                if let Some((hash, _)) = files.get(&c.path) {
                    manifest.files.insert(c.path.clone(), hash.clone());
                }
                manifest.failed_deletes.retain(|p| p != &c.path);
                uploaded += 1;
            }
            ChangeAction::Delete => {
                let removed = match fs::remove_file(&target) {
                    Ok(_) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(e) => Err(e),
                };
                match removed {
                    Ok(()) => {
                        manifest.files.remove(&c.path);
                        manifest.failed_deletes.retain(|p| p != &c.path);
                        deleted += 1;
                    }
                    Err(_) => {
                        if !manifest.failed_deletes.contains(&c.path) {
                            manifest.failed_deletes.push(c.path.clone());
                        }
                        failed_deletes.push(c.path.clone());
                    }
                }
            }
        }
    }
    manifest.coordinates = Some(coordinates);
    save_manifest(site_root, target_id, &manifest)?;
    let live_ok = t.public_url.as_deref().filter(|u| !u.trim().is_empty()).and_then(check_live);
    let message = if uploaded == 0 && deleted == 0 {
        "Everything is up to date".to_string()
    } else {
        format!("Synced {uploaded} file(s), removed {deleted}")
    };
    Ok(HostPublishSummary { uploaded, deleted, failed_deletes, live_ok, message })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, rel: &str, body: &str) {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    #[test]
    fn local_sync_is_incremental_deletes_stale_files_and_leaves_unrelated_files_alone() {
        let site = tempfile::tempdir().unwrap();
        let build = tempfile::tempdir().unwrap();
        let out_parent = tempfile::tempdir().unwrap();
        let out = out_parent.path().join("published");
        write(build.path(), "index.html", "v1");
        write(build.path(), "posts/a/index.html", "a1");
        write(build.path(), ".DS_Store", "junk");
        let t = LocalDirectoryTarget { path: out.to_string_lossy().to_string(), public_url: None };

        let first = publish(site.path(), "t-local", &t, build.path()).unwrap();
        assert_eq!(first.uploaded, 2);
        assert_eq!(fs::read_to_string(out.join("index.html")).unwrap(), "v1");
        assert!(out.join("posts/a/index.html").exists());
        assert!(!out.join(".DS_Store").exists());

        // A file the user keeps in the folder must survive.
        write(&out, "keep-me.txt", "mine");

        // Second run with no changes copies nothing.
        let second = publish(site.path(), "t-local", &t, build.path()).unwrap();
        assert_eq!(second.uploaded, 0);
        assert_eq!(second.deleted, 0);

        // Change one, delete one, add one.
        write(build.path(), "index.html", "v2");
        fs::remove_file(build.path().join("posts/a/index.html")).unwrap();
        write(build.path(), "about/index.html", "about");
        let third = publish(site.path(), "t-local", &t, build.path()).unwrap();
        assert_eq!(third.uploaded, 2, "one changed + one added");
        assert_eq!(third.deleted, 1);
        assert_eq!(fs::read_to_string(out.join("index.html")).unwrap(), "v2");
        assert!(!out.join("posts/a/index.html").exists());
        assert!(out.join("about/index.html").exists());
        assert!(out.join("keep-me.txt").exists(), "unrelated file must not be touched");

        let changes = changes_for(site.path(), "t-local", &t, build.path()).unwrap();
        assert!(changes.is_empty(), "nothing left to sync: {changes:?}");
    }

    #[test]
    fn local_target_rejects_site_root_relative_paths_and_ancestors() {
        let site = tempfile::tempdir().unwrap();
        let root = site.path();
        let bad = |p: String| LocalDirectoryTarget { path: p, public_url: None };
        assert!(destination_dir(root, &bad("relative/dir".into())).is_err());
        assert!(destination_dir(root, &bad(root.to_string_lossy().to_string())).is_err());
        let parent = root.parent().unwrap().to_string_lossy().to_string();
        assert!(destination_dir(root, &bad(parent)).is_err());
        assert!(destination_dir(root, &bad(root.join(".hugokit/build/x").to_string_lossy().to_string())).is_err());
        let ok = site.path().parent().unwrap().join(format!("hugokit-local-out-{}", std::process::id()));
        assert!(destination_dir(root, &bad(ok.to_string_lossy().to_string())).is_ok());
        let _ = fs::remove_dir_all(ok);
    }
}

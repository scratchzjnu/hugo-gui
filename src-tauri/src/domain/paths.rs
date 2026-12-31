use std::path::{Component, Path, PathBuf};

use crate::domain::error::{AppError, Result};

/// Application Support directory for snapshots and local settings.
/// Never inside a site's repository.
pub fn app_support_dir() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/"))
            .join("Library/Application Support")
    });
    // On macOS dirs::data_local_dir() is ~/Library/Application Support
    base.join("hugokit-rs")
}

pub fn snapshots_dir() -> PathBuf {
    app_support_dir().join("snapshots")
}

/// Per-site application directory: everything HugoKit owns for a site lives under
/// `<site>/.hugokit/` (ADR-0007), never in the global app-support directory.
pub fn site_app_dir(site_root: &Path) -> PathBuf {
    site_root.join(".hugokit")
}

/// `<site>/.hugokit/site.json` — the site's own settings (targets, source push, ...).
pub fn site_config_file(site_root: &Path) -> PathBuf {
    site_app_dir(site_root).join("site.json")
}

/// `<site>/.hugokit/credentials.enc` — encrypted credential vault (ADR-0006).
pub fn site_credentials_file(site_root: &Path) -> PathBuf {
    site_app_dir(site_root).join("credentials.enc")
}

/// `<site>/.hugokit/build/` — every isolated build and local publish artefact.
pub fn site_build_dir(site_root: &Path) -> PathBuf {
    site_app_dir(site_root).join("build")
}

/// `<site>/.hugokit/manifests/` — sync manifests for upload destinations.
pub fn site_manifests_dir(site_root: &Path) -> PathBuf {
    site_app_dir(site_root).join("manifests")
}

/// `<site>/.hugokit/snapshots/` — write-ahead snapshots travel with the site.
pub fn site_snapshots_dir(site_root: &Path) -> PathBuf {
    site_app_dir(site_root).join("snapshots")
}

/// Reject any relative path that tries to escape the site root via `..` or absolute prefix.
pub fn safe_join(root: &Path, rel: &Path) -> Result<PathBuf> {
    if rel.is_absolute() {
        return Err(AppError::PathEscape(rel.display().to_string()));
    }
    if rel
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(AppError::PathEscape(rel.display().to_string()));
    }
    let candidate = root.join(rel);
    // Resolve symlinks on the longest existing prefix, then verify containment.
    let resolved = resolve_existing_prefix(&candidate)?;
    let resolved_root = resolve_existing_prefix(root)?;
    if !resolved.starts_with(&resolved_root) {
        return Err(AppError::PathEscape(candidate.display().to_string()));
    }
    Ok(candidate)
}

/// Canonicalize as much of `path` as exists, appending the remaining (non-existent) tail.
pub fn resolve_existing_prefix(path: &Path) -> Result<PathBuf> {
    let mut existing = PathBuf::new();
    let mut tail = Vec::new();
    for comp in path.components() {
        let trial = existing.join(comp.as_os_str());
        if trial.exists() {
            existing = trial.canonicalize()?;
        } else {
            tail.push(comp.as_os_str());
        }
    }
    for part in tail {
        existing.push(part);
    }
    Ok(existing)
}

/// Ensure a site-root-relative destination resolves inside the site root.
pub fn assert_within_site(site_root: &Path, absolute: &Path) -> Result<PathBuf> {
    let resolved = resolve_existing_prefix(absolute)?;
    let root = resolve_existing_prefix(site_root)?;
    if !resolved.starts_with(&root) {
        return Err(AppError::PathEscape(absolute.display().to_string()));
    }
    Ok(absolute.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn safe_join_rejects_parent_and_absolute() {
        let root = Path::new("/tmp/site");
        assert!(matches!(safe_join(root, Path::new("../evil")), Err(AppError::PathEscape(_))));
        assert!(matches!(safe_join(root, Path::new("/etc/passwd")), Err(AppError::PathEscape(_))));
        assert_eq!(safe_join(root, Path::new("content/a.md")).unwrap(), root.join("content/a.md"));
    }

    #[test]
    fn safe_join_rejects_symlink_escape() {
        let dir = tempfile::tempdir().unwrap();
        let site = dir.path().join("site");
        fs::create_dir_all(&site).unwrap();
        let outside = dir.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, site.join("link")).unwrap();
        assert!(matches!(
            safe_join(&site, Path::new("link/secret.txt")),
            Err(AppError::PathEscape(_))
        ));
    }
}

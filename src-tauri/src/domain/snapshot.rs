use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};

use crate::domain::error::{AppError, Result};
use crate::domain::paths::{safe_join, snapshots_dir};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChange {
    pub path: String,
    pub before: Option<String>, // relative path of backup file inside the operation dir
    pub after_len: usize,
    pub diff: String,
    pub binary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Operation {
    pub id: String,
    pub label: String,
    pub created_at: DateTime<Utc>,
    pub changes: Vec<FileChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotSettings {
    pub enabled: bool,
    pub keep_per_file: usize,
}

impl Default for SnapshotSettings {
    fn default() -> Self {
        Self { enabled: true, keep_per_file: 50 }
    }
}

#[derive(Default)]
pub struct SnapshotStore {
    pub settings: SnapshotSettings,
}


fn site_id(site_root: &Path) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(site_root.to_string_lossy().as_bytes());
    hex::encode(&h.finalize()[..12])
}

fn unified_diff(before: &str, after: &str, path: &str) -> String {
    let diff = TextDiff::from_lines(before, after);
    let mut out = format!("--- a/{path}\n+++ b/{path}\n");
    for group in diff.grouped_ops(3) {
        for op in group {
            for change in diff.iter_changes(&op) {
                let sign = match change.tag() {
                    ChangeTag::Delete => '-',
                    ChangeTag::Insert => '+',
                    ChangeTag::Equal => ' ',
                };
                out.push(sign);
                out.push_str(change.value());
                if !change.value().ends_with('\n') {
                    out.push('\n');
                }
            }
        }
    }
    out
}

impl SnapshotStore {
    pub fn operations_dir(&self, site_root: &Path) -> PathBuf {
        crate::domain::paths::site_snapshots_dir(site_root)
    }

    /// Legacy location (Application Support/snapshots/<hash>) used before ADR-0007.
    pub fn legacy_operations_dir(site_root: &Path) -> PathBuf {
        snapshots_dir().join(site_id(site_root))
    }

    pub fn list_operations(&self, site_root: &Path) -> Result<Vec<Operation>> {
        let dir = self.operations_dir(site_root);
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut ops = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let meta = entry.path().join("meta.json");
            if meta.exists() {
                let data = fs::read(&meta)?;
                if let Ok(op) = serde_json::from_slice::<Operation>(&data) {
                    ops.push(op);
                }
            }
        }
        ops.sort_by_key(|op| std::cmp::Reverse(op.created_at));
        Ok(ops)
    }

    fn load_operation(&self, site_root: &Path, id: &str) -> Result<Operation> {
        let p = self.operations_dir(site_root).join(id).join("meta.json");
        let id_safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        if id_safe != id {
            return Err(AppError::Invalid("invalid operation id".into()));
        }
        Ok(serde_json::from_slice(&fs::read(p)?)?)
    }

    /// Write a file, capturing a verified snapshot of its previous bytes first.
    /// If snapshot creation fails, the target file is never touched (L01).
    pub fn write_file(
        &self,
        site_root: &Path,
        rel: &Path,
        new_bytes: &[u8],
        label: &str,
    ) -> Result<Operation> {
        let dest = safe_join(site_root, rel)?;
        let old_bytes = if dest.exists() { Some(fs::read(&dest)?) } else { None };
        if old_bytes.as_deref() == Some(new_bytes) {
            // No change: still return an empty operation to satisfy callers.
            return Ok(Operation {
                id: String::new(),
                label: label.to_string(),
                created_at: Utc::now(),
                changes: vec![],
            });
        }

        let op_id = format!("{}-{:06}", Utc::now().timestamp_micros(), rand_suffix());
        let op_dir = self.operations_dir(site_root).join(&op_id);

        let mut change = FileChange {
            path: rel.to_string_lossy().to_string(),
            before: None,
            after_len: new_bytes.len(),
            diff: String::new(),
            binary: false,
        };

        if self.settings.enabled {
            fs::create_dir_all(&op_dir)?;
            if let Some(old) = &old_bytes {
                let backup_rel = "before.bin";
                fs::write(op_dir.join(backup_rel), old)?;
                // Verify backup before allowing the write.
                if fs::read(op_dir.join(backup_rel))? != *old {
                    return Err(AppError::Snapshot("backup verification failed".into()));
                }
                change.before = Some(backup_rel.to_string());
                if let (Ok(a), Ok(b)) = (std::str::from_utf8(old), std::str::from_utf8(new_bytes)) {
                    change.diff = unified_diff(a, b, &change.path);
                } else {
                    change.binary = true;
                    change.diff = format!("Binary file {} changed ({} -> {} bytes)\n", change.path, old.len(), new_bytes.len());
                }
            } else {
                change.diff = format!("--- /dev/null\n+++ b/{}\n", change.path);
                if let Ok(b) = std::str::from_utf8(new_bytes) {
                    for line in b.lines() {
                        change.diff.push('+');
                        change.diff.push_str(line);
                        change.diff.push('\n');
                    }
                }
            }
        }

        // Atomic-ish write: temporary file in the same directory, then rename.
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = dest.with_extension(format!("hugokit-tmp-{op_id}"));
        if let Err(e) = fs::write(&tmp, new_bytes) {
            let _ = fs::remove_file(&tmp);
            return Err(e.into());
        }
        if let Err(e) = fs::rename(&tmp, &dest) {
            let _ = fs::remove_file(&tmp);
            return Err(e.into());
        }

        let op = Operation {
            id: op_id,
            label: label.to_string(),
            created_at: Utc::now(),
            changes: vec![change],
        };
        if self.settings.enabled {
            fs::write(op_dir.join("meta.json"), serde_json::to_vec_pretty(&op)?)?;
            self.prune(site_root)?;
        }
        Ok(op)
    }

    /// Record a multi-file operation. Each file's previous bytes are snapshotted before
    /// any file is written; if any snapshot fails, nothing is written.
    pub fn write_batch(
        &self,
        site_root: &Path,
        writes: &[(PathBuf, Vec<u8>)],
        label: &str,
    ) -> Result<Operation> {
        let mut checked = Vec::new();
        for (rel, bytes) in writes {
            let dest = safe_join(site_root, rel)?;
            let old = if dest.exists() { Some(fs::read(&dest)?) } else { None };
            if old.as_deref() == Some(bytes.as_slice()) {
                continue;
            }
            checked.push((rel.clone(), bytes.clone(), old));
        }
        if checked.is_empty() {
            return Ok(Operation {
                id: String::new(),
                label: label.to_string(),
                created_at: Utc::now(),
                changes: vec![],
            });
        }

        let op_id = format!("{}-{:06}", Utc::now().timestamp_micros(), rand_suffix());
        let op_dir = self.operations_dir(site_root).join(&op_id);
        let mut changes = Vec::new();

        if self.settings.enabled {
            fs::create_dir_all(&op_dir)?;
            for (idx, (rel, bytes, old)) in checked.iter().enumerate() {
                let mut change = FileChange {
                    path: rel.to_string_lossy().to_string(),
                    before: None,
                    after_len: bytes.len(),
                    diff: String::new(),
                    binary: false,
                };
                if let Some(old) = old {
                    let backup_rel = format!("before-{idx}.bin");
                    fs::write(op_dir.join(&backup_rel), old)?;
                    if fs::read(op_dir.join(&backup_rel))? != *old {
                        return Err(AppError::Snapshot("batch backup verification failed".into()));
                    }
                    change.before = Some(backup_rel);
                    if let (Ok(a), Ok(b)) = (std::str::from_utf8(old), std::str::from_utf8(bytes)) {
                        change.diff = unified_diff(a, b, &change.path);
                    } else {
                        change.binary = true;
                    }
                }
                changes.push(change);
            }
        }

        // Now perform writes.
        for (rel, bytes, _) in &checked {
            let dest = safe_join(site_root, rel)?;
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            let tmp = dest.with_extension(format!("hugokit-tmp-{op_id}"));
            fs::write(&tmp, bytes)?;
            fs::rename(&tmp, &dest)?;
        }

        let op = Operation {
            id: op_id,
            label: label.to_string(),
            created_at: Utc::now(),
            changes,
        };
        if self.settings.enabled {
            fs::write(op_dir.join("meta.json"), serde_json::to_vec_pretty(&op)?)?;
            self.prune(site_root)?;
        }
        Ok(op)
    }

    /// Delete a single file as a snapshotted operation. The previous bytes are backed
    /// up first; if the backup fails, nothing is removed. `restore` brings the file back.
    pub fn delete_file(&self, site_root: &Path, rel: &Path, label: &str) -> Result<Operation> {
        let dest = safe_join(site_root, rel)?;
        if !dest.exists() {
            return Ok(Operation { id: String::new(), label: label.to_string(), created_at: Utc::now(), changes: vec![] });
        }
        let old = fs::read(&dest)?;
        let op_id = format!("{}-{:06}", Utc::now().timestamp_micros(), rand_suffix());
        let op_dir = self.operations_dir(site_root).join(&op_id);
        if self.settings.enabled {
            fs::create_dir_all(&op_dir)?;
            fs::write(op_dir.join("before-0.bin"), &old)?;
            if fs::read(op_dir.join("before-0.bin"))? != old {
                return Err(AppError::Snapshot("delete backup verification failed".into()));
            }
        }
        fs::remove_file(&dest)?;
        let text = std::str::from_utf8(&old).ok();
        let change = FileChange {
            path: rel.to_string_lossy().to_string(),
            before: Some("before-0.bin".into()),
            after_len: 0,
            diff: text.map(|t| unified_diff(t, "", &rel.to_string_lossy())).unwrap_or_default(),
            binary: text.is_none(),
        };
        let op = Operation { id: op_id, label: label.to_string(), created_at: Utc::now(), changes: vec![change] };
        if self.settings.enabled {
            fs::write(op_dir.join("meta.json"), serde_json::to_vec_pretty(&op)?)?;
            self.prune(site_root)?;
        }
        Ok(op)
    }

    fn backup_bytes(&self, site_root: &Path, op: &Operation, change: &FileChange) -> Result<Option<Vec<u8>>> {
        match &change.before {
            None => Ok(None),
            Some(rel) => {
                let p = self.operations_dir(site_root).join(&op.id).join(rel);
                Ok(Some(fs::read(p)?))
            }
        }
    }

    /// Undo a single file in an operation, taking a fresh snapshot of the current state.
    pub fn undo_file(&self, site_root: &Path, op_id: &str, rel: &str) -> Result<Operation> {
        let op = self.load_operation(site_root, op_id)?;
        let change = op
            .changes
            .iter()
            .find(|c| c.path == rel)
            .ok_or_else(|| AppError::Invalid(format!("file {rel} not in operation {op_id}")))?;
        let before = self.backup_bytes(site_root, &op, change)?;
        match before {
            Some(bytes) => self.write_file(site_root, Path::new(rel), &bytes, &format!("Undo File ({})", op.label)),
            None => {
                // File was created by the operation: delete it after snapshotting current bytes.
                let dest = safe_join(site_root, Path::new(rel))?;
                if dest.exists() {
                    let current = fs::read(&dest)?;
                    self.write_file(site_root, Path::new(rel), b"", "Undo File (remove)")?;
                    fs::remove_file(&dest)?;
                    let _ = current;
                }
                Ok(Operation { id: String::new(), label: "Undo File".into(), created_at: Utc::now(), changes: vec![] })
            }
        }
    }

    /// Restore every file covered by an operation; the restore itself is snapshotted.
    pub fn restore(&self, site_root: &Path, op_id: &str) -> Result<Operation> {
        let op = self.load_operation(site_root, op_id)?;
        let mut writes = Vec::new();
        let mut deletes = Vec::new();
        for change in &op.changes {
            match self.backup_bytes(site_root, &op, change)? {
                Some(bytes) => writes.push((PathBuf::from(&change.path), bytes)),
                None => deletes.push(PathBuf::from(&change.path)),
            }
        }
        if !writes.is_empty() {
            self.write_batch(site_root, &writes, &format!("Restore ({})", op.label))?;
        }
        for rel in deletes {
            let dest = safe_join(site_root, &rel)?;
            if dest.exists() {
                fs::remove_file(dest)?;
            }
        }
        Ok(Operation { id: String::new(), label: format!("Restore ({})", op.label), created_at: Utc::now(), changes: vec![] })
    }

    fn prune(&self, site_root: &Path) -> Result<()> {
        let ops = self.list_operations(site_root)?;
        let keep = self.settings.keep_per_file.max(1);
        let mut count_per_file: HashMap<String, usize> = HashMap::new();
        let mut remove_ids = Vec::new();
        // ops are newest-first; keep the first `keep` versions of each file.
        for op in &ops {
            let all_beyond_limit = op.changes.iter().all(|c| {
                let n = count_per_file.entry(c.path.clone()).or_insert(0);
                *n += 1;
                *n > keep
            });
            if all_beyond_limit && !op.changes.is_empty() {
                remove_ids.push(op.id.clone());
            }
        }
        let base = self.operations_dir(site_root);
        for id in remove_ids {
            let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
            let _ = fs::remove_dir_all(base.join(safe));
        }
        Ok(())
    }
}

fn rand_suffix() -> u32 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().subsec_nanos();
    nanos ^ (std::process::id() << 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_snapshot_and_undo() {
        let dir = tempfile::tempdir().unwrap();
        let site = dir.path().join("site");
        fs::create_dir_all(&site).unwrap();
        let store = SnapshotStore::default();
        let rel = Path::new("content/a.md");
        store.write_file(&site, rel, b"hello\n", "create").unwrap();
        let op = store.write_file(&site, rel, b"hello world\n", "edit").unwrap();
        assert_eq!(op.changes.len(), 1);
        assert!(op.changes[0].diff.contains("+hello world"));
        store.undo_file(&site, &op.id, "content/a.md").unwrap();
        assert_eq!(fs::read(site.join(rel)).unwrap(), b"hello\n");
    }

    #[test]
    fn restore_is_reversible() {
        let dir = tempfile::tempdir().unwrap();
        let site = dir.path().join("site");
        fs::create_dir_all(&site).unwrap();
        let store = SnapshotStore::default();
        let a = Path::new("content/a.md");
        let b = Path::new("content/b.md");
        store.write_file(&site, a, b"A1\n", "init").unwrap();
        store.write_file(&site, b, b"B1\n", "init").unwrap();
        let op = store.write_batch(&site, &[(a.into(), b"A2\n".into()), (b.into(), b"B2\n".into())], "batch").unwrap();
        store.restore(&site, &op.id).unwrap();
        assert_eq!(fs::read(site.join(a)).unwrap(), b"A1\n");
        assert_eq!(fs::read(site.join(b)).unwrap(), b"B1\n");
        let ops = store.list_operations(&site).unwrap();
        assert!(ops.iter().any(|o| o.label.starts_with("Restore")));
    }

    #[test]
    fn delete_file_is_reversible() {
        let dir = tempfile::tempdir().unwrap();
        let site = dir.path().join("site");
        fs::create_dir_all(site.join(".github/workflows")).unwrap();
        fs::write(site.join(".github/workflows/hugo-deploy.yml"), "name: Deploy\n").unwrap();
        let store = SnapshotStore::default();
        let op = store.delete_file(&site, Path::new(".github/workflows/hugo-deploy.yml"), "delete workflow").unwrap();
        assert!(!site.join(".github/workflows/hugo-deploy.yml").exists());
        assert_eq!(op.changes.len(), 1);
        assert!(op.changes[0].diff.contains("-name: Deploy"));
        store.restore(&site, &op.id).unwrap();
        assert_eq!(fs::read_to_string(site.join(".github/workflows/hugo-deploy.yml")).unwrap(), "name: Deploy\n");
        // Deleting a missing file is a no-op, not an error.
        let again = store.delete_file(&site, Path::new("nope.txt"), "noop").unwrap();
        assert!(again.changes.is_empty());
    }

    #[test]
    fn reject_path_escape_before_writing() {
        let dir = tempfile::tempdir().unwrap();
        let site = dir.path().join("site");
        fs::create_dir_all(&site).unwrap();
        let store = SnapshotStore::default();
        assert!(store.write_file(&site, Path::new("../escape.txt"), b"x", "bad").is_err());
        assert!(!dir.path().join("escape.txt").exists());
    }
}

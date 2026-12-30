use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::domain::{AppError, Result};
use crate::publish::manifest::{
    load_manifest, plan_changes, save_manifest, scan_build, upload_order, Change, ChangeAction, SyncManifest,
    TargetCoordinates,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Sftp,
    Ftp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostTarget {
    pub protocol: Protocol,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub remote_path: String,
    pub public_url: Option<String>,
}

impl HostTarget {
    pub fn coordinates(&self) -> TargetCoordinates {
        TargetCoordinates {
            protocol: match self.protocol { Protocol::Sftp => "sftp".into(), Protocol::Ftp => "ftp".into() },
            host: self.host.clone(),
            port: self.port,
            user: self.user.clone(),
            remote_path: self.remote_path.clone(),
        }
    }
}

/// Parse a pasted URL like `sftp://user@ssh.example.com:22/www` into host + port (HugoKit keeps the server).
pub fn parse_host_input(input: &str) -> (String, Option<u16>) {
    let trimmed = input.trim().trim_start_matches("sftp://").trim_start_matches("ftp://");
    let host_port = trimmed.split('/').next().unwrap_or(trimmed);
    let host_port = host_port.rsplit('@').next().unwrap_or(host_port);
    match host_port.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().ok()),
        None => (host_port.to_string(), None),
    }
}

pub trait Transport {
    fn ensure_dir(&self, remote_dir: &str) -> Result<()>;
    fn upload(&self, local: &Path, remote_path: &str) -> Result<()>;
    fn delete(&self, remote_path: &str) -> Result<()>;
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HostPublishSummary {
    pub uploaded: usize,
    pub deleted: usize,
    pub failed_deletes: Vec<String>,
    pub live_ok: Option<bool>,
    pub message: String,
}

fn remote_join(root: &str, rel: &str) -> String {
    format!("{}/{}", root.trim_end_matches('/'), rel.trim_start_matches('/'))
}

fn parent_dir(path: &str) -> String {
    match path.rfind('/') {
        Some(i) if i > 0 => path[..i].to_string(),
        _ => "/".to_string(),
    }
}

/// Core incremental publish against any Transport; persistence to manifest.
pub fn publish_with_transport(
    transport: &dyn Transport,
    manifest: &mut SyncManifest,
    target: &HostTarget,
    build_dir: &Path,
) -> Result<HostPublishSummary> {
    let coords = target.coordinates();
    let files = scan_build(build_dir)?;
    let changes: Vec<Change> = plan_changes(manifest, &coords, &files);

    let mut uploaded = 0usize;
    let mut deleted = 0usize;
    let mut failed_deletes = Vec::new();

    // Upload new & changed, with password-protection files first.
    let mut to_upload: Vec<&Change> = changes.iter().filter(|c| c.action != ChangeAction::Delete).collect();
    let paths: Vec<String> = to_upload.iter().map(|c| c.path.clone()).collect();
    let ordered = upload_order(&paths);
    to_upload.sort_by_key(|c| ordered.iter().position(|p| p == &c.path).unwrap_or(usize::MAX));
    let mut ensured_dirs: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for change in to_upload {
        let remote = remote_join(&target.remote_path, &change.path);
        let dir = parent_dir(&remote);
        if ensured_dirs.insert(dir.clone()) {
            transport.ensure_dir(&dir)?;
        }
        transport.upload(&build_dir.join(&change.path), &remote)?;
        uploaded += 1;
        if let Some((hash, _)) = files.get(&change.path) {
            manifest.files.insert(change.path.clone(), hash.clone());
        }
    }

    // Deletions after uploads; failures are retried on the next publish.
    for change in changes.iter().filter(|c| c.action == ChangeAction::Delete) {
        let remote = remote_join(&target.remote_path, &change.path);
        match transport.delete(&remote) {
            Ok(()) => {
                deleted += 1;
                manifest.files.remove(&change.path);
            }
            Err(_) => failed_deletes.push(change.path.clone()),
        }
    }
    manifest.failed_deletes = failed_deletes.clone();
    manifest.coordinates = Some(coords);
    let live_ok = target.public_url.as_deref().and_then(crate::publish::github::check_live);
    Ok(HostPublishSummary {
        uploaded,
        deleted,
        failed_deletes,
        live_ok,
        message: format!("Uploaded {uploaded} file(s), deleted {deleted}"),
    })
}

/// Persist manifest for a target after a successful publish.
pub fn persist_manifest(site_root: &Path, target_id: &str, manifest: &SyncManifest) -> Result<()> {
    save_manifest(site_root, target_id, manifest)
}

pub fn load_target_manifest(site_root: &Path, target_id: &str) -> SyncManifest {
    load_manifest(site_root, target_id)
}

pub struct SystemTransport {
    pub target: HostTarget,
    pub password: Option<String>,
    pub key_path: Option<PathBuf>,
}

impl SystemTransport {
    fn sftp_command(&self, batch_file: &Path) -> Result<Command> {
        let mut cmd = if let Some(_pw) = &self.password {
            let mut c = Command::new("sshpass");
            if !Path::new("/opt/homebrew/bin/sshpass").exists() && !Path::new("/usr/local/bin/sshpass").exists() {
                return Err(AppError::Command { cmd: "sshpass".into(), message: "sshpass is required for SFTP password login (brew install sshpass)".into() });
            }
            c.args(["-e"]);
            c
        } else {
            Command::new("/usr/bin/sftp")
        };
        let dest_arg = format!("{}@{}", self.target.user, self.target.host);
        if let Some(key) = &self.key_path {
            cmd.args(["-i", key.to_str().unwrap_or("")]);
        }
        cmd.args(["-P", &self.target.port.to_string(), "-o", "BatchMode=no", "-o", "StrictHostKeyChecking=accept-new", "-b", batch_file.to_str().unwrap_or(""), &dest_arg]);
        Ok(cmd)
    }
}

impl Transport for SystemTransport {
    fn ensure_dir(&self, remote_dir: &str) -> Result<()> {
        match self.target.protocol {
            Protocol::Sftp => {
                let batch = format!("- mkdir -p {}\n", shell_safe(remote_dir));
                self.run_sftp_batch(&batch)
            }
            Protocol::Ftp => Ok(()), // curl --ftp-create-dirs handles directories
        }
    }

    fn upload(&self, local: &Path, remote_path: &str) -> Result<()> {
        match self.target.protocol {
            Protocol::Sftp => {
                let batch = format!("put {} {}\n", shell_safe(&local.to_string_lossy()), shell_safe(remote_path));
                self.run_sftp_batch(&batch)
            }
            Protocol::Ftp => self.ftp_curl(&[("-T", &local.to_string_lossy())], remote_path, true),
        }
    }

    fn delete(&self, remote_path: &str) -> Result<()> {
        match self.target.protocol {
            Protocol::Sftp => {
                let batch = format!("- rm {}\n", shell_safe(remote_path));
                self.run_sftp_batch(&batch)
            }
            Protocol::Ftp => {
                let url = self.ftp_url(remote_path);
                let out = Command::new("/usr/bin/curl")
                    .args(["--silent", "--show-error", "--ssl-reqd", "--tlsv1.2", "-Q", &format!("DELE {remote_path}"), "-u", &format!("{}:{}", self.target.user, self.password.clone().unwrap_or_default()), &url, "--head"])
                    .output()?;
                if out.status.success() { Ok(()) } else { Err(AppError::Network(String::from_utf8_lossy(&out.stderr).to_string())) }
            }
        }
    }
}

fn shell_safe(s: &str) -> String {
    if s.contains(' ') {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        s.to_string()
    }
}

impl SystemTransport {
    fn run_sftp_batch(&self, batch: &str) -> Result<()> {
        let dir = tempfile::tempdir()?;
        let batch_file = dir.path().join("batch.txt");
        fs::write(&batch_file, batch)?;
        let mut cmd = self.sftp_command(&batch_file)?;
        if let Some(pw) = &self.password {
            cmd.env("SSHPASS", pw);
        }
        let out = cmd.output()?;
        if !out.status.success() {
            return Err(AppError::Command {
                cmd: "sftp".into(),
                message: format!("SFTP login failed or command failed for {}@{}: {}", self.target.user, self.target.host, String::from_utf8_lossy(&out.stderr).trim()),
            });
        }
        Ok(())
    }

    fn ftp_url(&self, remote_path: &str) -> String {
        format!("ftp://{}:{}{}", self.target.host, self.target.port, remote_path)
    }

    fn ftp_curl(&self, extra: &[(&str, &str)], remote_path: &str, create_dirs: bool) -> Result<()> {
        let url = self.ftp_url(remote_path);
        let mut cmd = Command::new("/usr/bin/curl");
        cmd.args(["--silent", "--show-error", "--ssl-reqd", "--tlsv1.2"]);
        if create_dirs { cmd.arg("--ftp-create-dirs"); }
        cmd.args(["-u", &format!("{}:{}", self.target.user, self.password.clone().unwrap_or_default())]);
        for (k, v) in extra { cmd.args([k, v]); }
        cmd.arg(&url);
        let out = cmd.output()?;
        if !out.status.success() {
            return Err(AppError::Command { cmd: "curl ftp".into(), message: format!("FTP login failed for {}@{}: {}", self.target.user, self.target.host, String::from_utf8_lossy(&out.stderr).trim()) });
        }
        Ok(())
    }
}

/// Test SFTP/FTP login without checking the remote path.
pub fn test_connection(target: &HostTarget, password: Option<&str>, key_path: Option<&Path>) -> Result<String> {
    match target.protocol {
        Protocol::Sftp => {
            let transport = SystemTransport { target: target.clone(), password: password.map(String::from), key_path: key_path.map(Path::to_path_buf) };
            transport.run_sftp_batch("pwd\n")?;
            Ok(format!("Connected to {}@{}", target.user, target.host))
        }
        Protocol::Ftp => {
            let url = format!("ftp://{}:{}/", target.host, target.port);
            let out = Command::new("/usr/bin/curl")
                .args(["--silent", "--show-error", "--ssl-reqd", "--tlsv1.2", "--max-time", "20", "-u", &format!("{}:{}", target.user, password.unwrap_or("")), &url])
                .output()?;
            if out.status.success() {
                Ok(format!("Connected to {}@{}", target.user, target.host))
            } else {
                Err(AppError::Network(format!("FTP login failed for {}@{}: {}", target.user, target.host, String::from_utf8_lossy(&out.stderr).trim())))
            }
        }
    }
}

/// Plan the changes a publish would make, for the Changes panel.
pub fn changes_for(site_root: &Path, target_id: &str, target: &HostTarget, build_dir: &Path) -> Result<Vec<Change>> {
    let manifest = load_manifest(site_root, target_id);
    let files = scan_build(build_dir)?;
    Ok(plan_changes(&manifest, &target.coordinates(), &files))
}

pub fn total_size(changes: &[Change]) -> u64 {
    changes.iter().map(|c| c.size).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct MockTransport {
        ops: RefCell<Vec<String>>,
        fail_delete: bool,
    }
    impl Transport for MockTransport {
        fn ensure_dir(&self, remote_dir: &str) -> Result<()> { self.ops.borrow_mut().push(format!("mkdir {remote_dir}")); Ok(()) }
        fn upload(&self, _local: &Path, remote_path: &str) -> Result<()> { self.ops.borrow_mut().push(format!("put {remote_path}")); Ok(()) }
        fn delete(&self, remote_path: &str) -> Result<()> {
            if self.fail_delete { return Err(AppError::Network("nope".into())); }
            self.ops.borrow_mut().push(format!("rm {remote_path}"));
            Ok(())
        }
    }

    fn target() -> HostTarget {
        HostTarget { protocol: Protocol::Sftp, host: "h".into(), port: 22, user: "u".into(), remote_path: "/www".into(), public_url: None }
    }

    #[test]
    fn parses_pasted_sftp_url() {
        let (h, p) = parse_host_input("sftp://user@ssh.example.com:2222/www");
        assert_eq!(h, "ssh.example.com");
        assert_eq!(p, Some(2222));
        let (h2, p2) = parse_host_input("ssh.example.com");
        assert_eq!(h2, "ssh.example.com");
        assert_eq!(p2, None);
    }

    #[test]
    fn incremental_publish_uploads_protection_first_and_deletes() {
        let dir = tempfile::tempdir().unwrap();
        let build = dir.path().join("build");
        fs::create_dir_all(build.join("sub")).unwrap();
        fs::write(build.join("index.html"), b"new").unwrap();
        fs::write(build.join(".htaccess"), b"deny").unwrap();
        fs::write(build.join("sub/page.html"), b"p").unwrap();
        let t = target();
        let mut manifest = SyncManifest { coordinates: Some(t.coordinates()), ..Default::default() };
        manifest.files.insert("gone.html".into(), "oldhash".into());
        let mock = MockTransport { ops: RefCell::new(Vec::new()), fail_delete: false };
        let summary = publish_with_transport(&mock, &mut manifest, &t, &build).unwrap();
        assert_eq!(summary.uploaded, 3);
        assert_eq!(summary.deleted, 1);
        let ops = mock.ops.borrow();
        let puts: Vec<&String> = ops.iter().filter(|o| o.starts_with("put ")).collect();
        assert_eq!(puts[0], "put /www/.htaccess");
        assert!(ops.iter().any(|o| o == "rm /www/gone.html"));
        assert!(!manifest.files.contains_key("gone.html"));
        assert!(manifest.files.contains_key("index.html"));
        // Second run with no changes uploads nothing.
        let mock2 = MockTransport { ops: RefCell::new(Vec::new()), fail_delete: false };
        let summary2 = publish_with_transport(&mock2, &mut manifest, &t, &build).unwrap();
        assert_eq!(summary2.uploaded, 0);
    }

    #[test]
    fn failed_delete_is_retried_next_time() {
        let dir = tempfile::tempdir().unwrap();
        let build = dir.path().join("build");
        fs::create_dir_all(&build).unwrap();
        fs::write(build.join("a.html"), b"a").unwrap();
        let t = target();
        let mut manifest = SyncManifest { coordinates: Some(t.coordinates()), ..Default::default() };
        manifest.files.insert("old.html".into(), "h".into());
        let failing = MockTransport { ops: RefCell::new(Vec::new()), fail_delete: true };
        let s = publish_with_transport(&failing, &mut manifest, &t, &build).unwrap();
        assert_eq!(s.failed_deletes, vec!["old.html".to_string()]);
        let ok = MockTransport { ops: RefCell::new(Vec::new()), fail_delete: false };
        let s2 = publish_with_transport(&ok, &mut manifest, &t, &build).unwrap();
        assert_eq!(s2.deleted, 1);
        assert!(manifest.failed_deletes.is_empty());
    }
}

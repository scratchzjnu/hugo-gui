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
    /// Upload several files. Transports that pay a login per call override this to
    /// batch (FTP: one curl login per 50 files; SFTP: one sftp batch per run).
    fn upload_batch(&self, files: &[(PathBuf, String)]) -> Result<()> {
        for (local, remote) in files {
            self.upload(local, remote)?;
        }
        Ok(())
    }
}

/// How many files a single FTP curl invocation carries (HugoKit merges logins in
/// groups of 50).
pub const FTP_BATCH_SIZE: usize = 50;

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
    // Batch uploads: mkdir every needed directory first, then hand the whole ordered
    // list to the transport, which merges logins (50 per FTP login, one SFTP batch).
    let mut pending: Vec<(PathBuf, String, String)> = Vec::new();
    for change in to_upload {
        let remote = remote_join(&target.remote_path, &change.path);
        let dir = parent_dir(&remote);
        if ensured_dirs.insert(dir.clone()) {
            transport.ensure_dir(&dir)?;
        }
        pending.push((build_dir.join(&change.path), remote, change.path.clone()));
    }
    if !pending.is_empty() {
        let batch: Vec<(PathBuf, String)> = pending.iter().map(|(l, r, _)| (l.clone(), r.clone())).collect();
        transport.upload_batch(&batch)?;
        uploaded += batch.len();
        for (_, _, rel) in &pending {
            if let Some((hash, _)) = files.get(rel) {
                manifest.files.insert(rel.clone(), hash.clone());
            }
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

    fn upload_batch(&self, files: &[(PathBuf, String)]) -> Result<()> {
        if files.is_empty() {
            return Ok(());
        }
        match self.target.protocol {
            Protocol::Sftp => {
                if files.len() == 1 {
                    return self.upload(&files[0].0, &files[0].1);
                }
                let mut batch = String::new();
                for (local, remote) in files {
                    batch.push_str(&format!("put {} {}\n", shell_safe(&local.to_string_lossy()), shell_safe(remote)));
                }
                self.run_sftp_batch(&batch)
            }
            Protocol::Ftp => {
                if files.len() == 1 {
                    return self.upload(&files[0].0, &files[0].1);
                }
                let common: Vec<String> = [
                    "silent".to_string(),
                    "show-error".to_string(),
                    "ssl-reqd".to_string(),
                    "tlsv1.2".to_string(),
                    "ftp-create-dirs".to_string(),
                    format!("user = \"{}\"", curl_config_escape(&format!("{}:{}", self.target.user, self.password.clone().unwrap_or_default()))),
                ]
                .to_vec();
                for chunk in files.chunks(FTP_BATCH_SIZE) {
                    let entries: Vec<(String, String)> = chunk
                        .iter()
                        .map(|(local, remote)| (local.to_string_lossy().to_string(), self.ftp_url(remote)))
                        .collect();
                    let cfg = curl_batch_config(&common, &entries);
                    self.run_curl_config(&cfg)?;
                }
                Ok(())
            }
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
                let mut cmd = Command::new("/usr/bin/curl");
                cmd.args(["--silent", "--show-error", "--ssl-reqd", "--tlsv1.2", "-Q", &format!("DELE {remote_path}"), "-u", &format!("{}:{}", self.target.user, self.password.clone().unwrap_or_default()), &url, "--head"]);
                let out = crate::publish::cancel::run_capture(&mut cmd).map_err(map_cancel_io)?;
                if out.status.success() { Ok(()) } else if crate::publish::cancel::is_cancelled() { Err(AppError::Invalid("Publish cancelled".into())) } else { Err(AppError::Network(String::from_utf8_lossy(&out.stderr).to_string())) }
            }
        }
    }
}

fn curl_config_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Build a curl `--config` file: common options once, then one `upload-file` / `url`
/// pair per file. curl performs every pair in a single invocation (one login).
pub fn curl_batch_config(common: &[String], entries: &[(String, String)]) -> String {
    let mut out = String::new();
    for c in common {
        out.push_str(c);
        out.push('\n');
    }
    for (local, url) in entries {
        out.push_str(&format!("upload-file = \"{}\"\nurl = \"{}\"\n", curl_config_escape(local), curl_config_escape(url)));
    }
    out
}

fn map_cancel_io(e: std::io::Error) -> AppError {
    if e.kind() == std::io::ErrorKind::Interrupted {
        AppError::Invalid("Publish cancelled".into())
    } else {
        AppError::Io(e)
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
        let out = crate::publish::cancel::run_capture(&mut cmd).map_err(map_cancel_io)?;
        if !out.status.success() {
            if crate::publish::cancel::is_cancelled() {
                return Err(AppError::Invalid("Publish cancelled".into()));
            }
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

    fn run_curl_config(&self, cfg: &str) -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("curl.cfg");
        fs::write(&path, cfg)?;
        let mut cmd = Command::new("/usr/bin/curl");
        cmd.args(["--config", path.to_str().unwrap_or("")]);
        let out = crate::publish::cancel::run_capture(&mut cmd).map_err(map_cancel_io)?;
        if !out.status.success() {
            if crate::publish::cancel::is_cancelled() {
                return Err(AppError::Invalid("Publish cancelled".into()));
            }
            return Err(AppError::Command { cmd: "curl ftp".into(), message: format!("FTP login failed for {}@{}: {}", self.target.user, self.target.host, String::from_utf8_lossy(&out.stderr).trim()) });
        }
        Ok(())
    }

    fn ftp_curl(&self, extra: &[(&str, &str)], remote_path: &str, create_dirs: bool) -> Result<()> {
        let url = self.ftp_url(remote_path);
        let mut cmd = Command::new("/usr/bin/curl");
        cmd.args(["--silent", "--show-error", "--ssl-reqd", "--tlsv1.2"]);
        if create_dirs { cmd.arg("--ftp-create-dirs"); }
        cmd.args(["-u", &format!("{}:{}", self.target.user, self.password.clone().unwrap_or_default())]);
        for (k, v) in extra { cmd.args([k, v]); }
        cmd.arg(&url);
        let out = crate::publish::cancel::run_capture(&mut cmd).map_err(map_cancel_io)?;
        if !out.status.success() {
            if crate::publish::cancel::is_cancelled() {
                return Err(AppError::Invalid("Publish cancelled".into()));
            }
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
    fn curl_batch_config_uploads_every_pair_in_one_invocation() {
        // curl accepts repeated `upload-file` / `url` pairs in a --config file and
        // performs them in a single invocation (one login). Verify with file:// URLs.
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        let dst = dir.path().join("dst");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&dst).unwrap();
        let mut entries = Vec::new();
        for i in 0..3 {
            let s = src.join(format!("f{i}.txt"));
            fs::write(&s, format!("content-{i}")).unwrap();
            entries.push((s.to_string_lossy().to_string(), format!("file://{}/out{i}.txt", dst.display())));
        }
        let common = vec!["silent".to_string(), "show-error".to_string(), "create-dirs".to_string()];
        let cfg = curl_batch_config(&common, &entries);
        assert_eq!(cfg.matches("upload-file = ").count(), 3);
        assert_eq!(cfg.matches("url = ").count(), 3);
        let cfg_path = dir.path().join("c.cfg");
        fs::write(&cfg_path, &cfg).unwrap();
        let out = Command::new("/usr/bin/curl").args(["--config", cfg_path.to_str().unwrap()]).output().unwrap();
        assert!(out.status.success(), "curl failed: {}", String::from_utf8_lossy(&out.stderr));
        for i in 0..3 {
            assert_eq!(fs::read_to_string(dst.join(format!("out{i}.txt"))).unwrap(), format!("content-{i}"));
        }
        // Order is preserved: pairs appear in the given sequence.
        assert!(cfg.find("f0.txt").unwrap() < cfg.find("f1.txt").unwrap());
        // Quotes and backslashes are escaped inside config values.
        let esc = curl_batch_config(&[], &[("/tmp/a\"b".into(), "ftp://h/x".into())]);
        assert!(esc.contains("upload-file = \"/tmp/a\\\"b\""), "{esc}");
    }

    #[test]
    fn ftp_batches_are_chunked_by_fifty() {
        let chunks = |n: usize| (0..n).collect::<Vec<_>>().chunks(FTP_BATCH_SIZE).count();
        assert_eq!(chunks(120), 3);
        assert_eq!(chunks(50), 1);
        assert_eq!(chunks(51), 2);
        assert_eq!(FTP_BATCH_SIZE, 50);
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

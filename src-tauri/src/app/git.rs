//! Git client detection and source version management (ADR-0005 axis one).
//!
//! Everything here shells out to the system `git` binary; nothing runs if `git --version`
//! fails (the UI blocks git-dependent publishing with an install hint).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::domain::{AppError, Result};
use crate::publish::github::redact_token;
use crate::publish::manifest::{Change, ChangeAction};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitInfo {
    pub found: bool,
    pub path: String,
    pub version: String,
}

/// Detect the system Git client. Mirrors `hugo_detect` so Settings can show path + version.
pub fn detect_git() -> GitInfo {
    let out = Command::new("git").arg("--version").output();
    match out {
        Ok(o) if o.status.success() => {
            let version = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let path = Command::new("/usr/bin/which")
                .arg("git")
                .output()
                .ok()
                .map(|w| String::from_utf8_lossy(&w.stdout).trim().to_string())
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| "git".into());
            GitInfo { found: true, path, version }
        }
        _ => GitInfo { found: false, path: String::new(), version: String::new() },
    }
}

pub fn require_git() -> Result<()> {
    if detect_git().found {
        Ok(())
    } else {
        Err(AppError::Invalid("Git is not installed — run `xcode-select --install` (or install Git) and try again".into()))
    }
}

/// Credentials for a git network operation. Resolution order (ADR-0005): site SSH key >
/// site PAT > whatever the system already has (Keychain helper / ssh-agent).
#[derive(Debug, Clone, Default)]
pub struct GitAuth {
    pub token: Option<String>,
    pub key_path: Option<PathBuf>,
    pub passphrase: Option<String>,
}

impl GitAuth {
    /// How the diagnostics label the credential that was tried.
    pub fn using(&self) -> &'static str {
        if self.key_path.is_some() { "site SSH key" } else if self.token.is_some() { "site token" } else { "system credential" }
    }
}

fn quote_sh(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Write the askpass helper that feeds an SSH key passphrase without a terminal.
fn askpass_script() -> Result<PathBuf> {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::temp_dir().join(format!("hugokit-askpass-{}.sh", std::process::id()));
    let mut f = fs::File::create(&path)?;
    f.write_all(b"#!/bin/sh\nprintf '%s\\n' \"$HUGOKIT_SSH_PASSPHRASE\"\n")?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    Ok(path)
}

/// Apply SSH / token authentication to a git command. Returns a temp file to remove.
fn apply_auth(cmd: &mut Command, auth: &GitAuth) -> Option<PathBuf> {
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    let mut cleanup = None;
    if let Some(key) = &auth.key_path {
        let batch = if auth.passphrase.is_some() { "no" } else { "yes" };
        let mut ssh = format!("ssh -i {} -o IdentitiesOnly=yes -o BatchMode={batch} -o ConnectTimeout=10", quote_sh(&key.to_string_lossy()));
        if let Some(pass) = &auth.passphrase {
            if let Ok(script) = askpass_script() {
                cmd.env("SSH_ASKPASS", script.to_string_lossy().to_string());
                cmd.env("SSH_ASKPASS_REQUIRE", "force");
                cmd.env("DISPLAY", ":0");
                cmd.env("HUGOKIT_SSH_PASSPHRASE", pass);
                cleanup = Some(script);
                let _ = &mut ssh;
            }
        }
        cmd.env("GIT_SSH_COMMAND", ssh);
    } else if let Some(token) = &auth.token {
        // Same inline helper shape as publish::github: username + password, secret via env.
        cmd.env("GIT_TOKEN", token);
        cmd.args(["-c", "credential.helper=", "-c", &format!("credential.helper={}", token_helper())]);
    }
    cleanup
}

fn token_helper() -> String {
    format!("!f() {{ test \"$1\" = get && echo \"username={}\" && echo \"password=$GIT_TOKEN\"; }}; f", crate::publish::github::TOKEN_USERNAME)
}

/// Push URL for a repository field: a full URL/path is used as written; `owner/name`
/// becomes an SSH URL when a key is supplied, otherwise GitHub HTTPS.
pub fn push_url(repo: &str, auth: &GitAuth) -> String {
    let repo = repo.trim();
    if repo.contains("://") || repo.starts_with("git@") || repo.starts_with('/') || repo.starts_with('.') || repo.starts_with("file:") {
        return repo.to_string();
    }
    if auth.key_path.is_some() {
        format!("git@github.com:{repo}.git")
    } else {
        format!("https://github.com/{repo}.git")
    }
}

/// Effective repository & branch for the source-push axis: explicit values win, otherwise
/// the site's `origin` and current branch (falling back to `main`).
pub fn resolve_repo_branch(root: &Path, repo: &str, branch: &str) -> (String, String) {
    let mut repo = repo.trim().to_string();
    if repo.is_empty() {
        if let Ok(o) = Command::new("git").current_dir(root).args(["remote", "get-url", "origin"]).output() {
            if o.status.success() {
                repo = String::from_utf8_lossy(&o.stdout).trim().to_string();
            }
        }
    }
    let mut branch = branch.trim().to_string();
    if branch.is_empty() {
        if let Ok(o) = Command::new("git").current_dir(root).args(["rev-parse", "--abbrev-ref", "HEAD"]).output() {
            let b = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if o.status.success() && !b.is_empty() && b != "HEAD" {
                branch = b;
            }
        }
    }
    if branch.is_empty() {
        branch = "main".into();
    }
    (repo, branch)
}

fn run_git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").current_dir(dir).args(args).output()?;
    if !out.status.success() {
        return Err(AppError::Command {
            cmd: format!("git {}", args.join(" ")),
            message: format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn has_identity(root: &Path) -> bool {
    let name = run_git(root, &["config", "user.name"]).map(|v| !v.trim().is_empty()).unwrap_or(false);
    let email = run_git(root, &["config", "user.email"]).map(|v| !v.trim().is_empty()).unwrap_or(false);
    name && email
}

/// One local commit of all source changes (never `public/` or `.hugokit/`).
/// Returns `(made_commit, message)`. Initialises a repository when the site has none.
pub fn commit_local(root: &Path, message: &str) -> Result<(bool, String)> {
    require_git()?;
    let mut initialised = false;
    if !root.join(".git").exists() {
        run_git(root, &["init", "-q"])?;
        initialised = true;
    }
    let _ = crate::domain::site::ensure_gitignore(root);
    // `.gitignore` (ensured above) already keeps public/ and .hugokit/ out; excluding them on
    // the command line would make git refuse an explicitly named ignored path.
    run_git(root, &["add", "-A", "--", "."])?;
    let status = run_git(root, &["status", "--porcelain"])?;
    if status.is_empty() {
        return Ok((false, if initialised { "Initialised git repository — nothing to commit".into() } else { "Nothing new to commit".into() }));
    }
    let identity = has_identity(root);
    let mut args: Vec<String> = Vec::new();
    if !identity {
        args.extend(["-c", "user.name=HugoKit RS", "-c", "user.email=hugokit@users.noreply.github.com"].map(String::from));
    }
    args.extend(["commit".to_string(), "-q".to_string(), "-m".to_string(), message.to_string()]);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_git(root, &refs)?;
    let sha = run_git(root, &["rev-parse", "--short", "HEAD"]).unwrap_or_default();
    Ok((true, format!("Committed {sha} ({})", status.lines().count())))
}

/// Source files that would be committed right now, for the Changes panel.
pub fn source_changes(root: &Path) -> Vec<Change> {
    if !root.join(".git").exists() {
        return Vec::new();
    }
    let Ok(out) = Command::new("git").current_dir(root).args(["status", "--porcelain"]).output() else { return Vec::new(); };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut changes = Vec::new();
    for line in text.lines() {
        if line.len() < 4 {
            continue;
        }
        let code = &line[..2];
        let mut path = line[3..].trim().to_string();
        if let Some((_, after)) = path.split_once(" -> ") {
            path = after.to_string();
        }
        let path = path.trim_matches('"').to_string();
        let action = if code.contains('D') {
            ChangeAction::Delete
        } else if code.contains('?') || code.contains('A') {
            ChangeAction::Add
        } else {
            ChangeAction::Change
        };
        let size = fs::metadata(root.join(&path)).map(|m| m.len()).unwrap_or(0);
        changes.push(Change { path, action, size });
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    changes
}

/// Push `HEAD` to `branch` on the resolved repository using the given credentials.
pub fn push_source(root: &Path, repo: &str, branch: &str, auth: &GitAuth) -> Result<String> {
    require_git()?;
    if repo.trim().is_empty() {
        return Err(AppError::Invalid("No source repository configured — set a repository (or an origin remote) first".into()));
    }
    let url = push_url(repo, auth);
    let mut cmd = Command::new("git");
    cmd.current_dir(root);
    let cleanup = apply_auth(&mut cmd, auth);
    cmd.args(["push", &url, &format!("HEAD:{branch}")]);
    let out = cmd.output()?;
    if let Some(p) = cleanup {
        let _ = fs::remove_file(p);
    }
    if !out.status.success() {
        let msg = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let msg = auth.token.as_deref().map(|t| redact_token(&msg, t)).unwrap_or(msg);
        return Err(AppError::Command { cmd: format!("git push {}", url), message: with_push_hints(msg, repo) });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn with_push_hints(msg: String, repo: &str) -> String {
    let lower = msg.to_lowercase();
    let hint = if lower.contains("repository not found") || lower.contains("could not read from remote repository") && lower.contains("not found") {
        Some(format!("GitHub has no repository {repo} yet — create it on github.com (empty, without a README) and try again"))
    } else if lower.contains("fetch first") || lower.contains("non-fast-forward") || lower.contains("[rejected]") {
        Some(format!("{repo} already has commits this folder does not — clone it fresh (or pull) and push again"))
    } else if lower.contains("could not read username") || lower.contains("authentication failed") || lower.contains("permission denied") {
        Some("Authentication failed — configure a token or SSH key for this site under Publishing › Source management".into())
    } else {
        None
    };
    match hint {
        Some(h) => format!("{}\nHint: {h}", msg.trim()),
        None => msg.trim().to_string(),
    }
}

/// Result of the pre-save connectivity probe (`git ls-remote`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceDiagnosis {
    pub ok: bool,
    pub message: String,
    pub repo: String,
    pub branch: String,
    pub using: String,
}

/// Probe connectivity with the credentials at hand. Never panics, never blocks longer than
/// 15 seconds; failures are returned as `ok = false` with an actionable message.
pub fn diagnose(root: &Path, repo: &str, branch: &str, auth: &GitAuth) -> SourceDiagnosis {
    let (repo, branch) = resolve_repo_branch(root, repo, branch);
    let mut result = SourceDiagnosis { ok: false, message: String::new(), repo: repo.clone(), branch: branch.clone(), using: auth.using().to_string() };
    if !detect_git().found {
        result.message = "Git is not installed — run `xcode-select --install` first".into();
        return result;
    }
    if repo.is_empty() {
        result.message = "No repository given and the site has no origin remote".into();
        return result;
    }
    let url = push_url(&repo, auth);
    let mut cmd = Command::new("git");
    cmd.current_dir(root);
    let cleanup = apply_auth(&mut cmd, auth);
    cmd.args(["ls-remote", "--heads", &url]);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = cmd.spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            result.message = format!("could not run git: {e}");
            return result;
        }
    };
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out_t = std::thread::spawn(move || { let mut s = String::new(); let _ = stdout.read_to_string(&mut s); s });
    let err_t = std::thread::spawn(move || { let mut s = String::new(); let _ = stderr.read_to_string(&mut s); s });
    let started = Instant::now();
    let mut status = None;
    while started.elapsed() < Duration::from_secs(15) {
        match child.try_wait() {
            Ok(Some(s)) => { status = Some(s); break; }
            Ok(None) => std::thread::sleep(Duration::from_millis(120)),
            Err(_) => break,
        }
    }
    if status.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let stdout = out_t.join().unwrap_or_default();
    let stderr = err_t.join().unwrap_or_default();
    if let Some(p) = cleanup {
        let _ = fs::remove_file(p);
    }
    if status.is_none() {
        result.message = "Timed out after 15s — check the network/proxy, or configure a token or SSH key for this site".into();
        return result;
    }
    if status.map(|s| s.success()).unwrap_or(false) {
        let n = stdout.lines().count();
        result.ok = true;
        result.message = format!("Connected to {repo} ({n} branch{} on {branch})", if n == 1 { "" } else { "es" });
    } else {
        let raw = format!("{stderr}\n{stdout}");
        let raw = auth.token.as_deref().map(|t| redact_token(&raw, t)).unwrap_or(raw);
        let detail: Vec<&str> = raw.lines().map(str::trim).filter(|l| !l.is_empty()).take(3).collect();
        result.message = with_push_hints(detail.join(" · "), &repo).chars().take(400).collect();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_is_detected_on_this_machine() {
        let info = detect_git();
        assert!(info.found, "git should be installed in the dev environment");
        assert!(info.version.starts_with("git version"), "got {}", info.version);
    }

    #[test]
    fn push_url_uses_ssh_shorthand_only_when_a_key_is_given() {
        let mut auth = GitAuth::default();
        assert_eq!(push_url("me/site", &auth), "https://github.com/me/site.git");
        auth.key_path = Some(PathBuf::from("/tmp/key"));
        assert_eq!(push_url("me/site", &auth), "git@github.com:me/site.git");
        assert_eq!(push_url("git@github.com:me/site.git", &auth), "git@github.com:me/site.git");
    }

    #[test]
    fn local_commit_records_source_changes_and_skips_clean_tree() {
        if !detect_git().found { return; }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("content")).unwrap();
        fs::write(root.join("content/a.md"), "# A\n").unwrap();
        fs::write(root.join(".gitignore"), ".hugokit/\npublic/\n").unwrap();
        fs::create_dir_all(root.join(".hugokit")).unwrap();
        fs::write(root.join(".hugokit/site.json"), "{}").unwrap();
        let changes = source_changes(root);
        assert!(changes.is_empty(), "no repo yet → nothing to list");
        let (made, _) = commit_local(root, "Publish test").unwrap();
        assert!(made);
        let log = run_git(root, &["log", "--oneline", "-1"]).unwrap();
        assert!(log.contains("Publish test"), "{log}");
        // .hugokit and public are never committed.
        let files = run_git(root, &["ls-files"]).unwrap();
        assert!(files.contains("content/a.md"), "{files}");
        assert!(!files.contains(".hugokit"), "{files}");
        let (again, msg) = commit_local(root, "Publish again").unwrap();
        assert!(!again, "{msg}");
        // A new edit shows up in source_changes and is committed.
        fs::write(root.join("content/a.md"), "# A changed\n").unwrap();
        let changes = source_changes(root);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].action, ChangeAction::Change);
        let (made, _) = commit_local(root, "Publish edited").unwrap();
        assert!(made);
    }
}

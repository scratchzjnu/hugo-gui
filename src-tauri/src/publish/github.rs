use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::{AppError, Result};
use crate::hugo::command::{build_args, path_with_hugo_dir, BuildOptions};

pub const KEYCHAIN_SERVICE: &str = "hugokit-rs";
pub const KEYCHAIN_ACCOUNT: &str = "github-token";

/// L04: a GitHub token may only ever be attached to canonical github.com HTTPS URLs.
pub fn token_allowed_url(url: &str) -> bool {
    url.starts_with("https://github.com/") || url.starts_with("https://api.github.com/")
}

pub fn redact_token(text: &str, token: &str) -> String {
    if token.is_empty() { return text.to_string(); }
    text.replace(token, "***")
}

pub fn keychain_store(account: &str, secret: &str) -> Result<()> {
    let out = Command::new("/usr/bin/security")
        .args(["add-generic-password", "-U", "-a", account, "-s", KEYCHAIN_SERVICE, "-w", secret])
        .output()?;
    if !out.status.success() {
        return Err(AppError::Command { cmd: "security add-generic-password".into(), message: String::from_utf8_lossy(&out.stderr).to_string() });
    }
    Ok(())
}

pub fn keychain_load(account: &str) -> Result<Option<String>> {
    let out = Command::new("/usr/bin/security")
        .args(["find-generic-password", "-a", account, "-s", KEYCHAIN_SERVICE, "-w"])
        .output()?;
    if !out.status.success() { return Ok(None); }
    Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_string()))
}

pub fn keychain_delete(account: &str) -> Result<()> {
    let _ = Command::new("/usr/bin/security")
        .args(["delete-generic-password", "-a", account, "-s", KEYCHAIN_SERVICE])
        .output()?;
    Ok(())
}

pub fn store_github_token(token: &str) -> Result<()> {
    keychain_store(KEYCHAIN_ACCOUNT, token)
}

pub fn load_github_token() -> Result<Option<String>> {
    keychain_load(KEYCHAIN_ACCOUNT)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub interval: u64,
    pub expires_in: u64,
}

fn curl_post(url: &str, body: &str, content_type: &str) -> Result<String> {
    // No --fail: GitHub answers OAuth errors with a JSON body (e.g. `{"error":"Not Found"}`
    // for an unknown client id) and we want that message, not just curl's exit status.
    let out = Command::new("/usr/bin/curl")
        .args([
            "--silent", "--show-error", "--max-time", "30", "--write-out", "\n%{http_code}",
            "--retry", "3", "--retry-delay", "2", "--retry-all-errors",
            "-X", "POST", "-H", "Accept: application/json",
            "-H", &format!("Content-Type: {content_type}"), "-d", body, url,
        ])
        .output()?;
    if !out.status.success() {
        return Err(AppError::Network(format!("GitHub request failed: {}", String::from_utf8_lossy(&out.stderr))));
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (payload, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
    let code = code.trim();
    if !code.starts_with('2') {
        return Err(AppError::Network(format!("GitHub returned HTTP {code}: {payload}")));
    }
    Ok(payload.to_string())
}

/// API origin. Production always talks to api.github.com; tests may point it at a
/// loopback mock server to exercise the real HTTP calls end to end.
fn api_base() -> String {
    #[cfg(test)]
    if let Ok(v) = std::env::var("HUGOKIT_GITHUB_API_BASE") {
        if v.starts_with("http://127.0.0.1:") {
            return v;
        }
    }
    "https://api.github.com".to_string()
}

/// OAuth origin (device flow). Same test-only loopback override as `api_base`.
fn oauth_base() -> String {
    #[cfg(test)]
    if let Ok(v) = std::env::var("HUGOKIT_GITHUB_OAUTH_BASE") {
        if v.starts_with("http://127.0.0.1:") {
            return v;
        }
    }
    "https://github.com".to_string()
}

/// Resolve the OAuth App client id. GitHub only issues device codes to registered OAuth
/// Apps, so the app has no built-in id: `HUGOKIT_GITHUB_CLIENT_ID` wins (handy for tests and
/// launch scripts), otherwise the id saved in Settings (`configured`).
pub fn client_id_from(configured: Option<&str>) -> Result<String> {
    if let Ok(v) = std::env::var("HUGOKIT_GITHUB_CLIENT_ID") {
        let v = v.trim();
        if !v.is_empty() {
            return Ok(v.to_string());
        }
    }
    if let Some(v) = configured {
        let v = v.trim();
        if !v.is_empty() {
            return Ok(v.to_string());
        }
    }
    Err(AppError::Invalid(
        "GitHub sign-in is not configured: enter a GitHub OAuth App client id in Settings (or set HUGOKIT_GITHUB_CLIENT_ID)".into(),
    ))
}

pub fn client_id() -> Result<String> {
    client_id_from(None)
}

/// Start the GitHub OAuth device flow (scopes: repo, workflow).
pub fn start_device_flow() -> Result<DeviceCode> {
    start_device_flow_with(&client_id()?)
}

pub fn start_device_flow_with(cid: &str) -> Result<DeviceCode> {
    let body = format!("client_id={cid}&scope=repo%20workflow");
    let text = curl_post(&format!("{}/login/device/code", oauth_base()), &body, "application/x-www-form-urlencoded")?;
    let v: Value = serde_json::from_str(&text).map_err(|e| AppError::Network(format!("device code parse: {e}")))?;
    Ok(DeviceCode {
        device_code: v["device_code"].as_str().unwrap_or_default().to_string(),
        user_code: v["user_code"].as_str().unwrap_or_default().to_string(),
        verification_uri: v["verification_uri"].as_str().unwrap_or("https://github.com/login/device").to_string(),
        interval: v["interval"].as_u64().unwrap_or(5),
        expires_in: v["expires_in"].as_u64().unwrap_or(900),
    })
}

/// One device-flow poll; returns the token without persisting it. Test-only: the app path
/// goes through `poll_and_store_with`.
#[cfg(test)]
fn poll_device_token_raw(device: &DeviceCode) -> Result<Option<String>> {
    poll_device_token_with(&client_id()?, device)
}

pub fn poll_device_token_with(cid: &str, device: &DeviceCode) -> Result<Option<String>> {
    let body = format!("client_id={cid}&device_code={}&grant_type=urn:ietf:params:oauth:grant-type:device_code", device.device_code);
    let text = curl_post(&format!("{}/login/oauth/access_token", oauth_base()), &body, "application/x-www-form-urlencoded")?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if let Some(tok) = v["access_token"].as_str() {
        return Ok(Some(tok.to_string()));
    }
    match v["error"].as_str() {
        Some("authorization_pending") | Some("slow_down") => Ok(None),
        Some(other) => Err(AppError::Network(format!("GitHub sign-in: {other}"))),
        None => Ok(None),
    }
}

pub fn poll_device_token(device: &DeviceCode) -> Result<Option<String>> {
    poll_and_store_with(&client_id()?, device)
}

/// One poll with an explicit client id; stores the token in the Keychain on success.
pub fn poll_and_store_with(cid: &str, device: &DeviceCode) -> Result<Option<String>> {
    match poll_device_token_with(cid, device)? {
        Some(tok) => {
            store_github_token(&tok)?;
            Ok(Some(tok))
        }
        None => Ok(None),
    }
}

/// The signed-in account behind `token`, read from the real GitHub API (`GET /user`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AccountStatus {
    pub login: String,
    pub name: Option<String>,
}

pub fn signed_in_account(token: &str) -> Result<AccountStatus> {
    let me = github_api("GET", "/user", token)?;
    let login = me["login"].as_str().unwrap_or_default().to_string();
    if login.is_empty() {
        return Err(AppError::Network("GET /user returned no login".into()));
    }
    let name = me["name"].as_str().map(|s| s.to_string());
    Ok(AccountStatus { login, name })
}

/// Check a pasted personal access token before anything is written to the Keychain.
/// Obvious paste accidents (empty, whitespace inside) are refused without a request;
/// everything else is decided by GitHub itself through `GET /user`.
pub fn verify_personal_token(token: &str) -> Result<AccountStatus> {
    let t = token.trim();
    if t.is_empty() {
        return Err(AppError::Invalid("Paste a GitHub token first".into()));
    }
    if t.chars().any(char::is_whitespace) {
        return Err(AppError::Invalid("A GitHub token never contains spaces or line breaks — paste only the token".into()));
    }
    signed_in_account(t).map_err(|e| {
        // AppError's Display already prefixes "network error: "; do not stack two of them.
        let reason = e.to_string();
        let reason = reason.strip_prefix("network error: ").unwrap_or(&reason).to_string();
        AppError::Network(format!("GitHub rejected the token: {reason}"))
    })
}

/// GET/POST the GitHub REST API. An empty `token` sends no Authorization header, which is
/// enough for public read-only endpoints (Actions runs of public repos); authenticated
/// calls carry the bearer token and are pinned to the canonical api.github.com origin.
pub fn github_api(method: &str, path: &str, token: &str) -> Result<Value> {
    let base = api_base();
    let url = format!("{base}{path}");
    if base == "https://api.github.com" {
        if !token_allowed_url(&url) {
            return Err(AppError::Invalid("refusing to send GitHub token to non-GitHub URL".into()));
        }
    } else if !url.starts_with("http://127.0.0.1:") {
        return Err(AppError::Invalid("refusing to send GitHub token to a non-loopback test endpoint".into()));
    }
    let mut cmd = Command::new("/usr/bin/curl");
    // `--fail-with-body` keeps GitHub's own explanation on stdout for non-2xx answers:
    // "HTTP 403: API rate limit exceeded …" tells the user what to do, a bare status code not.
    cmd.args(["--fail-with-body", "--silent", "--show-error", "--max-time", "30", "--retry", "3", "--retry-delay", "2", "-X", method]);
    if !token.is_empty() {
        cmd.args(["-H", &format!("Authorization: Bearer {token}")]);
    }
    cmd.args(["-H", "Accept: application/vnd.github+json", "-H", "User-Agent: hugokit-rs", &url]);
    let out = cmd.output()?;
    if !out.status.success() {
        let status_line = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let body = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detail = if body.is_empty() { status_line } else { format!("{status_line}: {body}") };
        return Err(AppError::Network(redact_token(&detail, token)));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| AppError::Network(format!("GitHub API JSON: {e}")))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum GitHubStrategy {
    GitHubActions,
    BuiltSiteBranch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubPagesTarget {
    pub repo: String, // owner/name
    pub branch: String,
    pub strategy: GitHubStrategy,
    pub base_url: String,
}

/// Compute the GitHub Pages address for a repository (user/org site at root, others under /repo/).
pub fn expected_pages_url(repo: &str) -> String {
    let (owner, name) = repo.split_once('/').unwrap_or(("user", repo));
    if name.eq_ignore_ascii_case(&format!("{owner}.github.io")) {
        format!("https://{owner}.github.io/")
    } else {
        format!("https://{owner}.github.io/{name}/")
    }
}

pub fn workflow_yaml(hugo_version: &str, opts: &BuildOptions) -> Result<String> {
    let args = build_args(opts)?;
    let args_str = args.join(" ");
    Ok(format!(
        "name: Deploy Hugo site to Pages\n\n# Managed by HugoKit RS\non:\n  push:\n    branches: [\"${{{{ github.event.repository.default_branch }}}}\"]\n  workflow_dispatch:\n\npermissions:\n  contents: read\n  pages: write\n  id-token: write\n\nconcurrency:\n  group: \"pages\"\n  cancel-in-progress: false\n\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - name: Setup Hugo\n        run: |\n          wget -O hugo.deb https://github.com/gohugoio/hugo/releases/download/v{hugo_version}/hugo_{hugo_version}_linux-amd64.deb\n          sudo dpkg -i hugo.deb\n      - name: Build\n        run: hugo {args_str}\n      - uses: actions/upload-pages-artifact@v3\n        with:\n          path: ./public\n  deploy:\n    environment:\n      name: github-pages\n      url: ${{{{ steps.deployment.outputs.page_url }}}}\n    runs-on: ubuntu-latest\n    needs: build\n    steps:\n      - id: deployment\n        uses: actions/deploy-pages@v4\n"
    ))
}

fn run_git(dir: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir).args(args);
    let out = crate::publish::cancel::run_capture(&mut cmd).map_err(|e| {
        if e.kind() == std::io::ErrorKind::Interrupted {
            AppError::Invalid("Publish cancelled".into())
        } else {
            AppError::Io(e)
        }
    })?;
    if !out.status.success() {
        if crate::publish::cancel::is_cancelled() {
            return Err(AppError::Invalid("Publish cancelled".into()));
        }
        return Err(AppError::Command { cmd: format!("git {}", args.join(" ")), message: String::from_utf8_lossy(&out.stderr).to_string() });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Author/committer identity used only when git cannot resolve one from the user's own
/// configuration (a fresh Mac): `git commit` otherwise stops with "Author identity
/// unknown" and the push never happens. A configured identity always takes precedence.
const FALLBACK_GIT_IDENTITY: [&str; 4] = ["-c", "user.name=HugoKit RS", "-c", "user.email=hugokit@users.noreply.github.com"];

fn git_has_identity(site_root: &Path) -> bool {
    let name = run_git(site_root, &["config", "user.name"]).map(|v| !v.trim().is_empty()).unwrap_or(false);
    let email = run_git(site_root, &["config", "user.email"]).map(|v| !v.trim().is_empty()).unwrap_or(false);
    name && email
}

/// Arguments for the publish commit, with the fallback identity spliced in when needed.
fn commit_args(has_identity: bool, message: &str) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if !has_identity {
        args.extend(FALLBACK_GIT_IDENTITY.iter().map(|s| s.to_string()));
    }
    args.extend(["commit".to_string(), "-q".to_string(), "-m".to_string(), message.to_string()]);
    args
}

pub const WORKFLOW_PATH: &str = ".github/workflows/hugo-deploy.yml";
/// File name GitHub's runs API accepts as the workflow id; must be the file name of
/// `WORKFLOW_PATH` (asserted by a unit test).
pub const WORKFLOW_FILE_NAME: &str = "hugo-deploy.yml";
pub const WORKFLOW_MARKER: &str = "Managed by HugoKit RS";

/// Prepare the folder for a GitHub Pages target: git init, origin, .gitignore, baseURL, workflow, Pages on.
/// Nothing is pushed. Returns the list of actions taken.
pub fn prepare_github_target(site_root: &Path, target: &GitHubPagesTarget, token: Option<&str>) -> Result<Vec<String>> {
    let mut actions = Vec::new();
    if !site_root.join(".git").exists() {
        run_git(site_root, &["init", "-q"])?;
        actions.push("Initialised git repository".into());
    }
    let remote_url = format!("https://github.com/{}.git", target.repo);
    let _ = run_git(site_root, &["remote", "set-url", "origin", &remote_url])
        .or_else(|_| run_git(site_root, &["remote", "add", "origin", &remote_url]))?;
    actions.push(format!("Set origin to {remote_url}"));
    crate::domain::site::ensure_gitignore(site_root)?;
    actions.push("Kept public/ and .hugokit/ out of Git".into());

    // baseURL
    let doc = crate::config::edit::load_config(site_root)?;
    let ctx = crate::check::fixes::FixContext { base_url: Some(target.base_url.clone()), ..Default::default() };
    crate::check::fixes::apply_fix(site_root, "baseurl", &ctx)?;
    actions.push(format!("Set baseURL to {}", target.base_url));

    if target.strategy == GitHubStrategy::GitHubActions {
        let wf = site_root.join(WORKFLOW_PATH);
        if wf.exists() {
            let existing = fs::read_to_string(&wf)?;
            assert_workflow_owned(&existing)?;
        }
        if let Some(parent) = wf.parent() { fs::create_dir_all(parent)?; }
        let version = crate::hugo::detect::detect_hugo().map(|h| h.version).unwrap_or_else(|| "0.160.1".into());
        let wf_body = workflow_yaml(&version, &BuildOptions::default())?;
        if fs::read_to_string(&wf).ok().as_deref() != Some(wf_body.as_str()) {
            let store = crate::domain::snapshot::SnapshotStore::default();
            store.write_file(site_root, Path::new(WORKFLOW_PATH), wf_body.as_bytes(), "Write GitHub Actions workflow")?;
            actions.push("Wrote .github/workflows/hugo-deploy.yml".into());
        }
    }
    if let Some(token) = token {
        // Enable GitHub Pages on the repository.
        let pages = github_api("GET", &format!("/repos/{}/pages", target.repo), token);
        match pages {
            Ok(_) => {}
            Err(_) => {
                let out = Command::new("/usr/bin/curl")
                    .args([
                        "--silent", "--show-error", "--max-time", "30", "-X", "POST",
                        "-H", &format!("Authorization: Bearer {token}"), "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: hugokit-rs",
                        "-d", &format!("{{\"build_type\":\"{}\",\"source\":{{\"branch\":\"{}\",\"path\":\"/\"}}}}",
                            if target.strategy == GitHubStrategy::GitHubActions { "workflow" } else { "legacy" }, target.branch),
                        &format!("{}/repos/{}/pages", api_base(), target.repo),
                    ])
                    .output()?;
                if out.status.success() {
                    actions.push("Turned GitHub Pages on".into());
                }
            }
        }
    }
    let _ = doc;
    Ok(actions)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PublishResult {
    pub ok: bool,
    pub steps: Vec<String>,
    pub message: String,
    pub live_ok: Option<bool>,
}


/// Replace the whole `gh-pages` branch with the contents of `build_dir` using a throwaway repo, so
/// nothing from the source branch (or stale build output) leaks into the published branch.
fn force_replace_gh_pages(build_dir: &Path, remote: &str, token: Option<&str>) -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let tmp_path = tmp.path();
    Command::new("git").current_dir(tmp_path).args(["init", "-q"]).output()?;
    let copy_status = Command::new("/bin/cp").args(["-R", &format!("{}/.", build_dir.display()), tmp_path.to_str().unwrap_or("")]).status()?;
    if !copy_status.success() { return Err(AppError::Invalid("copy build failed".into())); }
    run_git(tmp_path, &["add", "-A"])?;
    run_git(tmp_path, &["-c", "user.email=hugokit@local", "-c", "user.name=HugoKit", "commit", "-q", "-m", "Publish"])?;
    run_git(tmp_path, &["remote", "add", "origin", remote])?;
    git_with_token(tmp_path, &["push", "--force", "origin", "HEAD:gh-pages"], token)?;
    Ok(())
}

/// A workflow file may only be overwritten when HugoKit RS wrote it first.
fn assert_workflow_owned(existing: &str) -> Result<()> {
    if existing.contains(WORKFLOW_MARKER) {
        Ok(())
    } else {
        Err(AppError::Conflict("The existing GitHub Actions workflow is not managed by HugoKit".into()))
    }
}

/// Ensure the configured git push destination is the target repository (never push elsewhere).
pub fn assert_push_target(site_root: &Path, repo: &str) -> Result<()> {
    let expected = format!("https://github.com/{}.git", repo);
    if let Ok(url) = run_git(site_root, &["remote", "get-url", "origin"]) {
        let normalized = url.trim().trim_end_matches('/').trim_end_matches(".git").to_string();
        let exp_norm = expected.trim_end_matches(".git").to_string();
        if !normalized.eq_ignore_ascii_case(&exp_norm) && !url.starts_with("git@github.com:") {
            return Err(AppError::Conflict(format!("Git would push the source to {url}, not {repo}")));
        }
    }
    Ok(())
}

/// Username paired with a token in the credential helper. GitHub accepts any non-empty
/// username when the password is a token; `x-access-token` is the documented one for
/// installation/access tokens and works for OAuth and personal tokens as well.
pub const TOKEN_USERNAME: &str = "x-access-token";

/// The inline credential helper handed to git. It must answer the `get` query with both
/// `username=` and `password=`: git refuses a helper reply that has no username for a URL
/// without one ("could not read Username for 'https://github.com'"), which is exactly the
/// shape of `https://github.com/<owner>/<repo>.git`. The secret travels in the environment
/// (`GIT_TOKEN`), never on the command line, and the helper is the only credential helper
/// configured for the call (`credential.helper=` clears system/global ones first).
fn credential_helper() -> String {
    format!("!f() {{ test \"$1\" = get && echo \"username={TOKEN_USERNAME}\" && echo \"password=$GIT_TOKEN\"; }}; f")
}

/// Run git in `site_root`, optionally authenticating with `token` through `credential_helper`.
/// Callers must make sure the push target is github.com (`assert_push_target`).
pub fn git_with_token(site_root: &Path, args: &[&str], token: Option<&str>) -> Result<String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(site_root);
    match token {
        Some(t) => {
            // Only ever supply the token via an inline credential helper. `-c` is a git
            // option and must precede the subcommand: appended after `push <url> …` git
            // reads it as a push flag and exits with the usage text.
            cmd.env("GIT_TERMINAL_PROMPT", "0");
            cmd.args(["-c", "credential.helper=", "-c", &format!("credential.helper={}", credential_helper())]);
            cmd.args(args);
            cmd.env("GIT_TOKEN", t);
        }
        None => {
            cmd.args(args);
        }
    }
    let out = cmd.output()?;
    if !out.status.success() {
        let msg = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let redacted = token.map(|t| redact_token(&msg, t)).unwrap_or(msg);
        return Err(AppError::Command { cmd: format!("git {}", args.join(" ")), message: redacted });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Publish to GitHub Pages. GitHubActions: commit + push source, then follow the workflow run.
/// BuiltSiteBranch: build locally and force-replace gh-pages with the result.
pub fn publish_github_pages(site_root: &Path, target: &GitHubPagesTarget, token: Option<&str>) -> Result<PublishResult> {
    let mut steps = Vec::new();
    assert_push_target(site_root, &target.repo)?;
    match target.strategy {
        GitHubStrategy::GitHubActions => {
            run_git(site_root, &["add", "-A", "--", ".", ":!public", ":!.hugokit"])?;
            let status = run_git(site_root, &["status", "--porcelain"])?;
            let msg = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            if !status.is_empty() {
                let args = commit_args(git_has_identity(site_root), &msg);
                let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                run_git(site_root, &refs)?;
                steps.push("Committed changes".into());
            } else {
                steps.push("Nothing new to commit".into());
            }
            git_with_token(site_root, &["push", "origin", &format!("HEAD:{}", target.branch)], token)?;
            steps.push(format!("Pushed to {}", target.branch));
            if let Some(tok) = token {
                let sha = run_git(site_root, &["rev-parse", "HEAD"])?;
                let run_status = poll_workflow_run(&target.repo, &sha, tok, 60, Duration::from_secs(5))?;
                steps.push(format!("GitHub Actions: {run_status}"));
                if run_status.starts_with("failed") {
                    return Ok(PublishResult { ok: false, steps, message: format!("GitHub Actions build failed ({run_status})"), live_ok: None });
                }
            }
            let live_ok = check_live(&target.base_url);
            Ok(PublishResult { ok: true, steps, message: "Published".into(), live_ok })
        }
        GitHubStrategy::BuiltSiteBranch => {
            let build_dir = site_root.join(".hugokit").join("build-gh-pages");
            if build_dir.exists() { fs::remove_dir_all(&build_dir)?; }
            fs::create_dir_all(&build_dir)?;
            let hugo = crate::hugo::detect::detect_hugo().ok_or(AppError::HugoNotFound)?;
            let opts = BuildOptions {
                base_url: Some(target.base_url.clone()),
                destination: Some(build_dir.to_string_lossy().to_string()),
                ..Default::default()
            };
            let args = build_args(&opts)?;
            let out = Command::new(&hugo.path)
                .current_dir(site_root)
                .args(&args)
                .env("PATH", path_with_hugo_dir(&hugo.path))
                .output()?;
            if !out.status.success() {
                return Err(AppError::Command { cmd: "hugo build".into(), message: String::from_utf8_lossy(&out.stderr).to_string() });
            }
            steps.push("Built site on this Mac".into());
            // Push build output to gh-pages via a temporary repository (replaces everything on that branch).
            let remote = format!("https://github.com/{}.git", target.repo);
            force_replace_gh_pages(&build_dir, &remote, token)?;
            steps.push("Replaced gh-pages with the built site".into());
            let live_ok = check_live(&target.base_url);
            Ok(PublishResult { ok: true, steps, message: "Published".into(), live_ok })
        }
    }
}

/// Poll the newest run of the workflow HugoKit manages (`hugo-deploy.yml`) for `sha` until
/// it completes or attempts run out.
/// Returns "success", "failed (…)", or "no run found".
pub fn poll_workflow_run(repo: &str, sha: &str, token: &str, attempts: u32, interval: Duration) -> Result<String> {
    poll_workflow_run_for(repo, WORKFLOW_FILE_NAME, sha, token, attempts, interval)
}

/// Same as `poll_workflow_run` for an explicit workflow file name. GitHub's unfiltered
/// `actions/runs?head_sha=` mixes every workflow on the commit, so on a repository with
/// other CI workflows the first run is not necessarily the Hugo deploy — the workflow-scoped
/// endpoint keeps the reported status about our deploy only.
pub fn poll_workflow_run_for(repo: &str, workflow_file: &str, sha: &str, token: &str, attempts: u32, interval: Duration) -> Result<String> {
    let mut run_status = String::from("no run found");
    for attempt in 0..attempts {
        let runs = github_api("GET", &format!("/repos/{repo}/actions/workflows/{workflow_file}/runs?head_sha={sha}&per_page=5"), token)?;
        if let Some(run) = runs["workflow_runs"].as_array().and_then(|a| a.first()) {
            let status = run["status"].as_str().unwrap_or("");
            let conclusion = run["conclusion"].as_str().unwrap_or("");
            if status == "completed" {
                run_status = if conclusion == "success" { "success".into() } else { format!("failed ({conclusion})") };
                break;
            }
        }
        if attempt + 1 < attempts {
            std::thread::sleep(interval);
        }
    }
    Ok(run_status)
}

pub fn check_live(url: &str) -> Option<bool> {
    if url.is_empty() { return None; }
    let out = Command::new("/usr/bin/curl")
        .args(["--silent", "--output", "/dev/null", "--write-out", "%{http_code}", "--max-time", "15", "--location", url])
        .output()
        .ok()?;
    let code = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Some(code.starts_with('2') || code.starts_with('3'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curl_post_surfaces_the_http_error_body() {
        // Loopback server answering like github.com does for an unknown client id.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            use std::io::{Read, Write};
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: 21\r\nConnection: close\r\n\r\n{\"error\":\"Not Found\"}");
            }
        });
        let err = curl_post(&format!("http://{addr}/login/device/code"), "client_id=bad", "application/x-www-form-urlencoded").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("HTTP 404") && msg.contains("Not Found"), "got {msg}");
        handle.join().unwrap();
    }

    #[test]
    #[ignore = "network: calls the real github.com OAuth endpoint with a placeholder client id"]
    fn real_github_device_endpoint_rejects_unknown_client() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("HUGOKIT_GITHUB_CLIENT_ID", "00000000000000000000");
        let err = start_device_flow().unwrap_err();
        std::env::remove_var("HUGOKIT_GITHUB_CLIENT_ID");
        let msg = err.to_string();
        // github.com itself answered (404 for an unregistered app), proving the request path
        // reaches the real OAuth endpoint and the answer is decoded into a readable error.
        assert!(msg.contains("HTTP 404") && msg.contains("Not Found"), "unexpected reply: {msg}");
    }

    #[test]
    #[ignore = "network: polls the real github.com access_token endpoint with a placeholder client id"]
    fn real_github_access_token_endpoint_rejects_unknown_client() {
        // The polling leg of the device flow (POST /login/oauth/access_token) with the same
        // body shape the app sends: github.com answers 404 for an unregistered app, proving
        // the poll request reaches the real token endpoint and its reply is decoded.
        let device = DeviceCode {
            device_code: "0".repeat(40),
            user_code: "AAAA-BBBB".into(),
            verification_uri: "https://github.com/login/device".into(),
            interval: 5,
            expires_in: 900,
        };
        let err = poll_device_token_with("00000000000000000000", &device).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("HTTP 404") && msg.contains("Not Found"), "unexpected reply: {msg}");
    }

    #[test]
    fn github_api_error_carries_githubs_own_explanation() {
        use std::io::{Read, Write};
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // A 403 from api.github.com (anonymous rate limit exhausted) used to surface as
        // "curl: (56) … error: 403" only; the JSON body names the cause and the fix.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];
            let _ = stream.read(&mut buf);
            let body = r#"{"message":"API rate limit exceeded for 1.2.3.4.","documentation_url":"https://docs.github.com/rest"}"#;
            let _ = stream.write_all(format!("HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes());
        });
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", format!("http://{addr}"));
        let err = github_api("GET", "/repos/you/blog/actions/workflows/hugo-deploy.yml/runs", "gho_secret_value").unwrap_err().to_string();
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        handle.join().unwrap();
        assert!(err.contains("403") && err.contains("API rate limit exceeded"), "{err}");
        assert!(!err.contains("gho_secret_value"), "token leaked: {err}");
    }

    #[test]
    fn token_only_for_canonical_github() {
        assert!(token_allowed_url("https://github.com/a/b.git"));
        assert!(token_allowed_url("https://api.github.com/repos/a/b"));
        assert!(!token_allowed_url("https://github.com.evil.com/a/b"));
        assert!(!token_allowed_url("http://github.com/a/b"));
        assert!(!token_allowed_url("https://gitlab.com/a/b"));
    }

    #[test]
    fn client_id_comes_from_env_first_then_saved_settings() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("HUGOKIT_GITHUB_CLIENT_ID");
        // Saved in Settings when no env override: a user who registers an OAuth App can sign in.
        assert_eq!(client_id_from(Some(" Ov23liSavedId ")).unwrap(), "Ov23liSavedId");
        // Blank settings and no env: actionable error naming Settings.
        let err = client_id_from(Some("   ")).unwrap_err().to_string();
        assert!(err.contains("Settings"), "{err}");
        assert!(client_id_from(None).is_err());
        // Env override wins over saved settings (tests, launch scripts).
        std::env::set_var("HUGOKIT_GITHUB_CLIENT_ID", "env-id");
        assert_eq!(client_id_from(Some("saved-id")).unwrap(), "env-id");
        std::env::remove_var("HUGOKIT_GITHUB_CLIENT_ID");
    }

    #[test]
    fn account_status_reads_the_login_from_the_user_endpoint() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (base, handle) = mock_json_server(vec![r#"{"login":"octocat","name":"Octo Cat"}"#]);
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", &base);
        let me = signed_in_account("gho_test_token_123").unwrap();
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        handle.join().unwrap();
        assert_eq!(me, AccountStatus { login: "octocat".into(), name: Some("Octo Cat".into()) });
        // A payload without a login is an error, not a blank account.
        let (base, handle) = mock_json_server(vec![r#"{"message":"Bad credentials"}"#]);
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", &base);
        let err = signed_in_account("gho_bad").unwrap_err().to_string();
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        handle.join().unwrap();
        assert!(err.contains("no login"), "{err}");
    }

    #[test]
    fn personal_token_is_verified_against_github_before_use() {
        use std::io::{Read, Write};
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for bad in ["", "   ", "ghp_two words", "ghp_line\nbreak"] {
            let err = verify_personal_token(bad).unwrap_err().to_string();
            assert!(err.contains("token") || err.contains("token"), "{err}");
        }
        // A good token is accepted with the account GitHub reports for it.
        let (base, handle) = mock_json_server(vec![r#"{"login":"octocat","name":"Octo Cat"}"#]);
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", &base);
        let acct = verify_personal_token("  ghp_validToken123  ").unwrap();
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        handle.join().unwrap();
        assert_eq!(acct, AccountStatus { login: "octocat".into(), name: Some("Octo Cat".into()) });

        // A token GitHub refuses (401 Bad credentials) is an error that says so.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let body = r#"{"message":"Bad credentials"}"#;
            let _ = stream.write_all(format!("HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes());
            req
        });
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", format!("http://{addr}"));
        let err = verify_personal_token("ghp_revokedToken").unwrap_err().to_string();
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        let req = handle.join().unwrap();
        assert!(req.starts_with("GET /user"), "request was: {req}");
        assert!(req.contains("Authorization: Bearer ghp_revokedToken"), "token was not sent as bearer: {req}");
        assert!(err.contains("rejected") && err.contains("401") && err.contains("Bad credentials"), "{err}");
        assert!(!err.contains("network error: network error"), "stacked prefix: {err}");
        assert_eq!(err.matches("network error: ").count(), 1, "{err}");
    }

    #[test]
    fn pages_url_matches_repo_kind() {
        assert_eq!(expected_pages_url("you/you.github.io"), "https://you.github.io/");
        assert_eq!(expected_pages_url("you/my-blog"), "https://you.github.io/my-blog/");
    }

    #[test]
    fn workflow_embeds_version_and_flags() {
        let o = BuildOptions { minify: true, gc: true, ..Default::default() };
        let y = workflow_yaml("0.160.1", &o).unwrap();
        assert!(y.contains("hugo_0.160.1_linux-amd64.deb"));
        assert!(y.contains("hugo --gc --minify"));
        assert!(y.contains("Managed by HugoKit RS"));
    }

    #[test]
    fn redacts_tokens_from_messages() {
        let msg = "fatal: unable to access https://ghp_secret@github.com/";
        assert!(!redact_token(msg, "ghp_secret").contains("ghp_secret"));
    }

    #[test]
    fn credential_helper_answers_git_with_a_username_and_the_token() {
        use std::io::Write;
        // Regression: a helper printing only `password=` is refused by git for a URL that
        // carries no username — which is exactly `https://github.com/<owner>/<repo>.git` — so
        // every authenticated push died with "could not read Username for 'https://github.com'"
        // before any credential was sent. `git credential fill` is git's own credential
        // protocol and needs no network.
        let mut child = Command::new("git")
            .args(["-c", "credential.helper=", "-c", &format!("credential.helper={}", credential_helper()), "credential", "fill"])
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_TOKEN", "gho_unit_token_123")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.as_mut().unwrap().write_all(b"protocol=https\nhost=github.com\npath=you/blog.git\n\n").unwrap();
        let out = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        assert!(out.status.success(), "git credential fill failed: {}", String::from_utf8_lossy(&out.stderr));
        assert!(stdout.contains(&format!("username={TOKEN_USERNAME}")), "missing username: {stdout}");
        assert!(stdout.contains("password=gho_unit_token_123"), "missing token: {stdout}");
        // A non-`get` query (store/erase) must stay silent so nothing is echoed back to logs.
        let erase = Command::new("git")
            .args(["-c", "credential.helper=", "-c", &format!("credential.helper={}", credential_helper()), "credential", "reject"])
            .env("GIT_TOKEN", "gho_unit_token_123")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut erase = erase;
        erase.stdin.as_mut().unwrap().write_all(b"protocol=https\nhost=github.com\n\n").unwrap();
        let out = erase.wait_with_output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).trim().is_empty(), "helper answered a non-get query");
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git").current_dir(dir).args(args).output().unwrap();
        assert!(out.status.success(), "git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn git_with_token_passes_its_options_before_the_subcommand() {
        let tmp = tempfile::tempdir().unwrap();
        git(tmp.path(), &["init", "-q"]);
        // Regression: the `-c credential.helper=…` options were appended after the caller's
        // arguments, i.e. after `push <url> <refspec>`. git parsed them as push flags and
        // exited with its usage text, so a signed-in publish never reached the remote.
        let through = git_with_token(tmp.path(), &["config", "--get", "credential.helper"], Some("gho_tok")).unwrap();
        assert!(through.contains("password=$GIT_TOKEN") && through.contains("username=x-access-token"), "{through}");
        assert_eq!(git_with_token(tmp.path(), &["rev-parse", "--is-inside-work-tree"], Some("gho_tok")).unwrap(), "true");
        // Without a token the subcommand runs unchanged and no helper is configured.
        assert_eq!(git_with_token(tmp.path(), &["rev-parse", "--is-inside-work-tree"], None).unwrap(), "true");
        // A tokenless call leaves the user's own git configuration alone.
        let plain = git_with_token(tmp.path(), &["config", "--get", "credential.helper"], None).unwrap_or_default();
        assert!(!plain.contains("$GIT_TOKEN"), "tokenless run picked up the inline helper: {plain}");
    }

    #[test]
    fn publish_commit_falls_back_when_git_has_no_identity() {
        let tmp = tempfile::tempdir().unwrap();
        git(tmp.path(), &["init", "-q"]);
        fs::write(tmp.path().join("index.md"), "hello").unwrap();
        git(tmp.path(), &["add", "-A"]);
        // A fresh Mac: no system/global identity. `user.useConfigOnly` exposes the failure
        // mode publishing would hit instead of git guessing name@hostname silently.
        let bare_env = |cmd: &mut Command| {
            cmd.current_dir(tmp.path()).env("HOME", tmp.path()).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1");
            cmd.args(["-c", "user.useConfigOnly=true"]);
        };
        let mut plain = Command::new("git");
        bare_env(&mut plain);
        let out = plain.args(["commit", "-q", "--allow-empty", "-m", "plain"]).output().unwrap();
        assert!(!out.status.success(), "expected git to demand an identity here");
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(err.contains("Author identity unknown") || err.contains("Please tell me who you are"), "{err}");

        let args = commit_args(false, "2026-12-30 12:00:00");
        let mut cmd = Command::new("git");
        bare_env(&mut cmd);
        let out = cmd.args(&args).output().unwrap();
        assert!(out.status.success(), "fallback commit failed: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(git(tmp.path(), &["log", "-1", "--format=%an <%ae>"]), "HugoKit RS <hugokit@users.noreply.github.com>");
        assert_eq!(git(tmp.path(), &["log", "-1", "--format=%s"]), "2026-12-30 12:00:00");
        // A configured identity is left untouched: no -c overrides are added.
        assert_eq!(commit_args(true, "m"), vec!["commit", "-q", "-m", "m"]);
    }

    #[test]
    fn gh_pages_branch_is_replaced_from_build_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let bare = root.join("remote.git");
        assert!(Command::new("git").args(["init", "--bare", "-q", bare.to_str().unwrap()]).status().unwrap().success());
        // Seed an existing gh-pages branch with stale content.
        let seed = root.join("seed");
        fs::create_dir_all(&seed).unwrap();
        git(&seed, &["init", "-q"]);
        git(&seed, &["config", "user.email", "t@example.com"]);
        git(&seed, &["config", "user.name", "T"]);
        fs::write(seed.join("old.html"), "stale").unwrap();
        git(&seed, &["add", "-A"]);
        git(&seed, &["commit", "-q", "-m", "old"]);
        git(&seed, &["push", "-q", bare.to_str().unwrap(), "HEAD:gh-pages"]);

        let build = root.join("build");
        fs::create_dir_all(build.join("posts")).unwrap();
        fs::write(build.join("index.html"), "<h1>fresh</h1>").unwrap();
        fs::write(build.join("posts/a.html"), "post").unwrap();
        force_replace_gh_pages(&build, bare.to_str().unwrap(), None).unwrap();

        let files = String::from_utf8(
            Command::new("git").args(["--git-dir", bare.to_str().unwrap(), "ls-tree", "-r", "--name-only", "gh-pages"]).output().unwrap().stdout,
        ).unwrap();
        let lines: Vec<&str> = files.lines().collect();
        assert!(lines.contains(&"index.html"), "missing index.html in {lines:?}");
        assert!(lines.contains(&"posts/a.html"), "missing posts/a.html in {lines:?}");
        assert!(!lines.contains(&"old.html"), "stale file survived: {lines:?}");
        let subject = git(root, &["--git-dir", bare.to_str().unwrap(), "log", "-1", "--format=%s", "gh-pages"]);
        assert_eq!(subject, "Publish");
        // Pushing again stays a single-commit branch (force replace, not append).
        fs::write(build.join("index.html"), "<h1>second</h1>").unwrap();
        force_replace_gh_pages(&build, bare.to_str().unwrap(), None).unwrap();
        let count = git(root, &["--git-dir", bare.to_str().unwrap(), "rev-list", "--count", "gh-pages"]);
        assert_eq!(count, "1");
    }

    #[test]
    fn foreign_workflow_is_never_overwritten() {
        assert!(assert_workflow_owned("name: CI\non: push\n").is_err());
        let managed = format!("name: Deploy\n# {WORKFLOW_MARKER}\n");
        assert!(assert_workflow_owned(&managed).is_ok());
    }

    /// The loopback endpoint overrides live in process-wide env vars, so tests that set
    /// them must not overlap.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Serve canned HTTP JSON bodies over a real loopback socket for `bodies.len()` requests.
    fn mock_json_server(bodies: Vec<&'static str>) -> (String, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            for body in bodies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut data: Vec<u8> = Vec::new();
                let mut chunk = [0u8; 2048];
                loop {
                    let n = match stream.read(&mut chunk) { Ok(0) | Err(_) => break, Ok(n) => n };
                    data.extend_from_slice(&chunk[..n]);
                    if let Some(idx) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&data[..idx]).to_lowercase();
                        let len: usize = head
                            .lines()
                            .find_map(|l| l.strip_prefix("content-length:"))
                            .and_then(|v| v.trim().parse().ok())
                            .unwrap_or(0);
                        if data.len() >= idx + 4 + len { break; }
                    }
                }
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://{}", addr), handle)
    }

    #[test]
    fn device_flow_round_trip_over_http() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (base, handle) = mock_json_server(vec![
            r#"{"device_code":"dev123","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","interval":5,"expires_in":900}"#,
            r#"{"error":"authorization_pending"}"#,
            r#"{"error":"slow_down"}"#,
            r#"{"access_token":"gho_test_token_123","token_type":"bearer","scope":"repo"}"#,
        ]);
        std::env::set_var("HUGOKIT_GITHUB_OAUTH_BASE", &base);
        std::env::set_var("HUGOKIT_GITHUB_CLIENT_ID", "test-client-id");
        let code = start_device_flow().unwrap();
        assert_eq!(code.device_code, "dev123");
        assert_eq!(code.user_code, "ABCD-EFGH");
        assert_eq!(code.verification_uri, "https://github.com/login/device");
        assert_eq!(code.interval, 5);
        assert_eq!(code.expires_in, 900);
        assert_eq!(poll_device_token_raw(&code).unwrap(), None);
        assert_eq!(poll_device_token_raw(&code).unwrap(), None);
        assert_eq!(poll_device_token_raw(&code).unwrap().as_deref(), Some("gho_test_token_123"));
        std::env::remove_var("HUGOKIT_GITHUB_OAUTH_BASE");
        std::env::remove_var("HUGOKIT_GITHUB_CLIENT_ID");
        handle.join().unwrap();
    }

    #[test]
    fn workflow_run_polling_follows_status_until_completion() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (base, handle) = mock_json_server(vec![
            r#"{"workflow_runs":[]}"#,
            r#"{"workflow_runs":[{"status":"in_progress","conclusion":null}]}"#,
            r#"{"workflow_runs":[{"status":"completed","conclusion":"success"}]}"#,
        ]);
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", &base);
        let status = poll_workflow_run("you/blog", "abc123", "tok", 5, Duration::from_millis(10));
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        handle.join().unwrap();
        assert_eq!(status.unwrap(), "success");
    }

    #[test]
    fn workflow_polling_is_scoped_to_the_managed_workflow_file() {
        use std::io::{Read, Write};
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert!(WORKFLOW_PATH.ends_with(WORKFLOW_FILE_NAME));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let body = r#"{"workflow_runs":[{"status":"completed","conclusion":"success"}]}"#;
            let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes());
            req
        });
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", format!("http://{addr}"));
        let result = poll_workflow_run("you/blog", "abc123", "tok", 1, Duration::from_millis(1));
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        let req = handle.join().unwrap();
        assert_eq!(result.unwrap(), "success");
        assert!(
            req.starts_with("GET /repos/you/blog/actions/workflows/hugo-deploy.yml/runs?head_sha=abc123"),
            "request was: {req}"
        );
    }

    #[test]
    fn workflow_run_polling_reports_failure_and_timeout() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (base, handle) = mock_json_server(vec![
            r#"{"workflow_runs":[{"status":"completed","conclusion":"failure"}]}"#,
        ]);
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", &base);
        let failed = poll_workflow_run("you/blog", "abc123", "tok", 3, Duration::from_millis(5));
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        handle.join().unwrap();
        assert_eq!(failed.unwrap(), "failed (failure)");

        // Never completes within the attempts budget → reported as "no run found" after N polls.
        let (base, handle) = mock_json_server(vec![
            r#"{"workflow_runs":[{"status":"in_progress","conclusion":null}]}"#,
            r#"{"workflow_runs":[{"status":"in_progress","conclusion":null}]}"#,
        ]);
        std::env::set_var("HUGOKIT_GITHUB_API_BASE", &base);
        let pending = poll_workflow_run("you/blog", "abc123", "tok", 2, Duration::from_millis(5));
        std::env::remove_var("HUGOKIT_GITHUB_API_BASE");
        handle.join().unwrap();
        assert_eq!(pending.unwrap(), "no run found");
    }
}

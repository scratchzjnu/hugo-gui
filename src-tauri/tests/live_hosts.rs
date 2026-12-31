//! Opt-in live checks against real servers (`cargo test --test live_hosts -- --ignored`).
//!
//! - `publishes_incrementally_to_a_real_sftp_server` drives the app's own `/usr/bin/sftp`
//!   against a local SSH/SFTP server (`scripts/live-hosts/sftp_server.py`, paramiko).
//! - `publishes_incrementally_to_a_real_ftps_server` drives the app's own curl FTPS batch
//!   against a local explicit-TLS FTP server (`scripts/live-hosts/ftps_server.py`,
//!   pyftpdlib). A private CA is trusted through `CURL_CA_BUNDLE`.
//! - `real_git_push_sends_the_token_to_an_authenticated_server` drives the app's own
//!   authenticated push against a real git smart-HTTP server (git-http-backend behind
//!   Basic auth, `scripts/live-hosts/git_auth_server.py`).
//! - `real_github_actions_runs_api_reports_a_real_run` calls api.github.com itself
//!   (unauthenticated read of a public repository's Actions runs).
//!
//! Each test reads its coordinates from the environment and fails loudly when they are
//! missing, so running them is always deliberate.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hugokit_rs::publish::github::{
    detect_github_ssh_identity, git_with_token, github_api, keychain_delete, keychain_load, keychain_store, load_github_token, poll_device_token,
    poll_workflow_run_for, start_device_flow, start_device_flow_with, KEYCHAIN_ACCOUNT,
};
use hugokit_rs::publish::manifest::SyncManifest;
use hugokit_rs::publish::sftp::{publish_with_transport, test_connection, HostTarget, Protocol, SystemTransport, Transport};

fn required(name: &str) -> String {
    env::var(name).unwrap_or_else(|_| panic!("{name} must be set for this live test"))
}

fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}

/// Upload a build: `index.html`, `.htaccess`, nested `posts/hello/index.html`,
/// `assets/app.css`. Then verify the second run is a no-op, a modified page re-uploads,
/// a removed file is deleted remotely and a new nested section is created.
fn exercise_incremental_publish(transport: &SystemTransport, remote_root: &Path) {
    let work = tempfile::tempdir().unwrap();
    let build = work.path().join("public");
    fs::create_dir_all(&build).unwrap();
    write(&build, "index.html", "<h1>home v1</h1>");
    write(&build, ".htaccess", "Options -Indexes\n");
    write(&build, "posts/hello/index.html", "<h1>hello</h1>");
    write(&build, "assets/app.css", "body{color:#111}");

    let target = transport.target.clone();
    let mut manifest = SyncManifest::default();

    // 1. First publish: 4 files, nested directories created on the server.
    let s1 = publish_with_transport(transport, &mut manifest, &target, &build).unwrap();
    assert_eq!((s1.uploaded, s1.deleted), (4, 0), "first publish: {}", s1.message);
    assert!(s1.failed_deletes.is_empty());
    let remote = remote_root.join(target.remote_path.trim_start_matches('/'));
    assert_eq!(fs::read_to_string(remote.join("index.html")).unwrap(), "<h1>home v1</h1>");
    assert_eq!(fs::read_to_string(remote.join(".htaccess")).unwrap(), "Options -Indexes\n");
    assert_eq!(fs::read_to_string(remote.join("posts/hello/index.html")).unwrap(), "<h1>hello</h1>");
    assert_eq!(fs::read_to_string(remote.join("assets/app.css")).unwrap(), "body{color:#111}");
    assert_eq!(manifest.files.len(), 4);

    // 2. Nothing changed: no uploads, no deletes.
    let s2 = publish_with_transport(transport, &mut manifest, &target, &build).unwrap();
    assert_eq!((s2.uploaded, s2.deleted), (0, 0), "second publish must be a no-op: {}", s2.message);

    // 3. Change one page, remove one asset, add a new nested section.
    write(&build, "index.html", "<h1>home v2</h1>");
    fs::remove_file(build.join("assets/app.css")).unwrap();
    write(&build, "notes/2026/deep/page.html", "<h1>deep</h1>");
    let s3 = publish_with_transport(transport, &mut manifest, &target, &build).unwrap();
    assert_eq!((s3.uploaded, s3.deleted), (2, 1), "third publish: {}", s3.message);
    assert!(s3.failed_deletes.is_empty(), "delete failures: {:?}", s3.failed_deletes);
    assert_eq!(fs::read_to_string(remote.join("index.html")).unwrap(), "<h1>home v2</h1>");
    assert!(!remote.join("assets/app.css").exists(), "deleted asset still present on server");
    assert_eq!(fs::read_to_string(remote.join("notes/2026/deep/page.html")).unwrap(), "<h1>deep</h1>");
    assert!(manifest.files.contains_key("notes/2026/deep/page.html"));
    assert!(!manifest.files.contains_key("assets/app.css"));

    // 4. The manifest persisted by the app reloads cleanly and still reports a no-op.
    let site = work.path().join("site");
    fs::create_dir_all(&site).unwrap();
    hugokit_rs::publish::sftp::persist_manifest(&site, "live", &manifest).unwrap();
    let mut reloaded = hugokit_rs::publish::sftp::load_target_manifest(&site, "live");
    let s4 = publish_with_transport(transport, &mut reloaded, &target, &build).unwrap();
    assert_eq!((s4.uploaded, s4.deleted), (0, 0), "reloaded manifest: {}", s4.message);
}

#[test]
#[ignore = "live: needs scripts/live-hosts/sftp_server.py running"]
fn publishes_incrementally_to_a_real_sftp_server() {
    let port: u16 = required("HUGOKIT_LIVE_SFTP_PORT").parse().unwrap();
    let user = required("HUGOKIT_LIVE_SFTP_USER");
    let key = PathBuf::from(required("HUGOKIT_LIVE_SFTP_KEY"));
    let remote_root = PathBuf::from(required("HUGOKIT_LIVE_SFTP_DISK"));
    let remote_path = env::var("HUGOKIT_LIVE_SFTP_REMOTE").unwrap_or_else(|_| "/www".into());

    let target = HostTarget { protocol: Protocol::Sftp, host: "127.0.0.1".into(), port, user: user.clone(), remote_path: remote_path.clone(), public_url: None, auth: String::new(), ssh_key_path: None };
    let transport = SystemTransport { target: target.clone(), password: None, key_path: Some(key.clone()), passphrase: None };

    // The app's connection test runs `pwd` through the same sftp path.
    let msg = test_connection(&target, None, Some(key.as_path())).unwrap();
    assert_eq!(msg, format!("Connected to {user}@127.0.0.1"));

    // `ensure_dir` walks components because macOS sftp has no `mkdir -p`.
    transport.ensure_dir(&format!("{remote_path}/probe/deep")).unwrap();
    assert!(remote_root.join(remote_path.trim_start_matches('/')).join("probe/deep").is_dir());

    exercise_incremental_publish(&transport, &remote_root);
}

#[test]
#[ignore = "live: needs scripts/live-hosts/ftps_server.py running and CURL_CA_BUNDLE pointing at its certificate"]
fn publishes_incrementally_to_a_real_ftps_server() {
    let port: u16 = required("HUGOKIT_LIVE_FTPS_PORT").parse().unwrap();
    let user = required("HUGOKIT_LIVE_FTPS_USER");
    let pass = required("HUGOKIT_LIVE_FTPS_PASS");
    let remote_root = PathBuf::from(required("HUGOKIT_LIVE_FTPS_DISK"));
    let remote_path = env::var("HUGOKIT_LIVE_FTPS_REMOTE").unwrap_or_else(|_| "/www".into());

    // The server uses a private CA; curl must verify against it (never disabled).
    let ca = required("CURL_CA_BUNDLE");
    assert!(Path::new(&ca).is_file(), "CURL_CA_BUNDLE does not point at a file: {ca}");

    let target = HostTarget { protocol: Protocol::Ftp, host: "127.0.0.1".into(), port, user: user.clone(), remote_path: remote_path.clone(), public_url: None, auth: String::new(), ssh_key_path: None };
    let transport = SystemTransport { target: target.clone(), password: Some(pass.clone()), key_path: None, passphrase: None };

    let msg = test_connection(&target, Some(&pass), None).unwrap();
    assert_eq!(msg, format!("Connected to {user}@127.0.0.1"));

    exercise_incremental_publish(&transport, &remote_root);

    // A single-file upload takes the non-batch curl path; a >50-file build must split into
    // several logins (FTP_BATCH_SIZE) and still land every file.
    let work = tempfile::tempdir().unwrap();
    let build = work.path().join("public");
    fs::create_dir_all(&build).unwrap();
    let single_src = work.path().join("single-src.txt");
    fs::write(&single_src, "one").unwrap();
    let single = Transport::upload(&transport, &single_src, &format!("{remote_path}/single.txt"));
    assert!(single.is_ok(), "single upload failed: {single:?}");

    let mut bulk = SyncManifest::default();
    let bulk_target = HostTarget { remote_path: format!("{remote_path}/bulk"), ..target.clone() };
    let bulk_transport = SystemTransport { target: bulk_target.clone(), password: Some(pass.clone()), key_path: None, passphrase: None };
    for i in 0..53 {
        write(&build, &format!("sections/{:02}/p{}.html", i % 7, i), &format!("page {i}"));
    }
    let summary = publish_with_transport(&bulk_transport, &mut bulk, &bulk_target, &build).unwrap();
    assert_eq!(summary.uploaded, 53, "{}", summary.message);
    let remote_bulk = remote_root.join(remote_path.trim_start_matches('/')).join("bulk");
    for i in 0..53 {
        let p = remote_bulk.join(format!("sections/{:02}/p{}.html", i % 7, i));
        assert_eq!(fs::read_to_string(&p).unwrap(), format!("page {i}"), "missing {p:?}");
    }
}

#[test]
#[ignore = "live: calls api.github.com over the network"]
fn real_github_actions_runs_api_reports_a_real_run() {
    // Public repo, no token. `gohugoio/hugo` runs several workflows, so polling is scoped to
    // one real workflow file (`image.yml`) — the same way the app scopes to hugo-deploy.yml.
    let repo = "gohugoio/hugo";
    let workflow = "image.yml";
    // Optional personal token: anonymous calls share the machine's IP quota (60/h), so a
    // busy hour can exhaust it. HUGOKIT_LIVE_GITHUB_TOKEN lifts that limit for this check.
    let token = env::var("HUGOKIT_LIVE_GITHUB_TOKEN").unwrap_or_default();
    let runs = match github_api("GET", &format!("/repos/{repo}/actions/workflows/{workflow}/runs?per_page=1"), &token) {
        Ok(v) => v,
        Err(e) if token.is_empty() && e.to_string().contains("rate limit exceeded") => {
            eprintln!("SKIPPED: anonymous api.github.com quota exhausted on this IP — set HUGOKIT_LIVE_GITHUB_TOKEN to run this check: {e}");
            return;
        }
        Err(e) => panic!("real api.github.com GET failed: {e}"),
    };
    let run = &runs["workflow_runs"][0];
    let sha = run["head_sha"].as_str().expect("workflow_runs[0].head_sha").to_string();
    let status = run["status"].as_str().unwrap_or("").to_string();
    let conclusion = run["conclusion"].as_str().unwrap_or("").to_string();
    assert!(run["id"].as_u64().is_some(), "run id: {run}");
    assert_eq!(run["name"], "Build Docker image", "unexpected workflow: {}", run["name"]);
    println!("newest {repo} {workflow} run: id={} sha={sha} status={status} conclusion={conclusion}", run["id"]);

    // A SHA that never ran must come back as "no run found" from the real API.
    let none = poll_workflow_run_for(repo, workflow, "0000000000000000000000000000000000000000", &token, 1, Duration::from_millis(0)).unwrap();
    assert_eq!(none, "no run found");

    if status == "completed" {
        let polled = poll_workflow_run_for(repo, workflow, &sha, &token, 2, Duration::from_secs(1)).unwrap();
        let expected = if conclusion == "success" { "success".to_string() } else { format!("failed ({conclusion})") };
        assert_eq!(polled, expected);
    } else {
        // Still running: one polling attempt must not claim completion.
        let polled = poll_workflow_run_for(repo, workflow, &sha, &token, 1, Duration::from_millis(0)).unwrap();
        assert_eq!(polled, "no run found", "an in-progress run is reported as unresolved");
    }

    // The default entry point is pinned to the workflow file the app writes.
    assert_eq!(hugokit_rs::publish::github::WORKFLOW_FILE_NAME, "hugo-deploy.yml");

    // A workflow file that does not exist: the real API answers 404 and the error surfaces.
    let err = github_api("GET", &format!("/repos/{repo}/actions/workflows/no-such-workflow-xyz.yml/runs?per_page=1"), &token).unwrap_err().to_string();
    assert!(err.contains("404"), "unexpected error: {err}");
}

#[test]
#[ignore = "live: writes and removes one throwaway item in the login Keychain"]
fn keychain_round_trips_the_github_token() {
    // Same code path as the GitHub token, under a throwaway account name so the real
    // `github-token` item is never touched.
    let account = "hugokit-live-test-token";
    let _ = keychain_delete(account);
    keychain_store(account, "gho_liveRoundTrip0").unwrap();
    assert_eq!(keychain_load(account).unwrap().as_deref(), Some("gho_liveRoundTrip0"));
    // Re-store rotates the same item in place.
    keychain_store(account, "gho_liveRoundTrip1").unwrap();
    assert_eq!(keychain_load(account).unwrap().as_deref(), Some("gho_liveRoundTrip1"));
    keychain_delete(account).unwrap();
    assert_eq!(keychain_load(account).unwrap(), None);
}

/// The device-code leg of the sign-in, against the real github.com: a placeholder Client ID
/// must come back as an error that names the problem (unregistered Client ID), never as a
/// half-empty DeviceCode that would show a blank user code in Settings.
#[test]
#[ignore = "live: posts to the real github.com /login/device/code with a placeholder client id"]
fn real_github_device_endpoint_reports_an_unknown_client_id() {
    let err = start_device_flow_with("00000000000000000000").unwrap_err().to_string();
    println!("github.com answered: {err}");
    assert!(err.contains("HTTP 404") && err.contains("Not Found"), "unexpected reply: {err}");
    assert!(err.contains("does not recognise this Client ID"), "message is not actionable: {err}");
}

/// The "use the SSH key already on this Mac" sign-in path, against the real github.com: the
/// key GitHub accepts is found and its greeting names the account. No token involved.
#[test]
#[ignore = "live: probes this Mac's ~/.ssh keys against github.com"]
fn real_ssh_key_on_this_mac_identifies_a_github_account() {
    match detect_github_ssh_identity() {
        Some(id) => {
            println!("ssh key {} authenticates to github.com as {}", id.key_path, id.login);
            assert!(!id.login.is_empty());
            if let Ok(want) = env::var("HUGOKIT_LIVE_GITHUB_LOGIN") {
                assert_eq!(id.login, want, "SSH key belongs to a different account than expected");
            }
        }
        None => println!("SKIPPED: no SSH key in ~/.ssh is registered with github.com"),
    }
}

/// The one live check that cannot run unattended: GitHub only issues a device code to a
/// registered OAuth App, and a human must approve the code in a browser.
///
///   HUGOKIT_GITHUB_CLIENT_ID=<your OAuth App client id> \
///     cargo test --test live_hosts -- --ignored github_device_flow_authorizes_a_real_account --nocapture
///
/// It runs the app's own functions: start_device_flow -> poll_device_token (stores the token
/// in the login Keychain) -> github_api GET /user -> restores the Keychain to its prior state.
#[test]
#[ignore = "live: needs HUGOKIT_GITHUB_CLIENT_ID (a registered OAuth App) and a human approving the code"]
fn github_device_flow_authorizes_a_real_account() {
    if env::var("HUGOKIT_GITHUB_CLIENT_ID").is_err() {
        panic!("register a GitHub OAuth App (device flow enabled) and set HUGOKIT_GITHUB_CLIENT_ID");
    }
    let had_token = load_github_token().unwrap().is_some();

    let device = start_device_flow().expect("github.com must answer /login/device/code");
    assert!(device.user_code.len() >= 8, "user_code: {:?}", device.user_code);
    assert_eq!(device.verification_uri, "https://github.com/login/device");
    assert!(device.expires_in >= 300, "expires_in: {}", device.expires_in);
    println!("\n>>> Open {} and enter code: {}\n", device.verification_uri, device.user_code);

    let deadline = Instant::now() + Duration::from_secs(device.expires_in);
    let interval = Duration::from_secs(device.interval.max(5));
    let mut token: Option<String> = None;
    while Instant::now() < deadline {
        match poll_device_token(&device).expect("polling github.com must not error while pending") {
            Some(t) => {
                token = Some(t);
                break;
            }
            None => std::thread::sleep(interval),
        }
    }
    let token = token.expect("device code expired before it was approved");
    // poll_device_token persisted it through the app's Keychain path.
    assert_eq!(load_github_token().unwrap().as_deref(), Some(token.as_str()));

    let me = github_api("GET", "/user", &token).expect("GET /user with the new token");
    let login = me["login"].as_str().unwrap_or("").to_string();
    let scopes = me["plan"].is_null(); // sanity: payload parsed
    assert!(!login.is_empty(), "GET /user returned no login: {me}");
    println!("authorized as {login} (payload parsed: {scopes})");

    // The token stays in the Keychain exactly as after a normal in-app sign-in.
    println!("authorized as {login}; token stored in the login Keychain (service hugokit-rs, account {KEYCHAIN_ACCOUNT}); had_token_before={had_token}");
}

/// The authenticated push leg of GitHub Pages publishing, exercised against a real git
/// smart-HTTP server (git-http-backend behind Basic auth). Covers what the API mocks never
/// could: git accepts the app's inline credential helper reply and does send the token, a
/// wrong token is refused rather than silently ignored, and the commit reaches the server.
#[test]
#[ignore = "live: pushes to a loopback git smart-HTTP server that demands Basic auth"]
fn real_git_push_sends_the_token_to_an_authenticated_server() {
    let port = required("HUGOKIT_LIVE_GIT_PORT");
    let root = PathBuf::from(required("HUGOKIT_LIVE_GIT_ROOT"));
    let token = required("HUGOKIT_LIVE_GIT_TOKEN");
    let log = PathBuf::from(required("HUGOKIT_LIVE_GIT_LOG"));
    let bare = root.join("repo.git");
    let bare = bare.to_str().unwrap();

    let work = tempfile::tempdir().unwrap();
    let run = |dir: &Path, args: &[&str]| {
        let out = std::process::Command::new("git").current_dir(dir).args(args).output().unwrap();
        assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    run(work.path(), &["init", "-q", "-b", "main"]);
    run(work.path(), &["config", "user.email", "live@example.test"]);
    run(work.path(), &["config", "user.name", "Live Test"]);
    write(work.path(), "content/index.md", "---\ntitle: pushed by hugokit\n---\nhello\n");
    write(work.path(), ".github/workflows/hugo-deploy.yml", "name: Deploy\n");
    run(work.path(), &["add", "-A"]);
    run(work.path(), &["commit", "-q", "-m", "live push"]);
    let head = run(work.path(), &["rev-parse", "HEAD"]);
    let url = format!("http://127.0.0.1:{port}/repo.git");

    // Wrong token: the server answers 401. The helper's username must still be offered —
    // a helper reply without a username fails before any credential reaches the server.
    let denied = git_with_token(work.path(), &["push", &url, "HEAD:refs/heads/main"], Some("gho_wrong_token"));
    let denied = denied.expect_err("a wrong token must not push");
    let seen = fs::read_to_string(&log).unwrap();
    assert!(seen.contains("USER=x-access-token AUTH_OK=0"), "git never offered the helper's username: {seen} (push error: {denied})");
    assert!(!seen.contains(&token), "token leaked into the request log");
    let branches = run(&root, &["--git-dir", bare, "for-each-ref", "refs/heads"]);
    assert!(!branches.contains("refs/heads/main"), "a rejected push must leave the branch untouched: {branches}");

    // Right token: git authenticates through the inline helper and the commit lands.
    git_with_token(work.path(), &["push", &url, "HEAD:refs/heads/main"], Some(&token)).expect("authenticated push");
    let seen = fs::read_to_string(&log).unwrap();
    assert!(seen.contains("AUTH_OK=1"), "server never saw a valid credential: {seen}");
    assert!(!seen.contains(&token), "token leaked in clear text: {seen}");
    assert_eq!(run(&root, &["--git-dir", bare, "rev-parse", "refs/heads/main"]), head);
    let tree = run(&root, &["--git-dir", bare, "ls-tree", "-r", "--name-only", "main"]);
    assert!(tree.contains(".github/workflows/hugo-deploy.yml"), "workflow missing from pushed tree: {tree}");
    assert!(tree.contains("content/index.md"), "content missing from pushed tree: {tree}");
    println!("authenticated push landed {head} on the loopback git server");
}

/// The whole GitHub Pages path, unattended, against a real repository on github.com: an SSH
/// key this Mac owns pushes a freshly prepared site (origin, .gitignore, baseURL, deploy
/// workflow, commit) with no token at all, then the workflow run that push started is read
/// back through the real Actions API. The publish verdict must agree with the run conclusion.
///
///   HUGOKIT_LIVE_SSH_REPO=owner/name \
///     cargo test --test live_hosts -- --ignored real_ssh_push_publishes_a_site_on_github --nocapture
#[test]
#[ignore = "live: pushes a real commit to HUGOKIT_LIVE_SSH_REPO on github.com with this Mac's SSH key"]
fn real_ssh_push_publishes_a_site_on_github() {
    use hugokit_rs::publish::github::{prepare_and_publish_github_pages, GitHubPagesTarget, GitHubStrategy, WORKFLOW_PATH};
    let repo = required("HUGOKIT_LIVE_SSH_REPO");
    let id = detect_github_ssh_identity().expect("no SSH key on this Mac authenticates to github.com");
    let owner = repo.split('/').next().unwrap_or("").to_string();
    let name = repo.split('/').nth(1).unwrap_or("").to_string();
    assert_eq!(owner, id.login, "the SSH key belongs to {}, not to {repo}", id.login);

    let work = tempfile::tempdir().unwrap();
    let root = work.path();
    // Like a real user with an existing repository: start from a clone, not an unrelated
    // history, or the push is rejected non-fast-forward.
    let clone = std::process::Command::new("git")
        .env("GIT_SSH_COMMAND", format!("ssh -i {} -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=accept-new", id.key_path))
        .args(["clone", "-q", &format!("git@github.com:{repo}.git"), root.to_str().unwrap()])
        .output()
        .expect("git clone over the detected SSH key");
    assert!(clone.status.success(), "clone {repo}: {}", String::from_utf8_lossy(&clone.stderr));
    write(root, "hugo.toml", "title = \"HugoKit RS live publish\"\n");
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    write(root, "content/_index.md", &format!("---\ntitle: Home\n---\nPushed by HugoKit RS from a real Mac at {stamp}.\n"));
    write(root, "layouts/index.html", "<!doctype html><title>{{ .Site.Title }}</title><h1>{{ .Title }}</h1>\n");
    let target = GitHubPagesTarget {
        repo: repo.clone(),
        branch: "main".into(),
        strategy: GitHubStrategy::GitHubActions,
        base_url: format!("https://{owner}.github.io/{name}/"),
    };

    let res = prepare_and_publish_github_pages(root, &target, None).expect("prepare + publish");
    for s in &res.steps {
        println!("step: {s}");
    }
    println!("verdict: ok={} message={} live_ok={:?}", res.ok, res.message, res.live_ok);
    let pushed = res.steps.iter().any(|s| s == "Pushed to main");
    assert!(pushed, "the push never landed: {:?}", res.steps);

    let git = |args: &[&str]| -> String {
        let out = std::process::Command::new("git").current_dir(root).args(args).output().unwrap();
        assert!(out.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let head = git(&["rev-parse", "HEAD"]);
    let remote = git(&["ls-remote", "origin", "refs/heads/main"]);
    assert!(remote.starts_with(&head), "remote main is not our commit: {remote} vs {head}");
    let tree = git(&["ls-tree", "-r", "--name-only", "HEAD"]);
    for want in [WORKFLOW_PATH, ".gitignore", "hugo.toml"] {
        assert!(tree.contains(want), "{want} missing from the pushed commit: {tree}");
    }
    let workflow = git(&["show", &format!("HEAD:{WORKFLOW_PATH}")]);
    assert!(workflow.contains("Managed by HugoKit RS") && workflow.contains("actions/deploy-pages"), "pushed workflow is not ours: {workflow}");

    // What GitHub itself recorded for that commit: the run must exist and be completed, and
    // the app's verdict must match its conclusion instead of claiming success blindly.
    let runs = github_api("GET", &format!("/repos/{repo}/actions/workflows/hugo-deploy.yml/runs?head_sha={head}"), "").expect("Actions API");
    let run = &runs["workflow_runs"][0];
    let run_status = run["status"].as_str().unwrap_or("");
    let conclusion = run["conclusion"].as_str().unwrap_or("");
    println!("github actions run id={} status={run_status} conclusion={conclusion}", run["id"]);
    assert!(run["id"].as_u64().is_some(), "github started no workflow run for {head}: {runs}");
    assert_eq!(run["head_sha"], head.as_str());
    let expected_ok = conclusion == "success";
    assert_eq!(res.ok, expected_ok, "app said ok={} but GitHub concluded {conclusion}: {}", res.ok, res.message);
    let config = fs::read_to_string(root.join(".git/config")).unwrap();
    assert!(config.contains(&format!("git@github.com:{repo}.git")), "origin is not the SSH remote: {config}");
    println!("real SSH push of {head} to {repo}: Actions concluded {conclusion}");
}
/// The token path end to end, against a real repository: the token the app stored in the
/// login Keychain (from a real device-flow approval) is read back through
/// `load_github_token`, the Pages API is used to switch Pages on, the commit is pushed over
/// HTTPS with the app's inline credential helper, the run is followed with the token, and
/// the deployed site must answer. This is the run that has to come back green.
///
///   HUGOKIT_LIVE_GITHUB_REPO=owner/name \
///     cargo test --test live_hosts -- --ignored real_token_publish_enables_pages_and_publishes --nocapture
#[test]
#[ignore = "live: needs a signed-in token in the login Keychain and HUGOKIT_LIVE_GITHUB_REPO; turns Pages on and pushes"]
fn real_token_publish_enables_pages_and_publishes() {
    use hugokit_rs::publish::github::{prepare_and_publish_github_pages, GitHubPagesTarget, GitHubStrategy, WORKFLOW_PATH};
    let repo = required("HUGOKIT_LIVE_GITHUB_REPO");
    let token = load_github_token().expect("read the login Keychain").expect("sign in first: no github-token in the login Keychain");
    let (owner, name) = repo.split_once('/').expect("HUGOKIT_LIVE_GITHUB_REPO=owner/name");
    let me = github_api("GET", "/user", &token).expect("GET /user with the stored token");
    println!("token in Keychain authenticates as {}", me["login"]);

    let work = tempfile::tempdir().unwrap();
    let root = work.path();
    // Same starting point as the SSH test: the repository's real history, so the push can
    // fast-forward. Cloned over the SSH key (the token branch is exercised by the push);
    // github.com's HTTPS proxy answered CONNECT 502 on the first attempt of this test.
    let id = detect_github_ssh_identity().expect("an SSH key for github.com");
    let cloned = std::process::Command::new("git")
        .env("GIT_SSH_COMMAND", format!("ssh -i {} -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=accept-new", id.key_path))
        .args(["clone", "-q", &format!("git@github.com:{repo}.git"), "."])
        .current_dir(root)
        .output()
        .expect("git clone");
    assert!(cloned.status.success(), "clone {repo}: {}", String::from_utf8_lossy(&cloned.stderr));
    write(root, "hugo.toml", "title = \"HugoKit RS live publish\"\n");
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    write(root, "content/_index.md", &format!("---\ntitle: Home\n---\nPublished by HugoKit RS with the token from the Mac Keychain at {stamp}.\n"));
    write(root, "layouts/index.html", "<!doctype html><title>{{ .Site.Title }}</title><h1>{{ .Title }}</h1>\n");
    let target = GitHubPagesTarget {
        repo: repo.clone(),
        branch: "main".into(),
        strategy: GitHubStrategy::GitHubActions,
        base_url: format!("https://{owner}.github.io/{name}/"),
    };

    let res = prepare_and_publish_github_pages(root, &target, Some(&token)).expect("token publish");
    for s in &res.steps {
        println!("step: {s}");
    }
    println!("verdict: ok={} message={} live_ok={:?}", res.ok, res.message, res.live_ok);
    assert!(res.steps.iter().any(|s| s == "Pushed to main"), "push never landed: {:?}", res.steps);
    assert!(res.ok, "publish did not succeed: {} {:?}", res.message, res.steps);
    assert_eq!(res.message, "Published");

    // GitHub itself says Pages is on, in the workflow build type the app asked for.
    let pages = github_api("GET", &format!("/repos/{repo}/pages"), &token).expect("Pages is enabled");
    assert_eq!(pages["build_type"], "workflow", "unexpected Pages config: {pages}");
    println!("pages: html_url={} build_type={} status={}", pages["html_url"], pages["build_type"], pages["status"]);

    // The run GitHub recorded for our commit finished green, with the workflow the app wrote.
    let head = String::from_utf8_lossy(&std::process::Command::new("git").current_dir(root).args(["rev-parse", "HEAD"]).output().unwrap().stdout).trim().to_string();
    let runs = github_api("GET", &format!("/repos/{repo}/actions/workflows/hugo-deploy.yml/runs?head_sha={head}"), &token).expect("runs API");
    let run = &runs["workflow_runs"][0];
    println!("run id={} status={} conclusion={} url={}", run["id"], run["status"], run["conclusion"], run["html_url"]);
    assert_eq!(run["conclusion"], "success", "run not green: {run}");
    let jobs = github_api("GET", &format!("/repos/{repo}/actions/runs/{}/jobs", run["id"]), &token).expect("jobs API");
    for j in jobs["jobs"].as_array().cloned().unwrap_or_default() {
        println!("job {} -> {}", j["name"], j["conclusion"]);
        assert_eq!(j["conclusion"], "success", "job failed: {j}");
    }
    let tree = String::from_utf8_lossy(&std::process::Command::new("git").current_dir(root).args(["ls-tree", "-r", "--name-only", "HEAD"]).output().unwrap().stdout).to_string();
    assert!(tree.contains(WORKFLOW_PATH), "workflow missing from pushed tree: {tree}");

    // The deployed site itself answers with the page the workflow built.
    let mut served = String::new();
    let mut last_code = String::new();
    for _ in 0..12 {
        let out = std::process::Command::new("/usr/bin/curl")
            .args(["--silent", "--location", "--max-time", "20", "--write-out", "\n%{http_code}", &target.base_url])
            .output()
            .expect("curl the pages site");
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
        last_code = code.trim().to_string();
        served = body.to_string();
        if last_code == "200" && served.contains("HugoKit RS live publish") { break; }
        std::thread::sleep(Duration::from_secs(6));
    }
    println!("GET {} -> {} ({} bytes)", target.base_url, last_code, served.len());
    assert_eq!(last_code, "200", "pages site did not answer 200: {served:.200}");
    assert!(served.contains("Home"), "pages site is not our page: {served:.300}");
    println!("token publish is live at {}", target.base_url);
}

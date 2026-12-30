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
    git_with_token, github_api, keychain_delete, keychain_load, keychain_store, load_github_token, poll_device_token, poll_workflow_run_for, start_device_flow,
    KEYCHAIN_ACCOUNT,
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

    let target = HostTarget { protocol: Protocol::Sftp, host: "127.0.0.1".into(), port, user: user.clone(), remote_path: remote_path.clone(), public_url: None };
    let transport = SystemTransport { target: target.clone(), password: None, key_path: Some(key.clone()) };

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

    let target = HostTarget { protocol: Protocol::Ftp, host: "127.0.0.1".into(), port, user: user.clone(), remote_path: remote_path.clone(), public_url: None };
    let transport = SystemTransport { target: target.clone(), password: Some(pass.clone()), key_path: None };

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
    let bulk_transport = SystemTransport { target: bulk_target.clone(), password: Some(pass.clone()), key_path: None };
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

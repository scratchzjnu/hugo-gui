use std::process::Command;
use std::time::Duration;

use hugokit_rs::check::health::{run_check, Severity};
use hugokit_rs::domain::site::{create_site, SiteTemplate};
use hugokit_rs::hugo::command::{path_with_hugo_dir, BuildOptions, ServerOptions};
use hugokit_rs::hugo::detect::detect_hugo;
use hugokit_rs::hugo::server::{ServerManager, ServerState};

#[test]
fn detects_real_hugo_binary() {
    let info = detect_hugo().expect("hugo must be installed in this environment");
    assert!(info.extended, "test environment expects Homebrew extended hugo");
    assert_eq!(info.os, "darwin");
}

#[test]
fn creates_starter_site_that_hugo_builds() {
    let dir = tempfile::tempdir().unwrap();
    let site = create_site("starter-demo", dir.path(), &SiteTemplate::HugoKitStarter, true).unwrap();
    assert!(site.join("hugo.toml").exists() || site.join("config.toml").exists());
    assert!(site.join(".git").exists());
    let hugo = detect_hugo().unwrap();
    // The Starter stylesheet is SCSS compiled by Dart Sass: Hugo finds `sass` on PATH,
    // which the app provisions next to Hugo (see hugo::install::ensure_dart_sass).
    assert!(
        hugokit_rs::hugo::detect::has_dart_sass(std::path::Path::new(&hugo.path).parent().unwrap()),
        "Dart Sass must be installed next to Hugo for the SCSS Starter to build"
    );
    let out = Command::new(&hugo.path)
        .current_dir(&site)
        .args(["--gc", "--minify"])
        .env("PATH", path_with_hugo_dir(&hugo.path))
        .output()
        .unwrap();
    assert!(out.status.success(), "hugo failed: {}", String::from_utf8_lossy(&out.stderr));
    // Every part of the Starter must make it into the built site.
    for rel in [
        "public/index.html",
        "public/index.json",
        "public/llms.txt",
        "public/robots.txt",
        "public/sitemap.xml",
        "public/404.html",
        "public/archives/index.html",
        "public/colophon/index.html",
        "public/about/index.html",
        "public/js/app.js",
        "public/favicon.svg",
    ] {
        assert!(site.join(rel).exists(), "starter build missing {rel}");
    }
    // Dart Sass output: a fingerprinted, compressed stylesheet under public/css/.
    let css_files: Vec<_> = std::fs::read_dir(site.join("public/css"))
        .expect("public/css must exist")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".css"))
        .collect();
    let sheet = css_files.iter().find(|n| n.starts_with("main") && n.ends_with(".css"))
        .unwrap_or_else(|| panic!("no compiled stylesheet in public/css: {css_files:?}"));
    let built_css = std::fs::read_to_string(site.join("public/css").join(sheet)).unwrap();
    assert!(built_css.contains("--accent") && built_css.contains("--card"), "compiled SCSS lost its palette: {built_css}");
    // Sass nesting/mixins must have been flattened by the compiler; no SCSS syntax survives.
    assert!(!built_css.contains("@mixin") && !built_css.contains("#{"), "raw SCSS in output: {built_css}");
    let head_html = std::fs::read_to_string(site.join("public/index.html")).unwrap();
    assert!(head_html.contains(&format!("css/{sheet}")) && head_html.contains("integrity="), "index.html must link the fingerprinted stylesheet with SRI");
    let home = std::fs::read_to_string(site.join("public/index.html")).unwrap();
    assert!(home.contains("search-input") && home.contains("theme-toggle"), "home is missing search / theme toggle");
    let json = std::fs::read_to_string(site.join("public/index.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("index.json must be valid JSON");
    assert!(parsed.as_array().map(|a| !a.is_empty()).unwrap_or(false));
    let llms = std::fs::read_to_string(site.join("public/llms.txt")).unwrap();
    assert!(llms.contains("starter-demo"), "llms.txt should carry the site name");
}

#[test]
fn check_builds_isolated_and_scores_site() {
    let dir = tempfile::tempdir().unwrap();
    let site = create_site("check-demo", dir.path(), &SiteTemplate::HugoKitStarter, false).unwrap();
    // Give the site a real baseURL so it isn't flagged as localhost.
    std::fs::write(
        site.join("hugo.toml"),
        "baseURL = 'https://example.com/'\ntitle = 'Check Demo'\nlanguageCode = 'en-us'\n",
    ).unwrap();
    let report = run_check(&site, &BuildOptions::default()).unwrap();
    assert!(report.built, "check should build: {:?}", report.build_errors);
    assert!(report.score.is_some());
    assert!(site.join(".hugokit/build/check/index.html").exists());
    assert!(!site.join("public").exists(), "check must not touch public/");
    assert!(!report.findings.iter().any(|f| f.severity == Severity::Error && f.id == "build"));
}

#[tokio::test]
async fn server_starts_serves_and_stops() {
    let dir = tempfile::tempdir().unwrap();
    let site = create_site("server-demo", dir.path(), &SiteTemplate::HugoKitStarter, false).unwrap();
    let mgr = ServerManager::default();
    // Pick a free port to avoid clashing with anything on 1313.
    let opts = ServerOptions { port: hugokit_rs::hugo::server::next_free_port(24100), ..Default::default() };
    let state = mgr.start("s1", &site, opts.clone()).await.unwrap();
    let port = match state {
        ServerState::Running { port, .. } => port,
        other => panic!("unexpected state {other:?}"),
    };
    let client = reqwest_lite(port);
    assert!(client, "server did not answer on port {port}");
    mgr.stop("s1").await.unwrap();
    assert_eq!(mgr.state("s1").await, ServerState::Stopped);
}

/// Minimal HTTP liveness probe using curl to avoid extra dependencies.
fn reqwest_lite(port: u16) -> bool {
    for _ in 0..60 {
        let out = Command::new("/usr/bin/curl")
            .args(["--silent", "--output", "/dev/null", "--write-out", "%{http_code}", "--max-time", "2", &format!("http://127.0.0.1:{port}/")])
            .output()
            .unwrap();
        let code = String::from_utf8_lossy(&out.stdout);
        if code.starts_with('2') {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

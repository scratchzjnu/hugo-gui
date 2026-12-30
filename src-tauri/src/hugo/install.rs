use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::domain::{AppError, Result};
use crate::hugo::detect::{has_homebrew, hugo_install_dir, info_for_binary, parse_version};

#[derive(Debug, Deserialize)]
pub struct GithubRelease {
    pub tag_name: String,
    pub assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
pub struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
}

pub fn curl_bytes(url: &str) -> Result<Vec<u8>> {
    let out = Command::new("/usr/bin/curl")
        .args(["--fail", "--location", "--silent", "--show-error", "--max-time", "60", url])
        .output()?;
    if !out.status.success() {
        return Err(AppError::Network(format!(
            "curl {url}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(out.stdout)
}

pub fn curl_download(url: &str, dest: &Path) -> Result<()> {
    let out = Command::new("/usr/bin/curl")
        .args([
            "--fail", "--location", "--silent", "--show-error", "--max-time", "1800",
            "--retry", "3", "--retry-delay", "2",
            "--output", dest.to_str().ok_or_else(|| AppError::Invalid("bad path".into()))?,
            url,
        ])
        .output()?;
    if !out.status.success() {
        return Err(AppError::Network(format!(
            "curl download {url}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

pub fn fetch_latest_release(repo: &str) -> Result<GithubRelease> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let bytes = curl_bytes(&url)?;
    serde_json::from_slice(&bytes).map_err(|e| AppError::Network(format!("release JSON: {e}")))
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn verify_checksum(path: &Path, checksums_text: &str, asset_name: &str) -> Result<()> {
    let expected = checksums_text
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            if name == asset_name { Some(hash.to_string()) } else { None }
        })
        .ok_or_else(|| AppError::Network(format!("no checksum for {asset_name}")))?;
    let actual = sha256_file(path)?;
    if !actual.eq_ignore_ascii_case(&expected) {
        return Err(AppError::Network(format!(
            "checksum mismatch for {asset_name}: expected {expected}, got {actual}"
        )));
    }
    Ok(())
}

pub fn extract_binary_from_targz(archive: &Path, binary_name: &str, dest: &Path) -> Result<()> {
    let file = fs::File::open(archive)?;
    let mut tar = tar::Archive::new(GzDecoder::new(file));
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_path_buf();
        if path.file_name().and_then(|f| f.to_str()) == Some(binary_name) {
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            let tmp = dest.with_extension("hugokit-download.tmp");
            entry.unpack(&tmp)?;
            fs::rename(&tmp, dest)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(dest)?.permissions();
                perms.set_mode(0o755);
                fs::set_permissions(dest, perms)?;
            }
            return Ok(());
        }
    }
    Err(AppError::Network(format!("{binary_name} not found in archive")))
}

fn asset<'a>(release: &'a GithubRelease, name: &str) -> Option<&'a GithubAsset> {
    release.assets.iter().find(|a| a.name == name)
}

fn mac_arch_suffix() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "amd64",
    }
}

/// Which macOS release asset to download, and how to unpack it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacPackage {
    TarGz,
    Pkg,
}

impl MacPackage {
    pub fn from_name(name: &str) -> Option<Self> {
        if name.ends_with(".tar.gz") {
            Some(Self::TarGz)
        } else if name.ends_with(".pkg") {
            Some(Self::Pkg)
        } else {
            None
        }
    }
}

/// Ordered candidate asset names for a macOS install of `version`.
///
/// Hugo up to 0.169 shipped the extended edition as `hugo_extended_<v>_darwin-universal.tar.gz`
/// (and, for some releases, an extended `.pkg`). From 0.170 the extended edition is gone and macOS
/// builds are published only as a universal `.pkg` named `hugo_<v>_darwin-universal.pkg`.
pub fn macos_asset_candidates(version: &str, arch_suffix: &str) -> Vec<String> {
    vec![
        format!("hugo_extended_{version}_darwin-universal.tar.gz"),
        format!("hugo_extended_{version}_darwin-{arch_suffix}.tar.gz"),
        format!("hugo_extended_{version}_darwin-universal.pkg"),
        format!("hugo_{version}_darwin-universal.pkg"),
        format!("hugo_{version}_darwin-universal.tar.gz"),
        format!("hugo_{version}_darwin-{arch_suffix}.tar.gz"),
    ]
}

/// Pick the first candidate present in the release.
pub fn pick_macos_asset<'a>(release: &'a GithubRelease, version: &str) -> Option<(&'a GithubAsset, MacPackage)> {
    for name in macos_asset_candidates(version, mac_arch_suffix()) {
        if let (Some(found), Some(kind)) = (asset(release, &name), MacPackage::from_name(&name)) {
            return Some((found, kind));
        }
    }
    None
}

/// Extract `binary_name` from a flat macOS installer package without root privileges:
/// `pkgutil --expand-full` unpacks the xar archive and its payloads into a scratch
/// directory, then the single binary is copied out. Nothing is installed system-wide.
pub fn extract_binary_from_pkg(package: &Path, binary_name: &str, dest: &Path) -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let expanded = scratch.path().join("expanded");
    let out = Command::new("/usr/sbin/pkgutil")
        .arg("--expand-full")
        .arg(package)
        .arg(&expanded)
        .output()?;
    if !out.status.success() {
        return Err(AppError::Network(format!(
            "pkgutil --expand-full failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let found = walkdir::WalkDir::new(&expanded)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .find(|e| {
            e.file_name() == binary_name
                && e.file_type().is_file()
                && e.path().components().any(|c| c.as_os_str() == "Payload")
        })
        .map(|e| e.into_path())
        .ok_or_else(|| AppError::Network(format!("{binary_name} not found in package")))?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("hugokit-download.tmp");
    fs::copy(&found, &tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&tmp)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&tmp, perms)?;
    }
    fs::rename(&tmp, dest)?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum InstallOutcome {
    HomebrewStarted { command: String },
    Installed { path: String, version: String },
}

/// Auto-install Hugo. If Homebrew is present, run `brew install hugo`;
/// otherwise download the verified macOS release from GitHub (extended `.tar.gz`
/// on older releases, universal `.pkg` extracted without root on 0.170+) into
/// ~/.local/bin/hugo.
/// A failed or interrupted install never overwrites an existing Hugo binary.
pub fn install_hugo() -> Result<InstallOutcome> {
    if has_homebrew() {
        let out = Command::new("/opt/homebrew/bin/brew").args(["install", "hugo"]).output()
            .or_else(|_| Command::new("brew").args(["install", "hugo"]).output())?;
        if !out.status.success() {
            return Err(AppError::Command {
                cmd: "brew install hugo".into(),
                message: String::from_utf8_lossy(&out.stderr).trim().to_string(),
            });
        }
        return Ok(InstallOutcome::HomebrewStarted { command: "brew install hugo".into() });
    }

    let release = fetch_latest_release("gohugoio/hugo")?;
    let version = release.tag_name.trim_start_matches('v');
    let (chosen, kind) = pick_macos_asset(&release, version)
        .ok_or_else(|| AppError::Network(format!("no macOS Hugo asset for {version}")))?;

    let dir = tempfile::tempdir()?;
    let archive = dir.path().join(&chosen.name);
    curl_download(&chosen.browser_download_url, &archive)?;
    if let Some(checksums) = asset(&release, "hugo_checksums.txt") {
        match curl_bytes(&checksums.browser_download_url) {
            Ok(text) => verify_checksum(&archive, &String::from_utf8_lossy(&text), &chosen.name)?,
            Err(e) => return Err(AppError::Network(format!("checksum verification failed: {e}"))),
        }
    } else {
        return Err(AppError::Network("release has no hugo_checksums.txt".into()));
    }

    let target_dir = hugo_install_dir();
    fs::create_dir_all(&target_dir)?;
    let staged = target_dir.join("hugo.hugokit-staging");
    match kind {
        MacPackage::TarGz => extract_binary_from_targz(&archive, "hugo", &staged)?,
        MacPackage::Pkg => extract_binary_from_pkg(&archive, "hugo", &staged)?,
    }
    let out = Command::new(&staged).arg("version").output()?;
    let info = parse_version(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| AppError::Network("downloaded hugo failed version check".into()))?;
    let final_path = target_dir.join("hugo");
    fs::rename(&staged, &final_path)?;
    Ok(InstallOutcome::Installed { path: final_path.to_string_lossy().to_string(), version: info.version })
}

/// True when the site carries SCSS/Sass sources that Hugo must compile with Dart Sass.
/// Walks the site (themes included) while skipping build output, VCS and dependency trees.
pub fn site_needs_sass(site_root: &Path) -> bool {
    const SKIP: &[&str] = &[".git", "node_modules", "public", "resources", ".hugokit"];
    walkdir::WalkDir::new(site_root)
        .max_depth(8)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !SKIP.contains(&e.file_name().to_string_lossy().as_ref()))
        .filter_map(|e| e.ok())
        .any(|e| {
            e.file_type().is_file()
                && matches!(e.path().extension().and_then(|x| x.to_str()), Some("scss" | "sass"))
        })
}

/// Make sure Dart Sass is available when the site uses Sass: download a verified copy next
/// to Hugo when neither `sass` on PATH nor a bundled copy exists. Returns whether Sass is
/// available afterwards; download failures are reported as `false` and never abort the caller.
pub fn ensure_sass_for_site(site_root: &Path) -> bool {
    if !site_needs_sass(site_root) {
        return true;
    }
    let Some(hugo) = crate::hugo::detect::detect_hugo() else { return false; };
    let hugo_path = Path::new(&hugo.path);
    let hugo_dir = hugo_path.parent().unwrap_or_else(|| Path::new(""));
    if crate::hugo::detect::has_dart_sass(hugo_dir) {
        return true;
    }
    ensure_dart_sass(Some(hugo_path)).is_ok()
}

/// Ensure Dart Sass is available next to Hugo or in PATH; download a verified copy if not.
pub fn ensure_dart_sass(hugo_path: Option<&Path>) -> Result<PathBuf> {
    let target_dir = hugo_path.and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_else(hugo_install_dir);
    if crate::hugo::detect::has_dart_sass(&target_dir) {
        return Ok(target_dir.join("sass"));
    }
    let release = fetch_latest_release("sass/dart-sass")?;
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "x64",
    };
    let name = format!("dart-sass-{release_tag}_macos_{arch}.tar.gz", release_tag = release.tag_name);
    let chosen = asset(&release, &name)
        .ok_or_else(|| AppError::Network(format!("no Dart Sass asset {name}")))?;
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join(&chosen.name);
    curl_download(&chosen.browser_download_url, &archive)?;
    if let Some(checksums) = asset(&release, "checksums.txt") {
        let text = curl_bytes(&checksums.browser_download_url)?;
        verify_checksum(&archive, &String::from_utf8_lossy(&text), &chosen.name)?;
    }
    let extract_dir = dir.path().join("extract");
    fs::create_dir_all(&extract_dir)?;
    let file = fs::File::open(&archive)?;
    tar::Archive::new(GzDecoder::new(file)).unpack(&extract_dir)?;
    let sass_bin = walkdir::WalkDir::new(&extract_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .find(|e| e.file_name() == "sass" && e.metadata().map(|m| m.is_file()).unwrap_or(false))
        .map(|e| e.into_path())
        .ok_or_else(|| AppError::Network("sass binary missing from archive".into()))?;
    fs::create_dir_all(&target_dir)?;
    let dest = target_dir.join("sass");
    fs::copy(&sass_bin, &dest)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&dest)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&dest, perms)?;
    }
    let _ = info_for_binary; // keep detect import used for potential future probes
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_github_release_assets() {
        let json = r#"{"tag_name":"v0.160.1","assets":[{"name":"hugo_extended_0.160.1_darwin-universal.tar.gz","browser_download_url":"https://example.com/a.tgz"},{"name":"hugo_checksums.txt","browser_download_url":"https://example.com/c.txt"}]}"#;
        let r: GithubRelease = serde_json::from_str(json).unwrap();
        assert_eq!(r.tag_name, "v0.160.1");
        assert_eq!(asset(&r, "hugo_checksums.txt").unwrap().name, "hugo_checksums.txt");
    }

    #[test]
    fn verifies_sha256_checksum() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hugo.tgz");
        fs::write(&p, b"hugo-binary").unwrap();
        let hash = sha256_file(&p).unwrap();
        let text = format!("{hash}  hugo.tgz\n");
        verify_checksum(&p, &text, "hugo.tgz").unwrap();
        let bad = format!("{}  hugo.tgz\n", "0".repeat(64));
        assert!(verify_checksum(&p, &bad, "hugo.tgz").is_err());
    }

    #[test]
    fn extracts_binary_from_targz() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("hugo"), b"#!/bin/sh\necho hugo").unwrap();
        let archive = dir.path().join("hugo.tar.gz");
        let status = Command::new("/usr/bin/tar")
            .args(["-czf", archive.to_str().unwrap(), "-C", src.to_str().unwrap(), "hugo"])
            .status().unwrap();
        assert!(status.success());
        let dest = dir.path().join("out/hugo");
        extract_binary_from_targz(&archive, "hugo", &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"#!/bin/sh\necho hugo");
    }

    #[test]
    fn macos_asset_prefers_extended_targz_then_falls_back_to_pkg() {
        let old: GithubRelease = serde_json::from_str(r#"{"tag_name":"v0.160.1","assets":[
            {"name":"hugo_0.160.1_darwin-universal.pkg","browser_download_url":"https://example.com/plain.pkg"},
            {"name":"hugo_extended_0.160.1_darwin-universal.pkg","browser_download_url":"https://example.com/ext.pkg"},
            {"name":"hugo_extended_0.160.1_darwin-universal.tar.gz","browser_download_url":"https://example.com/ext.tgz"}
        ]}"#).unwrap();
        let (picked, kind) = pick_macos_asset(&old, "0.160.1").unwrap();
        assert_eq!(picked.name, "hugo_extended_0.160.1_darwin-universal.tar.gz");
        assert_eq!(kind, MacPackage::TarGz);

        let current: GithubRelease = serde_json::from_str(r#"{"tag_name":"v0.173.2","assets":[
            {"name":"hugo_0.173.2_linux-amd64.tar.gz","browser_download_url":"https://example.com/linux.tgz"},
            {"name":"hugo_withdeploy_0.173.2_darwin-universal.pkg","browser_download_url":"https://example.com/wd.pkg"},
            {"name":"hugo_0.173.2_darwin-universal.pkg","browser_download_url":"https://example.com/plain.pkg"},
            {"name":"hugo_0.173.2_checksums.txt","browser_download_url":"https://example.com/c.txt"}
        ]}"#).unwrap();
        let (picked, kind) = pick_macos_asset(&current, "0.173.2").unwrap();
        assert_eq!(picked.name, "hugo_0.173.2_darwin-universal.pkg");
        assert_eq!(kind, MacPackage::Pkg);

        let none: GithubRelease = serde_json::from_str(r#"{"tag_name":"v9.9.9","assets":[{"name":"hugo_9.9.9_windows-amd64.zip","browser_download_url":"https://example.com/w.zip"}]}"#).unwrap();
        assert!(pick_macos_asset(&none, "9.9.9").is_none());
    }

    #[test]
    fn site_needs_sass_only_when_scss_or_sass_sources_exist() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("static/css")).unwrap();
        fs::write(root.join("static/css/main.css"), "body{}").unwrap();
        assert!(!site_needs_sass(root));
        // SCSS hidden in build output or dependencies does not count.
        fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        fs::write(root.join("node_modules/pkg/a.scss"), "x").unwrap();
        fs::create_dir_all(root.join("public/css")).unwrap();
        fs::write(root.join("public/css/site.scss"), "x").unwrap();
        assert!(!site_needs_sass(root));
        // Theme or project assets do count.
        fs::create_dir_all(root.join("themes/ananke/assets/scss")).unwrap();
        fs::write(root.join("themes/ananke/assets/scss/main.scss"), "$c: red;").unwrap();
        assert!(site_needs_sass(root));
        fs::remove_dir_all(root.join("themes")).unwrap();
        fs::create_dir_all(root.join("assets/sass")).unwrap();
        fs::write(root.join("assets/sass/main.sass"), "body
  color: red").unwrap();
        assert!(site_needs_sass(root));
    }

    #[test]
    fn extracts_binary_from_pkg_without_root() {
        // Builds a throwaway flat package with pkgbuild; skipped where it is unavailable.
        if !Path::new("/usr/bin/pkgbuild").exists() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        fs::create_dir_all(root.join("usr/local/bin")).unwrap();
        fs::write(root.join("usr/local/bin/hugo"), b"#!/bin/sh\necho 'hugo v0.999.0 darwin/amd64'\n").unwrap();
        let package = dir.path().join("fake.pkg");
        let status = Command::new("/usr/bin/pkgbuild")
            .args(["--root", root.to_str().unwrap(), "--identifier", "com.hugokit.test", "--version", "0.1", "--install-location", "/", package.to_str().unwrap()])
            .status().unwrap();
        assert!(status.success());
        let dest = dir.path().join("out/hugo");
        extract_binary_from_pkg(&package, "hugo", &dest).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"#!/bin/sh\necho 'hugo v0.999.0 darwin/amd64'\n");
        let out = Command::new(&dest).arg("version").output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).contains("hugo v0.999.0"));
        // A package that does not contain the binary is rejected.
        assert!(extract_binary_from_pkg(&package, "sass", &dir.path().join("out/sass")).is_err());
    }
}

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::domain::site::ensure_gitignore;
use crate::domain::{AppError, Result};
use crate::hugo::command::{build_args, format_command, path_with_hugo_dir, BuildOptions};
use crate::hugo::detect::detect_hugo;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BuildOutcome {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub command: String,
    pub duration_secs: f64,
    pub output_dir: String,
    pub warnings: Vec<String>,
    pub deprecations: Vec<String>,
}

pub fn isolated_output_rel() -> &'static str {
    ".hugokit/build/check"
}

/// Build the site into `.hugokit/build/check`, never touching `public/`.
pub fn build_isolated(site_root: &Path, opts: &BuildOptions) -> Result<BuildOutcome> {
    let hugo = detect_hugo().ok_or(AppError::HugoNotFound)?;
    let _ = ensure_gitignore(site_root);
    let out_dir = site_root.join(isolated_output_rel());
    if out_dir.exists() {
        fs::remove_dir_all(&out_dir)?;
    }
    fs::create_dir_all(&out_dir)?;
    let mut o = opts.clone();
    o.destination = Some(isolated_output_rel().to_string());
    let args = build_args(&o)?;
    let command = format_command(Path::new(&hugo.path), &args);
    let started = Instant::now();
    let output = Command::new(&hugo.path)
        .current_dir(site_root)
        .args(&args)
        .env("PATH", path_with_hugo_dir(&hugo.path))
        .output()?;
    let duration = started.elapsed().as_secs_f64();
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let combined = format!("{stdout}\n{stderr}");
    let warnings = combined
        .lines()
        .filter(|l| l.contains("WARN") || l.contains("Warning"))
        .map(|l| l.to_string())
        .collect();
    let deprecations = combined
        .lines()
        .filter(|l| l.to_lowercase().contains("deprecat"))
        .map(|l| l.to_string())
        .collect();
    Ok(BuildOutcome {
        success: output.status.success(),
        stdout,
        stderr,
        command,
        duration_secs: duration,
        output_dir: isolated_output_rel().to_string(),
        warnings,
        deprecations,
    })
}

pub fn output_dir(site_root: &Path) -> PathBuf {
    site_root.join(isolated_output_rel())
}

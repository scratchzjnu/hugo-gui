use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::domain::{AppError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerOptions {
    pub port: u16,
    pub build_drafts: bool,
    pub build_future: bool,
    pub build_expired: bool,
    pub disable_fast_render: bool,
    pub bind_all: bool,
    pub open_browser: bool,
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            port: 1313,
            build_drafts: true,
            build_future: false,
            build_expired: false,
            disable_fast_render: false,
            bind_all: false,
            open_browser: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildOptions {
    pub minify: bool,
    pub gc: bool,
    pub build_drafts: bool,
    pub build_future: bool,
    pub build_expired: bool,
    pub clean_destination_dir: bool,
    pub enable_git_info: bool,
    pub environment: Option<String>,
    pub base_url: Option<String>,
    pub destination: Option<String>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            minify: true,
            gc: true,
            build_drafts: false,
            build_future: false,
            build_expired: false,
            clean_destination_dir: false,
            enable_git_info: false,
            environment: None,
            base_url: None,
            destination: None,
        }
    }
}

pub fn validate_environment(env: &str) -> Result<String> {
    if env.is_empty()
        || !env.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || env.starts_with('-')
    {
        return Err(AppError::Invalid(format!("invalid Hugo environment: {env}")));
    }
    Ok(env.to_string())
}

pub fn server_args(opts: &ServerOptions) -> Vec<String> {
    let mut args = vec![
        "server".to_string(),
        "--port".to_string(),
        opts.port.to_string(),
        "--baseURL".to_string(),
        format!("http://localhost:{}/", opts.port),
    ];
    if opts.build_drafts { args.push("--buildDrafts".into()); }
    if opts.build_future { args.push("--buildFuture".into()); }
    if opts.build_expired { args.push("--buildExpired".into()); }
    if opts.disable_fast_render { args.push("--disableFastRender".into()); }
    if opts.bind_all { args.push("--bind".into()); args.push("0.0.0.0".into()); }
    args
}

pub fn build_args(opts: &BuildOptions) -> Result<Vec<String>> {
    let mut args: Vec<String> = Vec::new();
    let flags = [
        ("gc", opts.gc),
        ("minify", opts.minify),
        ("buildDrafts", opts.build_drafts),
        ("buildFuture", opts.build_future),
        ("buildExpired", opts.build_expired),
        ("cleanDestinationDir", opts.clean_destination_dir),
        ("enableGitInfo", opts.enable_git_info),
    ];

    for (flag, on) in flags {
        if on { args.push(format!("--{flag}")); }
    }
    if let Some(env) = &opts.environment {
        args.push("--environment".into());
        args.push(validate_environment(env)?);
    }
    if let Some(base) = &opts.base_url {
        args.push("--baseURL".into());
        args.push(base.clone());
    }
    if let Some(dest) = &opts.destination {
        args.push("--destination".into());
        args.push(dest.clone());
    }
    Ok(args)
}

/// PATH with Hugo's directory prepended, so a Dart Sass downloaded next to Hugo is
/// discoverable by every Hugo invocation (server, check build, publish builds).
pub fn path_with_hugo_dir(hugo_path: &str) -> String {
    let dir = Path::new(hugo_path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let current = std::env::var("PATH").unwrap_or_default();
    if dir.is_empty() { current } else { format!("{dir}:{current}") }
}

pub fn format_command(hugo: &Path, args: &[String]) -> String {
    let mut s = hugo.to_string_lossy().to_string();
    for a in args {
        s.push(' ');
        if a.contains(' ') || a.contains('"') {
            s.push('"');
            s.push_str(&a.replace('"', "\\\""));
            s.push('"');
        } else {
            s.push_str(a);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_with_hugo_dir_prepends_the_hugo_directory() {
        let p = path_with_hugo_dir("/tmp/hugokit-bin/hugo");
        assert!(p.starts_with("/tmp/hugokit-bin:"), "got {p}");
        // A bare command name has no directory to prepend; PATH must not gain an empty entry.
        let bare = path_with_hugo_dir("hugo");
        assert!(!bare.starts_with(':'));
    }

    #[test]
    fn server_args_include_local_base_url() {
        let o = ServerOptions { port: 1314, bind_all: true, ..Default::default() };
        let a = server_args(&o);
        assert!(a.contains(&"--buildDrafts".to_string()));
        assert!(a.contains(&"--bind".to_string()));
        assert!(a.windows(2).any(|w| w == ["--baseURL", "http://localhost:1314/"]));
    }

    #[test]
    fn build_args_respect_defaults_and_environment() {
        let o = BuildOptions { environment: Some("production".into()), ..Default::default() };
        let a = build_args(&o).unwrap();
        assert!(a.contains(&"--minify".to_string()));
        assert!(a.contains(&"--gc".to_string()));
        assert!(!a.contains(&"--buildDrafts".to_string()));
        assert!(a.windows(2).any(|w| w == ["--environment", "production"]));
    }

    #[test]
    fn rejects_malicious_environment() {
        assert!(validate_environment("--evil").is_err());
        assert!(validate_environment("prod env").is_err());
        assert_eq!(validate_environment("staging_1").unwrap(), "staging_1");
    }
}

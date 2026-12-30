use crate::app::state::AppState;
use crate::domain::paths::app_support_dir;

/// Redact the user's home directory and anything resembling a credential.
pub fn sanitize(text: &str) -> String {
    let home = dirs::home_dir().map(|h| h.to_string_lossy().to_string()).unwrap_or_default();
    let mut out = if home.is_empty() { text.to_string() } else { text.replace(&home, "~") };
    for marker in ["ghp_", "gho_", "github_pat_", "password=", "password:", "token="] {
        if let Some(pos) = out.find(marker) {
            let start = out[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
            let end = out[pos..].find('\n').map(|i| pos + i).unwrap_or(out.len());
            out.replace_range(start..end, "[redacted]");
        }
    }
    out
}

pub fn build_report(state: &AppState) -> String {
    let app_settings = state.app_settings();
    let hugo = crate::hugo::detect::detect_hugo();
    let log = state.logs.export_text(false);
    let log_tail: String = log.lines().rev().take(80).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    let mut dirs = String::new();
    for d in [crate::domain::paths::app_support_dir(), app_support_dir().join("snapshots")] {
        dirs.push_str(&format!("- {} (exists: {})\n", sanitize(&d.to_string_lossy()), d.exists()));
    }
    let raw = format!(
        "# HugoKit RS diagnostics\n\nApp: hugokit-rs {}\nmacOS: {}\nArch: {}\nHugo: {}\nHugo path: {}\nAppearance: {}\nShow menu bar icon: {}\nRestart servers on open: {}\n\n## App directories\n{}\n## Latest log\n{}\n",
        env!("CARGO_PKG_VERSION"),
        std::process::Command::new("sw_vers").arg("-productVersion").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default(),
        std::env::consts::ARCH,
        hugo.as_ref().map(|h| format!("{} (extended: {})", h.version, h.extended)).unwrap_or_else(|| "not found".into()),
        hugo.as_ref().map(|h| sanitize(&h.path)).unwrap_or_default(),
        app_settings.appearance,
        app_settings.show_menu_bar_icon,
        app_settings.restart_servers_on_open,
        dirs,
        sanitize(&log_tail),
    );
    sanitize(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_home_and_tokens() {
        let home = dirs::home_dir().unwrap().to_string_lossy().to_string();
        let s = format!("path {home}/site\ntoken=abc123\nok line");
        let out = sanitize(&s);
        assert!(!out.contains(&home));
        assert!(out.contains("~/site"));
        assert!(!out.contains("abc123"));
        assert!(out.contains("ok line"));
    }
}

//! Embedded files for the HugoKit Starter template.
//!
//! The template lives as real files under `src-tauri/starter/` so it can be edited and previewed
//! like a normal Hugo theme; they are compiled into the binary with `include_str!`.

use serde::{Deserialize, Serialize};

/// Optional sections of the Starter. All default to on, matching HugoKit's Starter.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StarterOptions {
    pub blog: bool,
    pub projects: bool,
    pub about: bool,
    pub theme_toggle: bool,
    pub tags: bool,
}

impl Default for StarterOptions {
    fn default() -> Self {
        Self { blog: true, projects: true, about: true, theme_toggle: true, tags: true }
    }
}

/// Always-present template files: (path relative to the site root, contents).
pub const FILES: &[(&str, &str)] = &[
    ("content/archives.md", include_str!("../../starter/content/archives.md")),
    ("content/colophon.md", include_str!("../../starter/content/colophon.md")),
    ("layouts/404.html", include_str!("../../starter/layouts/404.html")),
    ("layouts/index.html", include_str!("../../starter/layouts/index.html")),
    ("layouts/index.json", include_str!("../../starter/layouts/index.json")),
    ("layouts/index.llms.txt", include_str!("../../starter/layouts/index.llms.txt")),
    ("layouts/robots.txt", include_str!("../../starter/layouts/robots.txt")),
    ("layouts/_default/baseof.html", include_str!("../../starter/layouts/_default/baseof.html")),
    ("layouts/_default/list.html", include_str!("../../starter/layouts/_default/list.html")),
    ("layouts/_default/single.html", include_str!("../../starter/layouts/_default/single.html")),
    ("layouts/_default/archives.html", include_str!("../../starter/layouts/_default/archives.html")),
    ("layouts/partials/head.html", include_str!("../../starter/layouts/partials/head.html")),
    ("layouts/partials/seo.html", include_str!("../../starter/layouts/partials/seo.html")),
    ("layouts/partials/header.html", include_str!("../../starter/layouts/partials/header.html")),
    ("layouts/partials/footer.html", include_str!("../../starter/layouts/partials/footer.html")),
    ("layouts/partials/search.html", include_str!("../../starter/layouts/partials/search.html")),
    ("assets/css/main.scss", include_str!("../../starter/assets/css/main.scss")),
    ("static/js/app.js", include_str!("../../starter/static/js/app.js")),
    ("static/favicon.svg", include_str!("../../starter/static/favicon.svg")),
];

pub const ABOUT_FILE: (&str, &str) = ("content/about.md", include_str!("../../starter/content/about.md"));
pub const CONFIG_TEMPLATE: &str = include_str!("../../starter/hugo.toml");

/// Render `hugo.toml` for a new Starter site with the chosen options.
pub fn render_config(name: &str, opts: &StarterOptions) -> String {
    let safe_name = name.replace('\\', "\\\\").replace('"', "\\\"");
    let mut cfg = CONFIG_TEMPLATE.replace("__SITE_NAME__", &safe_name);
    if !opts.theme_toggle {
        cfg = cfg.replace("showThemeToggle = true", "showThemeToggle = false");
    }
    if !opts.tags {
        cfg = cfg.replace("[taxonomies]\n  tag = \"tags\"\n  category = \"categories\"\n", "");
    }
    cfg
}

/// Extra section indexes created only when the matching option is on.
pub fn optional_sections(opts: &StarterOptions) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if opts.blog {
        out.push(("content/posts/_index.md", "+++\ntitle = \"Blog\"\ndraft = false\n+++\n\nNotes, updates and longer writes.\n".to_string()));
    }
    if opts.projects {
        out.push(("content/projects/_index.md", "+++\ntitle = \"Projects\"\ndraft = false\n+++\n\nThings I am building.\n".to_string()));
    }
    out
}

pub fn home_content(name: &str) -> String {
    let safe = name.replace('"', "\\\"");
    format!("+++\ntitle = \"{safe}\"\ndraft = false\n+++\n\nWelcome to {safe}. Edit `content/_index.md` to change this text.\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_reflects_options() {
        let all = render_config("My Site", &StarterOptions::default());
        assert!(all.contains("title = \"My Site\""));
        assert!(all.contains("showThemeToggle = true"));
        assert!(all.contains("[taxonomies]"));
        let minimal = render_config("Plain", &StarterOptions { blog: false, projects: false, about: false, theme_toggle: false, tags: false });
        assert!(minimal.contains("showThemeToggle = false"));
        assert!(!minimal.contains("[taxonomies]"));
        assert!(optional_sections(&StarterOptions { blog: false, projects: false, about: false, theme_toggle: false, tags: false }).is_empty());
    }

    #[test]
    fn starter_files_cover_every_feature_area() {
        let paths: Vec<&str> = FILES.iter().map(|(p, _)| *p).collect();
        for expected in ["layouts/404.html", "layouts/index.json", "layouts/index.llms.txt", "layouts/partials/seo.html", "static/js/app.js", "assets/css/main.scss", "layouts/partials/search.html"] {
            assert!(paths.contains(&expected), "missing starter file {expected}");
        }
        // The Starter stylesheet is SCSS compiled through Hugo Pipes with Dart Sass,
        // matching HugoKit's Starter rather than shipping a pre-built static sheet.
        let scss = FILES.iter().find(|(p, _)| *p == "assets/css/main.scss").map(|(_, b)| *b).unwrap();
        assert!(scss.contains("@mixin dark-palette") && scss.contains("#{$accent}"));
        let head = FILES.iter().find(|(p, _)| *p == "layouts/partials/head.html").map(|(_, b)| *b).unwrap();
        assert!(head.contains("css.Sass") && head.contains(r#""transpiler" "dartsass""#), "head must compile SCSS via Hugo Pipes");
        assert!(!FILES.iter().any(|(p, _)| p.starts_with("static/css")), "no pre-built static css in the Starter");
        assert!(CONFIG_TEMPLATE.contains("enableRobotsTXT = true"));
        assert!(CONFIG_TEMPLATE.contains("[outputFormats.LLMS]"));
    }
}

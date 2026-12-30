//! Inter-app URL scheme: `hugokit-rs://start/<site-id>`, `stop/<site-id>`, `restart/<site-id>`,
//! `check/<site-id>`, `stop` (all) and `open`. Lets other apps / Shortcuts control servers.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlAction {
    /// Bring the main window forward.
    Open,
    Start(String),
    Stop(String),
    StopAll,
    Restart(String),
    Check(String),
}

/// Parse a `hugokit-rs://…` (also accepts `hugokit://…`) URL. Returns `None` for anything else.
pub fn parse(input: &str) -> Option<UrlAction> {
    let trimmed = input.trim();
    let rest = trimmed
        .strip_prefix("hugokit-rs://")
        .or_else(|| trimmed.strip_prefix("hugokit://"))?;
    let rest = rest.trim_end_matches('/');
    if rest.is_empty() {
        return Some(UrlAction::Open);
    }
    let (action, arg) = match rest.split_once('/') {
        Some((a, b)) => (a, Some(b.trim_matches('/').to_string())),
        None => (rest, None),
    };
    let arg = arg.filter(|a| !a.is_empty());
    match action.to_ascii_lowercase().as_str() {
        "open" => Some(UrlAction::Open),
        "start" => arg.map(UrlAction::Start),
        "restart" => arg.map(UrlAction::Restart),
        "check" => arg.map(UrlAction::Check),
        "stop" => Some(match arg {
            Some(id) => UrlAction::Stop(id),
            None => UrlAction::StopAll,
        }),
        _ => None,
    }
}

/// Extract the first scheme URL from a list of CLI arguments.
pub fn from_args<I: IntoIterator<Item = String>>(args: I) -> Vec<UrlAction> {
    args.into_iter().filter_map(|a| parse(&a)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_start_and_restart() {
        assert_eq!(parse("hugokit-rs://start/abc123"), Some(UrlAction::Start("abc123".into())));
        assert_eq!(parse("hugokit-rs://restart/abc123/"), Some(UrlAction::Restart("abc123".into())));
        assert_eq!(parse("hugokit://restart/abc123"), Some(UrlAction::Restart("abc123".into())));
    }

    #[test]
    fn stop_with_and_without_site() {
        assert_eq!(parse("hugokit-rs://stop/abc"), Some(UrlAction::Stop("abc".into())));
        assert_eq!(parse("hugokit-rs://stop"), Some(UrlAction::StopAll));
        assert_eq!(parse("hugokit-rs://stop/"), Some(UrlAction::StopAll));
    }

    #[test]
    fn case_insensitive_action_but_not_prefix() {
        assert_eq!(parse("hugokit-rs://START/abc"), Some(UrlAction::Start("abc".into())));
        assert_eq!(parse("HUGOKIT-RS://start/abc"), None);
    }

    #[test]
    fn rejects_unknown_and_malformed() {
        assert_eq!(parse("hugokit-rs://delete/abc"), None);
        assert_eq!(parse("hugokit-rs://start"), None);
        assert_eq!(parse("https://example.com/start/abc"), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse("hugokit-rs://"), Some(UrlAction::Open));
    }

    #[test]
    fn collects_actions_from_args() {
        let args = vec!["--flag".to_string(), "hugokit-rs://start/a".into(), "hugokit-rs://stop/b".into(), "junk".into()];
        let actions = from_args(args);
        assert_eq!(actions, vec![UrlAction::Start("a".into()), UrlAction::Stop("b".into())]);
    }
}

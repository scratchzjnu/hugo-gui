//! macOS platform integration: menu bar extra (tray), native notifications and crash reports.
//!
//! Everything here is deliberately dependency-light: notifications go through
//! `/usr/bin/osascript`, the tray uses Tauri's built-in `tray-icon` support and crash reports
//! are plain files under the app support directory.

use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::app::state::{AppState, NotificationSettings};
use crate::domain::paths::app_support_dir;
use crate::hugo::server::ServerState;
use crate::publish::github::GitHubPagesTarget;

pub const TRAY_ID: &str = "main-tray";
const ICON_IDLE: &[u8] = include_bytes!("../../icons/tray-idle.png");
const ICON_RUNNING: &[u8] = include_bytes!("../../icons/tray-running.png");

// ---------------------------------------------------------------------------
// Notifications
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyEvent {
    ServerStarted,
    ServerStoppedUnexpectedly,
    PublishSucceeded,
    PublishFailed,
}

/// Whether the user wants a notification for this event.
pub fn event_enabled(settings: &NotificationSettings, ev: NotifyEvent) -> bool {
    match ev {
        NotifyEvent::ServerStarted => settings.server_started,
        NotifyEvent::ServerStoppedUnexpectedly => settings.server_stopped_unexpectedly,
        NotifyEvent::PublishSucceeded => settings.publish_succeeded,
        NotifyEvent::PublishFailed => settings.publish_failed,
    }
}

/// Quote a string for AppleScript (`display notification`).
pub fn applescript_quote(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
    format!("\"{}\"", cleaned.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn applescript_for_notification(title: &str, body: &str) -> String {
    format!("display notification {} with title {}", applescript_quote(body), applescript_quote(title))
}

/// Post a native macOS notification banner. Returns Err when osascript is unavailable or fails,
/// which is the graceful degradation path (callers never treat it as fatal).
pub fn post_notification(title: &str, body: &str) -> Result<(), String> {
    let script = applescript_for_notification(title, body);
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Fire a notification for `ev` if the user enabled it. Returns true when a banner was posted.
pub fn notify_event(state: &AppState, ev: NotifyEvent, title: &str, body: &str) -> bool {
    let settings = state.app_settings();
    if !event_enabled(&settings.notifications, ev) {
        return false;
    }
    post_notification(title, body).is_ok()
}

/// Open the macOS Notifications pane so the user can grant / repair permission.
pub fn open_notification_settings() -> Result<(), String> {
    Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.Notifications-Settings.extension")
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Crash reports
// ---------------------------------------------------------------------------

pub fn crash_file() -> PathBuf {
    app_support_dir().join("last-crash.txt")
}

/// Install a panic hook that records the panic (time, location, message, backtrace) to disk.
/// The report is surfaced in-app on the next launch; it is never uploaded anywhere.
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let message = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic payload".into()
        };
        let backtrace = std::backtrace::Backtrace::force_capture();
        let text = format!(
            "HugoKit RS crash report\nTime: {}\nLocation: {location}\nMessage: {message}\n\nBacktrace:\n{backtrace}\n",
            chrono::Utc::now().to_rfc3339()
        );
        let path = crash_file();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, text);
        default_hook(info);
    }));
}

/// Read and remove the crash report left by the previous run, if any.
pub fn take_crash_report() -> Option<String> {
    let path = crash_file();
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

// ---------------------------------------------------------------------------
// Menu bar extra
// ---------------------------------------------------------------------------

fn tray_image(running: bool) -> Image<'static> {
    let bytes = if running { ICON_RUNNING } else { ICON_IDLE };
    Image::from_bytes(bytes).expect("embedded tray icon is a valid PNG")
}

fn site_names(state: &AppState) -> Vec<(String, String)> {
    state
        .registry
        .lock()
        .map(|r| r.data.sites.iter().map(|s| (s.id.clone(), s.name.clone())).collect())
        .unwrap_or_default()
}

fn build_menu<R: Runtime>(
    app: &AppHandle<R>,
    running: &[String],
    names: &[(String, String)],
) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(app, "open", "Open HugoKit RS", true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    if running.is_empty() {
        menu.append(&MenuItem::with_id(app, "none", "No servers running", false, None::<&str>)?)?;
    } else {
        for id in running {
            let name = names
                .iter()
                .find(|(sid, _)| sid == id)
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| id.clone());
            menu.append(&MenuItem::with_id(app, format!("browser:{id}"), format!("Open {name} in Browser"), true, None::<&str>)?)?;
            menu.append(&MenuItem::with_id(app, format!("restart:{id}"), format!("Restart {name}"), true, None::<&str>)?)?;
            menu.append(&MenuItem::with_id(app, format!("stop:{id}"), format!("Stop {name}"), true, None::<&str>)?)?;
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
    }
    menu.append(&MenuItem::with_id(app, "quit", "Quit HugoKit RS", true, None::<&str>)?)?;
    Ok(menu)
}

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn open_browser(url: &str) {
    let _ = Command::new("/usr/bin/open").arg(url).status();
}

fn server_url(state: &ServerState) -> Option<String> {
    match state {
        ServerState::Running { url, .. } => Some(url.clone()),
        ServerState::ObservingExternal { port, .. } => Some(format!("http://localhost:{port}/")),
        _ => None,
    }
}

fn handle_menu_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    match id {
        "open" => show_main_window(app),
        "none" => {}
        "quit" => {
            tauri::async_runtime::block_on(state.servers.stop_all());
            app.exit(0);
        }
        _ => {
            if let Some((action, site_id)) = id.split_once(':') {
                let site_id = site_id.to_string();
                match action {
                    "stop" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = state.servers.stop(&site_id).await;
                        });
                    }
                    "restart" => {
                        tauri::async_runtime::spawn(async move {
                            let _ = state.servers.stop(&site_id).await;
                            if let Some(root) = state.site_root(&site_id) {
                                let opts = state.site_settings(&site_id).server;
                                if state.servers.start(&site_id, &root, opts).await.is_ok() {
                                    notify_event(&state, NotifyEvent::ServerStarted, "HugoKit RS", &format!("Server restarted for {}", site_id));
                                }
                            }
                        });
                    }
                    "browser" => {
                        if let Some(url) = server_url(&tauri::async_runtime::block_on(state.servers.state(&site_id))) {
                            open_browser(&url);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Rebuild the tray menu / icon from the current list of running sites.
fn refresh_tray<R: Runtime>(app: &AppHandle<R>, running: &[String]) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return; };
    let state = app.state::<Arc<AppState>>().inner().clone();
    let names = site_names(&state);
    if let Ok(menu) = build_menu(app, running, &names) {
        let _ = tray.set_menu(Some(menu));
    }
    let tooltip = if running.is_empty() {
        "HugoKit RS — no servers running".to_string()
    } else {
        format!("HugoKit RS — {} server{} running", running.len(), if running.len() == 1 { "" } else { "s" })
    };
    let _ = tray.set_tooltip(Some(&tooltip));
    if running.is_empty() {
        let _ = tray.set_icon_templated(Some(tray_image(false)));
    } else {
        let _ = tray.set_icon(Some(tray_image(true)));
    }
}

fn unexpected_title(site_id: &str, state: &AppState) -> String {
    state
        .registry
        .lock()
        .ok()
        .and_then(|r| r.data.sites.iter().find(|s| s.id == site_id).map(|s| s.name.clone()))
        .unwrap_or_else(|| site_id.to_string())
}

/// Background monitor: keeps the menu bar icon/menu in sync with server state and raises the
/// "server stopped unexpectedly" notification. Polling keeps us off the async runtime entirely.
fn spawn_monitor<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(1200));
        let Some(state_arc) = app.try_state::<Arc<AppState>>() else { continue; };
        let state = state_arc.inner().clone();
        let mut running = tauri::async_runtime::block_on(state.servers.running_site_ids());
        running.sort();
        let changed = {
            let mut last = match LAST_RUNNING.lock() {
                Ok(g) => g,
                Err(_) => continue,
            };
            if *last == running {
                false
            } else {
                *last = running.clone();
                true
            }
        };
        if changed {
            refresh_tray(&app, &running);
        }
        // Unexpected exits are queued by ServerManager when a managed process dies on its own.
        let exits: Vec<String> = state.servers.take_unexpected_exits();
        for site_id in exits {
            let name = unexpected_title(&site_id, &state);
            notify_event(
                &state,
                NotifyEvent::ServerStoppedUnexpectedly,
                "HugoKit RS",
                &format!("Server for {name} stopped unexpectedly"),
            );
        }
    });
}

static LAST_RUNNING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Install the menu bar extra. Called once from the Tauri `setup` hook.
pub fn setup_tray<R: Runtime>(app: &tauri::App<R>) -> tauri::Result<()> {
    let handle = app.handle().clone();
    let state = app.state::<Arc<AppState>>().inner().clone();
    let show = state.app_settings().show_menu_bar_icon;
    let menu = build_menu(&handle, &[], &[])?;
    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(tray_image(false))
        .tooltip("HugoKit RS — no servers running")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| handle_menu_event(app, event.id().0.as_str()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    if !show {
        let _ = tray.set_visible(false);
    }
    spawn_monitor(handle);
    Ok(())
}

/// Show or hide the menu bar extra (Settings › Show menu bar icon).
pub fn apply_menu_bar_setting<R: Runtime>(app: &AppHandle<R>, visible: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_visible(visible);
    }
}

/// Called by publish flows to raise succeeded / failed notifications.
pub fn notify_publish(state: &AppState, ok: bool, target: &str, detail: &str) {
    let (ev, title, body) = if ok {
        (NotifyEvent::PublishSucceeded, "Publish succeeded", format!("{target} — {detail}"))
    } else {
        (NotifyEvent::PublishFailed, "Publish failed", format!("{target} — {detail}"))
    };
    notify_event(state, ev, title, &body);
}

/// Human-readable target label for notifications.
pub fn target_label(kind: &crate::publish::TargetKind) -> String {
    match kind {
        crate::publish::TargetKind::GitHubPages(GitHubPagesTarget { repo, .. }) => repo.clone(),
        crate::publish::TargetKind::Host(h) => format!("{}:{}", h.host, h.remote_path),
        crate::publish::TargetKind::LocalDirectory(l) => l.path.clone(),
        crate::publish::TargetKind::ExternalBuild(_) => "external build".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_applescript_strings() {
        assert_eq!(applescript_quote("hi"), "\"hi\"");
        assert_eq!(applescript_quote("a \"b\" c"), "\"a \\\"b\\\" c\"");
        assert_eq!(applescript_quote("back\\slash"), "\"back\\\\slash\"");
        assert_eq!(applescript_quote("line1\nline2"), "\"line1 line2\"");
        let s = applescript_for_notification("Title", "Body");
        assert_eq!(s, "display notification \"Body\" with title \"Title\"");
    }

    #[test]
    #[ignore = "manual: posts a real banner through Notification Center (needs a desktop session)"]
    fn posts_a_real_notification_banner() {
        post_notification("HugoKit RS", "notification path verification").expect("osascript display notification");
    }

    #[test]
    fn notification_toggles_gate_events() {
        let mut n = NotificationSettings::default();
        assert!(event_enabled(&n, NotifyEvent::ServerStarted));
        assert!(event_enabled(&n, NotifyEvent::PublishFailed));
        n.server_started = false;
        n.publish_failed = false;
        assert!(!event_enabled(&n, NotifyEvent::ServerStarted));
        assert!(!event_enabled(&n, NotifyEvent::PublishFailed));
        assert!(event_enabled(&n, NotifyEvent::ServerStoppedUnexpectedly));
        assert!(event_enabled(&n, NotifyEvent::PublishSucceeded));
    }

    #[test]
    fn crash_file_location_is_inside_app_support() {
        assert!(crash_file().starts_with(app_support_dir()));
        assert_eq!(crash_file().file_name().unwrap(), "last-crash.txt");
    }

    #[test]
    fn server_url_maps_states() {
        assert_eq!(server_url(&ServerState::Stopped), None);
        assert_eq!(
            server_url(&ServerState::Running { port: 1313, url: "http://localhost:1313/".into(), pid: 1 }),
            Some("http://localhost:1313/".to_string())
        );
        assert_eq!(
            server_url(&ServerState::ObservingExternal { port: 1414, pid: 2 }),
            Some("http://localhost:1414/".to_string())
        );
    }
}

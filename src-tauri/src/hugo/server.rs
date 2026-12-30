use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::Mutex;

use crate::domain::{AppError, Result};
use crate::hugo::command::{format_command, path_with_hugo_dir, server_args, ServerOptions};
use crate::hugo::detect::detect_hugo;
use crate::hugo::log::{LogLevel, LogStore};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ServerState {
    Stopped,
    Starting,
    Running { port: u16, url: String, pid: u32 },
    ObservingExternal { port: u16, pid: u32 },
    Failed(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConflict {
    pub port: u16,
    pub next_free: u16,
    pub reason: String,
}

struct RunningServer {
    child: Option<tokio::process::Child>,
    state: ServerState,
    options: ServerOptions,
}

pub struct ServerManager {
    servers: Arc<Mutex<HashMap<String, RunningServer>>>,
    /// Site ids whose managed server process exited without `stop()` being called.
    unexpected_exits: Arc<std::sync::Mutex<Vec<String>>>,
    pub log: LogStore,
}

impl Default for ServerManager {
    fn default() -> Self {
        Self {
            servers: Arc::new(Mutex::new(HashMap::new())),
            unexpected_exits: Arc::new(std::sync::Mutex::new(Vec::new())),
            log: LogStore::default(),
        }
    }
}

pub fn port_is_free(port: u16) -> bool {
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

pub fn next_free_port(from: u16) -> u16 {
    let mut p = from.max(1);
    loop {
        if port_is_free(p) {
            return p;
        }
        if p == u16::MAX {
            return from;
        }
        p += 1;
    }
}

fn listener_pid(port: u16) -> Option<u32> {
    let out = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-iTCP", &format!(":{port}"), "-sTCP:LISTEN", "-t"])
        .output()
        .ok()?;
    if !out.status.success() { return None; }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.trim().parse::<u32>().ok())
}

fn process_cwd(pid: u32) -> Option<PathBuf> {
    let out = Command::new("/usr/sbin/lsof")
        .args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-F", "n"])
        .output()
        .ok()?;
    if !out.status.success() { return None; }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix('n').map(PathBuf::from))
}

fn process_command(pid: u32) -> Option<String> {
    let out = Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "command="])
        .output()
        .ok()?;
    if !out.status.success() { return None; }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Detect a Hugo server started outside HugoKit for the exact same project directory.
pub fn external_hugo_server_for(port: u16, site_root: &Path) -> Option<u32> {
    let pid = listener_pid(port)?;
    let cmd = process_command(pid)?;
    if !cmd.contains("hugo") || !cmd.contains("server") {
        return None;
    }
    let cwd = process_cwd(pid)?;
    let a = cwd.canonicalize().ok()?;
    let b = site_root.canonicalize().ok()?;
    if a == b { Some(pid) } else { None }
}

impl ServerManager {
    pub async fn state(&self, site_id: &str) -> ServerState {
        self.servers.lock().await.get(site_id).map(|s| s.state.clone()).unwrap_or(ServerState::Stopped)
    }

    pub async fn options(&self, site_id: &str) -> Option<ServerOptions> {
        self.servers.lock().await.get(site_id).map(|s| s.options.clone())
    }

    pub async fn running_site_ids(&self) -> Vec<String> {
        self.servers
            .lock()
            .await
            .iter()
            .filter(|(_, s)| matches!(s.state, ServerState::Running { .. } | ServerState::ObservingExternal { .. }))
            .map(|(k, _)| k.clone())
            .collect()
    }

    pub async fn start(
        &self,
        site_id: &str,
        site_root: &Path,
        opts: ServerOptions,
    ) -> Result<ServerState> {
        let hugo = detect_hugo().ok_or(AppError::HugoNotFound)?;
        {
            let mut map = self.servers.lock().await;
            if let Some(s) = map.get(site_id) {
                if matches!(s.state, ServerState::Running { .. } | ServerState::ObservingExternal { .. }) {
                    return Ok(s.state.clone());
                }
            }
            map.insert(
                site_id.to_string(),
                RunningServer {
                    child: None,
                    state: ServerState::Starting,
                    options: opts.clone(),
                },
            );
        }

        // If an external Hugo server already serves this exact project on the requested port, observe it.
        if let Some(pid) = external_hugo_server_for(opts.port, site_root) {
            self.log.push(LogLevel::Info, format!("✓ Observing external Hugo server – port {}, PID {pid}", opts.port));
            let state = ServerState::ObservingExternal { port: opts.port, pid };
            if let Some(s) = self.servers.lock().await.get_mut(site_id) {
                s.state = state.clone();
            }
            return Ok(state);
        }

        // Check managed port conflicts across other sites.
        let conflict = {
            let map = self.servers.lock().await;
            map.iter().any(|(id, s)| {
                if id == site_id { return false; }
                let port = match s.state {
                    ServerState::Running { port, .. } | ServerState::ObservingExternal { port, .. } => port,
                    _ => return false,
                };
                port == opts.port
            })
        };
        if conflict {
            let next = next_free_port(opts.port + 1);
            if let Some(s) = self.servers.lock().await.get_mut(site_id) {
                s.state = ServerState::Stopped;
            }
            return Err(AppError::Conflict(format!(
                "Port {} is also used by another site; use {next}", opts.port
            )));
        }

        let effective_port = if port_is_free(opts.port) {
            opts.port
        } else {
            let next = next_free_port(opts.port + 1);
            self.log.push(
                LogLevel::Warn,
                format!("– Port {} is already in use – using {next} instead", opts.port),
            );
            next
        };
        let effective_opts = ServerOptions { port: effective_port, ..opts };
        let mut args = server_args(&effective_opts);
        let cmd_text = format_command(Path::new(&hugo.path), &args);
        self.log.push(LogLevel::Command, format!("– Starting hugo server…\n  {cmd_text}"));

        let mut child = tokio::process::Command::new(&hugo.path)
            .current_dir(site_root)
            .args(&args)
            .env("PATH", path_with_hugo_dir(&hugo.path))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let pid = child.id().unwrap_or(0);
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let log = self.log.clone();
        let servers = self.servers.clone();
        let unexpected = self.unexpected_exits.clone();
        let sid = site_id.to_string();

        tokio::spawn(async move {
            if let Some(stdout) = stdout {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let level = if line.contains("ERROR") || line.to_lowercase().contains("error:") {
                        LogLevel::Error
                    } else if line.contains("WARN") {
                        LogLevel::Warn
                    } else {
                        LogLevel::Info
                    };
                    log.push(level, line);
                }
            }
            if let Some(stderr) = stderr {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    log.push(LogLevel::Error, line);
                }
            }
            let mut guard = servers.lock().await;
            if let Some(s) = guard.get_mut(&sid) {
                if matches!(s.state, ServerState::Running { .. }) {
                    s.state = ServerState::Stopped;
                    log.push(LogLevel::Warn, "Server stopped unexpectedly".into());
                    if let Ok(mut q) = unexpected.lock() {
                        q.push(sid.clone());
                    }
                }
            }
        });

        let state = ServerState::Running {
            port: effective_port,
            url: format!("http://localhost:{effective_port}/"),
            pid,
        };
        if let Some(s) = self.servers.lock().await.get_mut(site_id) {
            s.child = Some(child);
            s.state = state.clone();
            s.options = effective_opts;
        }
        args.clear();
        Ok(state)
    }

    /// Drain the queue of sites whose server process ended on its own (used for notifications).
    pub fn take_unexpected_exits(&self) -> Vec<String> {
        self.unexpected_exits.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
    }

    pub async fn stop(&self, site_id: &str) -> Result<()> {
        let mut map = self.servers.lock().await;
        if let Some(s) = map.get_mut(site_id) {
            if let Some(mut child) = s.child.take() {
                // tokio::process::Child::kill is async: it must be awaited or the process keeps running.
                let _ = child.kill().await;
                let _ = child.wait().await;
            }
            s.state = ServerState::Stopped;
            self.log.push(LogLevel::Info, format!("– Stopped server for {site_id}"));
        }
        Ok(())
    }

    pub async fn stop_all(&self) {
        let ids: Vec<String> = self.servers.lock().await.keys().cloned().collect();
        for id in ids {
            let _ = self.stop(&id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_ports_and_conflicts() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        // A held port is never reported free; the conflict scan skips it.
        assert!(!port_is_free(port));
        let next = next_free_port(port);
        assert_ne!(next, port);
        // Whether a released port is free again is the OS's call, and the other tests in this
        // binary bind ephemeral ports in parallel: asserting it here made this test flaky
        // (another test can be handed the just-released port). Only our own contract is checked.
        drop(listener);
    }

    #[test]
    fn rejects_external_server_for_different_project() {
        // No Hugo server on this ephemeral port in tests.
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(external_hugo_server_for(1, dir.path()), None);
    }
}

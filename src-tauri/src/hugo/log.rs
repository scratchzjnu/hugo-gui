use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: u64,
    pub time: DateTime<Utc>,
    pub level: LogLevel,
    pub text: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Command,
}

/// Extract `path:line:column` or `path:line` from Hugo error output.
pub fn parse_error_location(text: &str) -> Option<(String, usize, Option<usize>)> {
    let re = regex::Regex::new(r"(?m)([A-Za-z0-9_./\-]+\.(?:html|md|toml|yaml|yml|json|js|css|scss|sass|go)):(\d+)(?::(\d+))?").ok()?;
    let caps = re.captures(text)?;
    let file = caps.get(1)?.as_str().to_string();
    let line = caps.get(2)?.as_str().parse().ok()?;
    let column = caps.get(3).and_then(|m| m.as_str().parse().ok());
    Some((file, line, column))
}

#[derive(Clone)]
pub struct LogStore {
    inner: Arc<Mutex<LogState>>,
    tx: broadcast::Sender<LogEntry>,
}

struct LogState {
    next_id: u64,
    entries: Vec<LogEntry>,
    max: usize,
}

impl Default for LogStore {
    fn default() -> Self {
        let (tx, _) = broadcast::channel(512);
        Self {
            inner: Arc::new(Mutex::new(LogState { next_id: 1, entries: Vec::new(), max: 20000 })),
            tx,
        }
    }
}

impl LogStore {
    pub fn subscribe(&self) -> broadcast::Receiver<LogEntry> {
        self.tx.subscribe()
    }

    pub fn push(&self, level: LogLevel, text: String) -> LogEntry {
        let (file, line, column) = if level == LogLevel::Error {
            parse_error_location(&text)
                .map(|(f, l, c)| (Some(f), Some(l), c))
                .unwrap_or((None, None, None))
        } else {
            (None, None, None)
        };
        let entry = {
            let mut state = self.inner.lock().unwrap();
            let entry = LogEntry {
                id: state.next_id,
                time: Utc::now(),
                level,
                text,
                file,
                line,
                column,
            };
            state.next_id += 1;
            state.entries.push(entry.clone());
            if state.entries.len() > state.max {
                let excess = state.entries.len() - state.max;
                state.entries.drain(..excess);
            }
            entry
        };
        let _ = self.tx.send(entry.clone());
        entry
    }

    pub fn entries(&self, errors_only: bool) -> Vec<LogEntry> {
        let state = self.inner.lock().unwrap();
        state
            .entries
            .iter()
            .filter(|e| !errors_only || e.level == LogLevel::Error)
            .cloned()
            .collect()
    }

    pub fn error_count(&self) -> usize {
        self.inner.lock().unwrap().entries.iter().filter(|e| e.level == LogLevel::Error).count()
    }

    pub fn clear(&self) {
        self.inner.lock().unwrap().entries.clear();
    }

    pub fn export_text(&self, errors_only: bool) -> String {
        self.entries(errors_only)
            .iter()
            .map(|e| format!("{} [{:?}] {}", e.time.to_rfc3339(), e.level, e.text))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hugo_error_lines() {
        let (f, l, c) = parse_error_location("ERROR layouts/index.html:14:3: unexpected EOF").unwrap();
        assert_eq!(f, "layouts/index.html");
        assert_eq!(l, 14);
        assert_eq!(c, Some(3));
        let (f2, l2, c2) = parse_error_location("content/posts/a.md:7: something").unwrap();
        assert_eq!(f2, "content/posts/a.md");
        assert_eq!(l2, 7);
        assert_eq!(c2, None);
    }

    #[test]
    fn store_filters_and_clears() {
        let s = LogStore::default();
        s.push(LogLevel::Info, "started".into());
        s.push(LogLevel::Error, "ERROR layouts/index.html:1:1: bad".into());
        assert_eq!(s.entries(false).len(), 2);
        assert_eq!(s.entries(true).len(), 1);
        assert_eq!(s.error_count(), 1);
        assert!(s.export_text(true).contains("bad"));
        s.clear();
        assert_eq!(s.error_count(), 0);
    }
}

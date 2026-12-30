use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::domain::{AppError, Result};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum FmFormat {
    Toml,
    Yaml,
    Json,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum FmValue {
    String(String),
    Bool(bool),
    Number(f64),
    List(Vec<String>),
    Date(String),
}

impl FmValue {
    pub fn as_toml(&self) -> String {
        match self {
            FmValue::String(s) => toml_quote(s),
            FmValue::Bool(b) => b.to_string(),
            FmValue::Number(n) => n.to_string(),
            FmValue::List(items) => {
                let inner: Vec<String> = items.iter().map(|s| toml_quote(s)).collect();
                format!("[{}]", inner.join(", "))
            }
            FmValue::Date(d) => toml_quote(d),
        }
    }

    pub fn as_yaml(&self) -> String {
        match self {
            FmValue::String(s) => yaml_quote_if_needed(s),
            FmValue::Bool(b) => b.to_string(),
            FmValue::Number(n) => n.to_string(),
            FmValue::List(items) => {
                if items.is_empty() {
                    "[]".to_string()
                } else {
                    items.iter().map(|s| yaml_quote_if_needed(s)).collect::<Vec<_>>().join(", ")
                }
            }
            FmValue::Date(d) => yaml_quote_if_needed(d),
        }
    }

    pub fn as_json(&self) -> serde_json::Value {
        match self {
            FmValue::String(s) | FmValue::Date(s) => serde_json::Value::String(s.clone()),
            FmValue::Bool(b) => serde_json::Value::Bool(*b),
            FmValue::Number(n) => serde_json::json!(n),
            FmValue::List(items) => serde_json::Value::Array(
                items.iter().map(|s| serde_json::Value::String(s.clone())).collect(),
            ),
        }
    }
}

pub fn toml_quote(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    format!("\"{escaped}\"")
}

/// Quote YAML scalars that could be parsed as bool, number, date, null, comment or contain `: `.
pub fn yaml_quote_if_needed(s: &str) -> String {
    let lower = s.to_lowercase();
    let needs_quote = s.is_empty()
        || matches!(lower.as_str(), "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~")
        || s.parse::<f64>().is_ok()
        || regex::Regex::new(r"^\d{4}-\d{2}-\d{2}").map(|r| r.is_match(s)).unwrap_or(false)
        || s.contains(": ")
        || s.contains('#')
        || s.starts_with('[')
        || s.starts_with('{')
        || s.starts_with('*')
        || s.starts_with('&')
        || s.starts_with('!')
        || s.trim() != s;
    if needs_quote {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
    } else {
        s.to_string()
    }
}

#[derive(Debug, Clone)]
pub struct FrontMatter {
    pub format: FmFormat,
    /// Byte offsets into the document for the complete delimiter-wrapped block.
    pub start: usize,
    pub end: usize,
    pub inner: String,
}

pub fn split_front_matter(doc: &str) -> Option<FrontMatter> {
    let mut lines = doc.split_inclusive('\n');
    let first = lines.next()?;
    let (delim, format) = match first.trim_end_matches(['\r', '\n']) {
        "+++" => ("+++", FmFormat::Toml),
        "---" => ("---", FmFormat::Yaml),
        _ => {
            // Hugo accepts JSON front matter as an object on one or more lines.
            if !first.trim_start().starts_with('{') {
                return None;
            }
            let mut json_text = first.to_string();
            let mut offset = first.len();
            let mut depth = json_text.chars().filter(|c| *c == '{').count() as i32
                - json_text.chars().filter(|c| *c == '}').count() as i32;
            while depth > 0 {
                let line = lines.next()?;
                json_text.push_str(line);
                offset += line.len();
                depth += line.chars().filter(|c| *c == '{').count() as i32
                    - line.chars().filter(|c| *c == '}').count() as i32;
            }
            return Some(FrontMatter { format: FmFormat::Json, start: 0, end: offset, inner: json_text.trim().to_string() });
        }
    };
    let mut offset = first.len();
    let mut inner = String::new();
    for line in lines {
        if line.trim_end_matches(['\r', '\n']) == delim {
            return Some(FrontMatter { format, start: 0, end: offset + line.len(), inner });
        }
        inner.push_str(line);
        offset += line.len();
    }
    None
}

pub fn front_matter_keys(doc: &str) -> Vec<String> {
    let Some(fm) = split_front_matter(doc) else { return Vec::new() };
    match fm.format {
        FmFormat::Toml => fm
            .inner
            .lines()
            .take_while(|l| !l.trim_start().starts_with('['))
            .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim().to_string()))
            .collect(),
        FmFormat::Yaml => fm
            .inner
            .lines()
            .filter_map(|l| {
                let t = l.trim_start();
                if t.starts_with('-') || t.is_empty() { return None; }
                let indent = l.len() - l.trim_start_matches(' ').len();
                if indent > 0 { return None; }
                t.split_once(':').map(|(k, _)| k.trim().to_string())
            })
            .collect(),
        FmFormat::Json => serde_json::from_str::<serde_json::Value>(fm.inner.trim())
            .ok()
            .and_then(|v| v.as_object().map(|o| o.keys().cloned().collect()))
            .unwrap_or_default(),
    }
}

pub fn get_field(doc: &str, key: &str) -> Option<String> {
    let fm = split_front_matter(doc)?;
    match fm.format {
        FmFormat::Toml => fm.inner.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            if k.trim() == key {
                let value = v.split('#').next()?.trim();
                Some(value.trim_matches('"').to_string())
            } else { None }
        }),
        FmFormat::Yaml => fm.inner.lines().find_map(|l| {
            if l.starts_with(' ') { return None; }
            let (k, v) = l.split_once(':')?;
            if k.trim() == key { Some(v.trim().trim_matches('"').to_string()) } else { None }
        }),
        FmFormat::Json => serde_json::from_str::<serde_json::Value>(fm.inner.trim())
            .ok()?
            .get(key)
            .map(|v| match v {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            }),
    }
}

/// Update only the specified front matter fields, preserving all other bytes
/// (body, comments, quote style on untouched fields, line endings) (ADR-0003).
pub fn set_fields(doc: &str, updates: &BTreeMap<String, FmValue>) -> Result<String> {
    if updates.is_empty() {
        return Ok(doc.to_string());
    }
    let Some(fm) = split_front_matter(doc) else {
        return Err(AppError::Invalid("document has no front matter".into()));
    };
    let delim = match fm.format {
        FmFormat::Toml => "+++",
        FmFormat::Yaml => "---",
        FmFormat::Json => {
            let mut obj: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(fm.inner.trim()).map_err(|e| AppError::Invalid(format!("bad JSON front matter: {e}")))?;
            for (k, v) in updates {
                obj.insert(k.clone(), v.as_json());
            }
            let block = serde_json::to_string_pretty(&serde_json::Value::Object(obj))?;
            return Ok(format!("{{{block}}}\n{}", &doc[fm.end..]));
        }
    };

    let mut lines: Vec<String> = fm.inner.split_inclusive('\n').map(|s| s.to_string()).collect();
    let mut remaining = updates.clone();

    match fm.format {
        FmFormat::Toml => {
            let mut table_start = lines.len();
            let mut i = 0;
            while i < lines.len() {
                let line = lines[i].clone();
                if line.trim_start().starts_with('[') {
                    table_start = i;
                    break;
                }
                if let Some((k, rhs)) = line.split_once('=') {
                    let key = k.trim();
                    if let Some(val) = remaining.remove(key) {
                        let comment = rhs.find('#').map(|p| {
                            let before = &rhs[..p];
                            let spaces = before.len() - before.trim_end().len();
                            format!("{}{}", " ".repeat(spaces.max(1)), &rhs[p..])
                        }).unwrap_or_default();
                        // Preserve spacing around `=`.
                        let pad = k.len() - k.trim_end().len();
                        lines[i] = format!("{}{}= {}{}", k.trim(), " ".repeat(pad), val.as_toml(), comment);
                        if !lines[i].ends_with('\n') { lines[i].push('\n'); }
                    }
                }
                i += 1;
            }
            for (offset, (key, val)) in remaining.into_iter().enumerate() {
                lines.insert(table_start + offset, format!("{key} = {}\n", val.as_toml()));
            }
        }
        FmFormat::Yaml => {
            let mut i = 0;
            while i < lines.len() {
                let line = lines[i].clone();
                if !line.starts_with(' ') && !line.trim_start().starts_with('-') {
                    if let Some((k, rhs)) = line.split_once(':') {
                        let key = k.trim();
                        if let Some(val) = remaining.remove(key) {
                            let comment = rhs.find('#').map(|p| format!(" {}", &rhs[p..])).unwrap_or_default();
                            lines[i] = format!("{key}: {}{comment}\n", val.as_yaml());
                        }
                    }
                }
                i += 1;
            }
            for (key, val) in remaining {
                // Insert before nested tables/arrays.
                let pos = lines.iter().position(|l| !l.trim().is_empty() && l.starts_with(' ')).unwrap_or(lines.len());
                lines.insert(pos, format!("{key}: {}\n", val.as_yaml()));
            }
        }
        FmFormat::Json => unreachable!(),
    }

    let block = format!("{delim}\n{}{delim}\n", lines.concat().trim_end_matches('\n'));
    // Preserve whatever newline follows the closing delimiter in the original doc.
    let tail = &doc[fm.end..];
    let separator = if tail.starts_with("\r\n") { "\r\n" } else if tail.starts_with('\n') { "\n" } else { "" };
    let rest = &tail[separator.len()..];
    Ok(format!("{block}{separator}{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_single_line_change_preserves_comments_and_body() {
        let doc = "+++\ntitle = \"Old\" # keep me\ndraft = false\nunknown = 42\n[params]\ncolor = \"blue\"\n+++\n\nBody text\n";
        let mut u = BTreeMap::new();
        u.insert("title".into(), FmValue::String("New".into()));
        let out = set_fields(doc, &u).unwrap();
        assert!(out.contains("title = \"New\" # keep me"));
        assert!(out.contains("unknown = 42"));
        assert!(out.contains("[params]\ncolor = \"blue\""));
        assert!(out.ends_with("Body text\n"));
    }

    #[test]
    fn yaml_quotes_ambiguous_strings() {
        let doc = "---\ntitle: Notes\ntags: [a, b]\n---\nBody\n";
        let mut u = BTreeMap::new();
        u.insert("title".into(), FmValue::String("Notes: part one".into()));
        u.insert("draft".into(), FmValue::Bool(false));
        let out = set_fields(doc, &u).unwrap();
        assert!(out.contains("title: \"Notes: part one\""));
        assert!(out.contains("draft: false"));
        assert!(out.contains("tags: [a, b]"));
    }

    #[test]
    fn no_changes_returns_identical_bytes() {
        let doc = "+++\ntitle = \"A\"\n+++\nbody\r\n";
        assert_eq!(set_fields(doc, &BTreeMap::new()).unwrap(), doc);
    }

    #[test]
    fn json_front_matter_updates() {
        let doc = "{\"title\": \"A\", \"draft\": false}\nBody\n";
        let mut u = BTreeMap::new();
        u.insert("title".into(), FmValue::String("B".into()));
        let out = set_fields(doc, &u).unwrap();
        assert!(out.contains("\"title\": \"B\""));
        assert!(out.ends_with("Body\n"));
    }
}

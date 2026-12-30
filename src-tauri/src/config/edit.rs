use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use similar::{ChangeTag, TextDiff};

use crate::content::frontmatter::toml_quote;
use crate::domain::paths::safe_join;
use crate::domain::snapshot::SnapshotStore;
use crate::domain::{AppError, Result};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConfigFormat {
    Toml,
    Yaml,
    Json,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigDoc {
    pub relative_path: String,
    pub format: ConfigFormat,
    pub raw: String,
    /// The config parsed into a JSON value for the structured form.
    pub parsed: Value,
    pub is_config_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigSection {
    pub name: String,
    pub fields: Vec<ConfigField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigField {
    pub key: String,
    pub value: String,
    pub kind: String,
    pub known: bool,
}

pub fn format_from_path(path: &Path) -> Option<ConfigFormat> {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "toml" => Some(ConfigFormat::Toml),
        "yaml" | "yml" => Some(ConfigFormat::Yaml),
        "json" => Some(ConfigFormat::Json),
        _ => None,
    }
}

fn parse_to_json(format: ConfigFormat, raw: &str) -> Result<Value> {
    match format {
        ConfigFormat::Toml => {
            let table: toml_edit::Table = raw.parse::<toml_edit::DocumentMut>()?.as_table().clone();
            let item = toml_edit::Item::Table(table);
            let s = serde_json::to_string(&toml_to_json(&item)).unwrap_or_else(|_| "{}".into());
            serde_json::from_str(&s).map_err(|e| AppError::Invalid(format!("toml→json: {e}")))
        }
        ConfigFormat::Yaml => {
            let v: serde_json::Value = serde_yaml::from_str(raw)?;
            Ok(v)
        }
        ConfigFormat::Json => Ok(serde_json::from_str(raw).unwrap_or(Value::Null)),
    }
}

fn toml_to_json(item: &toml_edit::Item) -> Value {
    match item {
        toml_edit::Item::Value(v) => toml_value_to_json(v),
        toml_edit::Item::Table(t) => {
            let mut map = serde_json::Map::new();
            for (k, v) in t.iter() {
                map.insert(k.to_string(), toml_to_json(v));
            }
            Value::Object(map)
        }
        toml_edit::Item::ArrayOfTables(arr) => Value::Array(arr.iter().map(|t| toml_to_json(&toml_edit::Item::Table(t.clone()))).collect()),
        toml_edit::Item::None => Value::Null,
    }
}

fn toml_value_to_json(v: &toml_edit::Value) -> Value {
    match v {
        toml_edit::Value::String(s) => Value::String(s.value().clone()),
        toml_edit::Value::Integer(i) => Value::from(*i.value()),
        toml_edit::Value::Float(f) => Value::from(*f.value()),
        toml_edit::Value::Boolean(b) => Value::from(*b.value()),
        toml_edit::Value::Datetime(d) => Value::String(d.value().to_string()),
        toml_edit::Value::Array(arr) => Value::Array(arr.iter().map(toml_value_to_json).collect()),
        toml_edit::Value::InlineTable(t) => {
            let mut map = serde_json::Map::new();
            for (k, v) in t.iter() {
                map.insert(k.to_string(), toml_value_to_json(v));
            }
            Value::Object(map)
        }
    }
}

pub fn load_config(site_root: &Path) -> Result<ConfigDoc> {
    let validation = crate::domain::site::validate_site(site_root);
    let config = validation
        .config
        .ok_or_else(|| AppError::NotAHugoSite(site_root.display().to_string()))?;
    if config.is_directory {
        return Ok(ConfigDoc {
            relative_path: "config".into(),
            format: ConfigFormat::Toml,
            raw: String::new(),
            parsed: Value::Object(serde_json::Map::new()),
            is_config_dir: true,
        });
    }
    let rel = config.relative;
    let full = safe_join(site_root, Path::new(&rel))?;
    let raw = fs::read_to_string(&full)?;
    let format = format_from_path(Path::new(&rel)).unwrap_or(ConfigFormat::Toml);
    let parsed = parse_to_json(format, &raw).unwrap_or(Value::Object(serde_json::Map::new()));
    Ok(ConfigDoc { relative_path: rel, format, raw, parsed, is_config_dir: false })
}

const KNOWN_TOP: &[(&str, &str)] = &[
    ("title", "Basics"), ("baseURL", "Basics"), ("theme", "Basics"), ("languageCode", "Basics"), ("locale", "Basics"), ("defaultContentLanguage", "Basics"),
    ("buildDrafts", "Build"), ("buildFuture", "Build"), ("buildExpired", "Build"), ("enableGitInfo", "Build"), ("timeZone", "Build"),
    ("author", "Author"), ("params", "Params"), ("markup", "Markup"), ("taxonomies", "Taxonomies"), ("menus", "Main Menu"),
];

pub fn sections(doc: &ConfigDoc) -> Vec<ConfigSection> {
    let obj = doc.parsed.as_object().cloned().unwrap_or_default();
    let mut grouped: BTreeMap<String, Vec<ConfigField>> = BTreeMap::new();
    let order = ["Basics", "Build", "Author", "Params", "Markup", "Taxonomies", "Main Menu", "Additional Fields"];
    for name in order { grouped.insert(name.to_string(), Vec::new()); }
    for (key, value) in &obj {
        let section = KNOWN_TOP.iter().find(|(k, _)| k == key).map(|(_, s)| *s).unwrap_or("Additional Fields");
        let (val, kind) = match value {
            Value::String(s) => (s.clone(), "string"),
            Value::Bool(b) => (b.to_string(), "bool"),
            Value::Number(n) => (n.to_string(), "number"),
            Value::Array(a) => (serde_json::to_string(a).unwrap_or_default(), "array"),
            Value::Object(_) => ("{…}".to_string(), "table"),
            Value::Null => (String::new(), "string"),
        };
        grouped.entry(section.to_string()).or_default().push(ConfigField {
            key: key.clone(),
            value: val,
            kind: kind.to_string(),
            known: section != "Additional Fields",
        });
    }
    grouped
        .into_iter()
        .filter(|(_, fields)| !fields.is_empty())
        .map(|(name, fields)| ConfigSection { name, fields })
        .collect()
}

fn set_nested_json(root: &mut Value, dotted: &str, value: Value) {
    let mut parts = dotted.split('.');
    let first = parts.next().unwrap_or("");
    if !root.is_object() { *root = Value::Object(serde_json::Map::new()); }
    let mut current = root;
    let parts: Vec<&str> = std::iter::once(first).chain(parts).collect();
    for (i, part) in parts.iter().enumerate() {
        let map = current.as_object_mut().unwrap();
        if i == parts.len() - 1 {
            map.insert((*part).to_string(), value);
            return;
        }
        current = map.entry((*part).to_string()).or_insert(Value::Object(serde_json::Map::new()));
        if !current.is_object() { *current = Value::Object(serde_json::Map::new()); }
    }
}

fn top_level_scalar_line_replace(raw: &str, key: &str, value_literal: &str) -> Option<String> {
    // Only rewrites a top-level `key = ...` / `key: ...` line, keeping comments and other lines.
    let mut lines: Vec<String> = raw.split_inclusive('\n').map(|s| s.to_string()).collect();
    let mut found = None;
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') { break; }
        let sep = if let Some(p) = line.find('=') { Some((p, '=')) } else { line.find(':').map(|p| (p, ':')) };
        if let Some((pos, kind)) = sep {
            let k = line[..pos].trim();
            if k == key && !line[..pos].contains('.') {
                let rhs = &line[pos + 1..];
                let comment = rhs.find('#').map(|p| {
                    let before = &rhs[..p];
                    let spaces = before.len() - before.trim_end().len();
                    format!("{}{}", " ".repeat(spaces.max(1)), &rhs[p..])
                }).unwrap_or_default();
                let nl = if line.ends_with('\n') { "\n" } else { "" };
                let newline = if kind == '=' { format!("{key} = {value_literal}{comment}{nl}") } else { format!("{key}: {value_literal}{comment}{nl}") };
                lines[i] = newline;
                found = Some(());
                break;
            }
        }
    }
    let _ = found;
    if found.is_some() { Some(lines.concat()) } else { None }
}

/// Apply structured edits. Values are strings; booleans/numbers are inferred for known keys.
pub fn apply_fields(doc: &ConfigDoc, updates: &BTreeMap<String, String>) -> Result<String> {
    if updates.is_empty() { return Ok(doc.raw.clone()); }
    let mut new_value = doc.parsed.clone();
    if !new_value.is_object() { new_value = Value::Object(serde_json::Map::new()); }

    // Fast path: TOML/YAML top-level scalar with existing line → byte-faithful single line rewrite.
    let mut remaining = updates.clone();
    let mut raw_out = doc.raw.clone();
    if doc.format != ConfigFormat::Json {
        let mut all_top_scalars = true;
        for (k, v) in updates {
            if k.contains('.') || !KNOWN_TOP.iter().any(|(kk, _)| kk == k) { all_top_scalars = false; break; }
            let literal = match doc.format {
                ConfigFormat::Toml => toml_quote(v),
                ConfigFormat::Yaml => crate::content::frontmatter::yaml_quote_if_needed(v),
                _ => String::new(),
            };
            // Keep booleans bare for YAML/TOML.
            let literal = if v == "true" || v == "false" { v.clone() } else { literal };
            if let Some(updated) = top_level_scalar_line_replace(&raw_out, k, &literal) {
                raw_out = updated;
                remaining.remove(k);
            } else {
                all_top_scalars = false;
            }
        }
        let _ = all_top_scalars;
        if remaining.is_empty() {
            let parsed = parse_to_json(doc.format, &raw_out).unwrap_or(new_value);
            return Ok(validate_consistency(raw_out, parsed, doc.format));
        }
    }

    for (k, v) in &remaining {
        let old = lookup_path(&new_value, k);
        let json_val = match old {
            Some(Value::Bool(_)) => Value::Bool(v == "true" || v == "1"),
            Some(Value::Number(_)) => v.parse::<f64>().map(|n| serde_json::json!(n)).unwrap_or(Value::String(v.clone())),
            Some(Value::Array(_)) => serde_json::from_str(v).unwrap_or_else(|_| Value::String(v.clone())),
            Some(Value::Object(_)) => serde_json::from_str(v).unwrap_or_else(|_| Value::String(v.clone())),
            Some(Value::String(_)) => Value::String(v.clone()),
            Some(Value::Null) | None => infer_value(k, v),
        };
        set_nested_json(&mut new_value, k, json_val);
    }

    let out = match doc.format {
        ConfigFormat::Toml => toml_edit_from_json(&new_value).to_string(),
        ConfigFormat::Yaml => serde_yaml::to_string(&new_value)?,
        ConfigFormat::Json => serde_json::to_string_pretty(&new_value)?,
    };
    Ok(out)
}

fn validate_consistency(raw: String, _parsed: Value, _format: ConfigFormat) -> String { raw }

fn infer_value(key: &str, v: &str) -> Value {
    match key {
        "buildDrafts" | "buildFuture" | "buildExpired" | "enableGitInfo" => Value::Bool(v == "true"),
        _ => Value::String(v.to_string()),
    }
}

fn lookup_path(root: &Value, dotted: &str) -> Option<Value> {
    let mut current = root;
    for part in dotted.split('.') {
        current = current.get(part)?;
    }
    Some(current.clone())
}

fn toml_edit_from_json(v: &Value) -> toml_edit::DocumentMut {
    let mut doc = toml_edit::DocumentMut::new();
    if let Value::Object(map) = v {
        for (k, val) in map {
            match val {
                Value::Object(sub) => {
                    let mut t = toml_edit::Table::new();
                    for (sk, sv) in sub { set_toml_item(&mut t, sk, sv); }
                    doc.insert(k, toml_edit::Item::Table(t));
                }
                _ => set_toml_item(doc.as_table_mut(), k, val),
            }
        }
    }
    doc
}

fn set_toml_item(table: &mut toml_edit::Table, key: &str, val: &Value) {
    match val {
        Value::String(s) => { table[key] = toml_edit::value(s.clone()); }
        Value::Bool(b) => { table[key] = toml_edit::value(*b); }
        Value::Number(n) => { table[key] = toml_edit::value(n.as_f64().unwrap_or(0.0)); }
        Value::Array(items) => {
            let mut arr = toml_edit::Array::new();
            for it in items {
                match it {
                    Value::String(s) => arr.push(s.clone()),
                    Value::Bool(b) => arr.push(*b),
                    Value::Number(n) => arr.push(n.as_f64().unwrap_or(0.0)),
                    _ => arr.push(it.to_string()),
                }
            }
            table[key] = toml_edit::value(arr);
        }
        Value::Object(sub) => {
            let mut t = toml_edit::Table::new();
            for (sk, sv) in sub { set_toml_item(&mut t, sk, sv); }
            table[key] = toml_edit::Item::Table(t);
        }
        Value::Null => { table[key] = toml_edit::value(""); }
    }
}

pub fn diff_lines(before: &str, after: &str) -> String {
    let diff = TextDiff::from_lines(before, after);
    let mut out = String::new();
    for change in diff.iter_all_changes() {
        let sign = match change.tag() { ChangeTag::Delete => '-', ChangeTag::Insert => '+', ChangeTag::Equal => ' ' };
        out.push(sign);
        out.push_str(change.value());
    }
    out
}

/// Save the config with a pre-write snapshot, refusing to overwrite external changes.
pub fn save_config(site_root: &Path, expected_raw: &str, new_raw: &str) -> Result<()> {
    let doc = load_config(site_root)?;
    if doc.is_config_dir { return Err(AppError::Invalid("config/ directory is edited file by file".into())); }
    if doc.raw != expected_raw {
        return Err(AppError::Conflict("configuration was changed by another app".into()));
    }
    let store = SnapshotStore::default();
    store.write_file(site_root, Path::new(&doc.relative_path), new_raw.as_bytes(), "Save config")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_top_level_edit_preserves_comments() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("hugo.toml"), "# top\ntitle = \"Old\" # keep\nbaseURL = \"https://a/\"\n[params]\nx = 1\n").unwrap();
        let doc = load_config(dir.path()).unwrap();
        let mut u = BTreeMap::new();
        u.insert("title".into(), "New".into());
        let out = apply_fields(&doc, &u).unwrap();
        assert!(out.contains("title = \"New\" # keep"));
        assert!(out.contains("# top"));
        assert!(out.contains("[params]\nx = 1"));
    }

    #[test]
    fn yaml_and_json_configs_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("hugo.yaml"), "title: Old\nbaseURL: https://a/\n").unwrap();
        let doc = load_config(dir.path()).unwrap();
        let mut u = BTreeMap::new();
        u.insert("title".into(), "New".into());
        let out = apply_fields(&doc, &u).unwrap();
        assert!(out.contains("title: New"));

        let dir2 = tempfile::tempdir().unwrap();
        fs::write(dir2.path().join("hugo.json"), r#"{"title":"Old","baseURL":"https://a/"}"#).unwrap();
        let doc2 = load_config(dir2.path()).unwrap();
        let mut u2 = BTreeMap::new();
        u2.insert("title".into(), "New".into());
        let out2 = apply_fields(&doc2, &u2).unwrap();
        assert!(out2.contains("\"title\": \"New\""));
    }

    #[test]
    fn save_config_detects_external_change() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("hugo.toml"), "title = \"A\"\n").unwrap();
        let res = save_config(dir.path(), "title = \"stale\"\n", "title = \"B\"\n");
        assert!(matches!(res, Err(AppError::Conflict(_))));
        assert_eq!(fs::read_to_string(dir.path().join("hugo.toml")).unwrap(), "title = \"A\"\n");
    }
}

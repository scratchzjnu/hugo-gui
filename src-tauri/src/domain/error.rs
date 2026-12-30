use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("TOML error: {0}")]
    Toml(#[from] toml_edit::TomlError),
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("command failed: {cmd}: {message}")]
    Command { cmd: String, message: String },
    #[error("path escapes site root: {0}")]
    PathEscape(String),
    #[error("snapshot failed: {0}")]
    Snapshot(String),
    #[error("Hugo not found")]
    HugoNotFound,
    #[error("not a Hugo site: {0}")]
    NotAHugoSite(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("network error: {0}")]
    Network(String),
}

pub type Result<T> = std::result::Result<T, AppError>;

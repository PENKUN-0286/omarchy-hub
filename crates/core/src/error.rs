use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid JSON in {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("refusing to write outside the allowed user directories: {0}")]
    WritePathDenied(PathBuf),
    #[error("writes are disabled: {0}")]
    WritesDisabled(String),
    #[error("{path} was modified outside omarchy-hub since the last write")]
    Drift { path: PathBuf },
    #[error("{path} changed after the plan was made; re-plan before applying")]
    Stale { path: PathBuf },
    #[error("history entry not found: {0}")]
    HistoryNotFound(String),
    #[error("history entry is corrupt: {0}")]
    HistoryCorrupt(String),
    #[error("path does not exist in document: {0}")]
    BadPath(String),
    #[error("invalid value: {0}")]
    Invalid(String),
    #[error("invalid TOML in {path}: {message}")]
    Toml { path: PathBuf, message: String },
}

impl Error {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io { path: path.into(), source }
    }
}

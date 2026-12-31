use std::io;

use thiserror::Error;

use crate::browser::BrowserError;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Invalid snapshot {}: {source}", path.display())]
    InvalidSnapshot {
        path: std::path::PathBuf,
        source: io::Error,
    },
    #[error("Invalid manual events file {}: {source}", path.display())]
    Manual {
        path: std::path::PathBuf,
        source: io::Error,
    },
    #[error("Failed to export {}: {source}", path.display())]
    Export {
        path: std::path::PathBuf,
        source: io::Error,
    },
    #[error("Failed to read configuration, {0}")]
    ReadConfig(io::Error),
    #[error("Failed to parse configuration, {0}")]
    InvalidConfig(toml::de::Error),
    #[error("Failed to initialize HTTP client")]
    Client(#[from] reqwest::Error),
    #[error(transparent)]
    Browser(#[from] BrowserError),
}

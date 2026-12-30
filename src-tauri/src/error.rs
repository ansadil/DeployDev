//! Error types shared across the DeployDev backend.
//!
//! Wraps database, filesystem, serialization and command failures in one
//! serializable error so Tauri commands can return readable messages to the UI.
//!
//! @module error
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2026-12-31T02:00:47Z
//!
//! @changelog
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added unified serializable backend error type

use serde::{Serialize, Serializer};

/// Unified backend error returned by every Tauri command.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// A human readable validation or transport failure.
    #[error("{0}")]
    Message(String),
    /// SQLite operation failure.
    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),
    /// Local filesystem failure.
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),
    /// JSON serialization failure.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// Compose YAML parsing failure.
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml_ng::Error),
    /// Secret storage failure.
    #[error("Secret storage error: {0}")]
    Secret(String),
}

impl Serialize for AppError {
    /// Serializes the error as its display text for the frontend.
    ///
    /// @param {Serializer} serializer - Serde serializer supplied by Tauri.
    /// @returns {Result<void, S::Error>} Serialization result.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

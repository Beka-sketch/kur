//! # kur-core
//!
//! The runtime behind Kur. An app is one TOML manifest (`app.toml`):
//! entities, pages (UI composed from building blocks), actions and hooks.
//! This crate validates manifests and page markup, merges patches,
//! migrates SQLite safely (additive only, snapshot before every change),
//! stores and queries records, and runs sandboxed Rhai logic.

pub mod diff;
pub mod manifest;
pub mod patch;
pub mod query;
pub mod records;
pub mod script;
pub mod store;
pub mod ui;
pub mod upgrade;
pub mod validate;

pub use manifest::Manifest;
pub use store::Store;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("database: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("manifest parse error: {0}")]
    Parse(String),
    #[error("manifest is invalid:\n{}", .0.iter().map(|i| format!("  - {i}")).collect::<Vec<_>>().join("\n"))]
    Invalid(Vec<validate::Issue>),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Record(String),
    #[error("script: {0}")]
    Script(String),
    #[error("{0}")]
    Permission(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

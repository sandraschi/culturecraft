//! Error types for CultureCraft L1 core.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CultureError {
    #[error("Record not found: {0}")]
    NotFound(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("SQLite storage error: {0}")]
    Storage(String),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("LLM backend offline: {0}")]
    Offline(String),

    #[error("LLM model error: {0}")]
    Model(String),

    #[error("LLM protocol error: {0}")]
    Protocol(String),
}

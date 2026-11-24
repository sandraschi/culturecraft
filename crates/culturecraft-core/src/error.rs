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
}

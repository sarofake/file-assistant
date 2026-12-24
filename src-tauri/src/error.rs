//! Structured application errors for File Assistant.
//!
//! Commands return `Result<T, String>` to the frontend (Tauri serialises the
//! error as a plain string), so every variant carries a clear, user-facing
//! message through its `Display` implementation.

use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("File or folder error: {0}")]
    Io(#[from] io::Error),

    #[error("Could not read JSON data: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Could not read PNG metadata: {0}")]
    Png(String),

    #[error("{0}")]
    InvalidInput(String),

    #[error("{0}")]
    NotFound(String),
}

impl AppError {
    pub fn invalid(message: impl Into<String>) -> Self {
        AppError::InvalidInput(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        AppError::NotFound(message.into())
    }
}

/// Convenience conversion used by the Tauri command layer.
impl From<AppError> for String {
    fn from(error: AppError) -> Self {
        error.to_string()
    }
}

pub type AppResult<T> = Result<T, AppError>;

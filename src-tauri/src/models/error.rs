use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error, Serialize)]
pub enum GpMedicError {
    #[error("GlobalProtect is not installed on this system")]
    GpNotInstalled,

    #[error("Insufficient permissions: {0}")]
    InsufficientPermissions(String),

    #[error("GP log directory not found: {0}")]
    LogDirectoryNotFound(String),

    #[error("Database error: {0}")]
    DatabaseError(String),

    #[error("Diagnostic failed: {0}")]
    DiagnosticError(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

// Note: Tauri's InvokeError has a blanket impl<T: Serialize> From<T>,
// so GpMedicError can be used directly as the Err type in tauri::command
// return types: Result<T, GpMedicError>

impl From<anyhow::Error> for GpMedicError {
    fn from(err: anyhow::Error) -> Self {
        GpMedicError::DatabaseError(err.to_string())
    }
}

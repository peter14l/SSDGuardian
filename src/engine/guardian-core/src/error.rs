use thiserror::Error;

/// Explicit error categories for SSD Guardian engine operations.
#[derive(Debug, Error)]
pub enum GuardianError {
    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Unsupported hardware or bridge: {0}")]
    UnsupportedHardware(String),

    #[error("Storage drive not found: {0}")]
    DriveNotFound(String),

    #[error("Invalid telemetry data: {0}")]
    InvalidTelemetry(String),

    #[error("Database error: {0}")]
    Database(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Monitoring unavailable: {0}")]
    MonitoringUnavailable(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Optimization failed: {0}")]
    OptimizationFailed(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, GuardianError>;

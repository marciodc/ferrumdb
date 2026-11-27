use thiserror::Error;

/// Standard error type for all database and driver operations.
#[derive(Debug, Error)]
pub enum DbError {
    #[error("connection failed: {0}")]
    ConnectionFailed(String),

    #[error("authentication failed: {0}")]
    AuthenticationFailed(String),

    #[error("query execution error: {0}")]
    QueryError(String),

    #[error("metadata introspection error: {0}")]
    MetadataError(String),

    #[error("unsupported driver or feature: {0}")]
    Unsupported(String),

    #[error("invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("session is closed")]
    SessionClosed,

    #[error("operation cancelled")]
    Cancelled,

    #[error("internal error: {0}")]
    Internal(String),
}

pub type DbResult<T> = Result<T, DbError>;

//! Built-in database driver implementations for FerrumDB.

pub mod mongodb;
pub mod mysql;
pub mod oracle;
pub mod postgres;
pub mod redis;
pub mod registry;
pub mod sqlite;

pub use registry::register_builtin_drivers;

use std::future::Future;
use std::time::Duration;
use ferrumdb_core::{DbError, DbResult};

/// Default timeout applied when establishing a network database connection.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Wraps a connection attempt with [`DEFAULT_CONNECT_TIMEOUT`], returning
/// `DbError::ConnectionFailed` instead of hanging indefinitely.
pub async fn with_connect_timeout<T, F>(fut: F) -> DbResult<T>
where
    F: Future<Output = DbResult<T>>,
{
    with_connect_timeout_duration(DEFAULT_CONNECT_TIMEOUT, fut).await
}

async fn with_connect_timeout_duration<T, F>(timeout: Duration, fut: F) -> DbResult<T>
where
    F: Future<Output = DbResult<T>>,
{
    tokio::time::timeout(timeout, fut).await.map_err(|_| {
        DbError::ConnectionFailed(format!(
            "Connection timed out after {}s",
            timeout.as_secs()
        ))
    })?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn connect_timeout_returns_error_for_stalled_future() {
        let err = with_connect_timeout_duration(Duration::from_millis(20), async {
            tokio::time::sleep(Duration::from_secs(5)).await;
            Ok::<_, DbError>(())
        })
        .await
        .unwrap_err();
        assert!(matches!(err, DbError::ConnectionFailed(_)));
    }
}

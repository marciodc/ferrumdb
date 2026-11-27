//! Built-in database driver implementations for FerrumDB.

pub mod sqlite;

use ferrumdb_core::DriverRegistry;
use std::sync::Arc;

/// Registers all built-in drivers into the provided `DriverRegistry`.
pub fn register_builtin_drivers(registry: &mut DriverRegistry) {
    registry.register(Arc::new(sqlite::SqliteDriverFactory));
}

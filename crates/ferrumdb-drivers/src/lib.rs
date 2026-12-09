//! Built-in database driver implementations for FerrumDB.

pub mod mysql;
pub mod oracle;
pub mod postgres;
pub mod redis;
pub mod registry;
pub mod sqlite;

pub use registry::register_builtin_drivers;

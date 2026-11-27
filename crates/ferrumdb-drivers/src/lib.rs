//! Built-in database driver implementations for FerrumDB.

pub mod registry;
pub mod sqlite;

pub use registry::register_builtin_drivers;

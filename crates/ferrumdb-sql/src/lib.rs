//! SQL parsing, dialect mapping, and statement classification for FerrumDB.

pub mod dialect;
pub mod error;
pub mod parser;

pub use dialect::dialect_for_driver;
pub use error::SqlParseError;
pub use parser::{ParsedStatement, StatementKind, parse_script};

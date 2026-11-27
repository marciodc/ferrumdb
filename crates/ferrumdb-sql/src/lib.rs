//! SQL parsing, dialect mapping, formatting, DDL generation, and statement classification for FerrumDB.

pub mod ddl;
pub mod dialect;
pub mod error;
pub mod format;
pub mod parser;

pub use ddl::generate_table_ddl;
pub use dialect::dialect_for_driver;
pub use error::SqlParseError;
pub use format::format_sql;
pub use parser::{ParsedStatement, StatementKind, parse_script};

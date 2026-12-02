//! SQL parsing, dialect mapping, formatting, DDL generation, and statement classification for FerrumDB.

pub mod ddl;
pub mod dialect;
pub mod error;
pub mod format;
pub mod parser;

pub use ddl::{
    generate_erd_mermaid, generate_insert_template, generate_select_template, generate_table_ddl,
};
pub use dialect::{dialect_for_driver, explain_prefix_for_driver};
pub use error::SqlParseError;
pub use format::{
    format_sql, format_sql_for_driver, format_sql_with_options, structure_explain_result,
};
pub use parser::{ParsedStatement, StatementKind, parse_script};

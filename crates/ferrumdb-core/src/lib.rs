//! Core domain models, traits, and abstractions for FerrumDB.
//!
//! This crate is intentionally UI-agnostic (mirroring DBeaver's `model` layer)
//! so database connectivity, metadata introspection, and query execution can be
//! tested and reused across desktop UI, CLI, and headless runners.

pub mod compare;
pub mod connection;
pub mod datasource;
pub mod error;
pub mod export;
pub mod history;
pub mod import;
pub mod schema;
pub mod snippets;
pub mod store;
pub mod value;
pub mod workspace;

pub use compare::{ColumnDiff, TableDiff, TableSchemaSnapshot, diff_schemas, generate_diff_sql};
pub use connection::{
    ConnectionConfig, ConnectionId, ConnectionType, DriverKind, IsolationLevel,
    NavigatorViewMode, ScriptErrorPolicy, SshTunnelConfig, SslMode,
};
pub use datasource::{DataSource, DisconnectedSession, DriverFactory, DriverRegistry, Session};
pub use error::{DbError, DbResult};
pub use export::{
    CsvExportOptions, ExportEncoding, ExportFormat, encode_export_bytes, export_ascii_table,
    export_csv, export_csv_with_options, export_json, export_markdown, export_sql_inserts,
};
pub use history::{QueryHistory, QueryHistoryEntry};
pub use import::{
    CsvImportOptions, ImportColumnMapping, csv_to_sql_script, csv_to_sql_script_with_options,
    infer_csv_columns, parse_csv_with_delimiter,
};
pub use schema::{
    CatalogInfo, ColumnInfo, DatabaseObject, ForeignKeyInfo, IndexInfo, ObjectKind, SchemaInfo,
    TableInfo,
};
pub use snippets::{ProjectBookmark, SnippetId, SnippetStore, SqlSnippet};
pub use store::{
    ConnectionStore, default_cache_dir, default_config_dir, default_data_dir, default_scripts_dir,
    sanitize_script_filename,
};
pub use value::{ColumnMeta, DataType, DbValue, ExecutionStats, ResultSet};
pub use workspace::{SavedTab, SavedTableTab, WorkspaceSnapshot, WorkspaceStore};

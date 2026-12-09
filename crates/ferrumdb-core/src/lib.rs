//! Core domain models, traits, and abstractions for FerrumDB.
//!
//! This crate is intentionally UI-agnostic (mirroring DBeaver's `model` layer)
//! so database connectivity, metadata introspection, and query execution can be
//! tested and reused across desktop UI, CLI, and headless runners.

pub mod backup;
pub mod compare;
pub mod connection;
pub mod data_diff;
pub mod data_gen;
pub mod datasource;
pub mod dbeaver_import;
pub mod error;
pub mod explain;
pub mod export;
pub mod extensions;
pub mod history;
pub mod i18n;
pub mod import;
pub mod maintenance;
pub mod schema;
pub mod search;
pub mod snippets;
pub mod store;
pub mod tasks;
pub mod transfer;
pub mod value;
pub mod workspace;

pub use backup::{BackupReport, BackupScope, write_sql_backup};
pub use compare::{
    ColumnDiff, DiffSqlStep, ForeignKeyDiff, IndexDiff, TableDiff, TableSchemaSnapshot,
    diff_schemas, generate_diff_sql, generate_diff_steps,
};
pub use connection::{
    ConnectionConfig, ConnectionId, ConnectionType, DriverCapabilities, DriverKind,
    IsolationLevel, NavigatorViewMode, ScriptErrorPolicy, SshTunnelConfig, SshTunnelGuard,
    SslMode, default_port_for_driver, format_capabilities_matrix_markdown,
    open_ssh_tunnel_if_needed,
};
pub use data_diff::{
    DataDiffEntry, DataDiffReport, RowDiffKind, diff_result_sets, generate_data_sync_sql,
};
pub use data_gen::{ColumnGeneratorKind, generate_seed_inserts, infer_generator_for_column};
pub use datasource::{
    DataSource, DisconnectedSession, DriverFactory, DriverRegistry, InMemoryCursor, QueryCursor,
    Session,
};
pub use dbeaver_import::{
    DbeaverConflictPolicy, DbeaverDiscoveredConnection, DbeaverDiscoveredScript,
    DbeaverMigrationPreview, DbeaverMigrationReport, apply_dbeaver_migration,
    default_dbeaver_workspace_dir, preview_dbeaver_workspace,
};
pub use error::{DbError, DbResult};
pub use explain::{ExplainPlanNode, explain_sql_for_driver, parse_explain_plan};
pub use export::{
    CsvExportOptions, ExportEncoding, ExportFormat, encode_export_bytes, export_ascii_table,
    export_csv, export_csv_with_options, export_cursor_to_writer, export_json, export_markdown,
    export_sql_inserts,
};
pub use extensions::{
    ExportFormatExtension, ExtensionRegistry, OPTIONAL_P3_MODULES, OptionalModuleDecision,
    OptionalModuleEntry, ToolExtension, ValueViewerExtension,
};
pub use history::{QueryHistory, QueryHistoryEntry, QueryHistoryFilter, QueryStatusFilter};
pub use i18n::{UiLocale, t, tf, translate};
pub use import::{
    CsvBatchImportOptions, CsvImportOptions, CsvImportReport, ImportColumnMapping,
    csv_to_sql_script, csv_to_sql_script_with_options, import_csv_reader_in_batches,
    infer_csv_columns, parse_csv_with_delimiter,
};
pub use maintenance::{
    MaintenanceAction, build_grants_query, build_maintenance_sql, supported_maintenance_actions,
};
pub use schema::{
    CatalogInfo, ColumnInfo, DatabaseObject, ForeignKeyInfo, IndexInfo, ObjectKind, SchemaInfo,
    TableInfo,
};
pub use search::{
    build_column_search_predicate, build_table_search_sql, escape_like_literal,
};
pub use snippets::{ProjectBookmark, SnippetId, SnippetStore, SqlSnippet};
pub use store::{
    ConnectionStore, default_cache_dir, default_config_dir, default_data_dir, default_scripts_dir,
    sanitize_script_filename, write_restricted_file,
};
pub use tasks::{SavedTask, SavedTaskKind, TaskRunLog, TaskStore};
pub use uuid::Uuid;
pub use transfer::{
    DataTransferPlan, DataTransferReport, TransferColumnMapping, TransferMode,
    execute_data_transfer, preview_transfer_sql,
};
pub use value::{ColumnMeta, DataType, DbValue, ExecutionStats, ResultSet};
pub use workspace::{
    DashboardWidgetConfig, SavedTab, SavedTableTab, WorkbenchLayoutPreset, WorkspaceSnapshot,
    WorkspaceStore,
};

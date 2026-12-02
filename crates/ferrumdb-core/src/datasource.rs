use crate::connection::{ConnectionConfig, DriverKind};
use crate::error::{DbError, DbResult};
use crate::schema::{ColumnInfo, ForeignKeyInfo, IndexInfo, SchemaInfo, TableInfo};
use crate::value::{ColumnMeta, DbValue, ExecutionStats, ResultSet};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;

/// Incremental row cursor for streaming large result sets without loading all rows into memory.
#[async_trait]
pub trait QueryCursor: Send {
    fn columns(&self) -> &[ColumnMeta];

    /// Fetches up to `batch_size` rows. Returns an empty `Vec` when no more rows remain.
    async fn fetch_next(&mut self, batch_size: usize) -> DbResult<Vec<Vec<DbValue>>>;

    async fn close(&mut self) -> DbResult<()> {
        Ok(())
    }
}

/// Fallback cursor backed by an already-materialized `ResultSet`.
pub struct InMemoryCursor {
    columns: Vec<ColumnMeta>,
    rows: std::vec::IntoIter<Vec<DbValue>>,
}

impl InMemoryCursor {
    pub fn new(rs: ResultSet) -> Self {
        Self {
            columns: rs.columns,
            rows: rs.rows.into_iter(),
        }
    }
}

#[async_trait]
impl QueryCursor for InMemoryCursor {
    fn columns(&self) -> &[ColumnMeta] {
        &self.columns
    }

    async fn fetch_next(&mut self, batch_size: usize) -> DbResult<Vec<Vec<DbValue>>> {
        let limit = batch_size.max(1);
        Ok(self.rows.by_ref().take(limit).collect())
    }
}

/// Active execution session against a data source (mirrors DBeaver's `DBCSession`).
#[async_trait]
pub trait Session: Send + Sync {
    /// Executes a SQL query and returns a tabular result set.
    async fn query(&self, sql: &str, max_rows: Option<usize>) -> DbResult<ResultSet>;

    /// Opens an incremental cursor for streaming large query results in batches.
    async fn open_cursor(&self, sql: &str, _fetch_size: usize) -> DbResult<Box<dyn QueryCursor>> {
        let rs = self.query(sql, None).await?;
        Ok(Box::new(InMemoryCursor::new(rs)))
    }

    /// Executes a non-query statement (INSERT/UPDATE/DELETE/DDL).
    async fn execute(&self, sql: &str) -> DbResult<ExecutionStats>;

    /// Lists schemas/namespaces visible in the active database.
    async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>>;

    /// Lists tables and views within an optional schema.
    async fn list_tables(&self, schema: Option<&str>) -> DbResult<Vec<TableInfo>>;

    /// Lists columns for a given table.
    async fn list_columns(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<ColumnInfo>>;

    /// Lists indexes defined on a given table.
    async fn list_indexes(&self, _schema: Option<&str>, _table: &str) -> DbResult<Vec<IndexInfo>> {
        Ok(Vec::new())
    }

    /// Lists foreign keys defined on a given table.
    async fn list_foreign_keys(
        &self,
        _schema: Option<&str>,
        _table: &str,
    ) -> DbResult<Vec<ForeignKeyInfo>> {
        Ok(Vec::new())
    }

    /// Verifies that the underlying connection is alive.
    async fn ping(&self) -> DbResult<()>;

    /// Requests cancellation of any currently running query on this session.
    async fn cancel_query(&self) -> DbResult<()> {
        Ok(())
    }
}

/// No-op session used when no database connection is currently active.
pub struct DisconnectedSession;

#[async_trait]
impl Session for DisconnectedSession {
    async fn query(&self, _sql: &str, _max_rows: Option<usize>) -> DbResult<ResultSet> {
        Err(DbError::ConnectionFailed(
            "Nenhuma conexão ativa. Clique em '+' para conectar.".to_string(),
        ))
    }

    async fn execute(&self, _sql: &str) -> DbResult<ExecutionStats> {
        Err(DbError::ConnectionFailed(
            "Nenhuma conexão ativa. Clique em '+' para conectar.".to_string(),
        ))
    }

    async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>> {
        Ok(Vec::new())
    }

    async fn list_tables(&self, _schema: Option<&str>) -> DbResult<Vec<TableInfo>> {
        Ok(Vec::new())
    }

    async fn list_columns(&self, _schema: Option<&str>, _table: &str) -> DbResult<Vec<ColumnInfo>> {
        Ok(Vec::new())
    }

    async fn ping(&self) -> DbResult<()> {
        Err(DbError::ConnectionFailed(
            "Nenhuma conexão ativa.".to_string(),
        ))
    }
}

/// Configured data source capable of opening sessions (mirrors `DBPDataSource`).
#[async_trait]
pub trait DataSource: Send + Sync {
    fn config(&self) -> &ConnectionConfig;

    async fn open_session(&self) -> DbResult<Arc<dyn Session>>;

    async fn test_connection(&self) -> DbResult<()> {
        let session = self.open_session().await?;
        session.ping().await
    }
}

/// Factory for instantiating a `DataSource` from a `ConnectionConfig`.
#[async_trait]
pub trait DriverFactory: Send + Sync {
    fn kind(&self) -> DriverKind;

    async fn connect(&self, config: ConnectionConfig) -> DbResult<Arc<dyn DataSource>>;
}

/// Central registry of available database drivers.
#[derive(Clone, Default)]
pub struct DriverRegistry {
    factories: HashMap<String, Arc<dyn DriverFactory>>,
}

impl DriverRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, factory: Arc<dyn DriverFactory>) {
        self.factories
            .insert(factory.kind().id().to_string(), factory);
    }

    pub fn get(&self, kind: &DriverKind) -> Option<&Arc<dyn DriverFactory>> {
        self.factories.get(kind.id())
    }

    pub fn supported_drivers(&self) -> Vec<DriverKind> {
        self.factories.values().map(|f| f.kind()).collect()
    }

    pub async fn connect(&self, config: ConnectionConfig) -> DbResult<Arc<dyn DataSource>> {
        config.validate_certificate_paths()?;
        let factory = self.get(&config.driver).ok_or_else(|| {
            DbError::Unsupported(format!(
                "driver '{}' is not registered",
                config.driver.display_name()
            ))
        })?;
        factory.connect(config).await
    }
}

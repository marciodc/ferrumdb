use async_trait::async_trait;
use ferrumdb_core::{
    ColumnInfo, ColumnMeta, ConnectionConfig, DataSource, DataType, DbError, DbResult, DbValue,
    DriverFactory, DriverKind, ExecutionStats, ForeignKeyInfo, IndexInfo, QueryCursor, ResultSet,
    SchemaInfo, Session, SslMode, TableInfo,
};
use futures_util::StreamExt as _;
use mysql_async::{
    OptsBuilder, Pool, Row, SslOpts, Value,
    consts::ColumnType,
    prelude::Queryable as _,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

pub struct MysqlDriverFactory {
    kind: DriverKind,
}

impl MysqlDriverFactory {
    pub fn mysql() -> Self {
        Self {
            kind: DriverKind::MySql,
        }
    }

    pub fn mariadb() -> Self {
        Self {
            kind: DriverKind::MariaDb,
        }
    }
}

#[async_trait]
impl DriverFactory for MysqlDriverFactory {
    fn kind(&self) -> DriverKind {
        self.kind.clone()
    }

    async fn connect(&self, config: ConnectionConfig) -> DbResult<Arc<dyn DataSource>> {
        let opts = build_mysql_opts(&config)?;
        let pool = Pool::new(opts);
        // Verify connectivity eagerly so `connect` surfaces auth/network errors immediately.
        crate::with_connect_timeout(async {
            let mut conn = pool
                .get_conn()
                .await
                .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
            conn.ping()
                .await
                .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
            Ok(())
        })
        .await?;

        let session = Arc::new(MysqlSession {
            pool: pool.clone(),
            default_schema: config.database.clone(),
            active_conn_id: Arc::new(AtomicU32::new(0)),
        });

        Ok(Arc::new(MysqlDataSource { config, session }))
    }
}

pub fn build_mysql_opts(config: &ConnectionConfig) -> DbResult<OptsBuilder> {
    let host = config
        .host
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("localhost");
    let port = config.port.unwrap_or(3306);
    let database = config
        .database
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| DbError::InvalidConfig("MySQL database name is required".into()))?;

    let mut builder = OptsBuilder::default()
        .ip_or_hostname(host)
        .tcp_port(port)
        .db_name(Some(database));

    if let Some(user) = config.username.as_deref().filter(|s| !s.is_empty()) {
        builder = builder.user(Some(user));
    }
    if let Some(password) = config.password.as_deref() {
        builder = builder.pass(Some(password));
    }

    match config.ssl_mode {
        SslMode::Disable | SslMode::Prefer => {}
        SslMode::Require => {
            builder = builder.ssl_opts(Some(SslOpts::default().with_danger_accept_invalid_certs(true)));
        }
        SslMode::VerifyCa | SslMode::VerifyFull => {
            builder = builder.ssl_opts(Some(SslOpts::default()));
        }
    }

    Ok(builder)
}

pub struct MysqlDataSource {
    config: ConnectionConfig,
    session: Arc<MysqlSession>,
}

#[async_trait]
impl DataSource for MysqlDataSource {
    fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    async fn open_session(&self) -> DbResult<Arc<dyn Session>> {
        Ok(self.session.clone())
    }
}

pub struct MysqlSession {
    pool: Pool,
    default_schema: Option<String>,
    active_conn_id: Arc<AtomicU32>,
}

struct ActiveConnGuard<'a>(&'a AtomicU32);

impl Drop for ActiveConnGuard<'_> {
    fn drop(&mut self) {
        self.0.store(0, Ordering::Relaxed);
    }
}

struct MysqlCursor {
    columns: Vec<ColumnMeta>,
    rx: tokio::sync::mpsc::Receiver<DbResult<Vec<Vec<DbValue>>>>,
    buffer: Vec<Vec<DbValue>>,
}

#[async_trait]
impl QueryCursor for MysqlCursor {
    fn columns(&self) -> &[ColumnMeta] {
        &self.columns
    }

    async fn fetch_next(&mut self, batch_size: usize) -> DbResult<Vec<Vec<DbValue>>> {
        let limit = batch_size.max(1);
        let mut out = Vec::new();
        while out.len() < limit {
            if !self.buffer.is_empty() {
                let take = (limit - out.len()).min(self.buffer.len());
                out.extend(self.buffer.drain(..take));
                continue;
            }
            match self.rx.recv().await {
                Some(Ok(next_batch)) => self.buffer = next_batch,
                Some(Err(err)) => return Err(err),
                None => break,
            }
        }
        Ok(out)
    }

    async fn close(&mut self) -> DbResult<()> {
        self.rx.close();
        self.buffer.clear();
        Ok(())
    }
}

#[async_trait]
impl Session for MysqlSession {
    async fn query(&self, sql: &str, max_rows: Option<usize>) -> DbResult<ResultSet> {
        let started = Instant::now();
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
        self.active_conn_id.store(conn.id(), Ordering::Relaxed);
        let _guard = ActiveConnGuard(&self.active_conn_id);

        let mut result = conn
            .query_iter(sql)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        let columns: Vec<ColumnMeta> = result
            .columns_ref()
            .iter()
            .map(|col| ColumnMeta {
                name: col.name_str().into_owned(),
                data_type: map_mysql_type(col.column_type()),
                native_type: format!("{:?}", col.column_type()),
                nullable: true,
            })
            .collect();

        let mut rows = Vec::new();
        let mut truncated = false;
        let mut stream = result
            .stream::<Row>()
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?
            .ok_or_else(|| DbError::QueryError("empty mysql result stream".into()))?;

        while let Some(item) = stream.next().await {
            let row = item.map_err(|e| DbError::QueryError(e.to_string()))?;
            if let Some(limit) = max_rows
                && rows.len() >= limit
            {
                truncated = true;
                break;
            }
            rows.push(
                (0..row.len())
                    .map(|i| {
                        let col_ty = row.columns_ref().get(i).map(|c| c.column_type());
                        map_mysql_value(row.as_ref(i), col_ty)
                    })
                    .collect(),
            );
        }
        drop(stream);
        let _ = result.drop_result().await;

        Ok(ResultSet {
            columns,
            rows,
            stats: ExecutionStats {
                rows_affected: 0,
                elapsed_ms: started.elapsed().as_millis() as u64,
            },
            truncated,
        })
    }

    async fn open_cursor(&self, sql: &str, fetch_size: usize) -> DbResult<Box<dyn QueryCursor>> {
        let batch_size = fetch_size.max(1);
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
        let active_id = Arc::clone(&self.active_conn_id);
        let sql_owned = sql.to_string();

        let (meta_tx, meta_rx) = tokio::sync::oneshot::channel::<DbResult<Vec<ColumnMeta>>>();
        let (batch_tx, batch_rx) = tokio::sync::mpsc::channel::<DbResult<Vec<Vec<DbValue>>>>(2);

        tokio::spawn(async move {
            active_id.store(conn.id(), Ordering::Relaxed);
            let _guard = ActiveConnGuard(&active_id);

            let mut result = match conn.query_iter(&sql_owned).await {
                Ok(r) => r,
                Err(e) => {
                    let _ = meta_tx.send(Err(DbError::QueryError(e.to_string())));
                    return;
                }
            };
            let columns: Vec<ColumnMeta> = result
                .columns_ref()
                .iter()
                .map(|col| ColumnMeta {
                    name: col.name_str().into_owned(),
                    data_type: map_mysql_type(col.column_type()),
                    native_type: format!("{:?}", col.column_type()),
                    nullable: true,
                })
                .collect();

            let mut stream = match result.stream::<Row>().await {
                Ok(Some(s)) => s,
                Ok(None) => {
                    let _ = meta_tx.send(Ok(columns));
                    return;
                }
                Err(e) => {
                    let _ = meta_tx.send(Err(DbError::QueryError(e.to_string())));
                    return;
                }
            };
            if meta_tx.send(Ok(columns)).is_err() {
                return;
            }

            let mut batch = Vec::with_capacity(batch_size);
            while let Some(item) = stream.next().await {
                match item {
                    Ok(row) => {
                        let vals = (0..row.len())
                            .map(|i| {
                                let col_ty = row.columns_ref().get(i).map(|c| c.column_type());
                                map_mysql_value(row.as_ref(i), col_ty)
                            })
                            .collect();
                        batch.push(vals);
                        if batch.len() >= batch_size {
                            let to_send = std::mem::replace(&mut batch, Vec::with_capacity(batch_size));
                            if batch_tx.send(Ok(to_send)).await.is_err() {
                                return;
                            }
                        }
                    }
                    Err(e) => {
                        let _ = batch_tx.send(Err(DbError::QueryError(e.to_string()))).await;
                        return;
                    }
                }
            }
            if !batch.is_empty() {
                let _ = batch_tx.send(Ok(batch)).await;
            }
        });

        let columns = meta_rx
            .await
            .map_err(|_| DbError::Internal("mysql cursor initialization aborted".into()))??;
        Ok(Box::new(MysqlCursor {
            columns,
            rx: batch_rx,
            buffer: Vec::new(),
        }))
    }

    async fn execute(&self, sql: &str) -> DbResult<ExecutionStats> {
        let started = Instant::now();
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
        self.active_conn_id.store(conn.id(), Ordering::Relaxed);
        let _guard = ActiveConnGuard(&self.active_conn_id);

        conn.query_drop(sql)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        let affected = conn.affected_rows();
        Ok(ExecutionStats {
            rows_affected: affected,
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }

    async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
        let names: Vec<String> = conn
            .query(
                "SELECT schema_name FROM information_schema.schemata \
                 WHERE schema_name NOT IN ('information_schema', 'mysql', 'performance_schema', 'sys') \
                 ORDER BY schema_name",
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(names
            .into_iter()
            .map(|name| SchemaInfo {
                name,
                catalog: None,
            })
            .collect())
    }

    async fn list_tables(&self, schema: Option<&str>) -> DbResult<Vec<TableInfo>> {
        let schema_name = schema
            .or(self.default_schema.as_deref())
            .ok_or_else(|| DbError::MetadataError("no active schema".into()))?;
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;

        let rows: Vec<(String, String, Option<u64>)> = conn
            .exec(
                "SELECT table_name, table_type, \
                        IF(table_type = 'BASE TABLE', COALESCE(data_length, 0) + COALESCE(index_length, 0), NULL) \
                 FROM information_schema.tables \
                 WHERE table_schema = ? ORDER BY table_name",
                (schema_name,),
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|(name, table_type, size_bytes)| TableInfo {
                name,
                schema: Some(schema_name.to_string()),
                is_view: table_type.eq_ignore_ascii_case("VIEW"),
                row_estimate: None,
                size_bytes,
                comment: None,
            })
            .collect())
    }

    async fn list_columns(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<ColumnInfo>> {
        let schema_name = schema
            .or(self.default_schema.as_deref())
            .ok_or_else(|| DbError::MetadataError("no active schema".into()))?;
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;

        let rows: Vec<(u32, String, String, String, Option<String>, String)> = conn
            .exec(
                "SELECT ordinal_position, column_name, column_type, is_nullable, column_default, column_key \
                 FROM information_schema.columns \
                 WHERE table_schema = ? AND table_name = ? \
                 ORDER BY ordinal_position",
                (schema_name, table),
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(
                |(ordinal_position, name, type_name, nullable, default_value, key)| ColumnInfo {
                    name,
                    ordinal_position,
                    type_name,
                    nullable: nullable.eq_ignore_ascii_case("YES"),
                    default_value,
                    is_primary_key: key == "PRI",
                    comment: None,
                },
            )
            .collect())
    }

    async fn list_indexes(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<IndexInfo>> {
        let schema_name = schema
            .or(self.default_schema.as_deref())
            .ok_or_else(|| DbError::MetadataError("no active schema".into()))?;
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;

        let rows: Vec<(String, i32, String)> = conn
            .exec(
                "SELECT index_name, non_unique, column_name \
                 FROM information_schema.statistics \
                 WHERE table_schema = ? AND table_name = ? \
                 ORDER BY index_name, seq_in_index",
                (schema_name, table),
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let mut grouped: Vec<IndexInfo> = Vec::new();
        for (name, non_unique, col) in rows {
            if let Some(existing) = grouped.iter_mut().find(|i| i.name == name) {
                existing.columns.push(col);
            } else {
                grouped.push(IndexInfo {
                    name,
                    unique: non_unique == 0,
                    columns: vec![col],
                });
            }
        }
        Ok(grouped)
    }

    async fn list_foreign_keys(
        &self,
        schema: Option<&str>,
        table: &str,
    ) -> DbResult<Vec<ForeignKeyInfo>> {
        let schema_name = schema
            .or(self.default_schema.as_deref())
            .ok_or_else(|| DbError::MetadataError("no active schema".into()))?;
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;

        let rows: Vec<(String, String, String, String)> = conn
            .exec(
                "SELECT constraint_name, column_name, referenced_table_name, referenced_column_name \
                 FROM information_schema.key_column_usage \
                 WHERE table_schema = ? AND table_name = ? AND referenced_table_name IS NOT NULL \
                 ORDER BY constraint_name, ordinal_position",
                (schema_name, table),
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let mut grouped: Vec<ForeignKeyInfo> = Vec::new();
        for (name, col, ref_table, ref_col) in rows {
            if let Some(existing) = grouped.iter_mut().find(|fk| fk.name == name) {
                existing.columns.push(col);
                existing.referenced_columns.push(ref_col);
            } else {
                grouped.push(ForeignKeyInfo {
                    name,
                    columns: vec![col],
                    referenced_table: ref_table,
                    referenced_columns: vec![ref_col],
                });
            }
        }
        Ok(grouped)
    }

    async fn ping(&self) -> DbResult<()> {
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
        conn.ping()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))
    }

    async fn cancel_query(&self) -> DbResult<()> {
        let target_id = self.active_conn_id.load(Ordering::Relaxed);
        if target_id == 0 {
            return Ok(());
        }
        let mut conn = self
            .pool
            .get_conn()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
        conn.query_drop(format!("KILL QUERY {target_id}"))
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))
    }
}

fn map_mysql_type(ty: ColumnType) -> DataType {
    match ty {
        ColumnType::MYSQL_TYPE_TINY
        | ColumnType::MYSQL_TYPE_SHORT
        | ColumnType::MYSQL_TYPE_LONG
        | ColumnType::MYSQL_TYPE_LONGLONG
        | ColumnType::MYSQL_TYPE_INT24 => DataType::Integer,
        ColumnType::MYSQL_TYPE_FLOAT | ColumnType::MYSQL_TYPE_DOUBLE => DataType::Float,
        ColumnType::MYSQL_TYPE_DECIMAL | ColumnType::MYSQL_TYPE_NEWDECIMAL => DataType::Decimal,
        ColumnType::MYSQL_TYPE_DATE => DataType::Date,
        ColumnType::MYSQL_TYPE_TIME => DataType::Time,
        ColumnType::MYSQL_TYPE_DATETIME | ColumnType::MYSQL_TYPE_TIMESTAMP => DataType::Timestamp,
        ColumnType::MYSQL_TYPE_JSON => DataType::Json,
        ColumnType::MYSQL_TYPE_BLOB
        | ColumnType::MYSQL_TYPE_TINY_BLOB
        | ColumnType::MYSQL_TYPE_MEDIUM_BLOB
        | ColumnType::MYSQL_TYPE_LONG_BLOB => DataType::Blob,
        _ => DataType::Text,
    }
}

fn map_mysql_value(val: Option<&Value>, col_type: Option<ColumnType>) -> DbValue {
    match val {
        None | Some(Value::NULL) => DbValue::Null,
        Some(Value::Int(i)) => DbValue::Int(*i),
        Some(Value::UInt(u)) => i64::try_from(*u)
            .map(DbValue::Int)
            .unwrap_or_else(|_| DbValue::Decimal(u.to_string())),
        Some(Value::Float(f)) => DbValue::Float(f64::from(*f)),
        Some(Value::Double(d)) => DbValue::Float(*d),
        Some(Value::Bytes(bytes)) => match std::str::from_utf8(bytes) {
            Ok(s) => match col_type {
                Some(ColumnType::MYSQL_TYPE_DECIMAL | ColumnType::MYSQL_TYPE_NEWDECIMAL) => {
                    DbValue::Decimal(s.to_string())
                }
                Some(ColumnType::MYSQL_TYPE_DATE) => DbValue::Date(s.to_string()),
                Some(ColumnType::MYSQL_TYPE_TIME) => DbValue::Time(s.to_string()),
                Some(ColumnType::MYSQL_TYPE_DATETIME | ColumnType::MYSQL_TYPE_TIMESTAMP) => {
                    DbValue::Timestamp(s.to_string())
                }
                Some(ColumnType::MYSQL_TYPE_JSON) => serde_json::from_slice(bytes)
                    .map(DbValue::Json)
                    .unwrap_or_else(|_| DbValue::Text(s.to_string())),
                _ => DbValue::Text(s.to_string()),
            },
            Err(_) => DbValue::Bytes(bytes.clone()),
        },
        Some(Value::Date(y, m, d, h, min, s, micro)) => {
            if col_type == Some(ColumnType::MYSQL_TYPE_DATE) {
                DbValue::Date(format!("{y:04}-{m:02}-{d:02}"))
            } else if *micro > 0 {
                DbValue::Timestamp(format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}.{micro:06}"))
            } else {
                DbValue::Timestamp(format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}"))
            }
        }
        Some(Value::Time(neg, d, h, min, s, micro)) => {
            let sign = if *neg { "-" } else { "" };
            let total_hours = (*d) * 24 + u32::from(*h);
            if *micro > 0 {
                DbValue::Time(format!("{sign}{total_hours:02}:{min:02}:{s:02}.{micro:06}"))
            } else {
                DbValue::Time(format!("{sign}{total_hours:02}:{min:02}:{s:02}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_mysql_opts_from_connection_config() {
        let cfg = ConnectionConfig::mysql(
            "Local MySQL",
            DriverKind::MySql,
            "127.0.0.1",
            3306,
            "shop",
            "root",
            Some("pw".into()),
        );
        let opts = build_mysql_opts(&cfg).expect("valid mysql opts");
        let built = mysql_async::Opts::from(opts);
        assert_eq!(built.db_name(), Some("shop"));
        assert_eq!(built.tcp_port(), 3306);
    }

    #[test]
    fn rejects_missing_mysql_database() {
        let mut cfg = ConnectionConfig::mysql(
            "Bad MySQL",
            DriverKind::MySql,
            "localhost",
            3306,
            "",
            "root",
            None,
        );
        cfg.database = None;
        let err = build_mysql_opts(&cfg).unwrap_err();
        assert!(matches!(err, DbError::InvalidConfig(_)));
    }
}

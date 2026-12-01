use async_trait::async_trait;
use ferrumdb_core::{
    ColumnInfo, ColumnMeta, ConnectionConfig, DataSource, DataType, DbError, DbResult, DbValue,
    DriverFactory, DriverKind, ExecutionStats, ForeignKeyInfo, IndexInfo, QueryCursor, ResultSet,
    SchemaInfo, Session, TableInfo,
};
use rusqlite::{Connection, InterruptHandle, OpenFlags, types::ValueRef};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub struct SqliteDriverFactory;

#[async_trait]
impl DriverFactory for SqliteDriverFactory {
    fn kind(&self) -> DriverKind {
        DriverKind::Sqlite
    }

    async fn connect(&self, config: ConnectionConfig) -> DbResult<Arc<dyn DataSource>> {
        let path = config
            .file_path
            .clone()
            .unwrap_or_else(|| ":memory:".to_string());

        let flags = if config.read_only && path != ":memory:" {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE
        };

        let conn = Connection::open_with_flags(&path, flags)
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;

        let interrupt = conn.get_interrupt_handle();
        let shared_session = Arc::new(SqliteSession {
            conn: Arc::new(Mutex::new(conn)),
            interrupt,
        });

        Ok(Arc::new(SqliteDataSource {
            config,
            session: shared_session,
        }))
    }
}

pub struct SqliteDataSource {
    config: ConnectionConfig,
    session: Arc<SqliteSession>,
}

#[async_trait]
impl DataSource for SqliteDataSource {
    fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    async fn open_session(&self) -> DbResult<Arc<dyn Session>> {
        // SQLite in-memory databases are scoped per-connection, so sharing
        // the underlying handle keeps `:memory:` state consistent across tabs.
        Ok(self.session.clone())
    }
}

pub struct SqliteSession {
    conn: Arc<Mutex<Connection>>,
    interrupt: InterruptHandle,
}

struct SqliteCursor {
    columns: Vec<ColumnMeta>,
    rx: tokio::sync::mpsc::Receiver<DbResult<Vec<Vec<DbValue>>>>,
    buffer: Vec<Vec<DbValue>>,
}

#[async_trait]
impl QueryCursor for SqliteCursor {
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
impl Session for SqliteSession {
    async fn query(&self, sql: &str, max_rows: Option<usize>) -> DbResult<ResultSet> {
        let started = Instant::now();
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;

        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        let col_count = stmt.column_count();
        let columns: Vec<ColumnMeta> = (0..col_count)
            .map(|idx| ColumnMeta {
                name: stmt.column_name(idx).unwrap_or("").to_string(),
                data_type: DataType::Text,
                native_type: "ANY".to_string(),
                nullable: true,
            })
            .collect();

        let mut rows_iter = stmt
            .query([])
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        let mut rows = Vec::new();
        let mut truncated = false;

        while let Some(row) = rows_iter
            .next()
            .map_err(|e| DbError::QueryError(e.to_string()))?
        {
            if let Some(limit) = max_rows
                && rows.len() >= limit
            {
                truncated = true;
                break;
            }
            let mut values = Vec::with_capacity(col_count);
            for idx in 0..col_count {
                let val_ref = row
                    .get_ref(idx)
                    .map_err(|e| DbError::QueryError(e.to_string()))?;
                values.push(map_value_ref(val_ref));
            }
            rows.push(values);
        }

        let elapsed_ms = started.elapsed().as_millis() as u64;
        Ok(ResultSet {
            columns,
            rows,
            stats: ExecutionStats {
                rows_affected: 0,
                elapsed_ms,
            },
            truncated,
        })
    }

    async fn open_cursor(&self, sql: &str, fetch_size: usize) -> DbResult<Box<dyn QueryCursor>> {
        let batch_size = fetch_size.max(1);
        let conn_arc = Arc::clone(&self.conn);
        let sql_owned = sql.to_string();

        let (meta_tx, meta_rx) = tokio::sync::oneshot::channel::<DbResult<Vec<ColumnMeta>>>();
        let (batch_tx, batch_rx) = tokio::sync::mpsc::channel::<DbResult<Vec<Vec<DbValue>>>>(2);

        tokio::task::spawn_blocking(move || {
            let conn = match conn_arc.lock() {
                Ok(c) => c,
                Err(_) => {
                    let _ = meta_tx.send(Err(DbError::Internal("sqlite mutex poisoned".into())));
                    return;
                }
            };
            let mut stmt = match conn.prepare(&sql_owned) {
                Ok(s) => s,
                Err(e) => {
                    let _ = meta_tx.send(Err(DbError::QueryError(e.to_string())));
                    return;
                }
            };
            let col_count = stmt.column_count();
            let columns: Vec<ColumnMeta> = (0..col_count)
                .map(|idx| ColumnMeta {
                    name: stmt.column_name(idx).unwrap_or("").to_string(),
                    data_type: DataType::Text,
                    native_type: "ANY".to_string(),
                    nullable: true,
                })
                .collect();
            let mut rows_iter = match stmt.query([]) {
                Ok(r) => r,
                Err(e) => {
                    let _ = meta_tx.send(Err(DbError::QueryError(e.to_string())));
                    return;
                }
            };
            if meta_tx.send(Ok(columns)).is_err() {
                return;
            }

            let mut batch = Vec::with_capacity(batch_size);
            loop {
                match rows_iter.next() {
                    Ok(Some(row)) => {
                        let mut values = Vec::with_capacity(col_count);
                        for idx in 0..col_count {
                            match row.get_ref(idx) {
                                Ok(val_ref) => values.push(map_value_ref(val_ref)),
                                Err(e) => {
                                    let _ = batch_tx.blocking_send(Err(DbError::QueryError(e.to_string())));
                                    return;
                                }
                            }
                        }
                        batch.push(values);
                        if batch.len() >= batch_size {
                            let to_send = std::mem::replace(&mut batch, Vec::with_capacity(batch_size));
                            if batch_tx.blocking_send(Ok(to_send)).is_err() {
                                return;
                            }
                        }
                    }
                    Ok(None) => {
                        if !batch.is_empty() {
                            let _ = batch_tx.blocking_send(Ok(batch));
                        }
                        break;
                    }
                    Err(e) => {
                        let _ = batch_tx.blocking_send(Err(DbError::QueryError(e.to_string())));
                        break;
                    }
                }
            }
        });

        let columns = meta_rx
            .await
            .map_err(|_| DbError::Internal("sqlite cursor initialization aborted".into()))??;
        Ok(Box::new(SqliteCursor {
            columns,
            rx: batch_rx,
            buffer: Vec::new(),
        }))
    }

    async fn execute(&self, sql: &str) -> DbResult<ExecutionStats> {
        let started = Instant::now();
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;

        let affected = conn
            .execute(sql, [])
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        Ok(ExecutionStats {
            rows_affected: affected as u64,
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }

    async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare("PRAGMA database_list")
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let schemas = stmt
            .query_map([], |row| {
                let name: String = row.get(1)?;
                Ok(SchemaInfo {
                    name,
                    catalog: None,
                })
            })
            .map_err(|e| DbError::MetadataError(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(schemas)
    }

    async fn list_tables(&self, schema: Option<&str>) -> DbResult<Vec<TableInfo>> {
        let schema_name = schema.unwrap_or("main");
        let sql = format!(
            "SELECT name, type FROM \"{schema_name}\".sqlite_master \
             WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' \
             ORDER BY name"
        );
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let tables = stmt
            .query_map([], |row| {
                let name: String = row.get(0)?;
                let kind: String = row.get(1)?;
                Ok(TableInfo {
                    name,
                    schema: Some(schema_name.to_string()),
                    is_view: kind == "view",
                    row_estimate: None,
                    size_bytes: None,
                    comment: None,
                })
            })
            .map_err(|e| DbError::MetadataError(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(tables)
    }

    async fn list_columns(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<ColumnInfo>> {
        let schema_name = schema.unwrap_or("main");
        let escaped_table = table.replace('"', "\"\"");
        let sql = format!("PRAGMA \"{schema_name}\".table_info(\"{escaped_table}\")");

        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let columns = stmt
            .query_map([], |row| {
                let cid: u32 = row.get(0)?;
                let name: String = row.get(1)?;
                let type_name: String = row.get(2)?;
                let notnull: i32 = row.get(3)?;
                let dflt_value: Option<String> = row.get(4)?;
                let pk: i32 = row.get(5)?;
                Ok(ColumnInfo {
                    name,
                    ordinal_position: cid + 1,
                    type_name,
                    nullable: notnull == 0,
                    default_value: dflt_value,
                    is_primary_key: pk > 0,
                    comment: None,
                })
            })
            .map_err(|e| DbError::MetadataError(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(columns)
    }

    async fn list_indexes(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<IndexInfo>> {
        let schema_name = schema.unwrap_or("main");
        let escaped_table = table.replace('"', "\"\"");
        let list_sql = format!("PRAGMA \"{schema_name}\".index_list(\"{escaped_table}\")");

        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare(&list_sql)
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let raw_indexes: Vec<(String, bool)> = stmt
            .query_map([], |row| {
                let name: String = row.get(1)?;
                let unique: i32 = row.get(2)?;
                Ok((name, unique != 0))
            })
            .map_err(|e| DbError::MetadataError(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let mut indexes = Vec::with_capacity(raw_indexes.len());
        for (idx_name, unique) in raw_indexes {
            let escaped_idx = idx_name.replace('"', "\"\"");
            let info_sql = format!("PRAGMA \"{schema_name}\".index_info(\"{escaped_idx}\")");
            let mut info_stmt = conn
                .prepare(&info_sql)
                .map_err(|e| DbError::MetadataError(e.to_string()))?;
            let cols: Vec<String> = info_stmt
                .query_map([], |row| {
                    let col_name: Option<String> = row.get(2)?;
                    Ok(col_name.unwrap_or_default())
                })
                .map_err(|e| DbError::MetadataError(e.to_string()))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| DbError::MetadataError(e.to_string()))?
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();

            indexes.push(IndexInfo {
                name: idx_name,
                unique,
                columns: cols,
            });
        }

        Ok(indexes)
    }

    async fn list_foreign_keys(
        &self,
        schema: Option<&str>,
        table: &str,
    ) -> DbResult<Vec<ForeignKeyInfo>> {
        let schema_name = schema.unwrap_or("main");
        let escaped_table = table.replace('"', "\"\"");
        let sql = format!("PRAGMA \"{schema_name}\".foreign_key_list(\"{escaped_table}\")");

        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let rows: Vec<(i32, String, String, String)> = stmt
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(2)?, row.get(3)?, row.get(4)?))
            })
            .map_err(|e| DbError::MetadataError(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let mut grouped: Vec<ForeignKeyInfo> = Vec::new();
        for (fk_id, ref_table, from_col, to_col) in rows {
            let fk_name = format!("fk_{table}_{fk_id}");
            if let Some(existing) = grouped.iter_mut().find(|fk| fk.name == fk_name) {
                existing.columns.push(from_col);
                existing.referenced_columns.push(to_col);
            } else {
                grouped.push(ForeignKeyInfo {
                    name: fk_name,
                    columns: vec![from_col],
                    referenced_table: ref_table,
                    referenced_columns: vec![to_col],
                });
            }
        }

        Ok(grouped)
    }

    async fn ping(&self) -> DbResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;
        conn.execute_batch("SELECT 1")
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))
    }

    async fn cancel_query(&self) -> DbResult<()> {
        self.interrupt.interrupt();
        Ok(())
    }
}

fn map_value_ref(val: ValueRef<'_>) -> DbValue {
    match val {
        ValueRef::Null => DbValue::Null,
        ValueRef::Integer(i) => DbValue::Int(i),
        ValueRef::Real(f) => DbValue::Float(f),
        ValueRef::Text(bytes) => DbValue::Text(String::from_utf8_lossy(bytes).into_owned()),
        ValueRef::Blob(bytes) => DbValue::Bytes(bytes.to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::register_builtin_drivers;
    use ferrumdb_core::DriverRegistry;

    #[tokio::test]
    async fn sqlite_execute_query_and_introspect() {
        let mut registry = DriverRegistry::new();
        register_builtin_drivers(&mut registry);

        let ds = registry
            .connect(ConnectionConfig::sqlite_in_memory("test-mem"))
            .await
            .expect("connect sqlite");
        ds.test_connection().await.expect("ping");

        let session = ds.open_session().await.expect("open session");
        session
            .execute("CREATE TABLE items (id INTEGER PRIMARY KEY, label TEXT NOT NULL)")
            .await
            .expect("create table");
        session
            .execute("INSERT INTO items (id, label) VALUES (1, 'alpha'), (2, 'beta')")
            .await
            .expect("insert rows");

        let tables = session.list_tables(None).await.expect("list tables");
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].name, "items");

        let cols = session
            .list_columns(None, "items")
            .await
            .expect("list columns");
        assert_eq!(cols.len(), 2);
        assert!(cols[0].is_primary_key);
        assert!(!cols[1].nullable);

        let rs = session
            .query("SELECT id, label FROM items ORDER BY id", Some(1))
            .await
            .expect("query");
        assert_eq!(rs.row_count(), 1);
        assert!(rs.truncated);
        assert_eq!(rs.rows[0][1], DbValue::Text("alpha".to_string()));

        session
            .execute(
                "CREATE TABLE child (id INTEGER PRIMARY KEY, item_id INTEGER REFERENCES items(id))",
            )
            .await
            .expect("create child");
        session
            .execute("CREATE INDEX idx_child_item ON child(item_id)")
            .await
            .expect("create index");

        let indexes = session
            .list_indexes(None, "child")
            .await
            .expect("list indexes");
        assert_eq!(indexes.len(), 1);
        assert_eq!(indexes[0].name, "idx_child_item");
        assert_eq!(indexes[0].columns, vec!["item_id"]);

        let fks = session
            .list_foreign_keys(None, "child")
            .await
            .expect("list fks");
        assert_eq!(fks.len(), 1);
        assert_eq!(fks[0].referenced_table, "items");
        assert_eq!(fks[0].columns, vec!["item_id"]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sqlite_streams_large_result_via_cursor() {
        let registry = {
            let mut reg = ferrumdb_core::DriverRegistry::new();
            crate::register_builtin_drivers(&mut reg);
            reg
        };
        let ds = registry
            .connect(ConnectionConfig::sqlite_in_memory("cursor-test"))
            .await
            .unwrap();
        let session = ds.open_session().await.unwrap();
        session
            .execute("CREATE TABLE nums (n INTEGER PRIMARY KEY)")
            .await
            .unwrap();
        for start in (0..50).step_by(10) {
            let vals: Vec<String> = (start..start + 10).map(|i| format!("({i})")).collect();
            session
                .execute(&format!("INSERT INTO nums (n) VALUES {}", vals.join(", ")))
                .await
                .unwrap();
        }
        let mut cursor = session
            .open_cursor("SELECT n FROM nums ORDER BY n", 12)
            .await
            .unwrap();
        assert_eq!(cursor.columns().len(), 1);
        let mut total = 0;
        loop {
            let batch = cursor.fetch_next(15).await.unwrap();
            if batch.is_empty() {
                break;
            }
            total += batch.len();
        }
        assert_eq!(total, 50);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sqlite_batch_csv_import_and_streaming_cursor_export_roundtrip() {
        use std::io::Cursor;
        use std::sync::atomic::AtomicBool;

        let registry = {
            let mut reg = ferrumdb_core::DriverRegistry::new();
            crate::register_builtin_drivers(&mut reg);
            reg
        };
        let ds = registry
            .connect(ConnectionConfig::sqlite_in_memory("batch-roundtrip"))
            .await
            .unwrap();
        let session = ds.open_session().await.unwrap();

        let mut csv = String::from("id,name,score\n");
        for i in 1..=25 {
            if i % 5 == 0 {
                csv.push_str(&format!("{i},user_{i},NULL\n"));
            } else {
                csv.push_str(&format!("{i},user_{i},{i}.5\n"));
            }
        }
        let rows = ferrumdb_core::parse_csv_with_delimiter(&csv, ',').unwrap();
        let columns = ferrumdb_core::infer_csv_columns(&rows, true);
        let opts = ferrumdb_core::CsvBatchImportOptions {
            options: ferrumdb_core::CsvImportOptions {
                table_name: "batch_users".to_string(),
                delimiter: ',',
                has_header: true,
                create_table: true,
                columns,
            },
            batch_size: 10,
            null_marker: "NULL".to_string(),
            use_transaction: true,
            stop_on_error: true,
        };
        let cancel = AtomicBool::new(false);
        let report = ferrumdb_core::import_csv_reader_in_batches(
            session.as_ref(),
            Cursor::new(csv.as_bytes()),
            &opts,
            &cancel,
            |_, _| {},
        )
        .await
        .unwrap();
        assert_eq!(report.imported_rows, 25);
        assert_eq!(report.error_rows, 0);
        assert!(!report.cancelled);

        let mut cursor = session
            .open_cursor("SELECT id, name, score FROM batch_users ORDER BY id", 7)
            .await
            .unwrap();
        let mut exported = Vec::new();
        let exported_count = ferrumdb_core::export_cursor_to_writer(
            cursor.as_mut(),
            ferrumdb_core::ExportFormat::Csv,
            "batch_users",
            &ferrumdb_core::CsvExportOptions::default(),
            &mut exported,
            7,
            &cancel,
        )
        .await
        .unwrap();
        assert_eq!(exported_count, 25);
        let exported_str = String::from_utf8(exported).unwrap();
        assert!(exported_str.starts_with("id,name,score\n1,user_1,1.5\n"));
        assert!(exported_str.contains("5,user_5,\n"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn sqlite_to_sqlite_data_transfer_create_truncate_and_upsert() {
        use std::sync::atomic::AtomicBool;

        let registry = {
            let mut reg = ferrumdb_core::DriverRegistry::new();
            crate::register_builtin_drivers(&mut reg);
            reg
        };
        let src_ds = registry
            .connect(ConnectionConfig::sqlite_in_memory("src-db"))
            .await
            .unwrap();
        let dst_ds = registry
            .connect(ConnectionConfig::sqlite_in_memory("dst-db"))
            .await
            .unwrap();
        let src = src_ds.open_session().await.unwrap();
        let dst = dst_ds.open_session().await.unwrap();

        src.execute("CREATE TABLE items (id INTEGER PRIMARY KEY, label TEXT)")
            .await
            .unwrap();
        src.execute("INSERT INTO items VALUES (1, 'one'), (2, 'two'), (3, 'three')")
            .await
            .unwrap();

        let mut plan = ferrumdb_core::DataTransferPlan {
            source_query: "SELECT id, label FROM items ORDER BY id".to_string(),
            target_table: "dst_items".to_string(),
            target_schema: None,
            target_driver: DriverKind::Sqlite,
            mode: ferrumdb_core::TransferMode::CreateAndInsert,
            batch_size: 2,
            use_transaction: true,
            stop_on_error: true,
            columns: vec![
                ferrumdb_core::TransferColumnMapping {
                    source_name: "id".to_string(),
                    target_name: "id".to_string(),
                    target_type: "INTEGER".to_string(),
                    include: true,
                    is_key: true,
                },
                ferrumdb_core::TransferColumnMapping {
                    source_name: "label".to_string(),
                    target_name: "label".to_string(),
                    target_type: "TEXT".to_string(),
                    include: true,
                    is_key: false,
                },
            ],
        };

        let cancel = AtomicBool::new(false);
        let rep1 = ferrumdb_core::execute_data_transfer(
            src.as_ref(),
            dst.as_ref(),
            &plan,
            &cancel,
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(rep1.transferred_rows, 3);
        assert_eq!(rep1.error_rows, 0);

        // Update source and test UpsertMerge
        src.execute("UPDATE items SET label = 'TWO_UPDATED' WHERE id = 2")
            .await
            .unwrap();
        src.execute("INSERT INTO items VALUES (4, 'four')")
            .await
            .unwrap();
        plan.mode = ferrumdb_core::TransferMode::UpsertMerge;
        let rep2 = ferrumdb_core::execute_data_transfer(
            src.as_ref(),
            dst.as_ref(),
            &plan,
            &cancel,
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(rep2.transferred_rows, 4);

        let rs = dst
            .query("SELECT id, label FROM dst_items ORDER BY id", None)
            .await
            .unwrap();
        assert_eq!(rs.row_count(), 4);
        assert_eq!(rs.rows[1][1], DbValue::Text("TWO_UPDATED".to_string()));
        assert_eq!(rs.rows[3][1], DbValue::Text("four".to_string()));
    }

    #[tokio::test]
    async fn sqlite_edge_cases_transactions_cancellation_and_reconnect() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let db_path = std::env::temp_dir().join(format!("ferrumdb_e2e_{nanos}.sqlite"));
        let mut registry = DriverRegistry::new();
        registry.register(Arc::new(SqliteDriverFactory));

        let ds = registry
            .connect(ConnectionConfig::sqlite_file("e2e", db_path.to_string_lossy()))
            .await
            .unwrap();
        let session = ds.open_session().await.unwrap();

        session
            .execute(
                "CREATE TABLE edge_cases (\
                    tenant_id INTEGER NOT NULL,\
                    item_id INTEGER NOT NULL,\
                    note TEXT,\
                    amount REAL,\
                    ts TEXT,\
                    payload BLOB,\
                    PRIMARY KEY (tenant_id, item_id)\
                )",
            )
            .await
            .unwrap();

        // Transactions: rollback vs commit
        session.execute("BEGIN").await.unwrap();
        session
            .execute("INSERT INTO edge_cases VALUES (1, 1, 'temp', 1.5, '2026-12-01T10:00:00Z', X'CAFE')")
            .await
            .unwrap();
        session.execute("ROLLBACK").await.unwrap();
        let after_rb = session
            .query("SELECT COUNT(*) FROM edge_cases", None)
            .await
            .unwrap();
        assert_eq!(after_rb.rows[0][0], DbValue::Int(0));

        session.execute("BEGIN").await.unwrap();
        session
            .execute("INSERT INTO edge_cases VALUES (1, 10, 'ação 🚀', 123.45, '2026-12-01T14:55:00-03:00', X'DEADBEEF')")
            .await
            .unwrap();
        session
            .execute("INSERT INTO edge_cases VALUES (1, 20, NULL, NULL, NULL, NULL)")
            .await
            .unwrap();
        session.execute("COMMIT").await.unwrap();

        // Failure on duplicate composite PK
        let dup_err = session
            .execute("INSERT INTO edge_cases (tenant_id, item_id, note) VALUES (1, 10, 'dup')")
            .await;
        assert!(dup_err.is_err());

        // Reconnect to the same file DB and verify persisted rows
        drop(session);
        drop(ds);
        let ds2 = registry
            .connect(ConnectionConfig::sqlite_file("e2e-reconn", db_path.to_string_lossy()))
            .await
            .unwrap();
        let session2 = ds2.open_session().await.unwrap();
        let rs = session2
            .query("SELECT tenant_id, item_id, note, amount, ts, payload FROM edge_cases ORDER BY item_id", None)
            .await
            .unwrap();
        assert_eq!(rs.row_count(), 2);
        assert_eq!(rs.rows[0][2], DbValue::Text("ação 🚀".to_string()));
        assert_eq!(rs.rows[0][4], DbValue::Text("2026-12-01T14:55:00-03:00".to_string()));
        assert_eq!(rs.rows[0][5], DbValue::Bytes(vec![0xDE, 0xAD, 0xBE, 0xEF]));
        assert_eq!(rs.rows[1][2], DbValue::Null);

        // Cancellation stops cursor export cleanly
        let mut cursor = session2
            .open_cursor("SELECT * FROM edge_cases", 1)
            .await
            .unwrap();
        let cancel = std::sync::atomic::AtomicBool::new(true);
        let mut out = Vec::new();
        let export_res = ferrumdb_core::export_cursor_to_writer(
            cursor.as_mut(),
            ferrumdb_core::ExportFormat::Csv,
            "edge_cases",
            &ferrumdb_core::CsvExportOptions::default(),
            &mut out,
            1,
            &cancel,
        )
        .await;
        assert!(export_res.is_err());

        let _ = std::fs::remove_file(&db_path);
    }
}

use async_trait::async_trait;
use ferrumdb_core::{
    ColumnInfo, ColumnMeta, ConnectionConfig, DataSource, DataType, DbError, DbResult, DbValue,
    DriverFactory, DriverKind, ExecutionStats, ResultSet, SchemaInfo, Session, TableInfo,
};
use rusqlite::{Connection, OpenFlags, types::ValueRef};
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

        let shared_session = Arc::new(SqliteSession {
            conn: Mutex::new(conn),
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
    conn: Mutex<Connection>,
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

    async fn ping(&self) -> DbResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| DbError::Internal("sqlite mutex poisoned".into()))?;
        conn.execute_batch("SELECT 1")
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))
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
    }
}

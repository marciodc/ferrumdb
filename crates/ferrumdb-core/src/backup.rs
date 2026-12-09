use crate::{ColumnInfo, DbError, DbResult, DriverKind, Session, export_sql_inserts};
use std::io::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupScope {
    SchemaAndData,
    SchemaOnly,
    DataOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupReport {
    pub output_path: String,
    pub tables_exported: usize,
    pub rows_exported: usize,
    pub bytes_written: u64,
}

fn quote_ident(driver: &DriverKind, ident: &str) -> String {
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => format!("`{}`", ident.replace('`', "``")),
        _ => format!("\"{}\"", ident.replace('"', "\"\"")),
    }
}

fn quote_table(driver: &DriverKind, schema: Option<&str>, table: &str) -> String {
    match schema.map(str::trim).filter(|s| !s.is_empty() && *s != "main") {
        Some(sch) => format!("{}.{}", quote_ident(driver, sch), quote_ident(driver, table)),
        None => quote_ident(driver, table),
    }
}

fn build_create_table_ddl(driver: &DriverKind, qtbl: &str, cols: &[ColumnInfo]) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(cols.len() + 1);
    let mut pk_cols: Vec<String> = Vec::new();
    for c in cols {
        let mut def = format!("  {} {}", quote_ident(driver, &c.name), c.type_name);
        if !c.nullable {
            def.push_str(" NOT NULL");
        }
        if let Some(dv) = c.default_value.as_deref().filter(|s| !s.trim().is_empty()) {
            def.push_str(&format!(" DEFAULT {dv}"));
        }
        lines.push(def);
        if c.is_primary_key {
            pk_cols.push(quote_ident(driver, &c.name));
        }
    }
    if !pk_cols.is_empty() {
        lines.push(format!("  PRIMARY KEY ({})", pk_cols.join(", ")));
    }
    format!("CREATE TABLE {qtbl} (\n{}\n);", lines.join(",\n"))
}

/// Generates a native SQL backup (`CREATE TABLE` + `INSERT INTO`) for the selected tables.
pub async fn write_sql_backup<W: Write + Send>(
    session: &dyn Session,
    driver: &DriverKind,
    schema: Option<&str>,
    tables: &[String],
    scope: BackupScope,
    writer: &mut W,
) -> DbResult<(usize, usize)> {
    writeln!(
        writer,
        "-- FerrumDB SQL Backup ({})\n-- Tables: {}\n",
        driver.display_name(),
        tables.len()
    )
    .map_err(|e| DbError::QueryError(e.to_string()))?;

    let mut exported_tables = 0usize;
    let mut exported_rows = 0usize;

    for tbl in tables {
        let qtbl = quote_table(driver, schema, tbl);
        writeln!(writer, "-- --------------------------------------------------")
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        writeln!(writer, "-- Table: {qtbl}")
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        if matches!(scope, BackupScope::SchemaAndData | BackupScope::SchemaOnly)
            && let Ok(cols) = session.list_columns(schema, tbl).await
            && !cols.is_empty()
        {
            let ddl = build_create_table_ddl(driver, &qtbl, &cols);
            writeln!(writer, "{ddl}\n")
                .map_err(|e| DbError::QueryError(e.to_string()))?;
        }

        if matches!(scope, BackupScope::SchemaAndData | BackupScope::DataOnly) {
            let select_sql = format!("SELECT * FROM {qtbl}");
            if let Ok(rs) = session.query(&select_sql, Some(50_000)).await
                && !rs.rows.is_empty()
            {
                exported_rows += rs.row_count();
                let inserts = export_sql_inserts(tbl, &rs);
                writeln!(writer, "{inserts}\n")
                    .map_err(|e| DbError::QueryError(e.to_string()))?;
            }
        }
        exported_tables += 1;
    }

    writer
        .flush()
        .map_err(|e| DbError::QueryError(e.to_string()))?;
    Ok((exported_tables, exported_rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnMeta, DataType, DbValue, ExecutionStats, ResultSet, SchemaInfo, TableInfo};
    use async_trait::async_trait;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    struct MockBackupSession;

    #[async_trait]
    impl Session for MockBackupSession {
        async fn query(&self, _sql: &str, _limit: Option<usize>) -> DbResult<ResultSet> {
            Ok(ResultSet {
                columns: vec![
                    ColumnMeta {
                        name: "id".into(),
                        data_type: DataType::Integer,
                        native_type: "int".into(),
                        nullable: false,
                    },
                    ColumnMeta {
                        name: "name".into(),
                        data_type: DataType::Text,
                        native_type: "text".into(),
                        nullable: false,
                    },
                ],
                rows: vec![vec![DbValue::Int(1), DbValue::Text("Ferrum".into())]],
                stats: ExecutionStats::default(),
                truncated: false,
            })
        }

        async fn execute(&self, _sql: &str) -> DbResult<ExecutionStats> {
            Ok(ExecutionStats::default())
        }

        async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>> {
            Ok(Vec::new())
        }

        async fn list_tables(&self, _schema: Option<&str>) -> DbResult<Vec<TableInfo>> {
            Ok(Vec::new())
        }

        async fn list_columns(
            &self,
            _schema: Option<&str>,
            _table: &str,
        ) -> DbResult<Vec<ColumnInfo>> {
            Ok(vec![
                ColumnInfo {
                    name: "id".into(),
                    ordinal_position: 1,
                    type_name: "INTEGER".into(),
                    nullable: false,
                    default_value: None,
                    is_primary_key: true,
                    comment: None,
                },
                ColumnInfo {
                    name: "name".into(),
                    ordinal_position: 2,
                    type_name: "TEXT".into(),
                    nullable: false,
                    default_value: None,
                    is_primary_key: false,
                    comment: None,
                },
            ])
        }

        async fn ping(&self) -> DbResult<()> {
            Ok(())
        }
    }

    fn block_on_ready<F: Future>(fut: F) -> F::Output {
        fn noop(_: *const ()) {}
        fn clone_waker(p: *const ()) -> RawWaker {
            RawWaker::new(p, &VTABLE)
        }
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone_waker, noop, noop, noop);
        let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
        let mut cx = Context::from_waker(&waker);
        let mut fut = Box::pin(fut);
        match Pin::as_mut(&mut fut).poll(&mut cx) {
            Poll::Ready(val) => val,
            Poll::Pending => panic!("MockBackupSession future should resolve immediately"),
        }
    }

    #[test]
    fn writes_schema_and_data_backup() {
        let session = MockBackupSession;
        let mut buf = Vec::new();
        let (tables, rows) = block_on_ready(write_sql_backup(
            &session,
            &DriverKind::PostgreSql,
            Some("public"),
            &["users".to_string()],
            BackupScope::SchemaAndData,
            &mut buf,
        ))
        .unwrap();
        assert_eq!(tables, 1);
        assert_eq!(rows, 1);
        let out = String::from_utf8(buf).unwrap();
        assert!(out.contains("CREATE TABLE \"public\".\"users\""));
        assert!(out.contains("PRIMARY KEY (\"id\")"));
        assert!(out.contains("INSERT INTO \"users\""));
        assert!(out.contains("'Ferrum'"));
    }
}

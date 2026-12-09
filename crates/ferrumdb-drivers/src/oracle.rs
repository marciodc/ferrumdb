use async_trait::async_trait;
use ferrumdb_core::{
    ColumnInfo, ColumnMeta, ConnectionConfig, DataSource, DataType, DbError, DbResult, DbValue,
    DriverFactory, DriverKind, ExecutionStats, ForeignKeyInfo, IndexInfo, ResultSet, SchemaInfo,
    Session, SslMode, TableInfo,
};
use oracle_rs::{Config as OracleConfig, Connection as OracleConnection, OracleType, Value};
use std::sync::Arc;
use std::time::Instant;

pub struct OracleDriverFactory;

#[async_trait]
impl DriverFactory for OracleDriverFactory {
    fn kind(&self) -> DriverKind {
        DriverKind::Oracle
    }

    async fn connect(&self, config: ConnectionConfig) -> DbResult<Arc<dyn DataSource>> {
        let ora_cfg = build_oracle_config(&config)?;
        let conn = crate::with_connect_timeout(async {
            OracleConnection::connect_with_config(ora_cfg)
                .await
                .map_err(|e| DbError::ConnectionFailed(e.to_string()))
        })
        .await?;
        let default_schema = config
            .username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase());
        Ok(Arc::new(OracleDataSource {
            config,
            conn: Arc::new(conn),
            default_schema,
        }))
    }
}

pub fn build_oracle_config(cfg: &ConnectionConfig) -> DbResult<OracleConfig> {
    let service_name = cfg
        .database
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            DbError::InvalidConfig("Oracle connection requires a Service Name / SID".to_string())
        })?;
    let host = cfg
        .host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("localhost");
    let port = cfg.port.unwrap_or(1521);
    let user = cfg.username.as_deref().unwrap_or("");
    let password = cfg.password.as_deref().unwrap_or("");

    let mut ora_cfg = OracleConfig::new(host, port, service_name, user, password);
    if matches!(
        cfg.ssl_mode,
        SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull
    ) {
        ora_cfg = ora_cfg
            .with_tls()
            .map_err(|e| DbError::ConnectionFailed(format!("Oracle TLS init failed: {e}")))?;
    }
    Ok(ora_cfg)
}

pub struct OracleDataSource {
    config: ConnectionConfig,
    conn: Arc<OracleConnection>,
    default_schema: Option<String>,
}

#[async_trait]
impl DataSource for OracleDataSource {
    fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    async fn open_session(&self) -> DbResult<Arc<dyn Session>> {
        Ok(Arc::new(OracleSession {
            conn: Arc::clone(&self.conn),
            default_schema: self.default_schema.clone(),
        }))
    }
}

pub struct OracleSession {
    conn: Arc<OracleConnection>,
    default_schema: Option<String>,
}

impl OracleSession {
    fn resolve_owner(&self, schema: Option<&str>) -> String {
        schema
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_uppercase())
            .or_else(|| self.default_schema.clone())
            .unwrap_or_else(|| "USER".to_string())
    }
}

#[async_trait]
impl Session for OracleSession {
    async fn query(&self, sql: &str, limit: Option<usize>) -> DbResult<ResultSet> {
        let start = Instant::now();
        let trimmed = sql.trim().trim_end_matches(';');
        let result = self
            .conn
            .query(trimmed, &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        let columns: Vec<ColumnMeta> = result
            .columns
            .iter()
            .map(|c| ColumnMeta {
                name: c.name.clone(),
                data_type: map_oracle_type(c.oracle_type, c.precision, c.scale),
                native_type: format!("{:?}", c.oracle_type),
                nullable: c.nullable,
            })
            .collect();

        let total_returned = result.rows.len();
        let truncated = match limit {
            Some(lim) => result.has_more_rows || total_returned > lim,
            None => result.has_more_rows,
        };
        let take_count = limit.map_or(total_returned, |lim| total_returned.min(lim));

        let mut rows = Vec::with_capacity(take_count);
        for row in result.rows.iter().take(take_count) {
            let mut vals = Vec::with_capacity(columns.len());
            for (idx, col) in result.columns.iter().enumerate() {
                let v = row.get(idx).unwrap_or(&Value::Null);
                vals.push(decode_oracle_value(v, col.oracle_type));
            }
            rows.push(vals);
        }

        let row_count = rows.len() as u64;
        Ok(ResultSet {
            columns,
            rows,
            stats: ExecutionStats {
                rows_affected: row_count,
                elapsed_ms: start.elapsed().as_millis() as u64,
            },
            truncated,
        })
    }

    async fn execute(&self, sql: &str) -> DbResult<ExecutionStats> {
        let start = Instant::now();
        let trimmed = sql.trim().trim_end_matches(';');
        let upper = trimmed.to_ascii_uppercase();
        if upper == "COMMIT" {
            self.conn
                .commit()
                .await
                .map_err(|e| DbError::QueryError(e.to_string()))?;
            return Ok(ExecutionStats {
                rows_affected: 0,
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }
        if upper == "ROLLBACK" {
            self.conn
                .rollback()
                .await
                .map_err(|e| DbError::QueryError(e.to_string()))?;
            return Ok(ExecutionStats {
                rows_affected: 0,
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }

        let res = self
            .conn
            .execute(trimmed, &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        Ok(ExecutionStats {
            rows_affected: res.rows_affected,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>> {
        let res = self
            .conn
            .query("SELECT username FROM all_users ORDER BY username", &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        let mut schemas = Vec::with_capacity(res.rows.len());
        for row in &res.rows {
            if let Some(name) = row.get_string(0) {
                schemas.push(SchemaInfo {
                    name: name.to_string(),
                    catalog: None,
                });
            }
        }
        Ok(schemas)
    }

    async fn list_tables(&self, schema: Option<&str>) -> DbResult<Vec<TableInfo>> {
        let owner = self.resolve_owner(schema);
        let owner_expr = if owner == "USER" {
            "USER".to_string()
        } else {
            format!("'{}'", owner.replace('\'', "''"))
        };
        let sql = format!(
            "SELECT owner, table_name, 'TABLE' AS obj_type, num_rows FROM all_tables WHERE owner = {owner_expr} \
             UNION ALL \
             SELECT owner, view_name, 'VIEW' AS obj_type, NULL AS num_rows FROM all_views WHERE owner = {owner_expr} \
             ORDER BY table_name"
        );
        let res = self
            .conn
            .query(&sql, &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        let mut tables = Vec::with_capacity(res.rows.len());
        for row in &res.rows {
            let tbl_schema = row.get_string(0).map(str::to_string);
            let name = row.get_string(1).unwrap_or_default().to_string();
            let obj_type = row.get_string(2).unwrap_or("TABLE");
            let row_estimate = row.get_i64(3).map(|n| n.max(0) as u64);
            if !name.is_empty() {
                tables.push(TableInfo {
                    name,
                    schema: tbl_schema,
                    is_view: obj_type.eq_ignore_ascii_case("VIEW"),
                    row_estimate,
                    size_bytes: None,
                    comment: None,
                });
            }
        }
        Ok(tables)
    }

    async fn list_columns(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<ColumnInfo>> {
        let owner = self.resolve_owner(schema);
        let owner_expr = if owner == "USER" {
            "USER".to_string()
        } else {
            format!("'{}'", owner.replace('\'', "''"))
        };
        let tbl_esc = table.replace('\'', "''");
        let sql = format!(
            "SELECT c.column_name, c.data_type, c.nullable, c.data_default, \
             CASE WHEN EXISTS ( \
               SELECT 1 FROM all_constraints ac \
               JOIN all_cons_columns acc ON ac.owner = acc.owner AND ac.constraint_name = acc.constraint_name \
               WHERE ac.constraint_type = 'P' AND ac.owner = c.owner AND ac.table_name = c.table_name AND acc.column_name = c.column_name \
             ) THEN 1 ELSE 0 END AS is_pk, \
             c.data_precision, c.data_scale, c.data_length, c.column_id \
             FROM all_tab_columns c \
             WHERE c.owner = {owner_expr} AND UPPER(c.table_name) = UPPER('{tbl_esc}') \
             ORDER BY c.column_id"
        );
        let res = self
            .conn
            .query(&sql, &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        let mut cols = Vec::with_capacity(res.rows.len());
        for (idx, row) in res.rows.iter().enumerate() {
            let name = row.get_string(0).unwrap_or_default().to_string();
            let base_type = row.get_string(1).unwrap_or("VARCHAR2");
            let prec = row.get_i64(5);
            let scale = row.get_i64(6);
            let len = row.get_i64(7);
            let ordinal_position = row
                .get_i64(8)
                .map(|n| n.max(1) as u32)
                .unwrap_or((idx + 1) as u32);
            let type_name = match (base_type, prec, scale, len) {
                ("NUMBER", Some(p), Some(s), _) if s > 0 => format!("NUMBER({p},{s})"),
                ("NUMBER", Some(p), _, _) => format!("NUMBER({p})"),
                ("VARCHAR2" | "NVARCHAR2" | "CHAR" | "NCHAR" | "RAW", _, _, Some(l)) => {
                    format!("{base_type}({l})")
                }
                _ => base_type.to_string(),
            };
            let nullable = row.get_string(2).unwrap_or("Y") == "Y";
            let default_value = row
                .get_string(3)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let is_primary_key = row.get_i64(4).unwrap_or(0) == 1;
            cols.push(ColumnInfo {
                name,
                ordinal_position,
                type_name,
                nullable,
                default_value,
                is_primary_key,
                comment: None,
            });
        }
        Ok(cols)
    }

    async fn list_indexes(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<IndexInfo>> {
        let owner = self.resolve_owner(schema);
        let owner_expr = if owner == "USER" {
            "USER".to_string()
        } else {
            format!("'{}'", owner.replace('\'', "''"))
        };
        let tbl_esc = table.replace('\'', "''");
        let sql = format!(
            "SELECT i.index_name, i.uniqueness, ic.column_name \
             FROM all_indexes i \
             JOIN all_ind_columns ic ON i.owner = ic.index_owner AND i.index_name = ic.index_name \
             WHERE i.table_owner = {owner_expr} AND UPPER(i.table_name) = UPPER('{tbl_esc}') \
             ORDER BY i.index_name, ic.column_position"
        );
        let res = self
            .conn
            .query(&sql, &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        let mut indexes: Vec<IndexInfo> = Vec::new();
        for row in &res.rows {
            let name = row.get_string(0).unwrap_or_default().to_string();
            let unique = row.get_string(1).unwrap_or("NONUNIQUE") == "UNIQUE";
            let col = row.get_string(2).unwrap_or_default().to_string();
            if let Some(existing) = indexes.iter_mut().find(|i| i.name == name) {
                if !col.is_empty() {
                    existing.columns.push(col);
                }
            } else if !name.is_empty() {
                indexes.push(IndexInfo {
                    name,
                    columns: if col.is_empty() { vec![] } else { vec![col] },
                    unique,
                });
            }
        }
        Ok(indexes)
    }

    async fn list_foreign_keys(
        &self,
        schema: Option<&str>,
        table: &str,
    ) -> DbResult<Vec<ForeignKeyInfo>> {
        let owner = self.resolve_owner(schema);
        let owner_expr = if owner == "USER" {
            "USER".to_string()
        } else {
            format!("'{}'", owner.replace('\'', "''"))
        };
        let tbl_esc = table.replace('\'', "''");
        let sql = format!(
            "SELECT ac.constraint_name, acc.column_name, rc.table_name, rcc.column_name \
             FROM all_constraints ac \
             JOIN all_cons_columns acc ON ac.owner = acc.owner AND ac.constraint_name = acc.constraint_name \
             JOIN all_constraints rc ON ac.r_owner = rc.owner AND ac.r_constraint_name = rc.constraint_name \
             JOIN all_cons_columns rcc ON rc.owner = rcc.owner AND rc.constraint_name = rcc.constraint_name AND acc.position = rcc.position \
             WHERE ac.constraint_type = 'R' AND ac.owner = {owner_expr} AND UPPER(ac.table_name) = UPPER('{tbl_esc}') \
             ORDER BY ac.constraint_name, acc.position"
        );
        let res = self
            .conn
            .query(&sql, &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        let mut fks: Vec<ForeignKeyInfo> = Vec::new();
        for row in &res.rows {
            let name = row.get_string(0).unwrap_or_default().to_string();
            let col = row.get_string(1).unwrap_or_default().to_string();
            let ref_table = row.get_string(2).unwrap_or_default().to_string();
            let ref_col = row.get_string(3).unwrap_or_default().to_string();
            if let Some(existing) = fks.iter_mut().find(|f| f.name == name) {
                if !col.is_empty() {
                    existing.columns.push(col);
                }
                if !ref_col.is_empty() {
                    existing.referenced_columns.push(ref_col);
                }
            } else if !name.is_empty() {
                fks.push(ForeignKeyInfo {
                    name,
                    columns: if col.is_empty() { vec![] } else { vec![col] },
                    referenced_table: ref_table,
                    referenced_columns: if ref_col.is_empty() {
                        vec![]
                    } else {
                        vec![ref_col]
                    },
                });
            }
        }
        Ok(fks)
    }

    async fn ping(&self) -> DbResult<()> {
        self.conn
            .ping()
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))
    }
}

pub fn map_oracle_type(oracle_type: OracleType, precision: i16, scale: i16) -> DataType {
    match oracle_type {
        OracleType::Boolean => DataType::Boolean,
        OracleType::BinaryInteger => DataType::Integer,
        OracleType::Number => {
            if scale == 0 && precision > 0 && precision <= 18 {
                DataType::Integer
            } else if scale > 0 {
                DataType::Decimal
            } else {
                DataType::Float
            }
        }
        OracleType::BinaryFloat | OracleType::BinaryDouble => DataType::Float,
        OracleType::Date => DataType::Date,
        OracleType::Timestamp | OracleType::TimestampTz | OracleType::TimestampLtz => {
            DataType::Timestamp
        }
        OracleType::Raw | OracleType::LongRaw | OracleType::Blob | OracleType::Bfile => {
            DataType::Blob
        }
        OracleType::Json => DataType::Json,
        OracleType::Varchar
        | OracleType::Char
        | OracleType::Long
        | OracleType::Clob
        | OracleType::Rowid => DataType::Text,
        _ => DataType::Custom(format!("{oracle_type:?}")),
    }
}

pub fn decode_oracle_value(val: &Value, oracle_type: OracleType) -> DbValue {
    match val {
        Value::Null => DbValue::Null,
        Value::Boolean(b) => DbValue::Bool(*b),
        Value::Integer(i) => DbValue::Int(*i),
        Value::Float(f) => DbValue::Float(*f),
        Value::Number(n) => {
            if let Ok(i) = n.as_str().parse::<i64>() {
                DbValue::Int(i)
            } else {
                DbValue::Decimal(n.as_str().to_string())
            }
        }
        Value::String(s) => DbValue::Text(s.clone()),
        Value::Bytes(b) => DbValue::Bytes(b.clone()),
        Value::Date(d) => DbValue::Date(format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            d.year, d.month, d.day, d.hour, d.minute, d.second
        )),
        Value::Timestamp(ts) => {
            let mut s = format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:06}",
                ts.year, ts.month, ts.day, ts.hour, ts.minute, ts.second, ts.microsecond
            );
            if ts.has_timezone() {
                s.push_str(&format!(" {:+03}:{:02}", ts.tz_hour_offset, ts.tz_minute_offset));
            }
            DbValue::Timestamp(s)
        }
        Value::RowId(r) => DbValue::Text(r.to_string().unwrap_or_default()),
        Value::Json(j) => DbValue::Json(j.clone()),
        Value::Lob(lob) => match lob {
            oracle_rs::LobValue::Null => DbValue::Null,
            oracle_rs::LobValue::Empty => DbValue::Text(String::new()),
            oracle_rs::LobValue::Inline(data) => {
                if matches!(oracle_type, OracleType::Clob) {
                    DbValue::Text(String::from_utf8_lossy(data).into_owned())
                } else {
                    DbValue::Bytes(data.to_vec())
                }
            }
            oracle_rs::LobValue::Locator(loc) => DbValue::Raw {
                type_name: format!("{oracle_type:?}"),
                value: format!("<LOB: {} bytes>", loc.size()),
            },
        },
        other => DbValue::Raw {
            type_name: format!("{oracle_type:?}"),
            value: other.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_oracle_config_from_connection_config() {
        let cfg = ConnectionConfig::oracle(
            "Prod Ora",
            "ora.internal",
            1521,
            "FREEPDB1",
            "hr",
            Some("secret".into()),
        );
        let built = build_oracle_config(&cfg).unwrap();
        assert_eq!(built.host, "ora.internal");
        assert_eq!(built.port, 1521);
        assert_eq!(built.username, "hr");
    }

    #[test]
    fn rejects_missing_oracle_service_name() {
        let mut cfg = ConnectionConfig::oracle("Ora", "localhost", 1521, "", "system", None);
        cfg.database = None;
        let err = build_oracle_config(&cfg).err().unwrap();
        assert!(err.to_string().contains("Service Name"));
    }

    #[test]
    fn decodes_oracle_values_to_db_value() {
        assert_eq!(
            decode_oracle_value(&Value::Null, OracleType::Varchar),
            DbValue::Null
        );
        assert_eq!(
            decode_oracle_value(&Value::Integer(42), OracleType::Number),
            DbValue::Int(42)
        );
        assert_eq!(
            decode_oracle_value(&Value::String("Alice".into()), OracleType::Varchar),
            DbValue::Text("Alice".into())
        );
        assert_eq!(
            map_oracle_type(OracleType::Number, 10, 0),
            DataType::Integer
        );
        assert_eq!(
            map_oracle_type(OracleType::Number, 10, 2),
            DataType::Decimal
        );
    }
}

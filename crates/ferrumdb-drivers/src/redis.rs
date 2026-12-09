use async_trait::async_trait;
use ferrumdb_core::{
    ColumnInfo, ColumnMeta, ConnectionConfig, DataSource, DataType, DbError, DbResult, DbValue,
    DriverFactory, DriverKind, ExecutionStats, ResultSet, SchemaInfo, Session, SslMode, TableInfo,
};
use redis::aio::MultiplexedConnection;
use std::sync::Arc;
use std::time::Instant;

pub struct RedisDriverFactory;

#[async_trait]
impl DriverFactory for RedisDriverFactory {
    fn kind(&self) -> DriverKind {
        DriverKind::Redis
    }

    async fn connect(&self, config: ConnectionConfig) -> DbResult<Arc<dyn DataSource>> {
        let url = build_redis_url(&config)?;
        let client = redis::Client::open(url)
            .map_err(|e| DbError::ConnectionFailed(format!("Invalid Redis URL: {e}")))?;
        let conn = crate::with_connect_timeout(async {
            let mut conn = client
                .get_multiplexed_async_connection()
                .await
                .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
            let _: String = redis::cmd("PING")
                .query_async(&mut conn)
                .await
                .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
            Ok(conn)
        })
        .await?;
        let default_db = parse_db_index(config.database.as_deref());
        Ok(Arc::new(RedisDataSource {
            config,
            conn,
            default_db,
        }))
    }
}

pub fn build_redis_url(cfg: &ConnectionConfig) -> DbResult<String> {
    let host = cfg
        .host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("localhost");
    let port = cfg.port.unwrap_or(6379);
    let scheme = match cfg.ssl_mode {
        SslMode::Disable | SslMode::Prefer => "redis",
        SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull => "rediss",
    };
    let db_idx = parse_db_index(cfg.database.as_deref());

    let user = cfg
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let pass = cfg.password.as_deref().filter(|s| !s.is_empty());

    let auth = match (user, pass) {
        (Some(u), Some(p)) => format!("{u}:{p}@"),
        (None, Some(p)) => format!(":{p}@"),
        (Some(u), None) => format!("{u}@"),
        (None, None) => String::new(),
    };

    Ok(format!("{scheme}://{auth}{host}:{port}/{db_idx}"))
}

fn parse_db_index(raw: Option<&str>) -> u32 {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return 0;
    };
    let stripped = s.strip_prefix("db").or_else(|| s.strip_prefix("DB")).unwrap_or(s);
    stripped.parse::<u32>().unwrap_or(0)
}

pub struct RedisDataSource {
    config: ConnectionConfig,
    conn: MultiplexedConnection,
    default_db: u32,
}

#[async_trait]
impl DataSource for RedisDataSource {
    fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    async fn open_session(&self) -> DbResult<Arc<dyn Session>> {
        Ok(Arc::new(RedisSession {
            conn: self.conn.clone(),
            default_db: self.default_db,
        }))
    }
}

pub struct RedisSession {
    conn: MultiplexedConnection,
    default_db: u32,
}

impl RedisSession {
    async fn select_db_if_needed(&self, conn: &mut MultiplexedConnection, schema: Option<&str>) -> DbResult<()> {
        let db = match schema {
            Some(s) => parse_db_index(Some(s)),
            None => self.default_db,
        };
        let _: () = redis::cmd("SELECT")
            .arg(db)
            .query_async(conn)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        Ok(())
    }

    async fn inspect_key(
        &self,
        conn: &mut MultiplexedConnection,
        schema: Option<&str>,
        key: &str,
        limit: Option<usize>,
        start: Instant,
    ) -> DbResult<ResultSet> {
        self.select_db_if_needed(conn, schema).await?;
        let key_type: String = redis::cmd("TYPE")
            .arg(key)
            .query_async(conn)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        let ttl: i64 = redis::cmd("TTL")
            .arg(key)
            .query_async(conn)
            .await
            .unwrap_or(-1);

        let columns = vec![
            ColumnMeta {
                name: "key".to_string(),
                data_type: DataType::Text,
                native_type: "string".to_string(),
                nullable: false,
            },
            ColumnMeta {
                name: "type".to_string(),
                data_type: DataType::Text,
                native_type: "string".to_string(),
                nullable: false,
            },
            ColumnMeta {
                name: "ttl".to_string(),
                data_type: DataType::Integer,
                native_type: "integer".to_string(),
                nullable: false,
            },
            ColumnMeta {
                name: "field".to_string(),
                data_type: DataType::Text,
                native_type: "string".to_string(),
                nullable: true,
            },
            ColumnMeta {
                name: "value".to_string(),
                data_type: DataType::Text,
                native_type: key_type.clone(),
                nullable: true,
            },
        ];

        let mut rows: Vec<Vec<DbValue>> = Vec::new();
        let max_items = limit.unwrap_or(100) as isize;

        match key_type.as_str() {
            "string" => {
                let val: Option<String> = redis::cmd("GET")
                    .arg(key)
                    .query_async(conn)
                    .await
                    .map_err(|e| DbError::QueryError(e.to_string()))?;
                rows.push(vec![
                    DbValue::Text(key.to_string()),
                    DbValue::Text(key_type),
                    DbValue::Int(ttl),
                    DbValue::Null,
                    val.map(DbValue::Text).unwrap_or(DbValue::Null),
                ]);
            }
            "hash" => {
                let pairs: Vec<(String, String)> = redis::cmd("HGETALL")
                    .arg(key)
                    .query_async(conn)
                    .await
                    .map_err(|e| DbError::QueryError(e.to_string()))?;
                for (field, val) in pairs.into_iter().take(max_items.max(1) as usize) {
                    rows.push(vec![
                        DbValue::Text(key.to_string()),
                        DbValue::Text(key_type.clone()),
                        DbValue::Int(ttl),
                        DbValue::Text(field),
                        DbValue::Text(val),
                    ]);
                }
            }
            "list" => {
                let items: Vec<String> = redis::cmd("LRANGE")
                    .arg(key)
                    .arg(0)
                    .arg((max_items - 1).max(0))
                    .query_async(conn)
                    .await
                    .map_err(|e| DbError::QueryError(e.to_string()))?;
                for (idx, val) in items.into_iter().enumerate() {
                    rows.push(vec![
                        DbValue::Text(key.to_string()),
                        DbValue::Text(key_type.clone()),
                        DbValue::Int(ttl),
                        DbValue::Text(idx.to_string()),
                        DbValue::Text(val),
                    ]);
                }
            }
            "set" => {
                let members: Vec<String> = redis::cmd("SMEMBERS")
                    .arg(key)
                    .query_async(conn)
                    .await
                    .map_err(|e| DbError::QueryError(e.to_string()))?;
                for (idx, val) in members.into_iter().take(max_items.max(1) as usize).enumerate() {
                    rows.push(vec![
                        DbValue::Text(key.to_string()),
                        DbValue::Text(key_type.clone()),
                        DbValue::Int(ttl),
                        DbValue::Text(idx.to_string()),
                        DbValue::Text(val),
                    ]);
                }
            }
            "zset" => {
                let items: Vec<(String, f64)> = redis::cmd("ZRANGE")
                    .arg(key)
                    .arg(0)
                    .arg((max_items - 1).max(0))
                    .arg("WITHSCORES")
                    .query_async(conn)
                    .await
                    .map_err(|e| DbError::QueryError(e.to_string()))?;
                for (member, score) in items {
                    rows.push(vec![
                        DbValue::Text(key.to_string()),
                        DbValue::Text(key_type.clone()),
                        DbValue::Int(ttl),
                        DbValue::Text(format!("score={score}")),
                        DbValue::Text(member),
                    ]);
                }
            }
            _ => {
                rows.push(vec![
                    DbValue::Text(key.to_string()),
                    DbValue::Text(key_type),
                    DbValue::Int(ttl),
                    DbValue::Null,
                    DbValue::Null,
                ]);
            }
        }

        let row_count = rows.len() as u64;
        Ok(ResultSet {
            columns,
            rows,
            stats: ExecutionStats {
                rows_affected: row_count,
                elapsed_ms: start.elapsed().as_millis() as u64,
            },
            truncated: false,
        })
    }
}

#[async_trait]
impl Session for RedisSession {
    async fn query(&self, sql: &str, limit: Option<usize>) -> DbResult<ResultSet> {
        let start = Instant::now();
        let mut conn = self.conn.clone();

        if let Some((schema_opt, key)) = parse_select_key_from_sql(sql) {
            return self
                .inspect_key(&mut conn, schema_opt.as_deref(), &key, limit, start)
                .await;
        }

        let tokens = split_redis_command(sql);
        if tokens.is_empty() {
            return Ok(ResultSet::default());
        }
        self.select_db_if_needed(&mut conn, None).await?;

        let mut cmd = redis::cmd(&tokens[0]);
        for arg in &tokens[1..] {
            cmd.arg(arg);
        }
        let val: redis::Value = cmd
            .query_async(&mut conn)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        Ok(redis_value_to_result_set(
            val,
            limit,
            start.elapsed().as_millis() as u64,
        ))
    }

    async fn execute(&self, sql: &str) -> DbResult<ExecutionStats> {
        let start = Instant::now();
        let mut conn = self.conn.clone();
        let tokens = split_redis_command(sql);
        if tokens.is_empty() {
            return Ok(ExecutionStats::default());
        }
        self.select_db_if_needed(&mut conn, None).await?;
        let mut cmd = redis::cmd(&tokens[0]);
        for arg in &tokens[1..] {
            cmd.arg(arg);
        }
        let val: redis::Value = cmd
            .query_async(&mut conn)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        let rows_affected = match val {
            redis::Value::Int(n) => n.max(0) as u64,
            redis::Value::Okay => 1,
            _ => 0,
        };
        Ok(ExecutionStats {
            rows_affected,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>> {
        let mut indices: Vec<u32> = Vec::with_capacity(16);
        indices.push(self.default_db);
        for i in 0..16 {
            if i != self.default_db {
                indices.push(i);
            }
        }
        Ok(indices
            .into_iter()
            .map(|i| SchemaInfo {
                name: format!("db{i}"),
                catalog: None,
            })
            .collect())
    }

    async fn list_tables(&self, schema: Option<&str>) -> DbResult<Vec<TableInfo>> {
        let mut conn = self.conn.clone();
        self.select_db_if_needed(&mut conn, schema).await?;
        let mut cursor: u64 = 0;
        let mut keys: Vec<String> = Vec::new();
        for _ in 0..50 {
            let (next_cursor, batch): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg("*")
                .arg("COUNT")
                .arg(200)
                .query_async(&mut conn)
                .await
                .map_err(|e| DbError::QueryError(e.to_string()))?;
            for k in batch {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
            cursor = next_cursor;
            if cursor == 0 || keys.len() >= 1000 {
                break;
            }
        }
        let schema_name = schema
            .map(str::to_string)
            .unwrap_or_else(|| format!("db{}", self.default_db));
        keys.sort();
        Ok(keys
            .into_iter()
            .map(|name| TableInfo {
                name,
                schema: Some(schema_name.clone()),
                is_view: false,
                row_estimate: None,
                size_bytes: None,
                comment: None,
            })
            .collect())
    }

    async fn list_columns(&self, _schema: Option<&str>, _table: &str) -> DbResult<Vec<ColumnInfo>> {
        Ok(vec![
            ColumnInfo {
                name: "key".to_string(),
                ordinal_position: 1,
                type_name: "string".to_string(),
                nullable: false,
                default_value: None,
                is_primary_key: true,
                comment: None,
            },
            ColumnInfo {
                name: "type".to_string(),
                ordinal_position: 2,
                type_name: "string".to_string(),
                nullable: false,
                default_value: None,
                is_primary_key: false,
                comment: None,
            },
            ColumnInfo {
                name: "ttl".to_string(),
                ordinal_position: 3,
                type_name: "integer".to_string(),
                nullable: false,
                default_value: None,
                is_primary_key: false,
                comment: None,
            },
            ColumnInfo {
                name: "value".to_string(),
                ordinal_position: 4,
                type_name: "text".to_string(),
                nullable: true,
                default_value: None,
                is_primary_key: false,
                comment: None,
            },
        ])
    }

    async fn ping(&self) -> DbResult<()> {
        let mut conn = self.conn.clone();
        let _: String = redis::cmd("PING")
            .query_async(&mut conn)
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
        Ok(())
    }
}

fn parse_select_key_from_sql(sql: &str) -> Option<(Option<String>, String)> {
    let trimmed = sql.trim().trim_end_matches(';');
    let upper = trimmed.to_ascii_uppercase();
    if !upper.starts_with("SELECT * FROM ") {
        return None;
    }
    let after_from = trimmed["SELECT * FROM ".len()..].trim();
    let target = after_from
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim();
    if target.is_empty() {
        return None;
    }
    if let Some((left, right)) = target.split_once('.') {
        Some((
            Some(left.trim_matches('"').to_string()),
            right.trim_matches('"').to_string(),
        ))
    } else {
        Some((None, target.trim_matches('"').to_string()))
    }
}

pub fn split_redis_command(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in input.trim().chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        match quote {
            Some(q) if ch == q => {
                quote = None;
            }
            Some(_) => cur.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
            }
            None if ch.is_whitespace() => {
                if !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args
}

pub fn redis_value_to_result_set(
    val: redis::Value,
    limit: Option<usize>,
    elapsed_ms: u64,
) -> ResultSet {
    let columns = vec![ColumnMeta {
        name: "result".to_string(),
        data_type: DataType::Text,
        native_type: "redis".to_string(),
        nullable: true,
    }];

    let mut rows: Vec<Vec<DbValue>> = match val {
        redis::Value::Nil => vec![vec![DbValue::Null]],
        redis::Value::Int(i) => vec![vec![DbValue::Int(i)]],
        redis::Value::Double(f) => vec![vec![DbValue::Float(f)]],
        redis::Value::Boolean(b) => vec![vec![DbValue::Bool(b)]],
        redis::Value::Okay => vec![vec![DbValue::Text("OK".to_string())]],
        redis::Value::SimpleString(s) => vec![vec![DbValue::Text(s)]],
        redis::Value::BulkString(bytes) => {
            let s = String::from_utf8_lossy(&bytes).into_owned();
            if s.contains('\n') {
                s.lines().map(|l| vec![DbValue::Text(l.to_string())]).collect()
            } else {
                vec![vec![DbValue::Text(s)]]
            }
        }
        redis::Value::Array(items) | redis::Value::Set(items) => items
            .into_iter()
            .map(|item| vec![redis_scalar_to_db_value(item)])
            .collect(),
        redis::Value::Map(pairs) => {
            let cols = vec![
                ColumnMeta {
                    name: "field".to_string(),
                    data_type: DataType::Text,
                    native_type: "redis".to_string(),
                    nullable: false,
                },
                ColumnMeta {
                    name: "value".to_string(),
                    data_type: DataType::Text,
                    native_type: "redis".to_string(),
                    nullable: true,
                },
            ];
            let total = pairs.len();
            let take_n = limit.map_or(total, |l| total.min(l));
            let map_rows: Vec<Vec<DbValue>> = pairs
                .into_iter()
                .take(take_n)
                .map(|(k, v)| vec![redis_scalar_to_db_value(k), redis_scalar_to_db_value(v)])
                .collect();
            let count = map_rows.len() as u64;
            return ResultSet {
                columns: cols,
                rows: map_rows,
                stats: ExecutionStats {
                    rows_affected: count,
                    elapsed_ms,
                },
                truncated: limit.is_some_and(|l| total > l),
            };
        }
        other => vec![vec![DbValue::Text(format!("{other:?}"))]],
    };

    let total = rows.len();
    let truncated = limit.is_some_and(|l| total > l);
    if let Some(l) = limit {
        rows.truncate(l);
    }
    let count = rows.len() as u64;
    ResultSet {
        columns,
        rows,
        stats: ExecutionStats {
            rows_affected: count,
            elapsed_ms,
        },
        truncated,
    }
}

fn redis_scalar_to_db_value(val: redis::Value) -> DbValue {
    match val {
        redis::Value::Nil => DbValue::Null,
        redis::Value::Int(i) => DbValue::Int(i),
        redis::Value::Double(f) => DbValue::Float(f),
        redis::Value::Boolean(b) => DbValue::Bool(b),
        redis::Value::Okay => DbValue::Text("OK".to_string()),
        redis::Value::SimpleString(s) => DbValue::Text(s),
        redis::Value::BulkString(b) => DbValue::Text(String::from_utf8_lossy(&b).into_owned()),
        other => DbValue::Text(format!("{other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_redis_url_from_connection_config() {
        let cfg = ConnectionConfig::redis(
            "Local Redis",
            "redis.internal",
            6379,
            "db2",
            Some("default".into()),
            Some("s3cr3t".into()),
        );
        let url = build_redis_url(&cfg).unwrap();
        assert_eq!(url, "redis://default:s3cr3t@redis.internal:6379/2");

        let mut prefer_cfg = cfg.clone();
        prefer_cfg.ssl_mode = SslMode::Prefer;
        assert_eq!(
            build_redis_url(&prefer_cfg).unwrap(),
            "redis://default:s3cr3t@redis.internal:6379/2"
        );

        let mut require_cfg = cfg;
        require_cfg.ssl_mode = SslMode::Require;
        assert_eq!(
            build_redis_url(&require_cfg).unwrap(),
            "rediss://default:s3cr3t@redis.internal:6379/2"
        );
    }

    #[test]
    fn parses_quoted_redis_commands() {
        assert_eq!(
            split_redis_command(r#"SET "my:key" 'hello world'"#),
            vec!["SET", "my:key", "hello world"]
        );
    }

    #[test]
    fn converts_redis_values_to_result_set() {
        let rs = redis_value_to_result_set(
            redis::Value::Array(vec![
                redis::Value::SimpleString("k1".into()),
                redis::Value::SimpleString("k2".into()),
            ]),
            None,
            3,
        );
        assert_eq!(rs.row_count(), 2);
        assert_eq!(rs.rows[0][0], DbValue::Text("k1".into()));
    }
}

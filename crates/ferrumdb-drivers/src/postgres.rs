use async_trait::async_trait;
use ferrumdb_core::{
    ColumnInfo, ColumnMeta, ConnectionConfig, DataSource, DataType, DbError, DbResult, DbValue,
    DriverFactory, DriverKind, ExecutionStats, ForeignKeyInfo, IndexInfo, ResultSet, SchemaInfo,
    Session, SslMode, TableInfo,
};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_postgres::{
    Client, NoTls, Row,
    config::SslMode as PgSslMode,
    tls::{ChannelBinding, MakeTlsConnect, TlsConnect, TlsStream},
    types::{FromSql, Type},
};

#[derive(Clone)]
struct MakeNativeTls {
    connector: tokio_native_tls::TlsConnector,
}

impl MakeNativeTls {
    fn from_ssl_mode(mode: SslMode) -> DbResult<Self> {
        let mut builder = native_tls::TlsConnector::builder();
        match mode {
            SslMode::Disable | SslMode::Prefer | SslMode::Require => {
                builder
                    .danger_accept_invalid_certs(true)
                    .danger_accept_invalid_hostnames(true);
            }
            SslMode::VerifyCa => {
                builder.danger_accept_invalid_hostnames(true);
            }
            SslMode::VerifyFull => {}
        }
        let connector = builder
            .build()
            .map_err(|e| DbError::ConnectionFailed(format!("TLS init failed: {e}")))?;
        Ok(Self {
            connector: tokio_native_tls::TlsConnector::from(connector),
        })
    }
}

struct NativeTlsConnect {
    connector: tokio_native_tls::TlsConnector,
    domain: String,
}

struct NativeTlsStream<S>(tokio_native_tls::TlsStream<S>);

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for NativeTlsStream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for NativeTlsStream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> TlsStream for NativeTlsStream<S> {
    fn channel_binding(&self) -> ChannelBinding {
        ChannelBinding::none()
    }
}

impl<S> MakeTlsConnect<S> for MakeNativeTls
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    type Stream = NativeTlsStream<S>;
    type TlsConnect = NativeTlsConnect;
    type Error = std::convert::Infallible;

    fn make_tls_connect(&mut self, domain: &str) -> Result<Self::TlsConnect, Self::Error> {
        Ok(NativeTlsConnect {
            connector: self.connector.clone(),
            domain: domain.to_string(),
        })
    }
}

impl<S> TlsConnect<S> for NativeTlsConnect
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    type Stream = NativeTlsStream<S>;
    type Error = native_tls::Error;
    type Future =
        Pin<Box<dyn Future<Output = Result<Self::Stream, Self::Error>> + Send>>;

    fn connect(self, stream: S) -> Self::Future {
        Box::pin(async move {
            let tls = self.connector.connect(&self.domain, stream).await?;
            Ok(NativeTlsStream(tls))
        })
    }
}

pub struct PostgresDriverFactory;

#[async_trait]
impl DriverFactory for PostgresDriverFactory {
    fn kind(&self) -> DriverKind {
        DriverKind::PostgreSql
    }

    async fn connect(&self, config: ConnectionConfig) -> DbResult<Arc<dyn DataSource>> {
        let pg_cfg = build_pg_config(&config)?;
        let client = match config.ssl_mode {
            SslMode::Disable => {
                let (client, connection) = pg_cfg
                    .connect(NoTls)
                    .await
                    .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
                tokio::spawn(async move {
                    if let Err(err) = connection.await {
                        eprintln!("postgres connection background error: {err}");
                    }
                });
                client
            }
            mode => {
                let tls = MakeNativeTls::from_ssl_mode(mode)?;
                let (client, connection) = pg_cfg
                    .connect(tls)
                    .await
                    .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
                tokio::spawn(async move {
                    if let Err(err) = connection.await {
                        eprintln!("postgres connection background error: {err}");
                    }
                });
                client
            }
        };

        let session = Arc::new(PostgresSession {
            client: Arc::new(client),
        });

        Ok(Arc::new(PostgresDataSource { config, session }))
    }
}

pub fn build_pg_config(config: &ConnectionConfig) -> DbResult<tokio_postgres::Config> {
    let mut pg = tokio_postgres::Config::new();
    let host = config
        .host
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("localhost");
    let port = config.port.unwrap_or(5432);
    let database = config
        .database
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| DbError::InvalidConfig("PostgreSQL database name is required".into()))?;

    pg.host(host);
    pg.port(port);
    pg.dbname(database);

    if let Some(user) = config.username.as_deref().filter(|s| !s.is_empty()) {
        pg.user(user);
    }
    if let Some(password) = config.password.as_deref() {
        pg.password(password);
    }
    pg.ssl_mode(match config.ssl_mode {
        SslMode::Disable => PgSslMode::Disable,
        SslMode::Prefer => PgSslMode::Prefer,
        SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull => PgSslMode::Require,
    });

    Ok(pg)
}

pub struct PostgresDataSource {
    config: ConnectionConfig,
    session: Arc<PostgresSession>,
}

#[async_trait]
impl DataSource for PostgresDataSource {
    fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    async fn open_session(&self) -> DbResult<Arc<dyn Session>> {
        Ok(self.session.clone())
    }
}

pub struct PostgresSession {
    client: Arc<Client>,
}

#[async_trait]
impl Session for PostgresSession {
    async fn query(&self, sql: &str, max_rows: Option<usize>) -> DbResult<ResultSet> {
        let started = Instant::now();
        let rows_raw = self
            .client
            .query(sql, &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        let columns: Vec<ColumnMeta> = rows_raw
            .first()
            .map(|first| {
                first
                    .columns()
                    .iter()
                    .map(|col| ColumnMeta {
                        name: col.name().to_string(),
                        data_type: map_pg_type(col.type_()),
                        native_type: col.type_().name().to_string(),
                        nullable: true,
                    })
                    .collect()
            })
            .unwrap_or_default();

        let total = rows_raw.len();
        let limit = max_rows.unwrap_or(total);
        let truncated = total > limit;

        let rows = rows_raw
            .iter()
            .take(limit)
            .map(extract_row_values)
            .collect();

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

    async fn execute(&self, sql: &str) -> DbResult<ExecutionStats> {
        let started = Instant::now();
        let affected = self
            .client
            .execute(sql, &[])
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        Ok(ExecutionStats {
            rows_affected: affected,
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }

    async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>> {
        let rows = self
            .client
            .query(
                "SELECT schema_name FROM information_schema.schemata \
                 WHERE schema_name NOT LIKE 'pg_%' AND schema_name <> 'information_schema' \
                 ORDER BY schema_name",
                &[],
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| SchemaInfo {
                name: r.get::<_, String>(0),
                catalog: None,
            })
            .collect())
    }

    async fn list_tables(&self, schema: Option<&str>) -> DbResult<Vec<TableInfo>> {
        let schema_name = schema.unwrap_or("public");
        let rows = self
            .client
            .query(
                "SELECT t.table_name, t.table_type, \
                        CASE WHEN c.oid IS NOT NULL \
                             THEN pg_catalog.pg_total_relation_size(c.oid)::bigint \
                             ELSE NULL \
                        END AS size_bytes \
                 FROM information_schema.tables t \
                 LEFT JOIN pg_catalog.pg_namespace n ON n.nspname = t.table_schema \
                 LEFT JOIN pg_catalog.pg_class c ON c.relnamespace = n.oid \
                      AND c.relname = t.table_name \
                      AND c.relkind IN ('r', 'p', 'm') \
                 WHERE t.table_schema = $1 \
                 ORDER BY t.table_name",
                &[&schema_name],
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let name: String = r.get(0);
                let table_type: String = r.get(1);
                let size_bytes: Option<i64> = r.get(2);
                TableInfo {
                    name,
                    schema: Some(schema_name.to_string()),
                    is_view: table_type.eq_ignore_ascii_case("VIEW"),
                    row_estimate: None,
                    size_bytes: size_bytes.map(|v| v.max(0) as u64),
                    comment: None,
                }
            })
            .collect())
    }

    async fn list_columns(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<ColumnInfo>> {
        let schema_name = schema.unwrap_or("public");
        let rows = self
            .client
            .query(
                "SELECT c.ordinal_position::int4, c.column_name, c.data_type, \
                        (c.is_nullable = 'YES') AS nullable, c.column_default, \
                        EXISTS ( \
                            SELECT 1 FROM information_schema.table_constraints tc \
                            JOIN information_schema.key_column_usage kcu \
                              ON tc.constraint_name = kcu.constraint_name \
                             AND tc.table_schema = kcu.table_schema \
                            WHERE tc.constraint_type = 'PRIMARY KEY' \
                              AND tc.table_schema = c.table_schema \
                              AND tc.table_name = c.table_name \
                              AND kcu.column_name = c.column_name \
                        ) AS is_pk \
                 FROM information_schema.columns c \
                 WHERE c.table_schema = $1 AND c.table_name = $2 \
                 ORDER BY c.ordinal_position",
                &[&schema_name, &table],
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| ColumnInfo {
                ordinal_position: r.get::<_, i32>(0).max(1) as u32,
                name: r.get(1),
                type_name: r.get(2),
                nullable: r.get(3),
                default_value: r.get(4),
                is_primary_key: r.get(5),
                comment: None,
            })
            .collect())
    }

    async fn list_indexes(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<IndexInfo>> {
        let schema_name = schema.unwrap_or("public");
        let rows = self
            .client
            .query(
                "SELECT i.relname AS index_name, ix.indisunique, \
                        ARRAY( \
                            SELECT a.attname FROM pg_attribute a \
                            WHERE a.attrelid = t.oid AND a.attnum = ANY(ix.indkey) \
                            ORDER BY array_position(ix.indkey, a.attnum) \
                        ) AS cols \
                 FROM pg_class t \
                 JOIN pg_namespace n ON n.oid = t.relnamespace \
                 JOIN pg_index ix ON t.oid = ix.indrelid \
                 JOIN pg_class i ON i.oid = ix.indexrelid \
                 WHERE n.nspname = $1 AND t.relname = $2 \
                 ORDER BY i.relname",
                &[&schema_name, &table],
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| IndexInfo {
                name: r.get(0),
                unique: r.get(1),
                columns: r.get(2),
            })
            .collect())
    }

    async fn list_foreign_keys(
        &self,
        schema: Option<&str>,
        table: &str,
    ) -> DbResult<Vec<ForeignKeyInfo>> {
        let schema_name = schema.unwrap_or("public");
        let rows = self
            .client
            .query(
                "SELECT tc.constraint_name, kcu.column_name, \
                        ccu.table_name AS ref_table, ccu.column_name AS ref_col \
                 FROM information_schema.table_constraints tc \
                 JOIN information_schema.key_column_usage kcu \
                   ON tc.constraint_name = kcu.constraint_name \
                  AND tc.table_schema = kcu.table_schema \
                 JOIN information_schema.constraint_column_usage ccu \
                   ON ccu.constraint_name = tc.constraint_name \
                  AND ccu.table_schema = tc.table_schema \
                 WHERE tc.constraint_type = 'FOREIGN KEY' \
                   AND tc.table_schema = $1 AND tc.table_name = $2 \
                 ORDER BY tc.constraint_name, kcu.ordinal_position",
                &[&schema_name, &table],
            )
            .await
            .map_err(|e| DbError::MetadataError(e.to_string()))?;

        let mut grouped: Vec<ForeignKeyInfo> = Vec::new();
        for r in rows {
            let name: String = r.get(0);
            let col: String = r.get(1);
            let ref_table: String = r.get(2);
            let ref_col: String = r.get(3);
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
        self.client
            .simple_query("SELECT 1")
            .await
            .map(|_| ())
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))
    }

    async fn cancel_query(&self) -> DbResult<()> {
        self.client
            .cancel_token()
            .cancel_query(NoTls)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))
    }
}

fn map_pg_type(ty: &Type) -> DataType {
    match *ty {
        Type::BOOL => DataType::Boolean,
        Type::INT2 | Type::INT4 | Type::INT8 => DataType::Integer,
        Type::FLOAT4 | Type::FLOAT8 => DataType::Float,
        Type::NUMERIC => DataType::Decimal,
        Type::BYTEA => DataType::Blob,
        Type::DATE => DataType::Date,
        Type::TIME => DataType::Time,
        Type::TIMESTAMP | Type::TIMESTAMPTZ => DataType::Timestamp,
        Type::UUID => DataType::Uuid,
        Type::JSON | Type::JSONB => DataType::Json,
        Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME => DataType::Text,
        _ => DataType::Custom(ty.name().to_string()),
    }
}

fn extract_row_values(row: &Row) -> Vec<DbValue> {
    (0..row.len())
        .map(|idx| extract_cell(row, idx))
        .collect()
}

fn extract_cell(row: &Row, idx: usize) -> DbValue {
    let ty = row.columns()[idx].type_();
    match *ty {
        Type::BOOL => row
            .try_get::<_, Option<bool>>(idx)
            .ok()
            .flatten()
            .map(DbValue::Bool)
            .unwrap_or(DbValue::Null),
        Type::INT2 => row
            .try_get::<_, Option<i16>>(idx)
            .ok()
            .flatten()
            .map(|v| DbValue::Int(i64::from(v)))
            .unwrap_or(DbValue::Null),
        Type::INT4 => row
            .try_get::<_, Option<i32>>(idx)
            .ok()
            .flatten()
            .map(|v| DbValue::Int(i64::from(v)))
            .unwrap_or(DbValue::Null),
        Type::INT8 => row
            .try_get::<_, Option<i64>>(idx)
            .ok()
            .flatten()
            .map(DbValue::Int)
            .unwrap_or(DbValue::Null),
        Type::FLOAT4 => row
            .try_get::<_, Option<f32>>(idx)
            .ok()
            .flatten()
            .map(|v| DbValue::Float(f64::from(v)))
            .unwrap_or(DbValue::Null),
        Type::FLOAT8 => row
            .try_get::<_, Option<f64>>(idx)
            .ok()
            .flatten()
            .map(DbValue::Float)
            .unwrap_or(DbValue::Null),
        Type::BYTEA => row
            .try_get::<_, Option<Vec<u8>>>(idx)
            .ok()
            .flatten()
            .map(DbValue::Bytes)
            .unwrap_or(DbValue::Null),
        Type::JSON | Type::JSONB => row
            .try_get::<_, Option<serde_json::Value>>(idx)
            .ok()
            .flatten()
            .map(DbValue::Json)
            .unwrap_or(DbValue::Null),
        Type::UUID => row
            .try_get::<_, Option<PgUuid>>(idx)
            .ok()
            .flatten()
            .map(|u| DbValue::Text(u.0))
            .unwrap_or(DbValue::Null),
        Type::OID => row
            .try_get::<_, Option<u32>>(idx)
            .ok()
            .flatten()
            .map(|v| DbValue::Int(i64::from(v)))
            .unwrap_or(DbValue::Null),
        _ => row
            .try_get::<_, Option<String>>(idx)
            .ok()
            .flatten()
            .map(DbValue::Text)
            .unwrap_or(DbValue::Null),
    }
}

struct PgUuid(String);

impl<'a> FromSql<'a> for PgUuid {
    fn from_sql(
        _ty: &Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        if raw.len() != 16 {
            return Err(format!("invalid postgres uuid length: {}", raw.len()).into());
        }
        Ok(Self(format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            raw[0], raw[1], raw[2], raw[3],
            raw[4], raw[5],
            raw[6], raw[7],
            raw[8], raw[9],
            raw[10], raw[11], raw[12], raw[13], raw[14], raw[15]
        )))
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::UUID
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_postgres_uuid_bytes() {
        let bytes: [u8; 16] = [
            0x8c, 0xee, 0xa5, 0x19, 0x4e, 0x01, 0x4e, 0xd8,
            0x93, 0x21, 0x85, 0x79, 0x32, 0x97, 0x8f, 0x69,
        ];
        let decoded = PgUuid::from_sql(&Type::UUID, &bytes).unwrap();
        assert_eq!(decoded.0, "8ceea519-4e01-4ed8-9321-857932978f69");
        assert!(PgUuid::accepts(&Type::UUID));
    }

    #[test]
    fn builds_pg_config_from_connection_config() {
        let cfg = ConnectionConfig::postgres(
            "Local PG",
            "127.0.0.1",
            5432,
            "app_db",
            "postgres",
            Some("secret".into()),
        );
        let pg = build_pg_config(&cfg).expect("valid pg config");
        assert_eq!(pg.get_dbname(), Some("app_db"));
        assert_eq!(pg.get_user(), Some("postgres"));
    }

    #[test]
    fn rejects_missing_database_name() {
        let mut cfg = ConnectionConfig::postgres("Bad PG", "localhost", 5432, "", "postgres", None);
        cfg.database = None;
        let err = build_pg_config(&cfg).unwrap_err();
        assert!(matches!(err, DbError::InvalidConfig(_)));
    }

    #[test]
    fn builds_native_tls_connector_for_all_ssl_modes() {
        for mode in [
            SslMode::Disable,
            SslMode::Prefer,
            SslMode::Require,
            SslMode::VerifyCa,
            SslMode::VerifyFull,
        ] {
            MakeNativeTls::from_ssl_mode(mode).expect("tls connector should build");
        }
    }
}

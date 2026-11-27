use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Unique identifier for a saved or active connection profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConnectionId(pub Uuid);

impl ConnectionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for ConnectionId {
    fn default() -> Self {
        Self::new()
    }
}

/// Supported database driver families (Scenario B core + generic ODBC).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DriverKind {
    Sqlite,
    PostgreSql,
    MySql,
    MariaDb,
    DuckDb,
    SqlServer,
    ClickHouse,
    Odbc,
    Custom(String),
}

impl DriverKind {
    pub fn id(&self) -> &str {
        match self {
            Self::Sqlite => "sqlite",
            Self::PostgreSql => "postgresql",
            Self::MySql => "mysql",
            Self::MariaDb => "mariadb",
            Self::DuckDb => "duckdb",
            Self::SqlServer => "sqlserver",
            Self::ClickHouse => "clickhouse",
            Self::Odbc => "odbc",
            Self::Custom(id) => id.as_str(),
        }
    }

    pub fn display_name(&self) -> &str {
        match self {
            Self::Sqlite => "SQLite",
            Self::PostgreSql => "PostgreSQL",
            Self::MySql => "MySQL",
            Self::MariaDb => "MariaDB",
            Self::DuckDb => "DuckDB",
            Self::SqlServer => "SQL Server",
            Self::ClickHouse => "ClickHouse",
            Self::Odbc => "ODBC (Generic)",
            Self::Custom(name) => name.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SslMode {
    #[default]
    Disable,
    Prefer,
    Require,
    VerifyCa,
    VerifyFull,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshTunnelConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub private_key_path: Option<String>,
}

/// Complete configuration required to open a database connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub id: ConnectionId,
    pub name: String,
    pub driver: DriverKind,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub database: Option<String>,
    pub username: Option<String>,
    #[serde(skip_serializing, default)]
    pub password: Option<String>,
    /// Path for file-based databases (SQLite, DuckDB).
    pub file_path: Option<String>,
    pub ssl_mode: SslMode,
    pub ssh_tunnel: Option<SshTunnelConfig>,
    pub read_only: bool,
    #[serde(default)]
    pub is_production: bool,
    #[serde(default)]
    pub auto_begin_transaction: bool,
    pub properties: HashMap<String, String>,
}

impl ConnectionConfig {
    pub fn sqlite_in_memory(name: impl Into<String>) -> Self {
        Self {
            id: ConnectionId::new(),
            name: name.into(),
            driver: DriverKind::Sqlite,
            host: None,
            port: None,
            database: None,
            username: None,
            password: None,
            file_path: Some(":memory:".to_string()),
            ssl_mode: SslMode::Disable,
            ssh_tunnel: None,
            read_only: false,
            is_production: false,
            auto_begin_transaction: false,
            properties: HashMap::new(),
        }
    }

    pub fn sqlite_file(name: impl Into<String>, path: impl Into<String>) -> Self {
        let mut cfg = Self::sqlite_in_memory(name);
        cfg.file_path = Some(path.into());
        cfg
    }

    pub fn postgres(
        name: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        database: impl Into<String>,
        username: impl Into<String>,
        password: Option<String>,
    ) -> Self {
        Self {
            id: ConnectionId::new(),
            name: name.into(),
            driver: DriverKind::PostgreSql,
            host: Some(host.into()),
            port: Some(port),
            database: Some(database.into()),
            username: Some(username.into()),
            password,
            file_path: None,
            ssl_mode: SslMode::Prefer,
            ssh_tunnel: None,
            read_only: false,
            is_production: false,
            auto_begin_transaction: false,
            properties: HashMap::new(),
        }
    }

    pub fn mysql(
        name: impl Into<String>,
        driver: DriverKind,
        host: impl Into<String>,
        port: u16,
        database: impl Into<String>,
        username: impl Into<String>,
        password: Option<String>,
    ) -> Self {
        Self {
            id: ConnectionId::new(),
            name: name.into(),
            driver,
            host: Some(host.into()),
            port: Some(port),
            database: Some(database.into()),
            username: Some(username.into()),
            password,
            file_path: None,
            ssl_mode: SslMode::Disable,
            ssh_tunnel: None,
            read_only: false,
            is_production: false,
            auto_begin_transaction: false,
            properties: HashMap::new(),
        }
    }
}

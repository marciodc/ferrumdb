use crate::error::{DbError, DbResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::path::Path;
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
pub enum ConnectionType {
    #[default]
    Dev,
    Test,
    Prod,
}

impl ConnectionType {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Dev => "Desenvolvimento",
            Self::Test => "Teste",
            Self::Prod => "Produção",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::Dev => "DEV",
            Self::Test => "TEST",
            Self::Prod => "PROD",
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IsolationLevel {
    #[default]
    DriverDefault,
    ReadUncommitted,
    ReadCommitted,
    RepeatableRead,
    Serializable,
}

impl IsolationLevel {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::DriverDefault => "Padrão do Driver",
            Self::ReadUncommitted => "READ UNCOMMITTED",
            Self::ReadCommitted => "READ COMMITTED",
            Self::RepeatableRead => "REPEATABLE READ",
            Self::Serializable => "SERIALIZABLE",
        }
    }

    pub fn sql_statement(&self) -> Option<&'static str> {
        match self {
            Self::DriverDefault => None,
            Self::ReadUncommitted => Some("SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED"),
            Self::ReadCommitted => Some("SET TRANSACTION ISOLATION LEVEL READ COMMITTED"),
            Self::RepeatableRead => Some("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ"),
            Self::Serializable => Some("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NavigatorViewMode {
    Simple,
    #[default]
    Advanced,
}

impl NavigatorViewMode {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Simple => "Simples",
            Self::Advanced => "Avançado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ScriptErrorPolicy {
    #[default]
    StopOnError,
    ContinueOnError,
}

impl ScriptErrorPolicy {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::StopOnError => "Parar no erro",
            Self::ContinueOnError => "Continuar ao errar",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshTunnelConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub private_key_path: Option<String>,
    #[serde(default)]
    pub passphrase: Option<String>,
    #[serde(default)]
    pub local_port: Option<u16>,
}

impl fmt::Debug for SshTunnelConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SshTunnelConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("private_key_path", &self.private_key_path)
            .field("passphrase", &self.passphrase.as_ref().map(|_| "[REDACTED]"))
            .field("local_port", &self.local_port)
            .finish()
    }
}

/// Complete configuration required to open a database connection.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionConfig {
    pub id: ConnectionId,
    pub name: String,
    pub driver: DriverKind,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub database: Option<String>,
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub ask_password: bool,
    /// Path for file-based databases (SQLite, DuckDB).
    pub file_path: Option<String>,
    pub ssl_mode: SslMode,
    #[serde(default)]
    pub ssl_ca_cert: Option<String>,
    #[serde(default)]
    pub ssl_client_cert: Option<String>,
    #[serde(default)]
    pub ssl_client_key: Option<String>,
    pub ssh_tunnel: Option<SshTunnelConfig>,
    pub read_only: bool,
    #[serde(default)]
    pub block_ddl: bool,
    #[serde(default)]
    pub block_dml: bool,
    #[serde(default)]
    pub block_export: bool,
    #[serde(default)]
    pub is_production: bool,
    #[serde(default)]
    pub connection_type: ConnectionType,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub confirm_sql_execution: bool,
    #[serde(default)]
    pub confirm_data_changes: bool,
    #[serde(default)]
    pub auto_begin_transaction: bool,
    #[serde(default)]
    pub bootstrap_queries: Vec<String>,
    #[serde(default)]
    pub isolation_level: IsolationLevel,
    #[serde(default)]
    pub keep_alive_secs: Option<u32>,
    #[serde(default)]
    pub navigator_view: NavigatorViewMode,
    #[serde(default)]
    pub filter_include: Vec<String>,
    #[serde(default)]
    pub filter_exclude: Vec<String>,
    #[serde(default)]
    pub connect_timeout_secs: Option<u32>,
    #[serde(default)]
    pub query_timeout_secs: Option<u32>,
    #[serde(default)]
    pub script_error_policy: ScriptErrorPolicy,
    #[serde(default)]
    pub project: Option<String>,
    pub properties: HashMap<String, String>,
}

impl fmt::Debug for ConnectionConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectionConfig")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("driver", &self.driver)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("database", &self.database)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[REDACTED]"))
            .field("ask_password", &self.ask_password)
            .field("file_path", &self.file_path)
            .field("ssl_mode", &self.ssl_mode)
            .field("ssl_ca_cert", &self.ssl_ca_cert)
            .field("ssl_client_cert", &self.ssl_client_cert)
            .field("ssl_client_key", &self.ssl_client_key)
            .field("ssh_tunnel", &self.ssh_tunnel)
            .field("read_only", &self.read_only)
            .field("is_production", &self.is_production)
            .field("connection_type", &self.connection_type)
            .field("project", &self.project)
            .finish_non_exhaustive()
    }
}

impl ConnectionConfig {
    /// Validates configured SSL certificate/key and SSH private key paths and permissions.
    pub fn validate_certificate_paths(&self) -> DbResult<()> {
        fn check_file(label: &str, raw: Option<&str>, check_private_perms: bool) -> DbResult<()> {
            let Some(path_str) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
                return Ok(());
            };
            let path = Path::new(path_str);
            let meta = std::fs::metadata(path).map_err(|e| {
                DbError::InvalidConfig(format!("{label} inacessível ({path_str}): {e}"))
            })?;
            if !meta.is_file() {
                return Err(DbError::InvalidConfig(format!(
                    "{label} não aponta para um arquivo válido: {path_str}"
                )));
            }
            #[cfg(unix)]
            if check_private_perms {
                use std::os::unix::fs::PermissionsExt;
                let mode = meta.permissions().mode() & 0o777;
                if mode & 0o077 != 0 {
                    return Err(DbError::InvalidConfig(format!(
                        "{label} tem permissões muito abertas ({mode:03o}); restrinja para 0600 (chmod 600 {path_str})."
                    )));
                }
            }
            #[cfg(not(unix))]
            let _ = check_private_perms;
            Ok(())
        }

        check_file("Certificado CA SSL", self.ssl_ca_cert.as_deref(), false)?;
        check_file("Certificado cliente SSL", self.ssl_client_cert.as_deref(), false)?;
        check_file("Chave privada SSL", self.ssl_client_key.as_deref(), true)?;
        if let Some(ssh) = &self.ssh_tunnel {
            check_file("Chave privada SSH", ssh.private_key_path.as_deref(), true)?;
        }
        Ok(())
    }

    pub fn project_name(&self) -> &str {
        self.project
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("General")
    }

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
            ask_password: false,
            file_path: Some(":memory:".to_string()),
            ssl_mode: SslMode::Disable,
            ssl_ca_cert: None,
            ssl_client_cert: None,
            ssl_client_key: None,
            ssh_tunnel: None,
            read_only: false,
            block_ddl: false,
            block_dml: false,
            block_export: false,
            is_production: false,
            connection_type: ConnectionType::Dev,
            description: None,
            confirm_sql_execution: false,
            confirm_data_changes: false,
            auto_begin_transaction: false,
            bootstrap_queries: Vec::new(),
            isolation_level: IsolationLevel::DriverDefault,
            keep_alive_secs: None,
            navigator_view: NavigatorViewMode::Advanced,
            filter_include: Vec::new(),
            filter_exclude: Vec::new(),
            connect_timeout_secs: None,
            query_timeout_secs: None,
            script_error_policy: ScriptErrorPolicy::StopOnError,
            project: None,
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
            ask_password: false,
            file_path: None,
            ssl_mode: SslMode::Prefer,
            ssl_ca_cert: None,
            ssl_client_cert: None,
            ssl_client_key: None,
            ssh_tunnel: None,
            read_only: false,
            block_ddl: false,
            block_dml: false,
            block_export: false,
            is_production: false,
            connection_type: ConnectionType::Dev,
            description: None,
            confirm_sql_execution: false,
            confirm_data_changes: false,
            auto_begin_transaction: false,
            bootstrap_queries: Vec::new(),
            isolation_level: IsolationLevel::DriverDefault,
            keep_alive_secs: None,
            navigator_view: NavigatorViewMode::Advanced,
            filter_include: Vec::new(),
            filter_exclude: Vec::new(),
            connect_timeout_secs: None,
            query_timeout_secs: None,
            script_error_policy: ScriptErrorPolicy::StopOnError,
            project: None,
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
            ask_password: false,
            file_path: None,
            ssl_mode: SslMode::Disable,
            ssl_ca_cert: None,
            ssl_client_cert: None,
            ssl_client_key: None,
            ssh_tunnel: None,
            read_only: false,
            block_ddl: false,
            block_dml: false,
            block_export: false,
            is_production: false,
            connection_type: ConnectionType::Dev,
            description: None,
            confirm_sql_execution: false,
            confirm_data_changes: false,
            auto_begin_transaction: false,
            bootstrap_queries: Vec::new(),
            isolation_level: IsolationLevel::DriverDefault,
            keep_alive_secs: None,
            navigator_view: NavigatorViewMode::Advanced,
            filter_include: Vec::new(),
            filter_exclude: Vec::new(),
            connect_timeout_secs: None,
            query_timeout_secs: None,
            script_error_policy: ScriptErrorPolicy::StopOnError,
            project: None,
            properties: HashMap::new(),
        }
    }

    /// Parses a PostgreSQL connection URL such as
    /// `postgres://user:password@host:5432/database?sslmode=require`.
    pub fn from_postgres_url(name: impl Into<String>, raw_url: &str) -> Result<Self, String> {
        let trimmed = raw_url.trim();
        let rest = trimmed
            .strip_prefix("postgres://")
            .or_else(|| trimmed.strip_prefix("postgresql://"))
            .ok_or_else(|| {
                "URL PostgreSQL inválida: deve iniciar com postgres:// ou postgresql://".to_string()
            })?;

        let (authority_and_path, query_part) = match rest.split_once('?') {
            Some((a, q)) => (a, Some(q)),
            None => (rest, None),
        };

        let (authority, db_part) = authority_and_path
            .split_once('/')
            .ok_or_else(|| "URL PostgreSQL inválida: faltou /<database>".to_string())?;
        let database = db_part.trim();
        if database.is_empty() {
            return Err("URL PostgreSQL inválida: nome do database vazio".to_string());
        }

        let (userinfo, hostport) = match authority.rsplit_once('@') {
            Some((u, h)) => (Some(u), h),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(u) if !u.is_empty() => match u.split_once(':') {
                Some((user, pass)) => (user.to_string(), Some(pass.to_string())),
                None => (u.to_string(), None),
            },
            _ => ("postgres".to_string(), None),
        };

        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) => {
                let parsed_port = p
                    .parse::<u16>()
                    .map_err(|_| format!("Porta inválida na URL: {p}"))?;
                (h.trim(), parsed_port)
            }
            None => (hostport.trim(), 5432),
        };
        let effective_host = if host.is_empty() { "localhost" } else { host };

        let mut cfg = Self::postgres(name, effective_host, port, database, username, password);
        if let Some(q) = query_part {
            for pair in q.split('&') {
                if let Some((k, v)) = pair.split_once('=')
                    && k.eq_ignore_ascii_case("sslmode")
                {
                    cfg.ssl_mode = match v.to_ascii_lowercase().as_str() {
                        "disable" => SslMode::Disable,
                        "prefer" => SslMode::Prefer,
                        "require" => SslMode::Require,
                        "verify-ca" => SslMode::VerifyCa,
                        "verify-full" => SslMode::VerifyFull,
                        _ => cfg.ssl_mode,
                    };
                }
            }
        }
        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_postgres_url_with_credentials_and_ssl() {
        let cfg = ConnectionConfig::from_postgres_url(
            "Prod",
            "postgresql://admin:s3cr3t@db.example.com:5433/td_rh?sslmode=require",
        )
        .unwrap();
        assert_eq!(cfg.driver, DriverKind::PostgreSql);
        assert_eq!(cfg.host.as_deref(), Some("db.example.com"));
        assert_eq!(cfg.port, Some(5433));
        assert_eq!(cfg.database.as_deref(), Some("td_rh"));
        assert_eq!(cfg.username.as_deref(), Some("admin"));
        assert_eq!(cfg.password.as_deref(), Some("s3cr3t"));
        assert_eq!(cfg.ssl_mode, SslMode::Require);
    }

    #[test]
    fn redacts_secrets_in_debug_output() {
        let mut cfg = ConnectionConfig::postgres(
            "Prod",
            "db.example.com",
            5432,
            "app",
            "admin",
            Some("super_secret_pw".to_string()),
        );
        cfg.ssh_tunnel = Some(SshTunnelConfig {
            host: "bastion".to_string(),
            port: 22,
            username: "ops".to_string(),
            private_key_path: None,
            passphrase: Some("ssh_secret_pp".to_string()),
            local_port: None,
        });
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("super_secret_pw"));
        assert!(!dbg.contains("ssh_secret_pp"));
        assert!(dbg.contains("[REDACTED]"));
    }

    #[test]
    fn validates_certificate_and_key_paths() {
        let mut cfg = ConnectionConfig::sqlite_in_memory("Test");
        cfg.ssl_ca_cert = Some("/nonexistent/ferrumdb_ca_missing.pem".to_string());
        assert!(cfg.validate_certificate_paths().is_err());
    }
}

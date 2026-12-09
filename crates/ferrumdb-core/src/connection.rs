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
    Oracle,
    Redis,
    MongoDb,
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
            Self::Oracle => "oracle",
            Self::Redis => "redis",
            Self::MongoDb => "mongodb",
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
            Self::Oracle => "Oracle",
            Self::Redis => "Redis",
            Self::MongoDb => "MongoDB",
            Self::DuckDb => "DuckDB",
            Self::SqlServer => "SQL Server",
            Self::ClickHouse => "ClickHouse",
            Self::Odbc => "ODBC (Generic)",
            Self::Custom(name) => name.as_str(),
        }
    }

    /// Connectable drivers with active implementations in `ferrumdb-drivers`.
    pub const CONNECTABLE: &'static [DriverKind] = &[
        DriverKind::Sqlite,
        DriverKind::PostgreSql,
        DriverKind::MySql,
        DriverKind::MariaDb,
        DriverKind::Oracle,
        DriverKind::Redis,
        DriverKind::MongoDb,
    ];

    /// Planned drivers present in the enum without an active driver implementation yet.
    pub const PLANNED: &'static [DriverKind] = &[
        DriverKind::DuckDb,
        DriverKind::SqlServer,
        DriverKind::ClickHouse,
    ];

    pub const fn is_connectable(&self) -> bool {
        matches!(
            self,
            Self::Sqlite | Self::PostgreSql | Self::MySql | Self::MariaDb | Self::Oracle | Self::Redis | Self::MongoDb
        )
    }

    /// Returns `true` for non-relational/NoSQL drivers (e.g. Redis, MongoDB)
    /// that do not expose SQL schemas, views, triggers, functions, or roles.
    pub fn is_nosql(&self) -> bool {
        match self {
            Self::Redis | Self::MongoDb => true,
            Self::Custom(id) => {
                let lower = id.to_ascii_lowercase();
                lower.contains("mongo") || lower.contains("redis")
            }
            _ => false,
        }
    }

    pub const fn capabilities(&self) -> DriverCapabilities {
        match self {
            Self::Sqlite => DriverCapabilities {
                supports_schemas: false,
                supports_ddl: true,
                supports_pagination: true,
                supports_cancel: true,
                supports_transactions: true,
                supports_grid_edit: true,
                supports_sessions_view: false,
                supports_ssl: false,
                supports_ssh: false,
            },
            Self::PostgreSql => DriverCapabilities {
                supports_schemas: true,
                supports_ddl: true,
                supports_pagination: true,
                supports_cancel: true,
                supports_transactions: true,
                supports_grid_edit: true,
                supports_sessions_view: true,
                supports_ssl: true,
                supports_ssh: true,
            },
            Self::MySql | Self::MariaDb => DriverCapabilities {
                supports_schemas: true,
                supports_ddl: true,
                supports_pagination: true,
                supports_cancel: true,
                supports_transactions: true,
                supports_grid_edit: true,
                supports_sessions_view: true,
                supports_ssl: true,
                supports_ssh: true,
            },
            Self::Oracle => DriverCapabilities {
                supports_schemas: true,
                supports_ddl: true,
                supports_pagination: true,
                supports_cancel: false,
                supports_transactions: true,
                supports_grid_edit: true,
                supports_sessions_view: true,
                supports_ssl: true,
                supports_ssh: true,
            },
            Self::Redis | Self::MongoDb => DriverCapabilities {
                supports_schemas: false,
                supports_ddl: false,
                supports_pagination: true,
                supports_cancel: false,
                supports_transactions: false,
                supports_grid_edit: false,
                supports_sessions_view: false,
                supports_ssl: true,
                supports_ssh: true,
            },
            _ => DriverCapabilities {
                supports_schemas: false,
                supports_ddl: false,
                supports_pagination: false,
                supports_cancel: false,
                supports_transactions: false,
                supports_grid_edit: false,
                supports_sessions_view: false,
                supports_ssl: false,
                supports_ssh: false,
            },
        }
    }
}

/// Feature matrix exposed by a database driver for UI/CLI capability gating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriverCapabilities {
    pub supports_schemas: bool,
    pub supports_ddl: bool,
    pub supports_pagination: bool,
    pub supports_cancel: bool,
    pub supports_transactions: bool,
    pub supports_grid_edit: bool,
    pub supports_sessions_view: bool,
    pub supports_ssl: bool,
    pub supports_ssh: bool,
}

/// Renders a Markdown matrix of connectable/planned drivers and their supported capabilities.
pub fn format_capabilities_matrix_markdown() -> String {
    let mut out = String::from(
        "| Driver | Conectável | Schemas | DDL | Paginação | Cancelar | Transações | Edição Grid | Sessões/Locks | SSL | SSH |\n\
         |---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    let mark = |b: bool| if b { "✓" } else { "—" };
    for drv in DriverKind::CONNECTABLE
        .iter()
        .chain(DriverKind::PLANNED.iter())
    {
        let c = drv.capabilities();
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            drv.display_name(),
            mark(drv.is_connectable()),
            mark(c.supports_schemas),
            mark(c.supports_ddl),
            mark(c.supports_pagination),
            mark(c.supports_cancel),
            mark(c.supports_transactions),
            mark(c.supports_grid_edit),
            mark(c.supports_sessions_view),
            mark(c.supports_ssl),
            mark(c.supports_ssh),
        ));
    }
    out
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
    #[serde(default)]
    pub show_all_databases: bool,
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
    #[serde(default)]
    pub max_rows_override: Option<usize>,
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
            max_rows_override: None,
            show_all_databases: false,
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
            max_rows_override: None,
            show_all_databases: false,
            properties: HashMap::new(),
        }
    }

    pub fn oracle(
        name: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        service_name: impl Into<String>,
        username: impl Into<String>,
        password: Option<String>,
    ) -> Self {
        let mut cfg = Self::postgres(name, host, port, service_name, username, password);
        cfg.driver = DriverKind::Oracle;
        cfg
    }

    pub fn redis(
        name: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        db_index: impl Into<String>,
        username: Option<String>,
        password: Option<String>,
    ) -> Self {
        let mut cfg = Self::postgres(
            name,
            host,
            port,
            db_index,
            username.unwrap_or_default(),
            password,
        );
        cfg.driver = DriverKind::Redis;
        cfg.ssl_mode = SslMode::Disable;
        cfg
    }

    pub fn mongodb(
        name: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        database: impl Into<String>,
        username: Option<String>,
        password: Option<String>,
    ) -> Self {
        let mut cfg = Self::postgres(
            name,
            host,
            port,
            database,
            username.unwrap_or_default(),
            password,
        );
        cfg.driver = DriverKind::MongoDb;
        cfg.ssl_mode = SslMode::Disable;
        cfg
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
            max_rows_override: None,
            show_all_databases: false,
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

/// Owns a spawned `ssh -N -L ...` port-forward process and terminates it on drop.
pub struct SshTunnelGuard {
    child: std::process::Child,
}

impl Drop for SshTunnelGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn default_port_for_driver(driver: &DriverKind) -> u16 {
    match driver {
        DriverKind::PostgreSql => 5432,
        DriverKind::MySql | DriverKind::MariaDb => 3306,
        DriverKind::Oracle => 1521,
        DriverKind::Redis => 6379,
        DriverKind::MongoDb => 27017,
        DriverKind::SqlServer => 1433,
        DriverKind::ClickHouse => 8123,
        _ => 5432,
    }
}

/// Opens an SSH local port-forward if `cfg.ssh_tunnel` is configured, returning
/// a rewritten `ConnectionConfig` pointing at `127.0.0.1:<local_port>`.
pub fn open_ssh_tunnel_if_needed(
    cfg: &ConnectionConfig,
) -> Result<(ConnectionConfig, Option<SshTunnelGuard>), String> {
    use std::io::Read as _;
    use std::net::{TcpListener, TcpStream};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let Some(ssh) = cfg.ssh_tunnel.as_ref() else {
        return Ok((cfg.clone(), None));
    };
    if ssh.host.trim().is_empty() {
        return Err("Host SSH não informado.".to_string());
    }
    if let Err(err) = cfg.validate_certificate_paths() {
        return Err(err.to_string());
    }

    let local_port = if let Some(preferred) = ssh.local_port.filter(|p| *p > 0) {
        preferred
    } else {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Falha ao alocar porta local para túnel SSH: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Falha ao ler porta local SSH: {e}"))?
            .port();
        drop(listener);
        port
    };

    let remote_host = cfg
        .host
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("127.0.0.1");
    let remote_port = cfg
        .port
        .unwrap_or_else(|| default_port_for_driver(&cfg.driver));
    let forward = format!("{local_port}:{remote_host}:{remote_port}");
    let target = if ssh.username.trim().is_empty() {
        ssh.host.trim().to_string()
    } else {
        format!("{}@{}", ssh.username.trim(), ssh.host.trim())
    };

    let mut cmd = Command::new("ssh");
    cmd.arg("-N")
        .arg("-o")
        .arg("ExitOnForwardFailure=yes")
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("ConnectTimeout=5")
        .arg("-p")
        .arg(ssh.port.to_string())
        .arg("-L")
        .arg(&forward);
    if let Some(key) = ssh
        .private_key_path
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        cmd.arg("-i").arg(key.trim());
    }
    cmd.arg(&target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Falha ao iniciar processo ssh: {e}"))?;

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            let mut stderr_msg = String::new();
            if let Some(mut err_pipe) = child.stderr.take() {
                let _ = err_pipe.read_to_string(&mut stderr_msg);
            }
            let detail = stderr_msg.trim();
            return if detail.is_empty() {
                Err(format!("Túnel SSH encerrou com status {status}."))
            } else {
                Err(format!("Túnel SSH encerrou ({status}): {detail}"))
            };
        }
        if TcpStream::connect(("127.0.0.1", local_port)).is_ok() {
            let mut tunneled = cfg.clone();
            tunneled.host = Some("127.0.0.1".to_string());
            tunneled.port = Some(local_port);
            return Ok((tunneled, Some(SshTunnelGuard { child })));
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let _ = child.kill();
    let _ = child.wait();
    Err("Tempo limite ao aguardar abertura do túnel SSH (verifique host, porta, chave e BatchMode).".to_string())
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
    fn exposes_driver_capabilities_and_connectable_status() {
        assert!(DriverKind::Sqlite.is_connectable());
        assert!(DriverKind::PostgreSql.is_connectable());
        assert!(DriverKind::MySql.is_connectable());
        assert!(DriverKind::MariaDb.is_connectable());
        assert!(DriverKind::Oracle.is_connectable());
        assert!(DriverKind::Redis.is_connectable());
        assert!(!DriverKind::DuckDb.is_connectable());
        assert!(!DriverKind::SqlServer.is_connectable());

        let sqlite_caps = DriverKind::Sqlite.capabilities();
        assert!(!sqlite_caps.supports_ssl);
        assert!(!sqlite_caps.supports_ssh);
        assert!(sqlite_caps.supports_transactions);

        let pg_caps = DriverKind::PostgreSql.capabilities();
        assert!(pg_caps.supports_ssl);
        assert!(pg_caps.supports_ssh);
        assert!(pg_caps.supports_sessions_view);
        let matrix = format_capabilities_matrix_markdown();
        assert!(matrix.contains("PostgreSQL"));
        assert!(matrix.contains("SQLite"));
        assert!(matrix.contains(DriverKind::PLANNED[0].display_name()));
    }

    #[test]
    fn validates_certificate_and_key_paths() {
        let mut cfg = ConnectionConfig::sqlite_in_memory("Test");
        cfg.ssl_ca_cert = Some("/nonexistent/ferrumdb_ca_missing.pem".to_string());
        assert!(cfg.validate_certificate_paths().is_err());
    }
}

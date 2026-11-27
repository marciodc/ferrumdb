use ferrumdb_core::{
    ConnectionConfig, DriverKind, DriverRegistry, export_csv, export_json, export_markdown,
    export_sql_inserts,
};
use ferrumdb_drivers::register_builtin_drivers;
use ferrumdb_sql::{StatementKind, generate_table_ddl, parse_script};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Csv,
    Json,
    Sql,
    Markdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliArgs {
    pub driver: DriverKind,
    pub sqlite_path: String,
    pub host: String,
    pub port: Option<u16>,
    pub database: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub query: Option<String>,
    pub file: Option<String>,
    pub schema_table: Option<String>,
    pub list_tables: bool,
    pub format: OutputFormat,
}

impl CliArgs {
    pub fn parse<I>(iter: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut driver = DriverKind::Sqlite;
        let mut sqlite_path = ":memory:".to_string();
        let mut host = "localhost".to_string();
        let mut port = None;
        let mut database = None;
        let mut user = None;
        let mut password = None;
        let mut query = None;
        let mut file = None;
        let mut schema_table = None;
        let mut list_tables = false;
        let mut format = OutputFormat::Csv;

        let mut args = iter.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--sqlite" => {
                    driver = DriverKind::Sqlite;
                    sqlite_path = args.next().ok_or("Faltou caminho após --sqlite")?;
                }
                "--postgres" => {
                    driver = DriverKind::PostgreSql;
                }
                "--mysql" => {
                    driver = DriverKind::MySql;
                }
                "--host" => {
                    host = args.next().ok_or("Faltou host após --host")?;
                }
                "--port" => {
                    let p = args.next().ok_or("Faltou porta após --port")?;
                    port = Some(p.parse::<u16>().map_err(|_| format!("Porta inválida: {p}"))?);
                }
                "--db" => {
                    database = Some(args.next().ok_or("Faltou nome após --db")?);
                }
                "--user" => {
                    user = Some(args.next().ok_or("Faltou usuário após --user")?);
                }
                "--password" => {
                    password = Some(args.next().ok_or("Faltou senha após --password")?);
                }
                "--query" | "-q" => {
                    query = Some(args.next().ok_or("Faltou SQL após --query")?);
                }
                "--file" | "-F" => {
                    file = Some(args.next().ok_or("Faltou caminho após --file")?);
                }
                "--schema" => {
                    schema_table = Some(args.next().ok_or("Faltou nome da tabela após --schema")?);
                }
                "--tables" => {
                    list_tables = true;
                }
                "--format" | "-f" => {
                    let fmt = args.next().ok_or("Faltou formato após --format")?;
                    format = match fmt.as_str() {
                        "csv" => OutputFormat::Csv,
                        "json" => OutputFormat::Json,
                        "sql" => OutputFormat::Sql,
                        "md" | "markdown" => OutputFormat::Markdown,
                        other => return Err(format!("Formato desconhecido: {other}")),
                    };
                }
                "--help" | "-h" => {
                    return Err(
                        "Uso: ferrumdb-cli [--sqlite <arquivo> | --postgres | --mysql] [--host <h>] [--port <p>] [--db <d>] [--user <u>] [--password <pw>] [--tables] [--schema <tabela>] [--file <arquivo.sql>] [--query <SQL>] [--format csv|json|sql|md]"
                            .to_string(),
                    );
                }
                other => return Err(format!("Argumento desconhecido: {other}")),
            }
        }

        if !list_tables && schema_table.is_none() && file.is_none() && query.is_none() {
            return Err("Informe --tables, --schema <tabela>, --file <arquivo.sql> ou --query <SQL>.".to_string());
        }

        Ok(Self {
            driver,
            sqlite_path,
            host,
            port,
            database,
            user,
            password,
            query,
            file,
            schema_table,
            list_tables,
            format,
        })
    }

    pub fn to_connection_config(&self) -> Result<ConnectionConfig, String> {
        match self.driver {
            DriverKind::Sqlite => Ok(if self.sqlite_path == ":memory:" {
                ConnectionConfig::sqlite_in_memory("cli")
            } else {
                ConnectionConfig::sqlite_file("cli", &self.sqlite_path)
            }),
            DriverKind::PostgreSql => {
                let db = self
                    .database
                    .clone()
                    .ok_or("Informe --db <database> para PostgreSQL")?;
                Ok(ConnectionConfig::postgres(
                    "cli",
                    &self.host,
                    self.port.unwrap_or(5432),
                    db,
                    self.user.as_deref().unwrap_or("postgres"),
                    self.password.clone(),
                ))
            }
            DriverKind::MySql | DriverKind::MariaDb => {
                let db = self
                    .database
                    .clone()
                    .ok_or("Informe --db <database> para MySQL")?;
                Ok(ConnectionConfig::mysql(
                    "cli",
                    self.driver.clone(),
                    &self.host,
                    self.port.unwrap_or(3306),
                    db,
                    self.user.as_deref().unwrap_or("root"),
                    self.password.clone(),
                ))
            }
            _ => Err("Driver não suportado pela CLI".to_string()),
        }
    }
}

pub async fn run_cli(args: CliArgs) -> Result<String, String> {
    let mut registry = DriverRegistry::new();
    register_builtin_drivers(&mut registry);

    let cfg = args.to_connection_config()?;
    let driver = cfg.driver.clone();
    let ds = registry.connect(cfg).await.map_err(|e| e.to_string())?;
    let session = ds.open_session().await.map_err(|e| e.to_string())?;

    if args.list_tables {
        let tables = session.list_tables(None).await.map_err(|e| e.to_string())?;
        let names: Vec<String> = tables.into_iter().map(|t| t.name).collect();
        return Ok(names.join("\n"));
    }

    if let Some(table_name) = args.schema_table.as_deref() {
        let cols = session
            .list_columns(None, table_name)
            .await
            .map_err(|e| e.to_string())?;
        let idxs = session
            .list_indexes(None, table_name)
            .await
            .map_err(|e| e.to_string())?;
        let fks = session
            .list_foreign_keys(None, table_name)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(generate_table_ddl(&driver, None, table_name, &cols, &idxs, &fks));
    }

    let sql = match (args.file, args.query) {
        (Some(path), _) => std::fs::read_to_string(&path)
            .map_err(|e| format!("Falha ao ler arquivo '{path}': {e}"))?,
        (None, Some(q)) => q,
        (None, None) => String::new(),
    };
    let stmts = parse_script(&sql, &driver).map_err(|e| e.to_string())?;

    let mut last_rs = None;
    let mut affected = 0u64;
    for stmt in stmts {
        if stmt.kind == StatementKind::Query {
            let rs = session
                .query(&stmt.sql, None)
                .await
                .map_err(|e| e.to_string())?;
            last_rs = Some(rs);
        } else {
            let stats = session.execute(&stmt.sql).await.map_err(|e| e.to_string())?;
            affected += stats.rows_affected;
        }
    }

    match last_rs {
        Some(rs) => match args.format {
            OutputFormat::Csv => Ok(export_csv(&rs)),
            OutputFormat::Json => export_json(&rs).map_err(|e| e.to_string()),
            OutputFormat::Sql => Ok(export_sql_inserts("query_result", &rs)),
            OutputFormat::Markdown => Ok(export_markdown(&rs)),
        },
        None => Ok(format!("{affected} linhas afetadas.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runs_inline_sqlite_query_as_csv() {
        let args = CliArgs::parse([
            "--sqlite".into(),
            ":memory:".into(),
            "--query".into(),
            "CREATE TABLE t (id INT); INSERT INTO t VALUES (1); SELECT id FROM t;".into(),
            "--format".into(),
            "csv".into(),
        ])
        .unwrap();

        let out = run_cli(args).await.unwrap();
        assert_eq!(out, "id\n1\n");
    }

    #[test]
    fn parses_postgres_cli_flags() {
        let args = CliArgs::parse([
            "--postgres".into(),
            "--host".into(),
            "db.local".into(),
            "--port".into(),
            "5433".into(),
            "--db".into(),
            "app".into(),
            "--user".into(),
            "admin".into(),
            "--tables".into(),
        ])
        .unwrap();
        let cfg = args.to_connection_config().unwrap();
        assert_eq!(cfg.driver, DriverKind::PostgreSql);
        assert_eq!(cfg.port, Some(5433));
        assert_eq!(cfg.database.as_deref(), Some("app"));
    }

    #[tokio::test]
    async fn inspects_schema_ddl_and_markdown_format() {
        let args = CliArgs::parse([
            "--sqlite".into(),
            ":memory:".into(),
            "--query".into(),
            "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT); INSERT INTO items VALUES (1, 'ok'); SELECT id, name FROM items;".into(),
            "--format".into(),
            "md".into(),
        ])
        .unwrap();

        let out = run_cli(args).await.unwrap();
        assert_eq!(out, "| id | name |\n| --- | --- |\n| 1 | ok |\n");

        let schema_args = CliArgs::parse([
            "--sqlite".into(),
            ":memory:".into(),
            "--schema".into(),
            "missing_table".into(),
        ])
        .unwrap();
        assert_eq!(schema_args.schema_table.as_deref(), Some("missing_table"));
    }
}

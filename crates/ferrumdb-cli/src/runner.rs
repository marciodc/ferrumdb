use ferrumdb_core::{
    ConnectionConfig, DriverKind, DriverRegistry, export_csv, export_json, export_sql_inserts,
};
use ferrumdb_drivers::register_builtin_drivers;
use ferrumdb_sql::{StatementKind, parse_script};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Csv,
    Json,
    Sql,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliArgs {
    pub sqlite_path: String,
    pub query: Option<String>,
    pub list_tables: bool,
    pub format: OutputFormat,
}

impl CliArgs {
    pub fn parse<I>(iter: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut sqlite_path = ":memory:".to_string();
        let mut query = None;
        let mut list_tables = false;
        let mut format = OutputFormat::Csv;

        let mut args = iter.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--sqlite" => {
                    sqlite_path = args.next().ok_or("Faltou caminho após --sqlite")?;
                }
                "--query" | "-q" => {
                    query = Some(args.next().ok_or("Faltou SQL após --query")?);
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
                        other => return Err(format!("Formato desconhecido: {other}")),
                    };
                }
                "--help" | "-h" => {
                    return Err(
                        "Uso: ferrumdb-cli [--sqlite <arquivo>] [--tables] [--query <SQL>] [--format csv|json|sql]"
                            .to_string(),
                    );
                }
                other => return Err(format!("Argumento desconhecido: {other}")),
            }
        }

        if !list_tables && query.is_none() {
            return Err("Informe --tables ou --query <SQL>.".to_string());
        }

        Ok(Self {
            sqlite_path,
            query,
            list_tables,
            format,
        })
    }
}

pub async fn run_cli(args: CliArgs) -> Result<String, String> {
    let mut registry = DriverRegistry::new();
    register_builtin_drivers(&mut registry);

    let cfg = if args.sqlite_path == ":memory:" {
        ConnectionConfig::sqlite_in_memory("cli")
    } else {
        ConnectionConfig::sqlite_file("cli", &args.sqlite_path)
    };

    let ds = registry.connect(cfg).await.map_err(|e| e.to_string())?;
    let session = ds.open_session().await.map_err(|e| e.to_string())?;

    if args.list_tables {
        let tables = session.list_tables(None).await.map_err(|e| e.to_string())?;
        let names: Vec<String> = tables.into_iter().map(|t| t.name).collect();
        return Ok(names.join("\n"));
    }

    let sql = args.query.unwrap_or_default();
    let stmts = parse_script(&sql, &DriverKind::Sqlite).map_err(|e| e.to_string())?;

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
}

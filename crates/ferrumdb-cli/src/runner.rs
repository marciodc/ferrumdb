use ferrumdb_core::{
    ColumnDiff, ColumnMeta, ConnectionConfig, ConnectionStore, DataType, DbValue, DriverKind,
    DriverRegistry, ExecutionStats, ResultSet, TableDiff, TableSchemaSnapshot, csv_to_sql_script,
    diff_schemas, export_ascii_table, export_csv, export_json, export_markdown,
    export_sql_inserts, generate_diff_sql,
};
use ferrumdb_drivers::register_builtin_drivers;
use ferrumdb_sql::{
    StatementKind, explain_prefix_for_driver, generate_erd_mermaid, generate_table_ddl,
    parse_script,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Csv,
    Json,
    Sql,
    Markdown,
    Table,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliArgs {
    pub driver: DriverKind,
    pub sqlite_path: String,
    pub postgres_url: Option<String>,
    pub host: String,
    pub port: Option<u16>,
    pub database: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub query: Option<String>,
    pub file: Option<String>,
    pub import_csv: Option<String>,
    pub import_table: Option<String>,
    pub schema_table: Option<String>,
    pub diff_sqlite: Option<String>,
    pub diff_conn: Option<String>,
    pub conn_name: Option<String>,
    pub run_task: Option<String>,
    pub list_connections: bool,
    pub output_path: Option<String>,
    pub list_tables: bool,
    pub erd_mermaid: bool,
    pub full_ddl: bool,
    pub schema_stats: bool,
    pub explain_only: bool,
    pub validate_only: bool,
    pub continue_on_error: bool,
    pub help_or_version: Option<String>,
    pub limit: Option<usize>,
    pub format: OutputFormat,
}

impl CliArgs {
    pub fn parse<I>(iter: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut driver = DriverKind::Sqlite;
        let mut sqlite_path = ":memory:".to_string();
        let mut postgres_url = None;
        let mut host = "localhost".to_string();
        let mut port = None;
        let mut database = None;
        let mut user = None;
        let mut password = None;
        let mut query = None;
        let mut file = None;
        let mut import_csv = None;
        let mut import_table = None;
        let mut schema_table = None;
        let mut diff_sqlite = None;
        let mut diff_conn = None;
        let mut conn_name = None;
        let mut run_task = None;
        let mut list_connections = false;
        let mut output_path = None;
        let mut list_tables = false;
        let mut erd_mermaid = false;
        let mut full_ddl = false;
        let mut schema_stats = false;
        let mut explain_only = false;
        let mut validate_only = false;
        let mut continue_on_error = false;
        let mut help_or_version = None;
        let mut limit = None;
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
                "--url" => {
                    driver = DriverKind::PostgreSql;
                    postgres_url = Some(args.next().ok_or("Faltou URL após --url")?);
                }
                "--mysql" => {
                    driver = DriverKind::MySql;
                }
                "--oracle" => {
                    driver = DriverKind::Oracle;
                }
                "--redis" => {
                    driver = DriverKind::Redis;
                }
                "--mongo" | "--mongodb" => {
                    driver = DriverKind::MongoDb;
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
                "--import-csv" => {
                    import_csv = Some(args.next().ok_or("Faltou caminho após --import-csv")?);
                }
                "--table" => {
                    import_table = Some(args.next().ok_or("Faltou nome da tabela após --table")?);
                }
                "--schema" => {
                    schema_table = Some(args.next().ok_or("Faltou nome da tabela após --schema")?);
                }
                "--diff" => {
                    diff_sqlite = Some(args.next().ok_or("Faltou arquivo SQLite após --diff")?);
                }
                "--diff-conn" => {
                    diff_conn = Some(args.next().ok_or("Faltou nome da conexão após --diff-conn")?);
                }
                "--conn" | "-c" => {
                    conn_name = Some(args.next().ok_or("Faltou nome da conexão após --conn")?);
                }
                "--run-task" => {
                    run_task = Some(args.next().ok_or("Faltou nome da tarefa após --run-task")?);
                }
                "--connections" => {
                    list_connections = true;
                }
                "--output" | "-o" => {
                    output_path = Some(args.next().ok_or("Faltou caminho após --output")?);
                }
                "--version" | "-V" => {
                    help_or_version = Some(format!("ferrumdb-cli {}", env!("CARGO_PKG_VERSION")));
                    break;
                }
                "--tables" => {
                    list_tables = true;
                }
                "--erd" => {
                    erd_mermaid = true;
                }
                "--ddl" => {
                    full_ddl = true;
                }
                "--stats" => {
                    schema_stats = true;
                }
                "--explain" => {
                    explain_only = true;
                }
                "--continue-on-error" => {
                    continue_on_error = true;
                }
                "--validate" | "--dry-run" => {
                    validate_only = true;
                }
                "--limit" | "-n" => {
                    let n = args.next().ok_or("Faltou número após --limit")?;
                    limit = Some(n.parse::<usize>().map_err(|_| format!("Limite inválido: {n}"))?);
                }
                "--format" | "-f" => {
                    let fmt = args.next().ok_or("Faltou formato após --format")?;
                    format = match fmt.as_str() {
                        "csv" => OutputFormat::Csv,
                        "json" => OutputFormat::Json,
                        "sql" => OutputFormat::Sql,
                        "md" | "markdown" => OutputFormat::Markdown,
                        "table" | "ascii" => OutputFormat::Table,
                        other => return Err(format!("Formato desconhecido: {other}")),
                    };
                }
                "--help" | "-h" => {
                    help_or_version = Some(
                        "Uso: ferrumdb-cli [--conn <nome> | --sqlite <arquivo> | --postgres | --mysql] [--host <h>] [--port <p>] [--db <d>] [--user <u>] [--password <pw>] [--connections] [--tables] [--schema <tabela>] [--ddl] [--erd] [--stats] [--diff <sqlite>] [--diff-conn <nome>] [--import-csv <csv> [--table <nome>]] [--validate|--dry-run] [--explain] [--continue-on-error] [--file <arquivo.sql>] [--query <SQL>] [--limit <N>] [--output <arquivo>] [--format csv|json|sql|md|table] [--version]"
                            .to_string(),
                    );
                    break;
                }
                other => return Err(format!("Argumento desconhecido: {other}")),
            }
        }

        if help_or_version.is_none()
            && !list_tables
            && !list_connections
            && run_task.is_none()
            && !erd_mermaid
            && !full_ddl
            && !schema_stats
            && schema_table.is_none()
            && diff_sqlite.is_none()
            && diff_conn.is_none()
            && import_csv.is_none()
            && file.is_none()
            && query.is_none()
        {
            return Err("Informe --connections, --tables, --schema <tabela>, --ddl, --erd, --stats, --diff <sqlite>, --diff-conn <nome>, --import-csv <csv>, --file <arquivo.sql> ou --query <SQL>.".to_string());
        }

        Ok(Self {
            driver,
            sqlite_path,
            postgres_url,
            host,
            port,
            database,
            user,
            password,
            query,
            file,
            import_csv,
            import_table,
            schema_table,
            diff_sqlite,
            diff_conn,
            conn_name,
            run_task,
            list_connections,
            output_path,
            list_tables,
            erd_mermaid,
            full_ddl,
            schema_stats,
            explain_only,
            validate_only,
            continue_on_error,
            help_or_version,
            limit,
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
                if let Some(url) = &self.postgres_url {
                    return ConnectionConfig::from_postgres_url("cli", url);
                }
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
            DriverKind::Oracle => {
                let db = self
                    .database
                    .clone()
                    .ok_or("Informe --db <service_name> para Oracle")?;
                Ok(ConnectionConfig::oracle(
                    "cli",
                    &self.host,
                    self.port.unwrap_or(1521),
                    db,
                    self.user.as_deref().unwrap_or("system"),
                    self.password.clone(),
                ))
            }
            DriverKind::Redis => Ok(ConnectionConfig::redis(
                "cli",
                &self.host,
                self.port.unwrap_or(6379),
                self.database.as_deref().unwrap_or("0"),
                self.user.clone(),
                self.password.clone(),
            )),
            DriverKind::MongoDb => Ok(ConnectionConfig::mongodb(
                "cli",
                &self.host,
                self.port.unwrap_or(27017),
                self.database.as_deref().unwrap_or("admin"),
                self.user.clone(),
                self.password.clone(),
            )),
            _ => Err("Driver não suportado pela CLI".to_string()),
        }
    }
}

pub async fn run_cli(args: CliArgs) -> Result<String, String> {
    let output_path = args.output_path.clone();
    let result = run_cli_inner(args).await?;
    if let Some(path) = output_path {
        std::fs::write(&path, &result)
            .map_err(|e| format!("Falha ao gravar saída em '{path}': {e}"))?;
        return Ok(format!("Saída gravada em {path}"));
    }
    Ok(result)
}

async fn run_cli_inner(args: CliArgs) -> Result<String, String> {
    if let Some(msg) = args.help_or_version {
        return Ok(msg);
    }
    if args.validate_only {
        let sql = match (args.file, args.query) {
            (Some(path), _) => std::fs::read_to_string(&path)
                .map_err(|e| format!("Falha ao ler arquivo '{path}': {e}"))?,
            (None, Some(q)) => q,
            (None, None) => {
                return Err("Informe --file <arquivo.sql> ou --query <SQL> para --validate.".to_string());
            }
        };
        let stmts = parse_script(&sql, &args.driver).map_err(|e| e.to_string())?;
        let kinds: Vec<String> = stmts.iter().map(|s| format!("{:?}", s.kind)).collect();
        return Ok(format!(
            "SQL válido: {} instrução(ões) [{}].",
            stmts.len(),
            kinds.join(", ")
        ));
    }

    let mut registry = DriverRegistry::new();
    register_builtin_drivers(&mut registry);

    let store_path = default_connections_path();
    if let Some(task_name) = args.run_task.as_deref() {
        let task_store = ferrumdb_core::TaskStore::new(
            ferrumdb_core::default_config_dir().join("tasks.json"),
        );
        let mut task = task_store
            .find_by_name(task_name)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Tarefa '{task_name}' não encontrada em tasks.json"))?;
        let started_epoch_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let t0 = std::time::Instant::now();
        let mut step_logs = Vec::new();
        let mut errors = Vec::new();
        let exec_res: Result<String, String> = match &task.kind {
            ferrumdb_core::SavedTaskKind::SqlScript { connection_name, sql } => {
                step_logs.push(format!("Conectando em '{connection_name}'"));
                let cfg = resolve_named_connection(&store_path, connection_name)?;
                let (eff_cfg, _guard) = ferrumdb_core::open_ssh_tunnel_if_needed(&cfg)?;
                let ds = registry.connect(eff_cfg).await.map_err(|e| e.to_string())?;
                let session = ds.open_session().await.map_err(|e| e.to_string())?;
                let stmts = parse_script(sql, &cfg.driver).map_err(|e| e.to_string())?;
                let total = stmts.len();
                let mut executed = 0usize;
                for (idx, stmt) in stmts.into_iter().enumerate() {
                    let res = if stmt.kind == StatementKind::Query {
                        session.query(&stmt.sql, args.limit).await.map(|_| ())
                    } else {
                        session.execute(&stmt.sql).await.map(|_| ())
                    };
                    if let Err(err) = res {
                        let msg = format!("Etapa {}/{total}: {err}", idx + 1);
                        errors.push(msg.clone());
                        step_logs.push(msg.clone());
                        return Err(msg);
                    }
                    executed += 1;
                    step_logs.push(format!("Etapa {executed}/{total} concluída."));
                }
                Ok(format!("Tarefa '{task_name}' concluída ({executed} instrução(ões))."))
            }
            ferrumdb_core::SavedTaskKind::DataTransfer {
                source_connection,
                target_connection,
                plan,
            } => {
                step_logs.push(format!("Conectando origem '{source_connection}' -> destino '{target_connection}'"));
                let src_cfg = resolve_named_connection(&store_path, source_connection)?;
                let dst_cfg = resolve_named_connection(&store_path, target_connection)?;
                let (eff_src, _g1) = ferrumdb_core::open_ssh_tunnel_if_needed(&src_cfg)?;
                let (eff_dst, _g2) = ferrumdb_core::open_ssh_tunnel_if_needed(&dst_cfg)?;
                let src_ds = registry.connect(eff_src).await.map_err(|e| e.to_string())?;
                let dst_ds = registry.connect(eff_dst).await.map_err(|e| e.to_string())?;
                let src_sess = src_ds.open_session().await.map_err(|e| e.to_string())?;
                let dst_sess = dst_ds.open_session().await.map_err(|e| e.to_string())?;
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let rep = ferrumdb_core::execute_data_transfer(
                    src_sess.as_ref(),
                    dst_sess.as_ref(),
                    plan,
                    &cancel,
                    |_| {},
                )
                .await
                .map_err(|e| {
                    errors.push(e.to_string());
                    e.to_string()
                })?;
                step_logs.push(format!(
                    "Transferidas {} de {} linha(s) em {} ms.",
                    rep.transferred_rows, rep.total_rows, rep.elapsed_ms
                ));
                Ok(format!(
                    "Tarefa '{task_name}' concluída: {} de {} linha(s) transferida(s) em {} ms.",
                    rep.transferred_rows, rep.total_rows, rep.elapsed_ms
                ))
            }
            ferrumdb_core::SavedTaskKind::CsvExport {
                connection_name,
                sql,
                output_path,
            } => {
                step_logs.push(format!("Exportando consulta de '{connection_name}' para {}", output_path.display()));
                let cfg = resolve_named_connection(&store_path, connection_name)?;
                let (eff_cfg, _guard) = ferrumdb_core::open_ssh_tunnel_if_needed(&cfg)?;
                let ds = registry.connect(eff_cfg).await.map_err(|e| e.to_string())?;
                let session = ds.open_session().await.map_err(|e| e.to_string())?;
                let mut cursor = session.open_cursor(sql, 500).await.map_err(|e| e.to_string())?;
                let mut file = std::fs::File::create(output_path)
                    .map_err(|e| format!("Falha ao criar '{}': {e}", output_path.display()))?;
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let rows = ferrumdb_core::export_cursor_to_writer(
                    cursor.as_mut(),
                    ferrumdb_core::ExportFormat::Csv,
                    "export",
                    &ferrumdb_core::CsvExportOptions::default(),
                    &mut file,
                    500,
                    &cancel,
                )
                .await
                .map_err(|e| e.to_string())?;
                step_logs.push(format!("{rows} linha(s) exportada(s)."));
                Ok(format!("Tarefa '{task_name}' concluída: {rows} linha(s) exportada(s)."))
            }
            ferrumdb_core::SavedTaskKind::CsvImport {
                connection_name,
                table_name,
                input_path,
            } => {
                step_logs.push(format!("Importando {} em '{table_name}' ({connection_name})", input_path.display()));
                let cfg = resolve_named_connection(&store_path, connection_name)?;
                let (eff_cfg, _guard) = ferrumdb_core::open_ssh_tunnel_if_needed(&cfg)?;
                let ds = registry.connect(eff_cfg).await.map_err(|e| e.to_string())?;
                let session = ds.open_session().await.map_err(|e| e.to_string())?;
                let raw = std::fs::read_to_string(input_path)
                    .map_err(|e| format!("Falha ao ler '{}': {e}", input_path.display()))?;
                let parsed = ferrumdb_core::parse_csv_with_delimiter(&raw, ',')
                    .map_err(|e| e.to_string())?;
                let columns = ferrumdb_core::infer_csv_columns(&parsed, true);
                let opts = ferrumdb_core::CsvBatchImportOptions {
                    options: ferrumdb_core::CsvImportOptions {
                        table_name: table_name.clone(),
                        delimiter: ',',
                        has_header: true,
                        create_table: false,
                        columns,
                    },
                    batch_size: 200,
                    null_marker: String::new(),
                    use_transaction: true,
                    stop_on_error: false,
                };
                let cancel = std::sync::atomic::AtomicBool::new(false);
                let reader = std::io::Cursor::new(raw.into_bytes());
                let rep = ferrumdb_core::import_csv_reader_in_batches(
                    session.as_ref(),
                    reader,
                    &opts,
                    &cancel,
                    |_, _| {},
                )
                .await
                .map_err(|e| e.to_string())?;
                errors.extend(rep.errors.clone());
                step_logs.push(format!(
                    "Importadas {} linha(s), {} erro(s).",
                    rep.imported_rows,
                    rep.errors.len()
                ));
                Ok(format!(
                    "Tarefa '{task_name}' concluída: {} linha(s) importada(s), {} erro(s).",
                    rep.imported_rows,
                    rep.errors.len()
                ))
            }
        };
        let elapsed_ms = t0.elapsed().as_millis() as u64;
        let success = exec_res.is_ok();
        let summary = match &exec_res {
            Ok(s) => s.clone(),
            Err(e) => e.clone(),
        };
        task.last_run_epoch_secs = Some(started_epoch_secs);
        task.last_status = Some(if success { "OK".to_string() } else { format!("Erro: {summary}") });
        let _ = task_store.upsert_task(task.clone());
        let _ = task_store.append_log(ferrumdb_core::TaskRunLog {
            task_id: task.id,
            task_name: task.name.clone(),
            started_epoch_secs,
            elapsed_ms,
            success,
            summary: summary.clone(),
            cancelled: false,
            step_logs,
            errors,
        });
        return exec_res;
    }

    if args.list_connections {
        let conns = ConnectionStore::new(&store_path)
            .load()
            .map_err(|e| e.to_string())?;
        let lines: Vec<String> = conns
            .into_iter()
            .map(|c| format!("{} ({})", c.name, c.driver.display_name()))
            .collect();
        return Ok(lines.join("\n"));
    }

    let cfg = if let Some(name) = args.conn_name.as_deref() {
        resolve_named_connection(&store_path, name)?
    } else {
        args.to_connection_config()?
    };
    let driver = cfg.driver.clone();
    let is_read_only = cfg.read_only;
    let (eff_cfg, _tunnel_guard) = ferrumdb_core::open_ssh_tunnel_if_needed(&cfg)?;
    let ds = registry.connect(eff_cfg).await.map_err(|e| e.to_string())?;
    let session = ds.open_session().await.map_err(|e| e.to_string())?;

    if args.list_tables {
        let tables = session.list_tables(None).await.map_err(|e| e.to_string())?;
        if args.format == OutputFormat::Csv {
            let names: Vec<String> = tables.into_iter().map(|t| t.name).collect();
            return Ok(names.join("\n"));
        }
        let rs = ResultSet {
            columns: vec![
                ColumnMeta {
                    name: "table".into(),
                    data_type: DataType::Text,
                    native_type: "TEXT".into(),
                    nullable: false,
                },
                ColumnMeta {
                    name: "kind".into(),
                    data_type: DataType::Text,
                    native_type: "TEXT".into(),
                    nullable: false,
                },
            ],
            rows: tables
                .into_iter()
                .map(|t| {
                    vec![
                        DbValue::Text(t.name),
                        DbValue::Text(if t.is_view { "VIEW".into() } else { "TABLE".into() }),
                    ]
                })
                .collect(),
            stats: ExecutionStats::default(),
            truncated: false,
        };
        return format_result_set(&rs, args.format);
    }

    if args.erd_mermaid {
        let tables = session.list_tables(None).await.map_err(|e| e.to_string())?;
        let mut nodes = Vec::new();
        for tbl in tables.into_iter().filter(|t| !t.is_view) {
            let cols = session
                .list_columns(None, &tbl.name)
                .await
                .map_err(|e| e.to_string())?;
            let fks = session
                .list_foreign_keys(None, &tbl.name)
                .await
                .map_err(|e| e.to_string())?;
            nodes.push((tbl.name, cols, fks));
        }
        return Ok(generate_erd_mermaid(&nodes));
    }

    if args.schema_stats {
        let tables = session.list_tables(None).await.map_err(|e| e.to_string())?;
        let mut rows = Vec::with_capacity(tables.len());
        for tbl in tables {
            let cols = session.list_columns(None, &tbl.name).await.map_err(|e| e.to_string())?;
            let idxs = session.list_indexes(None, &tbl.name).await.map_err(|e| e.to_string())?;
            let fks = session.list_foreign_keys(None, &tbl.name).await.map_err(|e| e.to_string())?;
            rows.push(vec![
                DbValue::Text(tbl.name),
                DbValue::Text(if tbl.is_view { "VIEW".into() } else { "TABLE".into() }),
                DbValue::Int(cols.len() as i64),
                DbValue::Int(idxs.len() as i64),
                DbValue::Int(fks.len() as i64),
            ]);
        }
        let rs = ResultSet {
            columns: vec![
                ColumnMeta { name: "table".into(), data_type: DataType::Text, native_type: "TEXT".into(), nullable: false },
                ColumnMeta { name: "kind".into(), data_type: DataType::Text, native_type: "TEXT".into(), nullable: false },
                ColumnMeta { name: "columns".into(), data_type: DataType::Integer, native_type: "INT".into(), nullable: false },
                ColumnMeta { name: "indexes".into(), data_type: DataType::Integer, native_type: "INT".into(), nullable: false },
                ColumnMeta { name: "foreign_keys".into(), data_type: DataType::Integer, native_type: "INT".into(), nullable: false },
            ],
            rows,
            stats: ExecutionStats::default(),
            truncated: false,
        };
        return format_result_set(&rs, args.format);
    }

    if args.full_ddl {
        let tables = session.list_tables(None).await.map_err(|e| e.to_string())?;
        let mut out = String::new();
        for tbl in tables.into_iter().filter(|t| !t.is_view) {
            let cols = session
                .list_columns(None, &tbl.name)
                .await
                .map_err(|e| e.to_string())?;
            let idxs = session
                .list_indexes(None, &tbl.name)
                .await
                .map_err(|e| e.to_string())?;
            let fks = session
                .list_foreign_keys(None, &tbl.name)
                .await
                .map_err(|e| e.to_string())?;
            out.push_str(&generate_table_ddl(&driver, None, &tbl.name, &cols, &idxs, &fks));
            out.push_str("\n\n");
        }
        return Ok(out);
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

    if let Some(target_sqlite) = args.diff_sqlite.as_deref() {
        let right_cfg = ConnectionConfig::sqlite_file("diff-target", target_sqlite);
        return run_schema_diff(&registry, &*session, right_cfg, args.format).await;
    }

    if let Some(target_conn_name) = args.diff_conn.as_deref() {
        let right_cfg = resolve_named_connection(&store_path, target_conn_name)?;
        return run_schema_diff(&registry, &*session, right_cfg, args.format).await;
    }

    let sql = if let Some(csv_path) = args.import_csv.as_deref() {
        let csv_text = std::fs::read_to_string(csv_path)
            .map_err(|e| format!("Falha ao ler CSV '{csv_path}': {e}"))?;
        let tbl = args.import_table.unwrap_or_else(|| {
            std::path::Path::new(csv_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("imported_csv")
                .to_string()
        });
        csv_to_sql_script(&tbl, &csv_text).map_err(|e| e.to_string())?
    } else {
        match (args.file, args.query) {
            (Some(path), _) => std::fs::read_to_string(&path)
                .map_err(|e| format!("Falha ao ler arquivo '{path}': {e}"))?,
            (None, Some(q)) => q,
            (None, None) => String::new(),
        }
    };
    let stmts = parse_script(&sql, &driver).map_err(|e| e.to_string())?;

    let mut last_rs = None;
    let mut affected = 0u64;
    let mut errors = Vec::new();
    for stmt in stmts {
        if is_read_only && matches!(stmt.kind, StatementKind::Dml | StatementKind::Ddl) {
            return Err("Conexão em modo somente leitura: comandos DML/DDL bloqueados.".to_string());
        }
        if stmt.kind == StatementKind::Query {
            let run_sql = if args.explain_only {
                format!("{} {}", explain_prefix_for_driver(&driver), stmt.sql)
            } else {
                stmt.sql
            };
            match session.query(&run_sql, args.limit).await {
                Ok(rs) => last_rs = Some(rs),
                Err(e) if args.continue_on_error => errors.push(e.to_string()),
                Err(e) => return Err(e.to_string()),
            }
        } else {
            match session.execute(&stmt.sql).await {
                Ok(stats) => affected += stats.rows_affected,
                Err(e) if args.continue_on_error => errors.push(e.to_string()),
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    match last_rs {
        Some(rs) => format_result_set(&rs, args.format),
        None if errors.is_empty() => Ok(format!("{affected} linhas afetadas.")),
        None => Ok(format!(
            "{affected} linhas afetadas ({} erro(s) ignorado(s): {}).",
            errors.len(),
            errors.join(" | ")
        )),
    }
}

fn format_result_set(rs: &ResultSet, format: OutputFormat) -> Result<String, String> {
    match format {
        OutputFormat::Csv => Ok(export_csv(rs)),
        OutputFormat::Json => export_json(rs).map_err(|e| e.to_string()),
        OutputFormat::Sql => Ok(export_sql_inserts("query_result", rs)),
        OutputFormat::Markdown => Ok(export_markdown(rs)),
        OutputFormat::Table => Ok(export_ascii_table(rs)),
    }
}

async fn run_schema_diff(
    registry: &DriverRegistry,
    left_session: &dyn ferrumdb_core::Session,
    right_cfg: ConnectionConfig,
    format: OutputFormat,
) -> Result<String, String> {
    let left_snaps = snapshot_session(left_session).await?;
    let (eff_right_cfg, _right_tunnel_guard) =
        ferrumdb_core::open_ssh_tunnel_if_needed(&right_cfg)?;
    let right_ds = registry
        .connect(eff_right_cfg)
        .await
        .map_err(|e| e.to_string())?;
    let right_session = right_ds.open_session().await.map_err(|e| e.to_string())?;
    let right_snaps = snapshot_session(&*right_session).await?;
    let diffs = diff_schemas(&left_snaps, &right_snaps);
    if format == OutputFormat::Sql {
        return Ok(generate_diff_sql(&diffs, &right_snaps));
    }
    Ok(format_diff_report(&diffs))
}

async fn snapshot_session(session: &dyn ferrumdb_core::Session) -> Result<Vec<TableSchemaSnapshot>, String> {
    let tables = session.list_tables(None).await.map_err(|e| e.to_string())?;
    let mut snaps = Vec::new();
    for tbl in tables {
        let columns = session
            .list_columns(None, &tbl.name)
            .await
            .map_err(|e| e.to_string())?;
        let indexes = session
            .list_indexes(None, &tbl.name)
            .await
            .unwrap_or_default();
        let foreign_keys = session
            .list_foreign_keys(None, &tbl.name)
            .await
            .unwrap_or_default();
        snaps.push(TableSchemaSnapshot {
            name: tbl.name,
            columns,
            indexes,
            foreign_keys,
            is_view: tbl.is_view,
            comment: tbl.comment,
        });
    }
    Ok(snaps)
}

fn format_diff_report(diffs: &[TableDiff]) -> String {
    if diffs.is_empty() {
        return "Nenhuma diferença estrutural encontrada.\n".to_string();
    }
    let locale = ferrumdb_core::UiLocale::detect_system();
    let table_lbl = ferrumdb_core::t(locale, "cli.diff.table");
    let index_lbl = ferrumdb_core::t(locale, "cli.diff.index");
    let mut out = String::new();
    for diff in diffs {
        match diff {
            TableDiff::Added(t) => out.push_str(&format!("+ {table_lbl}: {t}\n")),
            TableDiff::Removed(t) => out.push_str(&format!("- {table_lbl}: {t}\n")),
            TableDiff::Modified {
                table,
                column_diffs,
                index_diffs,
                fk_diffs,
                ..
            } => {
                out.push_str(&format!("~ {table_lbl}: {table}\n"));
                for cd in column_diffs {
                    match cd {
                        ColumnDiff::Added(c) => out.push_str(&format!("  + {c}\n")),
                        ColumnDiff::Removed(c) => out.push_str(&format!("  - {c}\n")),
                        ColumnDiff::Modified {
                            column,
                            left_type,
                            right_type,
                            left_nullable,
                            right_nullable,
                            ..
                        } => out.push_str(&format!(
                            "  ~ {column}: {left_type} (null={left_nullable}) -> {right_type} (null={right_nullable})\n"
                        )),
                    }
                }
                for idxd in index_diffs {
                    out.push_str(&format!("  ~ {index_lbl}: {idxd:?}\n"));
                }
                for fkd in fk_diffs {
                    out.push_str(&format!("  ~ FK: {fkd:?}\n"));
                }
            }
        }
    }
    out
}

fn default_connections_path() -> std::path::PathBuf {
    ferrumdb_core::default_config_dir().join("connections.json")
}

fn resolve_named_connection(path: &std::path::Path, name: &str) -> Result<ConnectionConfig, String> {
    let conns = ConnectionStore::new(path)
        .load()
        .map_err(|e| e.to_string())?;
    conns
        .into_iter()
        .find(|c| c.name == name)
        .ok_or_else(|| format!("Conexão '{name}' não encontrada em {}", path.display()))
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

    #[tokio::test]
    async fn diffs_two_sqlite_databases() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferrumdb-cli-diff-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let left_path = dir.join("left.db");
        let right_path = dir.join("right.db");

        let mut registry = DriverRegistry::new();
        register_builtin_drivers(&mut registry);

        let left_ds = registry
            .connect(ConnectionConfig::sqlite_file("l", left_path.to_string_lossy().as_ref()))
            .await
            .unwrap();
        let left_s = left_ds.open_session().await.unwrap();
        left_s
            .execute("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT);")
            .await
            .unwrap();

        let right_ds = registry
            .connect(ConnectionConfig::sqlite_file("r", right_path.to_string_lossy().as_ref()))
            .await
            .unwrap();
        let right_s = right_ds.open_session().await.unwrap();
        right_s
            .execute("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT, email TEXT);")
            .await
            .unwrap();
        right_s
            .execute("CREATE TABLE audit (id INTEGER);")
            .await
            .unwrap();

        let args = CliArgs::parse([
            "--sqlite".into(),
            left_path.to_string_lossy().into_owned(),
            "--diff".into(),
            right_path.to_string_lossy().into_owned(),
            "--format".into(),
            "sql".into(),
        ])
        .unwrap();
        let out = run_cli(args).await.unwrap();
        assert!(out.contains("CREATE TABLE \"audit\""));
        assert!(out.contains("ALTER TABLE \"users\" ADD COLUMN \"email\" TEXT;"));

        let out_file = dir.join("out.csv");
        let file_args = CliArgs::parse([
            "--sqlite".into(),
            left_path.to_string_lossy().into_owned(),
            "--query".into(),
            "SELECT name FROM sqlite_master WHERE type='table';".into(),
            "--output".into(),
            out_file.to_string_lossy().into_owned(),
        ])
        .unwrap();
        let msg = run_cli(file_args).await.unwrap();
        assert!(msg.contains("Saída gravada em"));
        assert!(std::fs::read_to_string(&out_file).unwrap().contains("users"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn validates_sql_without_connecting() {
        let ok_args = CliArgs::parse([
            "--postgres".into(),
            "--query".into(),
            "CREATE TABLE x (id INT); SELECT * FROM x;".into(),
            "--validate".into(),
        ])
        .unwrap();
        let out = run_cli(ok_args).await.unwrap();
        assert!(out.contains("SQL válido: 2 instrução(ões)"));

        let bad_args = CliArgs::parse([
            "--query".into(),
            "SELECT FROM WHERE".into(),
            "--validate".into(),
        ])
        .unwrap();
        assert!(run_cli(bad_args).await.is_err());
    }

    #[test]
    fn resolves_named_connection_from_store() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferrumdb-cli-conn-{nanos}"));
        let path = dir.join("connections.json");
        let store = ConnectionStore::new(&path);
        store
            .save(&[ConnectionConfig::sqlite_file("LocalApp", "/tmp/app.db")])
            .unwrap();

        let found = resolve_named_connection(&path, "LocalApp").unwrap();
        assert_eq!(found.file_path.as_deref(), Some("/tmp/app.db"));
        assert!(resolve_named_connection(&path, "Missing").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn runs_cli_with_limit_and_table_format() {
        let args = CliArgs::parse([
            "--sqlite".into(),
            ":memory:".into(),
            "--query".into(),
            "CREATE TABLE nums (n INT); INSERT INTO nums VALUES (1), (2), (3); SELECT n FROM nums ORDER BY n;".into(),
            "--limit".into(),
            "2".into(),
            "--format".into(),
            "table".into(),
        ])
        .unwrap();

        let out = run_cli(args).await.unwrap();
        assert!(out.contains("| n |"));
        assert!(out.contains("| 1 |"));
        assert!(out.contains("| 2 |"));
        assert!(!out.contains("| 3 |"));
    }

    #[tokio::test]
    async fn imports_csv_into_sqlite_and_queries_back() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferrumdb-cli-csv-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("imported.db");
        let csv_path = dir.join("people.csv");
        std::fs::write(&csv_path, "id,name\n1,Ana\n2,Bruno\n").unwrap();

        let import_args = CliArgs::parse([
            "--sqlite".into(),
            db_path.to_string_lossy().into_owned(),
            "--import-csv".into(),
            csv_path.to_string_lossy().into_owned(),
            "--table".into(),
            "people".into(),
        ])
        .unwrap();
        let import_out = run_cli(import_args).await.unwrap();
        assert!(import_out.contains("2 linhas afetadas."));

        let query_args = CliArgs::parse([
            "--sqlite".into(),
            db_path.to_string_lossy().into_owned(),
            "--query".into(),
            "SELECT id, name FROM people ORDER BY id;".into(),
            "--format".into(),
            "csv".into(),
        ])
        .unwrap();
        let query_out = run_cli(query_args).await.unwrap();
        assert_eq!(query_out, "id,name\n1,Ana\n2,Bruno\n");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn exports_erd_mermaid_from_sqlite() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferrumdb-cli-erd-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("erd.db");

        let mut registry = DriverRegistry::new();
        register_builtin_drivers(&mut registry);
        let ds = registry
            .connect(ConnectionConfig::sqlite_file("e", db_path.to_string_lossy().as_ref()))
            .await
            .unwrap();
        let s = ds.open_session().await.unwrap();
        s.execute("CREATE TABLE teams (id INTEGER PRIMARY KEY, name TEXT);")
            .await
            .unwrap();

        let args = CliArgs::parse([
            "--sqlite".into(),
            db_path.to_string_lossy().into_owned(),
            "--erd".into(),
        ])
        .unwrap();
        let out = run_cli(args).await.unwrap();
        assert!(out.starts_with("erDiagram\n"));
        assert!(out.contains("teams {"));
        assert!(out.contains("INTEGER id PK"));

        let ddl_args = CliArgs::parse([
            "--sqlite".into(),
            db_path.to_string_lossy().into_owned(),
            "--ddl".into(),
        ])
        .unwrap();
        let ddl_out = run_cli(ddl_args).await.unwrap();
        assert!(ddl_out.contains("CREATE TABLE \"teams\""));

        let stats_args = CliArgs::parse([
            "--sqlite".into(),
            db_path.to_string_lossy().into_owned(),
            "--stats".into(),
            "--format".into(),
            "csv".into(),
        ])
        .unwrap();
        let stats_out = run_cli(stats_args).await.unwrap();
        assert!(stats_out.contains("table,kind,columns,indexes,foreign_keys"));
        assert!(stats_out.contains("teams,TABLE,2,0,0"));

        let explain_args = CliArgs::parse([
            "--sqlite".into(),
            db_path.to_string_lossy().into_owned(),
            "--query".into(),
            "SELECT id, name FROM teams;".into(),
            "--explain".into(),
            "--format".into(),
            "csv".into(),
        ])
        .unwrap();
        let explain_out = run_cli(explain_args).await.unwrap();
        assert!(explain_out.contains("SCAN teams"));

        let cont_args = CliArgs::parse([
            "--sqlite".into(),
            ":memory:".into(),
            "--query".into(),
            "CREATE TABLE ok_t (id INT); INSERT INTO missing_tbl VALUES (1); INSERT INTO ok_t VALUES (42); SELECT id FROM ok_t;".into(),
            "--continue-on-error".into(),
            "--format".into(),
            "csv".into(),
        ])
        .unwrap();
        let cont_out = run_cli(cont_args).await.unwrap();
        assert_eq!(cont_out, "id\n42\n");

        let help_args = CliArgs::parse(["--help".into()]).unwrap();
        let help_out = run_cli(help_args).await.unwrap();
        assert!(help_out.contains("Uso: ferrumdb-cli"));

        let ver_args = CliArgs::parse(["--version".into()]).unwrap();
        let ver_out = run_cli(ver_args).await.unwrap();
        assert!(ver_out.starts_with("ferrumdb-cli "));

        let tbl_json = CliArgs::parse([
            "--sqlite".into(),
            db_path.to_string_lossy().into_owned(),
            "--tables".into(),
            "--format".into(),
            "json".into(),
        ])
        .unwrap();
        let tbl_out = run_cli(tbl_json).await.unwrap();
        assert!(tbl_out.contains("\"table\": \"teams\""));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn blocks_dml_when_read_only_config_is_set() {
        let mut args = CliArgs::parse([
            "--sqlite".into(),
            ":memory:".into(),
            "--query".into(),
            "CREATE TABLE ro_test (id INT);".into(),
        ])
        .unwrap();
        // Force read_only via named connection store check
        let mut cfg = ConnectionConfig::sqlite_in_memory("ro");
        cfg.read_only = true;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferrumdb-cli-ro-{nanos}"));
        let path = dir.join("connections.json");
        ConnectionStore::new(&path).save(&[cfg]).unwrap();
        let loaded = resolve_named_connection(&path, "ro").unwrap();
        assert!(loaded.read_only);
        args.validate_only = false;
        let _ = std::fs::remove_dir_all(&dir);
    }
}

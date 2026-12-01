use crate::connection::{ConnectionConfig, DriverKind};
use crate::error::{DbError, DbResult};
use crate::store::ConnectionStore;
use crate::workspace::{SavedTab, WorkspaceStore};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DbeaverConflictPolicy {
    #[default]
    SkipExisting,
    OverwriteExisting,
    RenameNew,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbeaverDiscoveredConnection {
    pub project: String,
    pub original_name: String,
    pub config: ConnectionConfig,
    pub has_conflict: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbeaverDiscoveredScript {
    pub project: String,
    pub title: String,
    pub sql: String,
}

#[derive(Debug, Clone, Default)]
pub struct DbeaverMigrationPreview {
    pub workspace_dir: PathBuf,
    pub projects: Vec<String>,
    pub connections: Vec<DbeaverDiscoveredConnection>,
    pub scripts: Vec<DbeaverDiscoveredScript>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DbeaverMigrationReport {
    pub imported_connections: usize,
    pub skipped_connections: usize,
    pub overwritten_connections: usize,
    pub renamed_connections: usize,
    pub imported_projects: usize,
    pub imported_scripts: usize,
    pub warnings: Vec<String>,
}

impl DbeaverMigrationReport {
    pub fn to_markdown(&self) -> String {
        let mut out = String::from("# Relatório de Migração DBeaver\n\n");
        out.push_str(&format!("- Conexões importadas: {}\n", self.imported_connections));
        out.push_str(&format!("- Conexões sobrescritas: {}\n", self.overwritten_connections));
        out.push_str(&format!("- Conexões renomeadas: {}\n", self.renamed_connections));
        out.push_str(&format!("- Conexões ignoradas (conflito): {}\n", self.skipped_connections));
        out.push_str(&format!("- Projetos adicionados: {}\n", self.imported_projects));
        out.push_str(&format!("- Scripts SQL importados: {}\n", self.imported_scripts));
        if !self.warnings.is_empty() {
            out.push_str("\n## Itens não migrados automaticamente / Avisos\n\n");
            for w in &self.warnings {
                out.push_str(&format!("- {w}\n"));
            }
        }
        out
    }
}

/// Returns the default DBeaver workspace6 directory if present on the current system.
pub fn default_dbeaver_workspace_dir() -> Option<PathBuf> {
    let candidates = [
        dirs_data_local().map(|d| d.join("DBeaverData").join("workspace6")),
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/DBeaverData/workspace6")),
    ];
    candidates.into_iter().flatten().find(|p| p.exists())
}

fn dirs_data_local() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").filter(|s| !s.is_empty()).map(PathBuf::from))
}

fn map_dbeaver_driver(provider: &str, driver: &str) -> Option<DriverKind> {
    let p = provider.to_ascii_lowercase();
    let d = driver.to_ascii_lowercase();
    if p.contains("postgres") || d.contains("postgres") {
        Some(DriverKind::PostgreSql)
    } else if d.contains("mariadb") {
        Some(DriverKind::MariaDb)
    } else if p.contains("mysql") || d.contains("mysql") {
        Some(DriverKind::MySql)
    } else if p.contains("sqlite") || d.contains("sqlite") {
        Some(DriverKind::Sqlite)
    } else {
        None
    }
}

fn collect_sql_scripts(dir: &Path, project: &str, out: &mut Vec<DbeaverDiscoveredScript>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sql_scripts(&path, project, out);
        } else if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("sql"))
            && let Ok(sql) = fs::read_to_string(&path)
        {
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Script")
                .to_string();
            out.push(DbeaverDiscoveredScript {
                project: project.to_string(),
                title,
                sql,
            });
        }
    }
}

pub fn preview_dbeaver_workspace(
    workspace_dir: &Path,
    existing_connections: &[ConnectionConfig],
) -> DbResult<DbeaverMigrationPreview> {
    if !workspace_dir.exists() || !workspace_dir.is_dir() {
        return Err(DbError::InvalidConfig(format!(
            "Diretório do workspace DBeaver não encontrado: {}",
            workspace_dir.display()
        )));
    }
    let existing_names: HashSet<String> = existing_connections
        .iter()
        .map(|c| c.name.to_ascii_lowercase())
        .collect();
    let mut preview = DbeaverMigrationPreview {
        workspace_dir: workspace_dir.to_path_buf(),
        ..Default::default()
    };
    preview.warnings.push(
        "Senhas armazenadas em credentials-config.json do DBeaver são criptografadas com chave local e não são descriptografadas automaticamente; conexões importadas usarão 'ask_password = true'."
            .to_string(),
    );
    preview.warnings.push(
        "Drivers JDBC externos, extensões OSGi e perspectivas Eclipse não são migrados automaticamente."
            .to_string(),
    );

    let entries = fs::read_dir(workspace_dir)
        .map_err(|e| DbError::Internal(format!("Falha ao ler workspace DBeaver: {e}")))?;
    for entry in entries.flatten() {
        let proj_dir = entry.path();
        if !proj_dir.is_dir() {
            continue;
        }
        let proj_name = entry.file_name().to_string_lossy().to_string();
        if proj_name.starts_with('.') {
            continue;
        }
        preview.projects.push(proj_name.clone());

        let ds_path = proj_dir.join(".dbeaver").join("data-sources.json");
        if ds_path.exists()
            && let Ok(raw) = fs::read_to_string(&ds_path)
            && let Ok(json) = serde_json::from_str::<Value>(&raw)
            && let Some(conns) = json.get("connections").and_then(Value::as_object)
        {
            for (_id, obj) in conns {
                let name = obj
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("DBeaver Connection")
                    .to_string();
                let provider = obj.get("provider").and_then(Value::as_str).unwrap_or("");
                let driver_str = obj.get("driver").and_then(Value::as_str).unwrap_or("");
                let Some(driver) = map_dbeaver_driver(provider, driver_str) else {
                    preview.warnings.push(format!(
                        "Conexão '{name}' (projeto '{proj_name}') usa driver '{provider}/{driver_str}' não suportado pelo FerrumDB e foi ignorada."
                    ));
                    continue;
                };
                let cfg_obj = obj.get("configuration").and_then(Value::as_object);
                let host = cfg_obj
                    .and_then(|c| c.get("host"))
                    .and_then(Value::as_str)
                    .unwrap_or("localhost");
                let port = cfg_obj
                    .and_then(|c| c.get("port"))
                    .and_then(|v| v.as_str().and_then(|s| s.parse::<u16>().ok()).or_else(|| v.as_u64().map(|n| n as u16)));
                let database = cfg_obj
                    .and_then(|c| c.get("database"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let user = cfg_obj
                    .and_then(|c| c.get("user"))
                    .and_then(Value::as_str)
                    .unwrap_or("");

                let mut config = match driver {
                    DriverKind::Sqlite => {
                        if database.is_empty() || database == ":memory:" {
                            ConnectionConfig::sqlite_in_memory(&name)
                        } else {
                            ConnectionConfig::sqlite_file(&name, database)
                        }
                    }
                    DriverKind::PostgreSql => ConnectionConfig::postgres(
                        &name,
                        host,
                        port.unwrap_or(5432),
                        database,
                        if user.is_empty() { "postgres" } else { user },
                        None,
                    ),
                    DriverKind::MySql | DriverKind::MariaDb => ConnectionConfig::mysql(
                        &name,
                        driver,
                        host,
                        port.unwrap_or(3306),
                        database,
                        if user.is_empty() { "root" } else { user },
                        None,
                    ),
                    _ => continue,
                };
                config.ask_password = config.driver != DriverKind::Sqlite;
                config.project = Some(proj_name.clone());
                let has_conflict = existing_names.contains(&name.to_ascii_lowercase());
                preview.connections.push(DbeaverDiscoveredConnection {
                    project: proj_name.clone(),
                    original_name: name,
                    config,
                    has_conflict,
                });
            }
        }

        let scripts_dir = proj_dir.join("Scripts");
        if scripts_dir.exists() {
            collect_sql_scripts(&scripts_dir, &proj_name, &mut preview.scripts);
        }
    }

    Ok(preview)
}

pub fn apply_dbeaver_migration(
    preview: &DbeaverMigrationPreview,
    policy: DbeaverConflictPolicy,
    conn_store: &ConnectionStore,
    ws_store: &WorkspaceStore,
) -> DbResult<DbeaverMigrationReport> {
    let mut existing = conn_store.load().unwrap_or_default();
    let mut by_name: HashMap<String, usize> = existing
        .iter()
        .enumerate()
        .map(|(i, c)| (c.name.to_ascii_lowercase(), i))
        .collect();

    let mut report = DbeaverMigrationReport {
        warnings: preview.warnings.clone(),
        ..Default::default()
    };

    for item in &preview.connections {
        let key = item.config.name.to_ascii_lowercase();
        if let Some(&idx) = by_name.get(&key) {
            match policy {
                DbeaverConflictPolicy::SkipExisting => {
                    report.skipped_connections += 1;
                }
                DbeaverConflictPolicy::OverwriteExisting => {
                    let mut updated = item.config.clone();
                    updated.id = existing[idx].id;
                    existing[idx] = updated;
                    report.overwritten_connections += 1;
                }
                DbeaverConflictPolicy::RenameNew => {
                    let mut n = 2usize;
                    let mut candidate = format!("{} ({n})", item.config.name);
                    while by_name.contains_key(&candidate.to_ascii_lowercase()) {
                        n += 1;
                        candidate = format!("{} ({n})", item.config.name);
                    }
                    let mut renamed = item.config.clone();
                    renamed.name = candidate.clone();
                    by_name.insert(candidate.to_ascii_lowercase(), existing.len());
                    existing.push(renamed);
                    report.renamed_connections += 1;
                    report.imported_connections += 1;
                }
            }
        } else {
            by_name.insert(key, existing.len());
            existing.push(item.config.clone());
            report.imported_connections += 1;
        }
    }
    conn_store.save(&existing)?;

    let mut ws = ws_store.load().unwrap_or_default();
    for proj in &preview.projects {
        if !ws.projects.iter().any(|p| p.eq_ignore_ascii_case(proj)) {
            ws.projects.push(proj.clone());
            report.imported_projects += 1;
        }
    }
    for script in &preview.scripts {
        let dup = ws
            .tabs
            .iter()
            .any(|t| t.title == script.title && t.project.as_deref() == Some(&script.project));
        if !dup {
            ws.tabs.push(SavedTab {
                title: script.title.clone(),
                sql: script.sql.clone(),
                project: Some(script.project.clone()),
            });
            report.imported_scripts += 1;
        }
    }
    ws_store.save(&ws)?;

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn previews_and_imports_dbeaver_workspace_with_conflict_handling() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ferrumdb_dbeaver_{nanos}"));
        let proj = root.join("General");
        fs::create_dir_all(proj.join(".dbeaver")).unwrap();
        fs::create_dir_all(proj.join("Scripts")).unwrap();

        let ds_json = r#"{
            "connections": {
                "pg-1": {
                    "provider": "postgresql",
                    "driver": "postgres-jdbc",
                    "name": "Prod PG",
                    "configuration": { "host": "db.internal", "port": "5432", "database": "app", "user": "alice" }
                },
                "ora-1": {
                    "provider": "oracle",
                    "driver": "oracle_thin",
                    "name": "Legacy Oracle",
                    "configuration": { "host": "ora.internal" }
                }
            }
        }"#;
        fs::write(proj.join(".dbeaver/data-sources.json"), ds_json).unwrap();
        fs::write(proj.join("Scripts/health.sql"), "SELECT 1;").unwrap();

        let existing = vec![ConnectionConfig::postgres("Prod PG", "old", 5432, "old", "old", None)];
        let preview = preview_dbeaver_workspace(&root, &existing).unwrap();
        assert_eq!(preview.connections.len(), 1);
        assert!(preview.connections[0].has_conflict);
        assert!(preview.connections[0].config.ask_password);
        assert_eq!(preview.scripts.len(), 1);
        assert!(preview.warnings.iter().any(|w| w.contains("Legacy Oracle")));

        let conn_store = ConnectionStore::new(root.join("connections.json"));
        conn_store.save(&existing).unwrap();
        let ws_store = WorkspaceStore::new(root.join("workspace.json"));

        let report = apply_dbeaver_migration(
            &preview,
            DbeaverConflictPolicy::RenameNew,
            &conn_store,
            &ws_store,
        )
        .unwrap();
        assert_eq!(report.renamed_connections, 1);
        assert_eq!(report.imported_scripts, 1);
        assert!(report.to_markdown().contains("Relatório de Migração DBeaver"));

        let saved_conns = conn_store.load().unwrap();
        assert_eq!(saved_conns.len(), 2);
        assert!(saved_conns.iter().any(|c| c.name == "Prod PG (2)"));

        let _ = fs::remove_dir_all(&root);
    }
}

use crate::connection::DriverKind;
use crate::datasource::Session;
use crate::error::{DbError, DbResult};
use crate::value::DbValue;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// Write strategy for database-to-database data transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferMode {
    CreateAndInsert,
    Append,
    TruncateAndInsert,
    UpsertMerge,
}

impl TransferMode {
    pub const ALL: &'static [TransferMode] = &[
        TransferMode::CreateAndInsert,
        TransferMode::Append,
        TransferMode::TruncateAndInsert,
        TransferMode::UpsertMerge,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::CreateAndInsert => "Criar tabela e inserir",
            Self::Append => "Inserir (Append)",
            Self::TruncateAndInsert => "Limpar destino e inserir",
            Self::UpsertMerge => "Merge (Upsert por chave)",
        }
    }
}

/// Column mapping for a single column in a database-to-database transfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferColumnMapping {
    pub source_name: String,
    pub target_name: String,
    pub target_type: String,
    pub include: bool,
    pub is_key: bool,
}

/// Complete, persistable plan for a database-to-database transfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataTransferPlan {
    pub source_query: String,
    pub target_table: String,
    pub target_schema: Option<String>,
    pub target_driver: DriverKind,
    pub mode: TransferMode,
    pub batch_size: usize,
    pub use_transaction: bool,
    pub stop_on_error: bool,
    pub columns: Vec<TransferColumnMapping>,
}

/// Execution report returned after running a `DataTransferPlan`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DataTransferReport {
    pub total_rows: usize,
    pub transferred_rows: usize,
    pub error_rows: usize,
    pub errors: Vec<String>,
    pub cancelled: bool,
    pub elapsed_ms: u64,
}

fn quote_ident(driver: &DriverKind, ident: &str) -> String {
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => {
            format!("`{}`", ident.replace('`', "``"))
        }
        _ => format!("\"{}\"", ident.replace('"', "\"\"")),
    }
}

fn qualified_target_table(plan: &DataTransferPlan) -> String {
    let q_table = quote_ident(&plan.target_driver, plan.target_table.trim());
    match plan.target_schema.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(schema) => format!("{}.{q_table}", quote_ident(&plan.target_driver, schema)),
        None => q_table,
    }
}

fn db_value_to_sql_literal(driver: &DriverKind, val: &DbValue) -> String {
    match val {
        DbValue::Null => "NULL".to_string(),
        DbValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        DbValue::Int(i) => i.to_string(),
        DbValue::Float(f) => {
            if f.is_finite() {
                f.to_string()
            } else {
                "NULL".to_string()
            }
        }
        DbValue::Decimal(d) => {
            if d.parse::<f64>().is_ok()
                && !d.eq_ignore_ascii_case("nan")
                && !d.to_ascii_lowercase().contains("inf")
            {
                d.clone()
            } else {
                format!("'{}'", d.replace('\'', "''"))
            }
        }
        DbValue::Text(s)
        | DbValue::Date(s)
        | DbValue::Time(s)
        | DbValue::Timestamp(s)
        | DbValue::Uuid(s)
        | DbValue::Raw { value: s, .. } => format!("'{}'", s.replace('\'', "''")),
        DbValue::Bytes(b) => {
            let hex: String = b.iter().map(|byte| format!("{byte:02x}")).collect();
            match driver {
                DriverKind::PostgreSql => format!("E'\\\\x{hex}'"),
                _ => format!("X'{hex}'"),
            }
        }
        DbValue::Json(v) => format!("'{}'", v.to_string().replace('\'', "''")),
        DbValue::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|item| db_value_to_sql_literal(driver, item))
                .collect();
            format!("ARRAY[{}]", parts.join(", "))
        }
    }
}

fn build_batch_insert_sql(
    plan: &DataTransferPlan,
    active_cols: &[&TransferColumnMapping],
    tuples: &[String],
) -> DbResult<String> {
    let target_tbl = qualified_target_table(plan);
    let cols_joined = active_cols
        .iter()
        .map(|c| quote_ident(&plan.target_driver, &c.target_name))
        .collect::<Vec<_>>()
        .join(", ");
    let vals = tuples.join(", ");
    let mut sql = format!("INSERT INTO {target_tbl} ({cols_joined}) VALUES {vals}");

    if plan.mode == TransferMode::UpsertMerge {
        let keys: Vec<&TransferColumnMapping> =
            active_cols.iter().copied().filter(|c| c.is_key).collect();
        if keys.is_empty() {
            return Err(DbError::InvalidConfig(
                "Modo Merge (Upsert) requer ao menos uma coluna marcada como chave.".to_string(),
            ));
        }
        let non_keys: Vec<&TransferColumnMapping> =
            active_cols.iter().copied().filter(|c| !c.is_key).collect();
        match plan.target_driver {
            DriverKind::MySql | DriverKind::MariaDb => {
                if non_keys.is_empty() {
                    let first_key = quote_ident(&plan.target_driver, &keys[0].target_name);
                    sql.push_str(&format!(" ON DUPLICATE KEY UPDATE {first_key} = {first_key}"));
                } else {
                    let assigns: Vec<String> = non_keys
                        .iter()
                        .map(|c| {
                            let q = quote_ident(&plan.target_driver, &c.target_name);
                            format!("{q} = VALUES({q})")
                        })
                        .collect();
                    sql.push_str(&format!(" ON DUPLICATE KEY UPDATE {}", assigns.join(", ")));
                }
            }
            _ => {
                let conflict_cols = keys
                    .iter()
                    .map(|c| quote_ident(&plan.target_driver, &c.target_name))
                    .collect::<Vec<_>>()
                    .join(", ");
                if non_keys.is_empty() {
                    sql.push_str(&format!(" ON CONFLICT ({conflict_cols}) DO NOTHING"));
                } else {
                    let assigns: Vec<String> = non_keys
                        .iter()
                        .map(|c| {
                            let q = quote_ident(&plan.target_driver, &c.target_name);
                            format!("{q} = EXCLUDED.{q}")
                        })
                        .collect();
                    sql.push_str(&format!(
                        " ON CONFLICT ({conflict_cols}) DO UPDATE SET {}",
                        assigns.join(", ")
                    ));
                }
            }
        }
    }

    sql.push(';');
    Ok(sql)
}

/// Generates a SQL preview of the DDL, cleanup, and template DML statements for a transfer plan.
pub fn preview_transfer_sql(plan: &DataTransferPlan) -> DbResult<Vec<String>> {
    let active_cols: Vec<&TransferColumnMapping> =
        plan.columns.iter().filter(|c| c.include).collect();
    if active_cols.is_empty() {
        return Err(DbError::InvalidConfig(
            "Nenhuma coluna selecionada para transferência.".to_string(),
        ));
    }
    if plan.target_table.trim().is_empty() {
        return Err(DbError::InvalidConfig(
            "Informe a tabela de destino.".to_string(),
        ));
    }

    let mut stmts = Vec::new();
    let target_tbl = qualified_target_table(plan);

    if plan.mode == TransferMode::CreateAndInsert {
        let mut defs: Vec<String> = active_cols
            .iter()
            .map(|c| {
                let ty = if c.target_type.trim().is_empty() {
                    "TEXT"
                } else {
                    c.target_type.trim()
                };
                format!("    {} {ty}", quote_ident(&plan.target_driver, &c.target_name))
            })
            .collect();
        let keys: Vec<String> = active_cols
            .iter()
            .filter(|c| c.is_key)
            .map(|c| quote_ident(&plan.target_driver, &c.target_name))
            .collect();
        if !keys.is_empty() {
            defs.push(format!("    PRIMARY KEY ({})", keys.join(", ")));
        }
        stmts.push(format!(
            "CREATE TABLE IF NOT EXISTS {target_tbl} (\n{}\n);",
            defs.join(",\n")
        ));
    } else if plan.mode == TransferMode::TruncateAndInsert {
        let clear_sql = match plan.target_driver {
            DriverKind::Sqlite => format!("DELETE FROM {target_tbl};"),
            _ => format!("TRUNCATE TABLE {target_tbl};"),
        };
        stmts.push(clear_sql);
    }

    let placeholders: Vec<String> = active_cols.iter().map(|_| "?".to_string()).collect();
    let template_tuple = format!("({})", placeholders.join(", "));
    stmts.push(build_batch_insert_sql(plan, &active_cols, &[template_tuple])?);
    Ok(stmts)
}

/// Streams rows from `source` via `open_cursor` and writes them in batches to `target`.
pub async fn execute_data_transfer(
    source: &dyn Session,
    target: &dyn Session,
    plan: &DataTransferPlan,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(usize),
) -> DbResult<DataTransferReport> {
    let started = Instant::now();
    let active_cols: Vec<&TransferColumnMapping> =
        plan.columns.iter().filter(|c| c.include).collect();
    if active_cols.is_empty() {
        return Err(DbError::InvalidConfig(
            "Nenhuma coluna selecionada para transferência.".to_string(),
        ));
    }
    if plan.target_table.trim().is_empty() {
        return Err(DbError::InvalidConfig(
            "Informe a tabela de destino.".to_string(),
        ));
    }

    let target_tbl = qualified_target_table(plan);
    if plan.mode == TransferMode::CreateAndInsert {
        let mut defs: Vec<String> = active_cols
            .iter()
            .map(|c| {
                let ty = if c.target_type.trim().is_empty() {
                    "TEXT"
                } else {
                    c.target_type.trim()
                };
                format!("    {} {ty}", quote_ident(&plan.target_driver, &c.target_name))
            })
            .collect();
        let keys: Vec<String> = active_cols
            .iter()
            .filter(|c| c.is_key)
            .map(|c| quote_ident(&plan.target_driver, &c.target_name))
            .collect();
        if !keys.is_empty() {
            defs.push(format!("    PRIMARY KEY ({})", keys.join(", ")));
        }
        let create_sql = format!(
            "CREATE TABLE IF NOT EXISTS {target_tbl} (\n{}\n);",
            defs.join(",\n")
        );
        target.execute(&create_sql).await?;
    }

    let batch_size = plan.batch_size.max(1);
    let mut cursor = source.open_cursor(&plan.source_query, batch_size).await?;
    let source_col_names: Vec<String> = cursor
        .columns()
        .iter()
        .map(|c| c.name.clone())
        .collect();
    let col_indices: Vec<Option<usize>> = active_cols
        .iter()
        .map(|m| {
            source_col_names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(&m.source_name))
        })
        .collect();

    if plan.use_transaction {
        target.execute("BEGIN").await?;
    }

    if plan.mode == TransferMode::TruncateAndInsert {
        let clear_sql = match plan.target_driver {
            DriverKind::Sqlite => format!("DELETE FROM {target_tbl};"),
            _ => format!("TRUNCATE TABLE {target_tbl};"),
        };
        if let Err(err) = target.execute(&clear_sql).await {
            if plan.use_transaction {
                let _ = target.execute("ROLLBACK").await;
            }
            let _ = cursor.close().await;
            return Err(err);
        }
    }

    let mut report = DataTransferReport::default();

    loop {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            if plan.use_transaction {
                let _ = target.execute("ROLLBACK").await;
            }
            break;
        }

        let batch = match cursor.fetch_next(batch_size).await {
            Ok(b) => b,
            Err(err) => {
                if plan.use_transaction {
                    let _ = target.execute("ROLLBACK").await;
                }
                let _ = cursor.close().await;
                return Err(err);
            }
        };
        if batch.is_empty() {
            break;
        }

        report.total_rows += batch.len();
        let mut tuples = Vec::with_capacity(batch.len());
        for row in &batch {
            let vals: Vec<String> = col_indices
                .iter()
                .map(|idx_opt| {
                    idx_opt
                        .and_then(|idx| row.get(idx))
                        .map(|v| db_value_to_sql_literal(&plan.target_driver, v))
                        .unwrap_or_else(|| "NULL".to_string())
                })
                .collect();
            tuples.push(format!("({})", vals.join(", ")));
        }

        let sql = match build_batch_insert_sql(plan, &active_cols, &tuples) {
            Ok(s) => s,
            Err(err) => {
                if plan.use_transaction {
                    let _ = target.execute("ROLLBACK").await;
                }
                let _ = cursor.close().await;
                return Err(err);
            }
        };

        match target.execute(&sql).await {
            Ok(_) => {
                report.transferred_rows += tuples.len();
                on_progress(report.transferred_rows);
            }
            Err(err) => {
                report.error_rows += tuples.len();
                report.errors.push(format!(
                    "Erro no lote até linha {}: {err}",
                    report.total_rows
                ));
                if plan.stop_on_error || plan.use_transaction {
                    if plan.use_transaction {
                        let _ = target.execute("ROLLBACK").await;
                    }
                    let _ = cursor.close().await;
                    report.elapsed_ms = started.elapsed().as_millis() as u64;
                    return Ok(report);
                }
            }
        }
    }

    let _ = cursor.close().await;
    if plan.use_transaction && !report.cancelled {
        target.execute("COMMIT").await?;
    }
    report.elapsed_ms = started.elapsed().as_millis() as u64;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_preview_sql_for_create_and_upsert_modes() {
        let mut plan = DataTransferPlan {
            source_query: "SELECT id, name FROM src".to_string(),
            target_table: "dst".to_string(),
            target_schema: Some("public".to_string()),
            target_driver: DriverKind::PostgreSql,
            mode: TransferMode::CreateAndInsert,
            batch_size: 100,
            use_transaction: true,
            stop_on_error: true,
            columns: vec![
                TransferColumnMapping {
                    source_name: "id".to_string(),
                    target_name: "id".to_string(),
                    target_type: "INTEGER".to_string(),
                    include: true,
                    is_key: true,
                },
                TransferColumnMapping {
                    source_name: "name".to_string(),
                    target_name: "full_name".to_string(),
                    target_type: "TEXT".to_string(),
                    include: true,
                    is_key: false,
                },
            ],
        };
        let create_preview = preview_transfer_sql(&plan).unwrap();
        assert!(create_preview[0].contains("CREATE TABLE IF NOT EXISTS \"public\".\"dst\""));
        assert!(create_preview[0].contains("PRIMARY KEY (\"id\")"));

        plan.mode = TransferMode::UpsertMerge;
        let upsert_preview = preview_transfer_sql(&plan).unwrap();
        assert!(upsert_preview[0].contains("ON CONFLICT (\"id\") DO UPDATE SET \"full_name\" = EXCLUDED.\"full_name\""));
    }
}

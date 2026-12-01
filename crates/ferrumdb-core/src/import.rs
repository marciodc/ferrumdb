use crate::datasource::Session;
use crate::error::{DbError, DbResult};
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};

/// Mapping configuration for a single CSV column during import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportColumnMapping {
    pub source_index: usize,
    pub source_name: String,
    pub target_name: String,
    pub data_type: String,
    pub include: bool,
}

/// Configurable options for CSV import into SQL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvImportOptions {
    pub table_name: String,
    pub delimiter: char,
    pub has_header: bool,
    pub create_table: bool,
    pub columns: Vec<ImportColumnMapping>,
}

/// Parses a CSV string (with header row) and generates a SQL script containing
/// `CREATE TABLE` and `INSERT INTO` statements for the target table.
pub fn csv_to_sql_script(table_name: &str, csv_input: &str) -> DbResult<String> {
    let rows = parse_csv_with_delimiter(csv_input, ',')?;
    if rows.is_empty() {
        return Err(DbError::InvalidConfig("CSV input is empty".into()));
    }
    let columns = infer_csv_columns(&rows, true);
    if columns.is_empty() {
        return Err(DbError::InvalidConfig("CSV header row is empty".into()));
    }
    let opts = CsvImportOptions {
        table_name: table_name.to_string(),
        delimiter: ',',
        has_header: true,
        create_table: true,
        columns,
    };
    csv_to_sql_script_with_options(&rows, &opts)
}

/// Infers column mappings and SQL types from parsed CSV rows.
pub fn infer_csv_columns(rows: &[Vec<String>], has_header: bool) -> Vec<ImportColumnMapping> {
    let Some(first) = rows.first() else {
        return Vec::new();
    };
    let data_rows = if has_header && rows.len() > 1 {
        &rows[1..]
    } else if has_header {
        &[]
    } else {
        rows
    };
    first
        .iter()
        .enumerate()
        .map(|(col_ix, raw)| {
            let name = if has_header {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    format!("col_{}", col_ix + 1)
                } else {
                    trimmed.to_string()
                }
            } else {
                format!("col_{}", col_ix + 1)
            };
            let data_type = infer_column_type(data_rows, col_ix).to_string();
            ImportColumnMapping {
                source_index: col_ix,
                source_name: name.clone(),
                target_name: name,
                data_type,
                include: true,
            }
        })
        .collect()
}

/// Generates a SQL script from parsed CSV rows using explicit column mappings and options.
pub fn csv_to_sql_script_with_options(
    rows: &[Vec<String>],
    opts: &CsvImportOptions,
) -> DbResult<String> {
    if rows.is_empty() {
        return Err(DbError::InvalidConfig("CSV input is empty".into()));
    }
    let active_cols: Vec<&ImportColumnMapping> =
        opts.columns.iter().filter(|c| c.include).collect();
    if active_cols.is_empty() {
        return Err(DbError::InvalidConfig(
            "Nenhuma coluna selecionada para importação".into(),
        ));
    }

    let data_rows = if opts.has_header {
        if rows.len() > 1 { &rows[1..] } else { &[] }
    } else {
        rows
    };
    let table = if opts.table_name.trim().is_empty() {
        "imported_csv"
    } else {
        opts.table_name.trim()
    };
    let escaped_table = quote_ident(table);

    let mut script = String::new();
    if opts.create_table {
        let col_defs: Vec<String> = active_cols
            .iter()
            .map(|col| format!("    {} {}", quote_ident(&col.target_name), col.data_type))
            .collect();
        script.push_str(&format!(
            "CREATE TABLE {escaped_table} (\n{}\n);\n",
            col_defs.join(",\n")
        ));
    }

    if !data_rows.is_empty() {
        let col_list: Vec<String> = active_cols
            .iter()
            .map(|c| quote_ident(&c.target_name))
            .collect();
        let cols_joined = col_list.join(", ");

        for row in data_rows {
            let vals: Vec<String> = active_cols
                .iter()
                .map(|col| {
                    let cell = row.get(col.source_index).map(String::as_str).unwrap_or("");
                    format_typed_literal(cell, &col.data_type)
                })
                .collect();
            script.push_str(&format!(
                "INSERT INTO {escaped_table} ({cols_joined}) VALUES ({});\n",
                vals.join(", ")
            ));
        }
    }

    Ok(script)
}

fn quote_ident(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

fn infer_column_type(rows: &[Vec<String>], col_ix: usize) -> &'static str {
    let mut saw_value = false;
    let mut all_int = true;
    let mut all_float = true;

    for row in rows {
        let val = row.get(col_ix).map(String::as_str).unwrap_or("").trim();
        if val.is_empty() {
            continue;
        }
        saw_value = true;
        if val.parse::<i64>().is_err() {
            all_int = false;
        }
        if val.parse::<f64>().is_err() {
            all_float = false;
        }
    }

    if !saw_value {
        "TEXT"
    } else if all_int {
        "INTEGER"
    } else if all_float {
        "REAL"
    } else {
        "TEXT"
    }
}

fn format_typed_literal(cell: &str, data_type: &str) -> String {
    let trimmed = cell.trim();
    if trimmed.is_empty() {
        "NULL".to_string()
    } else if matches!(data_type, "INTEGER" | "REAL")
        && (trimmed.parse::<i64>().is_ok() || trimmed.parse::<f64>().is_ok())
    {
        trimmed.to_string()
    } else if data_type == "BOOLEAN"
        && matches!(trimmed.to_lowercase().as_str(), "true" | "false" | "0" | "1")
    {
        match trimmed.to_lowercase().as_str() {
            "true" | "1" => "TRUE".to_string(),
            _ => "FALSE".to_string(),
        }
    } else {
        format!("'{}'", cell.replace('\'', "''"))
    }
}

/// Parses CSV text using a configurable field delimiter.
pub fn parse_csv_with_delimiter(input: &str, delimiter: char) -> DbResult<Vec<Vec<String>>> {
    let mut records = Vec::new();
    let mut current_row = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    current_field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                current_field.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == delimiter {
            current_row.push(std::mem::take(&mut current_field));
        } else {
            match ch {
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    current_row.push(std::mem::take(&mut current_field));
                    records.push(std::mem::take(&mut current_row));
                }
                '\n' => {
                    current_row.push(std::mem::take(&mut current_field));
                    records.push(std::mem::take(&mut current_row));
                }
                _ => current_field.push(ch),
            }
        }
    }

    if in_quotes {
        return Err(DbError::InvalidConfig("unterminated quoted field in CSV".into()));
    }

    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field);
        records.push(current_row);
    }

    Ok(records)
}

/// Options for streaming batch CSV import into a database session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvBatchImportOptions {
    pub options: CsvImportOptions,
    pub batch_size: usize,
    pub null_marker: String,
    pub use_transaction: bool,
    pub stop_on_error: bool,
}

/// Summary report produced by a batch CSV import.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CsvImportReport {
    pub total_rows: usize,
    pub imported_rows: usize,
    pub skipped_rows: usize,
    pub error_rows: usize,
    pub errors: Vec<String>,
    pub cancelled: bool,
}

fn next_csv_record<R: BufRead>(
    reader: &mut R,
    delimiter: char,
    line_buf: &mut String,
) -> DbResult<Option<Vec<String>>> {
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;

    loop {
        line_buf.clear();
        let bytes = reader
            .read_line(line_buf)
            .map_err(|e| DbError::Internal(format!("failed to read CSV stream: {e}")))?;
        if bytes == 0 {
            if in_quotes {
                return Err(DbError::InvalidConfig(
                    "unterminated quoted field in CSV".into(),
                ));
            }
            if !field.is_empty() || !row.is_empty() {
                row.push(field);
                return Ok(Some(row));
            }
            return Ok(None);
        }

        let trimmed_line = line_buf.trim_end_matches(['\r', '\n']);
        let mut chars = trimmed_line.chars().peekable();
        while let Some(ch) = chars.next() {
            if in_quotes {
                if ch == '"' {
                    if chars.peek() == Some(&'"') {
                        field.push('"');
                        chars.next();
                    } else {
                        in_quotes = false;
                    }
                } else {
                    field.push(ch);
                }
            } else if ch == '"' {
                in_quotes = true;
            } else if ch == delimiter {
                row.push(std::mem::take(&mut field));
            } else {
                field.push(ch);
            }
        }

        if in_quotes {
            field.push('\n');
            continue;
        }

        row.push(field);
        return Ok(Some(row));
    }
}

fn format_typed_cell_for_batch(
    cell: &str,
    data_type: &str,
    null_marker: &str,
) -> Result<String, String> {
    let trimmed = cell.trim();
    if trimmed.is_empty() || (!null_marker.is_empty() && trimmed == null_marker) {
        return Ok("NULL".to_string());
    }
    match data_type.to_ascii_uppercase().as_str() {
        "INTEGER" | "INT" | "BIGINT" | "SMALLINT" => {
            if trimmed.parse::<i64>().is_ok() {
                Ok(trimmed.to_string())
            } else {
                Err(format!("valor '{trimmed}' inválido para {data_type}"))
            }
        }
        "REAL" | "FLOAT" | "DOUBLE" | "NUMERIC" | "DECIMAL" => {
            if trimmed.parse::<f64>().is_ok() {
                Ok(trimmed.to_string())
            } else {
                Err(format!("valor '{trimmed}' inválido para {data_type}"))
            }
        }
        "BOOLEAN" | "BOOL" => match trimmed.to_ascii_lowercase().as_str() {
            "true" | "1" | "t" | "yes" | "sim" => Ok("TRUE".to_string()),
            "false" | "0" | "f" | "no" | "nao" | "não" => Ok("FALSE".to_string()),
            _ => Err(format!("valor '{trimmed}' inválido para BOOLEAN")),
        },
        _ => Ok(format!("'{}'", cell.replace('\'', "''"))),
    }
}

/// Streams a CSV `BufRead` into `session` using multi-row `INSERT` batches, optional transaction,
/// cancellation support, and per-row/batch error reporting.
pub async fn import_csv_reader_in_batches<R: BufRead>(
    session: &dyn Session,
    mut reader: R,
    opts: &CsvBatchImportOptions,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(usize, usize),
) -> DbResult<CsvImportReport> {
    let active_cols: Vec<&ImportColumnMapping> = opts
        .options
        .columns
        .iter()
        .filter(|c| c.include)
        .collect();
    if active_cols.is_empty() {
        return Err(DbError::InvalidConfig(
            "Nenhuma coluna selecionada para importação".into(),
        ));
    }

    let table = if opts.options.table_name.trim().is_empty() {
        "imported_csv"
    } else {
        opts.options.table_name.trim()
    };
    let escaped_table = quote_ident(table);
    let cols_joined = active_cols
        .iter()
        .map(|c| quote_ident(&c.target_name))
        .collect::<Vec<_>>()
        .join(", ");

    if opts.options.create_table {
        let col_defs: Vec<String> = active_cols
            .iter()
            .map(|col| format!("    {} {}", quote_ident(&col.target_name), col.data_type))
            .collect();
        let create_sql = format!(
            "CREATE TABLE IF NOT EXISTS {escaped_table} (\n{}\n);",
            col_defs.join(",\n")
        );
        session.execute(&create_sql).await?;
    }

    if opts.use_transaction {
        session.execute("BEGIN").await?;
    }

    let mut report = CsvImportReport::default();
    let mut line_buf = String::new();
    if opts.options.has_header {
        let _ = next_csv_record(&mut reader, opts.options.delimiter, &mut line_buf)?;
    }

    let batch_cap = opts.batch_size.max(1);
    let mut pending_tuples: Vec<(usize, String)> = Vec::with_capacity(batch_cap);
    let mut row_num = 0usize;

    let flush_batch = |tuples: &[(usize, String)]| -> String {
        let vals = tuples
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        format!("INSERT INTO {escaped_table} ({cols_joined}) VALUES {vals};")
    };

    loop {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            if opts.use_transaction {
                let _ = session.execute("ROLLBACK").await;
            }
            return Ok(report);
        }

        let Some(record) = next_csv_record(&mut reader, opts.options.delimiter, &mut line_buf)?
        else {
            break;
        };
        row_num += 1;
        report.total_rows += 1;

        if record.iter().all(|c| c.trim().is_empty()) {
            report.skipped_rows += 1;
            continue;
        }

        let mut tuple_vals = Vec::with_capacity(active_cols.len());
        let mut row_err = None;
        for col in &active_cols {
            let cell = record.get(col.source_index).map(String::as_str).unwrap_or("");
            match format_typed_cell_for_batch(cell, &col.data_type, &opts.null_marker) {
                Ok(lit) => tuple_vals.push(lit),
                Err(msg) => {
                    row_err = Some(format!("Linha {row_num} (coluna '{}'): {msg}", col.target_name));
                    break;
                }
            }
        }
        if let Some(err_msg) = row_err {
            report.error_rows += 1;
            report.errors.push(err_msg);
            if opts.stop_on_error {
                if opts.use_transaction {
                    let _ = session.execute("ROLLBACK").await;
                }
                return Ok(report);
            }
            continue;
        }

        pending_tuples.push((row_num, format!("({})", tuple_vals.join(", "))));
        if pending_tuples.len() >= batch_cap {
            let batch_sql = flush_batch(&pending_tuples);
            match session.execute(&batch_sql).await {
                Ok(_) => {
                    report.imported_rows += pending_tuples.len();
                }
                Err(err) => {
                    if opts.stop_on_error || opts.use_transaction {
                        report.error_rows += pending_tuples.len();
                        report.errors.push(format!("Erro no lote até linha {row_num}: {err}"));
                        if opts.use_transaction {
                            let _ = session.execute("ROLLBACK").await;
                        }
                        return Ok(report);
                    }
                    for (r_ix, tuple) in &pending_tuples {
                        let single_sql =
                            format!("INSERT INTO {escaped_table} ({cols_joined}) VALUES {tuple};");
                        match session.execute(&single_sql).await {
                            Ok(_) => report.imported_rows += 1,
                            Err(row_e) => {
                                report.error_rows += 1;
                                report.errors.push(format!("Linha {r_ix}: {row_e}"));
                            }
                        }
                    }
                }
            }
            pending_tuples.clear();
            on_progress(report.imported_rows, report.total_rows);
        }
    }

    if !pending_tuples.is_empty() {
        let batch_sql = flush_batch(&pending_tuples);
        match session.execute(&batch_sql).await {
            Ok(_) => {
                report.imported_rows += pending_tuples.len();
            }
            Err(err) => {
                if opts.stop_on_error || opts.use_transaction {
                    report.error_rows += pending_tuples.len();
                    report.errors.push(format!("Erro no lote final: {err}"));
                    if opts.use_transaction {
                        let _ = session.execute("ROLLBACK").await;
                    }
                    return Ok(report);
                }
                for (r_ix, tuple) in &pending_tuples {
                    let single_sql =
                        format!("INSERT INTO {escaped_table} ({cols_joined}) VALUES {tuple};");
                    match session.execute(&single_sql).await {
                        Ok(_) => report.imported_rows += 1,
                        Err(row_e) => {
                            report.error_rows += 1;
                            report.errors.push(format!("Linha {r_ix}: {row_e}"));
                        }
                    }
                }
            }
        }
        on_progress(report.imported_rows, report.total_rows);
    }

    if opts.use_transaction {
        session.execute("COMMIT").await?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_create_and_inserts_from_csv() {
        let csv = "id,name,score\n1,\"Ada, Lovelace\",9.5\n2,Grace,\n";
        let sql = csv_to_sql_script("students", csv).expect("valid csv");
        assert!(sql.contains("\"id\" INTEGER"));
        assert!(sql.contains("\"name\" TEXT"));
        assert!(sql.contains("\"score\" REAL"));
        assert!(sql.contains("INSERT INTO \"students\" (\"id\", \"name\", \"score\") VALUES (1, 'Ada, Lovelace', 9.5);"));
        assert!(sql.contains("INSERT INTO \"students\" (\"id\", \"name\", \"score\") VALUES (2, 'Grace', NULL);"));
    }

    #[test]
    fn imports_semicolon_csv_with_column_mapping() {
        let csv = "id;full_name;ignored\n1;Alice;x\n2;Bob;y\n";
        let rows = parse_csv_with_delimiter(csv, ';').unwrap();
        let mut cols = infer_csv_columns(&rows, true);
        cols[1].target_name = "name".into();
        cols[2].include = false;
        let sql = csv_to_sql_script_with_options(
            &rows,
            &CsvImportOptions {
                table_name: "users".into(),
                delimiter: ';',
                has_header: true,
                create_table: false,
                columns: cols,
            },
        )
        .unwrap();
        assert!(!sql.contains("CREATE TABLE"));
        assert!(sql.contains("INSERT INTO \"users\" (\"id\", \"name\") VALUES (1, 'Alice');"));
        assert!(!sql.contains("ignored"));
    }
}

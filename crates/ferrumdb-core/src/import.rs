use crate::error::{DbError, DbResult};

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

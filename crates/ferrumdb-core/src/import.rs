use crate::error::{DbError, DbResult};

/// Parses a CSV string (with header row) and generates a SQL script containing
/// `CREATE TABLE` and `INSERT INTO` statements for the target table.
pub fn csv_to_sql_script(table_name: &str, csv_input: &str) -> DbResult<String> {
    let rows = parse_csv_records(csv_input)?;
    if rows.is_empty() {
        return Err(DbError::InvalidConfig("CSV input is empty".into()));
    }

    let headers = &rows[0];
    if headers.is_empty() {
        return Err(DbError::InvalidConfig("CSV header row is empty".into()));
    }

    let data_rows = &rows[1..];
    let escaped_table = quote_ident(table_name);

    let col_defs: Vec<String> = headers
        .iter()
        .enumerate()
        .map(|(col_ix, name)| {
            let col_type = infer_column_type(data_rows, col_ix);
            format!("    {} {col_type}", quote_ident(name))
        })
        .collect();

    let mut script = format!("CREATE TABLE {escaped_table} (\n{}\n);\n", col_defs.join(",\n"));

    if !data_rows.is_empty() {
        let col_list: Vec<String> = headers.iter().map(|h| quote_ident(h)).collect();
        let cols_joined = col_list.join(", ");

        for row in data_rows {
            let vals: Vec<String> = (0..headers.len())
                .map(|idx| {
                    let cell = row.get(idx).map(String::as_str).unwrap_or("");
                    format_inferred_literal(cell)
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

fn format_inferred_literal(cell: &str) -> String {
    let trimmed = cell.trim();
    if trimmed.is_empty() {
        "NULL".to_string()
    } else if trimmed.parse::<i64>().is_ok() || trimmed.parse::<f64>().is_ok() {
        trimmed.to_string()
    } else {
        format!("'{}'", cell.replace('\'', "''"))
    }
}

fn parse_csv_records(input: &str) -> DbResult<Vec<Vec<String>>> {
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
        } else {
            match ch {
                '"' => in_quotes = true,
                ',' => {
                    current_row.push(std::mem::take(&mut current_field));
                }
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
}

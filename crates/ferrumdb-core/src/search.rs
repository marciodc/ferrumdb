use crate::DriverKind;

/// Escapes a user search term for SQL `LIKE` with `\` as escape character.
pub fn escape_like_literal(needle: &str) -> String {
    let mut out = String::with_capacity(needle.len());
    for ch in needle.chars() {
        match ch {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            other => out.push(other),
        }
    }
    out
}

/// Builds a dialect-aware `LIKE`/`ILIKE` predicate for searching text across a column.
pub fn build_column_search_predicate(
    driver: &DriverKind,
    col_name: &str,
    needle: &str,
    case_sensitive: bool,
) -> String {
    let escaped = escape_like_literal(needle);
    match driver {
        DriverKind::PostgreSql => {
            let col = format!("\"{}\"", col_name.replace('"', "\"\""));
            let op = if case_sensitive { "LIKE" } else { "ILIKE" };
            format!("CAST({col} AS TEXT) {op} '%{escaped}%' ESCAPE '\\'")
        }
        DriverKind::MySql | DriverKind::MariaDb => {
            let col = format!("`{}`", col_name.replace('`', "``"));
            let op = if case_sensitive { "LIKE BINARY" } else { "LIKE" };
            format!("CAST({col} AS CHAR) {op} '%{escaped}%' ESCAPE '\\\\'")
        }
        DriverKind::Oracle => {
            let col = format!("\"{}\"", col_name.replace('"', "\"\""));
            if case_sensitive {
                format!("TO_CHAR({col}) LIKE '%{escaped}%' ESCAPE '\\'")
            } else {
                let lower = escape_like_literal(&needle.to_lowercase());
                format!("LOWER(TO_CHAR({col})) LIKE '%{lower}%' ESCAPE '\\'")
            }
        }
        _ => {
            let col = format!("\"{}\"", col_name.replace('"', "\"\""));
            format!("CAST({col} AS TEXT) LIKE '%{escaped}%' ESCAPE '\\'")
        }
    }
}

/// Builds a dialect-aware `SELECT` query to search a table with row limit.
pub fn build_table_search_sql(
    driver: &DriverKind,
    qualified_table: &str,
    where_clause: &str,
    limit: usize,
) -> String {
    let cap = limit.max(1);
    match driver {
        DriverKind::Oracle => {
            format!("SELECT * FROM {qualified_table} WHERE ({where_clause}) FETCH FIRST {cap} ROWS ONLY")
        }
        _ => format!("SELECT * FROM {qualified_table} WHERE {where_clause} LIMIT {cap};"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_dialect_aware_predicates_and_escapes_wildcards() {
        let pg = build_column_search_predicate(&DriverKind::PostgreSql, "email", "100%_a'b", false);
        assert!(pg.contains("CAST(\"email\" AS TEXT) ILIKE '%100\\%\\_a''b%'"));

        let my = build_column_search_predicate(&DriverKind::MySql, "name", "Ana", false);
        assert!(my.contains("CAST(`name` AS CHAR) LIKE '%Ana%'"));

        let ora = build_column_search_predicate(&DriverKind::Oracle, "cpf", "123", false);
        assert!(ora.contains("LOWER(TO_CHAR(\"cpf\")) LIKE '%123%'"));

        let sql_ora = build_table_search_sql(&DriverKind::Oracle, "\"HR\".\"EMP\"", &ora, 20);
        assert!(sql_ora.ends_with("FETCH FIRST 20 ROWS ONLY"));
    }
}

use ferrumdb_core::{ColumnMeta, DataType, DbValue, DriverKind, ResultSet};

/// Formats SQL text using dialect-aware rules while preserving strings,
/// quoted identifiers (including MySQL backticks), and comments.
pub fn format_sql(sql: &str) -> String {
    format_sql_for_driver(sql, &DriverKind::PostgreSql)
}

/// Formats SQL text for a specific `DriverKind` while preserving string literals,
/// quoted identifiers, and comments.
pub fn format_sql_for_driver(sql: &str, driver: &DriverKind) -> String {
    format_sql_with_options(sql, driver, true)
}

/// Formats SQL text for a specific `DriverKind` with configurable keyword casing.
pub fn format_sql_with_options(
    sql: &str,
    driver: &DriverKind,
    uppercase_keywords: bool,
) -> String {
    let tokens = tokenize_preserving_quotes(sql);
    if tokens.is_empty() {
        return String::new();
    }

    let format_kw = |kw: &str| {
        if uppercase_keywords {
            kw.to_ascii_uppercase()
        } else {
            kw.to_ascii_lowercase()
        }
    };

    let mut out = String::new();
    let mut i = 0;

    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.starts_with("--") || tok.starts_with("/*") {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push(' ');
            }
            out.push_str(tok);
            out.push('\n');
            i += 1;
            continue;
        }

        let upper = tok.to_ascii_uppercase();

        // Check two-word clauses like GROUP BY, ORDER BY, LEFT JOIN, ON CONFLICT, etc.
        let two_word = if i + 1 < tokens.len() {
            Some(format!("{upper} {}", tokens[i + 1].to_ascii_uppercase()))
        } else {
            None
        };

        if let Some(ref pair) = two_word
            && matches!(
                pair.as_str(),
                "GROUP BY"
                    | "ORDER BY"
                    | "LEFT JOIN"
                    | "RIGHT JOIN"
                    | "INNER JOIN"
                    | "FULL JOIN"
                    | "CROSS JOIN"
                    | "UNION ALL"
                    | "ON CONFLICT"
                    | "DO UPDATE"
                    | "DO NOTHING"
            )
        {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&format_kw(pair));
            i += 2;
            continue;
        }

        if matches!(
            upper.as_str(),
            "SELECT"
                | "FROM"
                | "WHERE"
                | "HAVING"
                | "LIMIT"
                | "OFFSET"
                | "VALUES"
                | "SET"
                | "UNION"
                | "JOIN"
                | "RETURNING"
        ) {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&format_kw(&upper));
        } else if tok == "," {
            out.push(',');
        } else if tok == ";" {
            out.push(';');
            if i + 1 < tokens.len() {
                out.push_str("\n\n");
            }
        } else {
            let no_space_before = tok == ")" || (*driver == DriverKind::PostgreSql && tok.starts_with("::"));
            if !out.is_empty() && !out.ends_with('\n') && !out.ends_with('(') && !no_space_before {
                out.push(' ');
            }
            if is_sql_keyword(&upper) {
                out.push_str(&format_kw(&upper));
            } else {
                out.push_str(tok);
            }
        }

        i += 1;
    }

    out.trim().to_string()
}

/// Converts a single-column text `EXPLAIN` result (e.g., PostgreSQL `QUERY PLAN`)
/// into a structured tabular plan with level, operation, cost, rows, and details.
pub fn structure_explain_result(rs: &ResultSet) -> ResultSet {
    if rs.columns.len() != 1 || rs.rows.is_empty() {
        return rs.clone();
    }
    let col_name = rs.columns[0].name.to_ascii_uppercase();
    if !col_name.contains("QUERY PLAN") && !col_name.contains("EXPLAIN") {
        return rs.clone();
    }

    let mut structured_rows = Vec::with_capacity(rs.rows.len());
    for row in &rs.rows {
        let line = row.first().map(DbValue::display_string).unwrap_or_default();
        let leading_spaces = line.len() - line.trim_start().len();
        let level = (leading_spaces / 2) as i64;
        let trimmed = line.trim();

        let (op, metrics, detail) = if let Some((before_paren, inside)) = trimmed.split_once(" (") {
            let clean_inside = inside.strip_suffix(')').unwrap_or(inside);
            (before_paren.trim(), clean_inside.trim(), trimmed)
        } else {
            (trimmed, "", trimmed)
        };

        let mut cost = String::new();
        let mut rows_est = String::new();
        for part in metrics.split_whitespace() {
            if let Some(c) = part.strip_prefix("cost=") {
                cost = c.to_string();
            } else if let Some(r) = part.strip_prefix("rows=") {
                rows_est = r.to_string();
            }
        }

        structured_rows.push(vec![
            DbValue::Int(level),
            DbValue::Text(op.to_string()),
            if cost.is_empty() {
                DbValue::Null
            } else {
                DbValue::Text(cost)
            },
            if rows_est.is_empty() {
                DbValue::Null
            } else {
                DbValue::Text(rows_est)
            },
            DbValue::Text(detail.to_string()),
        ]);
    }

    ResultSet {
        columns: vec![
            ColumnMeta {
                name: "nivel".to_string(),
                data_type: DataType::Integer,
                native_type: "INTEGER".to_string(),
                nullable: false,
            },
            ColumnMeta {
                name: "operacao".to_string(),
                data_type: DataType::Text,
                native_type: "TEXT".to_string(),
                nullable: false,
            },
            ColumnMeta {
                name: "custo".to_string(),
                data_type: DataType::Text,
                native_type: "TEXT".to_string(),
                nullable: true,
            },
            ColumnMeta {
                name: "linhas_est".to_string(),
                data_type: DataType::Text,
                native_type: "TEXT".to_string(),
                nullable: true,
            },
            ColumnMeta {
                name: "detalhes".to_string(),
                data_type: DataType::Text,
                native_type: "TEXT".to_string(),
                nullable: false,
            },
        ],
        rows: structured_rows,
        stats: rs.stats.clone(),
        truncated: rs.truncated,
    }
}

fn is_sql_keyword(upper: &str) -> bool {
    matches!(
        upper,
        "AND" | "OR" | "NOT" | "NULL" | "IS" | "IN" | "AS" | "ON" | "BY" | "ASC" | "DESC"
            | "DISTINCT" | "COUNT" | "SUM" | "AVG" | "MIN" | "MAX" | "CASE" | "WHEN"
            | "THEN" | "ELSE" | "END" | "CREATE" | "TABLE" | "INSERT" | "INTO" | "UPDATE"
            | "DELETE" | "PRIMARY" | "KEY" | "REFERENCES" | "INDEX" | "DROP" | "ALTER"
    )
}

fn tokenize_preserving_quotes(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch == '\'' || ch == '"' || ch == '`' {
            let quote = ch;
            let mut buf = String::new();
            buf.push(chars.next().unwrap());
            while let Some(c) = chars.next() {
                buf.push(c);
                if c == quote {
                    if chars.peek() == Some(&quote) {
                        buf.push(chars.next().unwrap());
                    } else {
                        break;
                    }
                }
            }
            tokens.push(buf);
            continue;
        }
        if ch == '-' {
            let mut lookahead = chars.clone();
            lookahead.next();
            if lookahead.peek() == Some(&'-') {
                let mut buf = String::new();
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                    buf.push(c);
                }
                tokens.push(buf);
                continue;
            }
        }
        if ch == '/' {
            let mut lookahead = chars.clone();
            lookahead.next();
            if lookahead.peek() == Some(&'*') {
                let mut buf = String::new();
                buf.push(chars.next().unwrap());
                buf.push(chars.next().unwrap());
                while let Some(c) = chars.next() {
                    buf.push(c);
                    if c == '*' && chars.peek() == Some(&'/') {
                        buf.push(chars.next().unwrap());
                        break;
                    }
                }
                tokens.push(buf);
                continue;
            }
        }
        if matches!(ch, ',' | ';' | '(' | ')') {
            tokens.push(chars.next().unwrap().to_string());
            continue;
        }
        let mut buf = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '\'' | '"' | '`') {
                break;
            }
            buf.push(chars.next().unwrap());
        }
        tokens.push(buf);
    }

    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_select_query_preserving_strings() {
        let raw = "select id, name from users where name = 'select from where' order by id desc;";
        let formatted = format_sql(raw);
        assert_eq!(
            formatted,
            "SELECT id, name\nFROM users\nWHERE name = 'select from where'\nORDER BY id DESC;"
        );

        let mysql_fmt = format_sql_for_driver(
            "select `id`, `name` from `users` where `id` = 1 returning `id`;",
            &DriverKind::MySql,
        );
        assert!(mysql_fmt.contains("SELECT `id`, `name`\nFROM `users`"));
        assert!(mysql_fmt.contains("RETURNING `id`;"));

        let raw_explain = ResultSet {
            columns: vec![ColumnMeta {
                name: "QUERY PLAN".into(),
                data_type: DataType::Text,
                native_type: "TEXT".into(),
                nullable: false,
            }],
            rows: vec![vec![DbValue::Text(
                "  ->  Seq Scan on users  (cost=0.00..35.50 rows=2550 width=64)".into(),
            )]],
            stats: Default::default(),
            truncated: false,
        };
        let structured = structure_explain_result(&raw_explain);
        assert_eq!(structured.columns.len(), 5);
        assert_eq!(structured.rows[0][0], DbValue::Int(1));
        assert_eq!(structured.rows[0][2], DbValue::Text("0.00..35.50".into()));
        assert_eq!(structured.rows[0][3], DbValue::Text("2550".into()));

        let lower_fmt = format_sql_with_options(
            "SELECT id FROM users WHERE id = 1 ORDER BY id DESC;",
            &DriverKind::PostgreSql,
            false,
        );
        assert_eq!(
            lower_fmt,
            "select id\nfrom users\nwhere id = 1\norder by id desc;"
        );
    }
}

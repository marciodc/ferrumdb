/// Formats SQL text by uppercasing common keywords and placing major clauses
/// on new lines while preserving string literals and quoted identifiers.
pub fn format_sql(sql: &str) -> String {
    let tokens = tokenize_preserving_quotes(sql);
    if tokens.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    let mut i = 0;

    while i < tokens.len() {
        let tok = &tokens[i];
        let upper = tok.to_ascii_uppercase();

        // Check two-word clauses like GROUP BY, ORDER BY, LEFT JOIN, etc.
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
            )
        {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(pair);
            i += 2;
            continue;
        }

        if matches!(
            upper.as_str(),
            "SELECT" | "FROM" | "WHERE" | "HAVING" | "LIMIT" | "OFFSET" | "VALUES" | "SET"
                | "UNION" | "JOIN"
        ) {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&upper);
        } else if tok == "," {
            out.push(',');
        } else if tok == ";" {
            out.push(';');
            if i + 1 < tokens.len() {
                out.push_str("\n\n");
            }
        } else {
            if !out.is_empty() && !out.ends_with('\n') && !out.ends_with('(') && tok != ")" {
                out.push(' ');
            }
            if is_sql_keyword(&upper) {
                out.push_str(&upper);
            } else {
                out.push_str(tok);
            }
        }

        i += 1;
    }

    out.trim().to_string()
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
        if ch == '\'' || ch == '"' {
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
        if matches!(ch, ',' | ';' | '(' | ')') {
            tokens.push(chars.next().unwrap().to_string());
            continue;
        }
        let mut buf = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '\'' | '"') {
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
    }
}

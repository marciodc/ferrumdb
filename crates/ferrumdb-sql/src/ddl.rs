use ferrumdb_core::{ColumnInfo, DriverKind, ForeignKeyInfo, IndexInfo};

/// Generates a `CREATE TABLE` DDL statement (plus `CREATE INDEX` statements)
/// from introspected table metadata.
pub fn generate_table_ddl(
    driver: &DriverKind,
    schema: Option<&str>,
    table_name: &str,
    columns: &[ColumnInfo],
    indexes: &[IndexInfo],
    foreign_keys: &[ForeignKeyInfo],
) -> String {
    let qualified_table = match (driver, schema) {
        (DriverKind::Sqlite, _) | (_, None) => quote_ident(table_name),
        (_, Some(s)) => format!("{}.{}", quote_ident(s), quote_ident(table_name)),
    };

    let mut lines: Vec<String> = Vec::new();
    let mut pk_cols: Vec<String> = Vec::new();

    for col in columns {
        let mut def = format!("    {} {}", quote_ident(&col.name), col.type_name);
        if !col.nullable {
            def.push_str(" NOT NULL");
        }
        if let Some(default_val) = &col.default_value {
            def.push_str(&format!(" DEFAULT {default_val}"));
        }
        lines.push(def);
        if col.is_primary_key {
            pk_cols.push(quote_ident(&col.name));
        }
    }

    if !pk_cols.is_empty() {
        lines.push(format!("    PRIMARY KEY ({})", pk_cols.join(", ")));
    }

    for fk in foreign_keys {
        let cols: Vec<String> = fk.columns.iter().map(|c| quote_ident(c)).collect();
        let ref_cols: Vec<String> = fk
            .referenced_columns
            .iter()
            .map(|c| quote_ident(c))
            .collect();
        lines.push(format!(
            "    CONSTRAINT {} FOREIGN KEY ({}) REFERENCES {} ({})",
            quote_ident(&fk.name),
            cols.join(", "),
            quote_ident(&fk.referenced_table),
            ref_cols.join(", ")
        ));
    }

    let mut ddl = format!("CREATE TABLE {qualified_table} (\n{}\n);", lines.join(",\n"));

    for idx in indexes {
        if idx.name.starts_with("sqlite_autoindex_") || idx.columns.is_empty() {
            continue;
        }
        let unique_kw = if idx.unique { "UNIQUE " } else { "" };
        let idx_cols: Vec<String> = idx.columns.iter().map(|c| quote_ident(c)).collect();
        ddl.push_str(&format!(
            "\n\nCREATE {unique_kw}INDEX {} ON {qualified_table} ({});",
            quote_ident(&idx.name),
            idx_cols.join(", ")
        ));
    }

    ddl
}

/// Generates a `SELECT` template listing all columns for the given table.
pub fn generate_select_template(
    driver: &DriverKind,
    schema: Option<&str>,
    table_name: &str,
    columns: &[ColumnInfo],
    limit: usize,
) -> String {
    let qualified_table = match (driver, schema) {
        (DriverKind::Sqlite, _) | (_, None) => quote_ident(table_name),
        (_, Some(s)) => format!("{}.{}", quote_ident(s), quote_ident(table_name)),
    };
    let col_list = if columns.is_empty() {
        "*".to_string()
    } else {
        columns
            .iter()
            .map(|c| quote_ident(&c.name))
            .collect::<Vec<_>>()
            .join(",\n    ")
    };
    format!("SELECT\n    {col_list}\nFROM {qualified_table}\nLIMIT {limit};")
}

/// Generates an `INSERT INTO` template with placeholder values for the given table.
pub fn generate_insert_template(
    driver: &DriverKind,
    schema: Option<&str>,
    table_name: &str,
    columns: &[ColumnInfo],
) -> String {
    let qualified_table = match (driver, schema) {
        (DriverKind::Sqlite, _) | (_, None) => quote_ident(table_name),
        (_, Some(s)) => format!("{}.{}", quote_ident(s), quote_ident(table_name)),
    };
    if columns.is_empty() {
        return format!("INSERT INTO {qualified_table} DEFAULT VALUES;");
    }
    let col_list: Vec<String> = columns.iter().map(|c| quote_ident(&c.name)).collect();
    let placeholders: Vec<String> = columns
        .iter()
        .map(|c| {
            let ty = c.type_name.to_uppercase();
            if ty.contains("INT") || ty.contains("NUM") || ty.contains("DEC") || ty.contains("REAL") {
                "0".to_string()
            } else if ty.contains("BOOL") {
                "FALSE".to_string()
            } else {
                format!("'<{}>'", c.name)
            }
        })
        .collect();
    format!(
        "INSERT INTO {qualified_table} (\n    {}\n) VALUES (\n    {}\n);",
        col_list.join(", "),
        placeholders.join(", ")
    )
}

/// Generates a Mermaid `erDiagram` from table columns and foreign keys.
pub fn generate_erd_mermaid(
    tables: &[(String, Vec<ColumnInfo>, Vec<ForeignKeyInfo>)],
) -> String {
    let mut out = String::from("erDiagram\n");
    for (name, columns, _) in tables {
        out.push_str(&format!("  {name} {{\n"));
        for col in columns {
            let ty = col.type_name.replace(' ', "_");
            let key = if col.is_primary_key { " PK" } else { "" };
            out.push_str(&format!("    {ty} {}{key}\n", col.name));
        }
        out.push_str("  }\n");
    }
    for (name, _, foreign_keys) in tables {
        for fk in foreign_keys {
            out.push_str(&format!(
                "  {name} }}o--|| {} : \"{}\"\n",
                fk.referenced_table,
                fk.columns.join(", ")
            ));
        }
    }
    out
}

fn quote_ident(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_create_table_with_pk_fk_and_index() {
        let cols = vec![
            ColumnInfo {
                name: "id".into(),
                ordinal_position: 1,
                type_name: "INTEGER".into(),
                nullable: false,
                default_value: None,
                is_primary_key: true,
                comment: None,
            },
            ColumnInfo {
                name: "user_id".into(),
                ordinal_position: 2,
                type_name: "INTEGER".into(),
                nullable: false,
                default_value: None,
                is_primary_key: false,
                comment: None,
            },
        ];
        let fks = vec![ForeignKeyInfo {
            name: "fk_orders_user".into(),
            columns: vec!["user_id".into()],
            referenced_table: "users".into(),
            referenced_columns: vec!["id".into()],
        }];
        let idxs = vec![IndexInfo {
            name: "idx_orders_user".into(),
            unique: false,
            columns: vec!["user_id".into()],
        }];

        let ddl = generate_table_ddl(&DriverKind::Sqlite, None, "orders", &cols, &idxs, &fks);
        assert!(ddl.contains("CREATE TABLE \"orders\""));
        assert!(ddl.contains("PRIMARY KEY (\"id\")"));
        assert!(ddl.contains("FOREIGN KEY (\"user_id\") REFERENCES \"users\" (\"id\")"));
        assert!(ddl.contains("CREATE INDEX \"idx_orders_user\" ON \"orders\" (\"user_id\");"));

        let sel = generate_select_template(&DriverKind::Sqlite, None, "orders", &cols, 100);
        assert!(sel.contains("SELECT\n    \"id\",\n    \"user_id\"\nFROM \"orders\"\nLIMIT 100;"));

        let ins = generate_insert_template(&DriverKind::Sqlite, None, "orders", &cols);
        assert!(ins.contains("INSERT INTO \"orders\""));
        assert!(ins.contains("VALUES (\n    0, 0\n);"));

        let mermaid = generate_erd_mermaid(&[("orders".into(), cols, fks)]);
        assert!(mermaid.starts_with("erDiagram\n"));
        assert!(mermaid.contains("INTEGER id PK"));
        assert!(mermaid.contains("orders }o--|| users : \"user_id\""));
    }
}

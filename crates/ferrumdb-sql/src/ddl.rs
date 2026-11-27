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
    }
}

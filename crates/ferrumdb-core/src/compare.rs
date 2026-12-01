use crate::connection::DriverKind;
use crate::schema::{ColumnInfo, ForeignKeyInfo, IndexInfo};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Snapshot of a table/view and its structural metadata for schema comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSchemaSnapshot {
    pub name: String,
    pub columns: Vec<ColumnInfo>,
    #[serde(default)]
    pub indexes: Vec<IndexInfo>,
    #[serde(default)]
    pub foreign_keys: Vec<ForeignKeyInfo>,
    #[serde(default)]
    pub is_view: bool,
    #[serde(default)]
    pub comment: Option<String>,
}

impl TableSchemaSnapshot {
    pub fn new(name: impl Into<String>, columns: Vec<ColumnInfo>) -> Self {
        Self {
            name: name.into(),
            columns,
            indexes: Vec::new(),
            foreign_keys: Vec::new(),
            is_view: false,
            comment: None,
        }
    }
}

/// Difference detected for a single column between source and target schemas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnDiff {
    Added(String),
    Removed(String),
    Modified {
        column: String,
        left_type: String,
        right_type: String,
        left_nullable: bool,
        right_nullable: bool,
        #[serde(default)]
        left_default: Option<String>,
        #[serde(default)]
        right_default: Option<String>,
        #[serde(default)]
        left_pk: bool,
        #[serde(default)]
        right_pk: bool,
        #[serde(default)]
        left_comment: Option<String>,
        #[serde(default)]
        right_comment: Option<String>,
    },
}

/// Difference detected for an index on a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndexDiff {
    Added(String),
    Removed(String),
    Modified { name: String, details: String },
}

/// Difference detected for a foreign key on a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForeignKeyDiff {
    Added(String),
    Removed(String),
    Modified { name: String, details: String },
}

/// Difference detected for a single table between two schemas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableDiff {
    Added(String),
    Removed(String),
    Modified {
        table: String,
        column_diffs: Vec<ColumnDiff>,
        #[serde(default)]
        index_diffs: Vec<IndexDiff>,
        #[serde(default)]
        fk_diffs: Vec<ForeignKeyDiff>,
        #[serde(default)]
        comment_changed: Option<(Option<String>, Option<String>)>,
    },
}

/// A single dependency-ordered DDL step generated from a schema diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffSqlStep {
    pub id: String,
    pub label: String,
    pub sql: String,
    pub destructive: bool,
    pub selected: bool,
}

/// Computes structural differences between two schema snapshots.
pub fn diff_schemas(
    left: &[TableSchemaSnapshot],
    right: &[TableSchemaSnapshot],
) -> Vec<TableDiff> {
    let left_map: BTreeMap<&str, &TableSchemaSnapshot> =
        left.iter().map(|t| (t.name.as_str(), t)).collect();
    let right_map: BTreeMap<&str, &TableSchemaSnapshot> =
        right.iter().map(|t| (t.name.as_str(), t)).collect();

    let mut diffs = Vec::new();

    for name in left_map.keys() {
        if !right_map.contains_key(name) {
            diffs.push(TableDiff::Removed((*name).to_string()));
        }
    }

    for (name, right_tbl) in &right_map {
        match left_map.get(name) {
            None => diffs.push(TableDiff::Added((*name).to_string())),
            Some(left_tbl) => {
                let col_diffs = diff_columns(&left_tbl.columns, &right_tbl.columns);
                let idx_diffs = diff_indexes(&left_tbl.indexes, &right_tbl.indexes);
                let fk_diffs = diff_fks(&left_tbl.foreign_keys, &right_tbl.foreign_keys);
                let comment_changed = if left_tbl.comment != right_tbl.comment {
                    Some((left_tbl.comment.clone(), right_tbl.comment.clone()))
                } else {
                    None
                };
                if !col_diffs.is_empty()
                    || !idx_diffs.is_empty()
                    || !fk_diffs.is_empty()
                    || comment_changed.is_some()
                {
                    diffs.push(TableDiff::Modified {
                        table: (*name).to_string(),
                        column_diffs: col_diffs,
                        index_diffs: idx_diffs,
                        fk_diffs,
                        comment_changed,
                    });
                }
            }
        }
    }

    diffs
}

fn diff_columns(left: &[ColumnInfo], right: &[ColumnInfo]) -> Vec<ColumnDiff> {
    let left_map: BTreeMap<&str, &ColumnInfo> =
        left.iter().map(|c| (c.name.as_str(), c)).collect();
    let right_map: BTreeMap<&str, &ColumnInfo> =
        right.iter().map(|c| (c.name.as_str(), c)).collect();

    let mut diffs = Vec::new();

    for name in left_map.keys() {
        if !right_map.contains_key(name) {
            diffs.push(ColumnDiff::Removed((*name).to_string()));
        }
    }

    for (name, right_col) in &right_map {
        match left_map.get(name) {
            None => diffs.push(ColumnDiff::Added((*name).to_string())),
            Some(left_col) => {
                if left_col.type_name != right_col.type_name
                    || left_col.nullable != right_col.nullable
                    || left_col.default_value != right_col.default_value
                    || left_col.is_primary_key != right_col.is_primary_key
                    || left_col.comment != right_col.comment
                {
                    diffs.push(ColumnDiff::Modified {
                        column: (*name).to_string(),
                        left_type: left_col.type_name.clone(),
                        right_type: right_col.type_name.clone(),
                        left_nullable: left_col.nullable,
                        right_nullable: right_col.nullable,
                        left_default: left_col.default_value.clone(),
                        right_default: right_col.default_value.clone(),
                        left_pk: left_col.is_primary_key,
                        right_pk: right_col.is_primary_key,
                        left_comment: left_col.comment.clone(),
                        right_comment: right_col.comment.clone(),
                    });
                }
            }
        }
    }

    diffs
}

fn diff_indexes(left: &[IndexInfo], right: &[IndexInfo]) -> Vec<IndexDiff> {
    let left_map: BTreeMap<&str, &IndexInfo> =
        left.iter().map(|i| (i.name.as_str(), i)).collect();
    let right_map: BTreeMap<&str, &IndexInfo> =
        right.iter().map(|i| (i.name.as_str(), i)).collect();
    let mut diffs = Vec::new();

    for name in left_map.keys() {
        if !right_map.contains_key(name) {
            diffs.push(IndexDiff::Removed((*name).to_string()));
        }
    }
    for (name, r_idx) in &right_map {
        match left_map.get(name) {
            None => diffs.push(IndexDiff::Added((*name).to_string())),
            Some(l_idx) => {
                if l_idx.unique != r_idx.unique || l_idx.columns != r_idx.columns {
                    diffs.push(IndexDiff::Modified {
                        name: (*name).to_string(),
                        details: format!(
                            "unique: {} -> {}, cols: [{}] -> [{}]",
                            l_idx.unique,
                            r_idx.unique,
                            l_idx.columns.join(", "),
                            r_idx.columns.join(", ")
                        ),
                    });
                }
            }
        }
    }
    diffs
}

fn diff_fks(left: &[ForeignKeyInfo], right: &[ForeignKeyInfo]) -> Vec<ForeignKeyDiff> {
    let left_map: BTreeMap<&str, &ForeignKeyInfo> =
        left.iter().map(|f| (f.name.as_str(), f)).collect();
    let right_map: BTreeMap<&str, &ForeignKeyInfo> =
        right.iter().map(|f| (f.name.as_str(), f)).collect();
    let mut diffs = Vec::new();

    for name in left_map.keys() {
        if !right_map.contains_key(name) {
            diffs.push(ForeignKeyDiff::Removed((*name).to_string()));
        }
    }
    for (name, r_fk) in &right_map {
        match left_map.get(name) {
            None => diffs.push(ForeignKeyDiff::Added((*name).to_string())),
            Some(l_fk) => {
                if l_fk.columns != r_fk.columns
                    || l_fk.referenced_table != r_fk.referenced_table
                    || l_fk.referenced_columns != r_fk.referenced_columns
                {
                    diffs.push(ForeignKeyDiff::Modified {
                        name: (*name).to_string(),
                        details: format!(
                            "({}) -> {}({})",
                            r_fk.columns.join(", "),
                            r_fk.referenced_table,
                            r_fk.referenced_columns.join(", ")
                        ),
                    });
                }
            }
        }
    }
    diffs
}

fn q_ident(driver: &DriverKind, ident: &str) -> String {
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => {
            format!("`{}`", ident.replace('`', "``"))
        }
        _ => format!("\"{}\"", ident.replace('"', "\"\"")),
    }
}

/// Generates dependency-ordered, dialect-aware DDL steps with destructive markers.
pub fn generate_diff_steps(
    diffs: &[TableDiff],
    right: &[TableSchemaSnapshot],
    driver: &DriverKind,
) -> Vec<DiffSqlStep> {
    let right_map: BTreeMap<&str, &TableSchemaSnapshot> =
        right.iter().map(|t| (t.name.as_str(), t)).collect();

    let mut drop_fk_steps = Vec::new();
    let mut drop_idx_steps = Vec::new();
    let mut create_table_steps = Vec::new();
    let mut alter_col_steps = Vec::new();
    let mut add_idx_steps = Vec::new();
    let mut add_fk_steps = Vec::new();
    let mut destructive_drop_steps = Vec::new();

    for diff in diffs {
        match diff {
            TableDiff::Removed(name) => {
                let qt = q_ident(driver, name);
                destructive_drop_steps.push(DiffSqlStep {
                    id: format!("drop-tbl-{name}"),
                    label: format!("Remover tabela {name}"),
                    sql: format!("DROP TABLE IF EXISTS {qt};"),
                    destructive: true,
                    selected: true,
                });
            }
            TableDiff::Added(name) => {
                let qt = q_ident(driver, name);
                if let Some(tbl) = right_map.get(name.as_str()) {
                    let mut defs: Vec<String> = tbl
                        .columns
                        .iter()
                        .map(|c| {
                            let null_sql = if c.nullable { "" } else { " NOT NULL" };
                            let def_sql = c
                                .default_value
                                .as_deref()
                                .filter(|s| !s.trim().is_empty())
                                .map(|d| format!(" DEFAULT {d}"))
                                .unwrap_or_default();
                            format!(
                                "  {} {}{}{}",
                                q_ident(driver, &c.name),
                                c.type_name,
                                null_sql,
                                def_sql
                            )
                        })
                        .collect();
                    let pks: Vec<String> = tbl
                        .columns
                        .iter()
                        .filter(|c| c.is_primary_key)
                        .map(|c| q_ident(driver, &c.name))
                        .collect();
                    if !pks.is_empty() {
                        defs.push(format!("  PRIMARY KEY ({})", pks.join(", ")));
                    }
                    create_table_steps.push(DiffSqlStep {
                        id: format!("create-tbl-{name}"),
                        label: format!("Criar tabela {name}"),
                        sql: format!("CREATE TABLE {qt} (\n{}\n);", defs.join(",\n")),
                        destructive: false,
                        selected: true,
                    });
                    for idx in &tbl.indexes {
                        let qi = q_ident(driver, &idx.name);
                        let uniq = if idx.unique { "UNIQUE " } else { "" };
                        let cols = idx
                            .columns
                            .iter()
                            .map(|c| q_ident(driver, c))
                            .collect::<Vec<_>>()
                            .join(", ");
                        add_idx_steps.push(DiffSqlStep {
                            id: format!("add-idx-{name}-{}", idx.name),
                            label: format!("Criar índice {}.{}", name, idx.name),
                            sql: format!("CREATE {uniq}INDEX {qi} ON {qt} ({cols});"),
                            destructive: false,
                            selected: true,
                        });
                    }
                    for fk in &tbl.foreign_keys {
                        let qfk = q_ident(driver, &fk.name);
                        let cols = fk
                            .columns
                            .iter()
                            .map(|c| q_ident(driver, c))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let rtbl = q_ident(driver, &fk.referenced_table);
                        let rcols = fk
                            .referenced_columns
                            .iter()
                            .map(|c| q_ident(driver, c))
                            .collect::<Vec<_>>()
                            .join(", ");
                        add_fk_steps.push(DiffSqlStep {
                            id: format!("add-fk-{name}-{}", fk.name),
                            label: format!("Adicionar FK {}.{}", name, fk.name),
                            sql: format!(
                                "ALTER TABLE {qt} ADD CONSTRAINT {qfk} FOREIGN KEY ({cols}) REFERENCES {rtbl} ({rcols});"
                            ),
                            destructive: false,
                            selected: true,
                        });
                    }
                } else {
                    create_table_steps.push(DiffSqlStep {
                        id: format!("create-tbl-{name}"),
                        label: format!("Criar tabela {name}"),
                        sql: format!("-- CREATE TABLE {qt} (...);"),
                        destructive: false,
                        selected: true,
                    });
                }
            }
            TableDiff::Modified {
                table,
                column_diffs,
                index_diffs,
                fk_diffs,
                comment_changed,
            } => {
                let qt = q_ident(driver, table);
                let right_tbl = right_map.get(table.as_str()).copied();
                let right_cols: BTreeMap<&str, &ColumnInfo> = right_tbl
                    .map(|t| t.columns.iter().map(|c| (c.name.as_str(), c)).collect())
                    .unwrap_or_default();

                for cd in column_diffs {
                    match cd {
                        ColumnDiff::Added(col_name) => {
                            let qc = q_ident(driver, col_name);
                            let ty = right_cols
                                .get(col_name.as_str())
                                .map(|c| c.type_name.as_str())
                                .unwrap_or("TEXT");
                            let def_sql = right_cols
                                .get(col_name.as_str())
                                .and_then(|c| c.default_value.as_deref())
                                .filter(|s| !s.trim().is_empty())
                                .map(|d| format!(" DEFAULT {d}"))
                                .unwrap_or_default();
                            alter_col_steps.push(DiffSqlStep {
                                id: format!("add-col-{table}-{col_name}"),
                                label: format!("Adicionar coluna {table}.{col_name}"),
                                sql: format!("ALTER TABLE {qt} ADD COLUMN {qc} {ty}{def_sql};"),
                                destructive: false,
                                selected: true,
                            });
                        }
                        ColumnDiff::Removed(col_name) => {
                            let qc = q_ident(driver, col_name);
                            destructive_drop_steps.push(DiffSqlStep {
                                id: format!("drop-col-{table}-{col_name}"),
                                label: format!("Remover coluna {table}.{col_name}"),
                                sql: format!("ALTER TABLE {qt} DROP COLUMN {qc};"),
                                destructive: true,
                                selected: true,
                            });
                        }
                        ColumnDiff::Modified {
                            column,
                            left_type,
                            right_type,
                            left_nullable,
                            right_nullable,
                            right_default,
                            ..
                        } => {
                            let qc = q_ident(driver, column);
                            let sql = match driver {
                                DriverKind::PostgreSql => {
                                    let mut parts = Vec::new();
                                    if left_type != right_type {
                                        parts.push(format!(
                                            "ALTER TABLE {qt} ALTER COLUMN {qc} TYPE {right_type};"
                                        ));
                                    }
                                    if left_nullable != right_nullable {
                                        let action = if *right_nullable {
                                            "DROP NOT NULL"
                                        } else {
                                            "SET NOT NULL"
                                        };
                                        parts.push(format!(
                                            "ALTER TABLE {qt} ALTER COLUMN {qc} {action};"
                                        ));
                                    }
                                    if let Some(def) = right_default {
                                        parts.push(format!(
                                            "ALTER TABLE {qt} ALTER COLUMN {qc} SET DEFAULT {def};"
                                        ));
                                    }
                                    if parts.is_empty() {
                                        format!("-- ALTER COLUMN {qt}.{qc} (metadata changed);")
                                    } else {
                                        parts.join("\n")
                                    }
                                }
                                DriverKind::MySql | DriverKind::MariaDb => {
                                    let null_kw = if *right_nullable { "NULL" } else { "NOT NULL" };
                                    let def_sql = right_default
                                        .as_deref()
                                        .map(|d| format!(" DEFAULT {d}"))
                                        .unwrap_or_default();
                                    format!(
                                        "ALTER TABLE {qt} MODIFY COLUMN {qc} {right_type} {null_kw}{def_sql};"
                                    )
                                }
                                _ => format!(
                                    "-- ALTER COLUMN {qt}.{qc} ({left_type} null={left_nullable} -> {right_type} null={right_nullable});"
                                ),
                            };
                            alter_col_steps.push(DiffSqlStep {
                                id: format!("mod-col-{table}-{column}"),
                                label: format!("Alterar coluna {table}.{column}"),
                                sql,
                                destructive: false,
                                selected: true,
                            });
                        }
                    }
                }

                for idxd in index_diffs {
                    match idxd {
                        IndexDiff::Removed(idx_name) => {
                            let qi = q_ident(driver, idx_name);
                            let sql = match driver {
                                DriverKind::MySql | DriverKind::MariaDb => {
                                    format!("DROP INDEX {qi} ON {qt};")
                                }
                                _ => format!("DROP INDEX IF EXISTS {qi};"),
                            };
                            drop_idx_steps.push(DiffSqlStep {
                                id: format!("drop-idx-{table}-{idx_name}"),
                                label: format!("Remover índice {table}.{idx_name}"),
                                sql,
                                destructive: true,
                                selected: true,
                            });
                        }
                        IndexDiff::Added(idx_name) | IndexDiff::Modified { name: idx_name, .. } => {
                            if let Some(idx) = right_tbl
                                .and_then(|t| t.indexes.iter().find(|i| i.name == *idx_name))
                            {
                                let qi = q_ident(driver, idx_name);
                                if matches!(idxd, IndexDiff::Modified { .. }) {
                                    let drop_sql = match driver {
                                        DriverKind::MySql | DriverKind::MariaDb => {
                                            format!("DROP INDEX {qi} ON {qt};")
                                        }
                                        _ => format!("DROP INDEX IF EXISTS {qi};"),
                                    };
                                    drop_idx_steps.push(DiffSqlStep {
                                        id: format!("drop-mod-idx-{table}-{idx_name}"),
                                        label: format!("Recriar índice {table}.{idx_name} (drop)"),
                                        sql: drop_sql,
                                        destructive: true,
                                        selected: true,
                                    });
                                }
                                let uniq = if idx.unique { "UNIQUE " } else { "" };
                                let cols = idx
                                    .columns
                                    .iter()
                                    .map(|c| q_ident(driver, c))
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                add_idx_steps.push(DiffSqlStep {
                                    id: format!("add-idx-{table}-{idx_name}"),
                                    label: format!("Criar índice {table}.{idx_name}"),
                                    sql: format!("CREATE {uniq}INDEX {qi} ON {qt} ({cols});"),
                                    destructive: false,
                                    selected: true,
                                });
                            }
                        }
                    }
                }

                for fkd in fk_diffs {
                    match fkd {
                        ForeignKeyDiff::Removed(fk_name) => {
                            let qfk = q_ident(driver, fk_name);
                            let sql = match driver {
                                DriverKind::MySql | DriverKind::MariaDb => {
                                    format!("ALTER TABLE {qt} DROP FOREIGN KEY {qfk};")
                                }
                                _ => format!("ALTER TABLE {qt} DROP CONSTRAINT IF EXISTS {qfk};"),
                            };
                            drop_fk_steps.push(DiffSqlStep {
                                id: format!("drop-fk-{table}-{fk_name}"),
                                label: format!("Remover FK {table}.{fk_name}"),
                                sql,
                                destructive: true,
                                selected: true,
                            });
                        }
                        ForeignKeyDiff::Added(fk_name)
                        | ForeignKeyDiff::Modified { name: fk_name, .. } => {
                            if let Some(fk) = right_tbl
                                .and_then(|t| t.foreign_keys.iter().find(|f| f.name == *fk_name))
                            {
                                let qfk = q_ident(driver, fk_name);
                                if matches!(fkd, ForeignKeyDiff::Modified { .. }) {
                                    let drop_sql = match driver {
                                        DriverKind::MySql | DriverKind::MariaDb => {
                                            format!("ALTER TABLE {qt} DROP FOREIGN KEY {qfk};")
                                        }
                                        _ => {
                                            format!("ALTER TABLE {qt} DROP CONSTRAINT IF EXISTS {qfk};")
                                        }
                                    };
                                    drop_fk_steps.push(DiffSqlStep {
                                        id: format!("drop-mod-fk-{table}-{fk_name}"),
                                        label: format!("Recriar FK {table}.{fk_name} (drop)"),
                                        sql: drop_sql,
                                        destructive: true,
                                        selected: true,
                                    });
                                }
                                let cols = fk
                                    .columns
                                    .iter()
                                    .map(|c| q_ident(driver, c))
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                let rtbl = q_ident(driver, &fk.referenced_table);
                                let rcols = fk
                                    .referenced_columns
                                    .iter()
                                    .map(|c| q_ident(driver, c))
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                add_fk_steps.push(DiffSqlStep {
                                    id: format!("add-fk-{table}-{fk_name}"),
                                    label: format!("Adicionar FK {table}.{fk_name}"),
                                    sql: format!(
                                        "ALTER TABLE {qt} ADD CONSTRAINT {qfk} FOREIGN KEY ({cols}) REFERENCES {rtbl} ({rcols});"
                                    ),
                                    destructive: false,
                                    selected: true,
                                });
                            }
                        }
                    }
                }

                if let Some((_, Some(new_comment))) = comment_changed
                    && *driver == DriverKind::PostgreSql
                {
                    alter_col_steps.push(DiffSqlStep {
                        id: format!("comment-tbl-{table}"),
                        label: format!("Atualizar comentário da tabela {table}"),
                        sql: format!(
                            "COMMENT ON TABLE {qt} IS '{}';",
                            new_comment.replace('\'', "''")
                        ),
                        destructive: false,
                        selected: true,
                    });
                }
            }
        }
    }

    let mut ordered = Vec::new();
    ordered.extend(drop_fk_steps);
    ordered.extend(drop_idx_steps);
    ordered.extend(create_table_steps);
    ordered.extend(alter_col_steps);
    ordered.extend(add_idx_steps);
    ordered.extend(add_fk_steps);
    ordered.extend(destructive_drop_steps);
    ordered
}

/// Generates a best-effort SQL migration script from a list of `TableDiff`s.
pub fn generate_diff_sql(diffs: &[TableDiff], right: &[TableSchemaSnapshot]) -> String {
    if diffs.is_empty() {
        return "-- Nenhuma diferença estrutural encontrada.\n".to_string();
    }
    let steps = generate_diff_steps(diffs, right, &DriverKind::PostgreSql);
    let mut out = String::from("-- FerrumDB Schema Diff Migration Script\n");
    for step in steps {
        if step.destructive {
            out.push_str(&format!("-- [DESTRUTIVO] {}\n", step.label));
        }
        out.push_str(&step.sql);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(name: &str, ty: &str, nullable: bool) -> ColumnInfo {
        ColumnInfo {
            name: name.into(),
            ordinal_position: 1,
            type_name: ty.into(),
            nullable,
            default_value: None,
            is_primary_key: false,
            comment: None,
        }
    }

    #[test]
    fn detects_added_removed_and_modified_tables_and_columns() {
        let left = vec![
            TableSchemaSnapshot::new(
                "users",
                vec![col("id", "INTEGER", false), col("legacy", "TEXT", true)],
            ),
            TableSchemaSnapshot::new("old_logs", vec![col("id", "INTEGER", false)]),
        ];
        let mut right_users = TableSchemaSnapshot::new(
            "users",
            vec![col("id", "BIGINT", false), col("email", "TEXT", false)],
        );
        right_users.indexes.push(IndexInfo {
            name: "idx_users_email".into(),
            columns: vec!["email".into()],
            unique: true,
        });
        let right = vec![
            right_users,
            TableSchemaSnapshot::new("orders", vec![col("id", "INTEGER", false)]),
        ];

        let diffs = diff_schemas(&left, &right);
        assert_eq!(diffs.len(), 3);
        assert!(diffs.contains(&TableDiff::Removed("old_logs".into())));
        assert!(diffs.contains(&TableDiff::Added("orders".into())));
        assert!(diffs.iter().any(|d| matches!(
            d,
            TableDiff::Modified { table, column_diffs, index_diffs, .. }
                if table == "users" && column_diffs.len() == 3 && index_diffs.len() == 1
        )));

        let steps = generate_diff_steps(&diffs, &right, &DriverKind::PostgreSql);
        assert!(steps.iter().any(|s| s.destructive && s.sql.contains("DROP TABLE IF EXISTS \"old_logs\"")));
        assert!(steps.iter().any(|s| !s.destructive && s.sql.contains("CREATE UNIQUE INDEX \"idx_users_email\"")));

        let sql = generate_diff_sql(&diffs, &right);
        assert!(sql.contains("DROP TABLE IF EXISTS \"old_logs\";"));
        assert!(sql.contains("CREATE TABLE \"orders\""));
        assert!(sql.contains("ALTER TABLE \"users\" ADD COLUMN \"email\" TEXT;"));
        assert!(sql.contains("ALTER TABLE \"users\" DROP COLUMN \"legacy\";"));
    }
}

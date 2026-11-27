use crate::schema::ColumnInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Snapshot of a table and its columns for schema comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSchemaSnapshot {
    pub name: String,
    pub columns: Vec<ColumnInfo>,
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
    },
}

/// Difference detected for a single table between two schemas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableDiff {
    Added(String),
    Removed(String),
    Modified {
        table: String,
        column_diffs: Vec<ColumnDiff>,
    },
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

    for (name, _) in &left_map {
        if !right_map.contains_key(name) {
            diffs.push(TableDiff::Removed((*name).to_string()));
        }
    }

    for (name, right_tbl) in &right_map {
        match left_map.get(name) {
            None => diffs.push(TableDiff::Added((*name).to_string())),
            Some(left_tbl) => {
                let col_diffs = diff_columns(&left_tbl.columns, &right_tbl.columns);
                if !col_diffs.is_empty() {
                    diffs.push(TableDiff::Modified {
                        table: (*name).to_string(),
                        column_diffs: col_diffs,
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

    for (name, _) in &left_map {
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
                {
                    diffs.push(ColumnDiff::Modified {
                        column: (*name).to_string(),
                        left_type: left_col.type_name.clone(),
                        right_type: right_col.type_name.clone(),
                        left_nullable: left_col.nullable,
                        right_nullable: right_col.nullable,
                    });
                }
            }
        }
    }

    diffs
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
            TableSchemaSnapshot {
                name: "users".into(),
                columns: vec![col("id", "INTEGER", false), col("legacy", "TEXT", true)],
            },
            TableSchemaSnapshot {
                name: "old_logs".into(),
                columns: vec![col("id", "INTEGER", false)],
            },
        ];
        let right = vec![
            TableSchemaSnapshot {
                name: "users".into(),
                columns: vec![col("id", "BIGINT", false), col("email", "TEXT", false)],
            },
            TableSchemaSnapshot {
                name: "orders".into(),
                columns: vec![col("id", "INTEGER", false)],
            },
        ];

        let diffs = diff_schemas(&left, &right);
        assert_eq!(diffs.len(), 3);
        assert!(diffs.contains(&TableDiff::Removed("old_logs".into())));
        assert!(diffs.contains(&TableDiff::Added("orders".into())));
        assert!(diffs.iter().any(|d| matches!(
            d,
            TableDiff::Modified { table, column_diffs }
                if table == "users" && column_diffs.len() == 3
        )));
    }
}

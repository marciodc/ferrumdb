use crate::{DbError, DbResult, DbValue, DriverKind, ResultSet};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub enum RowDiffKind {
    Added,
    Removed,
    Modified {
        changed_columns: Vec<(String, DbValue, DbValue)>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DataDiffEntry {
    pub key: String,
    pub key_value: DbValue,
    pub kind: RowDiffKind,
    pub source_row: Option<Vec<DbValue>>,
    pub target_row: Option<Vec<DbValue>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DataDiffReport {
    pub table_name: String,
    pub key_column: String,
    pub columns: Vec<String>,
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    pub unchanged: usize,
    pub entries: Vec<DataDiffEntry>,
}

/// Compares rows between `source` (baseline) and `target` `ResultSet`s keyed by `key_column`.
pub fn diff_result_sets(
    table_name: &str,
    key_column: &str,
    source: &ResultSet,
    target: &ResultSet,
) -> DbResult<DataDiffReport> {
    let src_key_idx = source
        .columns
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case(key_column))
        .ok_or_else(|| DbError::InvalidConfig(format!("Key column '{key_column}' not found in source")))?;
    let dst_key_idx = target
        .columns
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case(key_column))
        .ok_or_else(|| DbError::InvalidConfig(format!("Key column '{key_column}' not found in target")))?;

    let columns: Vec<String> = source.columns.iter().map(|c| c.name.clone()).collect();
    let dst_col_map: Vec<Option<usize>> = columns
        .iter()
        .map(|name| {
            target
                .columns
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(name))
        })
        .collect();

    let mut src_map: BTreeMap<String, (DbValue, &Vec<DbValue>)> = BTreeMap::new();
    for row in &source.rows {
        if let Some(kval) = row.get(src_key_idx) {
            src_map.insert(kval.display_string(), (kval.clone(), row));
        }
    }

    let mut dst_map: BTreeMap<String, (DbValue, &Vec<DbValue>)> = BTreeMap::new();
    for row in &target.rows {
        if let Some(kval) = row.get(dst_key_idx) {
            dst_map.insert(kval.display_string(), (kval.clone(), row));
        }
    }

    let all_keys: BTreeSet<String> = src_map.keys().chain(dst_map.keys()).cloned().collect();
    let mut added = 0usize;
    let mut removed = 0usize;
    let mut modified = 0usize;
    let mut unchanged = 0usize;
    let mut entries = Vec::new();

    for key in all_keys {
        match (src_map.get(&key), dst_map.get(&key)) {
            (Some((kval, srow)), None) => {
                // Present in source (desired/baseline) but missing in target -> needs INSERT into target
                added += 1;
                entries.push(DataDiffEntry {
                    key,
                    key_value: kval.clone(),
                    kind: RowDiffKind::Added,
                    source_row: Some((*srow).clone()),
                    target_row: None,
                });
            }
            (None, Some((kval, drow))) => {
                // Present in target only -> needs DELETE from target
                removed += 1;
                entries.push(DataDiffEntry {
                    key,
                    key_value: kval.clone(),
                    kind: RowDiffKind::Removed,
                    source_row: None,
                    target_row: Some((*drow).clone()),
                });
            }
            (Some((kval, srow)), Some((_, drow))) => {
                let mut changed = Vec::new();
                for (ci, col_name) in columns.iter().enumerate() {
                    let s_val = srow.get(ci).cloned().unwrap_or(DbValue::Null);
                    let d_val = dst_col_map[ci]
                        .and_then(|di| drow.get(di))
                        .cloned()
                        .unwrap_or(DbValue::Null);
                    if s_val != d_val {
                        changed.push((col_name.clone(), s_val, d_val));
                    }
                }
                if changed.is_empty() {
                    unchanged += 1;
                } else {
                    modified += 1;
                    entries.push(DataDiffEntry {
                        key,
                        key_value: kval.clone(),
                        kind: RowDiffKind::Modified {
                            changed_columns: changed,
                        },
                        source_row: Some((*srow).clone()),
                        target_row: Some((*drow).clone()),
                    });
                }
            }
            (None, None) => {}
        }
    }

    Ok(DataDiffReport {
        table_name: table_name.to_string(),
        key_column: key_column.to_string(),
        columns,
        added,
        removed,
        modified,
        unchanged,
        entries,
    })
}

fn quote_ident(driver: &DriverKind, name: &str) -> String {
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => format!("`{}`", name.replace('`', "``")),
        _ => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

fn sql_literal(val: &DbValue) -> String {
    match val {
        DbValue::Null => "NULL".to_string(),
        DbValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        DbValue::Int(i) => i.to_string(),
        DbValue::Float(f) => f.to_string(),
        DbValue::Decimal(s) => s.clone(),
        DbValue::Bytes(b) => format!("'0x{}'", b.iter().map(|x| format!("{x:02x}")).collect::<String>()),
        DbValue::Json(v) => format!("'{}'", v.to_string().replace('\'', "''")),
        other => format!("'{}'", other.display_string().replace('\'', "''")),
    }
}

/// Generates SQL statements (`INSERT`, `UPDATE`, `DELETE`) to sync target to match source.
pub fn generate_data_sync_sql(
    driver: &DriverKind,
    qualified_table: &str,
    report: &DataDiffReport,
) -> Vec<String> {
    let key_ident = quote_ident(driver, &report.key_column);
    let col_list = report
        .columns
        .iter()
        .map(|c| quote_ident(driver, c))
        .collect::<Vec<_>>()
        .join(", ");

    let mut stmts = Vec::new();
    for entry in &report.entries {
        match &entry.kind {
            RowDiffKind::Added => {
                if let Some(row) = &entry.source_row {
                    let vals = row.iter().map(sql_literal).collect::<Vec<_>>().join(", ");
                    stmts.push(format!(
                        "INSERT INTO {qualified_table} ({col_list}) VALUES ({vals});"
                    ));
                }
            }
            RowDiffKind::Modified { changed_columns } => {
                let sets = changed_columns
                    .iter()
                    .map(|(col, new_v, _)| {
                        format!("{} = {}", quote_ident(driver, col), sql_literal(new_v))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                stmts.push(format!(
                    "UPDATE {qualified_table} SET {sets} WHERE {key_ident} = {};",
                    sql_literal(&entry.key_value)
                ));
            }
            RowDiffKind::Removed => {
                stmts.push(format!(
                    "DELETE FROM {qualified_table} WHERE {key_ident} = {};",
                    sql_literal(&entry.key_value)
                ));
            }
        }
    }
    stmts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnMeta, DataType, ExecutionStats};

    fn make_rs(rows: Vec<Vec<DbValue>>) -> ResultSet {
        ResultSet {
            columns: vec![
                ColumnMeta {
                    name: "id".into(),
                    data_type: DataType::Integer,
                    native_type: "int".into(),
                    nullable: false,
                },
                ColumnMeta {
                    name: "nome".into(),
                    data_type: DataType::Text,
                    native_type: "text".into(),
                    nullable: true,
                },
            ],
            rows,
            stats: ExecutionStats::default(),
            truncated: false,
        }
    }

    #[test]
    fn diffs_rows_and_generates_sync_sql() {
        let src = make_rs(vec![
            vec![DbValue::Int(1), DbValue::Text("Ana".into())],
            vec![DbValue::Int(2), DbValue::Text("Bruno Atualizado".into())],
            vec![DbValue::Int(3), DbValue::Text("Carla".into())],
        ]);
        let dst = make_rs(vec![
            vec![DbValue::Int(1), DbValue::Text("Ana".into())],
            vec![DbValue::Int(2), DbValue::Text("Bruno".into())],
            vec![DbValue::Int(4), DbValue::Text("Antigo".into())],
        ]);

        let report = diff_result_sets("users", "id", &src, &dst).unwrap();
        assert_eq!(report.unchanged, 1);
        assert_eq!(report.modified, 1);
        assert_eq!(report.added, 1);
        assert_eq!(report.removed, 1);

        let sql = generate_data_sync_sql(&DriverKind::PostgreSql, "\"public\".\"users\"", &report);
        assert_eq!(sql.len(), 3);
        assert!(sql.iter().any(|s| s.starts_with("UPDATE \"public\".\"users\" SET \"nome\" = 'Bruno Atualizado'")));
        assert!(sql.iter().any(|s| s.starts_with("INSERT INTO \"public\".\"users\"")));
        assert!(sql.iter().any(|s| s.starts_with("DELETE FROM \"public\".\"users\" WHERE \"id\" = 4")));
    }
}

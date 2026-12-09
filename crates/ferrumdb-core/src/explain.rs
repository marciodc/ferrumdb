use crate::{DbValue, DriverKind, ResultSet};
use serde_json::Value;
use std::collections::HashMap;

/// Normalized execution plan node across PostgreSQL, MySQL/MariaDB, and SQLite.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplainPlanNode {
    pub operation: String,
    pub relation: Option<String>,
    pub startup_cost: Option<f64>,
    pub total_cost: Option<f64>,
    pub actual_time_ms: Option<f64>,
    pub plan_rows: Option<u64>,
    pub actual_rows: Option<u64>,
    pub filter: Option<String>,
    pub extra: Option<String>,
    pub is_bottleneck: bool,
    pub children: Vec<ExplainPlanNode>,
}

impl ExplainPlanNode {
    pub fn max_cost(&self) -> f64 {
        let own = self.total_cost.unwrap_or(0.0);
        self.children
            .iter()
            .map(Self::max_cost)
            .fold(own, f64::max)
    }

    pub fn count_nodes(&self) -> usize {
        1 + self.children.iter().map(Self::count_nodes).sum::<usize>()
    }

    pub fn count_bottlenecks(&self) -> usize {
        usize::from(self.is_bottleneck)
            + self
                .children
                .iter()
                .map(Self::count_bottlenecks)
                .sum::<usize>()
    }
}

/// Builds a driver-appropriate `EXPLAIN` statement for visual plan inspection.
pub fn explain_sql_for_driver(driver: &DriverKind, query_sql: &str) -> String {
    let clean = query_sql.trim().trim_end_matches(';');
    match driver {
        DriverKind::PostgreSql => format!("EXPLAIN (FORMAT JSON) {clean}"),
        DriverKind::MySql | DriverKind::MariaDb => format!("EXPLAIN FORMAT=JSON {clean}"),
        DriverKind::Sqlite => format!("EXPLAIN QUERY PLAN {clean}"),
        _ => format!("EXPLAIN {clean}"),
    }
}

/// Parses an `EXPLAIN` `ResultSet` into a tree of [`ExplainPlanNode`]s.
pub fn parse_explain_plan(driver: &DriverKind, rs: &ResultSet) -> Vec<ExplainPlanNode> {
    if rs.rows.is_empty() {
        return Vec::new();
    }

    // Try JSON payload first (PostgreSQL `FORMAT JSON` or MySQL `FORMAT=JSON`).
    if let Some(json_str) = extract_json_payload(rs)
        && let Ok(val) = serde_json::from_str::<Value>(&json_str)
    {
        if let Some(pg_root) = parse_pg_json_root(&val) {
            return vec![pg_root];
        }
        if let Some(my_root) = parse_mysql_json_root(&val) {
            return vec![my_root];
        }
    }

    match driver {
        DriverKind::Sqlite => parse_sqlite_eqp(rs),
        DriverKind::MySql | DriverKind::MariaDb => parse_mysql_tabular(rs),
        _ => parse_text_lines(rs),
    }
}

fn extract_json_payload(rs: &ResultSet) -> Option<String> {
    let mut joined = String::new();
    for row in &rs.rows {
        if let Some(cell) = row.first() {
            match cell {
                DbValue::Json(v) => return Some(v.to_string()),
                DbValue::Text(s) => joined.push_str(s),
                other => joined.push_str(&other.display_string()),
            }
        }
    }
    let trimmed = joined.trim();
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn parse_pg_json_root(val: &Value) -> Option<ExplainPlanNode> {
    let plan_obj = match val {
        Value::Array(arr) => arr.first()?.get("Plan")?,
        Value::Object(obj) => obj.get("Plan")?,
        _ => return None,
    };
    Some(parse_pg_plan_node(plan_obj))
}

fn parse_pg_plan_node(obj: &Value) -> ExplainPlanNode {
    let operation = obj
        .get("Node Type")
        .and_then(Value::as_str)
        .unwrap_or("Plan")
        .to_string();
    let relation = obj
        .get("Relation Name")
        .and_then(Value::as_str)
        .map(str::to_string);
    let startup_cost = obj.get("Startup Cost").and_then(Value::as_f64);
    let total_cost = obj.get("Total Cost").and_then(Value::as_f64);
    let actual_time_ms = obj.get("Actual Total Time").and_then(Value::as_f64);
    let plan_rows = obj.get("Plan Rows").and_then(Value::as_u64);
    let actual_rows = obj.get("Actual Rows").and_then(Value::as_u64);
    let filter = obj
        .get("Filter")
        .or_else(|| obj.get("Index Cond"))
        .or_else(|| obj.get("Hash Cond"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let extra = obj
        .get("Index Name")
        .and_then(Value::as_str)
        .map(|idx| format!("Index: {idx}"));

    let seq_scan_heavy = operation.contains("Seq Scan")
        && (plan_rows.unwrap_or(0) >= 100 || total_cost.unwrap_or(0.0) >= 50.0);
    let row_misestimate = match (plan_rows, actual_rows) {
        (Some(p), Some(a)) if p > 0 && a > 0 => {
            let ratio = (p.max(a) as f64) / (p.min(a) as f64);
            ratio > 10.0
        }
        _ => false,
    };

    let children = obj
        .get("Plans")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().map(parse_pg_plan_node).collect())
        .unwrap_or_default();

    ExplainPlanNode {
        operation,
        relation,
        startup_cost,
        total_cost,
        actual_time_ms,
        plan_rows,
        actual_rows,
        filter,
        extra,
        is_bottleneck: seq_scan_heavy || row_misestimate,
        children,
    }
}

fn parse_mysql_json_root(val: &Value) -> Option<ExplainPlanNode> {
    let qb = val.get("query_block")?;
    let cost_info = qb.get("cost_info");
    let total_cost = cost_info
        .and_then(|c| c.get("query_cost"))
        .and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse::<f64>().ok()));

    let mut children = Vec::new();
    if let Some(tbl) = qb.get("table") {
        children.push(parse_mysql_json_table(tbl));
    }
    if let Some(nested) = qb.get("nested_loop").and_then(Value::as_array) {
        for item in nested {
            if let Some(tbl) = item.get("table") {
                children.push(parse_mysql_json_table(tbl));
            }
        }
    }

    Some(ExplainPlanNode {
        operation: "Query Block".to_string(),
        relation: qb
            .get("select_id")
            .and_then(Value::as_u64)
            .map(|id| format!("select #{id}")),
        startup_cost: None,
        total_cost,
        actual_time_ms: None,
        plan_rows: None,
        actual_rows: None,
        filter: None,
        extra: None,
        is_bottleneck: false,
        children,
    })
}

fn parse_mysql_json_table(tbl: &Value) -> ExplainPlanNode {
    let access_type = tbl
        .get("access_type")
        .and_then(Value::as_str)
        .unwrap_or("table");
    let relation = tbl
        .get("table_name")
        .and_then(Value::as_str)
        .map(str::to_string);
    let plan_rows = tbl.get("rows_examined_per_scan").and_then(Value::as_u64);
    let total_cost = tbl
        .get("cost_info")
        .and_then(|c| c.get("read_cost"))
        .and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse::<f64>().ok()));
    let filter = tbl
        .get("attached_condition")
        .and_then(Value::as_str)
        .map(str::to_string);
    let extra = tbl
        .get("key")
        .and_then(Value::as_str)
        .map(|k| format!("Key: {k}"));
    let is_bottleneck = access_type.eq_ignore_ascii_case("ALL");

    ExplainPlanNode {
        operation: format!("Access: {access_type}"),
        relation,
        startup_cost: None,
        total_cost,
        actual_time_ms: None,
        plan_rows,
        actual_rows: None,
        filter,
        extra,
        is_bottleneck,
        children: Vec::new(),
    }
}

fn parse_sqlite_eqp(rs: &ResultSet) -> Vec<ExplainPlanNode> {
    let mut nodes: HashMap<i64, ExplainPlanNode> = HashMap::new();
    let mut order: Vec<(i64, i64)> = Vec::new();

    for row in &rs.rows {
        let id = row
            .first()
            .and_then(|v| match v {
                DbValue::Int(i) => Some(*i),
                _ => v.display_string().parse::<i64>().ok(),
            })
            .unwrap_or(order.len() as i64);
        let parent = row
            .get(1)
            .and_then(|v| match v {
                DbValue::Int(i) => Some(*i),
                _ => v.display_string().parse::<i64>().ok(),
            })
            .unwrap_or(0);
        let detail = row
            .last()
            .map(DbValue::display_string)
            .unwrap_or_default();
        let is_scan = detail.to_ascii_uppercase().starts_with("SCAN ")
            && !detail.to_ascii_uppercase().contains("USING INDEX")
            && !detail.to_ascii_uppercase().contains("COVERING INDEX");

        nodes.insert(
            id,
            ExplainPlanNode {
                operation: detail,
                relation: None,
                startup_cost: None,
                total_cost: None,
                actual_time_ms: None,
                plan_rows: None,
                actual_rows: None,
                filter: None,
                extra: None,
                is_bottleneck: is_scan,
                children: Vec::new(),
            },
        );
        order.push((id, parent));
    }

    // Attach children bottom-up in reverse order so nested nodes preserve hierarchy.
    for &(id, parent) in order.iter().rev() {
        if parent != 0
            && parent != id
            && nodes.contains_key(&parent)
            && let Some(child) = nodes.remove(&id)
            && let Some(p_node) = nodes.get_mut(&parent)
        {
            p_node.children.insert(0, child);
        }
    }

    order
        .into_iter()
        .filter_map(|(id, _)| nodes.remove(&id))
        .collect()
}

fn parse_mysql_tabular(rs: &ResultSet) -> Vec<ExplainPlanNode> {
    let col_ix = |name: &str| {
        rs.columns
            .iter()
            .position(|c| c.name.eq_ignore_ascii_case(name))
    };
    let tbl_i = col_ix("table");
    let type_i = col_ix("type");
    let key_i = col_ix("key");
    let rows_i = col_ix("rows");
    let extra_i = col_ix("Extra");

    rs.rows
        .iter()
        .map(|row| {
            let access = type_i
                .and_then(|i| row.get(i))
                .map(DbValue::display_string)
                .unwrap_or_else(|| "Scan".to_string());
            let relation = tbl_i
                .and_then(|i| row.get(i))
                .map(DbValue::display_string)
                .filter(|s| !s.is_empty() && s != "NULL");
            let plan_rows = rows_i
                .and_then(|i| row.get(i))
                .and_then(|v| v.display_string().parse::<u64>().ok());
            let extra = extra_i
                .and_then(|i| row.get(i))
                .map(DbValue::display_string)
                .filter(|s| !s.is_empty() && s != "NULL");
            let key = key_i
                .and_then(|i| row.get(i))
                .map(DbValue::display_string)
                .filter(|s| !s.is_empty() && s != "NULL");
            let is_bottleneck = access.eq_ignore_ascii_case("ALL");

            ExplainPlanNode {
                operation: format!("Access: {access}"),
                relation,
                startup_cost: None,
                total_cost: None,
                actual_time_ms: None,
                plan_rows,
                actual_rows: None,
                filter: key.map(|k| format!("Key: {k}")),
                extra,
                is_bottleneck,
                children: Vec::new(),
            }
        })
        .collect()
}

fn parse_text_lines(rs: &ResultSet) -> Vec<ExplainPlanNode> {
    rs.rows
        .iter()
        .map(|row| {
            let line = row
                .iter()
                .map(DbValue::display_string)
                .collect::<Vec<_>>()
                .join(" | ");
            let is_bottleneck = line.contains("Seq Scan") || line.contains("FULL");
            ExplainPlanNode {
                operation: line,
                relation: None,
                startup_cost: None,
                total_cost: None,
                actual_time_ms: None,
                plan_rows: None,
                actual_rows: None,
                filter: None,
                extra: None,
                is_bottleneck,
                children: Vec::new(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnMeta, DataType, ExecutionStats};

    #[test]
    fn parses_postgres_json_explain_tree_and_flags_seq_scan() {
        let json = r#"[{
            "Plan": {
                "Node Type": "Sort",
                "Startup Cost": 120.5,
                "Total Cost": 135.0,
                "Plan Rows": 500,
                "Plans": [
                    {
                        "Node Type": "Seq Scan",
                        "Relation Name": "orders",
                        "Startup Cost": 0.0,
                        "Total Cost": 85.0,
                        "Plan Rows": 500,
                        "Filter": "(status = 'open'::text)"
                    }
                ]
            }
        }]"#;
        let rs = ResultSet {
            columns: vec![ColumnMeta {
                name: "QUERY PLAN".into(),
                data_type: DataType::Json,
                native_type: "json".into(),
                nullable: false,
            }],
            rows: vec![vec![DbValue::Text(json.into())]],
            stats: ExecutionStats::default(),
            truncated: false,
        };
        let nodes = parse_explain_plan(&DriverKind::PostgreSql, &rs);
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].operation, "Sort");
        assert_eq!(nodes[0].children.len(), 1);
        assert_eq!(nodes[0].children[0].operation, "Seq Scan");
        assert_eq!(nodes[0].children[0].relation.as_deref(), Some("orders"));
        assert!(nodes[0].children[0].is_bottleneck);
        assert_eq!(nodes[0].count_nodes(), 2);
        assert_eq!(nodes[0].count_bottlenecks(), 1);
    }

    #[test]
    fn parses_sqlite_eqp_hierarchy() {
        let rs = ResultSet {
            columns: vec![
                ColumnMeta { name: "id".into(), data_type: DataType::Integer, native_type: "int".into(), nullable: false },
                ColumnMeta { name: "parent".into(), data_type: DataType::Integer, native_type: "int".into(), nullable: false },
                ColumnMeta { name: "notused".into(), data_type: DataType::Integer, native_type: "int".into(), nullable: false },
                ColumnMeta { name: "detail".into(), data_type: DataType::Text, native_type: "text".into(), nullable: false },
            ],
            rows: vec![
                vec![DbValue::Int(2), DbValue::Int(0), DbValue::Int(0), DbValue::Text("SCAN users".into())],
                vec![DbValue::Int(4), DbValue::Int(2), DbValue::Int(0), DbValue::Text("SEARCH orders USING INDEX idx_user".into())],
            ],
            stats: ExecutionStats::default(),
            truncated: false,
        };
        let nodes = parse_explain_plan(&DriverKind::Sqlite, &rs);
        assert_eq!(nodes.len(), 1);
        assert!(nodes[0].is_bottleneck);
        assert_eq!(nodes[0].children.len(), 1);
        assert!(!nodes[0].children[0].is_bottleneck);
    }
}

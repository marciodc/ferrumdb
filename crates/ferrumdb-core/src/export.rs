use crate::value::{DbValue, ResultSet};
use serde_json::{Map, Value};

/// Exports a `ResultSet` to RFC 4180-compatible CSV.
pub fn export_csv(result: &ResultSet) -> String {
    let mut out = String::new();

    for (idx, col) in result.columns.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_csv_field(&mut out, &col.name);
    }
    out.push('\n');

    for row in &result.rows {
        for (idx, cell) in row.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let text = match cell {
                DbValue::Null => String::new(),
                other => other.display_string(),
            };
            push_csv_field(&mut out, &text);
        }
        out.push('\n');
    }

    out
}

fn push_csv_field(out: &mut String, field: &str) {
    if field.contains([',', '"', '\n', '\r']) {
        out.push('"');
        for ch in field.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
    } else {
        out.push_str(field);
    }
}

/// Exports a `ResultSet` as a pretty-printed JSON array of objects.
pub fn export_json(result: &ResultSet) -> Result<String, serde_json::Error> {
    let objects: Vec<Value> = result
        .rows
        .iter()
        .map(|row| {
            let mut map = Map::with_capacity(result.columns.len());
            for (idx, col) in result.columns.iter().enumerate() {
                let val = row
                    .get(idx)
                    .map(db_value_to_json)
                    .unwrap_or(Value::Null);
                map.insert(col.name.clone(), val);
            }
            Value::Object(map)
        })
        .collect();

    serde_json::to_string_pretty(&objects)
}

fn db_value_to_json(val: &DbValue) -> Value {
    match val {
        DbValue::Null => Value::Null,
        DbValue::Bool(b) => Value::Bool(*b),
        DbValue::Int(i) => Value::Number((*i).into()),
        DbValue::Float(f) => serde_json::Number::from_f64(*f)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        DbValue::Text(s) => Value::String(s.clone()),
        DbValue::Bytes(b) => Value::String(format!("<{} bytes>", b.len())),
        DbValue::Json(v) => v.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{ColumnMeta, DataType, ExecutionStats};

    fn sample_result() -> ResultSet {
        ResultSet {
            columns: vec![
                ColumnMeta {
                    name: "id".into(),
                    data_type: DataType::Integer,
                    native_type: "INTEGER".into(),
                    nullable: false,
                },
                ColumnMeta {
                    name: "note".into(),
                    data_type: DataType::Text,
                    native_type: "TEXT".into(),
                    nullable: true,
                },
            ],
            rows: vec![
                vec![DbValue::Int(1), DbValue::Text("hello, \"world\"".into())],
                vec![DbValue::Int(2), DbValue::Null],
            ],
            stats: ExecutionStats::default(),
            truncated: false,
        }
    }

    #[test]
    fn exports_csv_with_escaping() {
        let csv = export_csv(&sample_result());
        assert_eq!(csv, "id,note\n1,\"hello, \"\"world\"\"\"\n2,\n");
    }

    #[test]
    fn exports_json_array() {
        let json = export_json(&sample_result()).unwrap();
        let parsed: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed[0]["id"], 1);
        assert_eq!(parsed[0]["note"], "hello, \"world\"");
        assert_eq!(parsed[1]["note"], Value::Null);
    }
}

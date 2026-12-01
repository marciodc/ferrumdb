use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt;

/// Logical SQL/database data types normalized across drivers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataType {
    Null,
    Boolean,
    Integer,
    Float,
    Decimal,
    Text,
    Blob,
    Date,
    Time,
    Timestamp,
    Uuid,
    Json,
    Array(Box<DataType>),
    Custom(String),
}

/// Typed cell value returned from queries or bound as parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DbValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Decimal(String),
    Text(String),
    Bytes(Vec<u8>),
    Date(String),
    Time(String),
    Timestamp(String),
    Uuid(String),
    Json(serde_json::Value),
    Array(Vec<DbValue>),
    Raw { type_name: String, value: String },
}

impl DbValue {
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Formats the value for display in data grids and exports.
    pub fn display_string(&self) -> String {
        match self {
            Self::Null => "[NULL]".to_string(),
            Self::Bool(b) => b.to_string(),
            Self::Int(i) => i.to_string(),
            Self::Float(f) => f.to_string(),
            Self::Decimal(d) => d.clone(),
            Self::Text(s) => s.clone(),
            Self::Bytes(bytes) => format!("<{} bytes>", bytes.len()),
            Self::Date(d) | Self::Time(d) | Self::Timestamp(d) | Self::Uuid(d) => d.clone(),
            Self::Json(v) => v.to_string(),
            Self::Array(items) => {
                let parts: Vec<String> = items.iter().map(Self::display_string).collect();
                format!("[{}]", parts.join(", "))
            }
            Self::Raw { value, .. } => value.clone(),
        }
    }

    /// Compares two `DbValue`s for tabular sorting, placing `Null` values last.
    pub fn compare_for_sort(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Null, Self::Null) => Ordering::Equal,
            (Self::Null, _) => Ordering::Greater,
            (_, Self::Null) => Ordering::Less,
            (Self::Int(x), Self::Int(y)) => x.cmp(y),
            (Self::Float(x), Self::Float(y)) => x.total_cmp(y),
            (Self::Int(x), Self::Float(y)) => (*x as f64).total_cmp(y),
            (Self::Float(x), Self::Int(y)) => x.total_cmp(&(*y as f64)),
            (Self::Decimal(x), Self::Decimal(y)) => match (x.parse::<f64>(), y.parse::<f64>()) {
                (Ok(fx), Ok(fy)) => fx.total_cmp(&fy),
                _ => x.cmp(y),
            },
            (Self::Bool(x), Self::Bool(y)) => x.cmp(y),
            _ => self.display_string().cmp(&other.display_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_numbers_and_places_nulls_last() {
        assert_eq!(
            DbValue::Int(2).compare_for_sort(&DbValue::Int(10)),
            Ordering::Less
        );
        assert_eq!(
            DbValue::Null.compare_for_sort(&DbValue::Int(1)),
            Ordering::Greater
        );
    }
}

impl fmt::Display for DbValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_string())
    }
}

/// Metadata describing a column in a query result set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnMeta {
    pub name: String,
    pub data_type: DataType,
    pub native_type: String,
    pub nullable: bool,
}

/// Execution telemetry for a statement.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionStats {
    pub rows_affected: u64,
    pub elapsed_ms: u64,
}

/// Tabular result set produced by a query.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultSet {
    pub columns: Vec<ColumnMeta>,
    pub rows: Vec<Vec<DbValue>>,
    pub stats: ExecutionStats,
    pub truncated: bool,
}

impl ResultSet {
    pub fn empty(stats: ExecutionStats) -> Self {
        Self {
            columns: Vec::new(),
            rows: Vec::new(),
            stats,
            truncated: false,
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn column_count(&self) -> usize {
        self.columns.len()
    }
}

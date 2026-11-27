use serde::{Deserialize, Serialize};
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
    Text(String),
    Bytes(Vec<u8>),
    Json(serde_json::Value),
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
            Self::Text(s) => s.clone(),
            Self::Bytes(bytes) => format!("<{} bytes>", bytes.len()),
            Self::Json(v) => v.to_string(),
        }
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

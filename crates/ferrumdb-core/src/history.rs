use crate::error::{DbError, DbResult};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::Path;

/// A single executed SQL query entry in the session history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryHistoryEntry {
    pub connection_name: String,
    pub sql: String,
    pub elapsed_ms: u64,
    pub rows_count: usize,
    pub success: bool,
    pub error: Option<String>,
}

/// Bounded in-memory history of executed SQL queries.
#[derive(Debug, Clone)]
pub struct QueryHistory {
    entries: VecDeque<QueryHistoryEntry>,
    capacity: usize,
}

impl QueryHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&mut self, entry: QueryHistoryEntry) {
        if self.entries.len() == self.capacity {
            self.entries.pop_back();
        }
        self.entries.push_front(entry);
    }

    pub fn entries(&self) -> &VecDeque<QueryHistoryEntry> {
        &self.entries
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn load_from_path(path: &Path, capacity: usize) -> DbResult<Self> {
        if !path.exists() {
            return Ok(Self::new(capacity));
        }
        let raw = fs::read_to_string(path)
            .map_err(|e| DbError::Internal(format!("failed to read history: {e}")))?;
        let list: Vec<QueryHistoryEntry> = serde_json::from_str(&raw)
            .map_err(|e| DbError::InvalidConfig(format!("invalid history file: {e}")))?;
        let mut entries = VecDeque::with_capacity(capacity.max(1));
        for item in list.into_iter().take(capacity.max(1)) {
            entries.push_back(item);
        }
        Ok(Self {
            entries,
            capacity: capacity.max(1),
        })
    }

    pub fn save_to_path(&self, path: &Path) -> DbResult<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| DbError::Internal(format!("failed to create config dir: {e}")))?;
        }
        let list: Vec<&QueryHistoryEntry> = self.entries.iter().collect();
        let json = serde_json::to_string_pretty(&list)
            .map_err(|e| DbError::Internal(format!("failed to serialize history: {e}")))?;
        fs::write(path, json)
            .map_err(|e| DbError::Internal(format!("failed to write history: {e}")))
    }
}

impl Default for QueryHistory {
    fn default() -> Self {
        Self::new(200)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_most_recent_entries_up_to_capacity() {
        let mut history = QueryHistory::new(2);
        for i in 1..=3 {
            history.push(QueryHistoryEntry {
                connection_name: "Demo".into(),
                sql: format!("SELECT {i}"),
                elapsed_ms: i,
                rows_count: 1,
                success: true,
                error: None,
            });
        }
        assert_eq!(history.entries().len(), 2);
        assert_eq!(history.entries()[0].sql, "SELECT 3");
        assert_eq!(history.entries()[1].sql, "SELECT 2");
    }

    #[test]
    fn roundtrips_history_to_disk() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ferrumdb_hist_{nanos}.json"));

        let mut history = QueryHistory::new(10);
        history.push(QueryHistoryEntry {
            connection_name: "Demo".into(),
            sql: "SELECT 42;".into(),
            elapsed_ms: 2,
            rows_count: 1,
            success: true,
            error: None,
        });
        history.save_to_path(&path).unwrap();

        let loaded = QueryHistory::load_from_path(&path, 10).unwrap();
        assert_eq!(loaded.entries().len(), 1);
        assert_eq!(loaded.entries()[0].sql, "SELECT 42;");

        let _ = fs::remove_file(&path);
    }
}

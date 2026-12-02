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
    #[serde(default)]
    pub executed_at_epoch_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueryStatusFilter {
    #[default]
    All,
    SuccessOnly,
    ErrorsOnly,
}

#[derive(Debug, Clone, Default)]
pub struct QueryHistoryFilter {
    pub text: String,
    pub connection: Option<String>,
    pub status: QueryStatusFilter,
    pub min_elapsed_ms: Option<u64>,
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

    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity.max(1);
        while self.entries.len() > self.capacity {
            self.entries.pop_back();
        }
    }

    pub fn entries(&self) -> &VecDeque<QueryHistoryEntry> {
        &self.entries
    }

    pub fn filter(&self, filter: &QueryHistoryFilter) -> Vec<&QueryHistoryEntry> {
        let needle = filter.text.trim().to_ascii_lowercase();
        self.entries
            .iter()
            .filter(|entry| {
                if !needle.is_empty()
                    && !entry.sql.to_ascii_lowercase().contains(&needle)
                    && !entry.connection_name.to_ascii_lowercase().contains(&needle)
                    && !entry
                        .error
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&needle)
                {
                    return false;
                }
                if let Some(conn) = filter.connection.as_deref()
                    && !conn.is_empty()
                    && !entry.connection_name.eq_ignore_ascii_case(conn)
                {
                    return false;
                }
                match filter.status {
                    QueryStatusFilter::All => {}
                    QueryStatusFilter::SuccessOnly if !entry.success => return false,
                    QueryStatusFilter::ErrorsOnly if entry.success => return false,
                    _ => {}
                }
                if let Some(min_ms) = filter.min_elapsed_ms
                    && entry.elapsed_ms < min_ms
                {
                    return false;
                }
                true
            })
            .collect()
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
                executed_at_epoch_secs: 1_700_000_000 + i,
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
            executed_at_epoch_secs: 1_700_000_000,
        });
        history.save_to_path(&path).unwrap();

        let loaded = QueryHistory::load_from_path(&path, 10).unwrap();
        assert_eq!(loaded.entries().len(), 1);
        assert_eq!(loaded.entries()[0].sql, "SELECT 42;");

        let only_errors = loaded.filter(&QueryHistoryFilter {
            status: QueryStatusFilter::ErrorsOnly,
            ..Default::default()
        });
        assert!(only_errors.is_empty());

        let _ = fs::remove_file(&path);
    }
}

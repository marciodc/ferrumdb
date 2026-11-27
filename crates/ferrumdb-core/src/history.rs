use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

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
}

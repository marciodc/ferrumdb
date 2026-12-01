use crate::error::{DbError, DbResult};
use crate::transfer::DataTransferPlan;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Kind of repeatable task persisted in `TaskStore`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedTaskKind {
    SqlScript {
        connection_name: String,
        sql: String,
    },
    DataTransfer {
        source_connection: String,
        target_connection: String,
        plan: DataTransferPlan,
    },
}

/// A saved, repeatable SQL or Data Transfer task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTask {
    pub id: Uuid,
    pub name: String,
    pub kind: SavedTaskKind,
    #[serde(default)]
    pub last_run_epoch_secs: Option<u64>,
    #[serde(default)]
    pub last_status: Option<String>,
}

/// Execution log entry for a single task run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRunLog {
    pub task_id: Uuid,
    pub task_name: String,
    pub started_epoch_secs: u64,
    pub elapsed_ms: u64,
    pub success: bool,
    pub summary: String,
    #[serde(default)]
    pub errors: Vec<String>,
}

/// Persists saved tasks in `$XDG_CONFIG_HOME/ferrumdb/tasks.json`.
#[derive(Debug, Clone)]
pub struct TaskStore {
    path: PathBuf,
}

impl TaskStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> DbResult<Vec<SavedTask>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| DbError::Internal(format!("failed to read tasks: {e}")))?;
        serde_json::from_str(&raw)
            .map_err(|e| DbError::InvalidConfig(format!("invalid tasks file: {e}")))
    }

    pub fn save(&self, tasks: &[SavedTask]) -> DbResult<()> {
        let json = serde_json::to_string_pretty(tasks)
            .map_err(|e| DbError::Internal(format!("failed to serialize tasks: {e}")))?;
        crate::store::write_restricted_file(&self.path, json.as_bytes())
    }

    pub fn find_by_name(&self, name: &str) -> DbResult<Option<SavedTask>> {
        let trimmed = name.trim();
        let tasks = self.load()?;
        Ok(tasks
            .into_iter()
            .find(|t| t.name.eq_ignore_ascii_case(trimmed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrips_saved_tasks_to_disk() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferrumdb_tasks_{nanos}"));
        let store = TaskStore::new(dir.join("tasks.json"));

        let task = SavedTask {
            id: Uuid::new_v4(),
            name: "nightly_check".to_string(),
            kind: SavedTaskKind::SqlScript {
                connection_name: "Local".to_string(),
                sql: "SELECT 1;".to_string(),
            },
            last_run_epoch_secs: Some(1_700_000_000),
            last_status: Some("OK".to_string()),
        };
        store.save(&[task.clone()]).unwrap();

        let found = store.find_by_name("nightly_check").unwrap().unwrap();
        assert_eq!(found.id, task.id);
        assert_eq!(found.last_status.as_deref(), Some("OK"));

        let _ = fs::remove_dir_all(&dir);
    }
}

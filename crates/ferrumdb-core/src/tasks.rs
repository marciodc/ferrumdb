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
    CsvExport {
        connection_name: String,
        sql: String,
        output_path: PathBuf,
    },
    CsvImport {
        connection_name: String,
        table_name: String,
        input_path: PathBuf,
    },
}

/// A saved, repeatable SQL, Import, Export, or Data Transfer task.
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
    pub cancelled: bool,
    #[serde(default)]
    pub step_logs: Vec<String>,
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

    pub fn upsert_task(&self, task: SavedTask) -> DbResult<()> {
        let mut tasks = self.load()?;
        if let Some(existing) = tasks.iter_mut().find(|t| t.id == task.id) {
            *existing = task;
        } else {
            tasks.push(task);
        }
        self.save(&tasks)
    }

    pub fn delete_task(&self, id: Uuid) -> DbResult<()> {
        let mut tasks = self.load()?;
        tasks.retain(|t| t.id != id);
        self.save(&tasks)
    }

    pub fn logs_path(&self) -> PathBuf {
        self.path.with_file_name("task_logs.json")
    }

    pub fn load_logs(&self) -> DbResult<Vec<TaskRunLog>> {
        let p = self.logs_path();
        if !p.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&p)
            .map_err(|e| DbError::Internal(format!("failed to read task logs: {e}")))?;
        serde_json::from_str(&raw)
            .map_err(|e| DbError::InvalidConfig(format!("invalid task logs file: {e}")))
    }

    pub fn append_log(&self, log: TaskRunLog) -> DbResult<()> {
        let mut logs = self.load_logs().unwrap_or_default();
        logs.insert(0, log);
        logs.truncate(200);
        let json = serde_json::to_string_pretty(&logs)
            .map_err(|e| DbError::Internal(format!("failed to serialize task logs: {e}")))?;
        crate::store::write_restricted_file(&self.logs_path(), json.as_bytes())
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
        store.save(std::slice::from_ref(&task)).unwrap();

        let found = store.find_by_name("nightly_check").unwrap().unwrap();
        assert_eq!(found.id, task.id);
        assert_eq!(found.last_status.as_deref(), Some("OK"));

        store
            .append_log(TaskRunLog {
                task_id: task.id,
                task_name: task.name.clone(),
                started_epoch_secs: 1_700_000_000,
                elapsed_ms: 42,
                success: true,
                summary: "OK".to_string(),
                cancelled: false,
                step_logs: vec!["Etapa 1/1 concluída.".to_string()],
                errors: Vec::new(),
            })
            .unwrap();
        let logs = store.load_logs().unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].step_logs.len(), 1);

        store.delete_task(task.id).unwrap();
        assert!(store.load().unwrap().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}

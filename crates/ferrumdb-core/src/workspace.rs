use crate::error::{DbError, DbResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Serializable snapshot of an open SQL editor tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTab {
    pub title: String,
    pub sql: String,
    #[serde(default)]
    pub project: Option<String>,
}

/// Serializable snapshot of an open table tab to reopen on restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTableTab {
    pub table_name: String,
    pub query: String,
    #[serde(default)]
    pub connection_id: Option<String>,
    #[serde(default)]
    pub schema_name: Option<String>,
}

/// Custom SQL widget configured on the Database Dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardWidgetConfig {
    pub id: String,
    pub title: String,
    pub sql: String,
}

/// Named workbench layout presets (without reproducing Eclipse perspectives).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WorkbenchLayoutPreset {
    #[default]
    Standard,
    SqlFocus,
    DataFocus,
    Observability,
}

/// Serializable workbench session state (open tabs, active index, and projects).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub tabs: Vec<SavedTab>,
    #[serde(default)]
    pub open_tables: Vec<SavedTableTab>,
    pub active_tab: usize,
    #[serde(default)]
    pub projects: Vec<String>,
    #[serde(default)]
    pub active_project: Option<String>,
    #[serde(default)]
    pub last_connection_id: Option<String>,
    #[serde(default)]
    pub erd_positions: HashMap<String, (f32, f32)>,
    #[serde(default)]
    pub project_erd_diagrams: HashMap<String, HashMap<String, (f32, f32)>>,
    #[serde(default)]
    pub dashboard_widgets: Vec<DashboardWidgetConfig>,
    #[serde(default)]
    pub dashboard_refresh_secs: u64,
    #[serde(default)]
    pub layout_preset: WorkbenchLayoutPreset,
    #[serde(default)]
    pub sidebar_open: Option<bool>,
    #[serde(default)]
    pub sql_editor_open: Option<bool>,
    #[serde(default)]
    pub sql_results_visible: Option<bool>,
    #[serde(default)]
    pub main_sidebar_width: Option<f32>,
    #[serde(default)]
    pub left_drawer_height: Option<f32>,
    #[serde(default)]
    pub sql_editor_height: Option<f32>,
    #[serde(default)]
    pub value_panel_width: Option<f32>,
    #[serde(default)]
    pub dismissed_update_version: Option<String>,
}

/// Persists open SQL tabs to disk so work survives restarts.
#[derive(Debug, Clone)]
pub struct WorkspaceStore {
    path: PathBuf,
}

impl WorkspaceStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> DbResult<WorkspaceSnapshot> {
        if !self.path.exists() {
            return Ok(WorkspaceSnapshot::default());
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| DbError::Internal(format!("failed to read workspace: {e}")))?;
        serde_json::from_str(&raw)
            .map_err(|e| DbError::InvalidConfig(format!("invalid workspace file: {e}")))
    }

    pub fn save(&self, snapshot: &WorkspaceSnapshot) -> DbResult<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| DbError::Internal(format!("failed to create config dir: {e}")))?;
        }
        let json = serde_json::to_string_pretty(snapshot)
            .map_err(|e| DbError::Internal(format!("failed to serialize workspace: {e}")))?;
        fs::write(&self.path, json)
            .map_err(|e| DbError::Internal(format!("failed to write workspace: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrips_workspace_snapshot() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ferrumdb_ws_{nanos}.json"));
        let store = WorkspaceStore::new(&path);

        let snap = WorkspaceSnapshot {
            tabs: vec![
                SavedTab {
                    title: "Query 1".into(),
                    sql: "SELECT 1;".into(),
                    project: None,
                },
                SavedTab {
                    title: "Query 2".into(),
                    sql: "SELECT * FROM users;".into(),
                    project: Some("RW3".into()),
                },
            ],
            open_tables: vec![SavedTableTab {
                table_name: "catalog".into(),
                query: "SELECT * FROM \"public\".\"catalog\" LIMIT 1000;".into(),
                connection_id: Some("conn-1".into()),
                schema_name: Some("public".into()),
            }],
            active_tab: 1,
            projects: vec!["General".into(), "RW3".into()],
            active_project: Some("RW3".into()),
            last_connection_id: Some("conn-1".into()),
            erd_positions: HashMap::from([("users".to_string(), (120.0, 48.0))]),
            project_erd_diagrams: HashMap::from([(
                "RW3".to_string(),
                HashMap::from([("orders".to_string(), (200.0, 80.0))]),
            )]),
            dashboard_widgets: vec![DashboardWidgetConfig {
                id: "w1".to_string(),
                title: "Total Users".to_string(),
                sql: "SELECT COUNT(*) FROM users;".to_string(),
            }],
            dashboard_refresh_secs: 15,
            layout_preset: WorkbenchLayoutPreset::Observability,
            sidebar_open: Some(true),
            sql_editor_open: Some(true),
            sql_results_visible: Some(true),
            main_sidebar_width: Some(320.0),
            left_drawer_height: Some(220.0),
            sql_editor_height: Some(410.0),
            value_panel_width: Some(380.0),
            dismissed_update_version: Some("0.1.2".to_string()),
        };
        store.save(&snap).unwrap();

        let loaded = store.load().unwrap();
        assert_eq!(loaded, snap);

        let _ = fs::remove_file(&path);
    }
}

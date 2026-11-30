use crate::error::{DbError, DbResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

/// A saved project bookmark pointing to a table or SQL query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectBookmark {
    pub id: u64,
    pub title: String,
    pub project: String,
    pub connection_id: Option<crate::ConnectionId>,
    pub schema: Option<String>,
    pub table_name: Option<String>,
    pub sql: Option<String>,
}

/// Unique identifier for a saved SQL snippet.
pub type SnippetId = Uuid;

/// A reusable SQL snippet saved by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqlSnippet {
    pub id: Uuid,
    pub title: String,
    pub sql: String,
    #[serde(default)]
    pub project: Option<String>,
}

impl SqlSnippet {
    pub fn new(title: impl Into<String>, sql: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            sql: sql.into(),
            project: None,
        }
    }

    pub fn project_name(&self) -> &str {
        self.project
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("General")
    }
}

/// JSON-backed persistence for saved SQL snippets.
#[derive(Debug, Clone)]
pub struct SnippetStore {
    path: PathBuf,
}

impl SnippetStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn load(&self) -> DbResult<Vec<SqlSnippet>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| DbError::Internal(format!("failed to read snippets: {e}")))?;
        serde_json::from_str(&raw)
            .map_err(|e| DbError::InvalidConfig(format!("invalid snippets file: {e}")))
    }

    pub fn save(&self, snippets: &[SqlSnippet]) -> DbResult<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| DbError::Internal(format!("failed to create config dir: {e}")))?;
        }
        let json = serde_json::to_string_pretty(snippets)
            .map_err(|e| DbError::Internal(format!("failed to serialize snippets: {e}")))?;
        fs::write(&self.path, json)
            .map_err(|e| DbError::Internal(format!("failed to write snippets: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_snippets_to_disk() {
        let dir = std::env::temp_dir().join(format!("ferrumdb-snip-{}", Uuid::new_v4()));
        let path = dir.join("snippets.json");
        let store = SnippetStore::new(&path);

        let list = vec![SqlSnippet::new("Top 10", "SELECT * FROM users LIMIT 10;")];
        store.save(&list).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "Top 10");

        let _ = fs::remove_dir_all(&dir);
    }
}

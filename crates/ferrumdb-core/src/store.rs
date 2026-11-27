use crate::connection::ConnectionConfig;
use crate::error::{DbError, DbResult};
use std::fs;
use std::path::{Path, PathBuf};

/// Persists saved connection profiles as a JSON file.
#[derive(Debug, Clone)]
pub struct ConnectionStore {
    path: PathBuf,
}

impl ConnectionStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> DbResult<Vec<ConnectionConfig>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| DbError::Internal(format!("failed to read connections: {e}")))?;
        serde_json::from_str(&raw)
            .map_err(|e| DbError::InvalidConfig(format!("invalid connections file: {e}")))
    }

    pub fn save(&self, connections: &[ConnectionConfig]) -> DbResult<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| DbError::Internal(format!("failed to create config dir: {e}")))?;
        }
        let json = serde_json::to_string_pretty(connections)
            .map_err(|e| DbError::Internal(format!("failed to serialize connections: {e}")))?;
        fs::write(&self.path, json)
            .map_err(|e| DbError::Internal(format!("failed to write connections: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrips_connection_configs() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ferrumdb_test_{nanos}.json"));
        let store = ConnectionStore::new(&path);

        assert!(store.load().unwrap().is_empty());

        let mut prod_cfg = ConnectionConfig::sqlite_file("Local DB", "/tmp/local.db");
        prod_cfg.is_production = true;
        prod_cfg.auto_begin_transaction = true;
        prod_cfg.password = Some("secret123".to_string());
        let configs = vec![
            ConnectionConfig::sqlite_in_memory("Scratchpad"),
            prod_cfg,
        ];
        store.save(&configs).unwrap();

        let loaded = store.load().unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].name, "Scratchpad");
        assert!(!loaded[0].is_production);
        assert_eq!(loaded[1].file_path.as_deref(), Some("/tmp/local.db"));
        assert!(loaded[1].is_production);
        assert!(loaded[1].auto_begin_transaction);
        assert_eq!(loaded[1].password.as_deref(), Some("secret123"));

        let _ = fs::remove_file(&path);
    }
}

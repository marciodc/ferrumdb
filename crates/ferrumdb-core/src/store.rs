use crate::connection::ConnectionConfig;
use crate::error::{DbError, DbResult};
use std::fs;
use std::path::{Path, PathBuf};

/// Returns the OS-standard configuration directory for FerrumDB
/// (`$XDG_CONFIG_HOME/ferrumdb` or `~/.config/ferrumdb` on Linux).
pub fn default_config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA")
            && !appdata.trim().is_empty()
        {
            return PathBuf::from(appdata).join("ferrumdb");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("ferrumdb");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg).join("ferrumdb");
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return PathBuf::from(home).join(".config").join("ferrumdb");
    }
    PathBuf::from(".ferrumdb")
}

/// Returns the OS-standard data directory for FerrumDB
/// (`$XDG_DATA_HOME/ferrumdb` or `~/.local/share/ferrumdb` on Linux).
pub fn default_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA")
            && !local.trim().is_empty()
        {
            return PathBuf::from(local).join("ferrumdb");
        }
        return default_config_dir();
    }
    #[cfg(target_os = "macos")]
    {
        return default_config_dir();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.trim().is_empty()
        {
            return PathBuf::from(xdg).join("ferrumdb");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("ferrumdb");
        }
        PathBuf::from(".ferrumdb")
    }
}

/// Returns the OS-standard directory for saved `.sql` scripts.
pub fn default_scripts_dir() -> PathBuf {
    default_data_dir().join("scripts")
}

/// Returns the OS-standard cache directory for FerrumDB
/// (`$XDG_CACHE_HOME/ferrumdb` or `~/.cache/ferrumdb` on Linux).
pub fn default_cache_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        return default_data_dir().join("cache");
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return PathBuf::from(home)
                .join("Library")
                .join("Caches")
                .join("ferrumdb");
        }
        return PathBuf::from(".ferrumdb-cache");
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME")
            && !xdg.trim().is_empty()
        {
            return PathBuf::from(xdg).join("ferrumdb");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.trim().is_empty()
        {
            return PathBuf::from(home).join(".cache").join("ferrumdb");
        }
        PathBuf::from(".ferrumdb-cache")
    }
}

/// Sanitizes a tab or script title into a safe `.sql` filename stem.
pub fn sanitize_script_filename(title: &str) -> String {
    let cleaned: String = title
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == '_' || c == '.');
    if trimmed.is_empty() {
        "query".to_string()
    } else {
        trimmed.trim_end_matches(".sql").to_string()
    }
}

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

use crate::connection::ConnectionConfig;
use crate::error::{DbError, DbResult};
use aes::Aes256;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use cbc::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, Mac};
use rand::RngCore as _;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const ENC_PREFIX: &str = "enc:v1:";
type Aes256CbcEnc = cbc::Encryptor<Aes256>;
type Aes256CbcDec = cbc::Decryptor<Aes256>;
type HmacSha256 = Hmac<Sha256>;

/// Writes a file ensuring parent directories have `0700` and the file has `0600` on Unix.
pub fn write_restricted_file(path: &Path, contents: &[u8]) -> DbResult<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| DbError::Internal(format!("failed to create config dir: {e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
    }
    fs::write(path, contents)
        .map_err(|e| DbError::Internal(format!("failed to write file: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|e| DbError::Internal(format!("failed to set file permissions: {e}")))?;
    }
    Ok(())
}

fn tighten_file_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path)
            && (meta.permissions().mode() & 0o077) != 0
        {
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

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

/// Persists saved connection profiles as a JSON file with encrypted credentials.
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

    fn key_path(&self) -> PathBuf {
        self.path.with_file_name(".ferrumdb.key")
    }

    fn load_or_create_master_key(&self) -> DbResult<[u8; 32]> {
        let key_path = self.key_path();
        if key_path.exists() {
            tighten_file_permissions(&key_path);
            let encoded = fs::read_to_string(&key_path)
                .map_err(|e| DbError::Internal(format!("failed to read credential key: {e}")))?;
            let bytes = BASE64
                .decode(encoded.trim())
                .map_err(|e| DbError::InvalidConfig(format!("invalid credential key: {e}")))?;
            let key: [u8; 32] = bytes.try_into().map_err(|_| {
                DbError::InvalidConfig("invalid credential key length".to_string())
            })?;
            return Ok(key);
        }

        let mut key = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key);
        let encoded = BASE64.encode(key);
        write_restricted_file(&key_path, encoded.as_bytes())?;
        Ok(key)
    }

    fn derive_keys(master: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
        let mut enc_hasher = Sha256::new();
        enc_hasher.update(b"ferrumdb-enc-v1");
        enc_hasher.update(master);
        let enc_key: [u8; 32] = enc_hasher.finalize().into();

        let mut mac_hasher = Sha256::new();
        mac_hasher.update(b"ferrumdb-mac-v1");
        mac_hasher.update(master);
        let mac_key: [u8; 32] = mac_hasher.finalize().into();

        (enc_key, mac_key)
    }

    fn encrypt_secret(master: &[u8; 32], plaintext: &str) -> DbResult<String> {
        if plaintext.starts_with(ENC_PREFIX) {
            return Ok(plaintext.to_string());
        }
        let (enc_key, mac_key) = Self::derive_keys(master);
        let mut iv = [0u8; 16];
        rand::rngs::OsRng.fill_bytes(&mut iv);
        let ciphertext = Aes256CbcEnc::new(&enc_key.into(), &iv.into())
            .encrypt_padded_vec_mut::<Pkcs7>(plaintext.as_bytes());

        let mut mac = <HmacSha256 as Mac>::new_from_slice(&mac_key)
            .map_err(|e| DbError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(&iv);
        mac.update(&ciphertext);
        let tag = mac.finalize().into_bytes();

        let mut blob = Vec::with_capacity(16 + 32 + ciphertext.len());
        blob.extend_from_slice(&iv);
        blob.extend_from_slice(&tag);
        blob.extend_from_slice(&ciphertext);
        Ok(format!("{ENC_PREFIX}{}", BASE64.encode(blob)))
    }

    fn decrypt_secret(master: &[u8; 32], stored: &str) -> DbResult<String> {
        let Some(encoded) = stored.strip_prefix(ENC_PREFIX) else {
            return Ok(stored.to_string());
        };
        let blob = BASE64
            .decode(encoded)
            .map_err(|e| DbError::InvalidConfig(format!("corrupted encrypted secret: {e}")))?;
        if blob.len() < 48 {
            return Err(DbError::InvalidConfig(
                "corrupted encrypted secret payload".to_string(),
            ));
        }
        let (iv, rest) = blob.split_at(16);
        let (tag, ciphertext) = rest.split_at(32);
        let (enc_key, mac_key) = Self::derive_keys(master);

        let mut mac = <HmacSha256 as Mac>::new_from_slice(&mac_key)
            .map_err(|e| DbError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(iv);
        mac.update(ciphertext);
        mac.verify_slice(tag)
            .map_err(|_| DbError::InvalidConfig("credential integrity check failed".to_string()))?;

        let iv_arr: [u8; 16] = iv.try_into().expect("iv length checked");
        let plaintext = Aes256CbcDec::new(&enc_key.into(), &iv_arr.into())
            .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
            .map_err(|_| DbError::InvalidConfig("credential decryption failed".to_string()))?;
        String::from_utf8(plaintext)
            .map_err(|_| DbError::InvalidConfig("decrypted credential is not UTF-8".to_string()))
    }

    pub fn load(&self) -> DbResult<Vec<ConnectionConfig>> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        tighten_file_permissions(&self.path);
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| DbError::Internal(format!("failed to read connections: {e}")))?;
        let mut configs: Vec<ConnectionConfig> = serde_json::from_str(&raw)
            .map_err(|e| DbError::InvalidConfig(format!("invalid connections file: {e}")))?;

        let has_any_secret = configs.iter().any(|c| {
            c.password.is_some()
                || c.ssh_tunnel
                    .as_ref()
                    .and_then(|s| s.passphrase.as_ref())
                    .is_some()
        });
        if !has_any_secret {
            return Ok(configs);
        }

        let master = self.load_or_create_master_key()?;
        let mut migrated_plaintext = false;

        for cfg in &mut configs {
            if let Some(pw) = cfg.password.as_deref() {
                if pw.starts_with(ENC_PREFIX) {
                    cfg.password = Some(Self::decrypt_secret(&master, pw)?);
                } else if !pw.is_empty() {
                    migrated_plaintext = true;
                }
            }
            if let Some(ssh) = cfg.ssh_tunnel.as_mut()
                && let Some(pp) = ssh.passphrase.as_deref()
            {
                if pp.starts_with(ENC_PREFIX) {
                    ssh.passphrase = Some(Self::decrypt_secret(&master, pp)?);
                } else if !pp.is_empty() {
                    migrated_plaintext = true;
                }
            }
        }

        if migrated_plaintext {
            let _ = self.save(&configs);
        }

        Ok(configs)
    }

    pub fn save(&self, connections: &[ConnectionConfig]) -> DbResult<()> {
        let mut sanitized = connections.to_vec();
        let needs_key = sanitized.iter().any(|c| {
            (!c.ask_password && c.password.as_deref().is_some_and(|p| !p.is_empty()))
                || c.ssh_tunnel
                    .as_ref()
                    .and_then(|s| s.passphrase.as_deref())
                    .is_some_and(|p| !p.is_empty())
        });

        let master = if needs_key {
            Some(self.load_or_create_master_key()?)
        } else {
            None
        };

        for cfg in &mut sanitized {
            if cfg.ask_password {
                cfg.password = None;
            } else if let Some(pw) = cfg.password.as_deref()
                && !pw.is_empty()
                && let Some(key) = &master
            {
                cfg.password = Some(Self::encrypt_secret(key, pw)?);
            }
            if let Some(ssh) = cfg.ssh_tunnel.as_mut()
                && let Some(pp) = ssh.passphrase.as_deref()
                && !pp.is_empty()
                && let Some(key) = &master
            {
                ssh.passphrase = Some(Self::encrypt_secret(key, pp)?);
            }
        }

        let json = serde_json::to_string_pretty(&sanitized)
            .map_err(|e| DbError::Internal(format!("failed to serialize connections: {e}")))?;
        write_restricted_file(&self.path, json.as_bytes())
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
        let dir = std::env::temp_dir().join(format!("ferrumdb_test_rt_{nanos}"));
        let path = dir.join("connections.json");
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

        let raw_on_disk = fs::read_to_string(&path).unwrap();
        assert!(!raw_on_disk.contains("secret123"));
        assert!(raw_on_disk.contains("enc:v1:"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
            let key_mode = fs::metadata(store.key_path()).unwrap().permissions().mode() & 0o777;
            assert_eq!(key_mode, 0o600);
        }

        let loaded = store.load().unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].name, "Scratchpad");
        assert!(!loaded[0].is_production);
        assert_eq!(loaded[1].file_path.as_deref(), Some("/tmp/local.db"));
        assert!(loaded[1].is_production);
        assert!(loaded[1].auto_begin_transaction);
        assert_eq!(loaded[1].password.as_deref(), Some("secret123"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_legacy_plaintext_profiles_and_respects_ask_password() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferrumdb_test_mig_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("connections.json");
        let store = ConnectionStore::new(&path);

        let mut cfg = ConnectionConfig::postgres(
            "Legacy",
            "localhost",
            5432,
            "db",
            "user",
            Some("legacy_pw".to_string()),
        );
        cfg.ssh_tunnel = Some(crate::connection::SshTunnelConfig {
            host: "bastion".to_string(),
            port: 22,
            username: "ops".to_string(),
            private_key_path: None,
            passphrase: Some("legacy_ssh_pp".to_string()),
            local_port: None,
        });
        let legacy_json = serde_json::to_string_pretty(&vec![cfg]).unwrap();
        fs::write(&path, legacy_json).unwrap();

        let loaded = store.load().unwrap();
        assert_eq!(loaded[0].password.as_deref(), Some("legacy_pw"));
        assert_eq!(
            loaded[0]
                .ssh_tunnel
                .as_ref()
                .and_then(|s| s.passphrase.as_deref()),
            Some("legacy_ssh_pp")
        );

        let migrated_raw = fs::read_to_string(&path).unwrap();
        assert!(!migrated_raw.contains("legacy_pw"));
        assert!(!migrated_raw.contains("legacy_ssh_pp"));
        assert!(migrated_raw.contains("enc:v1:"));

        let mut no_save = loaded[0].clone();
        no_save.ask_password = true;
        store.save(&[no_save]).unwrap();
        let reloaded = store.load().unwrap();
        assert!(reloaded[0].ask_password);
        assert_eq!(reloaded[0].password, None);

        let _ = fs::remove_dir_all(&dir);
    }
}

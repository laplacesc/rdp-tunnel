use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use thiserror::Error;
use uuid::Uuid;

const VAULT_VERSION: u32 = 1;
const KEY_FILE_NAME: &str = ".credentials.key";
const VAULT_FILE_NAME: &str = "credentials.enc";

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error("credential not found for host {0}")]
    NotFound(String),
    #[error("credential store error: {0}")]
    Backend(String),
}

pub trait CredentialStore: Send + Sync {
    fn set_password(&self, host_id: &str, password: &str) -> Result<(), CredentialError>;
    fn get_password(&self, host_id: &str) -> Result<String, CredentialError>;
    fn delete_password(&self, host_id: &str) -> Result<(), CredentialError>;
    fn has_password(&self, host_id: &str) -> bool {
        self.get_password(host_id).is_ok()
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct VaultEnvelope {
    version: u32,
    nonce: String,
    ciphertext: String,
}

/// Local AES-256-GCM encrypted file credential store (`credentials.enc` + `.credentials.key`).
/// Keeps passwords encrypted at rest beside `config.toml` with zero OS Keychain / Credential Manager calls.
#[derive(Debug)]
pub struct FileCredentialStore {
    key_path: PathBuf,
    vault_path: PathBuf,
    cache: Mutex<Option<HashMap<String, String>>>,
}

impl FileCredentialStore {
    pub fn from_config_path(config_path: &Path) -> Self {
        let dir = config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        Self::in_dir(dir)
    }

    pub fn in_dir(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        Self {
            key_path: dir.join(KEY_FILE_NAME),
            vault_path: dir.join(VAULT_FILE_NAME),
            cache: Mutex::new(None),
        }
    }

    pub fn key_path(&self) -> &Path {
        &self.key_path
    }

    pub fn vault_path(&self) -> &Path {
        &self.vault_path
    }

    fn read_key(&self) -> Result<[u8; 32], CredentialError> {
        let raw = std::fs::read_to_string(&self.key_path).map_err(|e| {
            CredentialError::Backend(format!(
                "failed to read key file {}: {e}",
                self.key_path.display()
            ))
        })?;
        let decoded = BASE64
            .decode(raw.trim())
            .map_err(|e| CredentialError::Backend(format!("invalid key encoding: {e}")))?;
        let key: [u8; 32] = decoded.try_into().map_err(|_| {
            CredentialError::Backend("invalid credential key length (expected 32 bytes)".into())
        })?;
        Ok(key)
    }

    fn load_or_create_key(&self) -> Result<[u8; 32], CredentialError> {
        if self.key_path.exists() {
            return self.read_key();
        }
        let mut key = [0u8; 32];
        rand::rng().fill_bytes(&mut key);
        let encoded = BASE64.encode(key);
        atomic_write_restricted(&self.key_path, encoded.as_bytes())?;
        Ok(key)
    }

    fn load_vault_from_disk(&self) -> Result<HashMap<String, String>, CredentialError> {
        if !self.vault_path.exists() {
            return Ok(HashMap::new());
        }
        if !self.key_path.exists() {
            return Err(CredentialError::Backend(format!(
                "key file {} is missing while {} exists",
                self.key_path.display(),
                self.vault_path.display()
            )));
        }
        let key = self.read_key()?;
        let raw = std::fs::read(&self.vault_path).map_err(|e| {
            CredentialError::Backend(format!(
                "failed to read vault {}: {e}",
                self.vault_path.display()
            ))
        })?;
        let envelope: VaultEnvelope = serde_json::from_slice(&raw)
            .map_err(|e| CredentialError::Backend(format!("corrupted credential vault: {e}")))?;
        if envelope.version != VAULT_VERSION {
            return Err(CredentialError::Backend(format!(
                "unsupported credential vault version {}",
                envelope.version
            )));
        }
        let nonce_vec = BASE64
            .decode(envelope.nonce.trim())
            .map_err(|e| CredentialError::Backend(format!("invalid vault nonce: {e}")))?;
        let nonce_bytes: [u8; 12] = nonce_vec
            .try_into()
            .map_err(|_| CredentialError::Backend("invalid vault nonce length".into()))?;
        let ciphertext = BASE64
            .decode(envelope.ciphertext.trim())
            .map_err(|e| CredentialError::Backend(format!("invalid vault ciphertext: {e}")))?;

        let cipher = Aes256Gcm::new(&key.into());
        let nonce = Nonce::from(nonce_bytes);
        let plaintext = cipher.decrypt(&nonce, ciphertext.as_ref()).map_err(|_| {
            CredentialError::Backend(
                "failed to decrypt credential vault (wrong key or tampered file)".into(),
            )
        })?;
        serde_json::from_slice(&plaintext).map_err(|e| {
            CredentialError::Backend(format!("corrupted decrypted credential payload: {e}"))
        })
    }

    fn persist_vault(&self, entries: &HashMap<String, String>) -> Result<(), CredentialError> {
        let key = self.load_or_create_key()?;
        let plaintext = serde_json::to_vec(entries)
            .map_err(|e| CredentialError::Backend(format!("serialize credentials: {e}")))?;
        let mut nonce_bytes = [0u8; 12];
        rand::rng().fill_bytes(&mut nonce_bytes);

        let cipher = Aes256Gcm::new(&key.into());
        let nonce = Nonce::from(nonce_bytes);
        let ciphertext = cipher
            .encrypt(&nonce, plaintext.as_ref())
            .map_err(|_| CredentialError::Backend("credential encryption failed".into()))?;

        let envelope = VaultEnvelope {
            version: VAULT_VERSION,
            nonce: BASE64.encode(nonce_bytes),
            ciphertext: BASE64.encode(ciphertext),
        };
        let encoded = serde_json::to_vec(&envelope)
            .map_err(|e| CredentialError::Backend(format!("serialize vault envelope: {e}")))?;
        atomic_write_restricted(&self.vault_path, &encoded)
    }

    fn ensure_cache<'a>(
        &self,
        guard: &'a mut Option<HashMap<String, String>>,
    ) -> Result<&'a mut HashMap<String, String>, CredentialError> {
        if guard.is_none() {
            *guard = Some(self.load_vault_from_disk()?);
        }
        Ok(guard.as_mut().unwrap())
    }
}

impl CredentialStore for FileCredentialStore {
    fn set_password(&self, host_id: &str, password: &str) -> Result<(), CredentialError> {
        let mut guard = self.cache.lock().unwrap();
        let current = self.ensure_cache(&mut guard)?;
        let mut next = current.clone();
        next.insert(host_id.to_string(), password.to_string());
        self.persist_vault(&next)?;
        *current = next;
        Ok(())
    }

    fn get_password(&self, host_id: &str) -> Result<String, CredentialError> {
        let mut guard = self.cache.lock().unwrap();
        let map = self.ensure_cache(&mut guard)?;
        map.get(host_id)
            .cloned()
            .ok_or_else(|| CredentialError::NotFound(host_id.to_string()))
    }

    fn delete_password(&self, host_id: &str) -> Result<(), CredentialError> {
        let mut guard = self.cache.lock().unwrap();
        let current = self.ensure_cache(&mut guard)?;
        if !current.contains_key(host_id) {
            return Ok(());
        }
        let mut next = current.clone();
        next.remove(host_id);
        self.persist_vault(&next)?;
        *current = next;
        Ok(())
    }
}

fn atomic_write_restricted(path: &Path, data: &[u8]) -> Result<(), CredentialError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| {
            CredentialError::Backend(format!("create directory {}: {e}", parent.display()))
        })?;
    }

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("credentials");
    let tmp_path = path.with_file_name(format!(".{file_name}.tmp.{}", Uuid::new_v4()));

    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp_path)
            .map_err(|e| {
                CredentialError::Backend(format!("create temp file {}: {e}", tmp_path.display()))
            })?;
        file.write_all(data).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            CredentialError::Backend(format!("write temp file {}: {e}", tmp_path.display()))
        })?;
        file.sync_all().map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            CredentialError::Backend(format!("sync temp file {}: {e}", tmp_path.display()))
        })?;
        std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600)).map_err(
            |e| {
                let _ = std::fs::remove_file(&tmp_path);
                CredentialError::Backend(format!("chmod {}: {e}", tmp_path.display()))
            },
        )?;
    }

    #[cfg(not(unix))]
    {
        std::fs::write(&tmp_path, data).map_err(|e| {
            CredentialError::Backend(format!("write temp file {}: {e}", tmp_path.display()))
        })?;
    }

    std::fs::rename(&tmp_path, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        CredentialError::Backend(format!("rename to {}: {e}", path.display()))
    })?;
    Ok(())
}

/// In-memory credential store for deterministic unit/integration tests and CLI overrides.
#[derive(Debug, Default)]
pub struct MemoryCredentialStore {
    entries: Mutex<HashMap<String, String>>,
}

impl CredentialStore for MemoryCredentialStore {
    fn set_password(&self, host_id: &str, password: &str) -> Result<(), CredentialError> {
        self.entries
            .lock()
            .unwrap()
            .insert(host_id.to_string(), password.to_string());
        Ok(())
    }

    fn get_password(&self, host_id: &str) -> Result<String, CredentialError> {
        self.entries
            .lock()
            .unwrap()
            .get(host_id)
            .cloned()
            .ok_or_else(|| CredentialError::NotFound(host_id.to_string()))
    }

    fn delete_password(&self, host_id: &str) -> Result<(), CredentialError> {
        self.entries.lock().unwrap().remove(host_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!("rdptun-cred-{}", Uuid::new_v4()))
    }

    #[test]
    fn round_trip_across_instances_and_no_plaintext_on_disk() {
        let dir = temp_dir();
        let cfg_path = dir.join("config.toml");
        let secret = "S3cret!Pass#2026";

        let store1 = FileCredentialStore::from_config_path(&cfg_path);
        store1.set_password("host-1", secret).expect("set_password");
        assert_eq!(store1.get_password("host-1").unwrap(), secret);

        // Fresh instance simulates app restart
        let store2 = FileCredentialStore::from_config_path(&cfg_path);
        assert_eq!(store2.get_password("host-1").unwrap(), secret);

        // Vault file must not contain raw plaintext password
        let vault_bytes = std::fs::read(store2.vault_path()).expect("read vault");
        let vault_text = String::from_utf8_lossy(&vault_bytes);
        assert!(!vault_text.contains(secret));
        assert!(!vault_text.contains("host-1"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let key_mode = std::fs::metadata(store2.key_path())
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            let vault_mode = std::fs::metadata(store2.vault_path())
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(key_mode, 0o600);
            assert_eq!(vault_mode, 0o600);
        }

        // Delete removes credential across instances
        store2.delete_password("host-1").expect("delete_password");
        let store3 = FileCredentialStore::from_config_path(&cfg_path);
        assert!(matches!(
            store3.get_password("host-1"),
            Err(CredentialError::NotFound(_))
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tampered_ciphertext_and_missing_key_fail_with_backend_error() {
        let dir = temp_dir();
        let store = FileCredentialStore::in_dir(&dir);
        store.set_password("host-a", "topsecret").expect("set");

        // Tamper with ciphertext
        let raw = std::fs::read_to_string(store.vault_path()).unwrap();
        let mut envelope: VaultEnvelope = serde_json::from_str(&raw).unwrap();
        let mut ct = BASE64.decode(&envelope.ciphertext).unwrap();
        ct[0] ^= 0xFF;
        envelope.ciphertext = BASE64.encode(ct);
        std::fs::write(
            store.vault_path(),
            serde_json::to_vec(&envelope).unwrap(),
        )
        .unwrap();

        let tampered_reader = FileCredentialStore::in_dir(&dir);
        assert!(matches!(
            tampered_reader.get_password("host-a"),
            Err(CredentialError::Backend(_))
        ));

        // Remove key while vault still exists
        std::fs::remove_file(store.key_path()).unwrap();
        let missing_key_reader = FileCredentialStore::in_dir(&dir);
        assert!(matches!(
            missing_key_reader.get_password("host-a"),
            Err(CredentialError::Backend(_))
        ));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

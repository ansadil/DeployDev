//! Encrypted secret storage for SSH credentials.
//!
//! Secrets are encrypted with AES-256-GCM before being written to an app-data
//! file. The master key is kept in the OS keyring when available (Windows
//! Credential Manager) and otherwise falls back to a protected local key file.
//! Plaintext credentials never reach the frontend.
//!
//! @module secrets
//! @author Eng.Adel
//! @since 2026-12-30
//! @lastModified 2026-12-31T02:00:47Z
//!
//! @changelog
//!   - 2026-12-31T02:00:47Z | by AI Agent | Renamed app and project from DeplyDev to DeployDev
//!   - 2026-12-30T10:00:00Z | by Eng.Adel Agent | Added AES-256-GCM secret vault backed by OS keyring with fallback key file

use crate::error::AppError;
use aes_gcm::aead::{Aead, KeyInit, OsRng, rand_core::RngCore};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const KEYRING_SERVICE: &str = "com.deploydev.app";
const KEYRING_USER: &str = "master-key";

/// Thread-safe encrypted credential store persisted as a JSON map.
pub struct SecretStore {
    /// Path of the encrypted vault file.
    path: PathBuf,
    /// 32-byte AES-256 master key.
    master: [u8; 32],
    /// Serializes read-modify-write access to the vault file.
    lock: Mutex<()>,
}

impl SecretStore {
    /// Opens or initializes the secret vault inside the app data directory.
    ///
    /// @param {Path} data_dir - Directory where the vault and fallback key live.
    /// @returns {SecretStore} Ready-to-use encrypted store.
    pub fn new(data_dir: &Path) -> Self {
        let key_path = data_dir.join("master.key");
        let master = Self::load_or_create_master(&key_path);
        Self { path: data_dir.join("secrets.json"), master, lock: Mutex::new(()) }
    }

    /// Loads the master key from the OS keyring or the fallback key file.
    ///
    /// @private
    /// @param {Path} key_path - Fallback master key file location.
    /// @returns {[u8; 32]} Master encryption key.
    fn load_or_create_master(key_path: &Path) -> [u8; 32] {
        if let Some(key) = Self::keyring_get() {
            if let Ok(arr) = <[u8; 32]>::try_from(key.as_slice()) {
                return arr;
            }
        }
        if let Ok(text) = fs::read_to_string(key_path) {
            if let Ok(bytes) = hex::decode(text.trim()) {
                if let Ok(arr) = <[u8; 32]>::try_from(bytes.as_slice()) {
                    return arr;
                }
            }
        }
        let mut key = [0u8; 32];
        OsRng.fill_bytes(&mut key);
        if !Self::keyring_set(&key) {
            let _ = fs::write(key_path, hex::encode(key));
        }
        key
    }

    /// Reads the master key from the OS keyring when supported.
    ///
    /// @private
    /// @returns {Option<Vec<u8>>} Raw key bytes when found.
    #[cfg(windows)]
    fn keyring_get() -> Option<Vec<u8>> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()?;
        let password = entry.get_password().ok()?;
        hex::decode(password.trim()).ok()
    }

    /// Stores the master key in the OS keyring on Windows.
    ///
    /// @private
    /// @param {[u8; 32]} key - Master key bytes.
    /// @returns {bool} True when stored successfully.
    #[cfg(windows)]
    fn keyring_set(key: &[u8; 32]) -> bool {
        match keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER) {
            Ok(entry) => entry.set_password(&hex::encode(key)).is_ok(),
            Err(_) => false,
        }
    }

    /// Returns no keyring value on non-Windows targets (fallback key file is used).
    ///
    /// @private
    /// @returns {Option<Vec<u8>>} Always `None` on this platform.
    #[cfg(not(windows))]
    fn keyring_get() -> Option<Vec<u8>> {
        None
    }

    /// Reports that OS keyring storage is unavailable on this platform.
    ///
    /// @private
    /// @param {[u8; 32]} _key - Unused master key bytes.
    /// @returns {bool} Always `false`.
    #[cfg(not(windows))]
    fn keyring_set(_key: &[u8; 32]) -> bool {
        false
    }

    /// Loads and decrypts the full secret map.
    ///
    /// @private
    /// @returns {HashMap<String, String>} Decrypted secret values keyed by entry id.
    fn load_map(&self) -> HashMap<String, String> {
        let Ok(text) = fs::read_to_string(&self.path) else {
            return HashMap::new();
        };
        let Ok(encrypted) = serde_json::from_str::<HashMap<String, String>>(&text) else {
            return HashMap::new();
        };
        encrypted
            .into_iter()
            .filter_map(|(key, value)| self.decrypt(&value).ok().map(|plain| (key, plain)))
            .collect()
    }

    /// Encrypts and persists the full secret map.
    ///
    /// @private
    /// @param {HashMap<String, String>} map - Plaintext secrets to persist.
    /// @returns {Result<void, AppError>} Error when encryption or writing fails.
    fn save_map(&self, map: &HashMap<String, String>) -> Result<(), AppError> {
        let mut encrypted = HashMap::new();
        for (key, value) in map {
            encrypted.insert(key.clone(), self.encrypt(value)?);
        }
        let text = serde_json::to_string_pretty(&encrypted)?;
        fs::write(&self.path, text).map_err(AppError::Io)?;
        Ok(())
    }

    /// Encrypts one plaintext value with a fresh nonce.
    ///
    /// @private
    /// @param {string} plain - Plaintext secret.
    /// @returns {Result<string, AppError>} Base64 of nonce + ciphertext.
    fn encrypt(&self, plain: &str) -> Result<String, AppError> {
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.master));
        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plain.as_bytes())
            .map_err(|_| AppError::Secret("Failed to encrypt secret".into()))?;
        let mut combined = nonce_bytes.to_vec();
        combined.extend_from_slice(&ciphertext);
        Ok(B64.encode(combined))
    }

    /// Decrypts one stored value.
    ///
    /// @private
    /// @param {string} encoded - Base64 of nonce + ciphertext.
    /// @returns {Result<string, AppError>} Decrypted plaintext.
    fn decrypt(&self, encoded: &str) -> Result<String, AppError> {
        let bytes = B64
            .decode(encoded)
            .map_err(|_| AppError::Secret("Corrupt secret encoding".into()))?;
        if bytes.len() < 13 {
            return Err(AppError::Secret("Corrupt secret payload".into()));
        }
        let (nonce_bytes, ciphertext) = bytes.split_at(12);
        let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&self.master));
        let plain = cipher
            .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
            .map_err(|_| AppError::Secret("Failed to decrypt secret".into()))?;
        String::from_utf8(plain).map_err(|_| AppError::Secret("Secret is not valid UTF-8".into()))
    }

    /// Stores or replaces a secret.
    ///
    /// @param {string} key - Secret identifier such as `{hostId}:password`.
    /// @param {string} value - Plaintext secret value.
    /// @returns {Result<void, AppError>} Error when persistence fails.
    pub fn set(&self, key: &str, value: &str) -> Result<(), AppError> {
        let _guard = self.lock.lock().unwrap();
        let mut map = self.load_map();
        map.insert(key.to_string(), value.to_string());
        self.save_map(&map)
    }

    /// Reads a secret value.
    ///
    /// @param {string} key - Secret identifier.
    /// @returns {Option<String>} Plaintext value when present.
    pub fn get(&self, key: &str) -> Option<String> {
        let _guard = self.lock.lock().unwrap();
        self.load_map().get(key).cloned()
    }

    /// Removes a secret if it exists.
    ///
    /// @param {string} key - Secret identifier.
    /// @returns {Result<void, AppError>} Error when persistence fails.
    pub fn delete(&self, key: &str) -> Result<(), AppError> {
        let _guard = self.lock.lock().unwrap();
        let mut map = self.load_map();
        if map.remove(key).is_some() {
            self.save_map(&map)?;
        }
        Ok(())
    }

    /// Removes every secret whose identifier starts with the given prefix.
    ///
    /// @param {string} prefix - Prefix such as `{hostId}:`.
    /// @returns {Result<void, AppError>} Error when persistence fails.
    pub fn delete_prefix(&self, prefix: &str) -> Result<(), AppError> {
        let _guard = self.lock.lock().unwrap();
        let mut map = self.load_map();
        let before = map.len();
        map.retain(|k, _| !k.starts_with(prefix));
        if map.len() != before {
            self.save_map(&map)?;
        }
        Ok(())
    }
}

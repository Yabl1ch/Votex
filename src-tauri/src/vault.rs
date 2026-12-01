use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use keyring::Entry;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum VaultError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Encryption error: failed to encrypt data")]
    EncryptionFailed,
    #[error("Decryption error: invalid key, corrupted ciphertext or tampered data")]
    DecryptionFailed,
    #[error("Corrupted vault file: payload is too short")]
    CorruptedFile,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultRecord {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub subscription_token: String,
    pub subscription_url: String,
    pub updated_at: String,
    #[serde(default)]
    pub host_key_fingerprint: Option<String>,
    #[serde(default)]
    pub sni_domain: Option<String>,
    #[serde(default)]
    pub client_uuid: Option<String>,
    #[serde(default)]
    pub reality_public_key: Option<String>,
    #[serde(default)]
    pub short_id: Option<String>,
}

pub struct Vault {
    storage_path: PathBuf,
    key: [u8; 32],
}

impl Vault {
    pub fn new() -> Result<Self, VaultError> {
        let storage_path = Self::default_vault_path();
        let key = Self::load_or_create_master_key();
        Ok(Self { storage_path, key })
    }

    pub fn with_path_and_key(storage_path: PathBuf, key: [u8; 32]) -> Self {
        Self { storage_path, key }
    }

    fn default_vault_path() -> PathBuf {
        let mut path = dirs_or_home_dir();
        path.push(".votex");
        let _ = fs::create_dir_all(&path);
        path.push("vault.bin");
        path
    }

    pub fn load_or_create_master_key() -> [u8; 32] {
        const SERVICE_NAME: &str = "VotexVault";
        const KEY_USER: &str = "master_encryption_key";

        // Try using OS Keyring (Windows Credential Manager / Hardware-backed keystore)
        match Entry::new(SERVICE_NAME, KEY_USER) {
            Ok(entry) => match entry.get_password() {
                Ok(stored_hex) => {
                    if let Ok(bytes) = Self::hex_to_32_bytes(&stored_hex) {
                        return bytes;
                    }
                    eprintln!("[VOTEX-VAULT] Stored keyring master key had invalid format; regenerating.");
                    let mut random_key = [0u8; 32];
                    rand::thread_rng().fill_bytes(&mut random_key);
                    let hex_str = Self::bytes_to_hex(&random_key);
                    if entry.set_password(&hex_str).is_ok() {
                        return random_key;
                    }
                }
                Err(keyring::Error::NoEntry) => {
                    // Generate a fresh cryptographically secure random 256-bit AES master key
                    let mut random_key = [0u8; 32];
                    rand::thread_rng().fill_bytes(&mut random_key);
                    let hex_str = Self::bytes_to_hex(&random_key);
                    if entry.set_password(&hex_str).is_ok() {
                        return random_key;
                    }
                    eprintln!("[VOTEX-VAULT] Failed to persist new master key in OS keyring; using machine fallback.");
                }
                Err(e) => {
                    // Do NOT overwrite an existing keyring entry on transient access errors
                    eprintln!("[VOTEX-VAULT] OS keyring read failed ({}); using machine fallback without overwriting.", e);
                }
            },
            Err(e) => {
                eprintln!("[VOTEX-VAULT] OS keyring unavailable ({}); using machine fallback.", e);
            }
        }

        // Resilient fallback to machine key derivation if OS keyring is unavailable
        Self::derive_machine_key()
    }

    pub fn bytes_to_hex(bytes: &[u8; 32]) -> String {
        bytes.iter().map(|b| format!("{:02x}", b)).collect()
    }

    pub fn hex_to_32_bytes(hex: &str) -> Result<[u8; 32], ()> {
        let hex = hex.trim();
        if hex.len() != 64 {
            return Err(());
        }
        let mut bytes = [0u8; 32];
        for i in 0..32 {
            bytes[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| ())?;
        }
        Ok(bytes)
    }

    fn derive_machine_key() -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(b"VOTEX_LOCAL_VAULT_SALT_V1_");
        
        let computer_name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "VotexHost".to_string());
        let user_name = std::env::var("USERNAME").unwrap_or_else(|_| "VotexUser".to_string());
        let processor_id = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "X86_CPU".to_string());
        
        hasher.update(computer_name.as_bytes());
        hasher.update(b":");
        hasher.update(user_name.as_bytes());
        hasher.update(b":");
        hasher.update(processor_id.as_bytes());

        let result = hasher.finalize();
        let mut key = [0u8; 32];
        key.copy_from_slice(&result);
        key
    }

    pub fn save_record(&self, record: &VaultRecord) -> Result<(), VaultError> {
        let serialized = serde_json::to_vec(record)?;
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|_| VaultError::EncryptionFailed)?;

        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(nonce, serialized.as_ref())
            .map_err(|_| VaultError::EncryptionFailed)?;

        if let Some(parent) = self.storage_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut file = File::create(&self.storage_path)?;
        file.write_all(&nonce_bytes)?;
        file.write_all(&ciphertext)?;
        file.flush()?;

        Ok(())
    }

    pub fn load_record(&self) -> Result<Option<VaultRecord>, VaultError> {
        if !self.storage_path.exists() {
            return Ok(None);
        }

        let mut file = File::open(&self.storage_path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;

        if buffer.len() < 12 + 16 {
            return Err(VaultError::CorruptedFile);
        }

        let (nonce_bytes, ciphertext) = buffer.split_at(12);
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|_| VaultError::DecryptionFailed)?;
        let nonce = Nonce::from_slice(nonce_bytes);

        let decrypted = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| VaultError::DecryptionFailed)?;

        let record: VaultRecord = serde_json::from_slice(&decrypted)?;
        Ok(Some(record))
    }

    /// Loads record using the primary key, transparently migrating legacy machine-key encrypted files if needed.
    pub fn load_record_with_recovery(&self) -> Result<Option<VaultRecord>, VaultError> {
        match self.load_record() {
            Ok(res) => Ok(res),
            Err(VaultError::DecryptionFailed) => {
                let fallback_key = Self::derive_machine_key();
                if fallback_key != self.key {
                    let legacy_vault = Self::with_path_and_key(self.storage_path.clone(), fallback_key);
                    if let Ok(Some(record)) = legacy_vault.load_record() {
                        if let Err(e) = self.save_record(&record) {
                            eprintln!("[VOTEX-VAULT] Recovered legacy vault record but failed to re-encrypt: {}", e);
                        }
                        return Ok(Some(record));
                    }
                }
                Err(VaultError::DecryptionFailed)
            }
            Err(e) => Err(e),
        }
    }

    pub fn clear(&self) -> Result<(), VaultError> {
        if self.storage_path.exists() {
            fs::remove_file(&self.storage_path)?;
        }
        Ok(())
    }
}

fn dirs_or_home_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata)
    } else if let Ok(userprofile) = std::env::var("USERPROFILE") {
        PathBuf::from(userprofile)
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home)
    } else {
        std::env::temp_dir()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vault_encrypt_decrypt_roundtrip() {
        let temp_dir = std::env::temp_dir().join(format!("votex_test_vault_{}", rand::random::<u64>()));
        let _ = fs::create_dir_all(&temp_dir);
        let file_path = temp_dir.join("vault.bin");

        let key = [42u8; 32];
        let vault = Vault::with_path_and_key(file_path.clone(), key);

        let record = VaultRecord {
            host: "192.168.1.100".to_string(),
            port: 22,
            username: "root".to_string(),
            subscription_token: "abcd1234efgh5678".to_string(),
            subscription_url: "http://192.168.1.100:18080/sub/abcd1234efgh5678".to_string(),
            updated_at: "2026-11-03T12:00:00Z".to_string(),
            host_key_fingerprint: Some("SHA256:abc123456789".to_string()),
            sni_domain: Some("addons.mozilla.org".to_string()),
            client_uuid: Some("11111111-2222-3333-4444-555555555555".to_string()),
            reality_public_key: Some("pubkey_xyz".to_string()),
            short_id: Some("01234567".to_string()),
        };

        vault.save_record(&record).expect("Failed to save record");
        let loaded = vault.load_record().expect("Failed to load record");

        assert_eq!(loaded, Some(record));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_vault_tampered_data_fails() {
        let temp_dir = std::env::temp_dir().join(format!("votex_test_vault_tamper_{}", rand::random::<u64>()));
        let _ = fs::create_dir_all(&temp_dir);
        let file_path = temp_dir.join("vault.bin");

        let key = [99u8; 32];
        let vault = Vault::with_path_and_key(file_path.clone(), key);

        let record = VaultRecord {
            host: "10.0.0.1".to_string(),
            port: 22,
            username: "root".to_string(),
            subscription_token: "token_secret_123".to_string(),
            subscription_url: "http://10.0.0.1:18080/sub/token_secret_123".to_string(),
            updated_at: "2026-11-03T12:00:00Z".to_string(),
            host_key_fingerprint: None,
            sni_domain: None,
            client_uuid: None,
            reality_public_key: None,
            short_id: None,
        };

        vault.save_record(&record).expect("Failed to save record");

        // Tamper with ciphertext byte
        let mut bytes = fs::read(&file_path).expect("Failed to read file");
        if let Some(last_byte) = bytes.last_mut() {
            *last_byte ^= 0xFF;
        }
        fs::write(&file_path, &bytes).expect("Failed to write tampered file");

        let result = vault.load_record();
        assert!(result.is_err(), "Decryption must fail on tampered data");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_vault_empty_when_file_not_found() {
        let temp_dir = std::env::temp_dir().join(format!("votex_test_vault_missing_{}", rand::random::<u64>()));
        let file_path = temp_dir.join("non_existent.bin");

        let key = [1u8; 32];
        let vault = Vault::with_path_and_key(file_path, key);

        let loaded = vault.load_record().expect("Loading missing vault should return Ok(None)");
        assert_eq!(loaded, None);
    }

    #[test]
    fn test_hex_conversion_roundtrip() {
        let key = [0xABu8; 32];
        let hex = Vault::bytes_to_hex(&key);
        assert_eq!(hex.len(), 64);
        let recovered = Vault::hex_to_32_bytes(&hex).expect("Failed to parse hex string");
        assert_eq!(recovered, key);
    }

    #[test]
    fn test_master_key_loading() {
        let key = Vault::load_or_create_master_key();
        assert_ne!(key, [0u8; 32]);
    }

    #[test]
    fn test_vault_recovery_from_machine_key() {
        let temp_dir = std::env::temp_dir().join(format!("votex_test_vault_recover_{}", rand::random::<u64>()));
        let _ = fs::create_dir_all(&temp_dir);
        let file_path = temp_dir.join("vault.bin");

        let legacy_key = Vault::derive_machine_key();
        let legacy_vault = Vault::with_path_and_key(file_path.clone(), legacy_key);

        let record = VaultRecord {
            host: "203.0.113.10".to_string(),
            port: 2222,
            username: "root".to_string(),
            subscription_token: "legacy_token_123".to_string(),
            subscription_url: "http://203.0.113.10:18080/sub/legacy_token_123".to_string(),
            updated_at: "2026-12-01T12:00:00Z".to_string(),
            host_key_fingerprint: None,
            sni_domain: Some("dl.google.com".to_string()),
            client_uuid: None,
            reality_public_key: None,
            short_id: None,
        };
        legacy_vault.save_record(&record).expect("Save legacy record");

        let new_key = [77u8; 32];
        let new_vault = Vault::with_path_and_key(file_path.clone(), new_key);
        let recovered = new_vault
            .load_record_with_recovery()
            .expect("Should recover from legacy machine key");
        assert_eq!(recovered, Some(record.clone()));

        // Verify it was re-encrypted under new_key
        let direct_loaded = new_vault.load_record().expect("Should now load with new key");
        assert_eq!(direct_loaded, Some(record));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}

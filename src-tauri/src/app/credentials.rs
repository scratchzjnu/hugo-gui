//! Per-site credential vault (ADR-0006).
//!
//! Default storage is `<site>/.hugokit/credentials.enc`: a JSON map of account → secret,
//! encrypted with AES-256-GCM. The random 32-byte master key lives in the login Keychain
//! (`service=hugokit-rs, account=credkey`); it is created on first use and never written to
//! disk. A single credential may instead be kept directly in the Keychain (`use_keychain`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::domain::paths::site_credentials_file;
use crate::domain::{AppError, Result};
use crate::publish::github::{keychain_delete, keychain_load, keychain_store};

pub const MASTER_KEY_ACCOUNT: &str = "credkey";
const NONCE_LEN_USIZE: usize = NONCE_LEN;

pub fn account_host_password(target_id: &str) -> String { format!("host-password-{target_id}") }
pub fn account_host_passphrase(target_id: &str) -> String { format!("host-passphrase-{target_id}") }
pub fn account_site_token(site_id: &str) -> String { format!("site-token-{site_id}") }
pub fn account_site_passphrase(site_id: &str) -> String { format!("site-passphrase-{site_id}") }

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VaultFile {
    version: u8,
    /// hex(nonce || ciphertext+tag)
    ciphertext: String,
}

fn invalid<E: std::fmt::Display>(e: E) -> AppError {
    AppError::Invalid(format!("credential vault: {e}"))
}

fn seal(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>> {
    let unbound = UnboundKey::new(&AES_256_GCM, key).map_err(invalid)?;
    let key = LessSafeKey::new(unbound);
    let mut nonce_bytes = [0u8; NONCE_LEN_USIZE];
    SystemRandom::new().fill(&mut nonce_bytes).map_err(invalid)?;
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut out = plaintext.to_vec();
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut out).map_err(invalid)?;
    let mut sealed = nonce_bytes.to_vec();
    sealed.extend_from_slice(&out);
    Ok(sealed)
}

fn open(key: &[u8; 32], sealed: &[u8]) -> Result<Vec<u8>> {
    if sealed.len() <= NONCE_LEN_USIZE {
        return Err(AppError::Invalid("credential vault: ciphertext too short".into()));
    }
    let mut nonce_bytes = [0u8; NONCE_LEN_USIZE];
    nonce_bytes.copy_from_slice(&sealed[..NONCE_LEN_USIZE]);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let unbound = UnboundKey::new(&AES_256_GCM, key).map_err(invalid)?;
    let key = LessSafeKey::new(unbound);
    let mut body = sealed[NONCE_LEN_USIZE..].to_vec();
    let plain = key.open_in_place(nonce, Aad::empty(), &mut body).map_err(invalid)?;
    Ok(plain.to_vec())
}

fn key_bytes(hex_key: &str) -> Result<[u8; 32]> {
    let raw = hex::decode(hex_key.trim()).map_err(invalid)?;
    let mut key = [0u8; 32];
    if raw.len() != 32 {
        return Err(AppError::Invalid("credential vault: master key must be 32 bytes".into()));
    }
    key.copy_from_slice(&raw);
    Ok(key)
}

/// The master key: `HUGOKIT_CRED_MASTER_KEY_HEX` when set (tests / recovery), else the
/// Keychain item `credkey`, generated on first use.
fn master_key() -> Result<[u8; 32]> {
    if let Ok(v) = std::env::var("HUGOKIT_CRED_MASTER_KEY_HEX") {
        if !v.trim().is_empty() {
            return key_bytes(&v);
        }
    }
    if let Some(existing) = keychain_load(MASTER_KEY_ACCOUNT)? {
        return key_bytes(&existing);
    }
    let mut raw = [0u8; 32];
    SystemRandom::new().fill(&mut raw).map_err(invalid)?;
    let encoded = hex::encode(raw);
    keychain_store(MASTER_KEY_ACCOUNT, &encoded)?;
    Ok(raw)
}

fn load_vault(site_root: &Path) -> Result<BTreeMap<String, String>> {
    let path = site_credentials_file(site_root);
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let file: VaultFile = serde_json::from_slice(&fs::read(&path)?)?;
    let sealed = hex::decode(&file.ciphertext).map_err(invalid)?;
    let plain = open(&master_key()?, &sealed)?;
    Ok(serde_json::from_slice(&plain)?)
}

fn save_vault(site_root: &Path, map: &BTreeMap<String, String>) -> Result<()> {
    let path = site_credentials_file(site_root);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let plain = serde_json::to_vec(map)?;
    let sealed = seal(&master_key()?, &plain)?;
    let file = VaultFile { version: 1, ciphertext: hex::encode(sealed) };
    write_private_atomic(&path, &serde_json::to_vec_pretty(&file)?)?;
    Ok(())
}

/// Write with 0600 permissions via a temp file + rename so a partial write never replaces
/// the previous vault.
fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let tmp = path.with_extension("enc.tmp");
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Store a secret. `use_keychain` writes a generic password item instead of the vault.
pub fn set_secret(site_root: &Path, account: &str, secret: &str, use_keychain: bool) -> Result<()> {
    if use_keychain {
        keychain_store(account, secret)?;
        let mut map = load_vault(site_root)?;
        if map.remove(account).is_some() {
            save_vault(site_root, &map)?;
        }
        return Ok(());
    }
    // Moving an item out of the Keychain: drop the old keychain copy (best effort).
    let _ = keychain_delete(account);
    let mut map = load_vault(site_root)?;
    map.insert(account.to_string(), secret.to_string());
    save_vault(site_root, &map)
}

/// Read a secret from the vault first, then the Keychain. `Ok(None)` when not stored.
pub fn get_secret(site_root: &Path, account: &str) -> Result<Option<String>> {
    let map = load_vault(site_root).unwrap_or_default();
    if let Some(v) = map.get(account) {
        return Ok(Some(v.clone()));
    }
    keychain_load(account)
}

/// Whether the item is present, and where it lives ("vault" | "keychain").
pub fn secret_location(site_root: &Path, account: &str) -> Option<&'static str> {
    if load_vault(site_root).map(|m| m.contains_key(account)).unwrap_or(false) {
        return Some("vault");
    }
    match keychain_load(account) {
        Ok(Some(_)) => Some("keychain"),
        _ => None,
    }
}

pub fn delete_secret(site_root: &Path, account: &str) -> Result<()> {
    let mut map = load_vault(site_root)?;
    if map.remove(account).is_some() {
        save_vault(site_root, &map)?;
    }
    let _ = keychain_delete(account);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    static CRED_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn aes_gcm_round_trip_and_tamper_detection() {
        let key = [7u8; 32];
        let sealed = seal(&key, b"hunter2").unwrap();
        assert_ne!(&sealed[..], b"hunter2", "secret must not be stored in clear");
        assert_eq!(open(&key, &sealed).unwrap(), b"hunter2");
        // A different key cannot open it.
        assert!(open(&[8u8; 32], &sealed).is_err());
        // Flipping one ciphertext bit is detected.
        let mut tampered = sealed.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert!(open(&key, &tampered).is_err());
        // Two seals of the same plaintext differ (random nonce).
        assert_ne!(seal(&key, b"hunter2").unwrap(), sealed);
    }

    #[test]
    fn vault_file_is_encrypted_and_round_trips() {
        let _guard = CRED_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("HUGOKIT_CRED_MASTER_KEY_HEX", "11".repeat(32));
        set_secret(dir.path(), "host-password-t1", "s3cret", false).unwrap();
        let raw = fs::read_to_string(site_credentials_file(dir.path())).unwrap();
        assert!(!raw.contains("s3cret"), "vault file leaked the secret: {raw}");
        assert!(raw.contains("ciphertext"));
        assert_eq!(get_secret(dir.path(), "host-password-t1").unwrap().as_deref(), Some("s3cret"));
        assert_eq!(secret_location(dir.path(), "host-password-t1"), Some("vault"));
        delete_secret(dir.path(), "host-password-t1").unwrap();
        assert_eq!(get_secret(dir.path(), "host-password-t1").unwrap(), None);
        std::env::remove_var("HUGOKIT_CRED_MASTER_KEY_HEX");
    }
}

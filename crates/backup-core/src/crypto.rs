use argon2::Argon2;
use base64::{Engine as _, engine::general_purpose::STANDARD_NO_PAD};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::rand_core::RngCore,
    aead::{Aead, AeadCore, KeyInit, OsRng},
};
use serde::{Deserialize, Serialize};

use crate::error::{BackupError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WrappedRepositoryKey {
    pub ciphertext_b64: String,
    pub nonce_b64: String,
    pub salt_b64: Option<String>,
    pub wrapped_by: String,
}

pub fn generate_master_key() -> [u8; 32] {
    let mut key = [0_u8; 32];
    OsRng.fill_bytes(&mut key);
    key
}

pub fn wrap_with_passphrase(
    master_key: &[u8; 32],
    passphrase: &str,
) -> Result<WrappedRepositoryKey> {
    let mut salt = [0_u8; 16];
    OsRng.fill_bytes(&mut salt);
    let mut derived = [0_u8; 32];

    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), &salt, &mut derived)
        .map_err(|error| BackupError::Crypto(error.to_string()))?;

    let cipher = XChaCha20Poly1305::new((&derived).into());
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, master_key.as_slice())
        .map_err(|error| BackupError::Crypto(error.to_string()))?;

    Ok(WrappedRepositoryKey {
        ciphertext_b64: STANDARD_NO_PAD.encode(ciphertext),
        nonce_b64: STANDARD_NO_PAD.encode(nonce),
        salt_b64: Some(STANDARD_NO_PAD.encode(salt)),
        wrapped_by: "argon2id-passphrase".to_owned(),
    })
}

pub fn encrypt_chunk(master_key: &[u8; 32], payload: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let cipher = XChaCha20Poly1305::new(master_key.into());
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let ciphertext = cipher
        .encrypt(&nonce, payload)
        .map_err(|error| BackupError::Crypto(error.to_string()))?;
    Ok((ciphertext, nonce.as_slice().to_vec()))
}

pub fn decrypt_chunk(master_key: &[u8; 32], payload: &[u8], nonce: &[u8]) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(master_key.into());
    let nonce = XNonce::from_slice(nonce);
    cipher
        .decrypt(nonce, payload)
        .map_err(|error| BackupError::Crypto(error.to_string()))
}

pub fn manifest_mac(master_key: &[u8; 32], payload: &[u8]) -> Vec<u8> {
    blake3::keyed_hash(master_key, payload).as_bytes().to_vec()
}

pub fn encrypt_chunk_b64(master_key: &[u8; 32], payload: &[u8]) -> Result<(Vec<u8>, String)> {
    let (ciphertext, nonce) = encrypt_chunk(master_key, payload)?;
    Ok((ciphertext, STANDARD_NO_PAD.encode(nonce)))
}

pub fn decrypt_chunk_b64(
    master_key: &[u8; 32],
    payload: &[u8],
    nonce_b64: &str,
) -> Result<Vec<u8>> {
    let nonce_bytes = STANDARD_NO_PAD
        .decode(nonce_b64)
        .map_err(|error| BackupError::Crypto(error.to_string()))?;
    decrypt_chunk(master_key, payload, &nonce_bytes)
}

#[cfg(test)]
mod tests {
    use super::{decrypt_chunk, encrypt_chunk, manifest_mac};

    #[test]
    fn chunk_crypto_round_trips() {
        let master_key = [7_u8; 32];
        let payload = b"encrypted chunk payload";
        let (ciphertext, nonce) = encrypt_chunk(&master_key, payload).unwrap();
        let restored = decrypt_chunk(&master_key, &ciphertext, &nonce).unwrap();
        assert_eq!(restored, payload);
    }

    #[test]
    fn manifest_mac_changes_with_content() {
        let master_key = [9_u8; 32];
        let first = manifest_mac(&master_key, b"manifest-a");
        let second = manifest_mac(&master_key, b"manifest-b");
        assert_ne!(first, second);
    }
}

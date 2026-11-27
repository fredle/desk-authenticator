//! Encrypted backup files: every account, sealed with a password so the
//! file can be moved to another PC.
//!
//! Layout (all integers little-endian):
//!
//! ```text
//! "DAUTHBK1" | m_cost KiB u32 | t_cost u32 | lanes u32 | salt [16] | nonce [24] | ciphertext
//! ```
//!
//! The key is Argon2id(password, salt, m_cost, t_cost, lanes), 32 bytes.
//! The ciphertext is XChaCha20-Poly1305 of a JSON list of accounts, with
//! everything before it as associated data, so the parameters cannot be
//! changed without the file failing to open.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};

use crate::otp::{Parsed, Token};
use crate::vault::{Account, getrandom_fill, wipe};

const MAGIC: &[u8; 8] = b"DAUTHBK1";
const HEADER: usize = 8 + 12 + 16 + 24;
pub const EXTENSION: &str = "authbackup";

/// Argon2id cost for new backups: 64 MiB, 3 passes, 1 lane (the OWASP
/// suggestion for Argon2id is at least 19 MiB, 2 passes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

pub const DEFAULT_COST: Cost = Cost { memory_kib: 64 * 1024, passes: 3, lanes: 1 };

/// Opening refuses files that ask for more than this, so a crafted file
/// cannot make the app allocate gigabytes.
const MAX_MEMORY_KIB: u32 = 1024 * 1024;
const MAX_PASSES: u32 = 16;
const MAX_LANES: u32 = 8;

pub const MIN_PASSWORD: usize = 8;

#[derive(Serialize, Deserialize)]
struct Contents {
    version: u32,
    accounts: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    issuer: String,
    name: String,
    token: Token,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BackupError {
    NotABackup,
    WrongPasswordOrDamaged,
    TooCostly,
    Internal,
}

impl std::fmt::Display for BackupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BackupError::NotABackup => write!(f, "This file is not an Authenticator backup."),
            BackupError::WrongPasswordOrDamaged => write!(f, "The password is wrong, or the file is damaged."),
            BackupError::TooCostly => write!(f, "This backup asks for more memory than the app allows. It was not opened."),
            BackupError::Internal => write!(f, "The backup could not be made. Try again."),
        }
    }
}

fn derive_key(password: &str, salt: &[u8], cost: Cost) -> Result<[u8; 32], BackupError> {
    let params = argon2::Params::new(cost.memory_kib, cost.passes, cost.lanes, Some(32))
        .map_err(|_| BackupError::NotABackup)?;
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut key = [0u8; 32];
    argon
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|_| BackupError::Internal)?;
    Ok(key)
}

/// Seals `accounts` with `password`.
pub fn encrypt(accounts: &[Account], password: &str, cost: Cost) -> Result<Vec<u8>, BackupError> {
    let contents = Contents {
        version: 1,
        accounts: accounts
            .iter()
            .map(|a| Entry { issuer: a.issuer.clone(), name: a.name.clone(), token: a.token.clone() })
            .collect(),
    };
    let plain = serde_json::to_vec(&contents).map_err(|_| BackupError::Internal)?;
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    getrandom_fill(&mut salt);
    getrandom_fill(&mut nonce);

    let mut out = Vec::with_capacity(HEADER + plain.len() + 16);
    out.extend_from_slice(MAGIC);
    for v in [cost.memory_kib, cost.passes, cost.lanes] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);

    let mut key = derive_key(password, &salt, cost)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    key.fill(0);
    let sealed = cipher.encrypt(XNonce::from_slice(&nonce), Payload { msg: &plain, aad: &out });
    wipe(plain);
    out.extend_from_slice(&sealed.map_err(|_| BackupError::Internal)?);
    Ok(out)
}

/// True if the bytes look like a backup file (before asking for the password).
pub fn looks_like_backup(bytes: &[u8]) -> bool {
    bytes.len() > HEADER + 16 && bytes.starts_with(MAGIC)
}

/// Opens a backup made by `encrypt`.
pub fn decrypt(bytes: &[u8], password: &str) -> Result<Vec<Parsed>, BackupError> {
    if !looks_like_backup(bytes) {
        return Err(BackupError::NotABackup);
    }
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let cost = Cost { memory_kib: u32_at(8), passes: u32_at(12), lanes: u32_at(16) };
    if cost.memory_kib > MAX_MEMORY_KIB || cost.passes > MAX_PASSES || cost.lanes > MAX_LANES {
        return Err(BackupError::TooCostly);
    }
    let salt = &bytes[20..36];
    let nonce = &bytes[36..60];
    let (header, sealed) = bytes.split_at(HEADER);

    let mut key = derive_key(password, salt, cost)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    key.fill(0);
    let plain = cipher
        .decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad: header })
        .map_err(|_| BackupError::WrongPasswordOrDamaged)?;
    let contents: Result<Contents, _> = serde_json::from_slice(&plain);
    wipe(plain);
    let contents = contents.map_err(|_| BackupError::WrongPasswordOrDamaged)?;
    Ok(contents
        .accounts
        .into_iter()
        .map(|e| Parsed { issuer: e.issuer, name: e.name, token: e.token })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::otp::{Algorithm, Kind};

    /// Cheap enough for tests; real backups use `DEFAULT_COST`.
    const TEST_COST: Cost = Cost { memory_kib: 64, passes: 1, lanes: 1 };

    fn accounts() -> Vec<Account> {
        vec![
            Account {
                id: 1,
                issuer: "Northwind Mail".into(),
                name: "alex@northwind.example".into(),
                token: Token { secret: b"made-up secret 1".to_vec(), algorithm: Algorithm::Sha1, digits: 6, kind: Kind::Totp { period: 30 } },
            },
            Account {
                id: 2,
                issuer: String::new(),
                name: "kim".into(),
                token: Token { secret: b"made-up secret 2".to_vec(), algorithm: Algorithm::Sha512, digits: 8, kind: Kind::Hotp { counter: 7 } },
            },
        ]
    }

    #[test]
    fn round_trip_restores_every_field() {
        let file = encrypt(&accounts(), "correct horse", TEST_COST).unwrap();
        assert!(looks_like_backup(&file));
        let back = decrypt(&file, "correct horse").unwrap();
        assert_eq!(back.len(), 2);
        for (a, b) in accounts().iter().zip(&back) {
            assert_eq!((&a.issuer, &a.name, &a.token), (&b.issuer, &b.name, &b.token));
        }
    }

    #[test]
    fn the_file_does_not_contain_the_secrets_or_names() {
        let file = encrypt(&accounts(), "correct horse", TEST_COST).unwrap();
        let encoded = crate::otp::base32_encode(b"made-up secret 1");
        for needle in [&b"made-up secret"[..], b"Northwind", encoded.as_bytes()] {
            assert!(!file.windows(needle.len()).any(|w| w == needle));
        }
        // Fresh salt and nonce every time.
        assert_ne!(file, encrypt(&accounts(), "correct horse", TEST_COST).unwrap());
    }

    #[test]
    fn wrong_password_fails() {
        let file = encrypt(&accounts(), "correct horse", TEST_COST).unwrap();
        assert_eq!(decrypt(&file, "correct horsf").unwrap_err(), BackupError::WrongPasswordOrDamaged);
        assert_eq!(decrypt(&file, "").unwrap_err(), BackupError::WrongPasswordOrDamaged);
    }

    #[test]
    fn tampering_with_any_part_fails() {
        let file = encrypt(&accounts(), "pw123456", TEST_COST).unwrap();
        // Salt, nonce and ciphertext bytes.
        for at in [24, 40, HEADER + 3, file.len() - 1] {
            let mut bad = file.clone();
            bad[at] ^= 0x01;
            assert_eq!(decrypt(&bad, "pw123456").unwrap_err(), BackupError::WrongPasswordOrDamaged, "byte {at}");
        }
        // Changing the cost changes the key and the authenticated header.
        let mut bad = file.clone();
        bad[12] = 2;
        assert_eq!(decrypt(&bad, "pw123456").unwrap_err(), BackupError::WrongPasswordOrDamaged);
    }

    #[test]
    fn refuses_other_files_and_extreme_costs() {
        assert_eq!(decrypt(b"hello", "x").unwrap_err(), BackupError::NotABackup);
        assert_eq!(decrypt(&[0u8; 200], "x").unwrap_err(), BackupError::NotABackup);
        let mut file = encrypt(&accounts(), "pw123456", TEST_COST).unwrap();
        file[8..12].copy_from_slice(&(4 * 1024 * 1024u32).to_le_bytes());
        assert_eq!(decrypt(&file, "pw123456").unwrap_err(), BackupError::TooCostly);
    }

    #[test]
    fn default_cost_is_strong_argon2id() {
        assert!(DEFAULT_COST.memory_kib >= 19 * 1024 && DEFAULT_COST.passes >= 2);
        assert!(argon2::Params::new(DEFAULT_COST.memory_kib, DEFAULT_COST.passes, DEFAULT_COST.lanes, Some(32)).is_ok());
    }
}

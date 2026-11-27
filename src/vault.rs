//! The accounts, kept in %LOCALAPPDATA%\DeskAuthenticator\accounts.dat and
//! encrypted with Windows DPAPI (CryptProtectData, current user), so only
//! this Windows account on this PC can read the file. The lock PIN's
//! Argon2id hash is kept in the same encrypted file.

use serde::{Deserialize, Serialize};

use crate::otp::{Parsed, Token};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: u64,
    pub issuer: String,
    pub name: String,
    pub token: Token,
}

impl Account {
    /// "Issuer" or the name when there is no issuer.
    pub fn title(&self) -> &str {
        if self.issuer.trim().is_empty() { &self.name } else { &self.issuer }
    }

    /// The second line under the title, if any.
    pub fn subtitle(&self) -> &str {
        if self.issuer.trim().is_empty() { "" } else { &self.name }
    }

    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty() || self.issuer.to_lowercase().contains(&q) || self.name.to_lowercase().contains(&q)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct VaultData {
    #[serde(default)]
    pub accounts: Vec<Account>,
    /// Argon2id PHC string of the lock PIN, when a lock is set.
    #[serde(default)]
    pub pin_hash: Option<String>,
}

impl VaultData {
    fn next_id(&self) -> u64 {
        self.accounts.iter().map(|a| a.id).max().unwrap_or(0) + 1
    }

    /// True if an account with the same key, issuer and name is already in.
    pub fn contains(&self, parsed: &Parsed) -> bool {
        self.accounts
            .iter()
            .any(|a| a.token.secret == parsed.token.secret && a.issuer == parsed.issuer && a.name == parsed.name)
    }

    /// Adds the accounts that are not already in; returns how many were.
    pub fn add_all(&mut self, parsed: impl IntoIterator<Item = Parsed>) -> usize {
        let mut added = 0;
        for p in parsed {
            if self.contains(&p) {
                continue;
            }
            let id = self.next_id();
            self.accounts.push(Account { id, issuer: p.issuer, name: p.name, token: p.token });
            added += 1;
        }
        added
    }

    /// Moves an account one place up (`-1`) or down (`1`).
    pub fn shift(&mut self, id: u64, by: isize) {
        let Some(i) = self.accounts.iter().position(|a| a.id == id) else { return };
        let j = i as isize + by;
        if j >= 0 && (j as usize) < self.accounts.len() {
            self.accounts.swap(i, j as usize);
        }
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }
}

// ----------------------------------------------------------------- PIN

pub fn hash_pin(pin: &str) -> Option<String> {
    use argon2::password_hash::{PasswordHasher, SaltString};
    let mut salt = [0u8; 16];
    getrandom_fill(&mut salt);
    let salt = SaltString::encode_b64(&salt).ok()?;
    argon2::Argon2::default()
        .hash_password(pin.as_bytes(), &salt)
        .ok()
        .map(|h| h.to_string())
}

pub fn verify_pin(pin: &str, hash: &str) -> bool {
    use argon2::password_hash::{PasswordHash, PasswordVerifier};
    PasswordHash::new(hash)
        .is_ok_and(|parsed| argon2::Argon2::default().verify_password(pin.as_bytes(), &parsed).is_ok())
}

/// A PIN is 4 to 32 characters; digits are the norm but not required.
pub fn pin_is_acceptable(pin: &str) -> bool {
    (4..=32).contains(&pin.chars().count()) && !pin.chars().any(char::is_whitespace)
}

pub fn getrandom_fill(buf: &mut [u8]) {
    use chacha20poly1305::aead::rand_core::RngCore;
    chacha20poly1305::aead::OsRng.fill_bytes(buf);
}

// ------------------------------------------------------- file and DPAPI

const MAGIC: &[u8; 4] = b"DAV1";
/// Extra DPAPI entropy: another program running as the same user has to
/// know it too, so it cannot just hand the file to CryptUnprotectData.
const ENTROPY: &[u8] = b"Highbough DeskAuthenticator vault v1";

pub fn path() -> std::path::PathBuf {
    crate::settings::data_dir().join("accounts.dat")
}

#[derive(Debug)]
pub enum LoadError {
    /// The file is there but cannot be decrypted here (another Windows
    /// account or PC) or is damaged. It has been moved aside to this path.
    Unreadable(std::path::PathBuf),
}

/// Loads the accounts. A missing file is an empty vault. A file that cannot
/// be read is moved aside, never overwritten.
pub fn load() -> (VaultData, Option<LoadError>) {
    let path = path();
    let Ok(bytes) = std::fs::read(&path) else {
        return (VaultData::default(), None);
    };
    match decode_file(&bytes) {
        Some(data) => (data, None),
        None => {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let aside = path.with_file_name(format!("accounts-unreadable-{stamp}.dat"));
            let _ = std::fs::rename(&path, &aside);
            (VaultData::default(), Some(LoadError::Unreadable(aside)))
        }
    }
}

fn decode_file(bytes: &[u8]) -> Option<VaultData> {
    let blob = bytes.strip_prefix(MAGIC)?;
    let plain = dpapi::unprotect(blob, ENTROPY)?;
    let data = serde_json::from_slice(&plain).ok();
    wipe(plain);
    data
}

/// Saves atomically: write a temporary file, then replace.
pub fn save(data: &VaultData) -> std::io::Result<()> {
    let plain = serde_json::to_vec(data).map_err(std::io::Error::other)?;
    let blob = dpapi::protect(&plain, ENTROPY);
    wipe(plain);
    let blob = blob.ok_or_else(|| std::io::Error::other("Windows could not encrypt the accounts"))?;
    let mut bytes = MAGIC.to_vec();
    bytes.extend_from_slice(&blob);
    let path = path();
    std::fs::create_dir_all(path.parent().unwrap_or(std::path::Path::new(".")))?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, &path)
}

/// Overwrites a buffer that held secrets before it is freed.
pub fn wipe(mut bytes: Vec<u8>) {
    for b in bytes.iter_mut() {
        // Volatile so the compiler cannot drop the writes.
        unsafe { std::ptr::write_volatile(b, 0) };
    }
}

mod dpapi {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::w;

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
    }

    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        unsafe {
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            // Clear DPAPI's copy before handing it back.
            std::ptr::write_bytes(out.pbData, 0, out.cbData as usize);
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            bytes
        }
    }

    pub fn protect(plain: &[u8], entropy: &[u8]) -> Option<Vec<u8>> {
        let input = blob(plain);
        let extra = blob(entropy);
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptProtectData(
                &input,
                w!("Authenticator accounts"),
                Some(&extra),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
            .ok()?;
            Some(take(out))
        }
    }

    pub fn unprotect(sealed: &[u8], entropy: &[u8]) -> Option<Vec<u8>> {
        let input = blob(sealed);
        let extra = blob(entropy);
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(&input, None, Some(&extra), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
            Some(take(out))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::otp::{Algorithm, Kind};

    fn parsed(issuer: &str, name: &str, secret: &[u8]) -> Parsed {
        Parsed {
            issuer: issuer.into(),
            name: name.into(),
            token: Token { secret: secret.to_vec(), algorithm: Algorithm::Sha1, digits: 6, kind: Kind::Totp { period: 30 } },
        }
    }

    #[test]
    fn dpapi_round_trips_and_needs_the_entropy() {
        let sealed = dpapi::protect(b"made-up secret", ENTROPY).unwrap();
        assert!(!sealed.windows(14).any(|w| w == b"made-up secret"));
        assert_eq!(dpapi::unprotect(&sealed, ENTROPY).unwrap(), b"made-up secret");
        assert_eq!(dpapi::unprotect(&sealed, b"other entropy"), None);
        let mut damaged = sealed.clone();
        let mid = damaged.len() / 2;
        damaged[mid] ^= 1;
        assert_eq!(dpapi::unprotect(&damaged, ENTROPY), None);
    }

    #[test]
    fn vault_file_round_trips_through_dpapi() {
        let mut data = VaultData::default();
        data.add_all([parsed("Northwind Mail", "alex", b"k1"), parsed("Contoso VPN", "sam", b"k2")]);
        data.pin_hash = Some("x".into());
        let plain = serde_json::to_vec(&data).unwrap();
        let mut file = MAGIC.to_vec();
        file.extend(dpapi::protect(&plain, ENTROPY).unwrap());
        assert_eq!(decode_file(&file).unwrap(), data);
        assert!(decode_file(b"DAV1garbage").is_none());
        assert!(decode_file(b"").is_none());
    }

    #[test]
    fn adding_skips_duplicates_and_ids_are_unique() {
        let mut data = VaultData::default();
        assert_eq!(data.add_all([parsed("A", "a", b"1"), parsed("B", "b", b"2"), parsed("A", "a", b"1")]), 2);
        assert_eq!(data.add_all([parsed("A", "a", b"1"), parsed("A", "a", b"3")]), 1);
        let ids: Vec<u64> = data.accounts.iter().map(|a| a.id).collect();
        assert_eq!(ids, vec![1, 2, 3]);
    }

    #[test]
    fn reorder_moves_one_place_and_stops_at_the_ends() {
        let mut data = VaultData::default();
        data.add_all([parsed("A", "", b"1"), parsed("B", "", b"2"), parsed("C", "", b"3")]);
        data.shift(3, -1);
        assert_eq!(data.accounts.iter().map(|a| a.title()).collect::<Vec<_>>(), ["A", "C", "B"]);
        data.shift(1, -1);
        data.shift(2, 1);
        assert_eq!(data.accounts.iter().map(|a| a.title()).collect::<Vec<_>>(), ["A", "C", "B"]);
    }

    #[test]
    fn search_matches_issuer_or_name_ignoring_case() {
        let mut data = VaultData::default();
        data.add_all([parsed("Northwind Mail", "alex@northwind.example", b"1")]);
        let a = &data.accounts[0];
        assert!(a.matches("north") && a.matches("ALEX") && a.matches(" ") && !a.matches("contoso"));
    }

    #[test]
    fn pin_hash_verifies_only_the_right_pin() {
        let hash = hash_pin("2468").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains("2468"));
        assert!(verify_pin("2468", &hash));
        assert!(!verify_pin("2469", &hash));
        assert!(!verify_pin("2468", "not a hash"));
        assert!(pin_is_acceptable("2468") && !pin_is_acceptable("123") && !pin_is_acceptable("12 34"));
    }
}

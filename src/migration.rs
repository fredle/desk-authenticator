//! Transfer QR codes from Google Authenticator's "Transfer accounts":
//! `otpauth-migration://offline?data=<base64 protobuf>`. A tiny protobuf
//! reader for the two messages involved, so no protobuf crate is needed.
//!
//! ```text
//! MigrationPayload { repeated OtpParameters otp_parameters = 1; version = 2;
//!                    batch_size = 3; batch_index = 4; batch_id = 5; }
//! OtpParameters    { bytes secret = 1; string name = 2; string issuer = 3;
//!                    Algorithm algorithm = 4; DigitCount digits = 5;
//!                    OtpType type = 6; int64 counter = 7; }
//! ```

use base64::Engine;

use crate::otp::{Algorithm, Kind, Parsed, Token, percent_decode};

#[derive(Debug, PartialEq, Eq)]
pub enum MigrationError {
    NotMigration,
    BadData,
}

impl std::fmt::Display for MigrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MigrationError::NotMigration => write!(f, "This is not a transfer QR code."),
            MigrationError::BadData => write!(f, "The transfer QR code could not be read. Make a new one and try again."),
        }
    }
}

/// What one transfer QR code holds. Large exports are split over several
/// codes; `batch` is (index, size), 0-based.
#[derive(Debug)]
pub struct Migration {
    pub accounts: Vec<Parsed>,
    /// Accounts in the code this app cannot use (for example MD5 ones).
    pub skipped: usize,
    pub batch: (u32, u32),
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

enum Field<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
    Other,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *self.data.get(self.at)?;
            self.at += 1;
            value |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let slice = self.data.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    /// The next (field number, value), `None` at the end, `Some(Err)` on
    /// malformed input.
    fn next(&mut self) -> Option<Result<(u64, Field<'a>), ()>> {
        if self.at >= self.data.len() {
            return None;
        }
        Some(self.field().ok_or(()))
    }

    fn field(&mut self) -> Option<(u64, Field<'a>)> {
        let key = self.varint()?;
        let field = match key & 7 {
            0 => Field::Varint(self.varint()?),
            1 => {
                self.take(8)?;
                Field::Other
            }
            2 => {
                let len = usize::try_from(self.varint()?).ok()?;
                Field::Bytes(self.take(len)?)
            }
            5 => {
                self.take(4)?;
                Field::Other
            }
            _ => return None,
        };
        Some((key >> 3, field))
    }
}

/// Reads one OtpParameters message. `Ok(None)` for an account this app
/// cannot use.
fn parse_parameters(data: &[u8]) -> Result<Option<Parsed>, MigrationError> {
    let mut reader = Reader::new(data);
    let mut secret = Vec::new();
    let mut name = String::new();
    let mut issuer = String::new();
    let mut algorithm = 1;
    let mut digits = 1;
    let mut kind = 2;
    let mut counter = 0;
    while let Some(field) = reader.next() {
        let (number, value) = field.map_err(|_| MigrationError::BadData)?;
        match (number, value) {
            (1, Field::Bytes(b)) => secret = b.to_vec(),
            (2, Field::Bytes(b)) => name = String::from_utf8_lossy(b).into_owned(),
            (3, Field::Bytes(b)) => issuer = String::from_utf8_lossy(b).into_owned(),
            (4, Field::Varint(v)) => algorithm = v,
            (5, Field::Varint(v)) => digits = v,
            (6, Field::Varint(v)) => kind = v,
            (7, Field::Varint(v)) => counter = v,
            _ => {}
        }
    }
    let algorithm = match algorithm {
        0 | 1 => Algorithm::Sha1,
        2 => Algorithm::Sha256,
        3 => Algorithm::Sha512,
        _ => return Ok(None),
    };
    let digits = match digits {
        0 | 1 => 6,
        2 => 8,
        _ => return Ok(None),
    };
    let kind = match kind {
        1 => Kind::Hotp { counter },
        0 | 2 => Kind::Totp { period: 30 },
        _ => return Ok(None),
    };
    if secret.is_empty() {
        return Ok(None);
    }
    // Names often repeat the issuer: "Issuer:alex@example.com".
    let name = match name.split_once(':') {
        Some((prefix, rest)) if issuer.is_empty() || prefix.trim() == issuer.trim() => {
            if issuer.is_empty() {
                issuer = prefix.trim().to_owned();
            }
            rest.trim().to_owned()
        }
        _ => name.trim().to_owned(),
    };
    Ok(Some(Parsed {
        issuer: issuer.trim().to_owned(),
        name,
        token: Token { secret, algorithm, digits, kind },
    }))
}

pub fn is_migration(text: &str) -> bool {
    const PREFIX: &str = "otpauth-migration://";
    text.trim().get(..PREFIX.len()).is_some_and(|p| p.eq_ignore_ascii_case(PREFIX))
}

/// Decodes a whole `otpauth-migration://offline?data=...` link.
pub fn parse_migration(uri: &str) -> Result<Migration, MigrationError> {
    let uri = uri.trim();
    if !is_migration(uri) {
        return Err(MigrationError::NotMigration);
    }
    let query = uri.split_once('?').map(|(_, q)| q).ok_or(MigrationError::BadData)?;
    let data = query
        .split('&')
        .find_map(|p| p.strip_prefix("data="))
        .ok_or(MigrationError::BadData)?;
    // Base64 inside a URL: '+' must stay '+', and some apps leave it bare.
    let data: String = percent_decode(data, false)
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    let data = data.trim_end_matches('=');
    let bytes = base64::engine::general_purpose::STANDARD_NO_PAD
        .decode(data)
        .map_err(|_| MigrationError::BadData)?;

    let mut reader = Reader::new(&bytes);
    let mut accounts = Vec::new();
    let mut skipped = 0;
    let (mut size, mut index) = (1u32, 0u32);
    while let Some(field) = reader.next() {
        let (number, value) = field.map_err(|_| MigrationError::BadData)?;
        match (number, value) {
            (1, Field::Bytes(b)) => match parse_parameters(b)? {
                Some(account) => accounts.push(account),
                None => skipped += 1,
            },
            (3, Field::Varint(v)) => size = v.max(1) as u32,
            (4, Field::Varint(v)) => index = v as u32,
            _ => {}
        }
    }
    if accounts.is_empty() && skipped == 0 {
        return Err(MigrationError::BadData);
    }
    Ok(Migration { accounts, skipped, batch: (index, size) })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn varint(out: &mut Vec<u8>, mut v: u64) {
        loop {
            let byte = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                out.push(byte);
                return;
            }
            out.push(byte | 0x80);
        }
    }

    fn bytes_field(out: &mut Vec<u8>, number: u64, data: &[u8]) {
        varint(out, number << 3 | 2);
        varint(out, data.len() as u64);
        out.extend_from_slice(data);
    }

    fn varint_field(out: &mut Vec<u8>, number: u64, v: u64) {
        varint(out, number << 3);
        varint(out, v);
    }

    pub struct Entry<'a> {
        pub secret: &'a [u8],
        pub name: &'a str,
        pub issuer: &'a str,
        pub algorithm: u64,
        pub digits: u64,
        pub kind: u64,
        pub counter: u64,
    }

    /// Builds a transfer link the way Google Authenticator does.
    pub fn build(entries: &[Entry], batch: (u64, u64)) -> String {
        let mut payload = Vec::new();
        for e in entries {
            let mut p = Vec::new();
            bytes_field(&mut p, 1, e.secret);
            bytes_field(&mut p, 2, e.name.as_bytes());
            bytes_field(&mut p, 3, e.issuer.as_bytes());
            varint_field(&mut p, 4, e.algorithm);
            varint_field(&mut p, 5, e.digits);
            varint_field(&mut p, 6, e.kind);
            if e.counter > 0 {
                varint_field(&mut p, 7, e.counter);
            }
            bytes_field(&mut payload, 1, &p);
        }
        varint_field(&mut payload, 2, 1);
        varint_field(&mut payload, 3, batch.1);
        varint_field(&mut payload, 4, batch.0);
        varint_field(&mut payload, 5, 123456789);
        let b64 = base64::engine::general_purpose::STANDARD.encode(payload);
        format!("otpauth-migration://offline?data={}", crate::otp::percent_encode(&b64))
    }

    fn sample() -> Vec<Entry<'static>> {
        vec![
            Entry { secret: b"made-up secret 1", name: "Northwind Mail:alex@northwind.example", issuer: "Northwind Mail", algorithm: 1, digits: 1, kind: 2, counter: 0 },
            Entry { secret: b"made-up secret 2", name: "sam", issuer: "Contoso VPN", algorithm: 2, digits: 2, kind: 2, counter: 0 },
            Entry { secret: b"made-up secret 3", name: "Fabrikam:kim", issuer: "", algorithm: 3, digits: 1, kind: 1, counter: 300 },
            Entry { secret: b"made-up secret 4", name: "legacy", issuer: "Old", algorithm: 4, digits: 1, kind: 2, counter: 0 },
        ]
    }

    #[test]
    fn decodes_a_transfer_link() {
        let m = parse_migration(&build(&sample(), (1, 3))).unwrap();
        assert_eq!(m.batch, (1, 3));
        assert_eq!(m.skipped, 1, "the MD5 account is skipped");
        assert_eq!(m.accounts.len(), 3);
        let a = &m.accounts[0];
        assert_eq!((a.issuer.as_str(), a.name.as_str()), ("Northwind Mail", "alex@northwind.example"));
        assert_eq!(a.token.secret, b"made-up secret 1");
        assert_eq!((a.token.algorithm, a.token.digits, a.token.kind), (Algorithm::Sha1, 6, Kind::Totp { period: 30 }));
        let b = &m.accounts[1];
        assert_eq!((b.issuer.as_str(), b.name.as_str()), ("Contoso VPN", "sam"));
        assert_eq!((b.token.algorithm, b.token.digits), (Algorithm::Sha256, 8));
        let c = &m.accounts[2];
        assert_eq!((c.issuer.as_str(), c.name.as_str()), ("Fabrikam", "kim"));
        assert_eq!((c.token.algorithm, c.token.kind), (Algorithm::Sha512, Kind::Hotp { counter: 300 }));
    }

    #[test]
    fn tolerates_unescaped_and_url_safe_base64() {
        let link = build(&sample()[..2], (0, 1));
        let raw = percent_decode(&link, false);
        assert_eq!(parse_migration(&raw).unwrap().accounts.len(), 2);
        let (head, data) = raw.split_once("data=").unwrap();
        let url_safe = format!("{head}data={}", data.replace('+', "-").replace('/', "_"));
        assert_eq!(parse_migration(&url_safe).unwrap().accounts.len(), 2);
    }

    #[test]
    fn rejects_broken_links() {
        assert_eq!(parse_migration("otpauth://totp/a?secret=AA").unwrap_err(), MigrationError::NotMigration);
        assert_eq!(parse_migration("otpauth-migration://offline").unwrap_err(), MigrationError::BadData);
        assert_eq!(parse_migration("otpauth-migration://offline?data=%%%").unwrap_err(), MigrationError::BadData);
        // A length that runs past the end.
        let truncated = base64::engine::general_purpose::STANDARD.encode([0x0a, 0x40, 0x0a]);
        assert_eq!(
            parse_migration(&format!("otpauth-migration://offline?data={truncated}")).unwrap_err(),
            MigrationError::BadData
        );
        // Empty payload.
        assert_eq!(parse_migration("otpauth-migration://offline?data=").unwrap_err(), MigrationError::BadData);
    }
}

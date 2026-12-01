//! One-time codes: base32 keys, HOTP (RFC 4226), TOTP (RFC 6238) and the
//! `otpauth://` setup links that QR codes carry. Pure functions, no I/O.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Algorithm {
    #[default]
    Sha1,
    Sha256,
    Sha512,
}

impl Algorithm {
    pub const ALL: [Algorithm; 3] = [Algorithm::Sha1, Algorithm::Sha256, Algorithm::Sha512];

    pub fn label(self) -> &'static str {
        match self {
            Algorithm::Sha1 => "SHA-1",
            Algorithm::Sha256 => "SHA-256",
            Algorithm::Sha512 => "SHA-512",
        }
    }

    fn uri_name(self) -> &'static str {
        match self {
            Algorithm::Sha1 => "SHA1",
            Algorithm::Sha256 => "SHA256",
            Algorithm::Sha512 => "SHA512",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Time-based: a new code every `period` seconds.
    Totp { period: u32 },
    /// Counter-based: a new code each time the counter moves on.
    Hotp { counter: u64 },
}

/// Everything needed to make an account's codes. `secret` is the raw key.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Token {
    #[serde(with = "secret_b32")]
    pub secret: Vec<u8>,
    pub algorithm: Algorithm,
    pub digits: u32,
    pub kind: Kind,
}

// A secret never appears in debug output (and so never in a log or panic).
impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Token")
            .field("secret", &"<hidden>")
            .field("algorithm", &self.algorithm)
            .field("digits", &self.digits)
            .field("kind", &self.kind)
            .finish()
    }
}

mod secret_b32 {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&super::base32_encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(d)?;
        super::base32_decode(&text).ok_or_else(|| serde::de::Error::custom("bad base32 secret"))
    }
}

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Decodes a base32 key as people type or paste it: any case, spaces,
/// dashes and padding are ignored. `None` if anything else is in it or it
/// is empty.
pub fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut bits: u64 = 0;
    let mut count = 0u32;
    let mut out = Vec::new();
    let mut any = false;
    let mut padding = false;
    for c in text.chars() {
        if c.is_whitespace() || c == '-' {
            continue;
        }
        if c == '=' {
            padding = true;
            continue;
        }
        if padding {
            // Data after padding is not a key.
            return None;
        }
        let c = c.to_ascii_uppercase();
        let value = ALPHABET.iter().position(|&a| a as char == c)? as u64;
        any = true;
        bits = (bits << 5) | value;
        count += 5;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    (any && !out.is_empty()).then_some(out)
}

/// Base32 without padding, in upper case, as authenticator apps expect.
pub fn base32_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 8 / 5 + 1);
    let mut bits: u32 = 0;
    let mut count = 0u32;
    for &b in bytes {
        bits = (bits << 8) | b as u32;
        count += 8;
        while count >= 5 {
            count -= 5;
            out.push(ALPHABET[((bits >> count) & 31) as usize] as char);
        }
        bits &= (1 << count) - 1;
    }
    if count > 0 {
        out.push(ALPHABET[((bits << (5 - count)) & 31) as usize] as char);
    }
    out
}

fn hmac_digest(algorithm: Algorithm, key: &[u8], message: &[u8]) -> Vec<u8> {
    fn run<M: Mac + hmac::digest::KeyInit>(key: &[u8], message: &[u8]) -> Vec<u8> {
        let mut mac = <M as hmac::digest::KeyInit>::new_from_slice(key).expect("HMAC takes any key length");
        mac.update(message);
        mac.finalize().into_bytes().to_vec()
    }
    match algorithm {
        Algorithm::Sha1 => run::<Hmac<sha1::Sha1>>(key, message),
        Algorithm::Sha256 => run::<Hmac<sha2::Sha256>>(key, message),
        Algorithm::Sha512 => run::<Hmac<sha2::Sha512>>(key, message),
    }
}

/// HOTP (RFC 4226 section 5.3) with dynamic truncation, as a number.
pub fn hotp(secret: &[u8], counter: u64, digits: u32, algorithm: Algorithm) -> u32 {
    let digest = hmac_digest(algorithm, secret, &counter.to_be_bytes());
    let offset = (digest[digest.len() - 1] & 0x0f) as usize;
    let binary = u32::from_be_bytes([digest[offset], digest[offset + 1], digest[offset + 2], digest[offset + 3]])
        & 0x7fff_ffff;
    binary % 10u32.pow(digits.clamp(1, 9))
}

/// TOTP (RFC 6238) for the Unix time `unix`.
pub fn totp(secret: &[u8], unix: u64, period: u32, digits: u32, algorithm: Algorithm) -> u32 {
    hotp(secret, unix / period.max(1) as u64, digits, algorithm)
}

/// The code as text, zero-padded to its length.
pub fn format_code(code: u32, digits: u32) -> String {
    format!("{code:0width$}", width = digits as usize)
}

/// The code split for reading aloud: "123 456", "1234 5678".
pub fn group_code(code: &str) -> String {
    let half = code.len().div_ceil(2);
    if code.len() < 6 {
        return code.to_owned();
    }
    format!("{} {}", &code[..half], &code[half..])
}

impl Token {
    /// The current code as text. HOTP shows the code for the stored counter.
    pub fn code_at(&self, unix: u64) -> String {
        let n = match self.kind {
            Kind::Totp { period } => totp(&self.secret, unix, period, self.digits, self.algorithm),
            Kind::Hotp { counter } => hotp(&self.secret, counter, self.digits, self.algorithm),
        };
        format_code(n, self.digits)
    }

    /// Seconds left before a TOTP code changes, and the period.
    pub fn remaining(&self, unix_f: f64) -> Option<(f64, u32)> {
        match self.kind {
            Kind::Totp { period } => {
                let p = period.max(1) as f64;
                Some((p - unix_f.rem_euclid(p), period))
            }
            Kind::Hotp { .. } => None,
        }
    }
}

/// An account as a setup link or QR code describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub issuer: String,
    pub name: String,
    pub token: Token,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    NotOtpauth,
    UnknownType,
    MissingSecret,
    BadSecret,
    BadParameter(&'static str),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::NotOtpauth => f.write_str(crate::i18n::t().not_otpauth),
            ParseError::UnknownType => f.write_str(crate::i18n::t().unknown_type),
            ParseError::MissingSecret => f.write_str(crate::i18n::t().missing_secret),
            ParseError::BadSecret => f.write_str(crate::i18n::t().bad_secret),
            ParseError::BadParameter(p) => f.write_str(match *p {
                "algorithm" => crate::i18n::t().bad_algorithm,
                "number of digits" => crate::i18n::t().bad_digits,
                "period" => crate::i18n::t().bad_period,
                _ => crate::i18n::t().bad_counter,
            }),
        }
    }
}

/// Decodes %XX escapes (and '+' as space in query values).
pub fn percent_decode(text: &str, plus_is_space: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            b'+' if plus_is_space => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Escapes everything but unreserved characters.
pub fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Splits a URI's query into decoded key/value pairs.
pub fn query_pairs(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (percent_decode(k, true).to_ascii_lowercase(), percent_decode(v, true))
        })
        .collect()
}

/// Parses `otpauth://totp/Issuer:name?secret=...&issuer=...` (Key Uri
/// Format). Missing parameters take the usual defaults: SHA-1, 6 digits,
/// 30 seconds.
pub fn parse_otpauth(uri: &str) -> Result<Parsed, ParseError> {
    let uri = uri.trim();
    let rest = strip_prefix_ignore_case(uri, "otpauth://").ok_or(ParseError::NotOtpauth)?;
    let (kind_text, rest) = rest.split_once('/').ok_or(ParseError::NotOtpauth)?;
    let (label, query) = rest.split_once('?').unwrap_or((rest, ""));
    let label = percent_decode(label, false);
    let (label_issuer, name) = match label.split_once(':') {
        Some((i, n)) => (i.trim().to_owned(), n.trim().to_owned()),
        None => (String::new(), label.trim().to_owned()),
    };

    let mut secret = None;
    let mut issuer = None;
    let mut algorithm = Algorithm::Sha1;
    let mut digits = 6;
    let mut period = 30;
    let mut counter = None;
    for (key, value) in query_pairs(query) {
        match key.as_str() {
            "secret" => secret = Some(base32_decode(&value).ok_or(ParseError::BadSecret)?),
            "issuer" => issuer = Some(value.trim().to_owned()),
            "algorithm" => {
                algorithm = match value.to_ascii_uppercase().replace('-', "").as_str() {
                    "SHA1" => Algorithm::Sha1,
                    "SHA256" => Algorithm::Sha256,
                    "SHA512" => Algorithm::Sha512,
                    _ => return Err(ParseError::BadParameter("algorithm")),
                }
            }
            "digits" => {
                digits = value.parse().map_err(|_| ParseError::BadParameter("number of digits"))?;
                if !(6..=8).contains(&digits) {
                    return Err(ParseError::BadParameter("number of digits"));
                }
            }
            "period" => {
                period = value.parse().map_err(|_| ParseError::BadParameter("period"))?;
                if !(1..=3600).contains(&period) {
                    return Err(ParseError::BadParameter("period"));
                }
            }
            "counter" => counter = Some(value.parse().map_err(|_| ParseError::BadParameter("counter"))?),
            _ => {}
        }
    }
    let kind = match kind_text.to_ascii_lowercase().as_str() {
        "totp" => Kind::Totp { period },
        "hotp" => Kind::Hotp { counter: counter.unwrap_or(0) },
        _ => return Err(ParseError::UnknownType),
    };
    let secret = secret.ok_or(ParseError::MissingSecret)?;
    Ok(Parsed {
        issuer: issuer.filter(|i| !i.is_empty()).unwrap_or(label_issuer),
        name,
        token: Token { secret, algorithm, digits, kind },
    })
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &text[prefix.len()..])
}

/// The setup link for an account, to show it as a QR code for a phone.
pub fn build_otpauth(issuer: &str, name: &str, token: &Token) -> String {
    let label = if issuer.is_empty() {
        percent_encode(name)
    } else {
        format!("{}:{}", percent_encode(issuer), percent_encode(name))
    };
    let (kind, extra) = match token.kind {
        Kind::Totp { period } => ("totp", format!("&period={period}")),
        Kind::Hotp { counter } => ("hotp", format!("&counter={counter}")),
    };
    let mut uri = format!(
        "otpauth://{kind}/{label}?secret={}&algorithm={}&digits={}{extra}",
        base32_encode(&token.secret),
        token.algorithm.uri_name(),
        token.digits
    );
    if !issuer.is_empty() {
        uri.push_str(&format!("&issuer={}", percent_encode(issuer)));
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::*;

    const RFC_KEY_20: &[u8] = b"12345678901234567890";
    const RFC_KEY_32: &[u8] = b"12345678901234567890123456789012";
    const RFC_KEY_64: &[u8] = b"1234567890123456789012345678901234567890123456789012345678901234";

    /// RFC 4226 appendix D.
    #[test]
    fn hotp_matches_rfc_4226_vectors() {
        let expected = [
            755224, 287082, 359152, 969429, 338314, 254676, 287922, 162583, 399871, 520489,
        ];
        for (counter, want) in expected.iter().enumerate() {
            assert_eq!(hotp(RFC_KEY_20, counter as u64, 6, Algorithm::Sha1), *want, "counter {counter}");
        }
    }

    /// RFC 6238 appendix B, all three hashes, 8 digits, 30 s.
    #[test]
    fn totp_matches_rfc_6238_vectors() {
        let cases: [(u64, u32, u32, u32); 6] = [
            (59, 94287082, 46119246, 90693936),
            (1111111109, 7081804, 68084774, 25091201),
            (1111111111, 14050471, 67062674, 99943326),
            (1234567890, 89005924, 91819424, 93441116),
            (2000000000, 69279037, 90698825, 38618901),
            (20000000000, 65353130, 77737706, 47863826),
        ];
        for (time, sha1, sha256, sha512) in cases {
            assert_eq!(totp(RFC_KEY_20, time, 30, 8, Algorithm::Sha1), sha1, "SHA1 at {time}");
            assert_eq!(totp(RFC_KEY_32, time, 30, 8, Algorithm::Sha256), sha256, "SHA256 at {time}");
            assert_eq!(totp(RFC_KEY_64, time, 30, 8, Algorithm::Sha512), sha512, "SHA512 at {time}");
        }
        let token = Token {
            secret: RFC_KEY_20.to_vec(),
            algorithm: Algorithm::Sha1,
            digits: 8,
            kind: Kind::Totp { period: 30 },
        };
        assert_eq!(token.code_at(1111111109), "07081804");
    }

    #[test]
    fn sixty_second_period_and_six_digits() {
        // Same counter for the whole minute, and the six-digit code is the
        // last six digits of the eight-digit one.
        let a = totp(RFC_KEY_20, 60, 60, 6, Algorithm::Sha1);
        let b = totp(RFC_KEY_20, 119, 60, 6, Algorithm::Sha1);
        assert_eq!(a, b);
        assert_eq!(a, hotp(RFC_KEY_20, 1, 6, Algorithm::Sha1));
        assert_eq!(totp(RFC_KEY_20, 59, 30, 6, Algorithm::Sha1), 94287082 % 1_000_000);
    }

    #[test]
    fn remaining_seconds_count_down_within_the_period() {
        let token = Token { secret: vec![1], algorithm: Algorithm::Sha1, digits: 6, kind: Kind::Totp { period: 30 } };
        assert_eq!(token.remaining(60.0), Some((30.0, 30)));
        assert_eq!(token.remaining(89.5), Some((0.5, 30)));
        let hotp = Token { kind: Kind::Hotp { counter: 3 }, ..token };
        assert_eq!(hotp.remaining(60.0), None);
    }

    #[test]
    fn base32_round_trips_and_tolerates_how_people_type_keys() {
        assert_eq!(base32_encode(b"12345678901234567890"), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap(), b"12345678901234567890");
        // Lower case, spaces, dashes.
        assert_eq!(base32_decode("gezd gnbv-gy3t qojq").unwrap(), b"1234567890");
        // RFC 4648 vectors, with and without padding.
        for (plain, enc) in [("f", "MY"), ("fo", "MZXQ"), ("foo", "MZXW6"), ("foob", "MZXW6YQ"), ("fooba", "MZXW6YTB"), ("foobar", "MZXW6YTBOI")] {
            assert_eq!(base32_encode(plain.as_bytes()), enc);
            assert_eq!(base32_decode(enc).unwrap(), plain.as_bytes(), "{enc}");
            let padded = format!("{enc}{}", "=".repeat((8 - enc.len() % 8) % 8));
            assert_eq!(base32_decode(&padded).unwrap(), plain.as_bytes(), "{padded}");
        }
        // Not base32.
        for bad in ["", "   ", "====", "ABC1", "AB!C", "MZXW6=YTB", "A"] {
            assert_eq!(base32_decode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn parses_a_full_otpauth_uri() {
        let p = parse_otpauth(
            "otpauth://totp/Northwind%20Mail:alex%40northwind.example?secret=JBSWY3DPEHPK3PXP&issuer=Northwind%20Mail&algorithm=SHA256&digits=8&period=60",
        )
        .unwrap();
        assert_eq!(p.issuer, "Northwind Mail");
        assert_eq!(p.name, "alex@northwind.example");
        assert_eq!(p.token.algorithm, Algorithm::Sha256);
        assert_eq!(p.token.digits, 8);
        assert_eq!(p.token.kind, Kind::Totp { period: 60 });
        assert_eq!(p.token.secret, base32_decode("JBSWY3DPEHPK3PXP").unwrap());
    }

    #[test]
    fn otpauth_defaults_and_label_forms() {
        let p = parse_otpauth("OTPAUTH://TOTP/alex?secret=jbswy3dpehpk3pxp").unwrap();
        assert_eq!((p.issuer.as_str(), p.name.as_str()), ("", "alex"));
        assert_eq!(p.token.algorithm, Algorithm::Sha1);
        assert_eq!(p.token.digits, 6);
        assert_eq!(p.token.kind, Kind::Totp { period: 30 });
        // Issuer only in the label.
        let p = parse_otpauth("otpauth://totp/Contoso%20VPN:%20sam?secret=JBSWY3DPEHPK3PXP").unwrap();
        assert_eq!((p.issuer.as_str(), p.name.as_str()), ("Contoso VPN", "sam"));
        // The issuer parameter wins over the label.
        let p = parse_otpauth("otpauth://totp/Old:sam?secret=JBSWY3DPEHPK3PXP&issuer=New").unwrap();
        assert_eq!(p.issuer, "New");
        let p = parse_otpauth("otpauth://hotp/Fabrikam:kim?secret=JBSWY3DPEHPK3PXP&counter=42").unwrap();
        assert_eq!(p.token.kind, Kind::Hotp { counter: 42 });
    }

    #[test]
    fn rejects_bad_otpauth_uris() {
        assert_eq!(parse_otpauth("https://example.com"), Err(ParseError::NotOtpauth));
        assert_eq!(parse_otpauth("otpauth://totp/a"), Err(ParseError::MissingSecret));
        assert_eq!(parse_otpauth("otpauth://totp/a?secret=!!"), Err(ParseError::BadSecret));
        assert_eq!(parse_otpauth("otpauth://motp/a?secret=JBSWY3DP"), Err(ParseError::UnknownType));
        assert!(parse_otpauth("otpauth://totp/a?secret=JBSWY3DP&digits=12").is_err());
        assert!(parse_otpauth("otpauth://totp/a?secret=JBSWY3DP&period=0").is_err());
        assert!(parse_otpauth("otpauth://totp/a?secret=JBSWY3DP&algorithm=MD5").is_err());
    }

    #[test]
    fn built_uri_parses_back_to_the_same_account() {
        let token = Token {
            secret: b"made-up key 0123".to_vec(),
            algorithm: Algorithm::Sha512,
            digits: 8,
            kind: Kind::Totp { period: 60 },
        };
        let uri = build_otpauth("Contoso VPN & Co", "sam@contoso.example", &token);
        let p = parse_otpauth(&uri).unwrap();
        assert_eq!(p.issuer, "Contoso VPN & Co");
        assert_eq!(p.name, "sam@contoso.example");
        assert_eq!(p.token, token);
        let hotp = Token { kind: Kind::Hotp { counter: 9 }, ..token };
        assert_eq!(parse_otpauth(&build_otpauth("", "kim", &hotp)).unwrap().token, hotp);
    }

    #[test]
    fn percent_decoding_keeps_broken_escapes() {
        assert_eq!(percent_decode("a%20b%2", false), "a b%2");
        assert_eq!(percent_decode("a+b", true), "a b");
        assert_eq!(percent_decode("a+b", false), "a+b");
        assert_eq!(percent_decode("%E2%82%AC", false), "\u{20ac}");
    }

    #[test]
    fn codes_group_for_reading() {
        assert_eq!(group_code("123456"), "123 456");
        assert_eq!(group_code("12345678"), "1234 5678");
        assert_eq!(group_code("1234567"), "1234 567");
    }

    #[test]
    fn debug_output_hides_the_secret() {
        let token = Token { secret: b"topsecret".to_vec(), algorithm: Algorithm::Sha1, digits: 6, kind: Kind::Totp { period: 30 } };
        let text = format!("{token:?}");
        assert!(!text.contains("topsecret") && !text.contains(&base32_encode(b"topsecret")));
    }
}

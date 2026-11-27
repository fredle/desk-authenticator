//! Turning what was scanned or typed into accounts: QR code texts (setup
//! links and transfer codes) and the "Enter a setup key" form.

use crate::migration::{is_migration, parse_migration};
use crate::otp::{Algorithm, Kind, Parsed, Token, base32_decode, parse_otpauth};

/// What a set of QR code texts held.
#[derive(Debug, Default)]
pub struct Found {
    pub accounts: Vec<Parsed>,
    /// Transfer-code parts seen, as (index, size), 0-based.
    pub batches: Vec<(u32, u32)>,
    /// Accounts in transfer codes that this app cannot use.
    pub skipped: usize,
    /// QR codes that were not about sign-in codes at all.
    pub other_codes: usize,
    /// Sign-in QR codes that could not be read, with why.
    pub errors: Vec<String>,
}

impl Found {
    /// A one-line note about a multi-part transfer, if there is one.
    pub fn batch_note(&self) -> Option<String> {
        let (index, size) = *self.batches.iter().max_by_key(|b| b.1)?;
        (size > 1).then(|| {
            format!(
                "This is part {} of {} of the transfer. Add these, then scan the other parts.",
                index + 1,
                size
            )
        })
    }
}

pub fn from_qr_texts(texts: &[String]) -> Found {
    let mut found = Found::default();
    for text in texts {
        let t = text.trim();
        if is_migration(t) {
            match parse_migration(t) {
                Ok(m) => {
                    found.batches.push(m.batch);
                    found.skipped += m.skipped;
                    found.accounts.extend(m.accounts);
                }
                Err(e) => found.errors.push(e.to_string()),
            }
        } else if t.to_ascii_lowercase().starts_with("otpauth://") {
            match parse_otpauth(t) {
                Ok(p) => found.accounts.push(p),
                Err(e) => found.errors.push(e.to_string()),
            }
        } else {
            found.other_codes += 1;
        }
    }
    found
}

/// The "Enter a setup key" form.
#[derive(Clone, Debug)]
pub struct ManualForm {
    pub issuer: String,
    pub name: String,
    pub key: String,
    pub counter_based: bool,
    pub algorithm: Algorithm,
    pub eight_digits: bool,
    pub period_60: bool,
}

impl Default for ManualForm {
    fn default() -> Self {
        Self {
            issuer: String::new(),
            name: String::new(),
            key: String::new(),
            counter_based: false,
            algorithm: Algorithm::Sha1,
            eight_digits: false,
            period_60: false,
        }
    }
}

impl ManualForm {
    /// The account the form describes, or what to fix. A pasted setup link
    /// in the key box is taken as the whole account.
    pub fn account(&self) -> Result<Parsed, String> {
        let key = self.key.trim();
        if key.to_ascii_lowercase().starts_with("otpauth://") {
            let mut p = parse_otpauth(key).map_err(|e| e.to_string())?;
            if !self.issuer.trim().is_empty() {
                p.issuer = self.issuer.trim().to_owned();
            }
            if !self.name.trim().is_empty() {
                p.name = self.name.trim().to_owned();
            }
            return Ok(p);
        }
        if key.is_empty() {
            return Err("Type or paste the setup key the site showed you.".into());
        }
        let secret = base32_decode(key).ok_or_else(|| {
            "That setup key has characters a key cannot have. Keys use the letters A to Z and the digits 2 to 7.".to_owned()
        })?;
        if secret.len() < 5 {
            return Err("That setup key is too short. Check that you copied all of it.".into());
        }
        if self.issuer.trim().is_empty() && self.name.trim().is_empty() {
            return Err("Give the account a name, such as the site and your user name.".into());
        }
        let kind = if self.counter_based {
            Kind::Hotp { counter: 0 }
        } else {
            Kind::Totp { period: if self.period_60 { 60 } else { 30 } }
        };
        Ok(Parsed {
            issuer: self.issuer.trim().to_owned(),
            name: self.name.trim().to_owned(),
            token: Token { secret, algorithm: self.algorithm, digits: if self.eight_digits { 8 } else { 6 }, kind },
        })
    }
}

/// "today", "yesterday", "3 days ago", "never".
pub fn days_ago(then: u64, now: u64) -> String {
    if then == 0 {
        return "never".into();
    }
    match now.saturating_sub(then) / 86_400 {
        0 => "today".into(),
        1 => "yesterday".into(),
        n => format!("{n} days ago"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_scanned_codes_into_accounts_and_others() {
        let transfer = crate::migration::tests::build(
            &[
                crate::migration::tests::Entry { secret: b"made-up secret 1", name: "a", issuer: "A", algorithm: 1, digits: 1, kind: 2, counter: 0 },
                crate::migration::tests::Entry { secret: b"made-up secret 2", name: "b", issuer: "B", algorithm: 1, digits: 1, kind: 2, counter: 0 },
            ],
            (0, 2),
        );
        let texts = vec![
            "https://example.com/menu".to_owned(),
            "otpauth://totp/Contoso:sam?secret=JBSWY3DPEHPK3PXP".to_owned(),
            transfer,
            "otpauth://totp/x".to_owned(),
        ];
        let found = from_qr_texts(&texts);
        assert_eq!(found.accounts.len(), 3);
        assert_eq!(found.other_codes, 1);
        assert_eq!(found.errors.len(), 1);
        assert_eq!(found.batches, vec![(0, 2)]);
        assert!(found.batch_note().unwrap().contains("part 1 of 2"));
        assert!(from_qr_texts(&[]).batch_note().is_none());
    }

    #[test]
    fn manual_form_checks_the_key_and_name() {
        let mut form = ManualForm { issuer: "Northwind Mail".into(), name: "alex".into(), key: "jbsw y3dp ehpk 3pxp".into(), ..Default::default() };
        let p = form.account().unwrap();
        assert_eq!(p.token.secret, base32_decode("JBSWY3DPEHPK3PXP").unwrap());
        assert_eq!((p.token.digits, p.token.kind), (6, Kind::Totp { period: 30 }));

        form.eight_digits = true;
        form.period_60 = true;
        form.algorithm = Algorithm::Sha256;
        let p = form.account().unwrap();
        assert_eq!((p.token.digits, p.token.kind, p.token.algorithm), (8, Kind::Totp { period: 60 }, Algorithm::Sha256));
        form.counter_based = true;
        assert_eq!(form.account().unwrap().token.kind, Kind::Hotp { counter: 0 });

        for (key, issuer, name) in [("", "A", ""), ("not base32!", "A", ""), ("AAAA", "A", ""), ("JBSWY3DPEHPK3PXP", "", " ")] {
            let f = ManualForm { issuer: issuer.into(), name: name.into(), key: key.into(), ..Default::default() };
            assert!(f.account().is_err(), "{key:?}");
        }
    }

    #[test]
    fn a_pasted_setup_link_fills_the_form() {
        let form = ManualForm { key: "otpauth://totp/Contoso%20VPN:sam?secret=JBSWY3DPEHPK3PXP&digits=8".into(), ..Default::default() };
        let p = form.account().unwrap();
        assert_eq!((p.issuer.as_str(), p.name.as_str(), p.token.digits), ("Contoso VPN", "sam", 8));
        let renamed = ManualForm { name: "work".into(), ..form };
        assert_eq!(renamed.account().unwrap().name, "work");
    }

    #[test]
    fn backup_age_reads_naturally() {
        assert_eq!(days_ago(0, 1_000_000), "never");
        assert_eq!(days_ago(1_000_000, 1_000_100), "today");
        assert_eq!(days_ago(1_000_000, 1_000_000 + 86_400 + 5), "yesterday");
        assert_eq!(days_ago(1_000_000, 1_000_000 + 86_400 * 9), "9 days ago");
    }
}

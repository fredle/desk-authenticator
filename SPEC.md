# Authenticator - 2FA Codes for PC

Two-factor sign-in codes on your PC, kept offline and locked with Windows Hello.

## Problem

People need six-digit sign-in codes for work, school and personal accounts and either have no smartphone to hand, do not want work accounts on a personal phone, or are tired of reaching for it. Two Store apps released in 2026 gained 1,661 ratings in 10 months and 764 in 8, and are #23 and #127 on the best-seller chart; both are 80-100 MB downloads.

## Features (1.0)

- TOTP codes (RFC 6238: SHA-1, SHA-256, SHA-512; 6 or 8 digits; 30 or 60 s) and HOTP (RFC 4226), verified against the RFC test vectors in unit tests
- Add an account three ways: scan a QR code that is on screen (capture the monitors and decode with a pure-Rust QR reader), open a picture of a QR code, or type the setup key. Parse otpauth:// URIs and Google Authenticator export QR codes (otpauth-migration://, protobuf) so people can move all their accounts in at once
- Account list with issuer, name, current code in large digits, a countdown ring, and click or Enter to copy; search box; reorder; edit and delete with confirmation; the copied code is cleared from the clipboard after 30 s
- Secrets are encrypted at rest with Windows DPAPI (CryptProtectData, current user) in a file under %LOCALAPPDATA%; nothing is ever sent anywhere
- Optional lock: ask for Windows Hello (UserConsentVerifier) or a PIN when the app opens and after a chosen idle time; codes are hidden while locked
- Encrypted backup: export all accounts to one file protected by a password (Argon2id with XChaCha20-Poly1305 or AES-GCM) and import it on another PC; also show a single account as a QR code to move it to a phone
- Tray icon with close-to-tray, and a global hotkey that opens a small search-and-copy window
- Clear first-run text: what a setup key is, where to find the QR code on a site, and a warning to keep a backup or recovery codes because a lost PC means lost codes
- Free: everything, for any number of accounts, including backup of up to 5 accounts. A one-off unlock removes the backup limit
- Licence module modelled on C:/devel/code/mp3-converter/src/license.rs (read that file): an Ed25519-signed key checked offline, with its own key prefix ATH1. Leave BUY_URL empty in 1.0, so the limits are off and no Buy or licence UI shows until a licence server exists; embed a well-formed placeholder public key marked to be replaced
- No account, no cloud sync, no ads; no network use beyond the update check and the feedback box; download under 15 MB

## Non-goals

- Not a password manager: no passwords stored or filled
- No push approvals or number matching (those need the vendor app); say so plainly so nobody expects push sign-in
- No cloud sync
- No browser extension
- No Google or Microsoft names or logos in the product name or icon

## Evidence of demand

- https://apps.microsoft.com/api/Reco/GetComputedProductsList?listName=TopGrossing&pgNo=1&noItems=50&filteredCategories=AllProducts&mediaType=apps&gl=US&hl=en-US

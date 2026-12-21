# Authenticator - 2FA Codes for PC

Two-factor sign-in codes on your PC, kept offline and locked with Windows Hello.

Sites that use two-step sign-in ask for a six-digit code from an authenticator
app. This app makes those codes on Windows, so you do not have to reach for a
phone, or put work accounts on a personal one.

## What it does

- Time-based (TOTP, RFC 6238) and counter-based (HOTP, RFC 4226) codes, with
  SHA-1, SHA-256 or SHA-512, 6 or 8 digits, 30 or 60 seconds.
- Add accounts by scanning a QR code that is on screen (every monitor is
  checked), by opening or dropping a picture of a QR code, or by typing the
  setup key. `otpauth://` links and the transfer QR codes that phone
  authenticator apps export (`otpauth-migration://`) both work, so a whole
  phone's worth of accounts comes across at once.
- A searchable list with each code in large digits and a countdown ring.
  Click a row, or press Enter, to copy the code. The copy is kept out of
  Windows clipboard history and is cleared after 30 seconds.
- Rename, reorder (row menu, or Alt+Up/Down) and delete with confirmation.
- Optional lock: Windows Hello, with a PIN as the fallback, when the app
  opens and after 1 to 60 minutes unused. Codes are hidden while locked.
- Encrypted backup to one file with a password, to restore on another PC.
  A single account can be shown as a QR code to move it to a phone.
- Closes to the tray; Ctrl+Alt+K (changeable) opens a small search-and-copy
  window from anywhere.

It does not do push approvals or number matching; those only work in the
company's own app. It is not a password manager.

Keyboard: Ctrl+N add, Ctrl+F search, Ctrl+L lock, arrows and Enter to pick
and copy, Esc to go back.

## Install

- Microsoft Store: search for "Authenticator - 2FA Codes for PC".
- GitHub Releases: download `Setup.exe` from the latest release at
  https://github.com/fredle/desk-authenticator/releases. It installs per user
  and needs no administrator rights, and updates itself in the background
  (this can be switched off in the window's footer).

## Where data lives

Everything is in `%LOCALAPPDATA%\DeskAuthenticator`:

- `accounts.dat`: the accounts and their keys, plus the lock PIN's Argon2id
  hash, encrypted with Windows DPAPI for the current Windows user. Only that
  user on that PC can decrypt it. If it cannot be opened (for example after
  copying it to another PC) it is set aside as `accounts-unreadable-*.dat`,
  never overwritten.
- `settings.json`: preferences only (lock timing, tray, hotkey, update
  choice, date of the last backup). No keys.

Backup files (`.authbackup`) are encrypted with Argon2id (64 MiB, 3 passes)
and XChaCha20-Poly1305. Without the password they cannot be opened, and the
password cannot be reset.

A lost or wiped PC means lost codes. Keep a backup, or each site's recovery
codes, somewhere else.

## Privacy

- No account, no telemetry, no analytics, no ads.
- Keys never leave the PC except in a backup file you save yourself, or a QR
  code you choose to show.
- Network use: a check for updates against dl.highbough.org about once a day
  (can be switched off), and a feedback note only if you write one and press
  Send. Nothing about your accounts is ever sent.

## Building

```
cargo build --release
cargo test --release
cargo run --release -- --shots target/shots            # Store screenshots
cargo run --release -- --shots target/shots --theme dark
pwsh -NoProfile -File assets/make-icon.ps1             # redraw the icon
```

Made by Highbough (FBL Consulting Ltd).

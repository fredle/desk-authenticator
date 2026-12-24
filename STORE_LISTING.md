# Store listing - Authenticator - 2FA Codes for PC

## Product name

Authenticator - 2FA Codes for PC

## Short description

Get your six-digit 2FA sign-in codes on your Windows PC, no phone needed. Free. Codes work offline, with an optional Windows Hello lock.

## Description

Authenticator - 2FA Codes for PC gives you the six-digit codes for signing in to your accounts, right on your Windows PC. It is free, and works with sites that let you use an authenticator app. Use it when your phone is in another room or out of battery, or when you would rather not put work accounts on it.

Adding an account takes a few seconds. When a site shows its QR code, choose Add account and Scan the screen: the app finds the code on any monitor. You can also open a screenshot or photo of a QR code, or type the setup key the site gives under it. Moving from a phone? The transfer QR codes that phone authenticator apps export carry all your accounts at once, and the app reads those too.

Your accounts show in one list with each code in large digits and a ring that counts down to the next one. Click an account, or press Enter, and the code is copied. The copy is kept out of Windows clipboard history and cleared after 30 seconds. Search by typing, and rename, reorder or delete accounts from each row's menu.

Turn on the lock and codes stay hidden until you unlock with Windows Hello (face, fingerprint or Windows PIN) or a PIN of your own. It locks again after a time you choose.

Close the window and the app waits in the tray. Press Ctrl+Alt+K anywhere and a small search box opens: type a few letters, press Enter, and the code is on the clipboard.

Everything stays on your PC. Keys are encrypted with your Windows account, and the app never sends them anywhere. Because the codes live only on this PC, the app reminds you to save a backup: one file, encrypted with a password you choose, that restores every account on a new PC. A single account can also be shown as a QR code to move it to a phone.

Available in 14 languages: English, German, French, Spanish, Italian, Portuguese, Dutch, Polish, Turkish, Russian, Japanese, Korean and Chinese (Simplified and Traditional). It follows your Windows display language, or you can pick one in Settings.

What it does not do: push approvals and number matching only work in the company's own app, and this is not a password manager.

No account, no cloud sync, no ads and no telemetry. Codes are made without a connection. The app checks dl.highbough.org for updates about once a day, and you can switch that off.

## Product features

- Time-based (TOTP) and counter-based (HOTP) codes, 6 or 8 digits, 30 or 60 seconds, SHA-1, SHA-256 or SHA-512
- Scan a QR code straight from the screen, on any monitor
- Open or drop a screenshot or photo of a QR code
- Type a setup key, or paste an otpauth:// link
- Reads the transfer QR codes phone authenticator apps export, to move many accounts at once
- Large codes with a countdown ring, in one searchable list
- Click or press Enter to copy; the code is cleared from the clipboard after 30 seconds and kept out of clipboard history
- Rename, reorder and delete accounts, with a confirmation before deleting
- Optional lock with Windows Hello, or a PIN when Hello is not set up
- Locks again after 1, 5, 15 or 60 minutes unused
- Keys encrypted at rest with your Windows account (DPAPI)
- Password-protected backup file to move every account to another PC
- Show one account as a QR code to move it to a phone
- Runs in the tray; a hotkey opens a small search-and-copy window from anywhere
- Light and dark look that follows Windows
- Works offline; no account, no ads, no telemetry
- Installs per user, no administrator rights needed
- Updates itself in the background (can be switched off)

## Search terms

- authenticator for pc
- 2fa
- two factor authentication
- totp
- otp codes
- verification code
- totp for pc

## Category and subcategory

Security (subcategory: none offered). If Security is not available for the listing, use Productivity, subcategory Utilities.

## Privacy

Stored locally in %LOCALAPPDATA%\DeskAuthenticator:
- accounts.dat: your accounts (site name, account name, setup key and code settings) and, if you turn on the lock, a one-way Argon2id hash of your PIN. The file is encrypted with Windows DPAPI so only your Windows account on this PC can read it.
- settings.json: preferences only (lock timing, Windows Hello choice, tray and hotkey, update choice, date of the last backup).

Backup files are written only where you choose, encrypted with your password (Argon2id and XChaCha20-Poly1305).

Network calls: an update check against dl.highbough.org about once a day, which can be switched off with "Automatically update" in the window. Nothing about your accounts or codes is ever sent. No telemetry, analytics, accounts or advertising.

Screen reading: "Scan the screen" captures your monitors once, when you press it, to look for a QR code. The picture stays in memory, is never saved or sent, and is discarded straight after.

Feedback: the "What would make this better?" link lets you send the developer a short note. Only the note, the app's name and version and the platform are sent, to feedback.highbough.org, and only when you press Send. No name, email address or device identifier is sent. Notes are used only to improve the app and are never shared or sold.

## Screenshots

The app writes these itself in screenshot mode (`--shots`); captions are in `store/shots.json`. All accounts and codes shown are made up.

1. Codes: eight accounts with live codes and countdown rings, one just copied.
2. Transfer: six accounts found in a transfer QR code on screen, one already added, ready to add the other five.
3. Locked: the lock screen with "Unlock with Windows Hello" and the PIN fallback.
4. Settings: lock on with Windows Hello, last backup two days ago, tray and the Ctrl+Alt+K quick search hotkey.

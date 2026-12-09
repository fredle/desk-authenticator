//! Small persisted preferences in %LOCALAPPDATA%\DeskAuthenticator\settings.json.
//! Add app-specific fields here, always with `#[serde(default)]` so older
//! settings files keep loading. No secret ever goes here: accounts and the
//! PIN hash live in the DPAPI-encrypted `accounts.dat` (see `vault.rs`).

use serde::{Deserialize, Serialize};

use crate::keys::{DEFAULT_HOTKEY, Hotkey};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    /// Check for updates in the background and install them silently.
    #[serde(default = "default_true")]
    pub auto_update: bool,
    /// Unix seconds of the last background update check, to throttle to once
    /// a day.
    #[serde(default)]
    pub last_update_check: u64,
    /// With the lock on, ask Windows Hello first (the PIN is the fallback).
    #[serde(default = "default_true")]
    pub use_hello: bool,
    /// Lock again after this many minutes without using the app.
    #[serde(default = "default_lock_minutes")]
    pub lock_after_minutes: u32,
    /// Closing the window keeps the app in the tray.
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    /// The quick search hotkey, `None` when switched off.
    #[serde(default = "default_hotkey")]
    pub hotkey: Option<Hotkey>,
    /// Unix seconds of the last encrypted backup, 0 for never.
    #[serde(default)]
    pub last_backup: u64,
    /// Display language; `None` follows Windows.
    #[serde(default)]
    pub language: Option<crate::i18n::Lang>,
    /// "Rate it on the Store" bookkeeping (src/rate.rs). Local only.
    #[serde(default)]
    pub rate: crate::rate::RateState,
}

fn default_true() -> bool {
    true
}

fn default_lock_minutes() -> u32 {
    5
}

fn default_hotkey() -> Option<Hotkey> {
    Some(DEFAULT_HOTKEY)
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_update: true,
            last_update_check: 0,
            use_hello: true,
            lock_after_minutes: default_lock_minutes(),
            close_to_tray: true,
            hotkey: default_hotkey(),
            last_backup: 0,
            language: None,
            rate: Default::default(),
        }
    }
}

pub fn data_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into()))
        .join("DeskAuthenticator")
}

fn settings_path() -> std::path::PathBuf {
    data_dir().join("settings.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(settings: &Settings) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(settings_path(), json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_settings_file_gets_the_new_defaults() {
        let s: Settings = serde_json::from_str(r#"{"auto_update":false,"last_update_check":5}"#).unwrap();
        assert!(!s.auto_update);
        assert!(s.use_hello && s.close_to_tray);
        assert_eq!(s.lock_after_minutes, 5);
        assert_eq!(s.hotkey, Some(DEFAULT_HOTKEY));
        let off: Settings = serde_json::from_str(r#"{"hotkey":null}"#).unwrap();
        assert_eq!(off.hotkey, None);
    }
}

//! The global hotkey: modifiers plus a virtual-key code, its label, and the
//! mapping from the key egui reports when the user picks a new one.

use serde::{Deserialize, Serialize};

pub const MOD_ALT: u32 = 1;
pub const MOD_CONTROL: u32 = 2;
pub const MOD_SHIFT: u32 = 4;
pub const MOD_WIN: u32 = 8;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hotkey {
    pub mods: u32,
    pub vk: u32,
}

/// Ctrl+Alt+K opens the quick search window.
pub const DEFAULT_HOTKEY: Hotkey = Hotkey { mods: MOD_CONTROL | MOD_ALT, vk: 'K' as u32 };

impl Hotkey {
    pub fn label(&self) -> String {
        let mut s = String::new();
        for (bit, name) in [(MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift"), (MOD_WIN, "Win")] {
            if self.mods & bit != 0 {
                s.push_str(name);
                s.push('+');
            }
        }
        s.push_str(&key_name(self.vk));
        s
    }

    /// A bare letter or digit as a global hotkey would stop that key working
    /// everywhere, so those need Ctrl, Alt or Win. Function keys are fine.
    pub fn is_acceptable(&self) -> bool {
        (0x70..=0x87).contains(&self.vk) || self.mods & (MOD_CONTROL | MOD_ALT | MOD_WIN) != 0
    }
}

pub fn key_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(String::from).unwrap_or_default(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x20 => "Space".into(),
        _ => format!("Key 0x{vk:02X}"),
    }
}

/// The virtual-key code for a key egui reports, for the keys a hotkey may
/// use: letters, digits, F1-F24 and Space.
pub fn vk_from_key_name(name: &str) -> Option<u32> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && (c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return Some(c as u32);
    }
    if name == "Space" {
        return Some(0x20);
    }
    let n: u32 = name.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&n).then_some(0x6F + n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_list_modifiers_in_a_fixed_order() {
        assert_eq!(DEFAULT_HOTKEY.label(), "Ctrl+Alt+K");
        assert_eq!(Hotkey { mods: MOD_SHIFT | MOD_WIN, vk: 0x7B }.label(), "Shift+Win+F12");
        assert_eq!(Hotkey { mods: MOD_CONTROL, vk: '7' as u32 }.label(), "Ctrl+7");
    }

    #[test]
    fn bare_typing_keys_are_rejected() {
        assert!(DEFAULT_HOTKEY.is_acceptable());
        assert!(Hotkey { mods: 0, vk: 0x7A }.is_acceptable());
        assert!(!Hotkey { mods: 0, vk: 'A' as u32 }.is_acceptable());
        assert!(!Hotkey { mods: MOD_SHIFT, vk: 'A' as u32 }.is_acceptable());
    }

    #[test]
    fn egui_key_names_map_to_virtual_keys() {
        assert_eq!(vk_from_key_name("K"), Some('K' as u32));
        assert_eq!(vk_from_key_name("7"), Some('7' as u32));
        assert_eq!(vk_from_key_name("F1"), Some(0x70));
        assert_eq!(vk_from_key_name("F24"), Some(0x87));
        assert_eq!(vk_from_key_name("Space"), Some(0x20));
        for other in ["F25", "F0", "Enter", "a", "Escape", ""] {
            assert_eq!(vk_from_key_name(other), None, "{other}");
        }
        for vk in [0x41, 0x5A, 0x30, 0x70, 0x87, 0x20] {
            assert_eq!(vk_from_key_name(&key_name(vk)), Some(vk));
        }
    }
}

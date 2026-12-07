//! What a key event from the low-level keyboard hook means for Klavko.
//!
//! Pure logic over virtual-key codes and scan codes; tested on every OS.

use klavko_core::Key;

use crate::hotkeys::Modifier;
use crate::scancodes::key_for_scan;

/// Virtual-key codes used here (values from WinUser.h).
pub mod codes {
    pub const BACK: u32 = 0x08;
    pub const TAB: u32 = 0x09;
    pub const RETURN: u32 = 0x0D;
    pub const SHIFT: u32 = 0x10;
    pub const CONTROL: u32 = 0x11;
    pub const MENU: u32 = 0x12;
    pub const CAPITAL: u32 = 0x14;
    pub const SPACE: u32 = 0x20;
    pub const LWIN: u32 = 0x5B;
    pub const RWIN: u32 = 0x5C;
    pub const NUMLOCK: u32 = 0x90;
    pub const SCROLL: u32 = 0x91;
    pub const LSHIFT: u32 = 0xA0;
    pub const RSHIFT: u32 = 0xA1;
    pub const LCONTROL: u32 = 0xA2;
    pub const RCONTROL: u32 = 0xA3;
    pub const LMENU: u32 = 0xA4;
    pub const RMENU: u32 = 0xA5;
    /// Unicode characters sent with `KEYEVENTF_UNICODE`.
    pub const PACKET: u32 = 0xE7;
}

/// How Klavko treats a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyClass {
    /// Shift, Ctrl, Alt or Win: goes to the hotkey matcher.
    Modifier(Modifier),
    /// A character key (letters, digits, punctuation).
    Char(Key),
    /// Space, Tab or Enter: ends a word with this character.
    Boundary(char),
    Backspace,
    /// Does not affect typing: Caps Lock, Num Lock, media keys, volume.
    Ignore,
    /// Anything else (arrows, Home, Delete, Esc, F-keys, numpad): forget the word.
    Reset,
}

/// Classifies a key. `extended` is `LLKHF_EXTENDED`: the numpad `/` and Enter,
/// arrows etc. share scan codes with other keys and are told apart by it.
pub fn classify(vk: u32, scan: u32, extended: bool) -> KeyClass {
    use codes::*;
    match vk {
        SHIFT | LSHIFT | RSHIFT => KeyClass::Modifier(Modifier::Shift),
        CONTROL | LCONTROL | RCONTROL => KeyClass::Modifier(Modifier::Ctrl),
        MENU | LMENU | RMENU => KeyClass::Modifier(Modifier::Alt),
        LWIN | RWIN => KeyClass::Modifier(Modifier::Win),
        BACK => KeyClass::Backspace,
        SPACE => KeyClass::Boundary(' '),
        TAB => KeyClass::Boundary('\t'),
        RETURN => KeyClass::Boundary('\n'),
        CAPITAL | NUMLOCK | SCROLL | PACKET => KeyClass::Ignore,
        // Browser, volume and media keys.
        0xA6..=0xB7 => KeyClass::Ignore,
        _ => match (extended, key_for_scan(scan)) {
            (false, Some(key)) => KeyClass::Char(key),
            _ => KeyClass::Reset,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::codes::*;
    use super::*;

    #[test]
    fn classification() {
        assert_eq!(classify(0x51, 0x10, false), KeyClass::Char(Key::KeyQ)); // Q
        assert_eq!(classify(0xDE, 0x28, false), KeyClass::Char(Key::Quote));
        assert_eq!(
            classify(LSHIFT, 0x2A, false),
            KeyClass::Modifier(Modifier::Shift)
        );
        assert_eq!(
            classify(RMENU, 0x38, true),
            KeyClass::Modifier(Modifier::Alt)
        );
        assert_eq!(classify(SPACE, 0x39, false), KeyClass::Boundary(' '));
        assert_eq!(
            classify(RETURN, 0x1C, true),
            KeyClass::Boundary('\n'),
            "numpad Enter"
        );
        assert_eq!(classify(BACK, 0x0E, false), KeyClass::Backspace);
        assert_eq!(classify(CAPITAL, 0x3A, false), KeyClass::Ignore);
        assert_eq!(classify(0x25, 0x4B, true), KeyClass::Reset, "Left arrow");
        assert_eq!(
            classify(0x6F, 0x35, true),
            KeyClass::Reset,
            "numpad / shares Slash's scan code"
        );
        assert_eq!(classify(0x70, 0x3B, false), KeyClass::Reset, "F1");
        assert_eq!(classify(0xAF, 0, false), KeyClass::Ignore, "volume up");
    }
}

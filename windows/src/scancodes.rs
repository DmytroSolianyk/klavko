//! Windows scan codes (set 1, as in `KBDLLHOOKSTRUCT::scanCode`) ↔ physical keys.

use klavko_core::Key;

/// Character keys: scan code → key. The same on every Windows layout.
const SCAN_CODES: [(u32, Key); 48] = [
    (0x29, Key::Backquote),
    (0x02, Key::Digit1),
    (0x03, Key::Digit2),
    (0x04, Key::Digit3),
    (0x05, Key::Digit4),
    (0x06, Key::Digit5),
    (0x07, Key::Digit6),
    (0x08, Key::Digit7),
    (0x09, Key::Digit8),
    (0x0A, Key::Digit9),
    (0x0B, Key::Digit0),
    (0x0C, Key::Minus),
    (0x0D, Key::Equal),
    (0x10, Key::KeyQ),
    (0x11, Key::KeyW),
    (0x12, Key::KeyE),
    (0x13, Key::KeyR),
    (0x14, Key::KeyT),
    (0x15, Key::KeyY),
    (0x16, Key::KeyU),
    (0x17, Key::KeyI),
    (0x18, Key::KeyO),
    (0x19, Key::KeyP),
    (0x1A, Key::BracketLeft),
    (0x1B, Key::BracketRight),
    (0x2B, Key::Backslash),
    (0x1E, Key::KeyA),
    (0x1F, Key::KeyS),
    (0x20, Key::KeyD),
    (0x21, Key::KeyF),
    (0x22, Key::KeyG),
    (0x23, Key::KeyH),
    (0x24, Key::KeyJ),
    (0x25, Key::KeyK),
    (0x26, Key::KeyL),
    (0x27, Key::Semicolon),
    (0x28, Key::Quote),
    (0x2C, Key::KeyZ),
    (0x2D, Key::KeyX),
    (0x2E, Key::KeyC),
    (0x2F, Key::KeyV),
    (0x30, Key::KeyB),
    (0x31, Key::KeyN),
    (0x32, Key::KeyM),
    (0x33, Key::Comma),
    (0x34, Key::Period),
    (0x35, Key::Slash),
    (0x56, Key::IntlBackslash),
];

/// The character key with this scan code. Extended keys (`LLKHF_EXTENDED`,
/// e.g. the numpad `/`) share scan codes with character keys, so callers
/// must not pass them here.
pub fn key_for_scan(scan: u32) -> Option<Key> {
    SCAN_CODES.iter().find(|(s, _)| *s == scan).map(|(_, k)| *k)
}

/// The scan code of a character key.
pub fn scan_for_key(key: Key) -> u32 {
    SCAN_CODES
        .iter()
        .find(|(_, k)| *k == key)
        .map(|(s, _)| *s)
        .expect("every character key has a scan code")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_round_trips() {
        for &key in Key::ALL {
            assert_eq!(key_for_scan(scan_for_key(key)), Some(key), "{key:?}");
        }
        assert_eq!(key_for_scan(0x10), Some(Key::KeyQ));
        assert_eq!(key_for_scan(0x39), None, "Space is not a character key");
    }

    #[test]
    fn scan_codes_are_unique() {
        let mut seen: Vec<u32> = SCAN_CODES.iter().map(|(s, _)| *s).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), SCAN_CODES.len());
    }
}

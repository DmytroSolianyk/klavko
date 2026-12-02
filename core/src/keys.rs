//! Physical key positions, independent of the active layout.
//!
//! Names follow the W3C UI Events `KeyboardEvent.code` values: a key is named
//! after what it produces on a US QWERTY keyboard. The OS shells map their
//! native key codes (macOS virtual key codes, Windows scan codes) to these.

/// A physical key that produces a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    Backquote,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Digit0,
    Minus,
    Equal,
    KeyQ,
    KeyW,
    KeyE,
    KeyR,
    KeyT,
    KeyY,
    KeyU,
    KeyI,
    KeyO,
    KeyP,
    BracketLeft,
    BracketRight,
    Backslash,
    KeyA,
    KeyS,
    KeyD,
    KeyF,
    KeyG,
    KeyH,
    KeyJ,
    KeyK,
    KeyL,
    Semicolon,
    Quote,
    KeyZ,
    KeyX,
    KeyC,
    KeyV,
    KeyB,
    KeyN,
    KeyM,
    Comma,
    Period,
    Slash,
    /// Extra key between left Shift and Z on ISO keyboards.
    IntlBackslash,
}

/// The 47 character keys of an ANSI keyboard, row by row, left to right.
/// Built-in layout tables are written in this order.
pub const ANSI_KEYS: [Key; 47] = {
    use Key::*;
    [
        Backquote,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
        Digit0,
        Minus,
        Equal,
        KeyQ,
        KeyW,
        KeyE,
        KeyR,
        KeyT,
        KeyY,
        KeyU,
        KeyI,
        KeyO,
        KeyP,
        BracketLeft,
        BracketRight,
        Backslash,
        KeyA,
        KeyS,
        KeyD,
        KeyF,
        KeyG,
        KeyH,
        KeyJ,
        KeyK,
        KeyL,
        Semicolon,
        Quote,
        KeyZ,
        KeyX,
        KeyC,
        KeyV,
        KeyB,
        KeyN,
        KeyM,
        Comma,
        Period,
        Slash,
    ]
};

/// A key together with the Shift state: one character-producing keystroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stroke {
    pub key: Key,
    pub shift: bool,
}

impl Stroke {
    pub const fn new(key: Key, shift: bool) -> Self {
        Self { key, shift }
    }
}

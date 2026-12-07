//! Physical key positions, independent of the active layout.
//!
//! Names follow the W3C UI Events `KeyboardEvent.code` values: a key is named
//! after what it produces on a US QWERTY keyboard. The OS shells map their
//! native key codes (macOS virtual key codes, Windows scan codes) to these,
//! and pass them across the FFI as strings (`"KeyQ"`, `"BracketLeft"`, …).

macro_rules! keys {
    ($($key:ident),* $(,)?) => {
        /// A physical key that produces a character.
        /// `IntlBackslash` is the extra key between left Shift and Z on ISO keyboards.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Key {
            $($key),*
        }

        impl Key {
            /// Every key, in keyboard order.
            pub const ALL: &'static [Key] = &[$(Key::$key),*];

            /// The W3C `KeyboardEvent.code` name, e.g. `"KeyQ"`.
            pub fn code(self) -> &'static str {
                match self {
                    $(Key::$key => stringify!($key)),*
                }
            }

            /// Parses a W3C `KeyboardEvent.code` name.
            pub fn from_code(code: &str) -> Option<Key> {
                match code {
                    $(stringify!($key) => Some(Key::$key),)*
                    _ => None,
                }
            }
        }
    };
}

keys!(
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
    IntlBackslash,
);

/// The 47 character keys of an ANSI keyboard, row by row, left to right.
/// Built-in layout tables are written in this order.
pub const ANSI_KEYS: [Key; 47] = {
    let mut keys = [Key::Backquote; 47];
    let mut i = 0;
    while i < 47 {
        keys[i] = Key::ALL[i];
        i += 1;
    }
    keys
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip() {
        for &key in Key::ALL {
            assert_eq!(Key::from_code(key.code()), Some(key));
        }
        assert_eq!(Key::from_code("KeyQ"), Some(Key::KeyQ));
        assert_eq!(Key::from_code("Space"), None);
        assert_eq!(ANSI_KEYS[46], Key::Slash);
        assert_eq!(Key::ALL.len(), 48);
    }
}

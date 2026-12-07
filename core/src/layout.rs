//! Keyboard layouts: which character each keystroke produces.
//!
//! At runtime the OS shells build layouts from the system (so every variant,
//! e.g. "Ukrainian" vs "Ukrainian – PC", is exact). The built-in tables below
//! are defaults used for tests and as a fallback.

use std::collections::HashMap;

use crate::keys::{Key, Stroke, ANSI_KEYS};

/// Language a layout types in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Uk,
    Ru,
}

/// A keyboard layout: keystroke ↔ character tables.
#[derive(Debug, Clone)]
pub struct Layout {
    id: String,
    lang: Lang,
    to_char: HashMap<Stroke, char>,
    to_stroke: HashMap<char, Stroke>,
}

impl Layout {
    /// Builds a layout from `(key, unshifted, shifted)` entries.
    /// If a character is produced by several keystrokes, the first one wins.
    pub fn from_entries(
        id: impl Into<String>,
        lang: Lang,
        entries: impl IntoIterator<Item = (Key, char, char)>,
    ) -> Self {
        let mut to_char = HashMap::new();
        let mut to_stroke = HashMap::new();
        for (key, normal, shifted) in entries {
            for (shift, ch) in [(false, normal), (true, shifted)] {
                let stroke = Stroke::new(key, shift);
                to_char.insert(stroke, ch);
                to_stroke.entry(ch).or_insert(stroke);
            }
        }
        Self {
            id: id.into(),
            lang,
            to_char,
            to_stroke,
        }
    }

    /// Builds a layout from rows written in [`ANSI_KEYS`] order.
    fn from_ansi_rows(id: &str, lang: Lang, normal: &str, shifted: &str) -> Self {
        let normal: Vec<char> = normal.chars().collect();
        let shifted: Vec<char> = shifted.chars().collect();
        assert_eq!(normal.len(), ANSI_KEYS.len(), "{id}: unshifted row");
        assert_eq!(shifted.len(), ANSI_KEYS.len(), "{id}: shifted row");
        let entries = ANSI_KEYS
            .iter()
            .zip(normal.into_iter().zip(shifted))
            .map(|(&k, (n, s))| (k, n, s));
        Self::from_entries(id, lang, entries)
    }

    /// US QWERTY.
    pub fn us() -> Self {
        Self::from_ansi_rows(
            "us",
            Lang::En,
            "`1234567890-=qwertyuiop[]\\asdfghjkl;'zxcvbnm,./",
            "~!@#$%^&*()_+QWERTYUIOP{}|ASDFGHJKL:\"ZXCVBNM<>?",
        )
    }

    /// Ukrainian (PC / "Enhanced"): ґ on the backslash key, apostrophe on backquote.
    pub fn ukrainian() -> Self {
        Self::from_ansi_rows(
            "uk",
            Lang::Uk,
            "'1234567890-=йцукенгшщзхїґфівапролджєячсмитьбю.",
            "₴!\"№;%:?*()_+ЙЦУКЕНГШЩЗХЇҐФІВАПРОЛДЖЄЯЧСМИТЬБЮ,",
        )
    }

    /// Russian (PC).
    pub fn russian() -> Self {
        Self::from_ansi_rows(
            "ru",
            Lang::Ru,
            "ё1234567890-=йцукенгшщзхъ\\фывапролджэячсмитьбю.",
            "Ё!\"№;%:?*()_+ЙЦУКЕНГШЩЗХЪ/ФЫВАПРОЛДЖЭЯЧСМИТЬБЮ,",
        )
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// Character produced by a keystroke, if any.
    pub fn char_for(&self, stroke: Stroke) -> Option<char> {
        self.to_char.get(&stroke).copied()
    }

    /// Keystroke that produces a character, if any.
    pub fn stroke_for(&self, ch: char) -> Option<Stroke> {
        self.to_stroke.get(&ch).copied()
    }

    /// The layout as `(key, unshifted, shifted)` entries, for keys that
    /// produce a character both with and without Shift.
    pub fn entries(&self) -> Vec<(Key, char, char)> {
        Key::ALL
            .iter()
            .filter_map(|&k| {
                let normal = self.char_for(Stroke::new(k, false))?;
                let shifted = self.char_for(Stroke::new(k, true))?;
                Some((k, normal, shifted))
            })
            .collect()
    }

    /// Built-in layout by id: `"us"`, `"uk"` or `"ru"`.
    pub fn builtin(id: &str) -> Option<Self> {
        match id {
            "us" => Some(Self::us()),
            "uk" => Some(Self::ukrainian()),
            "ru" => Some(Self::russian()),
            _ => None,
        }
    }

    /// Whether this layout can type `ch`.
    pub fn has_char(&self, ch: char) -> bool {
        self.to_stroke.contains_key(&ch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_tables_are_complete() {
        for layout in [Layout::us(), Layout::ukrainian(), Layout::russian()] {
            for key in ANSI_KEYS {
                for shift in [false, true] {
                    assert!(
                        layout.char_for(Stroke::new(key, shift)).is_some(),
                        "{} {key:?} shift={shift}",
                        layout.id()
                    );
                }
            }
        }
    }

    #[test]
    fn lookups_both_ways() {
        let uk = Layout::ukrainian();
        let g = Stroke::new(Key::KeyU, false);
        assert_eq!(uk.char_for(g), Some('г'));
        assert_eq!(uk.stroke_for('г'), Some(g));
        assert_eq!(uk.stroke_for('Ґ'), Some(Stroke::new(Key::Backslash, true)));
        assert_eq!(uk.char_for(Stroke::new(Key::IntlBackslash, false)), None);
        assert!(!uk.has_char('q'));
    }

    #[test]
    fn entries_rebuild_the_same_layout() {
        let us = Layout::us();
        let copy = Layout::from_entries("copy", Lang::En, us.entries());
        assert_eq!(us.entries().len(), 47);
        for &(key, n, s) in &us.entries() {
            assert_eq!(copy.char_for(Stroke::new(key, false)), Some(n));
            assert_eq!(copy.char_for(Stroke::new(key, true)), Some(s));
        }
        assert!(Layout::builtin("uk").is_some());
        assert!(Layout::builtin("de").is_none());
    }
}

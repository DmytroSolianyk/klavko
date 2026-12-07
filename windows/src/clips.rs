//! Clipboard history and the clipboard menu (Ctrl+Alt+V). Pure logic: the shell
//! listens to the clipboard, shows the menu and pastes what is chosen.
//!
//! The history lives in memory only and is lost when Klavko quits (PRIVACY.md).

use klavko_core::{auto_transliterate, Engine};

/// Recently copied texts, newest first.
#[derive(Debug, Default, Clone)]
pub struct History {
    items: Vec<String>,
}

impl History {
    pub const LIMIT: usize = 20;

    pub fn items(&self) -> &[String] {
        &self.items
    }

    pub fn get(&self, index: usize) -> Option<&str> {
        self.items.get(index).map(String::as_str)
    }

    /// Records a copied text. Blank texts are ignored; a text already in the
    /// history moves to the top. Returns whether it was recorded.
    pub fn push(&mut self, text: &str) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        self.items.retain(|t| t != text);
        self.items.insert(0, text.to_owned());
        self.items.truncate(Self::LIMIT);
        true
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

/// A one-line title for a menu item: whitespace runs become single spaces and
/// long texts are cut to `length` characters with `…`.
pub fn title(text: &str, length: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > length {
        line.chars().take(length).collect::<String>() + "…"
    } else {
        line
    }
}

/// The `&` shortcut letter or digit of a menu title, uppercased.
pub fn mnemonic(title: &str) -> Option<char> {
    let mut chars = title.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => continue,
                Some(m) => return Some(m.to_ascii_uppercase()),
                None => return None,
            }
        }
    }
    None
}

/// What the user picked in the clipboard menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Paste a history item (index, newest first).
    Item(usize),
    Plain,
    FixedLayout,
    Transliterated,
    Clear,
}

/// Menu ids of history items start here.
const ITEM_BASE: usize = 100;

impl Choice {
    /// Menu command id (never 0, which means "nothing chosen").
    pub fn id(self) -> usize {
        match self {
            Choice::Plain => 1,
            Choice::FixedLayout => 2,
            Choice::Transliterated => 3,
            Choice::Clear => 4,
            Choice::Item(i) => ITEM_BASE + i,
        }
    }

    pub fn from_id(id: usize) -> Option<Self> {
        Some(match id {
            1 => Choice::Plain,
            2 => Choice::FixedLayout,
            3 => Choice::Transliterated,
            4 => Choice::Clear,
            i if i >= ITEM_BASE => Choice::Item(i - ITEM_BASE),
            _ => return None,
        })
    }
}

/// A line of a popup menu. Titles use Windows menu syntax: `&` marks the
/// keyboard shortcut, `&&` is a literal ampersand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item {
        id: usize,
        title: String,
        enabled: bool,
    },
    Separator,
}

impl Entry {
    fn item(choice: Choice, title: &str, enabled: bool) -> Self {
        Entry::Item {
            id: choice.id(),
            title: title.to_owned(),
            enabled,
        }
    }

    fn note(title: &str) -> Self {
        Entry::Item {
            id: 0,
            title: title.to_owned(),
            enabled: false,
        }
    }
}

/// A history item's menu title: `&1 text` … `&0 text`, then no shortcut.
pub fn item_title(index: usize, text: &str) -> String {
    let text = title(text, 60).replace('&', "&&");
    if index < 10 {
        format!("&{} {text}", (index + 1) % 10)
    } else {
        format!("    {text}")
    }
}

/// The clipboard menu, as on macOS: history (when kept), then ways to paste
/// what is on the clipboard now (`current`), then Clear History.
pub fn menu(
    history: &History,
    recording: bool,
    current: Option<&str>,
    engine: &Engine,
) -> Vec<Entry> {
    let mut entries = Vec::new();
    if !recording {
        entries.push(Entry::note("Clipboard history is off"));
    } else if history.items.is_empty() {
        entries.push(Entry::note("Nothing copied yet"));
    }
    for (i, text) in history.items.iter().enumerate() {
        entries.push(Entry::item(Choice::Item(i), &item_title(i, text), true));
    }
    entries.push(Entry::Separator);
    let fixed = current.and_then(|t| engine.convert_selection(t)).is_some();
    entries.push(Entry::item(
        Choice::Plain,
        "Paste as &Plain Text",
        current.is_some(),
    ));
    entries.push(Entry::item(
        Choice::FixedLayout,
        "Paste with Fixed &Layout",
        fixed,
    ));
    entries.push(Entry::item(
        Choice::Transliterated,
        "Paste &Transliterated",
        current.is_some(),
    ));
    if !history.items.is_empty() {
        entries.push(Entry::Separator);
        entries.push(Entry::item(Choice::Clear, "&Clear History", true));
    }
    entries
}

/// Text to paste for a menu choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paste {
    pub text: String,
    /// Switch to this layout after pasting.
    pub layout: Option<String>,
    /// Put the previous clipboard back afterwards. A history item stays on the
    /// clipboard, as if copied again; the paste options leave it untouched.
    pub restore: bool,
}

/// What to paste for `choice`; `None` for Clear History or when there is nothing.
pub fn paste(
    choice: Choice,
    history: &History,
    current: Option<&str>,
    engine: &Engine,
) -> Option<Paste> {
    let (text, layout, restore) = match choice {
        Choice::Item(i) => (history.get(i)?.to_owned(), None, false),
        Choice::Plain => (current?.to_owned(), None, true),
        Choice::FixedLayout => {
            let (text, id) = engine.convert_selection(current?)?;
            (text, Some(id), true)
        }
        Choice::Transliterated => (auto_transliterate(current?), None, true),
        Choice::Clear => return None,
    };
    Some(Paste {
        text,
        layout,
        restore,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use klavko_core::{Layout, Settings};

    fn engine() -> Engine {
        let settings = Settings {
            pairs: vec![("us".into(), "uk".into())],
            ..Settings::default()
        };
        Engine::new(vec![Layout::us(), Layout::ukrainian()], settings)
    }

    #[test]
    fn history_keeps_newest_first_without_duplicates() {
        let mut h = History::default();
        assert!(h.push("a"));
        assert!(h.push("b"));
        assert!(h.push("a"));
        assert_eq!(h.items(), ["a", "b"]);
        assert!(!h.push("  \n\t"), "blank");
        assert!(!h.push(""));
        assert_eq!(h.items().len(), 2);
        for i in 0..30 {
            h.push(&i.to_string());
        }
        assert_eq!(h.items().len(), History::LIMIT);
        assert_eq!(h.get(0), Some("29"));
        assert_eq!(h.get(19), Some("10"));
        h.clear();
        assert!(h.items().is_empty());
    }

    #[test]
    fn titles() {
        assert_eq!(title("  hello \n\t world ", 60), "hello world");
        assert_eq!(title("абвгд", 3), "абв…");
        assert_eq!(title("abc", 3), "abc");
        assert_eq!(item_title(0, "Tom & Jerry"), "&1 Tom && Jerry");
        assert_eq!(item_title(9, "x"), "&0 x");
        assert_eq!(item_title(10, "x"), "    x");
        assert_eq!(mnemonic("Paste &Transliterated"), Some('T'));
        assert_eq!(mnemonic("&1 Tom && Jerry"), Some('1'));
        assert_eq!(mnemonic("Tom && Jerry"), None);
        assert_eq!(mnemonic("x&"), None);
    }

    #[test]
    fn choice_ids_round_trip() {
        for c in [
            Choice::Plain,
            Choice::FixedLayout,
            Choice::Transliterated,
            Choice::Clear,
            Choice::Item(0),
            Choice::Item(19),
        ] {
            assert_eq!(Choice::from_id(c.id()), Some(c));
            assert_ne!(c.id(), 0);
        }
        assert_eq!(Choice::from_id(0), None);
        assert_eq!(Choice::from_id(50), None);
    }

    fn titles_of(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                Entry::Item { title, enabled, .. } => {
                    format!("{title}{}", if *enabled { "" } else { " (off)" })
                }
                Entry::Separator => "-".into(),
            })
            .collect()
    }

    #[test]
    fn menu_lists_history_and_paste_options() {
        let e = engine();
        let mut h = History::default();
        assert_eq!(
            titles_of(&menu(&h, true, None, &e)),
            [
                "Nothing copied yet (off)",
                "-",
                "Paste as &Plain Text (off)",
                "Paste with Fixed &Layout (off)",
                "Paste &Transliterated (off)",
            ]
        );
        assert_eq!(
            titles_of(&menu(&h, false, Some("x"), &e))[0],
            "Clipboard history is off (off)"
        );
        h.push("one");
        h.push("Ghbdsn");
        assert_eq!(
            titles_of(&menu(&h, true, Some("Ghbdsn"), &e)),
            [
                "&1 Ghbdsn",
                "&2 one",
                "-",
                "Paste as &Plain Text",
                "Paste with Fixed &Layout",
                "Paste &Transliterated",
                "-",
                "&Clear History",
            ]
        );
        // Nothing to fix in plain digits.
        assert_eq!(
            titles_of(&menu(&h, true, Some("123"), &e))[4],
            "Paste with Fixed &Layout (off)"
        );
    }

    #[test]
    fn what_to_paste() {
        let e = engine();
        let mut h = History::default();
        h.push("old");
        assert_eq!(
            paste(Choice::Item(0), &h, None, &e),
            Some(Paste {
                text: "old".into(),
                layout: None,
                restore: false
            })
        );
        assert_eq!(paste(Choice::Item(1), &h, None, &e), None);
        let fixed = paste(Choice::FixedLayout, &h, Some("Ghbdsn"), &e).unwrap();
        assert_eq!(fixed.text, "Привіт");
        assert_eq!(fixed.layout.as_deref(), Some("uk"));
        assert!(fixed.restore);
        assert_eq!(
            paste(Choice::Transliterated, &h, Some("Київ"), &e)
                .unwrap()
                .text,
            "Kyiv"
        );
        assert_eq!(paste(Choice::Plain, &h, Some("x"), &e).unwrap().text, "x");
        assert_eq!(paste(Choice::Plain, &h, None, &e), None);
        assert_eq!(paste(Choice::Clear, &h, Some("x"), &e), None);
    }
}

//! What the settings window does with the config: pure logic, so it is tested
//! on every OS. The window (`win/settings.rs`) only shows it and passes clicks on.

use klavko_core::Lang;

use crate::clips::title;
use crate::config::{Config, SensitivityLevel};
use crate::hotkeys::Hotkey;

pub const SENSITIVITIES: [(SensitivityLevel, &str); 3] = [
    (SensitivityLevel::Cautious, "Cautious"),
    (SensitivityLevel::Normal, "Normal"),
    (SensitivityLevel::Eager, "Eager"),
];

pub fn sensitivity_index(level: SensitivityLevel) -> usize {
    SENSITIVITIES
        .iter()
        .position(|(l, _)| *l == level)
        .unwrap_or(1)
}

pub fn sensitivity_hint(level: SensitivityLevel) -> &'static str {
    match level {
        SensitivityLevel::Cautious => "Only words found in the dictionary. Fewest mistakes.",
        SensitivityLevel::Normal => "Dictionary words and clear cases. Recommended.",
        SensitivityLevel::Eager => "Fixes more unknown words, and errs a little more often.",
    }
}

/// Choices for "learn exceptions": index = number of undos (0 = never).
pub fn learn_choices() -> Vec<String> {
    (0..=5)
        .map(|n| match n {
            0 => "Never".to_string(),
            1 => "After 1 undo".to_string(),
            n => format!("After {n} undos"),
        })
        .collect()
}

/// Text on a hotkey button.
pub fn hotkey_label(hotkey: &Hotkey, recording: bool) -> String {
    if recording {
        return "Press keys…".into();
    }
    match hotkey.display() {
        s if s.is_empty() => "None".into(),
        s => s,
    }
}

/// A layout's name in the window: `English (04090409)`.
pub fn layout_name(lang: Lang, id: &str) -> String {
    let name = match lang {
        Lang::En => "English",
        Lang::Uk => "Ukrainian",
        Lang::Ru => "Russian",
    };
    format!("{name} ({id})")
}

/// Adds a word to the exceptions (trimmed, lower case). Returns whether it changed.
pub fn add_exception(c: &mut Config, word: &str) -> bool {
    let word = word.trim().to_lowercase();
    if word.is_empty() || c.exceptions.contains(&word) {
        return false;
    }
    c.exceptions.push(word);
    true
}

/// Exceptions in the order the window lists them.
pub fn sorted_exceptions(c: &Config) -> Vec<String> {
    let mut words = c.exceptions.clone();
    words.sort();
    words
}

/// Adds an app by its `.exe` name (a path is cut to the file name).
pub fn add_app(c: &mut Config, app: &str) -> bool {
    let app = app.trim().trim_matches('"');
    let app = app.rsplit(['\\', '/']).next().unwrap_or(app).trim();
    if app.is_empty() || c.excluded_apps.iter().any(|a| a.eq_ignore_ascii_case(app)) {
        return false;
    }
    c.excluded_apps.push(app.to_string());
    true
}

/// Adds or replaces a snippet; `false` if a field is empty. Windows edit boxes use `\r\n`; snippets keep `\n`.
pub fn set_snippet(c: &mut Config, abbreviation: &str, text: &str) -> bool {
    let abbreviation = abbreviation.trim();
    let text = text.replace("\r\n", "\n");
    if abbreviation.is_empty() || text.is_empty() {
        return false;
    }
    c.snippets.insert(abbreviation.to_string(), text);
    true
}

/// A snippet as a list line: `;kl  →  Klavko`.
pub fn snippet_line(abbreviation: &str, text: &str) -> String {
    format!("{abbreviation}  →  {}", title(text, 50))
}

/// Snippet text for an edit box (`\r\n` line breaks).
pub fn snippet_for_edit(text: &str) -> String {
    text.replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkeys::Modifier;

    #[test]
    fn labels() {
        assert_eq!(sensitivity_index(SensitivityLevel::Eager), 2);
        assert_eq!(
            SENSITIVITIES[sensitivity_index(SensitivityLevel::Normal)].1,
            "Normal"
        );
        let learn = learn_choices();
        assert_eq!(learn.len(), 6);
        assert_eq!(learn[0], "Never");
        assert_eq!(learn[1], "After 1 undo");
        assert_eq!(learn[2], "After 2 undos");
        assert_eq!(hotkey_label(&Hotkey::None, false), "None");
        assert_eq!(
            hotkey_label(&Hotkey::double_tap(Modifier::Shift), false),
            "Shift Shift"
        );
        assert_eq!(hotkey_label(&Hotkey::None, true), "Press keys…");
        assert_eq!(layout_name(Lang::Uk, "f0a80422"), "Ukrainian (f0a80422)");
    }

    #[test]
    fn exceptions_and_apps() {
        let mut c = Config::default();
        assert!(add_exception(&mut c, "  Ghbdsn "));
        assert!(!add_exception(&mut c, "ghbdsn"), "duplicate");
        assert!(!add_exception(&mut c, "   "));
        assert!(add_exception(&mut c, "abc"));
        assert_eq!(sorted_exceptions(&c), ["abc", "ghbdsn"]);

        assert!(add_app(&mut c, r#""C:\Program Files\KeePass\KeePass.exe""#));
        assert!(!add_app(&mut c, "keepass.EXE"), "duplicate, any case");
        assert!(!add_app(&mut c, " "));
        assert!(add_app(&mut c, "game.exe"));
        assert_eq!(c.excluded_apps, ["KeePass.exe", "game.exe"]);
    }

    #[test]
    fn snippets() {
        let mut c = Config::default();
        assert!(set_snippet(&mut c, " ;sig ", "Best,\r\nKlavko"));
        assert_eq!(c.snippets[";sig"], "Best,\nKlavko");
        assert!(set_snippet(&mut c, ";sig", "Bye"), "replaced");
        assert_eq!(c.snippets[";sig"], "Bye");
        assert!(!set_snippet(&mut c, "", "x"));
        assert!(!set_snippet(&mut c, ";x", ""));
        assert_eq!(snippet_line(";a", "one\ntwo"), ";a  →  one two");
        assert_eq!(snippet_for_edit("a\nb"), "a\r\nb");
    }
}

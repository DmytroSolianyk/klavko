//! Hotkeys that work on the selected text: what they do with it.
//! Pure logic; the shell copies the selection, calls these and pastes the result.

use klavko_core::{auto_transliterate, change_case, cycle_case, CaseMode, Engine};

use crate::hotkeys::HotkeyAction;

/// What to paste instead of the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub text: String,
    /// Switch to this layout after pasting.
    pub layout: Option<String>,
}

/// Works on the selection: replaces it or opens a web page with it.
pub fn uses_selection(action: HotkeyAction) -> bool {
    !matches!(
        action,
        HotkeyAction::ConvertLastWord | HotkeyAction::Clipboard
    )
}

/// The replacement for `text`, or `None` if the action does not replace text
/// or nothing would change. `engine` is used for layout conversion only.
pub fn transform(action: HotkeyAction, text: &str, engine: &Engine) -> Option<Replacement> {
    let (new, layout) = match action {
        HotkeyAction::ConvertSelection => {
            let (t, id) = engine.convert_selection(text)?;
            (t, Some(id))
        }
        HotkeyAction::CycleCase => (cycle_case(text), None),
        HotkeyAction::InvertCase => (change_case(text, CaseMode::Invert), None),
        HotkeyAction::Transliterate => (auto_transliterate(text), None),
        _ => return None,
    };
    (new != text).then_some(Replacement { text: new, layout })
}

/// The page to open for a web hotkey. Klavko itself sends nothing: the browser
/// opens the page, and only when the user presses the hotkey.
pub fn web_url(action: HotkeyAction, text: &str) -> Option<String> {
    let text: String = text.trim().chars().take(1000).collect();
    if text.is_empty() {
        return None;
    }
    match action {
        HotkeyAction::SearchWeb => {
            Some(format!("https://www.google.com/search?q={}", encode(&text)))
        }
        HotkeyAction::Translate => {
            // Cyrillic text is translated to English, anything else to Ukrainian.
            let cyrillic = text.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c));
            let to = if cyrillic { "en" } else { "uk" };
            Some(format!(
                "https://translate.google.com/?sl=auto&tl={to}&text={}&op=translate",
                encode(&text)
            ))
        }
        _ => None,
    }
}

/// Percent-encodes everything except unreserved characters (RFC 3986).
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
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
    fn transforms() {
        let e = engine();
        let r = transform(HotkeyAction::ConvertSelection, "Ghbdsn cdsn", &e).unwrap();
        assert_eq!(r.text, "Привіт світ");
        assert_eq!(r.layout.as_deref(), Some("uk"));
        assert_eq!(
            transform(HotkeyAction::CycleCase, "привіт світ", &e)
                .unwrap()
                .text,
            "Привіт Світ"
        );
        assert_eq!(
            transform(HotkeyAction::InvertCase, "пРИВІТ", &e)
                .unwrap()
                .text,
            "Привіт"
        );
        assert_eq!(
            transform(HotkeyAction::Transliterate, "Київ", &e)
                .unwrap()
                .text,
            "Kyiv"
        );
        assert_eq!(
            transform(HotkeyAction::InvertCase, "123", &e),
            None,
            "unchanged"
        );
        assert_eq!(transform(HotkeyAction::SearchWeb, "x", &e), None);
    }

    #[test]
    fn urls() {
        assert_eq!(
            web_url(HotkeyAction::SearchWeb, " a+b & c ").unwrap(),
            "https://www.google.com/search?q=a%2Bb%20%26%20c"
        );
        let t = web_url(HotkeyAction::Translate, "кіт").unwrap();
        assert!(t.contains("tl=en&text=%D0%BA%D1%96%D1%82&"), "{t}");
        assert!(web_url(HotkeyAction::Translate, "cat")
            .unwrap()
            .contains("tl=uk"));
        assert_eq!(web_url(HotkeyAction::SearchWeb, "   "), None);
        assert_eq!(web_url(HotkeyAction::CycleCase, "x"), None);
        let long = "a".repeat(5000);
        assert_eq!(
            web_url(HotkeyAction::SearchWeb, &long).unwrap().len(),
            32 + 1000
        );
    }

    #[test]
    fn which_actions_use_the_selection() {
        assert!(uses_selection(HotkeyAction::Translate));
        assert!(!uses_selection(HotkeyAction::Clipboard));
    }
}

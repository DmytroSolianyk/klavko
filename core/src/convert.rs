//! Re-typing text as if the same keys had been pressed in another layout.

use crate::layout::Layout;

/// Converts `text` typed in layout `from` into what the same keystrokes give
/// in layout `to`. Characters `from` cannot type (spaces, emoji, …) and
/// keystrokes `to` has no character for are kept unchanged.
///
/// `convert("ghbdsn", us, uk)` → `"привіт"`.
pub fn convert(text: &str, from: &Layout, to: &Layout) -> String {
    text.chars()
        .map(|ch| {
            from.stroke_for(ch)
                .and_then(|stroke| to.char_for(stroke))
                .unwrap_or(ch)
        })
        .collect()
}

fn letter_scores(text: &str, layouts: &[&Layout]) -> Vec<usize> {
    layouts
        .iter()
        .map(|l| {
            text.chars()
                .filter(|c| c.is_alphabetic() && l.has_char(*c))
                .count()
        })
        .collect()
}

/// Guesses which of `layouts` the text was typed in: the one that can type
/// the most of its letters. Returns `None` for a tie or if no letter matches.
pub fn detect_source(text: &str, layouts: &[&Layout]) -> Option<usize> {
    let scores = letter_scores(text, layouts);
    let best = *scores.iter().max()?;
    if best == 0 || scores.iter().filter(|&&s| s == best).count() > 1 {
        return None;
    }
    scores.iter().position(|&s| s == best)
}

/// Like [`detect_source`], but a tie goes to the layout listed first.
pub fn best_source(text: &str, layouts: &[&Layout]) -> Option<usize> {
    let scores = letter_scores(text, layouts);
    let best = *scores.iter().max()?;
    (best > 0).then(|| scores.iter().position(|&s| s == best))?
}

/// Converts between the two layouts of a pair in whichever direction fits:
/// Latin text goes to `b`, Cyrillic text typed in `b` goes back to `a`.
/// This is what "fix the selected text" does. Unrecognised text is returned as is.
pub fn toggle(text: &str, a: &Layout, b: &Layout) -> String {
    match detect_source(text, &[a, b]) {
        Some(0) => convert(text, a, b),
        Some(_) => convert(text, b, a),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layouts() -> (Layout, Layout, Layout) {
        (Layout::us(), Layout::ukrainian(), Layout::russian())
    }

    #[test]
    fn latin_to_cyrillic() {
        let (us, uk, ru) = layouts();
        assert_eq!(convert("ghbdsn", &us, &uk), "привіт");
        assert_eq!(convert("ghbdtn", &us, &ru), "привет");
        assert_eq!(convert("Ghbdsn", &us, &uk), "Привіт");
        assert_eq!(convert("{ss", &us, &uk), "Хіі");
        assert_eq!(convert("ujdjhbnb vjdf", &us, &uk), "говорити мова");
        assert_eq!(convert("rhfof/", &us, &uk), "краща.");
    }

    #[test]
    fn ukrainian_specific_letters() {
        let (us, uk, _) = layouts();
        assert_eq!(convert("']\\s", &us, &uk), "єїґі");
        assert_eq!(convert("\"}|S", &us, &uk), "ЄЇҐІ");
        assert_eq!(convert("`", &us, &uk), "'");
    }

    #[test]
    fn cyrillic_to_latin() {
        let (us, uk, ru) = layouts();
        assert_eq!(convert("руддщ", &uk, &us), "hello");
        assert_eq!(convert("Руддщ цщкдв", &ru, &us), "Hello world");
        assert_eq!(convert("пщщпду.сщь", &uk, &us), "google/com");
    }

    #[test]
    fn ukrainian_russian() {
        let (_, uk, ru) = layouts();
        // Same keys, different letters: і↔ы, ї↔ъ, є↔э.
        assert_eq!(convert("ыщъ", &ru, &uk), "іщї");
        assert_eq!(convert("Ыта", &ru, &uk), "Іта");
        assert_eq!(convert("Єва", &uk, &ru), "Эва");
    }

    #[test]
    fn keeps_untypable_characters() {
        let (us, uk, _) = layouts();
        assert_eq!(convert("ghb 🙂 dsn\t", &us, &uk), "при 🙂 віт\t");
        assert_eq!(convert("123", &us, &uk), "123");
    }

    #[test]
    fn round_trip() {
        let (us, uk, _) = layouts();
        let typed = "Ghbdsn, zr cghfdb? Lj pecnhs~";
        assert_eq!(convert(&convert(typed, &us, &uk), &uk, &us), typed);
    }

    #[test]
    fn detects_source() {
        let (us, uk, ru) = layouts();
        assert_eq!(detect_source("ghbdsn", &[&us, &uk]), Some(0));
        assert_eq!(detect_source("руддщ", &[&us, &uk]), Some(1));
        assert_eq!(detect_source("123 !!", &[&us, &uk]), None);
        // All these letters exist in both Cyrillic layouts: a tie.
        assert_eq!(detect_source("привет", &[&uk, &ru]), None);
        assert_eq!(detect_source("привіт", &[&uk, &ru]), Some(0));
        assert_eq!(best_source("привет", &[&ru, &uk]), Some(0));
        assert_eq!(best_source("привет", &[&uk, &ru]), Some(0));
        assert_eq!(best_source("123", &[&uk, &ru]), None);
    }

    #[test]
    fn toggles_in_the_right_direction() {
        let (us, uk, _) = layouts();
        assert_eq!(toggle("ghbdsn", &us, &uk), "привіт");
        assert_eq!(toggle("руддщ", &us, &uk), "hello");
        assert_eq!(toggle("42", &us, &uk), "42");
    }
}

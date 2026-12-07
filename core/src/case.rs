//! Letter case: changing the case of a selection and fixing typical
//! Caps Lock / Shift slips in a single word.

/// How to change the case of a piece of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseMode {
    /// `ПРИВІТ СВІТ`
    Upper,
    /// `привіт світ`
    Lower,
    /// `Привіт Світ`
    Title,
    /// `Привіт світ. Як справи?`
    Sentence,
    /// `пРИВІТ` ↔ `Привіт`
    Invert,
}

/// Apostrophes that may appear inside a word (`п'ять`, `don't`).
pub(crate) fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’' | 'ʼ')
}

/// A letter, not counting the modifier apostrophe `ʼ` (Unicode treats it as a letter).
pub(crate) fn is_letter(c: char) -> bool {
    c.is_alphabetic() && !is_apostrophe(c)
}

/// Changes the case of `text`.
pub fn change_case(text: &str, mode: CaseMode) -> String {
    match mode {
        CaseMode::Upper => text.to_uppercase(),
        CaseMode::Lower => text.to_lowercase(),
        CaseMode::Invert => text.chars().map(swap_case).collect(),
        CaseMode::Title => title_case(text),
        CaseMode::Sentence => sentence_case(text),
    }
}

fn swap_case(c: char) -> String {
    if c.is_uppercase() {
        c.to_lowercase().collect()
    } else if c.is_lowercase() {
        c.to_uppercase().collect()
    } else {
        c.to_string()
    }
}

fn title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev: Option<char> = None;
    for c in text.chars() {
        let in_word = prev.is_some_and(|p| p.is_alphanumeric() || is_apostrophe(p));
        if in_word {
            out.extend(c.to_lowercase());
        } else {
            out.extend(c.to_uppercase());
        }
        prev = Some(c);
    }
    out
}

fn sentence_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut capitalize = true;
    for c in text.chars() {
        if c.is_alphabetic() {
            if capitalize {
                out.extend(c.to_uppercase());
                capitalize = false;
            } else {
                out.extend(c.to_lowercase());
            }
        } else {
            if matches!(c, '.' | '!' | '?' | '…') {
                capitalize = true;
            }
            out.push(c);
        }
    }
    out
}

/// The next mode of the "change case" hotkey: `lower` → `Title` → `UPPER` → `lower`.
/// Any other mix (`Привіт світ`) goes to `UPPER`.
pub fn next_case(text: &str) -> CaseMode {
    if text == change_case(text, CaseMode::Upper) {
        CaseMode::Lower
    } else if text == change_case(text, CaseMode::Lower) {
        CaseMode::Title
    } else {
        CaseMode::Upper
    }
}

/// Applies [`next_case`]: what one press of the "change case" hotkey does.
pub fn cycle_case(text: &str) -> String {
    change_case(text, next_case(text))
}

/// Fixes a word typed with Caps Lock on by mistake: `пРИВІТ` → `Привіт`.
/// The word must start with a lowercase letter followed by at least two
/// letters that are all uppercase. Returns `None` if nothing to fix.
pub fn fix_inverted_caps(word: &str) -> Option<String> {
    let letters: Vec<char> = word.chars().filter(|&c| is_letter(c)).collect();
    let (first, rest) = letters.split_first()?;
    if rest.len() < 2 || !first.is_lowercase() || !rest.iter().all(|c| c.is_uppercase()) {
        return None;
    }
    Some(change_case(word, CaseMode::Invert))
}

/// Fixes Shift held too long: `ПРивіт` → `Привіт`.
/// The word must start with two uppercase letters followed only by lowercase
/// letters. Plural abbreviations (`IDs`, `PCs`) stay as they are.
/// Returns `None` if nothing to fix.
pub fn fix_two_initial_caps(word: &str) -> Option<String> {
    let letters: Vec<char> = word.chars().filter(|&c| is_letter(c)).collect();
    if letters.len() < 3
        || letters[2..] == ['s']
        || !letters[0].is_uppercase()
        || !letters[1].is_uppercase()
        || !letters[2..].iter().all(|c| c.is_lowercase())
    {
        return None;
    }
    let mut seen_letters = 0;
    Some(
        word.chars()
            .map(|c| {
                if is_letter(c) {
                    seen_letters += 1;
                    if seen_letters == 2 {
                        return c.to_lowercase().collect();
                    }
                }
                c.to_string()
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_cycle() {
        assert_eq!(cycle_case("привіт світ"), "Привіт Світ");
        assert_eq!(cycle_case("Привіт Світ"), "ПРИВІТ СВІТ");
        assert_eq!(cycle_case("ПРИВІТ СВІТ"), "привіт світ");
        assert_eq!(cycle_case("Привіт світ"), "ПРИВІТ СВІТ");
        assert_eq!(cycle_case("don't stop"), "Don't Stop");
        assert_eq!(cycle_case("123"), "123");
    }

    #[test]
    fn modes() {
        let t = "привіт, СВІТ! як справи? п'ять ґав. don't stop";
        assert_eq!(
            change_case(t, CaseMode::Upper),
            "ПРИВІТ, СВІТ! ЯК СПРАВИ? П'ЯТЬ ҐАВ. DON'T STOP"
        );
        assert_eq!(
            change_case(t, CaseMode::Lower),
            "привіт, світ! як справи? п'ять ґав. don't stop"
        );
        assert_eq!(
            change_case(t, CaseMode::Title),
            "Привіт, Світ! Як Справи? П'ять Ґав. Don't Stop"
        );
        assert_eq!(
            change_case(t, CaseMode::Sentence),
            "Привіт, світ! Як справи? П'ять ґав. Don't stop"
        );
        assert_eq!(
            change_case(t, CaseMode::Invert),
            "ПРИВІТ, світ! ЯК СПРАВИ? П'ЯТЬ ҐАВ. DON'T STOP"
        );
        assert_eq!(change_case("", CaseMode::Title), "");
    }

    #[test]
    fn inverted_caps() {
        assert_eq!(fix_inverted_caps("пРИВІТ").as_deref(), Some("Привіт"));
        assert_eq!(fix_inverted_caps("hELLO,").as_deref(), Some("Hello,"));
        assert_eq!(fix_inverted_caps("пʼЯТЬ").as_deref(), Some("Пʼять"));
        assert_eq!(fix_inverted_caps("Привіт"), None);
        assert_eq!(fix_inverted_caps("iPhone"), None);
        assert_eq!(fix_inverted_caps("eBAY"), Some("Ebay".into()));
        assert_eq!(fix_inverted_caps("iD"), None);
        assert_eq!(fix_inverted_caps("123"), None);
    }

    #[test]
    fn two_initial_caps() {
        assert_eq!(fix_two_initial_caps("ПРивіт").as_deref(), Some("Привіт"));
        assert_eq!(fix_two_initial_caps("THe").as_deref(), Some("The"));
        assert_eq!(fix_two_initial_caps("HEllo!").as_deref(), Some("Hello!"));
        assert_eq!(fix_two_initial_caps("IDs"), None);
        assert_eq!(fix_two_initial_caps("USA"), None);
        assert_eq!(fix_two_initial_caps("Привіт"), None);
        assert_eq!(fix_two_initial_caps("SQLite"), None);
    }
}

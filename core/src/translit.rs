//! Transliteration between Cyrillic and Latin.
//!
//! - Ukrainian → Latin: official national standard (Cabinet of Ministers
//!   resolution No. 55, 2010), the one used in passports and on road signs.
//! - Russian → Latin: ICAO Doc 9303 (used in Russian passports since 2014).
//! - Latin → Ukrainian: best-effort reverse of the Ukrainian standard.
//!   Latin text is ambiguous (`i` may be `і` or `й`), so this is a heuristic.

use crate::case::is_apostrophe;

fn is_cyrillic(c: char) -> bool {
    matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё' | 'є' | 'Є' | 'і' | 'І' | 'ї' | 'Ї' | 'ґ' | 'Ґ')
}

/// Applies the case of the source letter to a lowercase Latin piece.
/// A multi-letter piece is fully uppercased when its neighbours are
/// uppercase too (`ЩУКА` → `SHCHUKA`), otherwise only capitalised (`Щука` → `Shchuka`).
fn apply_case(piece: &str, src: char, prev: Option<char>, next: Option<char>) -> String {
    if !src.is_uppercase() || piece.is_empty() {
        return piece.to_string();
    }
    let neighbour = next
        .filter(|c| c.is_alphabetic())
        .or(prev.filter(|c| c.is_alphabetic()));
    if neighbour.is_some_and(|c| c.is_uppercase()) {
        return piece.to_uppercase();
    }
    let mut chars = piece.chars();
    let first = chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default();
    first + chars.as_str()
}

fn transliterate(
    text: &str,
    map: impl Fn(char, bool, Option<char>) -> Option<&'static str>,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let next = chars.get(i + 1).copied();
        // Apostrophes between Cyrillic letters are not transliterated.
        if is_apostrophe(c) && prev.is_some_and(is_cyrillic) && next.is_some_and(is_cyrillic) {
            continue;
        }
        let word_start = !prev.is_some_and(|p| p.is_alphabetic() || is_apostrophe(p));
        let lower = c.to_lowercase().next().unwrap_or(c);
        match map(
            lower,
            word_start,
            prev.map(|p| p.to_lowercase().next().unwrap_or(p)),
        ) {
            Some(piece) => out.push_str(&apply_case(piece, c, prev, next)),
            None => out.push(c),
        }
    }
    out
}

/// Ukrainian → Latin (KMU 2010): `Київ` → `Kyiv`, `Згорани` → `Zghorany`.
pub fn uk_to_latin(text: &str) -> String {
    transliterate(text, |c, word_start, prev| {
        Some(match c {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' if prev == Some('з') => "gh",
            'г' => "h",
            'ґ' => "g",
            'д' => "d",
            'е' => "e",
            'є' if word_start => "ye",
            'є' => "ie",
            'ж' => "zh",
            'з' => "z",
            'и' => "y",
            'і' => "i",
            'ї' if word_start => "yi",
            'ї' => "i",
            'й' if word_start => "y",
            'й' => "i",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ф' => "f",
            'х' => "kh",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'щ' => "shch",
            'ь' => "",
            'ю' if word_start => "yu",
            'ю' => "iu",
            'я' if word_start => "ya",
            'я' => "ia",
            _ => return None,
        })
    })
}

/// Russian → Latin (ICAO Doc 9303): `Щука` → `Shchuka`, `Юрий` → `Iurii`.
pub fn ru_to_latin(text: &str) -> String {
    transliterate(text, |c, _, _| {
        Some(match c {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' => "g",
            'д' => "d",
            'е' | 'ё' | 'э' => "e",
            'ж' => "zh",
            'з' => "z",
            'и' | 'й' => "i",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ф' => "f",
            'х' => "kh",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'щ' => "shch",
            'ъ' => "ie",
            'ы' => "y",
            'ь' => "",
            'ю' => "iu",
            'я' => "ia",
            _ => return None,
        })
    })
}

/// Transliterates in the direction the text calls for: Cyrillic → Latin
/// (ICAO if the text has letters only Russian uses, otherwise KMU 2010),
/// Latin → Ukrainian for anything else.
pub fn auto_transliterate(text: &str) -> String {
    if !text.chars().any(is_cyrillic) {
        return latin_to_uk(text);
    }
    let russian = text
        .chars()
        .flat_map(char::to_lowercase)
        .any(|c| matches!(c, 'ы' | 'э' | 'ъ' | 'ё'));
    if russian {
        ru_to_latin(text)
    } else {
        uk_to_latin(text)
    }
}

/// Latin → Ukrainian, reverse of KMU 2010 (best effort): `Kyiv` → `Київ`.
pub fn latin_to_uk(text: &str) -> String {
    // Longest patterns first.
    const PATTERNS: &[(&str, &str)] = &[
        ("shch", "щ"),
        ("zgh", "зг"),
        ("zh", "ж"),
        ("kh", "х"),
        ("ts", "ц"),
        ("ch", "ч"),
        ("sh", "ш"),
        ("yu", "ю"),
        ("ya", "я"),
        ("ye", "є"),
        ("yi", "ї"),
        ("iu", "ю"),
        ("ia", "я"),
        ("ie", "є"),
        ("a", "а"),
        ("b", "б"),
        ("c", "ц"),
        ("d", "д"),
        ("e", "е"),
        ("f", "ф"),
        ("g", "ґ"),
        ("h", "г"),
        ("i", "і"),
        ("j", "й"),
        ("k", "к"),
        ("l", "л"),
        ("m", "м"),
        ("n", "н"),
        ("o", "о"),
        ("p", "п"),
        ("q", "к"),
        ("r", "р"),
        ("s", "с"),
        ("t", "т"),
        ("u", "у"),
        ("v", "в"),
        ("w", "в"),
        ("x", "кс"),
        ("y", "и"),
        ("z", "з"),
    ];
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| c.to_ascii_lowercase()).collect();
    let is_vowel = |c: char| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
    let mut out = String::with_capacity(text.len() * 2);
    let mut i = 0;
    while i < chars.len() {
        let word_start =
            i == 0 || !(lower[i - 1].is_ascii_alphabetic() || is_apostrophe(chars[i - 1]));
        let matched = PATTERNS.iter().find(|(lat, _)| {
            let n = lat.chars().count();
            // ye/yi/yu/ya only start a word; ie/ia/iu only occur inside one.
            let positional_ok = match (n, lat.as_bytes()[0]) {
                (2, b'y') => word_start,
                (2, b'i') => !word_start,
                _ => true,
            };
            positional_ok && i + n <= lower.len() && lat.chars().eq(lower[i..i + n].iter().copied())
        });
        let Some(&(lat, cyr)) = matched else {
            out.push(chars[i]);
            i += 1;
            continue;
        };
        let n = lat.chars().count();
        // `i` after a vowel: word-final → `й` (Andrii → Андрій, Stryi → Стрий),
        // otherwise `ї`, as Ukrainian spelling has `ї`, not `і`, after vowels (Kyiv → Київ).
        let at_word_end = !lower.get(i + n).is_some_and(|c| c.is_ascii_alphabetic());
        let after_vowel = i > 0 && is_vowel(lower[i - 1]);
        let cyr = match (lat, after_vowel, at_word_end) {
            ("i", true, true) => "й",
            ("i", true, false) => "ї",
            _ => cyr,
        };
        let src = &chars[i..i + n];
        let piece = if src.iter().all(|c| c.is_ascii_uppercase())
            && (n > 1 || chars.get(i + 1).is_some_and(|c| c.is_ascii_uppercase()))
        {
            cyr.to_uppercase()
        } else if src[0].is_ascii_uppercase() {
            let mut cs = cyr.chars();
            cs.next()
                .map(|c| c.to_uppercase().collect::<String>())
                .unwrap_or_default()
                + cs.as_str()
        } else {
            cyr.to_string()
        };
        out.push_str(&piece);
        i += n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_direction() {
        assert_eq!(auto_transliterate("Київ"), "Kyiv");
        assert_eq!(auto_transliterate("Объект"), "Obieekt");
        assert_eq!(auto_transliterate("Kyiv"), "Київ");
    }

    /// Examples from the KMU 2010 resolution itself.
    #[test]
    fn ukrainian_official_examples() {
        let cases = [
            ("Алушта", "Alushta"),
            ("Андрій", "Andrii"),
            ("Борщагівка", "Borshchahivka"),
            ("Вінниця", "Vinnytsia"),
            ("Гадяч", "Hadiach"),
            ("Згорани", "Zghorany"),
            ("Ґалаґан", "Galagan"),
            ("Рівне", "Rivne"),
            ("Єнакієве", "Yenakiieve"),
            ("Житомир", "Zhytomyr"),
            ("Закарпаття", "Zakarpattia"),
            ("Іршава", "Irshava"),
            ("Їжакевич", "Yizhakevych"),
            ("Кадиївка", "Kadyivka"),
            ("Йосипівка", "Yosypivka"),
            ("Стрий", "Stryi"),
            ("Київ", "Kyiv"),
            ("Миколаїв", "Mykolaiv"),
            ("Ніжин", "Nizhyn"),
            ("Одеса", "Odesa"),
            ("Тернопіль", "Ternopil"),
            ("Ужгород", "Uzhhorod"),
            ("Харків", "Kharkiv"),
            ("Біла Церква", "Bila Tserkva"),
            ("Чернівці", "Chernivtsi"),
            ("Гоща", "Hoshcha"),
            ("Юрій", "Yurii"),
            ("Яготин", "Yahotyn"),
            ("Ічня", "Ichnia"),
            ("Знам'янка", "Znamianka"),
            ("Знамʼянка", "Znamianka"),
        ];
        for (uk, lat) in cases {
            assert_eq!(uk_to_latin(uk), lat, "{uk}");
        }
    }

    #[test]
    fn ukrainian_case_and_mixed_text() {
        assert_eq!(uk_to_latin("ЩУКА"), "SHCHUKA");
        assert_eq!(uk_to_latin("ЖИТОМИР"), "ZHYTOMYR");
        assert_eq!(uk_to_latin("Я"), "Ya");
        assert_eq!(uk_to_latin("Привіт, world! 2026"), "Pryvit, world! 2026");
        assert_eq!(uk_to_latin("it's"), "it's");
    }

    #[test]
    fn russian_icao() {
        assert_eq!(ru_to_latin("Щука"), "Shchuka");
        assert_eq!(ru_to_latin("Юрий"), "Iurii");
        assert_eq!(ru_to_latin("Объект"), "Obieekt");
        assert_eq!(ru_to_latin("Ёлка"), "Elka");
        assert_eq!(ru_to_latin("ЦЕНТР"), "TSENTR");
    }

    #[test]
    fn latin_to_ukrainian() {
        let cases = [
            ("Kyiv", "Київ"),
            ("Mykolaiv", "Миколаїв"),
            ("Yenakiieve", "Єнакієве"),
            ("Hadiach", "Гадяч"),
            ("Yizhakevych", "Їжакевич"),
            ("Kharkiv", "Харків"),
            ("Zhytomyr", "Житомир"),
            ("Vinnytsia", "Вінниця"),
            ("Zghorany", "Згорани"),
            ("Andrii", "Андрій"),
            ("Stryi", "Стрий"),
            ("Yurii", "Юрій"),
            ("Shchuka", "Щука"),
            ("SHCHUKA", "ЩУКА"),
            ("Pryvit, svit!", "Привіт, світ!"),
        ];
        for (lat, uk) in cases {
            assert_eq!(latin_to_uk(lat), uk, "{lat}");
        }
    }
}

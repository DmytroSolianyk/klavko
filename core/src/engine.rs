//! The typing engine: follows what the user types and decides what to do.
//!
//! The OS shell feeds every relevant key event in as an [`Input`] and executes
//! the returned [`Action`]. The engine never touches the OS itself.
//!
//! Privacy: the engine keeps at most the word being typed and the last word
//! (for undo / manual conversion). Nothing is logged or persisted except
//! learned exceptions, which the shell stores in the settings.

use std::collections::{HashMap, HashSet};

use crate::case::{fix_inverted_caps, fix_two_initial_caps};
use crate::convert::{best_source, convert};
use crate::detect::{split_token, suggest_with, Sensitivity};
use crate::layout::Layout;

/// A key event, as seen by the shell.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// A character was typed (letters, digits, punctuation).
    Char(char),
    /// Backspace.
    Backspace,
    /// A word boundary: space, tab or return (the character itself).
    Boundary(char),
    /// Anything that moves the cursor or changes context: mouse click,
    /// arrows, app switch. Forgets the current word; the next character is
    /// taken as the start of a new one.
    Reset,
    /// A shortcut that may change the text at the cursor (Cmd/Ctrl+V, Ctrl+Space,
    /// formatting). Forgets the current word; if one was being typed, its
    /// beginning stays on screen, so the rest of it is not converted.
    Shortcut,
    /// A character the engine cannot map back to a key (typed with Option or
    /// AltGr, a dead key). The word it is part of is not converted: Klavko
    /// converts a whole word or nothing.
    UnknownChar,
    /// The system layout changed (to the layout with this id).
    LayoutChanged(String),
    /// The "convert last word" hotkey.
    ConvertLastWord,
}

/// Why an action happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    /// Automatic layout correction at the end of a word.
    AutoConvert,
    /// Backspace right after an automatic correction.
    Undo,
    /// The "convert last word" hotkey.
    Manual,
    /// Inverted Caps Lock or two initial capitals fixed.
    CaseFix,
    /// A snippet abbreviation was expanded.
    Snippet,
}

/// What the shell must do.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub kind: ActionKind,
    /// Swallow the key event that triggered this action.
    pub consume_key: bool,
    /// Number of characters to delete before the cursor (Backspace presses).
    pub delete: usize,
    /// Text to type after deleting.
    pub insert: String,
    /// Switch the system layout to this layout id.
    pub switch_to: Option<String>,
    /// Turn Caps Lock off.
    pub caps_lock_off: bool,
    /// A word was added to the exceptions; the shell should persist it.
    pub learned_exception: Option<String>,
}

/// Engine settings (the shell loads them from the config file).
#[derive(Debug, Clone)]
pub struct Settings {
    /// Layout pairs to convert between, by layout id, e.g. `("us", "uk")`.
    pub pairs: Vec<(String, String)>,
    /// Convert automatically at the end of a word.
    pub auto_convert: bool,
    /// Fix `пРИВІТ` → `Привіт` at the end of a word.
    pub fix_inverted_caps: bool,
    /// Fix `ПРивіт` → `Привіт` at the end of a word.
    pub fix_two_initial_caps: bool,
    /// Add a word to the exceptions after it was undone this many times (0 = never).
    pub learn_after_undos: u32,
    /// How eagerly unknown words get converted.
    pub sensitivity: Sensitivity,
    /// Snippets: abbreviation → text it expands to at the end of a word.
    /// The abbreviation matches in any layout and ignores case.
    pub snippets: Vec<(String, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pairs: vec![("us".into(), "uk".into())],
            auto_convert: true,
            fix_inverted_caps: true,
            fix_two_initial_caps: true,
            learn_after_undos: 2,
            sensitivity: Sensitivity::Normal,
            snippets: Vec::new(),
        }
    }
}

/// The last finished word, still right before the cursor.
#[derive(Debug, Clone)]
struct LastWord {
    /// Text on screen now (without the boundary).
    text: String,
    boundary: char,
    /// Set if `text` is an automatic correction that Backspace can undo.
    undo: Option<Undo>,
    /// The word may start before `text` (see [`Engine::partial`]).
    partial: bool,
    /// The user chose this spelling (converted it with the hotkey or undid a
    /// correction): if they return into the word, do not auto-convert it.
    keep: bool,
}

#[derive(Debug, Clone)]
struct Undo {
    original: String,
    layout_before: usize,
    /// Count this undo towards learning an exception (not for snippets).
    learn: bool,
}

pub struct Engine {
    layouts: Vec<Layout>,
    settings: Settings,
    exceptions: HashSet<String>,
    undo_counts: HashMap<String, u32>,
    current: usize,
    word: String,
    /// The current word was converted with the hotkey: do not auto-convert it.
    manual_word: bool,
    /// `word` may be only the end of the word on screen (the engine lost track
    /// of its beginning) or mixes layouts. Such a word is never converted:
    /// converting only part of it would leave it half in one language.
    partial: bool,
    last: Option<LastWord>,
}

impl Engine {
    /// `layouts` are the system's layouts; the first one is assumed active
    /// until [`Input::LayoutChanged`] arrives.
    pub fn new(layouts: Vec<Layout>, settings: Settings) -> Self {
        assert!(!layouts.is_empty(), "at least one layout is required");
        Self {
            layouts,
            settings,
            exceptions: HashSet::new(),
            undo_counts: HashMap::new(),
            current: 0,
            word: String::new(),
            manual_word: false,
            partial: false,
            last: None,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    pub fn exceptions(&self) -> &HashSet<String> {
        &self.exceptions
    }

    pub fn add_exception(&mut self, word: &str) {
        self.exceptions.insert(word.to_lowercase());
    }

    pub fn remove_exception(&mut self, word: &str) {
        self.exceptions.remove(&word.to_lowercase());
    }

    /// Id of the layout the engine believes is active.
    pub fn current_layout(&self) -> &str {
        self.layouts[self.current].id()
    }

    /// Converts selected text to the other layout of its pair.
    /// Returns the converted text and the id of the layout it is now in,
    /// or `None` if the text's layout cannot be recognised.
    pub fn convert_selection(&self, text: &str) -> Option<(String, String)> {
        let mut candidates = vec![self.current];
        for (a, b) in &self.settings.pairs {
            for id in [a, b] {
                if let Some(i) = self.layouts.iter().position(|l| l.id() == id) {
                    if !candidates.contains(&i) {
                        candidates.push(i);
                    }
                }
            }
        }
        let refs: Vec<&Layout> = candidates.iter().map(|&i| &self.layouts[i]).collect();
        // The current layout is listed first, so it wins ties (Ukrainian vs Russian).
        let source = candidates[best_source(text, &refs)?];
        let partners = self.partners(source);
        let target = if source != self.current && partners.contains(&self.current) {
            self.current
        } else {
            *partners.first()?
        };
        let to = &self.layouts[target];
        Some((
            convert(text, &self.layouts[source], to),
            to.id().to_string(),
        ))
    }

    /// Handles one input. Returns what the shell should do, if anything.
    pub fn handle(&mut self, input: Input) -> Option<Action> {
        match input {
            Input::Char(c) => {
                // A character this layout cannot type (a dead-key accent, a
                // pasted symbol) would survive conversion unchanged.
                if !self.layouts[self.current].has_char(c) {
                    self.partial = true;
                }
                self.word.push(c);
                self.last = None;
                None
            }
            Input::Backspace => self.on_backspace(),
            Input::Boundary(b) => self.on_boundary(b),
            Input::Reset => {
                self.forget_word();
                self.partial = false;
                None
            }
            Input::Shortcut => {
                self.partial |= !self.word.is_empty();
                self.forget_word();
                None
            }
            Input::UnknownChar => {
                self.forget_word();
                self.partial = true;
                None
            }
            Input::LayoutChanged(id) => {
                if let Some(i) = self.layouts.iter().position(|l| l.id() == id) {
                    // The rest of this word comes in another layout.
                    if i != self.current && !self.word.is_empty() {
                        self.partial = true;
                    }
                    self.current = i;
                }
                None
            }
            Input::ConvertLastWord => self.on_manual(),
        }
    }

    fn forget_word(&mut self) {
        self.word.clear();
        self.manual_word = false;
        self.last = None;
    }

    /// Layouts paired with `index` in the settings.
    fn partners(&self, index: usize) -> Vec<usize> {
        let id = self.layouts[index].id();
        let find = |id: &str| self.layouts.iter().position(|l| l.id() == id);
        self.settings
            .pairs
            .iter()
            .filter_map(|(a, b)| match (a == id, b == id) {
                (true, _) => find(b),
                (_, true) => find(a),
                _ => None,
            })
            .collect()
    }

    fn on_backspace(&mut self) -> Option<Action> {
        if self.word.pop().is_some() {
            return None;
        }
        let Some(last) = self.last.take() else {
            // Deleting text the engine never saw: whatever is typed next may
            // join a word that is already on screen.
            self.partial = true;
            return None;
        };
        let Some(undo) = last.undo else {
            // The boundary is gone and the cursor is back at the end of the
            // last word: keep typing it.
            self.word = last.text;
            self.partial = last.partial;
            self.manual_word = last.keep;
            return None;
        };
        let mut learned = None;
        if undo.learn && self.settings.learn_after_undos > 0 {
            let (_, word, _) = split_token(&undo.original);
            let key = word.to_lowercase();
            let count = self.undo_counts.entry(key.clone()).or_insert(0);
            *count += 1;
            if *count >= self.settings.learn_after_undos {
                self.undo_counts.remove(&key);
                self.exceptions.insert(key.clone());
                learned = Some(key);
            }
        }
        let switch_to = (undo.layout_before != self.current)
            .then(|| self.layouts[undo.layout_before].id().to_string());
        self.current = undo.layout_before;
        let insert = format!("{}{}", undo.original, last.boundary);
        // The original is back on screen; another Backspace returns into it.
        self.last = Some(LastWord {
            text: undo.original,
            boundary: last.boundary,
            undo: None,
            partial: last.partial,
            keep: true,
        });
        Some(Action {
            kind: ActionKind::Undo,
            consume_key: true,
            delete: last.text.chars().count() + 1,
            insert,
            switch_to,
            caps_lock_off: false,
            learned_exception: learned,
        })
    }

    fn on_boundary(&mut self, boundary: char) -> Option<Action> {
        let word = std::mem::take(&mut self.word);
        let manual = std::mem::take(&mut self.manual_word);
        let partial = std::mem::take(&mut self.partial);
        self.last = None;
        if word.is_empty() {
            return None;
        }
        let action = if manual || partial {
            None
        } else {
            self.snippet_action(&word, boundary)
                .or_else(|| self.auto_action(&word, boundary))
        };
        let text = match &action {
            Some(a) => a.insert.trim_end_matches(boundary).to_string(),
            None => word.clone(),
        };
        let undo = action.as_ref().map(|a| Undo {
            original: word.clone(),
            layout_before: self.current,
            learn: a.kind != ActionKind::Snippet,
        });
        if let Some(target) = action.as_ref().and_then(|a| a.switch_to.as_deref()) {
            if let Some(i) = self.layouts.iter().position(|l| l.id() == target) {
                self.current = i;
            }
        }
        self.last = Some(LastWord {
            text,
            boundary,
            undo,
            partial,
            keep: manual,
        });
        action
    }

    /// Expands `word` if it is a snippet abbreviation, typed in any layout.
    fn snippet_action(&self, word: &str, boundary: char) -> Option<Action> {
        if self.settings.snippets.is_empty() {
            return None;
        }
        let from = &self.layouts[self.current];
        let mut spellings = vec![word.to_lowercase()];
        for (i, to) in self.layouts.iter().enumerate() {
            if i != self.current {
                spellings.push(convert(word, from, to).to_lowercase());
            }
        }
        let (_, text) = self
            .settings
            .snippets
            .iter()
            .find(|(abbr, _)| !abbr.is_empty() && spellings.contains(&abbr.to_lowercase()))?;
        Some(Action {
            kind: ActionKind::Snippet,
            consume_key: true,
            delete: word.chars().count(),
            insert: format!("{text}{boundary}"),
            switch_to: None,
            caps_lock_off: false,
            learned_exception: None,
        })
    }

    fn auto_action(&self, word: &str, boundary: char) -> Option<Action> {
        let mut text = None;
        let mut switch_to = None;
        if self.settings.auto_convert {
            let partners = self.partners(self.current);
            let alts: Vec<&Layout> = partners.iter().map(|&i| &self.layouts[i]).collect();
            if let Some(s) = suggest_with(
                word,
                &self.layouts[self.current],
                &alts,
                &self.exceptions,
                self.settings.sensitivity,
            ) {
                switch_to = Some(alts[s.target].id().to_string());
                text = Some(s.text);
            }
        }
        let converted = text.is_some();
        let base = text.unwrap_or_else(|| word.to_string());
        let (pre, core, post) = split_token(&base);
        let mut caps_lock_off = false;
        let mut fixed = None;
        if self.settings.fix_inverted_caps {
            if let Some(f) = fix_inverted_caps(core) {
                caps_lock_off = true;
                fixed = Some(f);
            }
        }
        if fixed.is_none() && self.settings.fix_two_initial_caps {
            fixed = fix_two_initial_caps(core);
        }
        let case_fixed = fixed.is_some();
        let result = match fixed {
            Some(f) => format!("{pre}{f}{post}"),
            None => base,
        };
        if !converted && !case_fixed {
            return None;
        }
        Some(Action {
            kind: if converted {
                ActionKind::AutoConvert
            } else {
                ActionKind::CaseFix
            },
            consume_key: true,
            delete: word.chars().count(),
            insert: format!("{result}{boundary}"),
            switch_to,
            caps_lock_off,
            learned_exception: None,
        })
    }

    fn on_manual(&mut self) -> Option<Action> {
        let partner = *self.partners(self.current).first()?;
        let from = &self.layouts[self.current];
        let to = &self.layouts[partner];
        let switch_to = Some(to.id().to_string());
        let action = if !self.word.is_empty() {
            if self.partial {
                return None;
            }
            let converted = convert(&self.word, from, to);
            let delete = self.word.chars().count();
            self.word = converted.clone();
            self.manual_word = true;
            Action {
                kind: ActionKind::Manual,
                consume_key: true,
                delete,
                insert: converted,
                switch_to,
                caps_lock_off: false,
                learned_exception: None,
            }
        } else {
            let last = self.last.as_mut().filter(|l| !l.partial)?;
            let converted = convert(&last.text, from, to);
            let delete = last.text.chars().count() + 1;
            let insert = format!("{converted}{}", last.boundary);
            last.text = converted;
            last.undo = None;
            last.keep = true;
            Action {
                kind: ActionKind::Manual,
                consume_key: true,
                delete,
                insert,
                switch_to,
                caps_lock_off: false,
                learned_exception: None,
            }
        };
        self.current = partner;
        Some(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine::new(
            vec![Layout::us(), Layout::ukrainian(), Layout::russian()],
            Settings {
                pairs: vec![("us".into(), "uk".into()), ("us".into(), "ru".into())],
                ..Settings::default()
            },
        )
    }

    fn type_text(e: &mut Engine, text: &str) -> Vec<Action> {
        text.chars()
            .filter_map(|c| match c {
                ' ' | '\n' | '\t' => e.handle(Input::Boundary(c)),
                c => e.handle(Input::Char(c)),
            })
            .collect()
    }

    #[test]
    fn auto_converts_and_switches_layout() {
        let mut e = engine();
        let actions = type_text(&mut e, "ghbdsn ");
        assert_eq!(actions.len(), 1);
        let a = &actions[0];
        assert_eq!(a.kind, ActionKind::AutoConvert);
        assert_eq!((a.delete, a.insert.as_str()), (6, "привіт "));
        assert_eq!(a.switch_to.as_deref(), Some("uk"));
        assert!(a.consume_key);
        assert_eq!(e.current_layout(), "uk");
        // Next word is typed in Ukrainian already: nothing to do.
        assert!(type_text(&mut e, "світ ").is_empty());
    }

    #[test]
    fn leaves_correct_text_alone() {
        let mut e = engine();
        assert!(type_text(&mut e, "Hello world, this is fine. ").is_empty());
        e.handle(Input::LayoutChanged("uk".into()));
        assert!(type_text(&mut e, "Привіт, як справи? ").is_empty());
    }

    #[test]
    fn russian_pair() {
        let mut e = engine();
        let a = type_text(&mut e, "ghbdtn ").pop().unwrap();
        assert_eq!(
            (a.insert.as_str(), a.switch_to.as_deref()),
            ("привет ", Some("ru"))
        );
    }

    #[test]
    fn backspace_right_after_correction_undoes_it() {
        let mut e = engine();
        type_text(&mut e, "ghbdsn ");
        let undo = e.handle(Input::Backspace).unwrap();
        assert_eq!(undo.kind, ActionKind::Undo);
        assert_eq!((undo.delete, undo.insert.as_str()), (7, "ghbdsn "));
        assert_eq!(undo.switch_to.as_deref(), Some("us"));
        assert!(undo.consume_key);
        assert_eq!(e.current_layout(), "us");
        // A second Backspace is an ordinary one.
        assert_eq!(e.handle(Input::Backspace), None);
    }

    #[test]
    fn no_undo_after_further_typing() {
        let mut e = engine();
        type_text(&mut e, "ghbdsn ");
        e.handle(Input::Char('a'));
        assert_eq!(e.handle(Input::Backspace), None);
        assert_eq!(e.handle(Input::Backspace), None);
    }

    #[test]
    fn learns_exception_after_two_undos() {
        let mut e = engine();
        type_text(&mut e, "ghbdsn ");
        assert_eq!(e.handle(Input::Backspace).unwrap().learned_exception, None);
        e.handle(Input::Reset);
        type_text(&mut e, "ghbdsn ");
        let undo = e.handle(Input::Backspace).unwrap();
        assert_eq!(undo.learned_exception.as_deref(), Some("ghbdsn"));
        e.handle(Input::Reset);
        assert!(type_text(&mut e, "ghbdsn ").is_empty());
        assert!(e.exceptions().contains("ghbdsn"));
    }

    #[test]
    fn backspace_edits_the_word() {
        let mut e = engine();
        // "ghbdsnx" → Backspace → "ghbdsn".
        type_text(&mut e, "ghbdsnx");
        e.handle(Input::Backspace);
        let a = type_text(&mut e, " ").pop().unwrap();
        assert_eq!((a.delete, a.insert.as_str()), (6, "привіт "));
    }

    #[test]
    fn reset_forgets_the_word() {
        let mut e = engine();
        type_text(&mut e, "ghb");
        e.handle(Input::Reset);
        // Only "dsn" is known now: not enough to be sure, and it must not
        // delete characters it did not see.
        if let Some(a) = type_text(&mut e, "dsn ").pop() {
            assert!(a.delete <= 3);
        }
    }

    #[test]
    fn manual_conversion_of_current_and_last_word() {
        let mut e = engine();
        type_text(&mut e, "hello");
        let a = e.handle(Input::ConvertLastWord).unwrap();
        assert_eq!((a.delete, a.insert.as_str()), (5, "руддщ"));
        assert_eq!(e.current_layout(), "uk");
        // A manually converted word is not auto-converted back at the boundary…
        assert!(type_text(&mut e, " ").is_empty());
        // …but the hotkey converts the finished word back.
        let a = e.handle(Input::ConvertLastWord).unwrap();
        assert_eq!((a.delete, a.insert.as_str()), (6, "hello "));
        assert_eq!(e.current_layout(), "us");
    }

    #[test]
    fn manual_conversion_after_boundary() {
        let mut e = engine();
        e.set_settings(Settings {
            auto_convert: false,
            ..e.settings().clone()
        });
        type_text(&mut e, "ghbdsn ");
        let a = e.handle(Input::ConvertLastWord).unwrap();
        assert_eq!((a.delete, a.insert.as_str()), (7, "привіт "));
        assert_eq!(a.switch_to.as_deref(), Some("uk"));
    }

    #[test]
    fn caps_fixes() {
        let mut e = engine();
        e.handle(Input::LayoutChanged("uk".into()));
        let a = type_text(&mut e, "пРИВІТ ").pop().unwrap();
        assert_eq!(a.kind, ActionKind::CaseFix);
        assert_eq!(a.insert, "Привіт ");
        assert!(a.caps_lock_off);
        let a = type_text(&mut e, "ПРивіт, ").pop().unwrap();
        assert_eq!(a.insert, "Привіт, ");
        assert!(!a.caps_lock_off);
    }

    #[test]
    fn wrong_layout_with_caps_lock() {
        let mut e = engine();
        let a = type_text(&mut e, "gHBDSN ").pop().unwrap();
        assert_eq!(a.kind, ActionKind::AutoConvert);
        assert_eq!(a.insert, "Привіт ");
        assert!(a.caps_lock_off);
    }

    #[test]
    fn converts_selection_both_ways() {
        let mut e = engine();
        assert_eq!(
            e.convert_selection("Ghbdsn? cdsn!"),
            Some(("Привіт, світ!".into(), "uk".into()))
        );
        e.handle(Input::LayoutChanged("uk".into()));
        assert_eq!(
            e.convert_selection("ghbdsn"),
            Some(("привіт".into(), "uk".into()))
        );
        assert_eq!(
            e.convert_selection("руддщ"),
            Some(("hello".into(), "us".into()))
        );
        assert_eq!(e.convert_selection("123"), None);
    }

    fn with_snippets(e: &mut Engine) {
        let mut s = e.settings().clone();
        s.snippets = vec![(";sig".into(), "Best regards,\nDmytro".into())];
        e.set_settings(s);
    }

    #[test]
    fn expands_snippet() {
        let mut e = engine();
        with_snippets(&mut e);
        let actions = type_text(&mut e, ";sig ");
        assert_eq!(actions.len(), 1);
        let a = &actions[0];
        assert_eq!(a.kind, ActionKind::Snippet);
        assert_eq!((a.delete, a.insert.as_str()), (4, "Best regards,\nDmytro "));
        assert_eq!(a.switch_to, None);
    }

    #[test]
    fn snippet_matches_in_any_layout_and_case() {
        let mut e = engine();
        with_snippets(&mut e);
        e.handle(Input::LayoutChanged("uk".into()));
        // `;sig` typed with the Ukrainian layout on is `жішп`.
        let actions = type_text(&mut e, "жіШп ");
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].kind, ActionKind::Snippet);
    }

    #[test]
    fn backspace_undoes_snippet_without_learning() {
        let mut e = engine();
        with_snippets(&mut e);
        for _ in 0..3 {
            type_text(&mut e, ";sig ");
            let undo = e.handle(Input::Backspace).expect("undo");
            assert_eq!(undo.kind, ActionKind::Undo);
            assert_eq!(undo.insert, ";sig ");
            assert_eq!(undo.learned_exception, None);
            e.handle(Input::Reset);
        }
    }

    #[test]
    fn exceptions_are_case_insensitive() {
        let mut e = engine();
        e.add_exception("GHBDSN");
        assert!(type_text(&mut e, "Ghbdsn ").is_empty());
        e.remove_exception("ghbdsn");
        assert_eq!(type_text(&mut e, "Ghbdsn ").len(), 1);
    }

    // Klavko converts a whole word or nothing: never only its end.

    #[test]
    fn backspace_into_the_last_word_keeps_typing_it() {
        let mut e = engine();
        // "ghb", an accidental space, Backspace, then the rest of the word.
        assert!(type_text(&mut e, "ghb ").is_empty());
        assert_eq!(e.handle(Input::Backspace), None);
        let a = type_text(&mut e, "dsn ").pop().unwrap();
        assert_eq!((a.delete, a.insert.as_str()), (6, "привіт "));
    }

    #[test]
    fn backspace_into_the_last_word_and_fixing_it() {
        let mut e = engine();
        // A typo with a digit: not converted, so Backspace is not an undo.
        assert!(type_text(&mut e, "ghbds1 ").is_empty());
        e.handle(Input::Backspace);
        e.handle(Input::Backspace);
        let a = type_text(&mut e, "n ").pop().unwrap();
        assert_eq!((a.delete, a.insert.as_str()), (6, "привіт "));
    }

    #[test]
    fn backspace_into_unknown_text_leaves_the_word_alone() {
        let mut e = engine();
        // After a click the engine does not know what is before the cursor.
        e.handle(Input::Reset);
        e.handle(Input::Backspace);
        assert!(type_text(&mut e, "dsn ").is_empty());
        // The next word is known from its start again.
        assert_eq!(type_text(&mut e, "ghbdsn ").len(), 1);
    }

    #[test]
    fn a_shortcut_in_the_middle_of_a_word_leaves_it_alone() {
        let mut e = engine();
        type_text(&mut e, "ghb");
        e.handle(Input::Shortcut);
        assert!(type_text(&mut e, "dsn ").is_empty());
        assert_eq!(e.handle(Input::ConvertLastWord), None);
        assert_eq!(type_text(&mut e, "ghbdsn ").len(), 1);
    }

    #[test]
    fn a_shortcut_between_words_changes_nothing() {
        let mut e = engine();
        type_text(&mut e, "ok ");
        e.handle(Input::Shortcut);
        assert_eq!(type_text(&mut e, "ghbdsn ").len(), 1);
    }

    #[test]
    fn an_unknown_character_keeps_its_word_as_typed() {
        let mut e = engine();
        e.handle(Input::UnknownChar);
        assert!(type_text(&mut e, "fyjr ").is_empty());
        type_text(&mut e, "ghb");
        e.handle(Input::UnknownChar);
        assert!(type_text(&mut e, "dsn ").is_empty());
    }

    #[test]
    fn a_character_the_layout_cannot_type_keeps_the_word() {
        let mut e = engine();
        assert!(type_text(&mut e, "ghbdéсn ").is_empty());
        assert_eq!(type_text(&mut e, "ghbdsn ").len(), 1);
    }

    #[test]
    fn hotkey_on_a_partial_word_does_nothing() {
        let mut e = engine();
        type_text(&mut e, "ghb");
        e.handle(Input::Shortcut);
        type_text(&mut e, "dsn");
        assert_eq!(e.handle(Input::ConvertLastWord), None);
        assert_eq!(e.current_layout(), "us");
    }

    #[test]
    fn layout_change_in_the_middle_of_a_word_leaves_it_alone() {
        let mut e = engine();
        type_text(&mut e, "ghb");
        e.handle(Input::LayoutChanged("uk".into()));
        assert!(type_text(&mut e, "віт ").is_empty());
        // Telling the engine about the layout it already uses is not a change.
        type_text(&mut e, "ghb");
        e.handle(Input::LayoutChanged("uk".into()));
        assert!(e.handle(Input::Boundary(' ')).is_none());
    }

    #[test]
    fn undone_word_is_not_converted_again_after_backspace() {
        let mut e = engine();
        type_text(&mut e, "ghbdsn ");
        assert_eq!(e.handle(Input::Backspace).unwrap().kind, ActionKind::Undo);
        // Backspace removes the space; the user is back in "ghbdsn".
        assert_eq!(e.handle(Input::Backspace), None);
        assert!(e.handle(Input::Boundary(' ')).is_none());
        // The hotkey still converts it on request.
        let a = e.handle(Input::ConvertLastWord).unwrap();
        assert_eq!((a.delete, a.insert.as_str()), (7, "привіт "));
    }
}

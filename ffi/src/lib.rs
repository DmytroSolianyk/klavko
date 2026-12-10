//! UniFFI bindings over `klavko-core` for the Swift (and later C#) shells.
//!
//! Everything crossing the boundary is a plain record, enum or string:
//! characters travel as one-character strings, keys as W3C code names.

use std::sync::{Arc, Mutex, MutexGuard};

use klavko_core as core;

uniffi::setup_scaffolding!();

// ---------- Types ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Lang {
    En,
    Uk,
    Ru,
}

impl From<Lang> for core::Lang {
    fn from(l: Lang) -> Self {
        match l {
            Lang::En => core::Lang::En,
            Lang::Uk => core::Lang::Uk,
            Lang::Ru => core::Lang::Ru,
        }
    }
}

impl From<core::Lang> for Lang {
    fn from(l: core::Lang) -> Self {
        match l {
            core::Lang::En => Lang::En,
            core::Lang::Uk => Lang::Uk,
            core::Lang::Ru => Lang::Ru,
        }
    }
}

/// One key of a layout: W3C code (`"KeyQ"`) and the characters it types.
#[derive(Debug, Clone, uniffi::Record)]
pub struct KeyEntry {
    pub code: String,
    pub normal: String,
    pub shifted: String,
}

/// A keyboard layout as read from the OS (or a built-in one).
#[derive(Debug, Clone, uniffi::Record)]
pub struct LayoutSpec {
    pub id: String,
    pub lang: Lang,
    pub entries: Vec<KeyEntry>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct LayoutPair {
    pub first: String,
    pub second: String,
}

/// How eagerly words that are not in the dictionary get converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Sensitivity {
    Cautious,
    Normal,
    Eager,
}

impl From<Sensitivity> for core::Sensitivity {
    fn from(s: Sensitivity) -> Self {
        match s {
            Sensitivity::Cautious => Self::Cautious,
            Sensitivity::Normal => Self::Normal,
            Sensitivity::Eager => Self::Eager,
        }
    }
}

impl From<core::Sensitivity> for Sensitivity {
    fn from(s: core::Sensitivity) -> Self {
        match s {
            core::Sensitivity::Cautious => Self::Cautious,
            core::Sensitivity::Normal => Self::Normal,
            core::Sensitivity::Eager => Self::Eager,
        }
    }
}

/// A snippet: `abbreviation` expands to `text` at the end of a word.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Snippet {
    pub abbreviation: String,
    pub text: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct EngineSettings {
    pub pairs: Vec<LayoutPair>,
    pub auto_convert: bool,
    pub fix_inverted_caps: bool,
    pub fix_two_initial_caps: bool,
    pub learn_after_undos: u32,
    pub sensitivity: Sensitivity,
    pub snippets: Vec<Snippet>,
}

impl From<EngineSettings> for core::Settings {
    fn from(s: EngineSettings) -> Self {
        Self {
            pairs: s.pairs.into_iter().map(|p| (p.first, p.second)).collect(),
            auto_convert: s.auto_convert,
            fix_inverted_caps: s.fix_inverted_caps,
            fix_two_initial_caps: s.fix_two_initial_caps,
            learn_after_undos: s.learn_after_undos,
            sensitivity: s.sensitivity.into(),
            snippets: s
                .snippets
                .into_iter()
                .map(|x| (x.abbreviation, x.text))
                .collect(),
        }
    }
}

impl From<core::Settings> for EngineSettings {
    fn from(s: core::Settings) -> Self {
        Self {
            pairs: s
                .pairs
                .into_iter()
                .map(|(first, second)| LayoutPair { first, second })
                .collect(),
            auto_convert: s.auto_convert,
            fix_inverted_caps: s.fix_inverted_caps,
            fix_two_initial_caps: s.fix_two_initial_caps,
            learn_after_undos: s.learn_after_undos,
            sensitivity: s.sensitivity.into(),
            snippets: s
                .snippets
                .into_iter()
                .map(|(abbreviation, text)| Snippet { abbreviation, text })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ActionKind {
    AutoConvert,
    Undo,
    Manual,
    CaseFix,
    Snippet,
}

/// What the shell must do in response to a key event.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EngineAction {
    pub kind: ActionKind,
    /// Swallow the key event that triggered the action.
    pub consume_key: bool,
    /// Number of Backspace presses to send.
    pub delete: u32,
    /// Text to type after deleting.
    pub insert: String,
    /// Switch the system layout to this id.
    pub switch_to: Option<String>,
    pub caps_lock_off: bool,
    /// Persist this new exception in the settings.
    pub learned_exception: Option<String>,
}

impl From<core::Action> for EngineAction {
    fn from(a: core::Action) -> Self {
        Self {
            kind: match a.kind {
                core::ActionKind::AutoConvert => ActionKind::AutoConvert,
                core::ActionKind::Undo => ActionKind::Undo,
                core::ActionKind::Manual => ActionKind::Manual,
                core::ActionKind::CaseFix => ActionKind::CaseFix,
                core::ActionKind::Snippet => ActionKind::Snippet,
            },
            consume_key: a.consume_key,
            delete: u32::try_from(a.delete).unwrap_or(u32::MAX),
            insert: a.insert,
            switch_to: a.switch_to,
            caps_lock_off: a.caps_lock_off,
            learned_exception: a.learned_exception,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ConvertedText {
    pub text: String,
    /// Layout the text is in now; the shell may switch to it.
    pub layout_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CaseMode {
    Upper,
    Lower,
    Title,
    Sentence,
    Invert,
}

impl From<CaseMode> for core::CaseMode {
    fn from(m: CaseMode) -> Self {
        match m {
            CaseMode::Upper => core::CaseMode::Upper,
            CaseMode::Lower => core::CaseMode::Lower,
            CaseMode::Title => core::CaseMode::Title,
            CaseMode::Sentence => core::CaseMode::Sentence,
            CaseMode::Invert => core::CaseMode::Invert,
        }
    }
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum KlavkoError {
    #[error("at least one layout is required")]
    NoLayouts,
    #[error("unknown key code {code:?} in layout {layout:?}")]
    UnknownKey { layout: String, code: String },
    #[error("key {code:?} in layout {layout:?} must map to exactly one character")]
    BadCharacter { layout: String, code: String },
}

fn single_char(s: &str) -> Option<char> {
    let mut chars = s.chars();
    let c = chars.next()?;
    chars.next().is_none().then_some(c)
}

impl TryFrom<LayoutSpec> for core::Layout {
    type Error = KlavkoError;

    fn try_from(spec: LayoutSpec) -> Result<Self, KlavkoError> {
        let mut entries = Vec::with_capacity(spec.entries.len());
        for e in spec.entries {
            let key = core::Key::from_code(&e.code).ok_or_else(|| KlavkoError::UnknownKey {
                layout: spec.id.clone(),
                code: e.code.clone(),
            })?;
            let (Some(n), Some(s)) = (single_char(&e.normal), single_char(&e.shifted)) else {
                return Err(KlavkoError::BadCharacter {
                    layout: spec.id.clone(),
                    code: e.code,
                });
            };
            entries.push((key, n, s));
        }
        Ok(core::Layout::from_entries(
            spec.id,
            spec.lang.into(),
            entries,
        ))
    }
}

// ---------- Free functions ----------

/// A release from the GitHub API, as the shell read it.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ReleaseTag {
    pub tag: String,
    pub url: String,
    pub draft: bool,
}

/// The newest release: its version (without `v`) and page.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ReleaseInfo {
    pub version: String,
    pub url: String,
}

/// "Check for Updates": the GitHub API URL to fetch (only when the user asks).
#[uniffi::export]
pub fn releases_api_url() -> String {
    core::updates::RELEASES_API.to_string()
}

/// The releases page, to open when the user wants to download.
#[uniffi::export]
pub fn releases_page_url() -> String {
    core::updates::RELEASES_PAGE.to_string()
}

/// `User-Agent` for the request: `Klavko/X.Y.Z`.
#[uniffi::export]
pub fn update_user_agent(version: String) -> String {
    core::updates::user_agent(&version)
}

/// The newest non-draft release, if any tag is a version.
#[uniffi::export]
pub fn newest_release(releases: Vec<ReleaseTag>) -> Option<ReleaseInfo> {
    core::updates::newest(
        releases
            .iter()
            .map(|r| (r.tag.as_str(), r.url.as_str(), r.draft)),
    )
    .map(|r| ReleaseInfo {
        version: r.version,
        url: r.url,
    })
}

/// Whether `candidate` is a later version than `current`.
#[uniffi::export]
pub fn is_newer_version(candidate: String, current: String) -> bool {
    core::updates::is_newer(&candidate, &current)
}

/// Version of the Rust core.
#[uniffi::export]
pub fn core_version() -> String {
    core::version().to_string()
}

/// Built-in layout (`"us"`, `"uk"`, `"ru"`), used when the OS table is unavailable.
#[uniffi::export]
pub fn builtin_layout(id: String) -> Option<LayoutSpec> {
    let layout = core::Layout::builtin(&id)?;
    Some(LayoutSpec {
        id,
        lang: layout.lang().into(),
        entries: layout
            .entries()
            .into_iter()
            .map(|(k, n, s)| KeyEntry {
                code: k.code().to_string(),
                normal: n.to_string(),
                shifted: s.to_string(),
            })
            .collect(),
    })
}

#[uniffi::export]
pub fn default_settings() -> EngineSettings {
    core::Settings::default().into()
}

#[uniffi::export]
pub fn change_case(text: String, mode: CaseMode) -> String {
    core::change_case(&text, mode.into())
}

/// One press of the "change case" hotkey: lower → Title → UPPER → lower.
#[uniffi::export]
pub fn cycle_case(text: String) -> String {
    core::cycle_case(&text)
}

/// Transliterates Cyrillic → Latin or Latin → Ukrainian, whichever fits.
#[uniffi::export]
pub fn auto_transliterate(text: String) -> String {
    core::auto_transliterate(&text)
}

#[uniffi::export]
pub fn uk_to_latin(text: String) -> String {
    core::uk_to_latin(&text)
}

#[uniffi::export]
pub fn ru_to_latin(text: String) -> String {
    core::ru_to_latin(&text)
}

#[uniffi::export]
pub fn latin_to_uk(text: String) -> String {
    core::latin_to_uk(&text)
}

// ---------- Engine ----------

/// The typing engine. Thread-safe; call it from the event-tap thread.
#[derive(uniffi::Object)]
pub struct KlavkoEngine {
    inner: Mutex<core::Engine>,
}

impl KlavkoEngine {
    fn engine(&self) -> MutexGuard<'_, core::Engine> {
        // A panic while holding the lock leaves the engine usable: its state
        // is only the current word, so recover instead of propagating.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn handle(&self, input: core::Input) -> Option<EngineAction> {
        self.engine().handle(input).map(Into::into)
    }
}

#[uniffi::export]
impl KlavkoEngine {
    /// `layouts`: the system's layouts; the first is assumed active until
    /// `layout_changed` is called.
    #[uniffi::constructor]
    pub fn new(
        layouts: Vec<LayoutSpec>,
        settings: EngineSettings,
    ) -> Result<Arc<Self>, KlavkoError> {
        if layouts.is_empty() {
            return Err(KlavkoError::NoLayouts);
        }
        let layouts = layouts
            .into_iter()
            .map(core::Layout::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Arc::new(Self {
            inner: Mutex::new(core::Engine::new(layouts, settings.into())),
        }))
    }

    /// A typed character (letters, digits, punctuation; not space/tab/return).
    pub fn type_char(&self, ch: String) -> Option<EngineAction> {
        ch.chars()
            .filter_map(|c| self.handle(core::Input::Char(c)))
            .last()
    }

    /// Space, tab or return (`" "`, `"\t"`, `"\n"`).
    pub fn boundary(&self, ch: String) -> Option<EngineAction> {
        self.handle(core::Input::Boundary(ch.chars().next().unwrap_or(' ')))
    }

    pub fn backspace(&self) -> Option<EngineAction> {
        self.handle(core::Input::Backspace)
    }

    /// Mouse click, arrows, app switch: forget the word.
    pub fn reset(&self) {
        self.handle(core::Input::Reset);
    }

    /// A Cmd/Ctrl shortcut: forget the word; if one was being typed, the rest
    /// of it is left alone.
    pub fn shortcut(&self) {
        self.handle(core::Input::Shortcut);
    }

    /// A character typed with Option (or one the layout tables do not know):
    /// its word is left alone.
    pub fn unknown_char(&self) {
        self.handle(core::Input::UnknownChar);
    }

    pub fn layout_changed(&self, id: String) {
        self.handle(core::Input::LayoutChanged(id));
    }

    pub fn convert_last_word(&self) -> Option<EngineAction> {
        self.handle(core::Input::ConvertLastWord)
    }

    pub fn convert_selection(&self, text: String) -> Option<ConvertedText> {
        let (text, layout_id) = self.engine().convert_selection(&text)?;
        Some(ConvertedText { text, layout_id })
    }

    pub fn current_layout(&self) -> String {
        self.engine().current_layout().to_string()
    }

    pub fn settings(&self) -> EngineSettings {
        self.engine().settings().clone().into()
    }

    pub fn set_settings(&self, settings: EngineSettings) {
        self.engine().set_settings(settings.into());
    }

    /// Exceptions, sorted.
    pub fn exceptions(&self) -> Vec<String> {
        let mut v: Vec<String> = self.engine().exceptions().iter().cloned().collect();
        v.sort();
        v
    }

    pub fn add_exception(&self, word: String) {
        self.engine().add_exception(&word);
    }

    pub fn remove_exception(&self, word: String) {
        self.engine().remove_exception(&word);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Arc<KlavkoEngine> {
        let layouts = ["us", "uk"]
            .map(|id| builtin_layout(id.into()).unwrap())
            .to_vec();
        KlavkoEngine::new(layouts, default_settings()).unwrap()
    }

    #[test]
    fn types_through_the_ffi() {
        let e = engine();
        for c in "ghbdsn".chars() {
            assert_eq!(e.type_char(c.to_string()), None);
        }
        let a = e.boundary(" ".into()).unwrap();
        assert_eq!(a.kind, ActionKind::AutoConvert);
        assert_eq!((a.delete, a.insert.as_str()), (6, "привіт "));
        assert_eq!(a.switch_to.as_deref(), Some("uk"));
        assert_eq!(e.current_layout(), "uk");
        assert_eq!(e.backspace().unwrap().kind, ActionKind::Undo);
    }

    #[test]
    fn rejects_bad_layouts() {
        assert!(matches!(
            KlavkoEngine::new(vec![], default_settings()),
            Err(KlavkoError::NoLayouts)
        ));
        let mut spec = builtin_layout("us".into()).unwrap();
        spec.entries[0].code = "Nope".into();
        assert!(matches!(
            KlavkoEngine::new(vec![spec.clone()], default_settings()),
            Err(KlavkoError::UnknownKey { .. })
        ));
        spec.entries[0].code = "Backquote".into();
        spec.entries[0].normal = "ab".into();
        assert!(matches!(
            KlavkoEngine::new(vec![spec], default_settings()),
            Err(KlavkoError::BadCharacter { .. })
        ));
    }

    #[test]
    fn exceptions_and_text_tools() {
        let e = engine();
        e.add_exception("Zeta".into());
        e.add_exception("alpha".into());
        assert_eq!(e.exceptions(), ["alpha", "zeta"]);
        assert_eq!(uk_to_latin("Київ".into()), "Kyiv");
        assert_eq!(change_case("пРИВІТ".into(), CaseMode::Invert), "Привіт");
        assert_eq!(
            e.convert_selection("ghbdsn".into()),
            Some(ConvertedText {
                text: "привіт".into(),
                layout_id: "uk".into()
            })
        );
    }
}

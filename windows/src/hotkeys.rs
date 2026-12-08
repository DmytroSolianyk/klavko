//! Hotkeys: a modifier tapped twice (Shift Shift) or a key with modifiers (Ctrl+Alt+V).
//!
//! Pure logic, fed by the keyboard hook; nothing here calls Windows.

use serde::{Deserialize, Serialize};

/// A modifier key (left and right count as the same).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Win,
}

impl Modifier {
    pub const ALL: [Modifier; 4] = [
        Modifier::Ctrl,
        Modifier::Alt,
        Modifier::Shift,
        Modifier::Win,
    ];

    fn bit(self) -> u8 {
        match self {
            Modifier::Ctrl => 1,
            Modifier::Alt => 2,
            Modifier::Shift => 4,
            Modifier::Win => 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Shift => "Shift",
            Modifier::Win => "Win",
        }
    }
}

/// A set of modifiers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers(u8);

impl Modifiers {
    pub const NONE: Modifiers = Modifiers(0);

    pub fn of(mods: &[Modifier]) -> Self {
        Modifiers(mods.iter().fold(0, |acc, m| acc | m.bit()))
    }

    pub fn contains(self, m: Modifier) -> bool {
        self.0 & m.bit() != 0
    }

    pub fn with(self, m: Modifier, on: bool) -> Self {
        if on {
            Modifiers(self.0 | m.bit())
        } else {
            Modifiers(self.0 & !m.bit())
        }
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn list(self) -> Vec<Modifier> {
        Modifier::ALL
            .into_iter()
            .filter(|m| self.contains(*m))
            .collect()
    }
}

impl Serialize for Modifiers {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.list().serialize(s)
    }
}

impl<'de> Deserialize<'de> for Modifiers {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Modifiers::of(&Vec::<Modifier>::deserialize(d)?))
    }
}

/// A hotkey as stored in the config:
/// `{"kind": "doubleTap", "modifiers": ["shift"]}` or
/// `{"kind": "chord", "modifiers": ["ctrl", "alt"], "key": "KeyV"}`.
/// `key` is a W3C `KeyboardEvent.code` name, so it does not depend on the layout.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Hotkey {
    None,
    DoubleTap { modifiers: Modifiers },
    Chord { modifiers: Modifiers, key: String },
}

impl Hotkey {
    pub fn double_tap(m: Modifier) -> Self {
        Hotkey::DoubleTap {
            modifiers: Modifiers::of(&[m]),
        }
    }

    pub fn chord(mods: &[Modifier], key: &str) -> Self {
        Hotkey::Chord {
            modifiers: Modifiers::of(mods),
            key: key.to_string(),
        }
    }

    /// `Shift Shift`, `Ctrl+Alt+V`, or an empty string.
    pub fn display(&self) -> String {
        match self {
            Hotkey::None => String::new(),
            Hotkey::DoubleTap { modifiers } => {
                let names: Vec<&str> = modifiers.list().iter().map(|m| m.name()).collect();
                let name = names.join("+");
                format!("{name} {name}")
            }
            Hotkey::Chord { modifiers, key } => {
                let mut parts: Vec<String> = modifiers
                    .list()
                    .iter()
                    .map(|m| m.name().to_string())
                    .collect();
                parts.push(key_name(key));
                parts.join("+")
            }
        }
    }
}

/// A key name as printed on a US keyboard: `KeyV` → `V`, `Digit1` → `1`.
pub fn key_name(code: &str) -> String {
    if let Some(rest) = code
        .strip_prefix("Key")
        .or_else(|| code.strip_prefix("Digit"))
    {
        if rest.chars().count() == 1 {
            return rest.to_string();
        }
    }
    let punct = match code {
        "Backquote" => "`",
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backslash" => "\\",
        "Semicolon" => ";",
        "Quote" => "'",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "IntlBackslash" => "\\",
        other => other,
    };
    punct.to_string()
}

/// Everything a hotkey can do (same names as on macOS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HotkeyAction {
    ConvertLastWord,
    ConvertSelection,
    Clipboard,
    CycleCase,
    InvertCase,
    Transliterate,
    SearchWeb,
    Translate,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 8] = [
        HotkeyAction::ConvertLastWord,
        HotkeyAction::ConvertSelection,
        HotkeyAction::Clipboard,
        HotkeyAction::CycleCase,
        HotkeyAction::InvertCase,
        HotkeyAction::Transliterate,
        HotkeyAction::SearchWeb,
        HotkeyAction::Translate,
    ];

    pub fn title(self) -> &'static str {
        match self {
            HotkeyAction::ConvertLastWord => "Convert last word",
            HotkeyAction::ConvertSelection => "Convert selection",
            HotkeyAction::Clipboard => "Clipboard history and paste options",
            HotkeyAction::CycleCase => "Change case: lower → Title → UPPER",
            HotkeyAction::InvertCase => "iNVERT case",
            HotkeyAction::Transliterate => "Transliterate (Київ ↔ Kyiv)",
            HotkeyAction::SearchWeb => "Search in Google",
            HotkeyAction::Translate => "Translate in Google Translate",
        }
    }

    /// Defaults. Double Alt opens the menu bar in Windows apps, so the
    /// selection is converted with Ctrl Ctrl (see docs/windows-plan.md).
    pub fn default_hotkey(self) -> Hotkey {
        use Modifier::{Alt, Ctrl, Shift};
        let ctrl_alt = |key| Hotkey::chord(&[Ctrl, Alt], key);
        match self {
            HotkeyAction::ConvertLastWord => Hotkey::double_tap(Shift),
            HotkeyAction::ConvertSelection => Hotkey::double_tap(Ctrl),
            HotkeyAction::Clipboard => ctrl_alt("KeyV"),
            HotkeyAction::CycleCase => ctrl_alt("KeyC"),
            HotkeyAction::InvertCase => ctrl_alt("KeyI"),
            HotkeyAction::Transliterate => ctrl_alt("KeyL"),
            HotkeyAction::SearchWeb => ctrl_alt("KeyG"),
            HotkeyAction::Translate => ctrl_alt("KeyT"),
        }
    }
}

/// Recognises hotkeys from the hook's key events.
///
/// Feed every key event: [`modifier`](Self::modifier) for modifier keys
/// (auto-repeat included) and [`key_down`](Self::key_down) for the rest.
#[derive(Debug, Default)]
pub struct HotkeyMatcher {
    held: Modifiers,
    /// The modifier pressed alone last time and when it was released.
    last_tap: Option<(Modifier, u64)>,
    /// A modifier pressed alone and not yet released, with no other key since.
    pending: Option<Modifier>,
}

impl HotkeyMatcher {
    /// Two taps within this many milliseconds form a double tap.
    pub const WINDOW_MS: u64 = 350;

    /// Modifiers held right now.
    pub fn held(&self) -> Modifiers {
        self.held
    }

    /// A modifier key went down or up at `time_ms`.
    /// Returns the double-tap hotkey completed by this event, if any.
    pub fn modifier(&mut self, m: Modifier, down: bool, time_ms: u64) -> Option<Hotkey> {
        if down {
            if self.held.contains(m) {
                return None; // auto-repeat
            }
            self.pending = self.held.is_empty().then_some(m);
            self.held = self.held.with(m, true);
            if self.pending.is_none() {
                self.last_tap = None;
            }
            None
        } else {
            self.held = self.held.with(m, false);
            if self.pending.take() != Some(m) {
                self.last_tap = None;
                return None;
            }
            match self.last_tap {
                Some((prev, t)) if prev == m && time_ms.saturating_sub(t) <= Self::WINDOW_MS => {
                    self.last_tap = None;
                    Some(Hotkey::double_tap(m))
                }
                _ => {
                    self.last_tap = Some((m, time_ms));
                    None
                }
            }
        }
    }

    /// A non-modifier key went down. Returns the chord it forms when Ctrl,
    /// Alt or Win is held (it may match no action).
    pub fn key_down(&mut self, code: &str) -> Option<Hotkey> {
        self.pending = None;
        self.last_tap = None;
        let mods = self.held;
        let has_command = [Modifier::Ctrl, Modifier::Alt, Modifier::Win]
            .iter()
            .any(|m| mods.contains(*m));
        has_command.then(|| Hotkey::Chord {
            modifiers: mods,
            key: code.to_string(),
        })
    }

    /// Forget a pending double tap (mouse click, app switch).
    pub fn cancel(&mut self) {
        self.pending = None;
        self.last_tap = None;
    }
}

/// What recording a hotkey in the settings window came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recorded {
    /// Keep listening.
    Pending,
    /// Esc: keep the old hotkey.
    Cancel,
    /// The new hotkey (`Hotkey::None` after Backspace: no hotkey).
    Set(Hotkey),
}

/// Records a hotkey from raw key events: a key with Ctrl, Alt or Win, or a
/// modifier tapped twice. Esc cancels, Backspace clears.
#[derive(Debug, Default)]
pub struct Recorder {
    matcher: HotkeyMatcher,
}

impl Recorder {
    pub fn modifier(&mut self, m: Modifier, down: bool, time_ms: u64) -> Recorded {
        match self.matcher.modifier(m, down, time_ms) {
            Some(h) => Recorded::Set(h),
            None => Recorded::Pending,
        }
    }

    /// A non-modifier key went down; `code` is its W3C code, or `Escape`.
    /// Keys without a code (arrows, F-keys) cannot be part of a hotkey.
    pub fn key_down(&mut self, code: &str) -> Recorded {
        if self.matcher.held().is_empty() {
            match code {
                "Escape" => return Recorded::Cancel,
                "Backspace" => return Recorded::Set(Hotkey::None),
                _ => {}
            }
        }
        if code.is_empty() || code == "Escape" {
            self.matcher.cancel();
            return Recorded::Pending;
        }
        match self.matcher.key_down(code) {
            Some(h) => Recorded::Set(h),
            None => Recorded::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Modifier::*;

    #[test]
    fn display() {
        assert_eq!(Hotkey::double_tap(Shift).display(), "Shift Shift");
        assert_eq!(Hotkey::chord(&[Alt, Ctrl], "KeyV").display(), "Ctrl+Alt+V");
        assert_eq!(Hotkey::chord(&[Win], "Slash").display(), "Win+/");
        assert_eq!(Hotkey::None.display(), "");
    }

    #[test]
    fn json_format() {
        let h = Hotkey::chord(&[Ctrl, Alt], "KeyV");
        let json = serde_json::to_string(&h).unwrap();
        assert_eq!(
            json,
            r#"{"kind":"chord","modifiers":["ctrl","alt"],"key":"KeyV"}"#
        );
        assert_eq!(serde_json::from_str::<Hotkey>(&json).unwrap(), h);
        assert_eq!(
            serde_json::from_str::<Hotkey>(r#"{"kind":"none"}"#).unwrap(),
            Hotkey::None
        );
    }

    #[test]
    fn double_tap() {
        let mut m = HotkeyMatcher::default();
        assert_eq!(m.modifier(Shift, true, 0), None);
        assert_eq!(m.modifier(Shift, true, 30), None, "auto-repeat");
        assert_eq!(m.modifier(Shift, false, 80), None);
        assert_eq!(m.modifier(Shift, true, 150), None);
        assert_eq!(
            m.modifier(Shift, false, 200),
            Some(Hotkey::double_tap(Shift))
        );
        // A third tap starts over.
        m.modifier(Shift, true, 250);
        assert_eq!(m.modifier(Shift, false, 300), None);
    }

    #[test]
    fn double_tap_too_slow_or_interrupted() {
        let mut m = HotkeyMatcher::default();
        m.modifier(Shift, true, 0);
        m.modifier(Shift, false, 50);
        m.modifier(Shift, true, 900);
        assert_eq!(m.modifier(Shift, false, 950), None, "too slow");

        // Shift+A in between: typing a capital letter is not a tap.
        m.modifier(Shift, true, 1000);
        assert_eq!(m.key_down("KeyA"), None);
        m.modifier(Shift, false, 1050);
        m.modifier(Shift, true, 1100);
        assert_eq!(m.modifier(Shift, false, 1150), None);

        // Different modifiers do not combine.
        m.modifier(Ctrl, true, 2000);
        m.modifier(Ctrl, false, 2050);
        m.modifier(Shift, true, 2100);
        assert_eq!(m.modifier(Shift, false, 2150), None);
    }

    #[test]
    fn chords() {
        let mut m = HotkeyMatcher::default();
        m.modifier(Ctrl, true, 0);
        m.modifier(Alt, true, 10);
        assert_eq!(
            m.key_down("KeyV"),
            Some(Hotkey::chord(&[Ctrl, Alt], "KeyV"))
        );
        m.modifier(Alt, false, 50);
        m.modifier(Ctrl, false, 60);
        m.modifier(Shift, true, 100);
        assert_eq!(m.key_down("KeyA"), None, "Shift alone is typing");
    }

    #[test]
    fn recorder() {
        let mut r = Recorder::default();
        assert_eq!(r.key_down("KeyV"), Recorded::Pending, "no modifier");
        assert_eq!(r.modifier(Modifier::Ctrl, true, 0), Recorded::Pending);
        assert_eq!(r.modifier(Modifier::Alt, true, 10), Recorded::Pending);
        assert_eq!(
            r.key_down("KeyV"),
            Recorded::Set(Hotkey::chord(&[Modifier::Ctrl, Modifier::Alt], "KeyV"))
        );

        let mut r = Recorder::default();
        r.modifier(Modifier::Shift, true, 0);
        r.modifier(Modifier::Shift, false, 50);
        r.modifier(Modifier::Shift, true, 150);
        assert_eq!(
            r.modifier(Modifier::Shift, false, 200),
            Recorded::Set(Hotkey::double_tap(Modifier::Shift))
        );

        let mut r = Recorder::default();
        assert_eq!(r.key_down("Escape"), Recorded::Cancel);
        assert_eq!(r.key_down("Backspace"), Recorded::Set(Hotkey::None));
        r.modifier(Modifier::Ctrl, true, 0);
        assert_eq!(
            r.key_down(""),
            Recorded::Pending,
            "Ctrl+F5 is not supported"
        );
        assert_eq!(
            r.key_down("Backspace"),
            Recorded::Set(Hotkey::chord(&[Modifier::Ctrl], "Backspace"))
        );
    }
}

//! User settings in `%APPDATA%\Klavko\config.json`.
//!
//! The format is shared with macOS (`SettingsStore.swift`), so a config file can move
//! between systems. Hotkeys are platform-specific: macOS keeps them in `hotkeys`,
//! Windows in `windowsHotkeys`. Fields this version does not know are kept as they are.
//!
//! Never contains typed text (see PRIVACY.md): only preferences, exception words and snippets.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use klavko_core::{Lang, Sensitivity};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::hotkeys::{Hotkey, HotkeyAction};

/// How eagerly unknown words get converted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SensitivityLevel {
    Cautious,
    #[default]
    Normal,
    Eager,
}

impl SensitivityLevel {
    pub fn engine_value(self) -> Sensitivity {
        match self {
            SensitivityLevel::Cautious => Sensitivity::Cautious,
            SensitivityLevel::Normal => Sensitivity::Normal,
            SensitivityLevel::Eager => Sensitivity::Eager,
        }
    }
}

/// Two layouts to convert between, by layout id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pair {
    pub first: String,
    pub second: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub auto_convert: bool,
    pub fix_inverted_caps: bool,
    pub fix_two_initial_caps: bool,
    pub learn_after_undos: u32,
    #[serde(deserialize_with = "lenient")]
    pub sensitivity: SensitivityLevel,
    /// `None`: pair the first English layout with every other one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pairs: Option<Vec<Pair>>,
    /// Windows hotkeys by action; missing actions use their defaults.
    pub windows_hotkeys: BTreeMap<String, Hotkey>,
    pub show_indicator: bool,
    pub play_sounds: bool,
    pub clipboard_history: bool,
    /// Look for a new version once a day (off: only when the user asks).
    pub check_updates: bool,
    /// Apps where Klavko does nothing: `.exe` names on Windows, bundle ids on macOS.
    pub excluded_apps: Vec<String>,
    pub exceptions: Vec<String>,
    /// Abbreviation → text.
    pub snippets: BTreeMap<String, String>,
    /// Everything else (e.g. macOS `hotkeys`), written back unchanged.
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            auto_convert: true,
            fix_inverted_caps: true,
            fix_two_initial_caps: true,
            learn_after_undos: 2,
            sensitivity: SensitivityLevel::Normal,
            pairs: None,
            windows_hotkeys: BTreeMap::new(),
            show_indicator: true,
            play_sounds: true,
            clipboard_history: true,
            check_updates: false,
            excluded_apps: Vec::new(),
            exceptions: Vec::new(),
            snippets: BTreeMap::new(),
            other: Map::new(),
        }
    }
}

/// An unknown sensitivity value falls back to the default, like on macOS.
fn lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SensitivityLevel, D::Error> {
    Ok(SensitivityLevel::deserialize(Value::deserialize(d)?).unwrap_or_default())
}

fn action_key(action: HotkeyAction) -> String {
    match serde_json::to_value(action) {
        Ok(Value::String(s)) => s,
        _ => unreachable!("actions serialize as strings"),
    }
}

impl Config {
    pub fn hotkey(&self, action: HotkeyAction) -> Hotkey {
        self.windows_hotkeys
            .get(&action_key(action))
            .cloned()
            .unwrap_or_else(|| action.default_hotkey())
    }

    /// Assigns `hotkey` to `action` and takes it away from any other action.
    pub fn set_hotkey(&mut self, hotkey: Hotkey, action: HotkeyAction) {
        if hotkey != Hotkey::None {
            for other in HotkeyAction::ALL {
                if other != action && self.hotkey(other) == hotkey {
                    self.windows_hotkeys.insert(action_key(other), Hotkey::None);
                }
            }
        }
        if hotkey == action.default_hotkey() {
            self.windows_hotkeys.remove(&action_key(action));
        } else {
            self.windows_hotkeys.insert(action_key(action), hotkey);
        }
    }

    /// The action bound to `hotkey`, if any.
    pub fn action_for(&self, hotkey: &Hotkey) -> Option<HotkeyAction> {
        if *hotkey == Hotkey::None {
            return None;
        }
        HotkeyAction::ALL
            .into_iter()
            .find(|a| self.hotkey(*a) == *hotkey)
    }

    /// Layout pairs to use with the installed layouts `(id, language)`.
    /// Configured pairs whose layouts are not installed are skipped; if none is
    /// left, the automatic pairs are used.
    pub fn active_pairs(&self, layouts: &[(String, Lang)]) -> Vec<(String, String)> {
        let installed = |id: &str| layouts.iter().any(|(l, _)| l == id);
        let configured: Vec<(String, String)> = self
            .pairs
            .iter()
            .flatten()
            .filter(|p| installed(&p.first) && installed(&p.second))
            .map(|p| (p.first.clone(), p.second.clone()))
            .collect();
        if !configured.is_empty() {
            return configured;
        }
        auto_pairs(layouts)
    }

    /// Engine settings for the installed layouts.
    pub fn engine_settings(&self, layouts: &[(String, Lang)]) -> klavko_core::Settings {
        klavko_core::Settings {
            pairs: self.active_pairs(layouts),
            auto_convert: self.auto_convert,
            fix_inverted_caps: self.fix_inverted_caps,
            fix_two_initial_caps: self.fix_two_initial_caps,
            learn_after_undos: self.learn_after_undos,
            sensitivity: self.sensitivity.engine_value(),
            snippets: self
                .snippets
                .iter()
                .map(|(a, t)| (a.clone(), t.clone()))
                .collect(),
        }
    }

    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("config serializes")
    }

    /// `%APPDATA%\Klavko\config.json`.
    pub fn default_path() -> Option<PathBuf> {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Klavko").join("config.json"))
    }

    /// Loads the settings; defaults if there is no file. A file that cannot be
    /// read is moved aside to `config.broken.json`, so saving does not lose it.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        match Self::from_json(&text) {
            Ok(c) => c,
            Err(_) => {
                let broken = path.with_file_name("config.broken.json");
                let _ = fs::remove_file(&broken);
                let _ = fs::rename(path, &broken);
                Self::default()
            }
        }
    }

    /// Writes the file atomically (temporary file, then rename).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, self.to_json())?;
        fs::rename(&tmp, path)
    }
}

/// Pairs the user can turn on: every English layout with every other one.
pub fn possible_pairs(layouts: &[(String, Lang)]) -> Vec<(String, String)> {
    layouts
        .iter()
        .filter(|(_, lang)| *lang == Lang::En)
        .flat_map(|(en, _)| {
            layouts
                .iter()
                .filter(|(_, lang)| *lang != Lang::En)
                .map(move |(id, _)| (en.clone(), id.clone()))
        })
        .collect()
}

impl Config {
    /// Turns a pair on or off; the choice is kept from then on (not the automatic pairs).
    pub fn set_pair(&mut self, layouts: &[(String, Lang)], pair: &(String, String), on: bool) {
        let mut pairs: Vec<Pair> = self
            .active_pairs(layouts)
            .into_iter()
            .filter(|p| p != pair)
            .map(|(first, second)| Pair { first, second })
            .collect();
        if on {
            pairs.push(Pair {
                first: pair.0.clone(),
                second: pair.1.clone(),
            });
        }
        self.pairs = Some(pairs);
    }
}

/// The first English layout paired with every other layout.
pub fn auto_pairs(layouts: &[(String, Lang)]) -> Vec<(String, String)> {
    let Some((en, _)) = layouts.iter().find(|(_, lang)| *lang == Lang::En) else {
        return Vec::new();
    };
    layouts
        .iter()
        .filter(|(id, _)| id != en)
        .map(|(id, _)| (en.clone(), id.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkeys::Modifier::{Alt, Ctrl, Shift};

    const FIXTURE: &str = include_str!("../../fixtures/config.json");

    fn layouts() -> Vec<(String, Lang)> {
        vec![
            ("en".into(), Lang::En),
            ("uk".into(), Lang::Uk),
            ("ru".into(), Lang::Ru),
        ]
    }

    #[test]
    fn reads_the_shared_fixture() {
        let c = Config::from_json(FIXTURE).unwrap();
        assert!(!c.auto_convert);
        assert_eq!(c.learn_after_undos, 3);
        assert_eq!(c.sensitivity, SensitivityLevel::Eager);
        assert_eq!(c.exceptions, vec!["klavko"]);
        assert_eq!(
            c.snippets.get(";sig").map(String::as_str),
            Some("Klavko team")
        );
        assert_eq!(c.pairs.as_ref().unwrap()[0].second, "uk");
        assert_eq!(c.hotkey(HotkeyAction::CycleCase), Hotkey::None);
        // macOS hotkeys are kept for the round trip.
        assert!(c.other.contains_key("hotkeys"));
    }

    #[test]
    fn round_trip_keeps_everything() {
        let c = Config::from_json(FIXTURE).unwrap();
        let again: Value = serde_json::from_str(&c.to_json()).unwrap();
        let original: Value = serde_json::from_str(FIXTURE).unwrap();
        assert_eq!(again, original);
    }

    #[test]
    fn old_or_partial_files_use_defaults() {
        let c = Config::from_json(r#"{"autoConvert": false, "sensitivity": "wild"}"#).unwrap();
        assert!(!c.auto_convert);
        assert_eq!(c.sensitivity, SensitivityLevel::Normal);
        assert_eq!(c.learn_after_undos, 2);
        assert_eq!(c.pairs, None);
        assert_eq!(
            c.hotkey(HotkeyAction::Clipboard),
            Hotkey::chord(&[Ctrl, Alt], "KeyV")
        );
        assert!(Config::from_json("{}").unwrap() == Config::default());
    }

    #[test]
    fn hotkey_moves_from_its_old_action() {
        let mut c = Config::default();
        let chord = Hotkey::chord(&[Ctrl, Alt], "KeyC");
        c.set_hotkey(chord.clone(), HotkeyAction::Transliterate);
        assert_eq!(c.action_for(&chord), Some(HotkeyAction::Transliterate));
        assert_eq!(c.hotkey(HotkeyAction::CycleCase), Hotkey::None);
        // Back to the default: the override disappears.
        c.set_hotkey(Hotkey::double_tap(Shift), HotkeyAction::ConvertLastWord);
        assert!(!c.windows_hotkeys.contains_key("convertLastWord"));
    }

    #[test]
    fn pairs() {
        let mut c = Config::default();
        assert_eq!(
            c.active_pairs(&layouts()),
            vec![("en".into(), "uk".into()), ("en".into(), "ru".into())]
        );
        c.pairs = Some(vec![
            Pair {
                first: "en".into(),
                second: "ru".into(),
            },
            Pair {
                first: "en".into(),
                second: "missing".into(),
            },
        ]);
        assert_eq!(c.active_pairs(&layouts()), vec![("en".into(), "ru".into())]);
        assert!(auto_pairs(&[("uk".into(), Lang::Uk)]).is_empty());
    }

    #[test]
    fn load_and_save() {
        let dir = std::env::temp_dir().join(format!("klavko-config-test-{}", std::process::id()));
        let path = dir.join("config.json");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(Config::load(&path), Config::default());

        let mut c = Config::default();
        c.exceptions.push("test".into());
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path), c);

        fs::write(&path, "not json").unwrap();
        assert_eq!(Config::load(&path), Config::default());
        assert!(dir.join("config.broken.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn choosing_pairs() {
        let layouts = vec![
            ("us".to_string(), Lang::En),
            ("uk".to_string(), Lang::Uk),
            ("ru".to_string(), Lang::Ru),
        ];
        let p = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(possible_pairs(&layouts), [p("us", "uk"), p("us", "ru")]);
        let mut c = Config::default();
        assert_eq!(c.active_pairs(&layouts), [p("us", "uk"), p("us", "ru")]);
        c.set_pair(&layouts, &p("us", "ru"), false);
        assert_eq!(c.active_pairs(&layouts), [p("us", "uk")]);
        c.set_pair(&layouts, &p("us", "ru"), true);
        assert_eq!(c.active_pairs(&layouts), [p("us", "uk"), p("us", "ru")]);
    }
}

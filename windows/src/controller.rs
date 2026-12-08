//! Turns key events from the hook into engine inputs and commands for the shell.
//!
//! Pure logic (no Windows calls), so the whole typing path is tested on every OS:
//! the hook classifies a key, the controller decides, the shell executes.

use std::collections::{HashMap, HashSet};

use klavko_core::{Action, Engine, Input, Key, Layout, Stroke};

use crate::config::Config;
use crate::hotkeys::{Hotkey, HotkeyAction, HotkeyMatcher, Modifier};
use crate::vk::KeyClass;

/// What is known about the focused text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Normal,
    /// A password field: Klavko does nothing.
    Password,
    /// Focus just changed and the password check has not answered yet:
    /// characters are followed, but nothing is retyped.
    Checking,
}

/// One key event from the hook.
#[derive(Debug, Clone)]
pub struct KeyEvent {
    pub class: KeyClass,
    pub down: bool,
    pub time_ms: u64,
    /// Caps Lock is on.
    pub caps_lock: bool,
    /// Layout id of the foreground window right now.
    pub layout: String,
    /// Not paused and not in an excluded app.
    pub enabled: bool,
    pub field: Field,
}

/// What the shell must do after the event.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Carry out an engine action (retype, switch layout, persist a learned exception).
    Run(Action),
    /// A hotkey other than "convert last word" (selection tools, clipboard).
    Hotkey(HotkeyAction),
    /// The foreground layout changed (update the tray icon).
    LayoutChanged(String),
}

#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    /// Swallow the key event.
    pub consume: bool,
    pub commands: Vec<Command>,
}

/// After Klavko asks a window to switch layout, the window may report the old
/// layout for a moment. Within this time that report is ignored.
const SWITCH_GRACE_MS: u64 = 1000;

struct PendingSwitch {
    from: String,
    until_ms: u64,
}

pub struct Controller {
    engine: Engine,
    layouts: Vec<Layout>,
    config: Config,
    matcher: HotkeyMatcher,
    current: String,
    pending_switch: Option<PendingSwitch>,
    /// Keys that type a character with AltGr (= Ctrl+Alt), by layout id.
    altgr: HashMap<String, HashSet<Key>>,
}

impl Controller {
    /// `layouts` are the installed layouts Klavko handles; at least one.
    pub fn new(layouts: Vec<Layout>, config: Config) -> Self {
        let mut engine = Engine::new(layouts.clone(), config.engine_settings(&ids(&layouts)));
        for word in &config.exceptions {
            engine.add_exception(word);
        }
        let current = layouts
            .first()
            .map(|l| l.id().to_string())
            .unwrap_or_default();
        Self {
            engine,
            layouts,
            config,
            matcher: HotkeyMatcher::default(),
            current,
            pending_switch: None,
            altgr: HashMap::new(),
        }
    }

    /// Keys that type a character with AltGr in this layout. Ctrl+Alt hotkeys on
    /// these keys are left alone, so the characters can still be typed
    /// (e.g. Polish AltGr+C = ć).
    pub fn set_altgr_keys(&mut self, layout: &str, keys: HashSet<Key>) {
        self.altgr.insert(layout.to_string(), keys);
    }

    /// A separate engine with the same layouts and settings, for selection
    /// tools that run on another thread.
    pub fn selection_engine(&self) -> Engine {
        let mut e = Engine::new(
            self.layouts.clone(),
            self.config.engine_settings(&ids(&self.layouts)),
        );
        e.handle(Input::LayoutChanged(self.current.clone()));
        e
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Applies changed settings (exceptions included).
    pub fn set_config(&mut self, config: Config) {
        self.engine
            .set_settings(config.engine_settings(&ids(&self.layouts)));
        for word in &self.config.exceptions {
            if !config.exceptions.contains(word) {
                self.engine.remove_exception(word);
            }
        }
        for word in &config.exceptions {
            self.engine.add_exception(word);
        }
        self.config = config;
    }

    /// Replaces the layouts (the user installed or removed one).
    pub fn set_layouts(&mut self, layouts: Vec<Layout>) {
        let current = self.current.clone();
        let altgr = std::mem::take(&mut self.altgr);
        *self = Self::new(layouts, self.config.clone());
        self.altgr = altgr;
        self.engine.handle(Input::LayoutChanged(current.clone()));
        self.current = current;
    }

    pub fn has_layout(&self, id: &str) -> bool {
        self.layouts.iter().any(|l| l.id() == id)
    }

    /// The layout Klavko believes is active.
    pub fn current_layout(&self) -> &str {
        &self.current
    }

    /// Mouse click, app or focus change: forget the word and any half-typed hotkey.
    pub fn reset(&mut self) {
        self.engine.handle(Input::Reset);
        self.matcher.cancel();
    }

    pub fn key(&mut self, ev: &KeyEvent) -> Outcome {
        let mut out = Outcome::default();
        self.sync_layout(&ev.layout, ev.time_ms, &mut out);

        if let KeyClass::Modifier(m) = ev.class {
            if let Some(hotkey) = self.matcher.modifier(m, ev.down, ev.time_ms) {
                if let Some(action) = self.config.action_for(&hotkey) {
                    if ev.enabled && ev.field != Field::Password {
                        self.hotkey(action, ev.time_ms, &mut out);
                    }
                }
            }
            // Never swallow modifiers: the system would think they are still held.
            out.consume = false;
            return out;
        }
        if !ev.down {
            return out;
        }

        let chord = self.matcher.key_down(&key_code(ev.class));
        if let Some(chord) = chord {
            let typing = self.is_altgr_char(&chord, ev.class);
            if let Some(action) = self.config.action_for(&chord).filter(|_| !typing) {
                if ev.enabled && ev.field != Field::Password {
                    out.consume = true;
                    self.hotkey(action, ev.time_ms, &mut out);
                    return out;
                }
            }
            // Shortcuts (Ctrl+C) and AltGr characters are not typing. The word
            // they interrupt is left alone: whole word or nothing.
            self.engine.handle(if typing {
                Input::UnknownChar
            } else {
                Input::Shortcut
            });
            return out;
        }

        if !ev.enabled || ev.field == Field::Password {
            self.engine.handle(Input::Reset);
            return out;
        }

        let input = match ev.class {
            KeyClass::Char(key) => match self.char_for(key, ev.caps_lock) {
                Some(c) => Input::Char(c),
                // A dead key or a key the layout tables do not know.
                None => Input::UnknownChar,
            },
            KeyClass::Boundary(c) => Input::Boundary(c),
            KeyClass::Backspace => Input::Backspace,
            KeyClass::Reset => Input::Reset,
            KeyClass::Ignore | KeyClass::Modifier(_) => return out,
        };
        // Until the password check answers, nothing is retyped.
        let retypes = matches!(input, Input::Boundary(_) | Input::Backspace);
        if retypes && ev.field == Field::Checking {
            self.engine.handle(Input::Reset);
            return out;
        }
        if let Some(action) = self.engine.handle(input) {
            self.accept(action, ev.time_ms, &mut out);
        }
        out
    }

    fn hotkey(&mut self, action: HotkeyAction, time_ms: u64, out: &mut Outcome) {
        if action == HotkeyAction::ConvertLastWord {
            if let Some(a) = self.engine.handle(Input::ConvertLastWord) {
                self.accept(a, time_ms, out);
            }
        } else {
            self.engine.handle(Input::Reset);
            out.commands.push(Command::Hotkey(action));
        }
    }

    fn accept(&mut self, action: Action, time_ms: u64, out: &mut Outcome) {
        if let Some(target) = &action.switch_to {
            if *target != self.current {
                self.pending_switch = Some(PendingSwitch {
                    from: std::mem::replace(&mut self.current, target.clone()),
                    until_ms: time_ms + SWITCH_GRACE_MS,
                });
                out.commands.push(Command::LayoutChanged(target.clone()));
            }
        }
        if let Some(word) = &action.learned_exception {
            if !self.config.exceptions.contains(word) {
                self.config.exceptions.push(word.clone());
            }
        }
        out.consume |= action.consume_key;
        out.commands.push(Command::Run(action));
    }

    fn sync_layout(&mut self, layout: &str, time_ms: u64, out: &mut Outcome) {
        if layout == self.current || layout.is_empty() {
            if layout == self.current {
                self.pending_switch = None;
            }
            return;
        }
        if let Some(p) = &self.pending_switch {
            if p.from == layout && time_ms <= p.until_ms {
                return; // the window has not switched yet
            }
        }
        self.pending_switch = None;
        self.current = layout.to_string();
        self.engine.handle(Input::LayoutChanged(layout.to_string()));
        out.commands
            .push(Command::LayoutChanged(layout.to_string()));
    }

    /// Ctrl+Alt+key that types a character in the current layout (AltGr).
    fn is_altgr_char(&self, chord: &Hotkey, class: KeyClass) -> bool {
        let (Hotkey::Chord { modifiers, .. }, KeyClass::Char(key)) = (chord, class) else {
            return false;
        };
        modifiers.contains(Modifier::Ctrl)
            && modifiers.contains(Modifier::Alt)
            && !modifiers.contains(Modifier::Win)
            && self
                .altgr
                .get(&self.current)
                .is_some_and(|keys| keys.contains(&key))
    }

    /// The character a key types in the current layout, with Shift and Caps Lock.
    fn char_for(&self, key: klavko_core::Key, caps_lock: bool) -> Option<char> {
        let layout = self.layouts.iter().find(|l| l.id() == self.current)?;
        let shift = self.matcher.held().contains(Modifier::Shift);
        let letter = layout
            .char_for(Stroke::new(key, false))
            .is_some_and(char::is_alphabetic);
        layout.char_for(Stroke::new(key, shift ^ (caps_lock && letter)))
    }
}

fn ids(layouts: &[Layout]) -> Vec<(String, klavko_core::Lang)> {
    layouts
        .iter()
        .map(|l| (l.id().to_string(), l.lang()))
        .collect()
}

/// Key name for chords (`KeyV`, `Space`, …).
/// W3C code of a key for hotkeys (`KeyV`, `Space`); empty for other keys.
pub fn key_code(class: KeyClass) -> String {
    match class {
        KeyClass::Char(k) => k.code().to_string(),
        KeyClass::Boundary(' ') => "Space".into(),
        KeyClass::Boundary('\t') => "Tab".into(),
        KeyClass::Boundary(_) => "Enter".into(),
        KeyClass::Backspace => "Backspace".into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klavko_core::{ActionKind, Key};

    struct Sim {
        c: Controller,
        t: u64,
        layout: String,
        field: Field,
        enabled: bool,
        caps: bool,
    }

    impl Sim {
        fn new() -> Self {
            let layouts = vec![Layout::us(), Layout::ukrainian(), Layout::russian()];
            Self {
                c: Controller::new(layouts, Config::default()),
                t: 0,
                layout: "us".into(),
                field: Field::Normal,
                enabled: true,
                caps: false,
            }
        }

        fn ev(&mut self, class: KeyClass, down: bool) -> Outcome {
            self.t += 40;
            let ev = KeyEvent {
                class,
                down,
                time_ms: self.t,
                caps_lock: self.caps,
                layout: self.layout.clone(),
                enabled: self.enabled,
                field: self.field,
            };
            self.c.key(&ev)
        }

        fn press(&mut self, class: KeyClass) -> Outcome {
            let o = self.ev(class, true);
            self.ev(class, false);
            o
        }

        fn type_keys(&mut self, keys: &[Key]) {
            for &k in keys {
                assert_eq!(self.press(KeyClass::Char(k)), Outcome::default());
            }
        }

        fn space(&mut self) -> Outcome {
            self.press(KeyClass::Boundary(' '))
        }
    }

    const GHBDSN: [Key; 6] = [
        Key::KeyG,
        Key::KeyH,
        Key::KeyB,
        Key::KeyD,
        Key::KeyS,
        Key::KeyN,
    ];

    fn run(o: &Outcome) -> Option<&Action> {
        o.commands.iter().find_map(|c| match c {
            Command::Run(a) => Some(a),
            _ => None,
        })
    }

    #[test]
    fn auto_converts_and_switches_layout() {
        let mut s = Sim::new();
        s.type_keys(&GHBDSN);
        let o = s.space();
        assert!(o.consume);
        let a = run(&o).unwrap();
        assert_eq!((a.delete, a.insert.as_str()), (6, "привіт "));
        assert!(o.commands.contains(&Command::LayoutChanged("uk".into())));
        assert_eq!(s.c.current_layout(), "uk");

        // The window still reports "us" for a moment: ignored.
        let o = s.press(KeyClass::Char(Key::KeyD));
        assert!(o.commands.is_empty());
        assert_eq!(s.c.current_layout(), "uk");
        // Then it catches up.
        s.layout = "uk".into();
        assert!(s.press(KeyClass::Char(Key::KeyF)).commands.is_empty());
    }

    #[test]
    fn backspace_undoes() {
        let mut s = Sim::new();
        s.type_keys(&GHBDSN);
        s.space();
        s.layout = "uk".into();
        let o = s.press(KeyClass::Backspace);
        assert_eq!(run(&o).unwrap().insert, "ghbdsn ");
        assert!(o.consume);
    }

    #[test]
    fn shift_and_caps_lock() {
        let mut s = Sim::new();
        s.ev(KeyClass::Modifier(Modifier::Shift), true);
        s.press(KeyClass::Char(Key::KeyG));
        s.ev(KeyClass::Modifier(Modifier::Shift), false);
        s.type_keys(&GHBDSN[1..]);
        assert_eq!(run(&s.space()).unwrap().insert, "Привіт ");

        let mut s = Sim::new();
        s.caps = true;
        s.type_keys(&GHBDSN);
        // Caps Lock typed ПРИВІТ in the wrong layout; converted, case kept.
        assert_eq!(run(&s.space()).unwrap().insert, "ПРИВІТ ");
    }

    #[test]
    fn double_shift_converts_last_word() {
        let mut s = Sim::new();
        s.c.set_config(Config {
            auto_convert: false,
            ..Config::default()
        });
        s.type_keys(&GHBDSN);
        assert!(s.space().commands.is_empty());
        let shift = KeyClass::Modifier(Modifier::Shift);
        s.press(shift);
        s.ev(shift, true);
        let o = s.ev(shift, false);
        let a = run(&o).unwrap();
        assert_eq!(a.kind, ActionKind::Manual);
        assert_eq!(a.insert, "привіт ");
        assert!(!o.consume, "modifier events pass through");
    }

    #[test]
    fn chords_and_shortcuts() {
        let mut s = Sim::new();
        let ctrl = KeyClass::Modifier(Modifier::Ctrl);
        let alt = KeyClass::Modifier(Modifier::Alt);
        s.ev(ctrl, true);
        s.ev(alt, true);
        let o = s.ev(KeyClass::Char(Key::KeyV), true);
        assert!(o.consume);
        assert_eq!(o.commands, vec![Command::Hotkey(HotkeyAction::Clipboard)]);
        s.ev(alt, false);
        // Ctrl+C is a shortcut, not typing: passes and forgets the word.
        s.type_keys(&GHBDSN);
        let o = s.ev(KeyClass::Char(Key::KeyC), true);
        assert_eq!(o, Outcome::default());
        s.ev(ctrl, false);
        assert_eq!(s.space(), Outcome::default());
    }

    #[test]
    fn whole_word_or_nothing() {
        let ctrl = KeyClass::Modifier(Modifier::Ctrl);
        let alt = KeyClass::Modifier(Modifier::Alt);

        // Ctrl+V in the middle of a word: its end is not converted alone.
        let mut s = Sim::new();
        s.type_keys(&GHBDSN[..3]);
        s.ev(ctrl, true);
        s.ev(KeyClass::Char(Key::KeyV), true);
        s.ev(ctrl, false);
        s.type_keys(&GHBDSN[3..]);
        assert_eq!(s.space(), Outcome::default());

        // An AltGr character in the middle of a word.
        let mut s = Sim::new();
        s.c.set_altgr_keys("us", HashSet::from([Key::KeyE]));
        s.type_keys(&GHBDSN[..3]);
        s.ev(ctrl, true);
        s.ev(alt, true);
        s.ev(KeyClass::Char(Key::KeyE), true);
        s.ev(alt, false);
        s.ev(ctrl, false);
        s.type_keys(&GHBDSN[3..]);
        assert_eq!(s.space(), Outcome::default());

        // Backspace over an accidental space: the whole word is converted.
        let mut s = Sim::new();
        s.type_keys(&GHBDSN[..3]);
        assert_eq!(s.space(), Outcome::default());
        assert_eq!(s.press(KeyClass::Backspace), Outcome::default());
        s.type_keys(&GHBDSN[3..]);
        let a = run(&s.space()).map(|a| (a.delete, a.insert.clone()));
        assert_eq!(a, Some((6, "привіт ".to_string())));
    }

    #[test]
    fn altgr_characters_win_over_hotkeys() {
        let mut s = Sim::new();
        s.c.set_altgr_keys("us", HashSet::from([Key::KeyC]));
        let ctrl = KeyClass::Modifier(Modifier::Ctrl);
        let alt = KeyClass::Modifier(Modifier::Alt);
        s.ev(ctrl, true);
        s.ev(alt, true);
        assert_eq!(s.ev(KeyClass::Char(Key::KeyC), true), Outcome::default());
        let o = s.ev(KeyClass::Char(Key::KeyL), true);
        assert_eq!(
            o.commands,
            vec![Command::Hotkey(HotkeyAction::Transliterate)]
        );
    }

    #[test]
    fn exceptions_from_the_config_are_respected() {
        let config = Config {
            exceptions: vec!["ghbdsn".into()],
            ..Config::default()
        };
        let layouts = vec![Layout::us(), Layout::ukrainian()];
        let mut s = Sim::new();
        s.c = Controller::new(layouts, config);
        s.type_keys(&GHBDSN);
        assert_eq!(s.space(), Outcome::default());

        // Removed in the settings: converted again.
        s.c.set_config(Config::default());
        s.type_keys(&GHBDSN);
        assert_ne!(s.space(), Outcome::default());
    }

    #[test]
    fn snippets_expand() {
        let mut s = Sim::new();
        let mut config = Config::default();
        config.snippets.insert(";kl".into(), "Klavko".into());
        s.c.set_config(config);
        s.type_keys(&[Key::Semicolon, Key::KeyK, Key::KeyL]);
        let o = s.space();
        assert_eq!(run(&o).unwrap().insert, "Klavko ");
        assert!(o.consume);
    }

    #[test]
    fn selection_engine_follows_the_current_layout() {
        let mut s = Sim::new();
        s.layout = "uk".into();
        s.press(KeyClass::Char(Key::KeyA));
        let e = s.c.selection_engine();
        assert_eq!(e.current_layout(), "uk");
    }

    #[test]
    fn password_fields_paused_and_excluded_apps() {
        for setup in [
            |s: &mut Sim| s.field = Field::Password,
            |s: &mut Sim| s.enabled = false,
        ] {
            let mut s = Sim::new();
            setup(&mut s);
            s.type_keys(&GHBDSN);
            assert_eq!(s.space(), Outcome::default());
            let shift = KeyClass::Modifier(Modifier::Shift);
            s.press(shift);
            s.ev(shift, true);
            assert_eq!(s.ev(shift, false), Outcome::default(), "no hotkeys either");
        }
    }

    #[test]
    fn nothing_is_retyped_while_the_field_is_being_checked() {
        let mut s = Sim::new();
        s.field = Field::Checking;
        s.type_keys(&GHBDSN);
        assert_eq!(s.space(), Outcome::default());
        s.field = Field::Normal;
        s.type_keys(&GHBDSN);
        assert!(run(&s.space()).is_some());
    }

    #[test]
    fn layout_changed_by_the_user() {
        let mut s = Sim::new();
        s.layout = "uk".into();
        let o = s.press(KeyClass::Char(Key::KeyG));
        assert_eq!(o.commands, vec![Command::LayoutChanged("uk".into())]);
        // пщщв typed in Ukrainian is "good" in English.
        s.type_keys(&[Key::KeyO, Key::KeyO, Key::KeyD]);
        assert_eq!(run(&s.space()).unwrap().insert, "good ");
    }

    #[test]
    fn learned_exceptions_go_to_the_config() {
        let mut s = Sim::new();
        for _ in 0..2 {
            s.layout = "us".into();
            s.c.reset();
            s.type_keys(&GHBDSN);
            s.space();
            s.layout = "uk".into();
            s.press(KeyClass::Backspace);
        }
        assert_eq!(s.c.config().exceptions, vec!["ghbdsn".to_string()]);
    }
}

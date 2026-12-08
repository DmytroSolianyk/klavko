//! `klavko --self-test` and `klavko --diagnose`: check the real Windows layout
//! tables and the engine without any user interaction. Used by CI.

use std::process::ExitCode;

use klavko_core::{Engine, Input, Key, Lang, Layout, Stroke};

use super::layouts::{self, Loaded};
use crate::config::Config;
use crate::hotkeys::{Hotkey, HotkeyAction, HotkeyMatcher, Modifier};
use crate::output::{steps, Step};
use crate::resources::{ICON_ID, RT_GROUP_ICON, RT_VERSION};

struct Checks {
    failures: usize,
}

impl Checks {
    fn expect(&mut self, name: &str, ok: bool) {
        println!("{} {name}", if ok { "ok  " } else { "FAIL" });
        if !ok {
            self.failures += 1;
        }
    }
}

fn ch(layout: &Layout, key: Key, shift: bool) -> Option<char> {
    layout.char_for(Stroke::new(key, shift))
}

pub fn run() -> ExitCode {
    let mut t = Checks { failures: 0 };

    // Load US, Ukrainian (Enhanced) and Russian; unloaded again on return.
    let loaded: Vec<Option<Loaded>> = ["00000409", "00020422", "00000419"]
        .iter()
        .map(|klid| Loaded::new(klid))
        .collect();
    t.expect("load layouts", loaded.iter().all(Option::is_some));
    let tables: Vec<Layout> = loaded
        .iter()
        .flatten()
        .filter_map(|l| layouts::read(l.hkl))
        .collect();
    t.expect("read tables with ToUnicodeEx", tables.len() == 3);

    if let [en, uk, ru] = tables.as_slice() {
        t.expect(
            "languages",
            en.lang() == Lang::En && uk.lang() == Lang::Uk && ru.lang() == Lang::Ru,
        );
        t.expect(
            "US table",
            ch(en, Key::KeyQ, false) == Some('q') && ch(en, Key::KeyQ, true) == Some('Q'),
        );
        t.expect(
            "Ukrainian table",
            ch(uk, Key::KeyQ, false) == Some('й')
                && ch(uk, Key::KeyS, false) == Some('і')
                && ch(uk, Key::BracketRight, false) == Some('ї')
                && ch(uk, Key::Quote, false) == Some('є')
                && ch(uk, Key::KeyQ, true) == Some('Й'),
        );
        t.expect("Russian table", ch(ru, Key::KeyS, false) == Some('ы'));

        let config = Config::default();
        let ids: Vec<(String, Lang)> = tables
            .iter()
            .map(|l| (l.id().to_string(), l.lang()))
            .collect();
        let mut engine = Engine::new(tables.clone(), config.engine_settings(&ids));
        engine.handle(Input::LayoutChanged(en.id().to_string()));
        for c in "ghbdsn".chars() {
            engine.handle(Input::Char(c));
        }
        let action = engine.handle(Input::Boundary(' '));
        t.expect(
            "auto-convert ghbdsn → привіт",
            action
                .as_ref()
                .is_some_and(|a| a.insert == "привіт " && a.delete == 6),
        );
        t.expect(
            "switch to Ukrainian",
            action.as_ref().and_then(|a| a.switch_to.as_deref()) == Some(uk.id()),
        );
        t.expect(
            "steps",
            action.as_ref().map(steps).is_some_and(|s| {
                s.first() == Some(&Step::Backspace(6))
                    && s.last() == Some(&Step::SwitchLayout(uk.id().to_string()))
            }),
        );
        t.expect(
            "undo with Backspace",
            engine
                .handle(Input::Backspace)
                .is_some_and(|a| a.insert == "ghbdsn "),
        );
    }
    drop(loaded);

    let config = Config::default();
    t.expect(
        "default hotkeys",
        config.hotkey(HotkeyAction::Clipboard).display() == "Ctrl+Alt+V"
            && config.hotkey(HotkeyAction::ConvertLastWord).display() == "Shift Shift",
    );
    let mut m = HotkeyMatcher::default();
    m.modifier(Modifier::Shift, true, 0);
    m.modifier(Modifier::Shift, false, 50);
    m.modifier(Modifier::Shift, true, 100);
    t.expect(
        "double Shift",
        m.modifier(Modifier::Shift, false, 150) == Some(Hotkey::double_tap(Modifier::Shift)),
    );
    t.expect(
        "config path",
        Config::default_path().is_some_and(|p| p.ends_with("Klavko\\config.json")),
    );

    t.expect(
        "icon resource",
        has_resource(RT_GROUP_ICON, ICON_ID) && !super::app_icon().is_null(),
    );
    t.expect("version resource", has_resource(RT_VERSION, 1));

    if t.failures == 0 {
        println!("self-test passed");
        ExitCode::SUCCESS
    } else {
        println!("self-test FAILED: {}", t.failures);
        ExitCode::FAILURE
    }
}

/// Whether `klavko.exe` carries the resource that `build.rs` linked in.
fn has_resource(kind: u16, id: u16) -> bool {
    use windows_sys::Win32::System::LibraryLoader::{FindResourceW, GetModuleHandleW};
    // SAFETY: integer resource ids are valid MAKEINTRESOURCE pointers.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        !FindResourceW(
            module,
            usize::from(id) as *const u16,
            usize::from(kind) as *const u16,
        )
        .is_null()
    }
}

/// Lists the user's layouts and what the first letter row types in each.
pub fn diagnose() -> ExitCode {
    let row = [
        Key::KeyQ,
        Key::KeyW,
        Key::KeyE,
        Key::KeyR,
        Key::KeyT,
        Key::KeyY,
    ];
    for hkl in layouts::installed() {
        match layouts::read(hkl) {
            Some(l) => {
                let sample: String = row.iter().filter_map(|&k| ch(&l, k, false)).collect();
                println!("{}  {:?}  {sample}", l.id(), l.lang());
            }
            None => println!("{}  (language not supported)", layouts::id(hkl)),
        }
    }
    ExitCode::SUCCESS
}

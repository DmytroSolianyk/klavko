//! The settings window (egui), with the same tabs as on macOS.
//!
//! It runs on its own thread, because its event loop must not hold up the
//! keyboard hook. It edits the config in [`Shared`] and tells the app window,
//! which applies and saves it: the app stays the only writer of `config.json`.
//! Hotkeys are recorded by the app's keyboard hook (it sees Win, AltGr and
//! double taps), which the window starts and watches through [`Shared`].

use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use eframe::egui;
use klavko_core::Lang;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, PostMessageW, MB_ICONWARNING, MB_OK,
};

use super::wide;

use crate::config::{possible_pairs, Config, SensitivityLevel};
use crate::hotkeys::HotkeyAction;

/// An installed layout, for the Languages tab.
#[derive(Debug, Clone)]
pub struct LayoutInfo {
    pub id: String,
    pub lang: Lang,
    pub name: String,
}

/// State shared by the app thread and the settings window.
#[derive(Default)]
pub struct Shared {
    pub config: Config,
    pub layouts: Vec<LayoutInfo>,
    /// The hotkey the keyboard hook is recording for the window.
    pub recording: Option<HotkeyAction>,
    pub autostart: bool,
    /// Thread of the settings window (0 until it is first opened).
    pub window_thread: u32,
    ctx: Option<egui::Context>,
}

impl Shared {
    /// Redraws the window after the app changed something.
    pub fn repaint(&self) {
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
    }

    fn layout_ids(&self) -> Vec<(String, Lang)> {
        self.layouts
            .iter()
            .map(|l| (l.id.clone(), l.lang))
            .collect()
    }

    fn layout_name(&self, id: &str) -> String {
        self.layouts
            .iter()
            .find(|l| l.id == id)
            .map_or_else(|| id.to_string(), |l| l.name.clone())
    }
}

pub type Handle = Arc<Mutex<Shared>>;

pub fn lock(shared: &Handle) -> MutexGuard<'_, Shared> {
    // A panic elsewhere must not take the settings down with it.
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// Opens the window; the first call starts its thread.
pub struct Settings {
    shared: Handle,
    open: Option<Sender<()>>,
}

impl Settings {
    pub fn new(shared: Handle) -> Self {
        Self { shared, open: None }
    }

    /// Shows the window (or brings it to the front). `changed` is posted to
    /// `notify` whenever the user changes a setting.
    pub fn show(&mut self, notify: HWND, changed: u32) {
        if let Some(ctx) = &lock(&self.shared).ctx {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            return;
        }
        if self.open.as_ref().is_some_and(|tx| tx.send(()).is_ok()) {
            return;
        }
        let (tx, rx) = channel::<()>();
        let shared = self.shared.clone();
        let notify = notify as usize;
        // eframe reuses one event loop per thread, so the window can be opened
        // again after it is closed: keep the thread and wait for the next request.
        let spawned = std::thread::Builder::new()
            .name("settings".into())
            .spawn(move || {
                // SAFETY: plain query.
                lock(&shared).window_thread =
                    unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
                while rx.recv().is_ok() {
                    run(&shared, notify, changed);
                    let mut s = lock(&shared);
                    s.ctx = None;
                    s.recording = None;
                }
            });
        if spawned.is_ok() && tx.send(()).is_ok() {
            self.open = Some(tx);
        }
    }
}

fn run(shared: &Handle, notify: usize, changed: u32) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Klavko Settings")
            .with_inner_size([600.0, 500.0])
            .with_min_inner_size([480.0, 380.0]),
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        })),
        ..Default::default()
    };
    let shared = shared.clone();
    let result = eframe::run_native(
        "Klavko Settings",
        options,
        Box::new(move |cc| {
            lock(&shared).ctx = Some(cc.egui_ctx.clone());
            Ok(Box::new(Window::new(shared, notify, changed)))
        }),
    );
    if let Err(e) = result {
        super::trace(&format!("settings: window failed to open: {e}"));
        let text = wide(&format!(
            "The settings window could not be opened:\n{e}\n\n\
             Settings are kept in config.json in the folder that \
             \"Open Settings Folder\" in the tray menu opens."
        ));
        // SAFETY: NUL-terminated strings that outlive the call.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                wide("Klavko").as_ptr(),
                MB_OK | MB_ICONWARNING,
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    General,
    Languages,
    Hotkeys,
    Snippets,
    Exceptions,
}

struct Window {
    shared: Handle,
    notify: usize,
    changed: u32,
    tab: Tab,
    /// Snippet rows being edited, and the snippets they were last in step with.
    rows: Vec<(String, String)>,
    rows_synced: BTreeMap<String, String>,
    new_word: String,
    new_app: String,
}

impl Window {
    fn new(shared: Handle, notify: usize, changed: u32) -> Self {
        Self {
            shared,
            notify,
            changed,
            tab: Tab::General,
            rows: Vec::new(),
            rows_synced: BTreeMap::new(),
            new_word: String::new(),
            new_app: String::new(),
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let shared = self.shared.clone();
        let mut s = lock(&shared);
        let before = s.config.clone();
        let autostart_before = s.autostart;

        egui::Panel::top("tabs").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (tab, title) in [
                    (Tab::General, "General"),
                    (Tab::Languages, "Languages"),
                    (Tab::Hotkeys, "Hotkeys"),
                    (Tab::Snippets, "Snippets"),
                    (Tab::Exceptions, "Exceptions"),
                ] {
                    ui.selectable_value(&mut self.tab, tab, title);
                }
            });
            ui.add_space(4.0);
        });
        if self.tab != Tab::Hotkeys {
            s.recording = None;
        }
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::General => general(ui, &mut s),
                Tab::Languages => languages(ui, &mut s),
                Tab::Hotkeys => hotkeys(ui, &mut s),
                Tab::Snippets => self.snippets(ui, &mut s.config),
                Tab::Exceptions => self.exceptions(ui, &mut s.config),
            });
        });

        if s.autostart != autostart_before {
            super::autostart::set(s.autostart);
            s.autostart = super::autostart::enabled();
        }
        if s.config != before {
            // SAFETY: posting to the app window is always allowed.
            unsafe { PostMessageW(self.notify as HWND, self.changed, 0, 0) };
        }
    }
}

fn general(ui: &mut egui::Ui, s: &mut Shared) {
    let c = &mut s.config;
    ui.checkbox(&mut c.auto_convert, "Auto-correct layout while typing");
    ui.horizontal(|ui| {
        ui.label("Sensitivity:");
        ui.selectable_value(&mut c.sensitivity, SensitivityLevel::Cautious, "Cautious");
        ui.selectable_value(&mut c.sensitivity, SensitivityLevel::Normal, "Normal");
        ui.selectable_value(&mut c.sensitivity, SensitivityLevel::Eager, "Eager");
    });
    ui.weak(match c.sensitivity {
        SensitivityLevel::Cautious => "Only words found in the dictionary. Fewest mistakes.",
        SensitivityLevel::Normal => "Dictionary words and clear cases. Recommended.",
        SensitivityLevel::Eager => "Fixes more unknown words, and errs a little more often.",
    });
    ui.horizontal(|ui| {
        ui.label("Add a word to exceptions after");
        ui.add(egui::DragValue::new(&mut c.learn_after_undos).range(0..=5));
        ui.label(if c.learn_after_undos == 0 {
            "undos (never)"
        } else {
            "undo(s)"
        });
    });
    ui.separator();
    ui.checkbox(
        &mut c.fix_inverted_caps,
        "Fix Caps Lock mistakes (пРИВІТ → Привіт)",
    );
    ui.checkbox(
        &mut c.fix_two_initial_caps,
        "Fix two initial capitals (ПРивіт → Привіт)",
    );
    ui.separator();
    ui.checkbox(&mut c.play_sounds, "Play sounds");
    ui.checkbox(
        &mut c.show_indicator,
        "Show layout next to the text cursor when it changes",
    );
    ui.checkbox(
        &mut c.clipboard_history,
        "Keep clipboard history (in memory only)",
    );
    ui.checkbox(&mut s.autostart, "Start with Windows");
}

fn languages(ui: &mut egui::Ui, s: &mut Shared) {
    let ids = s.layout_ids();
    let possible = possible_pairs(&ids);
    let active = s.config.active_pairs(&ids);
    ui.heading("Convert between");
    if possible.is_empty() {
        ui.weak("Add an English layout and a Ukrainian or Russian one in Windows Settings → Time & language → Language & region.");
    }
    for pair in &possible {
        let mut on = active.contains(pair);
        let title = format!("{} ↔ {}", s.layout_name(&pair.0), s.layout_name(&pair.1));
        if ui.checkbox(&mut on, title).changed() {
            s.config.set_pair(&ids, pair, on);
        }
    }
    ui.add_space(8.0);
    if ui
        .add_enabled(
            s.config.pairs.is_some(),
            egui::Button::new("Use Default Pairs"),
        )
        .clicked()
    {
        s.config.pairs = None;
    }
    ui.weak("Layouts come from Windows Settings → Time & language → Language & region.");
}

fn hotkeys(ui: &mut egui::Ui, s: &mut Shared) {
    egui::Grid::new("hotkeys")
        .num_columns(2)
        .spacing([24.0, 6.0])
        .show(ui, |ui| {
            for action in HotkeyAction::ALL {
                ui.label(action.title());
                let recording = s.recording == Some(action);
                let shown = s.config.hotkey(action).display();
                let text = if recording {
                    "Press keys…".to_string()
                } else if shown.is_empty() {
                    "None".to_string()
                } else {
                    shown
                };
                if ui
                    .add(
                        egui::Button::new(text)
                            .selected(recording)
                            .min_size([140.0, 0.0].into()),
                    )
                    .clicked()
                {
                    s.recording = (!recording).then_some(action);
                }
                ui.end_row();
            }
        });
    ui.add_space(6.0);
    ui.weak(
        "Click a hotkey, then press a key with Ctrl, Alt or Win, or tap a modifier twice. \
         Backspace clears it, Esc cancels. Backspace right after a fix always undoes it.",
    );
    ui.add_space(6.0);
    if ui
        .add_enabled(
            !s.config.windows_hotkeys.is_empty(),
            egui::Button::new("Restore Defaults"),
        )
        .clicked()
    {
        s.config.windows_hotkeys.clear();
        s.recording = None;
    }
}

impl Window {
    fn snippets(&mut self, ui: &mut egui::Ui, c: &mut Config) {
        if c.snippets != self.rows_synced {
            // Changed outside the window (or first shown): start from the config.
            self.rows = c
                .snippets
                .iter()
                .map(|(a, t)| (a.clone(), t.clone()))
                .collect();
            self.rows_synced = c.snippets.clone();
        }
        ui.weak(
            "Type an abbreviation and a space: Klavko replaces it with the text. \
             It works in any layout; Backspace right after undoes it.",
        );
        ui.add_space(6.0);
        let mut remove = None;
        egui::Grid::new("snippets")
            .num_columns(3)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                for (i, (abbr, text)) in self.rows.iter_mut().enumerate() {
                    ui.add(
                        egui::TextEdit::singleline(abbr)
                            .hint_text("Abbreviation")
                            .desired_width(110.0),
                    );
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .hint_text("Text")
                            .desired_rows(1)
                            .desired_width(340.0),
                    );
                    if ui.small_button("−").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        if let Some(i) = remove {
            self.rows.remove(i);
        }
        if ui.button("Add Snippet").clicked() {
            self.rows.push((";".into(), String::new()));
        }
        let snippets: BTreeMap<String, String> = self
            .rows
            .iter()
            .map(|(a, t)| (a.trim().to_string(), t.clone()))
            .filter(|(a, t)| !a.is_empty() && !t.is_empty())
            .collect();
        if snippets != self.rows_synced {
            c.snippets = snippets.clone();
            self.rows_synced = snippets;
        }
    }

    fn exceptions(&mut self, ui: &mut egui::Ui, c: &mut Config) {
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            ui.heading("Words never converted");
            let mut words = c.exceptions.clone();
            words.sort();
            for word in words {
                ui.horizontal(|ui| {
                    if ui.small_button("−").clicked() {
                        c.exceptions.retain(|w| *w != word);
                    }
                    ui.label(&word);
                });
            }
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.new_word)
                        .hint_text("Word")
                        .desired_width(140.0),
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Add").clicked() || enter {
                    let word = self.new_word.trim().to_lowercase();
                    if !word.is_empty() && !c.exceptions.contains(&word) {
                        c.exceptions.push(word);
                    }
                    self.new_word.clear();
                }
            });

            let ui = &mut cols[1];
            ui.heading("Apps where Klavko is off");
            let apps = c.excluded_apps.clone();
            for app in apps {
                ui.horizontal(|ui| {
                    if ui.small_button("−").clicked() {
                        c.excluded_apps.retain(|a| *a != app);
                    }
                    ui.label(&app);
                });
            }
            ui.horizontal(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.new_app)
                        .hint_text("app.exe")
                        .desired_width(140.0),
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("Add").clicked() || enter {
                    let app = self.new_app.trim().to_string();
                    if !app.is_empty()
                        && !c.excluded_apps.iter().any(|a| a.eq_ignore_ascii_case(&app))
                    {
                        c.excluded_apps.push(app);
                    }
                    self.new_app.clear();
                }
            });
            ui.weak("The program's file name, e.g. KeePass.exe (see Task Manager → Details).");
        });
    }
}

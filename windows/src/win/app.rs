//! The running app: keyboard and mouse hooks, focus tracking, the tray icon and
//! the message loop. Everything runs on one thread; hook callbacks arrive as
//! messages on it, so the state lives in a thread-local.

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::ExitCode;

use klavko_core::Layout;
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::System::DataExchange::{
    AddClipboardFormatListener, RemoveClipboardFormatListener,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, VK_CAPITAL, VK_ESCAPE,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, EVENT_OBJECT_FOCUS, EVENT_SYSTEM_FOREGROUND, HHOOK, KBDLLHOOKSTRUCT,
    LLKHF_EXTENDED, MSG, SW_SHOWNORMAL, WH_KEYBOARD_LL, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CLIPBOARDUPDATE, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MENUCHAR, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
    WNDCLASSW,
};

use super::focus::{self, FieldWatcher};
use super::indicator::Indicator;
use super::settings::{self, LayoutInfo, Settings};
use super::{autostart, clipboard, layouts, popup, selection, send, sound, tray, wide};
use crate::clips::{self, Choice, History};
use crate::config::Config;
use crate::controller::{key_code, Command, Controller, KeyEvent};
use crate::feedback::Sound;
use crate::hotkeys::{HotkeyAction, Recorded, Recorder};
use crate::output::steps;
use crate::tools;
use crate::vk::classify;
use crate::vk::KeyClass;

/// Tray icon callbacks.
const WM_TRAY: u32 = WM_APP + 1;
/// Commands queued by the hook that can wait (tray update, saving settings).
const WM_DEFERRED: u32 = WM_APP + 2;
/// A selection tool or a paste from the clipboard menu finished.
const WM_TOOL_DONE: u32 = WM_APP + 3;
/// Show the clipboard menu (the hotkey's modifiers are up by now).
const WM_CLIPBOARD_MENU: u32 = WM_APP + 4;
/// The settings window changed the config.
const WM_SETTINGS_CHANGED: u32 = WM_APP + 5;
/// Open the settings window (tray menu; the end-to-end test posts it too).
pub const WM_OPEN_SETTINGS: u32 = WM_APP + 6;

struct App {
    hwnd: HWND,
    controller: Option<Controller>,
    config: Config,
    config_path: Option<PathBuf>,
    paused: bool,
    /// The foreground app is in the excluded list.
    excluded: bool,
    field: FieldWatcher,
    tray: Option<tray::Tray>,
    deferred: Vec<Command>,
    taskbar_created: u32,
    /// Last layout id that made us re-read the layouts, so an unsupported
    /// layout (e.g. German) does not trigger a re-read on every key.
    reloaded_for: String,
    /// A selection tool or the clipboard menu is running: keys pass through
    /// untouched and clipboard changes are not recorded.
    busy: bool,
    /// Clipboard history, in memory only.
    history: History,
    indicator: Indicator,
    /// Layout the indicator last showed, so it appears only on a change.
    shown_layout: String,
    /// How often the indicator was shown and sounds were played (for `--e2e`).
    feedback: Feedback,
    /// State shared with the settings window.
    shared: settings::Handle,
    settings: Settings,
    /// Records a hotkey for the settings window.
    recorder: Recorder,
    recording_for: Option<HotkeyAction>,
}

/// Counts of feedback given, checked by the end-to-end test.
#[derive(Debug, Default, Clone, Copy)]
pub struct Feedback {
    pub indicator: usize,
    pub sounds: usize,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Layout id of the foreground window.
fn foreground_layout() -> String {
    // SAFETY: plain queries; a missing window yields thread 0 (our own layout).
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut());
        layouts::id(GetKeyboardLayout(thread))
    }
}

fn read_layouts() -> Vec<Layout> {
    layouts::installed()
        .into_iter()
        .filter_map(layouts::read)
        .collect()
}

/// A controller for the installed layouts, aware of their AltGr characters.
fn new_controller(config: &Config) -> Option<Controller> {
    let layouts = read_layouts();
    if layouts.is_empty() {
        return None;
    }
    let mut c = Controller::new(layouts, config.clone());
    for hkl in layouts::installed() {
        c.set_altgr_keys(&layouts::id(hkl), layouts::altgr_keys(hkl));
    }
    Some(c)
}

impl App {
    fn new(hwnd: HWND, config: Config, config_path: Option<PathBuf>, with_tray: bool) -> Self {
        let controller = new_controller(&config);
        let taskbar_created = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
        let mut app = Self {
            hwnd,
            controller,
            config,
            config_path,
            paused: false,
            excluded: false,
            field: FieldWatcher::start(),
            tray: with_tray.then(|| tray::Tray::new(hwnd, WM_TRAY)),
            deferred: Vec::new(),
            taskbar_created,
            reloaded_for: String::new(),
            busy: false,
            history: History::default(),
            indicator: Indicator::create(),
            shown_layout: foreground_layout(),
            feedback: Feedback::default(),
            shared: settings::Handle::default(),
            settings: Settings::new(settings::Handle::default()),
            recorder: Recorder::default(),
            recording_for: None,
        };
        app.settings = Settings::new(app.shared.clone());
        app.publish();
        // SAFETY: our own window; the listener goes away with it.
        unsafe { AddClipboardFormatListener(hwnd) };
        app.refresh_tray(true);
        app.foreground_changed();
        app
    }

    fn current_lang(&self) -> Option<klavko_core::Lang> {
        let id = foreground_layout();
        layouts::installed()
            .into_iter()
            .find(|h| layouts::id(*h) == id)
            .and_then(layouts::lang)
    }

    fn refresh_tray(&mut self, add: bool) {
        let label = tray::label(self.current_lang());
        let paused = self.paused;
        if let Some(t) = &mut self.tray {
            t.show(label, paused, add);
        }
    }

    fn foreground_changed(&mut self) {
        let exe = focus::foreground_exe().unwrap_or_default();
        self.excluded = self
            .config
            .excluded_apps
            .iter()
            .any(|a| a.eq_ignore_ascii_case(&exe));
        self.field.focus_changed();
        if let Some(c) = &mut self.controller {
            c.reset();
        }
        self.refresh_tray(false);
    }

    /// Hands the config (and what the window shows besides) to the settings window.
    fn publish(&self) {
        let layouts = layouts::installed()
            .into_iter()
            .filter_map(|hkl| {
                let lang = layouts::lang(hkl)?;
                let id = layouts::id(hkl);
                let name = match lang {
                    klavko_core::Lang::En => "English",
                    klavko_core::Lang::Uk => "Ukrainian",
                    klavko_core::Lang::Ru => "Russian",
                };
                Some(LayoutInfo {
                    name: format!("{name} ({id})"),
                    id,
                    lang,
                })
            })
            .collect();
        let mut s = settings::lock(&self.shared);
        s.config = self.config.clone();
        s.layouts = layouts;
        s.autostart = autostart::enabled();
        s.repaint();
    }

    fn open_settings(&mut self) {
        self.publish();
        self.settings.show(self.hwnd, WM_SETTINGS_CHANGED);
    }

    /// Applies a config changed in the settings window.
    fn apply(&mut self, config: Config) {
        if config == self.config {
            return;
        }
        if !config.clipboard_history {
            self.history.clear();
        }
        if let Some(c) = &mut self.controller {
            c.set_config(config.clone());
        }
        self.config = config;
        self.save_config();
        self.foreground_changed();
    }

    /// A key while the settings window records a hotkey. Returns whether to
    /// swallow it (keys other than modifiers go to the recorder only).
    fn record(&mut self, action: HotkeyAction, k: &KBDLLHOOKSTRUCT, down: bool) -> bool {
        if self.recording_for != Some(action) {
            self.recorder = Recorder::default();
            self.recording_for = Some(action);
        }
        let class = classify(k.vkCode, k.scanCode, k.flags & LLKHF_EXTENDED != 0);
        let result = match class {
            KeyClass::Modifier(m) => self.recorder.modifier(m, down, k.time as u64),
            _ if !down => Recorded::Pending,
            _ if k.vkCode == u32::from(VK_ESCAPE) => self.recorder.key_down("Escape"),
            other => self.recorder.key_down(&key_code(other)),
        };
        if result != Recorded::Pending {
            let mut s = settings::lock(&self.shared);
            if let Recorded::Set(hotkey) = result {
                s.config.set_hotkey(hotkey, action);
                // SAFETY: posting to our own window.
                unsafe { PostMessageW(self.hwnd, WM_SETTINGS_CHANGED, 0, 0) };
            }
            s.recording = None;
            s.repaint();
            self.recording_for = None;
        }
        !matches!(class, KeyClass::Modifier(_))
    }

    /// Whether a clipboard change now should go into the history.
    fn recording(&self) -> bool {
        self.config.clipboard_history && !self.paused && !self.excluded && !self.busy
    }

    fn menu_state(&self) -> tray::MenuState {
        tray::MenuState {
            title: format!("Klavko — {}", tray::label(self.current_lang())),
            auto_convert: self.config.auto_convert,
            paused: self.paused,
            keep_history: self.config.clipboard_history,
            history: self.history.items().to_vec(),
            play_sounds: self.config.play_sounds,
            show_indicator: self.config.show_indicator,
            autostart: autostart::enabled(),
        }
    }

    /// Puts text on the clipboard as if the user copied it.
    fn copy(&self, text: &str) {
        clipboard::set_text(self.hwnd, text, false);
    }

    /// A choice from the clipboard menu (0 = closed without a choice).
    fn clipboard_chosen(&mut self, id: usize, current: Option<&str>) {
        let choice = Choice::from_id(id);
        if choice == Some(Choice::Clear) {
            self.history.clear();
        }
        let paste = match (choice, &self.controller) {
            (Some(choice), Some(c)) => {
                clips::paste(choice, &self.history, current, &c.selection_engine())
            }
            _ => None,
        };
        match paste {
            Some(p) => selection::paste(p, self.hwnd, WM_TOOL_DONE),
            None => self.busy = false,
        }
    }

    fn save_config(&self) {
        if let Some(path) = &self.config_path {
            let _ = self.config.save(path);
        }
    }

    /// A key event from the hook. Returns the actions to send right away and
    /// whether to swallow the key.
    fn key(&mut self, k: &KBDLLHOOKSTRUCT, down: bool) -> (bool, Vec<klavko_core::Action>) {
        let (recording, settings_thread) = {
            let s = settings::lock(&self.shared);
            (s.recording, s.window_thread)
        };
        if let Some(action) = recording {
            return (self.record(action, k, down), Vec::new());
        }
        self.recording_for = None;
        let layout = foreground_layout();
        let known = self
            .controller
            .as_ref()
            .is_some_and(|c| c.has_layout(&layout));
        if !known && !layout.is_empty() && layout != self.reloaded_for {
            self.reloaded_for = layout.clone();
            // A layout was added or removed since start.
            if let Some(fresh) = new_controller(&self.config) {
                self.controller = Some(fresh);
            }
        }
        let Some(controller) = &mut self.controller else {
            return (false, Vec::new());
        };
        let ev = KeyEvent {
            class: classify(k.vkCode, k.scanCode, k.flags & LLKHF_EXTENDED != 0),
            down,
            time_ms: k.time as u64,
            // SAFETY: plain query of the toggle state.
            caps_lock: unsafe { GetKeyState(VK_CAPITAL as i32) } & 1 != 0,
            layout,
            // Klavko's own windows (settings) are left alone.
            enabled: !self.paused
                && !self.excluded
                && !self.busy
                && (settings_thread == 0 || focus::foreground_thread() != settings_thread),
            field: self.field.field(),
        };
        let outcome = controller.key(&ev);
        let mut now = Vec::new();
        for command in outcome.commands {
            match command {
                Command::Run(action) => {
                    // Sound and learned exceptions are handled after the hook returns.
                    self.deferred.push(Command::Run(action.clone()));
                    now.push(action);
                }
                other => self.deferred.push(other),
            }
        }
        if !self.deferred.is_empty() {
            // SAFETY: posting to our own window.
            unsafe { PostMessageW(self.hwnd, WM_DEFERRED, 0, 0) };
        }
        (outcome.consume, now)
    }

    fn run_deferred(&mut self) {
        for command in std::mem::take(&mut self.deferred) {
            match command {
                Command::Run(action) => {
                    if self.config.play_sounds {
                        sound::play(Sound::for_action(action.kind));
                        self.feedback.sounds += 1;
                    }
                    if let Some(word) = action.learned_exception {
                        if !self.config.exceptions.contains(&word) {
                            self.config.exceptions.push(word);
                            self.save_config();
                            self.publish();
                        }
                    }
                }
                Command::LayoutChanged(id) => {
                    self.refresh_tray(false);
                    if id != self.shown_layout {
                        self.shown_layout = id;
                        if self.config.show_indicator {
                            let label = tray::label(self.current_lang());
                            // SAFETY: plain query.
                            self.indicator.show(label, unsafe { GetForegroundWindow() });
                            self.feedback.indicator += 1;
                        }
                    }
                }
                Command::Hotkey(action) if self.busy => {
                    super::trace(&format!("hotkey {action:?} ignored: busy"));
                }
                Command::Hotkey(action) if tools::uses_selection(action) => {
                    if let Some(c) = &mut self.controller {
                        self.busy = true;
                        c.reset();
                        selection::run(action, c.selection_engine(), self.hwnd, WM_TOOL_DONE);
                    }
                }
                Command::Hotkey(_) => {
                    // The clipboard menu: shown once the hotkey's keys are released.
                    self.busy = true;
                    if let Some(c) = &mut self.controller {
                        c.reset();
                    }
                    let hwnd = self.hwnd as usize;
                    std::thread::spawn(move || {
                        selection::wait_for_modifiers_up();
                        // SAFETY: posting to the app window is always allowed.
                        unsafe { PostMessageW(hwnd as HWND, WM_CLIPBOARD_MENU, 0, 0) };
                    });
                }
            }
        }
    }

    fn menu_command(&mut self, cmd: usize) {
        match cmd {
            tray::cmd::AUTO_CONVERT => {
                self.config.auto_convert = !self.config.auto_convert;
                if let Some(c) = &mut self.controller {
                    c.set_config(self.config.clone());
                }
                self.save_config();
            }
            tray::cmd::PAUSE => {
                self.paused = !self.paused;
                self.refresh_tray(false);
            }
            tray::cmd::OPEN_FOLDER => {
                if let Some(dir) = self.config_path.as_ref().and_then(|p| p.parent()) {
                    let _ = std::fs::create_dir_all(dir);
                    let dir = wide(&dir.to_string_lossy());
                    // SAFETY: NUL-terminated strings that outlive the call.
                    unsafe {
                        ShellExecuteW(
                            std::ptr::null_mut(),
                            wide("open").as_ptr(),
                            dir.as_ptr(),
                            std::ptr::null(),
                            std::ptr::null(),
                            SW_SHOWNORMAL,
                        );
                    }
                }
            }
            tray::cmd::QUIT => unsafe {
                DestroyWindow(self.hwnd);
            },
            tray::cmd::KEEP_HISTORY => {
                self.config.clipboard_history = !self.config.clipboard_history;
                if !self.config.clipboard_history {
                    self.history.clear();
                }
                self.save_config();
            }
            tray::cmd::CLEAR_HISTORY => self.history.clear(),
            tray::cmd::SOUNDS => {
                self.config.play_sounds = !self.config.play_sounds;
                self.save_config();
            }
            tray::cmd::INDICATOR => {
                self.config.show_indicator = !self.config.show_indicator;
                self.save_config();
            }
            tray::cmd::AUTOSTART => autostart::set(!autostart::enabled()),
            tray::cmd::SETTINGS => self.open_settings(),
            tray::cmd::FIX_CLIPBOARD | tray::cmd::TRANSLITERATE_CLIPBOARD => {
                let choice = if cmd == tray::cmd::FIX_CLIPBOARD {
                    Choice::FixedLayout
                } else {
                    Choice::Transliterated
                };
                let current = clipboard::text(self.hwnd);
                let fixed = self.controller.as_ref().and_then(|c| {
                    clips::paste(
                        choice,
                        &self.history,
                        current.as_deref(),
                        &c.selection_engine(),
                    )
                });
                if let Some(p) = fixed {
                    self.copy(&p.text);
                }
            }
            n if n >= tray::cmd::COPY_ITEM => {
                if let Some(text) = self.history.get(n - tray::cmd::COPY_ITEM) {
                    self.copy(text);
                }
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(lparam as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != send::MAGIC {
            let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if let Some((consume, actions)) = with_app(|app| app.key(k, down)) {
                // Sent right here, so the retyped text comes before any later key.
                for action in &actions {
                    send::run(&steps(action));
                }
                if consume {
                    return 1;
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0
        && matches!(
            wparam as u32,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN
        )
    {
        // A click may move the text cursor: forget the word.
        with_app(|app| {
            if let Some(c) = &mut app.controller {
                c.reset();
            }
        });
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    _hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    with_app(|app| match event {
        EVENT_SYSTEM_FOREGROUND => app.foreground_changed(),
        _ => {
            app.field.focus_changed();
            if let Some(c) = &mut app.controller {
                c.reset();
            }
        }
    });
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            let event = (lparam & 0xFFFF) as u32;
            if matches!(event, WM_LBUTTONUP | WM_RBUTTONUP) {
                if let Some(state) = with_app(|app| app.menu_state()) {
                    let cmd = tray::menu(hwnd, &state);
                    with_app(|app| {
                        app.menu_command(cmd);
                        app.publish();
                    });
                }
            }
            0
        }
        WM_TOOL_DONE => {
            with_app(|app| {
                app.busy = false;
                if wparam == 1 && app.config.play_sounds {
                    sound::play(Sound::Converted);
                    app.feedback.sounds += 1;
                }
                if let Some(c) = &mut app.controller {
                    c.reset();
                }
                app.refresh_tray(false);
            });
            0
        }
        WM_CLIPBOARD_MENU => {
            // Clipboard reads and the menu loop run without the app borrowed:
            // both may handle other messages (and hook calls) meanwhile.
            let current = clipboard::text(hwnd);
            let entries = with_app(|app| {
                let engine = app.controller.as_ref()?.selection_engine();
                Some(clips::menu(
                    &app.history,
                    app.config.clipboard_history,
                    current.as_deref(),
                    &engine,
                ))
            })
            .flatten();
            let Some(entries) = entries else {
                with_app(|app| app.busy = false);
                return 0;
            };
            super::trace(&format!(
                "clipboard menu: text on clipboard: {}",
                current.is_some()
            ));
            let previous = GetForegroundWindow();
            let at = popup::menu_point(previous);
            let chosen = popup::show(hwnd, &entries, at, previous);
            super::trace(&format!("clipboard menu: {chosen}"));
            with_app(|app| app.clipboard_chosen(chosen, current.as_deref()));
            0
        }
        WM_MENUCHAR => popup::menu_char(lparam as _),
        WM_OPEN_SETTINGS => {
            with_app(App::open_settings);
            0
        }
        WM_SETTINGS_CHANGED => {
            with_app(|app| {
                let config = settings::lock(&app.shared).config.clone();
                app.apply(config);
            });
            0
        }
        WM_CLIPBOARDUPDATE => {
            if with_app(|app| app.recording()) == Some(true) {
                if let Some(text) = clipboard::text_for_history(hwnd) {
                    with_app(|app| app.history.push(&text));
                }
            }
            0
        }
        WM_DEFERRED => {
            with_app(App::run_deferred);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => {
            let taskbar = with_app(|app| app.taskbar_created).unwrap_or(0);
            if taskbar != 0 && msg == taskbar {
                // Explorer restarted: add the icon again.
                with_app(|app| app.refresh_tray(true));
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

/// Hooks installed for the lifetime of the app.
pub struct Hooks {
    keyboard: HHOOK,
    mouse: HHOOK,
    events: [HWINEVENTHOOK; 2],
}

impl Hooks {
    pub fn install() -> Option<Self> {
        // SAFETY: the callbacks are `extern "system"` functions that live for the whole program.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0);
            let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0);
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            let events = [
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    std::ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    flags,
                ),
                SetWinEventHook(
                    EVENT_OBJECT_FOCUS,
                    EVENT_OBJECT_FOCUS,
                    std::ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    flags,
                ),
            ];
            (!keyboard.is_null()).then_some(Self {
                keyboard,
                mouse,
                events,
            })
        }
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        // SAFETY: unhooking what `install` hooked.
        unsafe {
            UnhookWindowsHookEx(self.keyboard);
            if !self.mouse.is_null() {
                UnhookWindowsHookEx(self.mouse);
            }
            for e in self.events {
                if !e.is_null() {
                    UnhookWinEvent(e);
                }
            }
        }
    }
}

/// Creates the hidden window that receives tray and deferred messages.
pub fn create_window(title: &str) -> HWND {
    // SAFETY: the class name and title outlive the calls; the window procedure is static.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let class = wide("KlavkoWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let title = wide(title);
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        )
    }
}

/// Sets up the app state on this thread (used by `run` and the end-to-end test).
pub fn start(hwnd: HWND, config: Config, config_path: Option<PathBuf>, with_tray: bool) {
    let app = App::new(hwnd, config, config_path, with_tray);
    APP.with(|cell| *cell.borrow_mut() = Some(app));
}

/// Feedback given so far (for the end-to-end test).
pub fn feedback() -> Feedback {
    with_app(|app| app.feedback).unwrap_or_default()
}

/// Tears down the app state (removes the tray icon).
pub fn stop() {
    if let Some(app) = APP.with(|cell| cell.borrow_mut().take()) {
        // SAFETY: removing the listener added in `App::new`.
        unsafe { RemoveClipboardFormatListener(app.hwnd) };
    }
}

/// Runs messages until the window is destroyed or `WM_QUIT` arrives.
pub fn message_loop() {
    // SAFETY: standard message loop with a zeroed MSG.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// `klavko.exe` with no arguments: the app.
pub fn run() -> ExitCode {
    // SAFETY: a named mutex owned for the life of the process.
    let already_running = unsafe {
        CreateMutexW(std::ptr::null(), 0, wide("Local\\Klavko").as_ptr());
        GetLastError() == ERROR_ALREADY_EXISTS
    };
    if already_running {
        return ExitCode::SUCCESS;
    }
    let path = Config::default_path();
    let config = path.as_deref().map(Config::load).unwrap_or_default();
    let hwnd = create_window("Klavko");
    start(hwnd, config, path, true);
    let Some(hooks) = Hooks::install() else {
        stop();
        return ExitCode::FAILURE;
    };
    message_loop();
    drop(hooks);
    stop();
    ExitCode::SUCCESS
}

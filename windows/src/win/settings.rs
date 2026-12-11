//! The settings window: standard Windows controls, with the same tabs as on
//! macOS. It runs on the app thread (it is a plain window and needs no event
//! loop of its own), so it works everywhere, in virtual machines and over RDP too.
//!
//! The window edits the config in [`Shared`] and posts a message to the app
//! window, which applies and saves it: the app stays the only writer of
//! `config.json`. Hotkeys are recorded by the app's keyboard hook (it sees Win,
//! AltGr and double taps); the window starts recording through [`Shared`].
//!
//! What a click does to the config is in `settings_model` (tested on every OS).

use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use klavko_core::Lang;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontIndirectW, CreateFontW, DeleteObject, RedrawWindow, CLEARTYPE_QUALITY, FW_NORMAL,
    HDC, HFONT, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, DRAWITEMSTRUCT, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, NMCUSTOMDRAW,
    NMHDR, NM_CUSTOMDRAW,
};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, SystemParametersInfoForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem,
    GetWindowTextLengthW, GetWindowTextW, IsDialogMessageW, LoadCursorW, PostMessageW,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowPos, SetWindowTextW, ShowWindow,
    BM_SETCHECK, BS_AUTOCHECKBOX, BS_OWNERDRAW, BS_PUSHBUTTON, CBN_SELCHANGE, CBS_DROPDOWNLIST,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CW_USEDEFAULT, ES_AUTOHSCROLL, ES_AUTOVSCROLL,
    ES_MULTILINE, ES_WANTRETURN, IDC_ARROW, IDOK, LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY,
    LB_ADDSTRING, LB_GETCURSEL, LB_RESETCONTENT, MSG, NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_NOTIFY, WM_SETFONT, WM_SETTINGCHANGE, WNDCLASSW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
    WS_TABSTOP, WS_VSCROLL,
};

use super::settings_draw as draw;
use super::theme::{self, Kind};
use super::{dpi_of, wide, DpiAware};
use crate::config::{possible_pairs, Config};
use crate::hotkeys::HotkeyAction;
use crate::settings_model as model;
use crate::ui::{scale, scale_rect};

/// An installed layout, for the Languages tab.
#[derive(Debug, Clone)]
pub struct LayoutInfo {
    pub id: String,
    pub lang: Lang,
}

/// State shared by the app and the settings window.
#[derive(Default)]
pub struct Shared {
    pub config: Config,
    pub layouts: Vec<LayoutInfo>,
    /// The hotkey the keyboard hook is recording for the window.
    pub recording: Option<HotkeyAction>,
    pub autostart: bool,
}

impl Shared {
    fn layout_ids(&self) -> Vec<(String, Lang)> {
        self.layouts
            .iter()
            .map(|l| (l.id.clone(), l.lang))
            .collect()
    }
}

pub type Handle = Arc<Mutex<Shared>>;

pub fn lock(shared: &Handle) -> MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// The window (0 when closed), for the message loop and the hook.
static WINDOW: AtomicUsize = AtomicUsize::new(0);

/// Asks the window to show the shared state again.
const WM_REFRESH: u32 = WM_APP + 1;
/// The system switched between light and dark (or `--e2e` forced one).
pub const WM_RETHEME: u32 = WM_APP + 2;

/// The settings window, if open.
pub fn window() -> HWND {
    WINDOW.load(Ordering::Relaxed) as HWND
}

/// Redraws the window from the shared state (after the app changed it).
pub fn refresh() {
    let w = window();
    if !w.is_null() {
        // SAFETY: posting to our own window.
        unsafe { PostMessageW(w, WM_REFRESH, 0, 0) };
    }
}

/// Lets Tab and Enter work in the window. Call for every message.
pub fn dialog_message(msg: &MSG) -> bool {
    let w = window();
    // SAFETY: a message from our own loop.
    !w.is_null() && unsafe { IsDialogMessageW(w, msg) } != 0
}

/// Control ids (public for the end-to-end test).
pub mod id {
    /// Tab buttons: `TAB` + index.
    pub const TAB: i32 = 150;
    pub const AUTO_CONVERT: i32 = 101;
    pub const SENSITIVITY: i32 = 102;
    pub const SENSITIVITY_HINT: i32 = 103;
    pub const LEARN: i32 = 104;
    pub const INVERTED_CAPS: i32 = 105;
    pub const TWO_CAPS: i32 = 106;
    pub const SOUNDS: i32 = 107;
    pub const INDICATOR: i32 = 108;
    pub const CLIPBOARD: i32 = 109;
    pub const AUTOSTART: i32 = 110;
    pub const VERSION: i32 = 111;
    pub const CHECK_UPDATES: i32 = 112;
    pub const AUTO_UPDATES: i32 = 113;
    pub const PAIRS_NOTE: i32 = 200;
    pub const DEFAULT_PAIRS: i32 = 201;
    /// Pair checkboxes: `PAIR + n`.
    pub const PAIR: i32 = 210;
    pub const MAX_PAIRS: i32 = 10;
    /// Hotkey buttons: `HOTKEY + n`, in `HotkeyAction::ALL` order.
    pub const HOTKEY: i32 = 300;
    pub const RESTORE_HOTKEYS: i32 = 320;
    pub const SNIPPET_LIST: i32 = 400;
    pub const SNIPPET_ABBR: i32 = 401;
    pub const SNIPPET_TEXT: i32 = 402;
    pub const SNIPPET_SAVE: i32 = 403;
    pub const SNIPPET_REMOVE: i32 = 404;
    pub const WORD_LIST: i32 = 500;
    pub const WORD_EDIT: i32 = 501;
    pub const WORD_ADD: i32 = 502;
    pub const WORD_REMOVE: i32 = 503;
    pub const APP_LIST: i32 = 510;
    pub const APP_EDIT: i32 = 511;
    pub const APP_ADD: i32 = 512;
    pub const APP_REMOVE: i32 = 513;
}

const TAB_NAMES: [&str; 5] = ["General", "Languages", "Hotkeys", "Snippets", "Exceptions"];
const HOTKEYS_TAB: usize = 2;
/// Controls shown on every tab (the tab bar).
const ALWAYS: usize = usize::MAX;
/// The line under the tab bar (96-DPI units).
const TAB_LINE_Y: i32 = 44;
const WIDTH: i32 = 580;
const HEIGHT: i32 = 450;

type Rect = (i32, i32, i32, i32);

struct State {
    hwnd: HWND,
    shared: Handle,
    notify: HWND,
    changed: u32,
    font: HFONT,
    /// DPI of the window's monitor; layouts are designed at 96.
    dpi: u32,
    tab_buttons: Vec<HWND>,
    /// Every control with how it is themed (light or dark).
    kinds: Vec<(HWND, Kind)>,
    /// Every control with its tab.
    controls: Vec<(usize, HWND)>,
    /// Every control with its rectangle at 96 DPI, to lay it out again when
    /// the window moves to a monitor with another scale.
    rects: Vec<(HWND, Rect)>,
    tab: usize,
    /// The pairs the pair checkboxes stand for.
    pairs: Vec<(String, String)>,
    pair_boxes: Vec<HWND>,
    /// Snippet abbreviations and exception words in list order.
    snippet_keys: Vec<String>,
    words: Vec<String>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn send(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: messages to our own controls on this thread.
    unsafe { SendMessageW(hwnd, msg, wparam, lparam) }
}

fn text_of(hwnd: HWND) -> String {
    // SAFETY: the buffer size is passed in.
    unsafe {
        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

fn set_text(hwnd: HWND, text: &str) {
    // SAFETY: NUL-terminated string that outlives the call.
    unsafe { SetWindowTextW(hwnd, wide(text).as_ptr()) };
}

impl State {
    fn item(&self, id: i32) -> HWND {
        // SAFETY: plain query.
        unsafe { GetDlgItem(self.hwnd, id) }
    }

    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        tab: usize,
        class: &str,
        text: &str,
        style: u32,
        ex: u32,
        r: Rect,
        id: i32,
    ) -> HWND {
        let (x, y, w, h) = scale_rect(r, self.dpi);
        // SAFETY: a child of our window; strings outlive the call.
        let hwnd = unsafe {
            CreateWindowExW(
                ex,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | style,
                x,
                y,
                w,
                h,
                self.hwnd,
                id as usize as _,
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            )
        };
        send(hwnd, WM_SETFONT, self.font as usize, 1);
        let kind = match class {
            "EDIT" | "COMBOBOX" => Kind::Field,
            "BUTTON" if style & BS_OWNERDRAW as u32 == BS_OWNERDRAW as u32 => Kind::Own,
            "BUTTON" | "LISTBOX" => Kind::Explorer,
            _ => Kind::Own,
        };
        theme::control(hwnd, kind, draw::palette().dark);
        self.kinds.push((hwnd, kind));
        self.controls.push((tab, hwnd));
        self.rects.push((hwnd, r));
        hwnd
    }

    /// Repaints everything in the light or dark palette.
    fn apply_theme(&mut self, dark: bool) {
        draw::set(dark);
        theme::title_bar(self.hwnd, dark);
        for &(hwnd, kind) in &self.kinds {
            theme::control(hwnd, kind, dark);
        }
        // SAFETY: our own window.
        unsafe {
            RedrawWindow(
                self.hwnd,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME,
            );
        }
    }

    /// Lays the window out again for `dpi` (moved to another monitor).
    fn rescale(&mut self, dpi: u32) {
        if dpi == self.dpi {
            return;
        }
        self.dpi = dpi;
        let old = std::mem::replace(&mut self.font, make_font(dpi));
        for &(hwnd, r) in &self.rects {
            let (x, y, w, h) = scale_rect(r, dpi);
            // SAFETY: our own controls.
            unsafe { SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER) };
            send(hwnd, WM_SETFONT, self.font as usize, 1);
        }
        // SAFETY: no control uses the old font any more.
        unsafe { DeleteObject(old) };
    }

    fn label(&mut self, tab: usize, text: &str, r: Rect, id: i32) -> HWND {
        self.add(tab, "STATIC", text, 0, 0, r, id)
    }

    fn check(&mut self, tab: usize, text: &str, r: Rect, id: i32) -> HWND {
        self.add(
            tab,
            "BUTTON",
            text,
            BS_AUTOCHECKBOX as u32 | WS_TABSTOP,
            0,
            r,
            id,
        )
    }

    fn button(&mut self, tab: usize, text: &str, r: Rect, id: i32) -> HWND {
        self.add(
            tab,
            "BUTTON",
            text,
            BS_PUSHBUTTON as u32 | WS_TABSTOP,
            0,
            r,
            id,
        )
    }

    fn edit(&mut self, tab: usize, r: Rect, id: i32, multiline: bool) -> HWND {
        let style = if multiline {
            ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32 | WS_VSCROLL
        } else {
            ES_AUTOHSCROLL as u32
        };
        self.add(tab, "EDIT", "", style | WS_TABSTOP, WS_EX_CLIENTEDGE, r, id)
    }

    fn list(&mut self, tab: usize, r: Rect, id: i32) -> HWND {
        let style = LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32 | WS_VSCROLL | WS_TABSTOP;
        self.add(tab, "LISTBOX", "", style | WS_BORDER, 0, r, id)
    }

    fn combo(&mut self, tab: usize, r: Rect, id: i32, items: &[String]) -> HWND {
        let style = CBS_DROPDOWNLIST as u32 | WS_VSCROLL | WS_TABSTOP;
        let c = self.add(tab, "COMBOBOX", "", style, 0, r, id);
        for item in items {
            send(c, CB_ADDSTRING, 0, wide(item).as_ptr() as isize);
        }
        c
    }

    fn build(&mut self) {
        // Tab bar: owner-drawn buttons (text with an accent underline).
        let mut tx = 12;
        for (i, name) in TAB_NAMES.iter().enumerate() {
            let width = 8 * name.chars().count() as i32 + 24;
            let b = self.add(
                ALWAYS,
                "BUTTON",
                name,
                BS_OWNERDRAW as u32 | WS_TABSTOP,
                0,
                (tx, 8, width, 34),
                id::TAB + i as i32,
            );
            self.tab_buttons.push(b);
            tx += width;
        }
        let (x, w) = (20, WIDTH - 40);

        // General
        self.check(
            0,
            "Auto-correct layout while typing",
            (x, 50, w, 22),
            id::AUTO_CONVERT,
        );
        self.label(0, "Sensitivity:", (x, 84, 120, 20), 0);
        let levels: Vec<String> = model::SENSITIVITIES
            .iter()
            .map(|(_, n)| n.to_string())
            .collect();
        self.combo(0, (x + 130, 80, 160, 200), id::SENSITIVITY, &levels);
        self.label(0, "", (x, 110, w, 20), id::SENSITIVITY_HINT);
        self.label(0, "Learn exceptions:", (x, 142, 120, 20), 0);
        self.combo(
            0,
            (x + 130, 138, 160, 200),
            id::LEARN,
            &model::learn_choices(),
        );
        self.label(
            0,
            "A word you undo this many times is never converted again.",
            (x + 300, 136, w - 300, 36),
            0,
        );
        self.check(
            0,
            "Fix Caps Lock mistakes (пРИВІТ → Привіт)",
            (x, 184, w, 22),
            id::INVERTED_CAPS,
        );
        self.check(
            0,
            "Fix two initial capitals (ПРивіт → Привіт)",
            (x, 210, w, 22),
            id::TWO_CAPS,
        );
        self.check(0, "Play sounds", (x, 246, w, 22), id::SOUNDS);
        self.check(
            0,
            "Show layout next to the text cursor when it changes",
            (x, 272, w, 22),
            id::INDICATOR,
        );
        self.check(
            0,
            "Keep clipboard history (in memory only)",
            (x, 298, w, 22),
            id::CLIPBOARD,
        );
        self.check(0, "Start with Windows", (x, 324, w, 22), id::AUTOSTART);
        let version = format!("Klavko {}", crate::updates::CURRENT);
        self.label(0, &version, (x, 386, 200, 20), id::VERSION);
        self.check(
            0,
            "Check for updates automatically (once a day)",
            (x, 350, w, 22),
            id::AUTO_UPDATES,
        );
        self.button(
            0,
            "Check for Updates…",
            (x + w - 160, 380, 160, 28),
            id::CHECK_UPDATES,
        );

        // Languages: the pair checkboxes are made in `refresh`.
        self.label(1, "Convert between:", (x, 50, w, 20), 0);
        self.label(1, "", (x, 340, w, 36), id::PAIRS_NOTE);
        self.button(1, "Use Default Pairs", (x, 384, 150, 28), id::DEFAULT_PAIRS);

        // Hotkeys
        for (i, action) in HotkeyAction::ALL.iter().enumerate() {
            let y = 50 + 30 * i as i32;
            self.label(HOTKEYS_TAB, action.title(), (x, y + 4, 280, 20), 0);
            self.button(
                HOTKEYS_TAB,
                "",
                (x + 300, y, 200, 26),
                id::HOTKEY + i as i32,
            );
        }
        self.label(
            HOTKEYS_TAB,
            "Click a hotkey, then press a key with Ctrl, Alt or Win, or tap a modifier twice. \
             Backspace clears it, Esc cancels. Backspace right after a fix always undoes it.",
            (x, 300, w, 40),
            0,
        );
        self.button(
            HOTKEYS_TAB,
            "Restore Defaults",
            (x, 350, 150, 28),
            id::RESTORE_HOTKEYS,
        );

        // Snippets
        self.label(
            3,
            "Type an abbreviation and a space: Klavko replaces it with the text. \
             It works in any layout; Backspace right after undoes it.",
            (x, 50, w, 36),
            0,
        );
        self.list(3, (x, 90, w, 150), id::SNIPPET_LIST);
        self.label(3, "Abbreviation", (x, 250, 120, 20), 0);
        self.label(3, "Text", (x + 140, 250, 200, 20), 0);
        self.edit(3, (x, 272, 125, 24), id::SNIPPET_ABBR, false);
        self.edit(3, (x + 140, 272, w - 140, 70), id::SNIPPET_TEXT, true);
        self.button(3, "Save Snippet", (x, 352, 120, 28), id::SNIPPET_SAVE);
        self.button(3, "Remove", (x + 130, 352, 100, 28), id::SNIPPET_REMOVE);

        // Exceptions
        let half = (w - 20) / 2;
        let right = x + half + 20;
        self.label(4, "Words never converted", (x, 50, half, 20), 0);
        self.list(4, (x, 72, half, 220), id::WORD_LIST);
        self.edit(4, (x, 300, half - 80, 24), id::WORD_EDIT, false);
        self.button(4, "Add", (x + half - 72, 299, 72, 26), id::WORD_ADD);
        self.button(4, "Remove", (x, 332, 90, 26), id::WORD_REMOVE);
        self.label(4, "Apps where Klavko is off", (right, 50, half, 20), 0);
        self.list(4, (right, 72, half, 220), id::APP_LIST);
        self.edit(4, (right, 300, half - 80, 24), id::APP_EDIT, false);
        self.button(4, "Add", (right + half - 72, 299, 72, 26), id::APP_ADD);
        self.button(4, "Remove", (right, 332, 90, 26), id::APP_REMOVE);
        self.label(
            4,
            "Apps by file name, e.g. KeePass.exe (Task Manager → Details shows it).",
            (x, 372, w, 36),
            0,
        );
    }

    fn show_tab(&mut self, tab: usize) {
        self.tab = tab;
        draw::set_tab(tab);
        draw::redraw(&self.tab_buttons);
        for &(t, hwnd) in &self.controls {
            let shown = t == tab || t == ALWAYS;
            // SAFETY: our own controls.
            unsafe { ShowWindow(hwnd, if shown { SW_SHOW } else { SW_HIDE }) };
        }
        if tab != HOTKEYS_TAB {
            lock(&self.shared).recording = None;
        }
    }

    /// Shows the shared state in the controls.
    fn refresh(&mut self) {
        let s = lock(&self.shared);
        let c = s.config.clone();
        let layouts = s.layout_ids();
        let recording = s.recording;
        let autostart = s.autostart;
        drop(s);

        for (id, on) in [
            (id::AUTO_CONVERT, c.auto_convert),
            (id::INVERTED_CAPS, c.fix_inverted_caps),
            (id::TWO_CAPS, c.fix_two_initial_caps),
            (id::SOUNDS, c.play_sounds),
            (id::INDICATOR, c.show_indicator),
            (id::CLIPBOARD, c.clipboard_history),
            (id::AUTOSTART, autostart),
            (id::AUTO_UPDATES, c.check_updates),
        ] {
            send(self.item(id), BM_SETCHECK, usize::from(on), 0);
        }
        send(
            self.item(id::SENSITIVITY),
            CB_SETCURSEL,
            model::sensitivity_index(c.sensitivity),
            0,
        );
        set_text(
            self.item(id::SENSITIVITY_HINT),
            model::sensitivity_hint(c.sensitivity),
        );
        send(
            self.item(id::LEARN),
            CB_SETCURSEL,
            (c.learn_after_undos as usize).min(5),
            0,
        );

        // Languages
        let possible = possible_pairs(&layouts);
        if possible != self.pairs {
            for b in std::mem::take(&mut self.pair_boxes) {
                self.controls.retain(|&(_, h)| h != b);
                self.rects.retain(|&(h, _)| h != b);
                self.kinds.retain(|&(h, _)| h != b);
                // SAFETY: our own control.
                unsafe { DestroyWindow(b) };
            }
            let name = |id: &str| {
                layouts
                    .iter()
                    .find(|(l, _)| l == id)
                    .map_or_else(|| id.to_string(), |(l, lang)| model::layout_name(*lang, l))
            };
            for (i, (a, b)) in possible.iter().enumerate().take(id::MAX_PAIRS as usize) {
                let title = format!("{} ↔ {}", name(a), name(b));
                let rect = (20, 76 + 26 * i as i32, WIDTH - 40, 22);
                let h = self.check(1, &title, rect, id::PAIR + i as i32);
                self.pair_boxes.push(h);
            }
            self.pairs = possible.clone();
            self.show_tab(self.tab);
        }
        let active = c.active_pairs(&layouts);
        for (pair, b) in self.pairs.iter().zip(&self.pair_boxes) {
            send(*b, BM_SETCHECK, usize::from(active.contains(pair)), 0);
        }
        set_text(
            self.item(id::PAIRS_NOTE),
            if possible.is_empty() {
                "Add an English layout and a Ukrainian or Russian one in Windows Settings → \
                 Time & language → Language & region."
            } else {
                "Layouts come from Windows Settings → Time & language → Language & region."
            },
        );
        // SAFETY: our own controls.
        unsafe {
            EnableWindow(self.item(id::DEFAULT_PAIRS), i32::from(c.pairs.is_some()));
            EnableWindow(
                self.item(id::RESTORE_HOTKEYS),
                i32::from(!c.windows_hotkeys.is_empty()),
            );
        }

        // Hotkeys
        for (i, action) in HotkeyAction::ALL.iter().enumerate() {
            let label = model::hotkey_label(&c.hotkey(*action), recording == Some(*action));
            set_text(self.item(id::HOTKEY + i as i32), &label);
        }

        // Snippets
        let list = self.item(id::SNIPPET_LIST);
        send(list, LB_RESETCONTENT, 0, 0);
        self.snippet_keys = c.snippets.keys().cloned().collect();
        for (abbr, text) in &c.snippets {
            let line = wide(&model::snippet_line(abbr, text));
            send(list, LB_ADDSTRING, 0, line.as_ptr() as isize);
        }

        // Exceptions and apps
        let list = self.item(id::WORD_LIST);
        send(list, LB_RESETCONTENT, 0, 0);
        self.words = model::sorted_exceptions(&c);
        for w in &self.words {
            send(list, LB_ADDSTRING, 0, wide(w).as_ptr() as isize);
        }
        let list = self.item(id::APP_LIST);
        send(list, LB_RESETCONTENT, 0, 0);
        for a in &c.excluded_apps {
            send(list, LB_ADDSTRING, 0, wide(a).as_ptr() as isize);
        }
    }

    fn selected(&self, list: i32) -> Option<usize> {
        let i = send(self.item(list), LB_GETCURSEL, 0, 0);
        usize::try_from(i).ok()
    }

    fn clear_snippet_fields(&self) {
        set_text(self.item(id::SNIPPET_ABBR), "");
        set_text(self.item(id::SNIPPET_TEXT), "");
    }

    /// Enter in a text box presses its button.
    fn default_button(&self) -> Option<i32> {
        // SAFETY: plain query.
        let focus = unsafe { GetFocus() };
        [
            (id::WORD_EDIT, id::WORD_ADD),
            (id::APP_EDIT, id::APP_ADD),
            (id::SNIPPET_ABBR, id::SNIPPET_SAVE),
        ]
        .into_iter()
        .find(|(edit, _)| self.item(*edit) == focus)
        .map(|(_, button)| button)
    }

    /// A click or a choice in control `id`.
    fn command(&mut self, id: i32, code: u32) {
        if (id::TAB..id::TAB + TAB_NAMES.len() as i32).contains(&id) {
            self.show_tab((id - id::TAB) as usize);
            self.refresh();
            return;
        }
        let id = if id == IDOK {
            match self.default_button() {
                Some(button) => button,
                None => return,
            }
        } else {
            id
        };
        if id == id::CHECK_UPDATES {
            super::updates::check();
            return;
        }
        let shared = self.shared.clone();
        let mut s = lock(&shared);
        let before = s.config.clone();
        let layouts = s.layout_ids();
        let hotkeys = id::HOTKEY..id::HOTKEY + HotkeyAction::ALL.len() as i32;
        let c = &mut s.config;
        match id {
            id::AUTO_CONVERT => c.auto_convert = !c.auto_convert,
            id::INVERTED_CAPS => c.fix_inverted_caps = !c.fix_inverted_caps,
            id::TWO_CAPS => c.fix_two_initial_caps = !c.fix_two_initial_caps,
            id::SOUNDS => c.play_sounds = !c.play_sounds,
            id::INDICATOR => c.show_indicator = !c.show_indicator,
            id::CLIPBOARD => c.clipboard_history = !c.clipboard_history,
            id::AUTO_UPDATES => c.check_updates = !c.check_updates,
            id::AUTOSTART => {
                super::autostart::set(!s.autostart);
                s.autostart = super::autostart::enabled();
            }
            id::SENSITIVITY if code == CBN_SELCHANGE => {
                let i = send(self.item(id), CB_GETCURSEL, 0, 0);
                if let Some((level, _)) = usize::try_from(i)
                    .ok()
                    .and_then(|i| model::SENSITIVITIES.get(i))
                {
                    c.sensitivity = *level;
                }
            }
            id::LEARN if code == CBN_SELCHANGE => {
                let i = send(self.item(id), CB_GETCURSEL, 0, 0);
                c.learn_after_undos = i.clamp(0, 5) as u32;
            }
            id::DEFAULT_PAIRS => c.pairs = None,
            n if (id::PAIR..id::PAIR + id::MAX_PAIRS).contains(&n) => {
                if let Some(pair) = self.pairs.get((n - id::PAIR) as usize) {
                    let on = !c.active_pairs(&layouts).contains(pair);
                    c.set_pair(&layouts, pair, on);
                }
            }
            n if hotkeys.contains(&n) => {
                let action = HotkeyAction::ALL[(n - id::HOTKEY) as usize];
                s.recording = (s.recording != Some(action)).then_some(action);
            }
            id::RESTORE_HOTKEYS => {
                c.windows_hotkeys.clear();
                s.recording = None;
            }
            id::SNIPPET_LIST if code == LBN_SELCHANGE => {
                if let Some(key) = self.selected(id).and_then(|i| self.snippet_keys.get(i)) {
                    set_text(self.item(id::SNIPPET_ABBR), key);
                    let text = c.snippets.get(key).cloned().unwrap_or_default();
                    set_text(self.item(id::SNIPPET_TEXT), &model::snippet_for_edit(&text));
                }
            }
            id::SNIPPET_SAVE => {
                let abbr = text_of(self.item(id::SNIPPET_ABBR));
                let text = text_of(self.item(id::SNIPPET_TEXT));
                if model::set_snippet(c, &abbr, &text) {
                    self.clear_snippet_fields();
                }
            }
            id::SNIPPET_REMOVE => {
                let selected = self.selected(id::SNIPPET_LIST);
                if let Some(key) = selected.and_then(|i| self.snippet_keys.get(i)) {
                    c.snippets.remove(key);
                    self.clear_snippet_fields();
                }
            }
            id::WORD_ADD => {
                model::add_exception(c, &text_of(self.item(id::WORD_EDIT)));
                set_text(self.item(id::WORD_EDIT), "");
            }
            id::WORD_REMOVE => {
                if let Some(word) = self.selected(id::WORD_LIST).and_then(|i| self.words.get(i)) {
                    c.exceptions.retain(|w| w != word);
                }
            }
            id::APP_ADD => {
                model::add_app(c, &text_of(self.item(id::APP_EDIT)));
                set_text(self.item(id::APP_EDIT), "");
            }
            id::APP_REMOVE => {
                if let Some(i) = self
                    .selected(id::APP_LIST)
                    .filter(|&i| i < c.excluded_apps.len())
                {
                    c.excluded_apps.remove(i);
                }
            }
            _ => return,
        }
        let changed = s.config != before;
        drop(s);
        if changed {
            // SAFETY: posting to the app window.
            unsafe { PostMessageW(self.notify, self.changed, 0, 0) };
        }
        // Show the result (recording and autostart are not in the config).
        refresh();
    }
}

/// The system message font (Segoe UI 9 pt) at `dpi`, with ClearType.
fn make_font(dpi: u32) -> HFONT {
    // SAFETY: the struct is sized for the call; plain GDI object creation.
    unsafe {
        let mut m: NONCLIENTMETRICSW = std::mem::zeroed();
        m.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        let ok = SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS,
            m.cbSize,
            &mut m as *mut _ as *mut _,
            0,
            dpi,
        );
        if ok != 0 {
            m.lfMessageFont.lfQuality = CLEARTYPE_QUALITY;
            return CreateFontIndirectW(&m.lfMessageFont);
        }
        CreateFontW(
            crate::ui::font_height(9, dpi),
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            0,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide("Segoe UI").as_ptr(),
        )
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Painting in the light or dark palette (see `settings_draw`).
    let painted = match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => draw::label_colors(wparam as HDC),
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => draw::field_colors(wparam as HDC),
        WM_ERASEBKGND => draw::erase(hwnd, wparam as HDC, TAB_LINE_Y).then_some(1),
        WM_DRAWITEM => {
            let d = &*(lparam as *const DRAWITEMSTRUCT);
            let tab = d.CtlID as i32 - id::TAB;
            (0..TAB_NAMES.len() as i32).contains(&tab).then(|| {
                draw::draw_tab(d, tab as usize);
                1
            })
        }
        WM_NOTIFY if (*(lparam as *const NMHDR)).code == NM_CUSTOMDRAW => {
            Some(draw::custom_draw(&*(lparam as *const NMCUSTOMDRAW)))
        }
        WM_SETTINGCHANGE if theme::is_theme_change(lparam) => {
            PostMessageW(hwnd, WM_RETHEME, 0, 0);
            None
        }
        _ => None,
    };
    if let Some(result) = painted {
        return result;
    }
    if msg == WM_DPICHANGED {
        // Moved to a monitor with another scale: Windows suggests the new size.
        let dpi = (wparam & 0xFFFF) as u32;
        STATE.with(|cell| {
            if let Some(state) = cell.try_borrow_mut().ok().as_mut().and_then(|s| s.as_mut()) {
                state.rescale(dpi);
            }
        });
        let r = &*(lparam as *const RECT);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        return 0;
    }
    if msg == WM_DESTROY {
        // Never borrowed here: `DestroyWindow` is only called outside the borrow.
        let state = STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.take()));
        draw::clear();
        if let Some(state) = state {
            DeleteObject(state.font);
            lock(&state.shared).recording = None;
        }
        WINDOW.store(0, Ordering::Relaxed);
        return 0;
    }
    if msg == WM_CLOSE {
        DestroyWindow(hwnd);
        return 0;
    }
    let handled = STATE.with(|cell| {
        // Messages sent while the state is borrowed (by our own updates of the
        // controls) need no handling.
        let mut guard = cell.try_borrow_mut().ok()?;
        let state = guard.as_mut()?;
        match msg {
            WM_COMMAND => state.command((wparam & 0xFFFF) as i32, (wparam >> 16) as u32),
            WM_REFRESH => state.refresh(),
            WM_RETHEME => state.apply_theme(theme::dark()),
            _ => return None,
        }
        Some(())
    });
    match handled {
        Some(()) => 0,
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Shows the window, or brings it to the front. `changed` is posted to
/// `notify` whenever the user changes a setting.
// `HWND`s are opaque handles that are never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn show(shared: &Handle, notify: HWND, changed: u32) {
    let existing = window();
    if !existing.is_null() {
        // SAFETY: our own window.
        unsafe {
            ShowWindow(existing, SW_RESTORE);
            SetForegroundWindow(existing);
        }
        refresh();
        return;
    }
    // The window and its controls are made DPI aware, so they are drawn at the
    // monitor's scale instead of being stretched (blurry text).
    let _dpi_aware = DpiAware::enter();
    // SAFETY: window creation with a static class name and window procedure;
    // the strings outlive the calls.
    let hwnd = unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&icc);
        let module = GetModuleHandleW(std::ptr::null());
        let class = wide("KlavkoSettings");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            // Painted in WM_ERASEBKGND, in the light or dark palette.
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hIcon: super::app_icon(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: WIDTH,
            bottom: HEIGHT,
        };
        AdjustWindowRectEx(&mut rect, style, 0, 0);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Klavko Settings").as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        );
        // Now that the monitor is known, size the window for its DPI.
        let dpi = dpi_of(hwnd);
        if !hwnd.is_null() && dpi != crate::ui::BASE_DPI {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: scale(WIDTH, dpi),
                bottom: scale(HEIGHT, dpi),
            };
            AdjustWindowRectExForDpi(&mut rect, style, 0, 0, dpi);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        hwnd
    };
    if hwnd.is_null() {
        super::trace("settings: could not create the window");
        return;
    }
    let dpi = dpi_of(hwnd);
    let font = make_font(dpi);
    let mut state = State {
        hwnd,
        shared: shared.clone(),
        notify,
        changed,
        font,
        dpi,
        tab_buttons: Vec::new(),
        kinds: Vec::new(),
        controls: Vec::new(),
        rects: Vec::new(),
        tab: 0,
        pairs: Vec::new(),
        pair_boxes: Vec::new(),
        snippet_keys: Vec::new(),
        words: Vec::new(),
    };
    let dark = theme::dark();
    draw::set(dark);
    state.build();
    state.apply_theme(dark);
    state.show_tab(0);
    state.refresh();
    STATE.with(|s| *s.borrow_mut() = Some(state));
    WINDOW.store(hwnd as usize, Ordering::Relaxed);
    // SAFETY: our own window.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}

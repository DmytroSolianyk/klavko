//! `klavko --e2e`: an end-to-end test on a real Windows desktop (CI).
//!
//! Opens a window with a text box, starts the app on this thread and types
//! `ghbdsn ` with real key events from another thread. Expects the text box to
//! say `привіт ` and the window to switch to Ukrainian; then Backspace undoes it.
//! Then the selection tools and the clipboard menu (Ctrl+Alt+V) with its history.

use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetKeyboardLayout, SendInput, SetFocus, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, VK_MENU,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowW, GetForegroundWindow, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, PostMessageW, PostQuitMessage, RegisterClassW,
    SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow, SW_SHOW, WM_CLOSE, WM_COMMAND,
    WM_DESTROY, WNDCLASSW, WS_BORDER, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use super::layouts::{self, Loaded};
use super::{app, autostart, clipboard, settings, wide};
use crate::config::Config;
use crate::hotkeys::{Hotkey, HotkeyAction, Modifier};

unsafe extern "system" fn test_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE | WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        // Includes WM_INPUTLANGCHANGEREQUEST: the default switches this thread's layout.
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Raw handle that may cross threads (only used for messages, which is thread-safe).
#[derive(Clone, Copy)]
struct Handle(usize);

impl Handle {
    fn hwnd(self) -> HWND {
        self.0 as HWND
    }
}

fn scan_input(scan: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: scan,
                dwFlags: KEYEVENTF_SCANCODE | if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Presses keys by scan code, as a physical keyboard would.
fn press(scans: &[u16]) {
    for &scan in scans {
        let inputs = [scan_input(scan, false), scan_input(scan, true)];
        // SAFETY: valid INPUT array.
        unsafe { SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
        thread::sleep(Duration::from_millis(30));
    }
}

/// Key down (`true`) and up events by scan code, in order.
fn keys(events: &[(u16, bool)]) {
    for &(scan, down) in events {
        let input = [scan_input(scan, !down)];
        // SAFETY: valid INPUT array.
        unsafe { SendInput(1, input.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
        thread::sleep(Duration::from_millis(30));
    }
}

/// Replaces the text box contents and selects all of it.
fn set_selected(edit: Handle, text: &str) {
    const EM_SETSEL: u32 = 0x00B1;
    // SAFETY: messages to a control of the test thread, which is pumping messages.
    unsafe {
        SetWindowTextW(edit.hwnd(), wide(text).as_ptr());
        SendMessageW(edit.hwnd(), EM_SETSEL, 0, -1);
    }
}

fn text(edit: Handle) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: the buffer size is passed in; GetWindowTextW on another thread's
    // control sends WM_GETTEXT, which the test thread's message loop answers.
    let n = unsafe { GetWindowTextW(edit.hwnd(), buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn foreground_layout() -> String {
    // SAFETY: plain queries.
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut());
        layouts::id(GetKeyboardLayout(thread))
    }
}

struct Results {
    converted: String,
    layout: String,
    undone: String,
    selection: String,
    selection_layout: String,
    translit: String,
    kept: String,
    menu_translit: String,
    menu_kept: String,
    menu_history: String,
    menu_clipboard: String,
    settings_opened: bool,
    settings_reopened: bool,
    settings_dpi_aware: bool,
    /// Luminance of the settings background in the light and dark palettes.
    settings_light: u32,
    settings_dark: u32,
}

/// Opens the settings window through the app, runs `during` with it, then
/// closes it. `false` if it did not show up.
fn settings_window(app_window: Handle, during: impl FnOnce(Handle)) -> bool {
    // SAFETY: posting to the app window; plain window queries.
    unsafe {
        PostMessageW(app_window.hwnd(), app::WM_OPEN_SETTINGS, 0, 0);
        for _ in 0..50 {
            thread::sleep(Duration::from_millis(100));
            let w = FindWindowW(std::ptr::null(), wide("Klavko Settings").as_ptr());
            if !w.is_null() && IsWindowVisible(w) != 0 {
                thread::sleep(Duration::from_millis(300));
                during(Handle(w as usize));
                PostMessageW(w, WM_CLOSE, 0, 0);
                thread::sleep(Duration::from_millis(500));
                return true;
            }
        }
        false
    }
}

/// Whether the window is drawn at the monitor's DPI rather than stretched.
fn dpi_aware(window: Handle) -> bool {
    use windows_sys::Win32::UI::HiDpi::{
        GetAwarenessFromDpiAwarenessContext, GetWindowDpiAwarenessContext,
        DPI_AWARENESS_PER_MONITOR_AWARE,
    };
    // SAFETY: plain queries.
    unsafe {
        GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(window.hwnd()))
            == DPI_AWARENESS_PER_MONITOR_AWARE
    }
}

/// Switches the settings window to the light or dark palette and returns the
/// luminance of its background. With `KLAVKO_SCREENSHOTS` set to a folder,
/// also saves every tab there as `.bmp` (CI uploads them, to check the look).
fn themed(window: Handle, dark: bool) -> u32 {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    let w = window.hwnd();
    super::theme::force(Some(dark));
    let dir = std::env::var_os("KLAVKO_SCREENSHOTS").map(std::path::PathBuf::from);
    if let Some(dir) = &dir {
        let _ = std::fs::create_dir_all(dir);
    }
    let theme = if dark { "dark" } else { "light" };
    // SAFETY: messages to a window of this process; plain GDI reads.
    unsafe {
        SendMessageW(w, settings::WM_RETHEME, 0, 0);
        for (i, name) in ["general", "languages", "hotkeys", "snippets", "exceptions"]
            .iter()
            .enumerate()
        {
            SendMessageW(w, WM_COMMAND, (settings::id::TAB + i as i32) as usize, 0);
            thread::sleep(Duration::from_millis(400));
            if let Some(dir) = &dir {
                let path = dir.join(format!("settings-{theme}-{name}.bmp"));
                super::screenshot::window(w, &path);
            }
        }
        SendMessageW(w, WM_COMMAND, settings::id::TAB as usize, 0);
        thread::sleep(Duration::from_millis(300));
        // A point of plain background, below the last control of the General tab.
        let dc = GetDC(w);
        let color = GetPixel(dc, 5, 5);
        ReleaseDC(w, dc);
        crate::ui::luminance(color)
    }
}

/// With `KLAVKO_SCREENSHOTS` set, saves the tray icon in a few states.
fn tray_screenshots() {
    use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;
    let Some(dir) = std::env::var_os("KLAVKO_SCREENSHOTS") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let _ = std::fs::create_dir_all(&dir);
    let size = super::tray::icon_size();
    for (text, paused, name) in [
        ("UA", false, "ua"),
        ("EN", false, "en"),
        ("RU", true, "paused"),
    ] {
        let icon = super::tray::draw_icon(text, paused);
        super::screenshot::icon(icon, size, &dir.join(format!("tray-{name}.bmp")));
        // SAFETY: the icon was created above.
        unsafe { DestroyIcon(icon) };
    }
    println!("screenshots saved to {}", dir.display());
}

/// Clicks a control of the settings window (as its `WM_COMMAND`).
fn click(window: Handle, id: i32) {
    // SAFETY: posting to a window of this process.
    unsafe { PostMessageW(window.hwnd(), WM_COMMAND, id as usize, 0) };
    thread::sleep(Duration::from_millis(300));
}

pub fn run() -> ExitCode {
    super::enable_trace();
    let (Some(us), Some(uk)) = (Loaded::new("00000409"), Loaded::new("00020422")) else {
        println!("FAIL load layouts");
        return ExitCode::FAILURE;
    };
    let uk_id = layouts::id(uk.hkl);

    // SAFETY: window creation with static class names and a static window procedure.
    let (window, edit) = unsafe {
        ActivateKeyboardLayout(us.hkl, 0);
        let module = GetModuleHandleW(std::ptr::null());
        let class = wide("KlavkoE2E");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(test_window_proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Klavko end-to-end test").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            100,
            100,
            500,
            150,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        );
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide("").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER,
            10,
            10,
            460,
            30,
            window,
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        );
        ShowWindow(window, SW_SHOW);
        if SetForegroundWindow(window) == 0 || GetForegroundWindow() != window {
            // The foreground lock lets a process take focus after an input event.
            let alt = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_MENU,
                            wScan: 0,
                            dwFlags: 0,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_MENU,
                            wScan: 0,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
            ];
            SendInput(2, alt.as_ptr(), std::mem::size_of::<INPUT>() as i32);
            SetForegroundWindow(window);
        }
        SetFocus(edit);
        (Handle(window as usize), Handle(edit as usize))
    };
    // SAFETY: plain query.
    let focused = unsafe { GetForegroundWindow() } == window.hwnd();
    println!(
        "{} test window has focus",
        if focused { "ok  " } else { "FAIL" }
    );
    if !focused {
        return ExitCode::FAILURE;
    }

    let app_window = app::create_window("Klavko e2e");
    app::start(app_window, Config::default(), None, false);
    let Some(hooks) = app::Hooks::install() else {
        println!("FAIL install hooks");
        return ExitCode::FAILURE;
    };

    let app_handle = Handle(app_window as usize);
    let typist = thread::spawn(move || {
        thread::sleep(Duration::from_millis(800));
        // g h b d s n Space
        press(&[0x22, 0x23, 0x30, 0x20, 0x1F, 0x31, 0x39]);
        thread::sleep(Duration::from_millis(800));
        let converted = text(edit);
        let layout = foreground_layout();
        press(&[0x0E]); // Backspace
        thread::sleep(Duration::from_millis(500));
        let undone = text(edit);

        // Selection tools. The user's clipboard must survive them.
        // The test window owns the clipboard: its thread runs the message loop.
        let owner = window.hwnd();
        clipboard::set_text(owner, "keep me", false);
        thread::sleep(Duration::from_millis(500));
        const CTRL: u16 = 0x1D;
        const ALT: u16 = 0x38;
        // Transliterate first, then convert: the order must not matter.
        set_selected(edit, "Київ");
        thread::sleep(Duration::from_millis(100));
        keys(&[
            (CTRL, true),
            (ALT, true),
            (0x26, true),
            (0x26, false),
            (ALT, false),
            (CTRL, false),
        ]);
        thread::sleep(Duration::from_millis(1500));
        let translit = text(edit);
        set_selected(edit, "Ghbdsn cdsn");
        thread::sleep(Duration::from_millis(100));
        keys(&[(CTRL, true), (CTRL, false), (CTRL, true), (CTRL, false)]);
        thread::sleep(Duration::from_millis(1500));
        let selection = text(edit);
        let selection_layout = foreground_layout();
        let kept = clipboard::text(owner).unwrap_or_default();

        // Clipboard menu. History so far: "keep me" (the tools' own clipboard
        // changes are not recorded). Copy "Київ": history is "Київ", "keep me".
        clipboard::set_text(owner, "Київ", false);
        thread::sleep(Duration::from_millis(500));
        let menu = |key: u16| {
            keys(&[
                (CTRL, true),
                (ALT, true),
                (0x2F, true), // V
                (0x2F, false),
                (ALT, false),
                (CTRL, false),
            ]);
            thread::sleep(Duration::from_millis(800));
            press(&[key]);
            thread::sleep(Duration::from_millis(1500));
        };
        set_selected(edit, "");
        menu(0x14); // T: Paste Transliterated
        let menu_translit = text(edit);
        let menu_kept = clipboard::text(owner).unwrap_or_default();
        set_selected(edit, "");
        menu(0x03); // 2: the second history item
        let menu_history = text(edit);
        let menu_clipboard = clipboard::text(owner).unwrap_or_default();

        // Settings window: turn sounds off, record Ctrl+Alt+K for
        // transliteration with real keys, close it and open it again.
        let settings_opened = settings_window(app_handle, |w| {
            click(w, settings::id::SOUNDS);
            let translit = HotkeyAction::ALL
                .iter()
                .position(|a| *a == HotkeyAction::Transliterate)
                .unwrap_or(0);
            click(w, settings::id::HOTKEY + translit as i32);
            keys(&[
                (CTRL, true),
                (ALT, true),
                (0x25, true), // K
                (0x25, false),
                (ALT, false),
                (CTRL, false),
            ]);
            thread::sleep(Duration::from_millis(500));
        });
        let mut settings_dpi_aware = false;
        let (mut settings_light, mut settings_dark) = (0, 0);
        let settings_reopened = settings_opened
            && settings_window(app_handle, |w| {
                settings_dpi_aware = dpi_aware(w);
                settings_light = themed(w, false);
                settings_dark = themed(w, true);
                super::theme::force(None);
                tray_screenshots();
            });

        // SAFETY: posting to a window owned by the test thread.
        unsafe { PostMessageW(window.hwnd(), WM_CLOSE, 0, 0) };
        Results {
            converted,
            layout,
            undone,
            selection,
            selection_layout,
            translit,
            kept,
            menu_translit,
            menu_kept,
            menu_history,
            menu_clipboard,
            settings_opened,
            settings_reopened,
            settings_dpi_aware,
            settings_light,
            settings_dark,
        }
    });

    app::message_loop();
    drop(hooks);
    let feedback = app::feedback();
    let config = app::config();
    app::stop();
    let Ok(r) = typist.join() else {
        println!("FAIL typing thread");
        return ExitCode::FAILURE;
    };

    let mut failures = 0;
    let mut expect = |name: &str, ok: bool, got: &str| {
        println!("{} {name} (got {got:?})", if ok { "ok  " } else { "FAIL" });
        failures += usize::from(!ok);
    };
    expect("ghbdsn → привіт", r.converted == "привіт ", &r.converted);
    expect("window switched to Ukrainian", r.layout == uk_id, &r.layout);
    expect("Backspace undoes", r.undone == "ghbdsn ", &r.undone);
    expect(
        "Ctrl Ctrl converts the selection",
        r.selection == "Привіт світ",
        &r.selection,
    );
    expect(
        "…and switches to Ukrainian",
        r.selection_layout == uk_id,
        &r.selection_layout,
    );
    expect(
        "Ctrl+Alt+L transliterates",
        r.translit == "Kyiv",
        &r.translit,
    );
    expect("clipboard restored", r.kept == "keep me", &r.kept);
    expect(
        "Ctrl+Alt+V, T pastes transliterated",
        r.menu_translit == "Kyiv",
        &r.menu_translit,
    );
    expect(
        "…and keeps the clipboard",
        r.menu_kept == "Київ",
        &r.menu_kept,
    );
    expect(
        "Ctrl+Alt+V, 2 pastes from history",
        r.menu_history == "keep me",
        &r.menu_history,
    );
    expect(
        "…and puts it on the clipboard",
        r.menu_clipboard == "keep me",
        &r.menu_clipboard,
    );
    expect(
        "layout indicator shown",
        feedback.indicator >= 1,
        &feedback.indicator.to_string(),
    );
    expect(
        "sounds played",
        feedback.sounds >= 3,
        &feedback.sounds.to_string(),
    );
    expect(
        "settings window opens",
        r.settings_opened,
        &r.settings_opened.to_string(),
    );
    expect(
        "…and opens again after closing",
        r.settings_reopened,
        &r.settings_reopened.to_string(),
    );
    expect(
        "settings window is per-monitor DPI aware (sharp text)",
        r.settings_dpi_aware,
        &r.settings_dpi_aware.to_string(),
    );
    expect(
        "settings window light palette",
        r.settings_light > 192,
        &r.settings_light.to_string(),
    );
    expect(
        "settings window dark palette",
        r.settings_dark < 64,
        &r.settings_dark.to_string(),
    );
    expect(
        "settings: sounds turned off",
        !config.play_sounds,
        &config.play_sounds.to_string(),
    );
    let translit = config.hotkey(HotkeyAction::Transliterate);
    expect(
        "settings: hotkey recorded with the keyboard",
        translit == Hotkey::chord(&[Modifier::Ctrl, Modifier::Alt], "KeyK"),
        &translit.display(),
    );
    // Start with Windows: on and off again, leaving it as it was.
    let was = autostart::enabled();
    autostart::set(true);
    let on = autostart::enabled();
    autostart::set(false);
    let off = !autostart::enabled();
    autostart::set(was);
    expect(
        "Start with Windows on and off",
        on && off,
        &format!("{on}/{off}"),
    );
    // Keep the layouts loaded until here.
    drop((us, uk));

    if failures == 0 {
        println!("e2e passed");
        ExitCode::SUCCESS
    } else {
        println!("e2e FAILED: {failures}");
        ExitCode::FAILURE
    }
}

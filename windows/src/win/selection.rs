//! Hotkeys on the selected text: copy it, transform it, paste the result, and
//! give the user their clipboard back. Runs on its own thread, because it waits
//! for other apps and must not hold up the keyboard hook.

use std::thread;
use std::time::{Duration, Instant};

use klavko_core::Engine;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL};

use super::{clipboard, send, trace, wide};
use crate::clips::Paste;
use crate::hotkeys::HotkeyAction;
use crate::tools::{transform, web_url};

/// Waits until the user lets go of Ctrl, Alt, Shift and Win, so the Ctrl+C we
/// send is not read as Ctrl+Alt+C.
pub fn wait_for_modifiers_up() {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1500) {
        // SAFETY: plain state queries.
        let held = [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .iter()
            .any(|&vk| unsafe { GetAsyncKeyState(vk as i32) } < 0);
        if !held {
            return;
        }
        thread::sleep(Duration::from_millis(15));
    }
}

/// Presses Ctrl+C and returns the copied text; `None` if nothing was selected.
/// Tries twice: an app that is busy with the clipboard (e.g. a clipboard sync)
/// can make the first copy fail.
fn copy_selection(owner: HWND) -> Option<String> {
    for attempt in 0..2 {
        let before = clipboard::sequence();
        send::shortcut_ctrl(0x43); // C
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(500) {
            thread::sleep(Duration::from_millis(20));
            if clipboard::sequence() != before {
                // Give the app a moment to finish writing all formats.
                thread::sleep(Duration::from_millis(20));
                return clipboard::text(owner).filter(|t| !t.is_empty());
            }
        }
        if attempt == 0 {
            trace("copy: no change, retrying");
        }
    }
    None
}

fn open_url(url: &str) {
    let url = wide(url);
    // SAFETY: NUL-terminated strings that outlive the call.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            wide("open").as_ptr(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Runs a selection hotkey; posts `done_message` to `notify` when finished,
/// with `wparam` 1 if the selection was replaced.
pub fn run(action: HotkeyAction, engine: Engine, notify: HWND, done_message: u32) {
    let notify = notify as usize;
    thread::spawn(move || {
        // The app window owns the clipboard while we use it: its thread runs a
        // message loop, so apps that message the owner (e.g. on copy) never wait.
        let owner = notify as HWND;
        trace(&format!("tool {action:?}: start"));
        let mut replaced = false;
        wait_for_modifiers_up();
        trace(&format!("focus: {}", super::focus::focused_class()));
        let saved = clipboard::snapshot(owner);
        let selected = copy_selection(owner);
        trace(if selected.is_some() {
            "copied"
        } else {
            "nothing copied"
        });
        match selected {
            Some(text) if matches!(action, HotkeyAction::SearchWeb | HotkeyAction::Translate) => {
                clipboard::restore(owner, &saved);
                if let Some(url) = web_url(action, &text) {
                    open_url(&url);
                }
            }
            Some(text) => match transform(action, &text, &engine) {
                Some(r) if clipboard::set_text(owner, &r.text, true) => {
                    trace("pasting");
                    replaced = true;
                    send::shortcut_ctrl(0x56); // V
                    if let Some(id) = &r.layout {
                        send::switch_layout(id);
                    }
                    // Give the app time to read the clipboard before restoring it.
                    thread::sleep(Duration::from_millis(400));
                    clipboard::restore(owner, &saved);
                }
                other => {
                    trace(if other.is_some() {
                        "set_text failed"
                    } else {
                        "no change"
                    });
                    clipboard::restore(owner, &saved)
                }
            },
            None => clipboard::restore(owner, &saved),
        }
        trace("done");
        // SAFETY: posting to the app window is always allowed.
        unsafe {
            PostMessageW(owner, done_message, usize::from(replaced), 0);
        }
    });
}

/// Pastes a clipboard-menu choice into the app in front; posts `done_message`
/// to `notify` when finished. `notify` (the app window) owns the clipboard.
pub fn paste(p: Paste, notify: HWND, done_message: u32) {
    let notify = notify as usize;
    thread::spawn(move || {
        let owner = notify as HWND;
        trace("paste: start");
        wait_for_modifiers_up();
        // Let the app in front take the keyboard back from the menu.
        thread::sleep(Duration::from_millis(100));
        trace(&format!("focus: {}", super::focus::focused_class()));
        let saved = p.restore.then(|| clipboard::snapshot(owner));
        // A history item goes back on the clipboard for good, like a copy;
        // otherwise the text is only passing through.
        if clipboard::set_text(owner, &p.text, p.restore) {
            send::shortcut_ctrl(0x56); // V
            if let Some(id) = &p.layout {
                send::switch_layout(id);
            }
            if let Some(saved) = &saved {
                thread::sleep(Duration::from_millis(400));
                clipboard::restore(owner, saved);
            }
        }
        trace("paste: done");
        // SAFETY: posting to the app window is always allowed.
        unsafe {
            PostMessageW(owner, done_message, 0, 0);
        }
    });
}

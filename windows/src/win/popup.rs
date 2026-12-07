//! Popup menus away from the tray: the clipboard menu under the text cursor.

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo,
    GetWindowThreadProcessId, SetForegroundWindow, TrackPopupMenu, GUITHREADINFO, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_TOPALIGN,
};

use super::wide;
use crate::clips::Entry;

/// Where to show a menu for the focused text field: just under the text
/// cursor, or at the mouse when the app has no system caret (many browsers and
/// modern apps draw their own).
// `HWND` is an opaque handle that is never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn menu_point(window: HWND) -> POINT {
    // SAFETY: plain queries with properly sized structs.
    unsafe {
        let thread = GetWindowThreadProcessId(window, std::ptr::null_mut());
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(thread, &mut info) != 0 && !info.hwndCaret.is_null() {
            let r = info.rcCaret;
            let mut pt = POINT {
                x: r.left,
                y: r.bottom,
            };
            if r.bottom > r.top && ClientToScreen(info.hwndCaret, &mut pt) != 0 {
                return pt;
            }
        }
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        pt
    }
}

/// The focused control of `window`'s thread (e.g. the text box), if any.
fn focused_control(window: HWND) -> HWND {
    // SAFETY: plain queries with a properly sized struct.
    unsafe {
        let thread = GetWindowThreadProcessId(window, std::ptr::null_mut());
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(thread, &mut info) != 0 {
            info.hwndFocus
        } else {
            std::ptr::null_mut()
        }
    }
}

/// Gives the keyboard back to `window` and, inside it, to `control`: plain
/// windows put the focus on themselves when activated, not on the text box.
fn give_back(window: HWND, control: HWND) {
    // SAFETY: plain window and thread calls; the input queues are detached again.
    unsafe {
        let thread = GetWindowThreadProcessId(window, std::ptr::null_mut());
        let me = GetCurrentThreadId();
        let attached = thread != 0 && thread != me && AttachThreadInput(me, thread, 1) != 0;
        SetForegroundWindow(window);
        if !control.is_null() {
            SetFocus(control);
        }
        if attached {
            AttachThreadInput(me, thread, 0);
        }
    }
}

/// Brings our window to the front so the menu gets the keyboard. Windows only
/// lets the foreground app hand focus over, so join its input queue for a moment.
fn take_foreground(hwnd: HWND) {
    // SAFETY: plain window and thread calls; the input queues are detached again.
    unsafe {
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, std::ptr::null_mut());
        let me = GetCurrentThreadId();
        let attached =
            fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, 1) != 0;
        SetForegroundWindow(hwnd);
        if attached {
            AttachThreadInput(me, fg_thread, 0);
        }
    }
}

/// Shows `entries` at `at` and returns the chosen id (0 = none). Gives the
/// foreground back to `previous` when the menu closes. Runs a modal loop, so the
/// caller must not hold borrowed app state.
// `HWND`s are opaque handles that are never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn show(hwnd: HWND, entries: &[Entry], at: POINT, previous: HWND) -> usize {
    let control = if previous.is_null() {
        std::ptr::null_mut()
    } else {
        focused_control(previous)
    };
    // SAFETY: the menu is created, used and destroyed here; strings outlive the calls.
    unsafe {
        let menu = CreatePopupMenu();
        for e in entries {
            match e {
                Entry::Item { id, title, enabled } => {
                    let flags = MF_STRING | if *enabled { 0 } else { MF_GRAYED };
                    AppendMenuW(menu, flags, *id, wide(title).as_ptr());
                }
                Entry::Separator => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
                }
            }
        }
        take_foreground(hwnd);
        let fg = GetForegroundWindow();
        super::trace(&format!(
            "menu: foreground is {}",
            if fg == hwnd {
                "klavko"
            } else if fg == previous {
                "previous"
            } else {
                "other"
            }
        ));
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_TOPALIGN,
            at.x,
            at.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        DestroyMenu(menu);
        if !previous.is_null() {
            give_back(previous, control);
        }
        chosen.max(0) as usize
    }
}

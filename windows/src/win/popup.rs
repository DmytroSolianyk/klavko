//! Popup menus away from the tray: the clipboard menu under the text cursor.

use windows_sys::Win32::Foundation::{HWND, LRESULT, POINT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo,
    GetMenuItemCount, GetMenuStringW, GetWindowThreadProcessId, SetForegroundWindow,
    TrackPopupMenu, GUITHREADINFO, HMENU, MF_BYPOSITION, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    MNC_EXECUTE, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_TOPALIGN,
};

use super::wide;
use crate::clips::Entry;

/// Bottom-left corner of the text cursor of `window`'s thread, on screen.
/// `None` when the app has no system caret (many browsers and modern apps
/// draw their own).
// `HWND` is an opaque handle that is never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn caret_point(window: HWND) -> Option<POINT> {
    // SAFETY: plain queries with properly sized structs.
    unsafe {
        let thread = GetWindowThreadProcessId(window, std::ptr::null_mut());
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(thread, &mut info) == 0 || info.hwndCaret.is_null() {
            return None;
        }
        let r = info.rcCaret;
        let mut pt = POINT {
            x: r.left,
            y: r.bottom,
        };
        (r.bottom > r.top && ClientToScreen(info.hwndCaret, &mut pt) != 0).then_some(pt)
    }
}

pub fn cursor_point() -> POINT {
    let mut pt = POINT { x: 0, y: 0 };
    // SAFETY: plain query.
    unsafe { GetCursorPos(&mut pt) };
    pt
}

/// Where to show a menu for the focused text field: just under the text
/// cursor, or at the mouse.
pub fn menu_point(window: HWND) -> POINT {
    caret_point(window).unwrap_or_else(cursor_point)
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

/// `WM_MENUCHAR`: a key matched no menu shortcut because the layout is not
/// Latin (T types «е» in Ukrainian). Match the shortcut by the physical key
/// instead: letter and digit key codes are the same in every layout.
// `HMENU` is an opaque handle that is never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn menu_char(menu: HMENU) -> LRESULT {
    // SAFETY: menu queries with a buffer whose size is passed in.
    unsafe {
        for pos in 0..GetMenuItemCount(menu).max(0) {
            let mut buf = [0u16; 128];
            let n = GetMenuStringW(
                menu,
                pos as u32,
                buf.as_mut_ptr(),
                buf.len() as i32,
                MF_BYPOSITION,
            );
            let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            if let Some(m) = crate::clips::mnemonic(&title).filter(char::is_ascii_alphanumeric) {
                if GetKeyState(m as i32) < 0 {
                    return ((MNC_EXECUTE as LRESULT) << 16) | pos as LRESULT;
                }
            }
        }
    }
    0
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

/// Shows `entries` under the text cursor of `previous` (or at the mouse) and returns the chosen id (0 = none). Gives the
/// foreground back to `previous` when the menu closes. Runs a modal loop, so the
/// caller must not hold borrowed app state.
// `HWND`s are opaque handles that are never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn show(hwnd: HWND, entries: &[Entry], previous: HWND) -> usize {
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
        // DPI aware: the menu is drawn sharp at the monitor's scale instead of
        // stretched, and its place is found in real pixels on any monitor.
        let _dpi_aware = super::DpiAware::enter();
        let at = menu_point(previous);
        // In the system's light or dark theme, like other context menus.
        super::theme::prepare_menus(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_TOPALIGN,
            at.x,
            at.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        drop(_dpi_aware);
        DestroyMenu(menu);
        if !previous.is_null() {
            give_back(previous, control);
        }
        chosen.max(0) as usize
    }
}

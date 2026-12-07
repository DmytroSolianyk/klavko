//! The Windows clipboard: save and restore everything on it, read and write text.

use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

use super::wide;

pub const CF_UNICODETEXT: u32 = 13;

/// Formats whose data is not plain memory (GDI objects, owner display) or that
/// Windows synthesises from others; they cannot be copied byte for byte.
fn copyable(format: u32) -> bool {
    !matches!(format, 2 | 3 | 9 | 14 | 0x80..=0x8F | 0x0200..=0x03FF)
}

/// Clipboard contents saved as `(format, bytes)`.
#[derive(Default)]
pub struct Saved(Vec<(u32, Vec<u8>)>);

/// The clipboard, open for as long as this lives.
struct Open;

impl Open {
    /// Another app may hold the clipboard for a moment: retry briefly.
    fn new(owner: HWND) -> Option<Self> {
        for _ in 0..50 {
            // SAFETY: closed again in `drop`.
            if unsafe { OpenClipboard(owner) } != 0 {
                return Some(Open);
            }
            thread::sleep(Duration::from_millis(20));
        }
        super::trace("clipboard: could not open");
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: we opened it.
        unsafe { CloseClipboard() };
    }
}

/// Changes every time anything is copied.
pub fn sequence() -> u32 {
    // SAFETY: plain query.
    unsafe { GetClipboardSequenceNumber() }
}

fn bytes_of(handle: HANDLE) -> Option<Vec<u8>> {
    if handle.is_null() {
        return None;
    }
    // SAFETY: clipboard memory handles are HGLOBALs; locked only while copied.
    unsafe {
        let size = GlobalSize(handle);
        let ptr = GlobalLock(handle) as *const u8;
        if ptr.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(ptr, size).to_vec();
        GlobalUnlock(handle);
        Some(data)
    }
}

fn global_from(bytes: &[u8]) -> HANDLE {
    // SAFETY: the allocation is at least `bytes.len()` (and never zero) bytes.
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
        if h.is_null() {
            return h;
        }
        let ptr = GlobalLock(h) as *mut u8;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            GlobalUnlock(h);
        }
        h
    }
}

pub fn snapshot(owner: HWND) -> Saved {
    let Some(_open) = Open::new(owner) else {
        return Saved::default();
    };
    let mut saved = Vec::new();
    let mut format = 0;
    loop {
        // SAFETY: the clipboard is open.
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        if copyable(format) {
            // SAFETY: the clipboard is open.
            if let Some(bytes) = bytes_of(unsafe { GetClipboardData(format) }) {
                saved.push((format, bytes));
            }
        }
    }
    Saved(saved)
}

/// Puts the saved contents back (also when the clipboard was empty).
pub fn restore(owner: HWND, saved: &Saved) {
    let Some(_open) = Open::new(owner) else {
        return;
    };
    // SAFETY: the clipboard is open; the system owns the handles once set.
    unsafe {
        EmptyClipboard();
        for (format, bytes) in &saved.0 {
            SetClipboardData(*format, global_from(bytes));
        }
    }
}

fn format(name: &str) -> u32 {
    // SAFETY: NUL-terminated name that outlives the call.
    unsafe { RegisterClipboardFormatW(wide(name).as_ptr()) }
}

/// Reads the text while the clipboard is open.
fn read_text() -> Option<String> {
    // SAFETY: only called with the clipboard open.
    let bytes = bytes_of(unsafe { GetClipboardData(CF_UNICODETEXT) })?;
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .take_while(|&u| u != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// Text on the clipboard, if any.
pub fn text(owner: HWND) -> Option<String> {
    let _open = Open::new(owner)?;
    read_text()
}

/// Text to keep in the clipboard history: `None` when there is no text or the
/// app that copied it asked clipboard managers to skip it (password managers,
/// Klavko's own temporary pastes).
pub fn text_for_history(owner: HWND) -> Option<String> {
    // SAFETY: plain queries.
    let skip = |name: &str| unsafe { IsClipboardFormatAvailable(format(name)) } != 0;
    if skip("ExcludeClipboardContentFromMonitorProcessing") || skip("Clipboard Viewer Ignore") {
        return None;
    }
    let _open = Open::new(owner)?;
    let history = format("CanIncludeInClipboardHistory");
    // SAFETY: the clipboard is open.
    if let Some(value) = bytes_of(unsafe { GetClipboardData(history) }) {
        if value.get(..4) == Some(&[0, 0, 0, 0]) {
            return None;
        }
    }
    read_text()
}

/// Puts text on the clipboard. `transient` marks it so clipboard managers and
/// Windows clipboard history skip it (used while replacing a selection).
pub fn set_text(owner: HWND, text: &str, transient: bool) -> bool {
    let Some(_open) = Open::new(owner) else {
        return false;
    };
    let bytes: Vec<u8> = wide(text).iter().flat_map(|u| u.to_le_bytes()).collect();
    // SAFETY: the clipboard is open; the system owns the handles once set.
    unsafe {
        EmptyClipboard();
        let ok = !SetClipboardData(CF_UNICODETEXT, global_from(&bytes)).is_null();
        if transient {
            for (name, value) in [
                ("ExcludeClipboardContentFromMonitorProcessing", 0u32),
                ("CanIncludeInClipboardHistory", 0),
                ("CanUploadToCloudClipboard", 0),
            ] {
                SetClipboardData(format(name), global_from(&value.to_le_bytes()));
            }
        }
        ok
    }
}

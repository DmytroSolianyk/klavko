//! Everything that calls Windows. Built only on Windows.

pub mod app;
pub mod clipboard;
pub mod e2e;
pub mod focus;
pub mod layouts;
pub mod selection;
pub mod self_test;
pub mod send;
pub mod tray;

/// A NUL-terminated UTF-16 string for Windows APIs.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Lets a GUI-subsystem build print to the console it was started from.
pub fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // SAFETY: fails harmlessly when there is no parent console.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

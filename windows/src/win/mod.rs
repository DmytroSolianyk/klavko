//! Everything that calls Windows. Built only on Windows.

pub mod app;
pub mod autostart;
pub mod clipboard;
pub mod e2e;
pub mod focus;
pub mod indicator;
pub mod layouts;
pub mod popup;
pub mod selection;
pub mod self_test;
pub mod send;
pub mod settings;
pub mod sound;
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

static TRACE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turns on step tracing (only `--e2e` does). Traces name steps, never text.
pub fn enable_trace() {
    TRACE.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn trace(step: &str) {
    if TRACE.load(std::sync::atomic::Ordering::Relaxed) {
        println!("  · {step}");
    }
}

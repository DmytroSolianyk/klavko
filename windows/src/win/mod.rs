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

/// The app icon linked in by `build.rs` (null in test binaries, which have none).
pub fn app_icon() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::LoadIconW;
    // SAFETY: an integer resource id is a valid MAKEINTRESOURCE pointer;
    // shared icons from LoadIconW need no cleanup.
    unsafe {
        LoadIconW(
            GetModuleHandleW(std::ptr::null()),
            usize::from(crate::resources::ICON_ID) as *const u16,
        )
    }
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

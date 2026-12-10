//! Everything that calls Windows. Built only on Windows.

pub mod app;
pub mod autostart;
pub mod clipboard;
pub mod e2e;
pub mod focus;
pub mod indicator;
pub mod layouts;
pub mod popup;
pub mod screenshot;
pub mod selection;
pub mod self_test;
pub mod send;
pub mod settings;
pub mod settings_draw;
pub mod sound;
pub mod theme;
pub mod tray;
pub mod updates;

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

/// While alive, windows this thread creates are per-monitor DPI aware: Windows
/// does not stretch them as bitmaps, so text stays sharp at 125–200 % scaling.
/// The rest of Klavko (hooks, caret positions, the layout indicator) stays
/// DPI-unaware, so its coordinates keep working as before.
pub struct DpiAware(windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT);

impl DpiAware {
    pub fn enter() -> Self {
        use windows_sys::Win32::UI::HiDpi::{
            SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        };
        // SAFETY: changes only this thread's DPI context; restored on drop.
        // Returns null on Windows before 10 1703, then nothing changes.
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for DpiAware {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: restores the context saved in `enter`.
            unsafe { windows_sys::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

/// The DPI of `hwnd`'s monitor (96 for DPI-unaware windows).
// `HWND`s are opaque handles that are never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn dpi_of(hwnd: windows_sys::Win32::Foundation::HWND) -> u32 {
    // SAFETY: plain query.
    match unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd) } {
        0 => crate::ui::BASE_DPI,
        dpi => dpi,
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

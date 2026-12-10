//! Light and dark appearance, following "Choose your app mode" in Windows
//! Settings.
//!
//! The title bar uses the documented `DWMWA_USE_IMMERSIVE_DARK_MODE`. Standard
//! controls get Explorer's own dark themes (`DarkMode_Explorer`,
//! `DarkMode_CFD`), and context menus follow the system through uxtheme's
//! `SetPreferredAppMode`, as Notepad++ and other Win32 apps do. Those are not
//! documented: if a future Windows drops them, controls stay light but work.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Once;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::UI::Controls::SetWindowTheme;

use super::wide;
use crate::ui::{apps_dark, dark_menus_supported};

/// 0: follow Windows; 1: light; 2: dark. Set only by `--e2e`, to take
/// screenshots of both.
static FORCED: AtomicU8 = AtomicU8::new(0);

/// Test hook: `Some(dark)` overrides the system theme.
pub fn force(dark: Option<bool>) {
    FORCED.store(dark.map_or(0, |d| 1 + u8::from(d)), Ordering::Relaxed);
}

/// Whether apps should be dark now.
pub fn dark() -> bool {
    match FORCED.load(Ordering::Relaxed) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    let mut value = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: reads one DWORD into `value`; strings outlive the call.
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut value as *mut u32 as *mut _,
            &mut size,
        )
    } == 0;
    apps_dark(ok.then_some(value))
}

/// Whether a `WM_SETTINGCHANGE` with this `lParam` is a theme change.
pub fn is_theme_change(lparam: isize) -> bool {
    if lparam == 0 {
        return false;
    }
    // SAFETY: for WM_SETTINGCHANGE, a non-null lParam is a NUL-terminated string.
    let text = unsafe {
        let p = lparam as *const u16;
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    };
    text == "ImmersiveColorSet"
}

/// Dark or light title bar.
// `HWND`s are opaque handles that are never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn title_bar(hwnd: HWND, dark: bool) {
    let value: i32 = dark.into();
    // SAFETY: passes a BOOL by pointer with its size.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &value as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// What a control is, for picking its dark theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Push buttons, checkboxes, lists: Explorer's theme.
    Explorer,
    /// Text boxes and drop-down lists: the common file dialog's theme.
    Field,
    /// Drawn by Klavko itself.
    Own,
}

/// Gives a control the dark or light variant of its visual style.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn control(hwnd: HWND, kind: Kind, dark: bool) {
    let name = match (kind, dark) {
        (Kind::Own, _) => return,
        (_, false) => None,
        (Kind::Explorer, true) => Some(wide("DarkMode_Explorer")),
        (Kind::Field, true) => Some(wide("DarkMode_CFD")),
    };
    // SAFETY: the theme name outlives the call; null restores the default.
    unsafe {
        SetWindowTheme(
            hwnd,
            name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
            std::ptr::null(),
        );
    }
}

type SetPreferredAppMode = unsafe extern "system" fn(i32) -> i32;
type AllowDarkModeForWindow = unsafe extern "system" fn(HWND, i32) -> i32;
type FlushMenuThemes = unsafe extern "system" fn();

/// uxtheme functions exported by ordinal only.
struct Uxtheme {
    allow_window: Option<AllowDarkModeForWindow>,
    flush_menus: Option<FlushMenuThemes>,
}

fn uxtheme() -> &'static Uxtheme {
    static INIT: Once = Once::new();
    static mut UX: Uxtheme = Uxtheme {
        allow_window: None,
        flush_menus: None,
    };
    INIT.call_once(|| {
        if !dark_menus_supported(windows_build()) {
            return;
        }
        // SAFETY: uxtheme stays loaded for the process; the ordinals have
        // these signatures from Windows 10 1903 on (checked above).
        unsafe {
            let lib = LoadLibraryW(wide("uxtheme.dll").as_ptr());
            if lib.is_null() {
                return;
            }
            let get = |ordinal: usize| GetProcAddress(lib, ordinal as *const u8);
            if let Some(f) = get(135) {
                let set: SetPreferredAppMode = std::mem::transmute(f);
                set(1); // AllowDark: follow the system
            }
            UX = Uxtheme {
                allow_window: get(133).map(|f| std::mem::transmute(f)),
                flush_menus: get(104).map(|f| std::mem::transmute(f)),
            };
        }
    });
    // SAFETY: written once inside `call_once`, read-only afterwards.
    unsafe { &*std::ptr::addr_of!(UX) }
}

/// Makes the context menus owned by `owner` follow the system theme. Call
/// right before showing a menu, so a theme change is picked up.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn prepare_menus(owner: HWND) {
    let ux = uxtheme();
    // SAFETY: functions resolved in `uxtheme`; `owner` is our window.
    unsafe {
        if let Some(allow) = ux.allow_window {
            allow(owner, 1);
        }
        if let Some(flush) = ux.flush_menus {
            flush();
        }
    }
}

/// The Windows build number (e.g. 26100), 0 if unknown.
fn windows_build() -> u32 {
    use windows_sys::Win32::System::SystemInformation::{GetVersionExW, OSVERSIONINFOW};
    // SAFETY: the struct is sized for the call. The manifest declares
    // Windows 10, so the real version is reported.
    unsafe {
        let mut v: OSVERSIONINFOW = std::mem::zeroed();
        v.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOW>() as u32;
        if GetVersionExW(&mut v) != 0 {
            v.dwBuildNumber
        } else {
            0
        }
    }
}

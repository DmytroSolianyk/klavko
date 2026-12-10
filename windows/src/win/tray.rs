//! The notification-area icon: shows the current language and holds the menu.

use windows_sys::Win32::Foundation::{HWND, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, GetTextExtentPoint32W, SelectObject, SetBkMode, SetTextColor, ANTIALIASED_QUALITY,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    FW_BOLD, TRANSPARENT,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    GetSystemMetrics, SetForegroundWindow, TrackPopupMenu, HICON, ICONINFO, MF_CHECKED, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, SM_CXSMICON, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
};

use super::wide;
use crate::ui;

/// Menu command ids.
pub mod cmd {
    pub const AUTO_CONVERT: usize = 1;
    pub const PAUSE: usize = 2;
    pub const OPEN_FOLDER: usize = 3;
    pub const QUIT: usize = 4;
    pub const KEEP_HISTORY: usize = 5;
    pub const CLEAR_HISTORY: usize = 6;
    pub const FIX_CLIPBOARD: usize = 7;
    pub const TRANSLITERATE_CLIPBOARD: usize = 8;
    /// Copy history item `n` back to the clipboard: `COPY_ITEM + n`.
    pub const COPY_ITEM: usize = 100;
    pub const SOUNDS: usize = 9;
    pub const INDICATOR: usize = 10;
    pub const AUTOSTART: usize = 11;
    pub const SETTINGS: usize = 12;
    pub const CHECK_UPDATES: usize = 13;
}

/// What the menu shows.
pub struct MenuState {
    pub title: String,
    pub auto_convert: bool,
    pub paused: bool,
    pub keep_history: bool,
    pub history: Vec<String>,
    pub play_sounds: bool,
    pub show_indicator: bool,
    pub autostart: bool,
}

/// Short label for a language: `EN`, `UA`, `RU`.
pub fn label(lang: Option<klavko_core::Lang>) -> &'static str {
    match lang {
        Some(klavko_core::Lang::En) => "EN",
        Some(klavko_core::Lang::Uk) => "UA",
        Some(klavko_core::Lang::Ru) => "RU",
        None => "··",
    }
}

pub struct Tray {
    hwnd: HWND,
    message: u32,
    icon: HICON,
}

impl Tray {
    pub fn new(hwnd: HWND, message: u32) -> Self {
        Self {
            hwnd,
            message,
            icon: std::ptr::null_mut(),
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        // SAFETY: all-zero is a valid NOTIFYICONDATAW.
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.hwnd;
        d.uID = 1;
        d
    }

    /// Adds the icon, or updates it if it is there (`add` after Explorer restarts).
    pub fn show(&mut self, text: &str, paused: bool, add: bool) {
        let icon = draw_icon(text, paused);
        let mut d = self.data();
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = self.message;
        d.hIcon = icon;
        let tip = wide(&format!(
            "Klavko — {text}{}",
            if paused { " (paused)" } else { "" }
        ));
        let n = tip.len().min(d.szTip.len());
        d.szTip[..n].copy_from_slice(&tip[..n]);
        // SAFETY: `d` is fully initialised for the flags set.
        unsafe {
            if add || Shell_NotifyIconW(NIM_MODIFY, &d) == 0 {
                Shell_NotifyIconW(NIM_ADD, &d);
            }
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
        }
        self.icon = icon;
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
}

/// Shows the menu at the mouse and returns the chosen command (0 = none).
/// Runs a modal loop, so the caller must not hold borrowed app state.
// `HWND` is an opaque handle that is never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn menu(hwnd: HWND, state: &MenuState) -> usize {
    let check = |on: bool| if on { MF_CHECKED } else { 0 };
    // SAFETY: the menus are created, used and destroyed here (the submenu with
    // its parent); `wide` strings live until each call returns.
    unsafe {
        let clip = CreatePopupMenu();
        AppendMenuW(
            clip,
            MF_STRING | check(state.keep_history),
            cmd::KEEP_HISTORY,
            wide("Keep History").as_ptr(),
        );
        if !state.history.is_empty() {
            AppendMenuW(clip, MF_SEPARATOR, 0, std::ptr::null());
            for (i, text) in state.history.iter().enumerate() {
                let title = crate::clips::title(text, 60).replace('&', "&&");
                AppendMenuW(clip, MF_STRING, cmd::COPY_ITEM + i, wide(&title).as_ptr());
            }
            AppendMenuW(
                clip,
                MF_STRING,
                cmd::CLEAR_HISTORY,
                wide("Clear History").as_ptr(),
            );
        }
        AppendMenuW(clip, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(
            clip,
            MF_STRING,
            cmd::FIX_CLIPBOARD,
            wide("Fix Layout in Clipboard").as_ptr(),
        );
        AppendMenuW(
            clip,
            MF_STRING,
            cmd::TRANSLITERATE_CLIPBOARD,
            wide("Transliterate Clipboard").as_ptr(),
        );

        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide(&state.title).as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, cmd::SETTINGS, wide("Settings…").as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(
            menu,
            MF_STRING | check(state.auto_convert),
            cmd::AUTO_CONVERT,
            wide("Auto-correction").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | check(state.paused),
            cmd::PAUSE,
            wide("Pause").as_ptr(),
        );
        AppendMenuW(menu, MF_POPUP, clip as usize, wide("Clipboard").as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(
            menu,
            MF_STRING | check(state.play_sounds),
            cmd::SOUNDS,
            wide("Play Sounds").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | check(state.show_indicator),
            cmd::INDICATOR,
            wide("Show Layout Next to Text Cursor").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | check(state.autostart),
            cmd::AUTOSTART,
            wide("Start with Windows").as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(
            menu,
            MF_STRING,
            cmd::OPEN_FOLDER,
            wide("Open Settings Folder").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            cmd::CHECK_UPDATES,
            wide("Check for Updates…").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | MF_GRAYED,
            0,
            wide(&format!("Version {}", crate::updates::CURRENT)).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, cmd::QUIT, wide("Quit Klavko").as_ptr());
        // A DPI-aware menu is drawn at the monitor's scale, not stretched,
        // in the system's light or dark theme.
        let _dpi_aware = super::DpiAware::enter();
        super::theme::prepare_menus(hwnd);
        let mut pt = std::mem::zeroed();
        GetCursorPos(&mut pt);
        // Required so the menu closes when the user clicks elsewhere.
        SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        DestroyMenu(menu);
        chosen.max(0) as usize
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        let d = self.data();
        // SAFETY: removing our own icon.
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &d);
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
        }
    }
}

/// The tray icon size in pixels at the real DPI (e.g. 24 or 32 px at 150 or
/// 200 %), so the icon is not drawn at 16 px and stretched by Windows.
pub fn icon_size() -> i32 {
    let _dpi_aware = super::DpiAware::enter();
    // SAFETY: plain query.
    unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16)
}

/// Draws a small rounded tile with the language code.
pub fn draw_icon(text: &str, paused: bool) -> HICON {
    // SAFETY: GDI objects are created, selected and released in order; the
    // pixel buffer belongs to the DIB section and is `size * size` pixels.
    unsafe {
        let size = icon_size();
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let old = SelectObject(dc, color);
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);

        // Background: blue (grey when paused), as 0xAARRGGBB.
        let bg: u32 = if paused { 0xFF80_8080 } else { 0xFF24_56D6 };
        pixels.fill(bg);

        // The largest bold font whose label fits with a margin on each side.
        let label = wide(text);
        let room = size - 2 * (size / 8).max(1);
        let mut height = size * 11 / 16;
        let font = loop {
            let font = CreateFontW(
                -height,
                0,
                0,
                0,
                FW_BOLD as i32,
                0,
                0,
                0,
                0,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide("Segoe UI").as_ptr(),
            );
            let old = SelectObject(dc, font);
            let mut extent: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(dc, label.as_ptr(), label.len() as i32 - 1, &mut extent);
            SelectObject(dc, old);
            if extent.cx <= room || height <= 6 {
                break font;
            }
            DeleteObject(font);
            height -= 1;
        };
        let old_font = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00FF_FFFF);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: size,
            bottom: size,
        };
        DrawTextW(
            dc,
            label.as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // GDI text clears the alpha byte: set alpha from the rounded tile's
        // coverage, so the corners are smooth.
        let radius = size as f32 / 4.5;
        for y in 0..size {
            for x in 0..size {
                let p = &mut pixels[(y * size + x) as usize];
                let cover = ui::coverage(x as u32, y as u32, size as u32, radius);
                let alpha = (cover * 255.0).round() as u32;
                *p = if alpha == 0 {
                    0
                } else {
                    (alpha << 24) | (*p & 0x00FF_FFFF)
                };
            }
        }

        SelectObject(dc, old_font);
        DeleteObject(font);
        SelectObject(dc, old);
        let mask = CreateBitmap(size, size, 1, 1, std::ptr::null());
        let info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info);
        DeleteObject(mask);
        DeleteObject(color);
        DeleteDC(dc);
        icon
    }
}

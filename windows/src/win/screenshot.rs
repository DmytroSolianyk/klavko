//! Screenshots for CI (`klavko --e2e` with `KLAVKO_SCREENSHOTS` set): the
//! settings window and the tray icon, saved as `.bmp`, so their look can be
//! checked without a Windows machine. Test-only; nothing here runs normally.

use std::path::Path;

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, CreateSolidBrush, DeleteDC, DeleteObject,
    FillRect, GetDC, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    HDC, SRCCOPY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DrawIconEx, GetWindowRect, DI_NORMAL, HICON};

use super::DpiAware;
use crate::ui::bmp;

/// A 32-bit top-down DIB section selected into a fresh memory DC.
struct Canvas {
    dc: HDC,
    bitmap: windows_sys::Win32::Graphics::Gdi::HBITMAP,
    old: windows_sys::Win32::Graphics::Gdi::HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Option<Self> {
        // SAFETY: the DIB section owns the pixel buffer; freed in `drop`.
        unsafe {
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut bits = std::ptr::null_mut();
            let bitmap =
                CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            Some(Self {
                dc,
                bitmap,
                old,
                bits: bits as *mut u8,
                width,
                height,
            })
        }
    }

    fn save(&self, path: &Path) {
        let len = (self.width * self.height * 4) as usize;
        // SAFETY: the DIB section holds exactly `len` bytes.
        let mut pixels = unsafe { std::slice::from_raw_parts(self.bits, len) }.to_vec();
        for p in pixels.as_chunks_mut::<4>().0 {
            p[3] = 255; // GDI leaves alpha at 0
        }
        if let Err(e) = std::fs::write(path, bmp(self.width as u32, self.height as u32, &pixels)) {
            println!("screenshot {}: {e}", path.display());
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created in `new`.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// Copies `hwnd` as it is on screen into `path`.
// `HWND`s are opaque handles that are never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn window(hwnd: HWND, path: &Path) {
    // Physical pixels, as the DPI-aware settings window is drawn.
    let _dpi_aware = DpiAware::enter();
    // SAFETY: plain queries and a copy from the screen DC.
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let Some(c) = Canvas::new(r.right - r.left, r.bottom - r.top) else {
            return;
        };
        let screen = GetDC(std::ptr::null_mut());
        BitBlt(
            c.dc, 0, 0, c.width, c.height, screen, r.left, r.top, SRCCOPY,
        );
        ReleaseDC(std::ptr::null_mut(), screen);
        c.save(path);
    }
}

/// Draws `icon` (`size` px) on a light and a dark background into `path`.
// `HICON`s are opaque handles that are never dereferenced here.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub fn icon(icon: HICON, size: i32, path: &Path) {
    let pad = size / 2;
    let Some(c) = Canvas::new(2 * (size + 2 * pad), size + 2 * pad) else {
        return;
    };
    // SAFETY: drawing into our own memory DC.
    unsafe {
        for (i, bg) in [0x00F3_F3F3u32, 0x0020_2020].into_iter().enumerate() {
            let x = i as i32 * (size + 2 * pad);
            let r = RECT {
                left: x,
                top: 0,
                right: x + size + 2 * pad,
                bottom: c.height,
            };
            let brush = CreateSolidBrush(bg);
            FillRect(c.dc, &r, brush);
            DeleteObject(brush);
            DrawIconEx(
                c.dc,
                x + pad,
                pad,
                icon,
                size,
                size,
                0,
                std::ptr::null_mut(),
                DI_NORMAL,
            );
        }
    }
    c.save(path);
}

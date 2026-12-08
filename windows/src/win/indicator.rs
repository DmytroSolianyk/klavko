//! The layout indicator: a small label (`EN`, `UA`) under the text cursor for a
//! moment after the layout changes. It never takes focus or clicks.

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, DrawTextW,
    EndPaint, FillRect, GetDC, GetTextExtentPoint32W, ReleaseDC, SelectObject, SetBkMode,
    SetTextColor, SetWindowRgn, ANTIALIASED_QUALITY, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    FW_SEMIBOLD, HFONT, PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, GetWindowTextW, KillTimer,
    RegisterClassW, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, GWLP_USERDATA, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_HIDE, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use super::{popup, wide};

const HIDE_TIMER: usize = 1;
const FADE_TIMER: usize = 2;
const VISIBLE_MS: u32 = 800;
const FADE_STEP_MS: u32 = 25;
const FADE_STEP: isize = 26;
const HEIGHT: i32 = 20;

fn font() -> HFONT {
    // SAFETY: plain GDI object creation; the caller deletes it.
    unsafe {
        CreateFontW(
            -12,
            0,
            0,
            0,
            FW_SEMIBOLD as i32,
            0,
            0,
            0,
            0,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            wide("Segoe UI").as_ptr(),
        )
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rect: RECT = std::mem::zeroed();
            windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect);
            let brush = CreateSolidBrush(0x0030_3030); // 0x00BBGGRR: dark grey
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
            let f = font();
            let old = SelectObject(dc, f);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            let mut buf = [0u16; 16];
            let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            DrawTextW(
                dc,
                buf.as_ptr(),
                n,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(dc, old);
            DeleteObject(f);
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER if wparam == HIDE_TIMER => {
            KillTimer(hwnd, HIDE_TIMER);
            SetTimer(hwnd, FADE_TIMER, FADE_STEP_MS, None);
            0
        }
        WM_TIMER if wparam == FADE_TIMER => {
            let alpha = GetWindowLongPtrW(hwnd, GWLP_USERDATA) - FADE_STEP;
            if alpha <= 0 {
                KillTimer(hwnd, FADE_TIMER);
                ShowWindow(hwnd, SW_HIDE);
            } else {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, alpha);
                SetLayeredWindowAttributes(hwnd, 0, alpha as u8, LWA_ALPHA);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct Indicator {
    hwnd: HWND,
}

impl Indicator {
    pub fn create() -> Self {
        // SAFETY: window creation with a static class name and window procedure.
        let hwnd = unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let class = wide("KlavkoIndicator");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: module,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                module,
                std::ptr::null(),
            )
        };
        Self { hwnd }
    }

    /// Shows `text` under the text cursor of `window` (or next to the mouse).
    pub fn show(&self, text: &str, window: HWND) {
        if self.hwnd.is_null() {
            return;
        }
        let (x, y) = match popup::caret_point(window) {
            Some(POINT { x, y }) => (x, y + 4),
            None => {
                let p = popup::cursor_point();
                (p.x + 12, p.y + 12)
            }
        };
        let label = wide(text);
        // SAFETY: our own window; GDI objects are released in order.
        unsafe {
            let dc = GetDC(self.hwnd);
            let f = font();
            let old = SelectObject(dc, f);
            let mut size: SIZE = std::mem::zeroed();
            GetTextExtentPoint32W(
                dc,
                label.as_ptr(),
                text.encode_utf16().count() as i32,
                &mut size,
            );
            SelectObject(dc, old);
            DeleteObject(f);
            ReleaseDC(self.hwnd, dc);
            let width = size.cx + 12;
            SetWindowTextW(self.hwnd, label.as_ptr());
            // The system owns the region once set.
            SetWindowRgn(
                self.hwnd,
                CreateRoundRectRgn(0, 0, width + 1, HEIGHT + 1, 8, 8),
                0,
            );
            KillTimer(self.hwnd, FADE_TIMER);
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 235);
            SetLayeredWindowAttributes(self.hwnd, 0, 235, LWA_ALPHA);
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                HEIGHT,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, std::ptr::null(), 1);
            SetTimer(self.hwnd, HIDE_TIMER, VISIBLE_MS, None);
        }
    }
}

impl Drop for Indicator {
    fn drop(&mut self) {
        // SAFETY: our own window.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

//! Painting the settings window in the current light or dark palette: the
//! background, label and field colours, the tab bar (Windows 11 style: text
//! with an accent underline) and, in dark mode, checkbox labels (themed
//! checkboxes always draw black text).
//!
//! `HDC`s and `HWND`s passed in are handles from the window's messages; they
//! are never dereferenced here.
//!
//! The look lives in thread-locals rather than the window's state, because
//! colour messages also arrive while that state is borrowed.

#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::cell::Cell;

use windows_sys::Win32::Foundation::{HWND, LRESULT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, DrawFocusRect, DrawTextW, FillRect, InvalidateRect,
    SelectObject, SetBkColor, SetBkMode, SetTextColor, DT_CALCRECT, DT_CENTER, DT_LEFT,
    DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC, HFONT, TRANSPARENT,
};
use windows_sys::Win32::UI::Controls::{
    CloseThemeData, DrawThemeBackground, GetThemePartSize, OpenThemeData, BP_CHECKBOX, BST_CHECKED,
    CBS_CHECKEDNORMAL, CBS_UNCHECKEDNORMAL, CDDS_PREPAINT, CDIS_DISABLED, CDIS_FOCUS, CDIS_HOT,
    CDIS_SELECTED, CDRF_DODEFAULT, CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, NMCUSTOMDRAW, ODS_FOCUS,
    ODS_NOFOCUSRECT, TS_TRUE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowLongW, GetWindowTextW, SendMessageW, BM_GETCHECK, BS_AUTOCHECKBOX,
    BS_TYPEMASK, GWL_STYLE, WM_GETFONT,
};

use super::{dpi_of, wide};
use crate::ui::{scale, Palette};

/// The palette with its brushes.
#[derive(Clone, Copy)]
struct Look {
    palette: Palette,
    background: HBRUSH,
    field: HBRUSH,
}

thread_local! {
    static LOOK: Cell<Option<Look>> = const { Cell::new(None) };
    static TAB: Cell<usize> = const { Cell::new(0) };
}

/// Switches to the light or dark palette.
pub fn set(dark: bool) {
    let palette = Palette::new(dark);
    // SAFETY: plain GDI object creation; the old brushes are no longer used
    // once the window repaints.
    let look = unsafe {
        Look {
            palette,
            background: CreateSolidBrush(palette.background),
            field: CreateSolidBrush(palette.field),
        }
    };
    if let Some(old) = LOOK.with(|l| l.replace(Some(look))) {
        delete(old);
    }
}

/// Frees the brushes (the window is gone).
pub fn clear() {
    if let Some(old) = LOOK.with(|l| l.take()) {
        delete(old);
    }
}

fn delete(look: Look) {
    // SAFETY: brushes created in `set`.
    unsafe {
        DeleteObject(look.background);
        DeleteObject(look.field);
    }
}

fn look() -> Option<Look> {
    LOOK.with(Cell::get)
}

pub fn palette() -> Palette {
    look().map_or(Palette::LIGHT, |l| l.palette)
}

pub fn set_tab(tab: usize) {
    TAB.with(|t| t.set(tab));
}

/// `WM_CTLCOLORSTATIC` / `WM_CTLCOLORBTN`: labels and checkboxes.
pub fn label_colors(hdc: HDC) -> Option<LRESULT> {
    let l = look()?;
    // SAFETY: the DC is the one passed with the message.
    unsafe {
        SetBkColor(hdc, l.palette.background);
        SetTextColor(hdc, l.palette.text);
    }
    Some(l.background as LRESULT)
}

/// `WM_CTLCOLOREDIT` / `WM_CTLCOLORLISTBOX`: text boxes and lists.
pub fn field_colors(hdc: HDC) -> Option<LRESULT> {
    let l = look()?;
    // SAFETY: the DC is the one passed with the message.
    unsafe {
        SetBkColor(hdc, l.palette.field);
        SetTextColor(hdc, l.palette.text);
    }
    Some(l.field as LRESULT)
}

/// `WM_ERASEBKGND`: the background and the line under the tabs at `line_y`
/// (96-DPI units).
pub fn erase(hwnd: HWND, hdc: HDC, line_y: i32) -> bool {
    let Some(l) = look() else {
        return false;
    };
    let dpi = dpi_of(hwnd);
    // SAFETY: painting into the DC passed with the message.
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        FillRect(hdc, &r, l.background);
        let line = RECT {
            left: scale(10, dpi),
            top: scale(line_y, dpi),
            right: r.right - scale(10, dpi),
            bottom: scale(line_y, dpi) + scale(1, dpi).max(1),
        };
        let brush = CreateSolidBrush(l.palette.separator);
        FillRect(hdc, &line, brush);
        DeleteObject(brush);
    }
    true
}

fn text_of(hwnd: HWND) -> Vec<u16> {
    let mut buf = [0u16; 256];
    // SAFETY: the buffer size is passed in.
    let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    buf[..n].to_vec()
}

/// `WM_DRAWITEM` for tab `index`: its name, and an accent underline when
/// it is the open tab.
pub fn draw_tab(d: &DRAWITEMSTRUCT, index: usize) {
    let l = look().map_or((Palette::LIGHT, std::ptr::null_mut()), |l| {
        (l.palette, l.background)
    });
    let (p, background) = l;
    let selected = TAB.with(Cell::get) == index;
    let dpi = dpi_of(d.hwndItem);
    let text = text_of(d.hwndItem);
    // SAFETY: painting into the DC passed with the message.
    unsafe {
        let mut r = d.rcItem;
        if background.is_null() {
            let b = CreateSolidBrush(p.background);
            FillRect(d.hDC, &r, b);
            DeleteObject(b);
        } else {
            FillRect(d.hDC, &r, background);
        }
        let font = SendMessageW(d.hwndItem, WM_GETFONT, 0, 0) as HFONT;
        let old = SelectObject(d.hDC, font);
        SetBkMode(d.hDC, TRANSPARENT as i32);
        SetTextColor(d.hDC, if selected { p.text } else { p.muted });
        DrawTextW(
            d.hDC,
            text.as_ptr(),
            text.len() as i32,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(d.hDC, old);
        if selected {
            let (w, h) = (scale(16, dpi), scale(3, dpi).max(2));
            let cx = (d.rcItem.left + d.rcItem.right) / 2;
            let bar = RECT {
                left: cx - w / 2,
                top: d.rcItem.bottom - h - scale(2, dpi),
                right: cx + w / 2,
                bottom: d.rcItem.bottom - scale(2, dpi),
            };
            let b = CreateSolidBrush(p.accent);
            FillRect(d.hDC, &bar, b);
            DeleteObject(b);
        }
        if d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0 {
            let mut f = d.rcItem;
            f.left += 2;
            f.top += 2;
            f.right -= 2;
            f.bottom -= 2;
            DrawFocusRect(d.hDC, &f);
        }
    }
}

/// Repaints the tab buttons after the open tab changed.
pub fn redraw(buttons: &[HWND]) {
    for &b in buttons {
        // SAFETY: our own controls.
        unsafe { InvalidateRect(b, std::ptr::null(), 1) };
    }
}

/// `NM_CUSTOMDRAW` from a button. In dark mode a checkbox is drawn here:
/// its themed glyph, then its label in the palette's text colour.
pub fn custom_draw(nm: &NMCUSTOMDRAW) -> LRESULT {
    let Some(l) = look().filter(|l| l.palette.dark) else {
        return CDRF_DODEFAULT as LRESULT;
    };
    let hwnd = nm.hdr.hwndFrom;
    // SAFETY: plain query.
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
    if nm.dwDrawStage != CDDS_PREPAINT || style & BS_TYPEMASK as u32 != BS_AUTOCHECKBOX as u32 {
        return CDRF_DODEFAULT as LRESULT;
    }
    let p = l.palette;
    let dpi = dpi_of(hwnd);
    let flags = nm.uItemState;
    // SAFETY: painting into the DC passed with the message; the theme handle
    // is closed before returning.
    unsafe {
        let checked = SendMessageW(hwnd, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
        let base = if checked {
            CBS_CHECKEDNORMAL
        } else {
            CBS_UNCHECKEDNORMAL
        };
        let state = base
            + if flags & CDIS_DISABLED != 0 {
                3
            } else if flags & CDIS_SELECTED != 0 {
                2
            } else if flags & CDIS_HOT != 0 {
                1
            } else {
                0
            };
        let r = nm.rc;
        FillRect(nm.hdc, &r, l.background);
        let theme = OpenThemeData(hwnd, wide("Button").as_ptr());
        let mut size = SIZE {
            cx: scale(13, dpi),
            cy: scale(13, dpi),
        };
        if theme != 0 {
            GetThemePartSize(
                theme,
                nm.hdc,
                BP_CHECKBOX,
                state,
                std::ptr::null(),
                TS_TRUE,
                &mut size,
            );
        }
        let top = r.top + (r.bottom - r.top - size.cy) / 2;
        let glyph = RECT {
            left: r.left,
            top,
            right: r.left + size.cx,
            bottom: top + size.cy,
        };
        if theme != 0 {
            DrawThemeBackground(theme, nm.hdc, BP_CHECKBOX, state, &glyph, std::ptr::null());
            CloseThemeData(theme);
        }
        let font = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
        let old = SelectObject(nm.hdc, font);
        SetBkMode(nm.hdc, TRANSPARENT as i32);
        SetTextColor(
            nm.hdc,
            if flags & CDIS_DISABLED != 0 {
                p.muted
            } else {
                p.text
            },
        );
        let text = text_of(hwnd);
        let mut label = RECT {
            left: glyph.right + scale(6, dpi),
            ..r
        };
        DrawTextW(
            nm.hdc,
            text.as_ptr(),
            text.len() as i32,
            &mut label,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        if flags & CDIS_FOCUS != 0 {
            let mut f = label;
            DrawTextW(
                nm.hdc,
                text.as_ptr(),
                text.len() as i32,
                &mut f,
                DT_LEFT | DT_SINGLELINE | DT_CALCRECT,
            );
            let h = f.bottom - f.top;
            f.top = r.top + (r.bottom - r.top - h) / 2;
            f.bottom = f.top + h;
            f.left -= 1;
            f.right += 1;
            DrawFocusRect(nm.hdc, &f);
        }
        SelectObject(nm.hdc, old);
    }
    CDRF_SKIPDEFAULT as LRESULT
}

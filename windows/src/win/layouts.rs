//! Keyboard layouts installed in Windows, read into core [`Layout`] tables.

use std::collections::HashSet;

use klavko_core::{Key, Lang, Layout};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayoutList, LoadKeyboardLayoutW, MapVirtualKeyExW, ToUnicodeEx,
    UnloadKeyboardLayout, HKL, KLF_NOTELLSHELL, MAPVK_VSC_TO_VK_EX, VK_CONTROL, VK_MENU, VK_SHIFT,
};

use super::wide;
use crate::scancodes::scan_for_key;

/// `ToUnicodeEx` flag: do not change the keyboard state (Windows 10 1607+),
/// so reading a dead key does not affect what the user types next.
const NO_STATE_CHANGE: u32 = 0x4;

/// Layouts in the user's list, in the order Windows shows them.
pub fn installed() -> Vec<HKL> {
    // SAFETY: the first call only returns the count; the buffer has that many slots.
    unsafe {
        let n = GetKeyboardLayoutList(0, std::ptr::null_mut());
        let mut list: Vec<HKL> = vec![std::ptr::null_mut(); n.max(0) as usize];
        let got = GetKeyboardLayoutList(n, list.as_mut_ptr());
        list.truncate(got.max(0) as usize);
        list
    }
}

/// A stable id for a layout: its handle as 8 hex digits, e.g. `04220422`.
pub fn id(hkl: HKL) -> String {
    format!("{:08x}", hkl as usize as u32)
}

/// The language a layout types in, from the low word of its handle.
pub fn lang(hkl: HKL) -> Option<Lang> {
    match (hkl as usize) & 0x3FF {
        0x09 => Some(Lang::En),
        0x22 => Some(Lang::Uk),
        0x19 => Some(Lang::Ru),
        _ => None,
    }
}

/// The character a key produces, if it produces exactly one (not a dead key).
fn char_for(hkl: HKL, key: Key, shift: bool) -> Option<char> {
    char_with(hkl, key, if shift { &[VK_SHIFT] } else { &[] })
}

/// Keys that type a character with AltGr (Ctrl+Alt) in this layout.
pub fn altgr_keys(hkl: HKL) -> HashSet<Key> {
    Key::ALL
        .iter()
        .copied()
        .filter(|&k| {
            char_with(hkl, k, &[VK_CONTROL, VK_MENU]).is_some()
                || char_with(hkl, k, &[VK_CONTROL, VK_MENU, VK_SHIFT]).is_some()
        })
        .collect()
}

fn char_with(hkl: HKL, key: Key, held: &[u16]) -> Option<char> {
    let scan = scan_for_key(key);
    let mut state = [0u8; 256];
    for &vk in held {
        state[vk as usize] = 0x80;
    }
    let mut buf = [0u16; 8];
    // SAFETY: the state and output buffers are valid for the given sizes.
    let n = unsafe {
        let vk = MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, hkl);
        if vk == 0 {
            return None;
        }
        ToUnicodeEx(
            vk,
            scan,
            state.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as i32,
            NO_STATE_CHANGE,
            hkl,
        )
    };
    if n != 1 {
        return None; // nothing, a dead key (-1) or several characters
    }
    char::from_u32(buf[0] as u32).filter(|c| !c.is_control())
}

/// Reads a layout's table. `None` for languages Klavko does not handle.
pub fn read(hkl: HKL) -> Option<Layout> {
    let lang = lang(hkl)?;
    let entries = Key::ALL
        .iter()
        .filter_map(|&key| Some((key, char_for(hkl, key, false)?, char_for(hkl, key, true)?)));
    Some(Layout::from_entries(id(hkl), lang, entries))
}

/// Layouts loaded for a test and unloaded again when dropped, unless the
/// user already had them.
pub struct Loaded {
    pub hkl: HKL,
    added: bool,
}

impl Loaded {
    /// Loads a layout by its KLID, e.g. `00000422` (Ukrainian).
    pub fn new(klid: &str) -> Option<Self> {
        let before = installed();
        let name = wide(klid);
        // SAFETY: `name` is NUL-terminated.
        let hkl = unsafe { LoadKeyboardLayoutW(name.as_ptr(), KLF_NOTELLSHELL) };
        if hkl.is_null() {
            return None;
        }
        Some(Self {
            hkl,
            added: !before.contains(&hkl),
        })
    }
}

impl Drop for Loaded {
    fn drop(&mut self) {
        if self.added {
            // SAFETY: we loaded this layout ourselves.
            unsafe { UnloadKeyboardLayout(self.hkl) };
        }
    }
}

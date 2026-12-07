//! Start with Windows: a value under `HKCU\…\CurrentVersion\Run` (no admin rights).

use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

use super::wide;
use crate::feedback::{autostart_command, autostart_matches, AUTOSTART_NAME};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn exe() -> Option<String> {
    Some(std::env::current_exe().ok()?.to_string_lossy().into_owned())
}

/// Whether Windows starts this copy of Klavko at sign-in.
pub fn enabled() -> bool {
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: the buffer size in bytes is passed in.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            wide(AUTOSTART_NAME).as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return false;
    }
    let len = (size as usize / 2).saturating_sub(1).min(buf.len());
    let command = String::from_utf16_lossy(&buf[..len]);
    exe().is_some_and(|exe| autostart_matches(&command, &exe))
}

pub fn set(on: bool) {
    // SAFETY: NUL-terminated strings; the data size in bytes includes the NUL.
    unsafe {
        if on {
            let Some(exe) = exe() else { return };
            let data = wide(&autostart_command(&exe));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(RUN_KEY).as_ptr(),
                wide(AUTOSTART_NAME).as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            );
        } else {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                wide(RUN_KEY).as_ptr(),
                wide(AUTOSTART_NAME).as_ptr(),
            );
        }
    }
}

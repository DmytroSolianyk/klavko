//! Carrying out [`Step`]s with `SendInput` and layout-switch requests.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VK_BACK, VK_CAPITAL, VK_RETURN, VK_TAB,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, PostMessageW, WM_INPUTLANGCHANGEREQUEST,
};

use super::layouts;
use crate::output::Step;

/// Marks events Klavko sends itself, so its own hook lets them through.
pub const MAGIC: usize = 0x4B4C_564B; // "KLVK"

fn key(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: MAGIC,
            },
        },
    }
}

fn tap(out: &mut Vec<INPUT>, vk: u16) {
    out.push(key(vk, 0, 0));
    out.push(key(vk, 0, KEYEVENTF_KEYUP));
}

fn send(inputs: &[INPUT]) {
    if inputs.is_empty() {
        return;
    }
    // SAFETY: `inputs` is a valid slice of INPUT structures.
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

/// Carries out the steps in one `SendInput` call per batch of keys, so other
/// input cannot slip in between.
pub fn run(steps: &[Step]) {
    let mut batch = Vec::new();
    for step in steps {
        match step {
            Step::CapsLockOff => {
                // SAFETY: plain query of the toggle state.
                if unsafe { GetKeyState(VK_CAPITAL as i32) } & 1 != 0 {
                    tap(&mut batch, VK_CAPITAL);
                }
            }
            Step::Backspace(n) => (0..*n).for_each(|_| tap(&mut batch, VK_BACK)),
            Step::Enter => tap(&mut batch, VK_RETURN),
            Step::Tab => tap(&mut batch, VK_TAB),
            Step::Type(units) => {
                for &u in units {
                    batch.push(key(0, u, KEYEVENTF_UNICODE));
                    batch.push(key(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
            Step::SwitchLayout(id) => {
                send(&batch);
                batch.clear();
                switch_layout(id);
            }
        }
    }
    send(&batch);
}

/// Presses Ctrl + the key with this virtual-key code (`0x43` = C).
pub fn shortcut_ctrl(vk: u16) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL;
    send(&[
        key(VK_CONTROL, 0, 0),
        key(vk, 0, 0),
        key(vk, 0, KEYEVENTF_KEYUP),
        key(VK_CONTROL, 0, KEYEVENTF_KEYUP),
    ]);
}

/// Asks the foreground window to switch to the layout with this id.
/// (`ActivateKeyboardLayout` would only switch Klavko's own thread.)
pub fn switch_layout(id: &str) {
    let Some(hkl) = layouts::installed()
        .into_iter()
        .find(|h| layouts::id(*h) == id)
    else {
        return;
    };
    // SAFETY: posting a message to a window handle is safe even if it is gone.
    unsafe {
        let hwnd = GetForegroundWindow();
        if !hwnd.is_null() {
            PostMessageW(hwnd, WM_INPUTLANGCHANGEREQUEST, 0, hkl as isize);
        }
    }
}

//! `klavko --e2e`: an end-to-end test on a real Windows desktop (CI).
//!
//! Opens a window with a text box, starts the app on this thread and types
//! `ghbdsn ` with real key events from another thread. Expects the text box to
//! say `привіт ` and the window to switch to Ukrainian; then Backspace undoes it.

use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ActivateKeyboardLayout, GetKeyboardLayout, SendInput, SetFocus, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, VK_MENU,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, ShowWindow, SW_SHOW,
    WM_CLOSE, WM_DESTROY, WNDCLASSW, WS_BORDER, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use super::layouts::{self, Loaded};
use super::{app, wide};
use crate::config::Config;

unsafe extern "system" fn test_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE | WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        // Includes WM_INPUTLANGCHANGEREQUEST: the default switches this thread's layout.
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Raw handle that may cross threads (only used for messages, which is thread-safe).
#[derive(Clone, Copy)]
struct Handle(usize);

impl Handle {
    fn hwnd(self) -> HWND {
        self.0 as HWND
    }
}

fn scan_input(scan: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0,
                wScan: scan,
                dwFlags: KEYEVENTF_SCANCODE | if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Presses keys by scan code, as a physical keyboard would.
fn press(scans: &[u16]) {
    for &scan in scans {
        let inputs = [scan_input(scan, false), scan_input(scan, true)];
        // SAFETY: valid INPUT array.
        unsafe { SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
        thread::sleep(Duration::from_millis(30));
    }
}

fn text(edit: Handle) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: the buffer size is passed in; GetWindowTextW on another thread's
    // control sends WM_GETTEXT, which the test thread's message loop answers.
    let n = unsafe { GetWindowTextW(edit.hwnd(), buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn foreground_layout() -> String {
    // SAFETY: plain queries.
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut());
        layouts::id(GetKeyboardLayout(thread))
    }
}

pub fn run() -> ExitCode {
    let (Some(us), Some(uk)) = (Loaded::new("00000409"), Loaded::new("00020422")) else {
        println!("FAIL load layouts");
        return ExitCode::FAILURE;
    };
    let uk_id = layouts::id(uk.hkl);

    // SAFETY: window creation with static class names and a static window procedure.
    let (window, edit) = unsafe {
        ActivateKeyboardLayout(us.hkl, 0);
        let module = GetModuleHandleW(std::ptr::null());
        let class = wide("KlavkoE2E");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(test_window_proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Klavko end-to-end test").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            100,
            100,
            500,
            150,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        );
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide("").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_BORDER,
            10,
            10,
            460,
            30,
            window,
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        );
        ShowWindow(window, SW_SHOW);
        if SetForegroundWindow(window) == 0 || GetForegroundWindow() != window {
            // The foreground lock lets a process take focus after an input event.
            let alt = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_MENU,
                            wScan: 0,
                            dwFlags: 0,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_MENU,
                            wScan: 0,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
            ];
            SendInput(2, alt.as_ptr(), std::mem::size_of::<INPUT>() as i32);
            SetForegroundWindow(window);
        }
        SetFocus(edit);
        (Handle(window as usize), Handle(edit as usize))
    };
    // SAFETY: plain query.
    let focused = unsafe { GetForegroundWindow() } == window.hwnd();
    println!(
        "{} test window has focus",
        if focused { "ok  " } else { "FAIL" }
    );
    if !focused {
        return ExitCode::FAILURE;
    }

    let app_window = app::create_window("Klavko e2e");
    app::start(app_window, Config::default(), None, false);
    let Some(hooks) = app::Hooks::install() else {
        println!("FAIL install hooks");
        return ExitCode::FAILURE;
    };

    let typist = thread::spawn(move || {
        thread::sleep(Duration::from_millis(800));
        // g h b d s n Space
        press(&[0x22, 0x23, 0x30, 0x20, 0x1F, 0x31, 0x39]);
        thread::sleep(Duration::from_millis(800));
        let converted = text(edit);
        let layout = foreground_layout();
        press(&[0x0E]); // Backspace
        thread::sleep(Duration::from_millis(500));
        let undone = text(edit);
        // SAFETY: posting to a window owned by the test thread.
        unsafe { PostMessageW(window.hwnd(), WM_CLOSE, 0, 0) };
        (converted, layout, undone)
    });

    app::message_loop();
    drop(hooks);
    app::stop();
    let (converted, layout, undone) = typist.join().unwrap_or_default();

    let mut failures = 0;
    let mut expect = |name: &str, ok: bool, got: &str| {
        println!("{} {name} (got {got:?})", if ok { "ok  " } else { "FAIL" });
        failures += usize::from(!ok);
    };
    expect("ghbdsn → привіт", converted == "привіт ", &converted);
    expect("window switched to Ukrainian", layout == uk_id, &layout);
    expect("Backspace undoes", undone == "ghbdsn ", &undone);
    // Keep the layouts loaded until here.
    drop((us, uk));

    if failures == 0 {
        println!("e2e passed");
        ExitCode::SUCCESS
    } else {
        println!("e2e FAILED: {failures}");
        ExitCode::FAILURE
    }
}

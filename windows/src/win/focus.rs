//! The foreground app (for excluded apps) and whether the focused field is a password field.

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread;

use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetWindowLongW, GetWindowThreadProcessId,
    ES_PASSWORD, GUITHREADINFO, GWL_STYLE,
};

use crate::controller::Field;

/// Whether the foreground window is Klavko's own (the settings window).
pub fn foreground_is_own() -> bool {
    let mut pid = 0u32;
    // SAFETY: plain queries.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        pid == windows_sys::Win32::System::Threading::GetCurrentProcessId()
    }
}

/// File name of the foreground app's executable, lower case (`notepad.exe`).
pub fn foreground_exe() -> Option<String> {
    // SAFETY: every handle is checked and closed; the buffer size is passed in.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().map(str::to_lowercase)
    }
}

/// The window with keyboard focus in the foreground app.
fn focused_window() -> HWND {
    // SAFETY: `info.cbSize` is set as the API requires.
    unsafe {
        let fg = GetForegroundWindow();
        let thread = GetWindowThreadProcessId(fg, std::ptr::null_mut());
        let mut info: GUITHREADINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(thread, &mut info) == 0 {
            return std::ptr::null_mut();
        }
        info.hwndFocus
    }
}

/// Window class of the focused control (for tracing).
pub fn focused_class() -> String {
    let hwnd = focused_window();
    let mut class = [0u16; 64];
    // SAFETY: the buffer size is passed in.
    let n = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
    String::from_utf16_lossy(&class[..n.max(0) as usize])
}

/// A classic Win32 password box (`Edit` with `ES_PASSWORD`). Instant, but
/// only for native controls; browsers and modern apps need UI Automation.
pub fn is_win32_password() -> bool {
    let hwnd = focused_window();
    if hwnd.is_null() {
        return false;
    }
    // SAFETY: the buffer size is passed in; the window may be gone, which only fails the call.
    unsafe {
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        class.to_ascii_lowercase().contains("edit") && style & ES_PASSWORD as u32 != 0
    }
}

const NORMAL: u8 = 0;
const PASSWORD: u8 = 1;
const CHECKING: u8 = 2;

/// Password-field state, kept up to date by a UI Automation worker thread.
/// UI Automation calls into other apps and may take a while, so they never
/// run on the hook thread.
pub struct FieldWatcher {
    state: Arc<AtomicU8>,
    generation: Arc<AtomicU64>,
    requests: Sender<u64>,
}

impl FieldWatcher {
    pub fn start() -> Self {
        let state = Arc::new(AtomicU8::new(NORMAL));
        let generation = Arc::new(AtomicU64::new(0));
        let (requests, rx) = channel::<u64>();
        let (s, g) = (state.clone(), generation.clone());
        thread::spawn(move || {
            let uia = uia::Client::new();
            while let Ok(mut gen) = rx.recv() {
                // Only the latest focus change matters.
                while let Ok(newer) = rx.try_recv() {
                    gen = newer;
                }
                let password = uia.as_ref().is_some_and(|c| c.focused_is_password());
                if g.load(Ordering::SeqCst) == gen {
                    s.store(if password { PASSWORD } else { NORMAL }, Ordering::SeqCst);
                }
            }
        });
        Self {
            state,
            generation,
            requests,
        }
    }

    /// Focus moved: check the new field.
    pub fn focus_changed(&self) {
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let now = if is_win32_password() {
            PASSWORD
        } else {
            CHECKING
        };
        self.state.store(now, Ordering::SeqCst);
        if now == CHECKING {
            let _ = self.requests.send(gen);
        }
    }

    pub fn field(&self) -> Field {
        match self.state.load(Ordering::SeqCst) {
            PASSWORD => Field::Password,
            CHECKING => Field::Checking,
            _ => Field::Normal,
        }
    }
}

mod uia {
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};

    pub struct Client(IUIAutomation);

    impl Client {
        pub fn new() -> Option<Self> {
            // SAFETY: COM is initialised once on this worker thread before use.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                    .ok()
                    .map(Client)
            }
        }

        pub fn focused_is_password(&self) -> bool {
            // SAFETY: plain COM calls on a valid interface.
            unsafe {
                self.0
                    .GetFocusedElement()
                    .and_then(|e| e.CurrentIsPassword())
                    .is_ok_and(|b| b.as_bool())
            }
        }
    }
}

//! "Check for Updates": one HTTPS request to the GitHub API through WinHTTP,
//! made only when the user asks (see PRIVACY.md). Runs on its own thread and
//! answers with a message box; nothing is downloaded or installed.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use klavko_core::updates::{user_agent, RELEASES_API};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO,
    SW_SHOWNORMAL,
};

use super::wide;
use crate::updates::{host_and_path, message, outcome, Outcome, CURRENT};

/// One check at a time.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Starts a check in the background, unless one is already running.
pub fn check() {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let result = match fetch(RELEASES_API) {
            Ok(body) => outcome(&body, CURRENT),
            Err(why) => Outcome::Failed(why),
        };
        let (text, offer) = message(&result, CURRENT);
        let style = MB_TOPMOST | MB_SETFOREGROUND | MB_ICONINFORMATION;
        let style = style | if offer { MB_YESNO } else { MB_OK };
        // SAFETY: plain message box with our own strings.
        let answer = unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                wide(&text).as_ptr(),
                wide("Klavko").as_ptr(),
                style,
            )
        };
        if let (IDYES, Outcome::Available(release)) = (answer, &result) {
            // SAFETY: opens the release page in the default browser.
            unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    wide("open").as_ptr(),
                    wide(&release.url).as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    SW_SHOWNORMAL,
                );
            }
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

/// Closes a WinHTTP handle when dropped.
struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a handle WinHTTP gave us, closed once.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn open(h: *mut c_void, what: &str) -> Result<Handle, String> {
    if h.is_null() {
        Err(format!("No connection to GitHub ({what})."))
    } else {
        Ok(Handle(h))
    }
}

/// GETs `url` (HTTPS only) and returns the body as text.
fn fetch(url: &str) -> Result<String, String> {
    let (host, path) = host_and_path(url).ok_or("Bad address.")?;
    let agent = wide(&user_agent(CURRENT));
    let headers = wide("Accept: application/vnd.github+json\r\n");
    // SAFETY: WinHTTP calls with our own buffers; handles close on drop
    // (request, then connection, then session).
    unsafe {
        let session = open(
            WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            ),
            "session",
        )?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 15_000);
        let connection = open(
            WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0),
            "connect",
        )?;
        let request = open(
            WinHttpOpenRequest(
                connection.0,
                wide("GET").as_ptr(),
                wide(path).as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ),
            "request",
        )?;
        if WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX,
            std::ptr::null(),
            0,
            0,
            0,
        ) == 0
            || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0
        {
            return Err("Check your internet connection.".into());
        }
        let mut status: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut size,
            std::ptr::null_mut(),
        );
        if status != 200 {
            return Err(format!("GitHub answered with code {status}."));
        }
        let mut body = Vec::new();
        loop {
            let mut available = 0u32;
            if WinHttpQueryDataAvailable(request.0, &mut available) == 0 {
                return Err("The answer was cut off.".into());
            }
            if available == 0 {
                break;
            }
            let start = body.len();
            body.resize(start + available as usize, 0);
            let mut read = 0u32;
            if WinHttpReadData(
                request.0,
                body[start..].as_mut_ptr() as *mut c_void,
                available,
                &mut read,
            ) == 0
            {
                return Err("The answer was cut off.".into());
            }
            body.truncate(start + read as usize);
            if body.len() > 4 << 20 {
                return Err("The answer is too large.".into());
            }
        }
        String::from_utf8(body).map_err(|_| "GitHub sent an answer Klavko could not read.".into())
    }
}

//! Updates: when the user asks, or once a day if they turned that on (see
//! PRIVACY.md). A copy installed with Setup.exe is updated by Velopack:
//! download, install, restart. A copy run from the zip asks GitHub for the
//! newest version through WinHTTP and offers the download page.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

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
use crate::updates::{due, host_and_path, message, outcome, Install, Outcome, CURRENT};

/// One check at a time.
static RUNNING: AtomicBool = AtomicBool::new(false);
/// "Check for updates automatically" in the settings.
static AUTOMATIC: AtomicBool = AtomicBool::new(false);
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The user clicked: always answer.
    Asked,
    /// The daily check: speak only when there is a new version.
    Daily,
}

/// Handles Velopack's install, update and uninstall hooks (they exit the
/// process). Call first thing in `main`.
#[cfg(feature = "updater")]
pub fn installer_hooks() {
    velopack::VelopackApp::build()
        .on_before_uninstall_fast_callback(|_| super::autostart::set(false))
        .run();
}

/// The user asked: check now.
pub fn check() {
    start(Mode::Asked);
}

/// Turns the daily check on or off (the settings changed).
pub fn set_automatic(on: bool) {
    AUTOMATIC.store(on, Ordering::SeqCst);
    static SCHEDULER: Once = Once::new();
    SCHEDULER.call_once(|| {
        std::thread::spawn(|| loop {
            // Not at the very start: the app is busy launching with Windows.
            std::thread::sleep(Duration::from_secs(120));
            let since = LAST.lock().ok().and_then(|l| l.map(|t| t.elapsed()));
            if due(AUTOMATIC.load(Ordering::SeqCst), since) {
                start(Mode::Daily);
            }
            std::thread::sleep(Duration::from_secs(600));
        });
    });
}

fn start(mode: Mode) {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Ok(mut last) = LAST.lock() {
        *last = Some(Instant::now());
    }
    std::thread::spawn(move || {
        #[cfg(feature = "updater")]
        let handled = installed::run(mode);
        #[cfg(not(feature = "updater"))]
        let handled = false;
        if !handled {
            from_zip(mode);
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

/// Shows `text`; with `ask`, returns whether the user said yes.
fn tell(text: &str, ask: bool) -> bool {
    let style = MB_TOPMOST | MB_SETFOREGROUND | MB_ICONINFORMATION;
    let style = style | if ask { MB_YESNO } else { MB_OK };
    // SAFETY: plain message box with our own strings.
    let answer = unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide("Klavko").as_ptr(),
            style,
        )
    };
    answer == IDYES
}

fn should_tell(mode: Mode, result: &Outcome) -> bool {
    mode == Mode::Asked || matches!(result, Outcome::Available(_))
}

/// A copy run from the zip: find the newest version, offer its page.
fn from_zip(mode: Mode) {
    let result = match fetch(RELEASES_API) {
        Ok(body) => outcome(&body, CURRENT),
        Err(why) => Outcome::Failed(why),
    };
    if !should_tell(mode, &result) {
        return;
    }
    let (text, ask) = message(&result, CURRENT, Install::Page);
    if tell(&text, ask) {
        if let Outcome::Available(release) = &result {
            open_page(&release.url);
        }
    }
}

fn open_page(url: &str) {
    // SAFETY: opens the page in the default browser.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// A copy installed with Setup.exe, updated by Velopack from GitHub Releases.
#[cfg(feature = "updater")]
mod installed {
    use klavko_core::updates::Release;
    use velopack::sources::GithubSource;
    use velopack::{UpdateCheck, UpdateManager};

    use super::{message, should_tell, tell, Install, Mode, Outcome};

    const REPO: &str = "https://github.com/DmytroSolianyk/klavko";

    /// Returns false when Klavko is not installed (run from the zip).
    pub fn run(mode: Mode) -> bool {
        let source = GithubSource::new(REPO, None, false);
        let Ok(manager) = UpdateManager::new(source, None, None) else {
            return false;
        };
        let current = manager.get_current_version_as_string();
        let (result, info) = match manager.check_for_updates() {
            Ok(UpdateCheck::UpdateAvailable(info)) => {
                let release = Release {
                    version: info.TargetFullRelease.Version.clone(),
                    url: String::new(),
                };
                (Outcome::Available(release), Some(info))
            }
            Ok(_) => (Outcome::UpToDate, None),
            Err(e) => (Outcome::Failed(format!("{e}.")), None),
        };
        if !should_tell(mode, &result) {
            return true;
        }
        let (text, ask) = message(&result, &current, Install::Itself);
        if !tell(&text, ask) {
            return true;
        }
        if let Some(info) = info {
            let done = manager
                .download_updates(&info, None)
                .and_then(|()| manager.apply_updates_and_restart(&info.TargetFullRelease));
            if let Err(e) = done {
                tell(&format!("Could not install the update. {e}."), false);
            }
        }
        true
    }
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

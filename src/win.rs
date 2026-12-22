//! Small helpers around the Win32 API.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Foundation::{GetLastError, ERROR_CANCELLED};
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONERROR, MB_SETFOREGROUND, MB_YESNO, SW_SHOWNORMAL,
};

use crate::error::{AppError, Result};

/// NUL-terminated UTF-16 string for Win32 calls.
pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(Some(0)).collect()
}

/// Native error box with Yes/No buttons. Returns true for "Yes".
pub fn ask_error(title: &str, text: &str) -> bool {
    let (title, text) = (wide(title), wide(text));
    let style = MB_YESNO | MB_ICONERROR | MB_SETFOREGROUND;
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), style) == IDYES }
}

/// Start an executable that requires administrator rights (shows the UAC prompt).
/// Must run on a worker thread: the call blocks until the user answers.
pub fn launch_elevated(exe: &Path, dir: &Path) -> Result<()> {
    let (verb, file, dir) = (wide("runas"), wide(exe), wide(dir));
    let (code, error) = unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let instance = ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            dir.as_ptr(),
            SW_SHOWNORMAL,
        );
        (instance as isize, GetLastError())
    };
    // ShellExecute returns a value greater than 32 on success.
    if code > 32 {
        Ok(())
    } else if error == ERROR_CANCELLED {
        Err(AppError::code("admin_denied"))
    } else {
        let detail = std::io::Error::from_raw_os_error(error as i32);
        Err(AppError::new("game_start", detail))
    }
}

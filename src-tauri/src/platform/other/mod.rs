//! Fallback host (Windows and anything that is not macOS or Linux).
//!
//! The webview fills the window. Frost is CSS. There is no native live-resize
//! signal to forward — the page sees the resize gesture itself.

mod provider_login;
mod viewport;

use tauri::WebviewWindow;

use crate::host::PanelSize;
use crate::platform::Host;

/// Injected by [`crate::platform::current`] off macOS and Linux.
pub struct Other;

impl Host for Other {
    #[cfg(windows)]
    fn open_externally(&self, url: &str) -> Result<(), String> {
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

        let url = tauri::Url::parse(url).map_err(|err| err.to_string())?;
        if !matches!(url.scheme(), "http" | "https" | "mailto") {
            return Err("Unsupported external link".into());
        }
        let target: Vec<u16> = url.as_str().encode_utf16().chain([0]).collect();
        // The shell opens one URL with its registered handler. The buffer is
        // NUL-terminated and outlives the call; no command line is constructed.
        let result = unsafe {
            ShellExecuteW(
                null_mut(),
                null(),
                target.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if result <= 32 {
            return Err(format!("Windows could not open the link (code {result})"));
        }
        Ok(())
    }

    #[cfg(windows)]
    fn open_download(&self, path: &std::path::Path) -> Result<(), String> {
        shell_open(path)
    }

    #[cfg(windows)]
    #[allow(clippy::disallowed_types)] // the process adapter's own spawn
    fn reveal_download(&self, path: &std::path::Path) -> Result<(), String> {
        let mut argument = std::ffi::OsString::from("/select,");
        argument.push(path);
        let mut child = std::process::Command::new("explorer")
            .arg(argument)
            .spawn()
            .map_err(|error| error.to_string())?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    fn panel_size(&self, window: &WebviewWindow) -> Result<PanelSize, String> {
        viewport::panel_size(window)
    }

    fn fit_viewport(&self, window: &WebviewWindow) -> Result<(), String> {
        viewport::fit(window)
    }

    fn watch_viewport(&self, window: &WebviewWindow) -> Result<(), String> {
        viewport::watch(window)
    }
}

pub use provider_login::OtherProviderLogin;

#[cfg(windows)]
fn shell_open(path: &std::path::Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    if !path.is_absolute() {
        return Err("That download is not on disk".into());
    }
    let target: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if result <= 32 {
        return Err(format!("Windows could not open the file (code {result})"));
    }
    Ok(())
}

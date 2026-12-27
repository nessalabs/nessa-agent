mod live_resize;
mod provider_login;
mod viewport;
mod webkit;

#[allow(clippy::disallowed_types)]
use std::{process::Command, thread};

use tauri::WebviewWindow;

use crate::host::PanelSize;
use crate::platform::Host;
use crate::settings::Settings;

pub struct Linux;

impl Host for Linux {
    fn prepare(&self) {
        webkit::prepare();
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

    fn watch_live_resize(&self, window: &WebviewWindow) -> Result<(), String> {
        live_resize::watch(window)
    }

    fn flush_compositor(&self, window: &WebviewWindow) -> Result<(), String> {
        viewport::flush(window)
    }

    fn after_attach(&self, window: &WebviewWindow, settings: &Settings) {
        let _ = window.set_skip_taskbar(false);
        if let Err(error) = crate::panel::show(window, settings) {
            eprintln!("[nessa] could not open the panel on launch: {error}");
        }
    }

    #[allow(clippy::disallowed_types)]
    fn open_externally(&self, url: &str) -> Result<(), String> {
        let mut child = Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|error| error.to_string())?;
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    #[allow(clippy::disallowed_types)]
    fn open_download(&self, path: &std::path::Path) -> Result<(), String> {
        open_with_xdg(path)
    }

    #[allow(clippy::disallowed_types)]
    fn reveal_download(&self, path: &std::path::Path) -> Result<(), String> {
        let folder = path
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty());
        open_with_xdg(folder.unwrap_or(path))
    }

    #[allow(clippy::disallowed_types)]
    fn open_file(&self, path: &std::path::Path) -> Result<(), String> {
        let mut child = Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|error| error.to_string())?;
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

pub use provider_login::LinuxProviderLogin;

#[allow(clippy::disallowed_types)]
fn open_with_xdg(path: &std::path::Path) -> Result<(), String> {
    let mut child = Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|error| error.to_string())?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

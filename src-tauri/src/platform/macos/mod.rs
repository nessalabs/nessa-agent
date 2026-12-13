//! macOS host: accessory app, native frost, WKWebView pin, AppKit live resize,
//! the desktop window's traffic lights.

mod desktop_viewport;
mod install;
mod live_resize;
mod overlay;
mod provider_login;
mod traffic_lights;
mod vibrancy;
mod viewport;
mod window_controls;

#[allow(clippy::disallowed_types)] // the process adapter's own spawn
use std::{process::Command, thread};

use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};
use tauri::{AppHandle, WebviewWindow};

use crate::host::PanelSize;
use crate::platform::Host;

/// Injected by [`crate::platform::current`] on macOS.
pub struct Macos;

impl Host for Macos {
    fn configure_app(&self, app: &AppHandle) {
        // No Dock icon and no app menu: Nessa lives in the menu bar and is
        // summoned from there, until the desktop window opens.
        self.set_dock_presence(app, false);
    }

    fn set_dock_presence(&self, app: &AppHandle, shown: bool) {
        // Regular while the desktop window is open, so it has a Dock icon, an
        // app menu, and a place in the app switcher, as Alfred's preferences
        // window does; Accessory otherwise.
        let policy = if shown {
            tauri::ActivationPolicy::Regular
        } else {
            tauri::ActivationPolicy::Accessory
        };
        if let Err(error) = app.set_activation_policy(policy) {
            eprintln!("[nessa] could not set the activation policy: {error}");
        }
    }

    fn place_overlay(&self, window: &WebviewWindow) {
        overlay::place(window)
    }

    fn reveal_overlay(&self, window: &WebviewWindow) {
        overlay::reveal(window)
    }

    fn set_above_overlay(&self, window: &WebviewWindow, above: bool) {
        overlay::set_above_overlay(window, above)
    }

    fn set_frosted(&self, window: &WebviewWindow, frosted: bool) -> Result<(), String> {
        vibrancy::set(window, frosted)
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

    fn hold_window_controls(&self, window: &WebviewWindow) -> Result<(), String> {
        window_controls::hold(window)
    }

    fn zoom_window_controls(&self, window: &WebviewWindow, zoom: f64) -> Result<(), String> {
        window_controls::zoom(window, zoom)
    }

    fn sync_desktop_viewport(&self, window: &WebviewWindow) -> Result<(), String> {
        desktop_viewport::watch(window)
    }

    fn float_beside_fullscreen(&self, window: &WebviewWindow) {
        // Called from setup, on the main thread. The live WebviewWindow owns
        // this NSWindow; it is borrowed only for this configuration.
        let handle = match window.ns_window() {
            Ok(handle) => handle,
            Err(error) => {
                eprintln!("[nessa] could not float a window beside fullscreen apps: {error}");
                return;
            }
        };
        let native = unsafe { &*handle.cast::<NSWindow>() };
        native.setCollectionBehavior(
            native.collectionBehavior() | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
    }

    fn show_quietly(&self, window: &WebviewWindow) -> Result<(), String> {
        // Tauri's own show is `makeKeyAndOrderFront`, which takes the key
        // window from whatever held it. Ordered front regardless, the window
        // is on screen and nothing else changes. A command runs off the main
        // thread, and AppKit is asked on it.
        let shown = window.clone();
        window
            .run_on_main_thread(move || match shown.ns_window() {
                Ok(handle) => {
                    let native = unsafe { &*handle.cast::<NSWindow>() };
                    native.orderFrontRegardless();
                }
                Err(error) => eprintln!("[nessa] could not show a window quietly: {error}"),
            })
            .map_err(|error| error.to_string())
    }

    fn after_attach(&self, window: &WebviewWindow, _settings: &crate::settings::Settings) {
        // Setup runs on the main thread. The live WebviewWindow owns this
        // NSWindow; borrow it only for the duration of this configuration.
        let handle = match window.ns_window() {
            Ok(handle) => handle,
            Err(error) => {
                eprintln!("[nessa] could not configure fullscreen Space visibility: {error}");
                return;
            }
        };
        let native = unsafe { &*handle.cast::<NSWindow>() };
        // Tauri's all-workspaces flag joins desktop Spaces. This additional
        // behavior allows the accessory panel beside fullscreen windows.
        native.setCollectionBehavior(
            native.collectionBehavior() | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
    }

    /// `open` is what macOS itself uses to send a URL to the app registered
    /// for it — the person's browser for the web, their mail client for
    /// `mailto`. Spawned and left: it returns as soon as it has told the other
    /// app, and the panel must not wait on it either way. The absolute path is
    /// the same habit as the rest of this crate's tool calls; the host's
    /// `PATH` is not this app's business.
    #[allow(clippy::disallowed_types)] // the process adapter's own spawn
    fn open_externally(&self, url: &str) -> Result<(), String> {
        let mut child = Command::new("/usr/bin/open")
            .arg(url)
            .spawn()
            .map_err(|error| error.to_string())?;
        // Reaped on a thread of its own. The opener returns as soon as it has
        // told the other app, but waiting here would hold the navigation
        // decision — and so the window — while a cold browser starts. Left
        // unwaited it would be a zombie per click, for the life of a menu bar
        // app that runs for days.
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    #[allow(clippy::disallowed_types)] // the process adapter's own spawn
    fn open_download(&self, path: &std::path::Path) -> Result<(), String> {
        open_path(&[path.as_os_str()])
    }

    #[allow(clippy::disallowed_types)] // the process adapter's own spawn
    fn reveal_download(&self, path: &std::path::Path) -> Result<(), String> {
        open_path(&[std::ffi::OsStr::new("-R"), path.as_os_str()])
    }

    #[allow(clippy::disallowed_types)] // the process adapter's own spawn
    fn open_file(&self, path: &std::path::Path) -> Result<(), String> {
        // `-t`: the person's default text editor, whatever app claims `.json`
        // (often a viewer that cannot save).
        let mut child = Command::new("/usr/bin/open")
            .arg("-t")
            .arg(path)
            .spawn()
            .map_err(|error| error.to_string())?;
        // Reaped on a thread of its own, as a link's opener is.
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

pub(crate) use install::{
    InstallCopyError, InstallCopyReport, InstallSource, APP_INSTALL_DESTINATION,
};
pub use provider_login::MacosProviderLogin;

#[allow(clippy::disallowed_types)] // the process adapter's own spawn
fn open_path(args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let mut child = Command::new("/usr/bin/open")
        .args(args)
        .spawn()
        .map_err(|error| error.to_string())?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

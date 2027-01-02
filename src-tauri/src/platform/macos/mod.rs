mod desktop_viewport;
mod display_link;
mod install;
mod live_resize;
mod main_thread;
mod overlay;
mod provider_login;
mod quiet_panel;
mod trackpad_tap;
mod traffic_lights;
mod vibrancy;
mod viewport;
mod window_controls;
mod window_list;

#[allow(clippy::disallowed_types)]
use std::{process::Command, thread};

use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};
use tauri::{AppHandle, WebviewWindow};

use crate::host::PanelSize;
use crate::platform::{Host, TrackpadTap};

pub(crate) use display_link::{each_frame, stop_frames};
pub(crate) use main_thread::{on_main, primary_height};
pub(crate) use quiet_panel::person_types_here;
pub(crate) use window_list::{app_window, app_windows, window_number, ListedWindow};

pub struct Macos;

impl Host for Macos {
    fn configure_app(&self, app: &AppHandle, in_dock: bool) {
        let policy = if in_dock {
            tauri::ActivationPolicy::Regular
        } else {
            tauri::ActivationPolicy::Accessory
        };
        if let Err(error) = app.set_activation_policy(policy) {
            crate::host_log::warn(format!("could not set the activation policy: {error}"));
        }
    }

    fn place_overlay(&self, window: &WebviewWindow) {
        overlay::place(window)
    }

    fn reveal_overlay(&self, window: &WebviewWindow) {
        overlay::reveal(window)
    }

    fn settle_overlay(&self, window: &WebviewWindow) {
        overlay::settle(window)
    }

    fn set_above_overlay(&self, window: &WebviewWindow, above: bool) {
        overlay::set_above_overlay(window, above)
    }

    fn after_this_event(&self, work: Box<dyn FnOnce()>) {
        main_thread::after_this_event(work);
    }

    fn tap_trackpad(&self, tap: TrackpadTap) {
        trackpad_tap::perform(tap)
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
        let handle = match window.ns_window() {
            Ok(handle) => handle,
            Err(error) => {
                crate::host_log::warn(format!(
                    "could not float a window beside fullscreen apps: {error}"
                ));
                return;
            }
        };
        let native = unsafe { &*handle.cast::<NSWindow>() };
        native.setCollectionBehavior(
            native.collectionBehavior() | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
    }

    fn take_clicks_quietly(&self, window: &WebviewWindow) -> Result<(), String> {
        quiet_panel::take_clicks_quietly(window)
    }

    fn take_keys(&self, window: &WebviewWindow) -> Result<(), String> {
        quiet_panel::take_keys(window)
    }

    fn has_keys(&self, window: &WebviewWindow) -> bool {
        quiet_panel::has_keys(window)
    }

    fn give_back_keys(&self, window: &WebviewWindow) -> Result<(), String> {
        quiet_panel::give_back_keys(window)
    }

    fn show_quietly(&self, window: &WebviewWindow) -> Result<(), String> {
        let shown = window.clone();
        window
            .run_on_main_thread(move || match shown.ns_window() {
                Ok(handle) => {
                    let native = unsafe { &*handle.cast::<NSWindow>() };
                    native.orderFrontRegardless();
                }
                Err(error) => {
                    crate::host_log::warn(format!("could not show a window quietly: {error}"))
                }
            })
            .map_err(|error| error.to_string())
    }

    fn after_attach(&self, window: &WebviewWindow, _settings: &crate::settings::Settings) {
        let handle = match window.ns_window() {
            Ok(handle) => handle,
            Err(error) => {
                crate::host_log::warn(format!(
                    "could not configure fullscreen Space visibility: {error}"
                ));
                return;
            }
        };
        let native = unsafe { &*handle.cast::<NSWindow>() };
        native.setCollectionBehavior(
            native.collectionBehavior() | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
    }

    #[allow(clippy::disallowed_types)]
    fn open_externally(&self, url: &str) -> Result<(), String> {
        let mut child = Command::new("/usr/bin/open")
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
        open_path(&[path.as_os_str()])
    }

    #[allow(clippy::disallowed_types)]
    fn reveal_download(&self, path: &std::path::Path) -> Result<(), String> {
        open_path(&[std::ffi::OsStr::new("-R"), path.as_os_str()])
    }

    #[allow(clippy::disallowed_types)]
    fn open_file(&self, path: &std::path::Path) -> Result<(), String> {
        let mut child = Command::new("/usr/bin/open")
            .arg("-t")
            .arg(path)
            .spawn()
            .map_err(|error| error.to_string())?;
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

#[allow(clippy::disallowed_types)]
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

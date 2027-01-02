use tauri::{App, AppHandle, Manager, WebviewWindow, Window, WindowEvent};

use crate::host::PanelSize;
use crate::settings::Settings;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod other;

#[cfg(target_os = "linux")]
pub use linux::LinuxProviderLogin as PlatformProviderLogin;
#[cfg(target_os = "macos")]
pub use macos::MacosProviderLogin as PlatformProviderLogin;
#[cfg(target_os = "macos")]
pub(crate) use macos::{
    app_window, app_windows, each_frame, on_main, person_types_here, primary_height, stop_frames,
    window_number, InstallCopyError, InstallCopyReport, InstallSource, ListedWindow,
    APP_INSTALL_DESTINATION,
};
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub use other::OtherProviderLogin as PlatformProviderLogin;

#[derive(Clone, Copy, Debug, serde::Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum TrackpadTap {
    Full,
    List,
    Row,
    End,
}

pub trait Host: Send + Sync {
    fn prepare(&self) {}

    fn configure_app(&self, _app: &mut App, _in_dock: bool) {}

    fn place_overlay(&self, window: &WebviewWindow) {
        if let Err(error) = window.center() {
            crate::host_log::warn(format!("could not centre setup: {error}"));
        }
    }

    fn reveal_overlay(&self, _window: &WebviewWindow) {}

    fn settle_overlay(&self, _window: &WebviewWindow) {}

    fn set_above_overlay(&self, _window: &WebviewWindow, _above: bool) {}

    fn float_beside_fullscreen(&self, _window: &WebviewWindow) {}

    fn take_clicks_quietly(&self, _window: &WebviewWindow) -> Result<(), String> {
        Err("a card takes no clicks here".into())
    }

    fn take_keys(&self, _window: &WebviewWindow) -> Result<(), String> {
        Err("nobody types on a card here".into())
    }

    fn has_keys(&self, _window: &WebviewWindow) -> bool {
        false
    }

    fn give_back_keys(&self, _window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    fn show_quietly(&self, window: &WebviewWindow) -> Result<(), String> {
        window.show().map_err(|error| error.to_string())
    }

    fn set_frosted(&self, _window: &WebviewWindow, _frosted: bool) -> Result<(), String> {
        Ok(())
    }

    fn panel_size(&self, window: &WebviewWindow) -> Result<PanelSize, String>;

    fn fit_viewport(&self, window: &WebviewWindow) -> Result<(), String>;

    fn watch_viewport(&self, window: &WebviewWindow) -> Result<(), String>;

    fn watch_live_resize(&self, _window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    fn hold_window_controls(&self, _window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    fn zoom_window_controls(&self, _window: &WebviewWindow, _zoom: f64) -> Result<(), String> {
        Ok(())
    }

    fn sync_desktop_viewport(&self, _window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    fn opens_on_launch(&self) -> bool {
        false
    }

    fn after_attach(&self, _window: &WebviewWindow, _settings: &Settings) {}

    fn flush_compositor(&self, _window: &WebviewWindow) -> Result<(), String> {
        Ok(())
    }

    fn tap_trackpad(&self, _tap: TrackpadTap) {}

    fn after_this_event(&self, work: Box<dyn FnOnce()>) {
        work();
    }

    fn on_window_event(&self, _window: &Window, _event: &WindowEvent) {}

    fn open_externally(&self, _url: &str) -> Result<(), String> {
        Err("this host cannot open a browser".into())
    }

    fn open_file(&self, _path: &std::path::Path) -> Result<(), String> {
        Err("This computer can't open the file from here.".into())
    }

    fn open_download(&self, _path: &std::path::Path) -> Result<(), String> {
        Err("This computer can't open the file from here.".into())
    }

    fn reveal_download(&self, _path: &std::path::Path) -> Result<(), String> {
        Err("This computer can't show the file from here.".into())
    }
}

pub fn current() -> &'static dyn Host {
    #[cfg(target_os = "macos")]
    {
        &macos::Macos
    }
    #[cfg(target_os = "linux")]
    {
        &linux::Linux
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        &other::Other
    }
}

pub fn bind_window(window: &WebviewWindow, settings: &Settings) {
    let host = current();
    if let Err(error) = host.set_frosted(window, true) {
        crate::host_log::warn(format!("could not frost the panel: {error}"));
    }
    if let Err(error) = host.fit_viewport(window) {
        crate::host_log::warn(format!("could not fit the panel's viewport: {error}"));
    }
    if let Err(error) = host.watch_viewport(window) {
        crate::host_log::warn(format!("could not watch the panel's viewport: {error}"));
    }
    if let Err(error) = host.watch_live_resize(window) {
        crate::host_log::warn(format!("could not watch live resize: {error}"));
    }
    host.after_attach(window, settings);
}

#[tauri::command]
pub fn set_frosted(app: AppHandle, window: WebviewWindow, frosted: bool) -> Result<(), String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    current().set_frosted(&window, frosted)?;

    if let Some(item) = app.try_state::<crate::tray::SurfaceMenuItem>() {
        let _ = item.0.set_checked(!frosted);
    }

    Ok(())
}

#[tauri::command]
pub fn panel_size(window: WebviewWindow) -> Result<PanelSize, String> {
    crate::window_policy::require_window_label(&window, crate::window_policy::MAIN_ONLY)?;
    current().panel_size(&window)
}

#[tauri::command]
pub fn flush_compositor(window: WebviewWindow) -> Result<(), String> {
    crate::window_policy::require_window_label(
        &window,
        crate::window_policy::CONVERSATION_WINDOWS,
    )?;
    current().flush_compositor(&window)
}

#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
pub(crate) fn current_monitor(window: &WebviewWindow) -> Result<Option<tauri::Monitor>, String> {
    let current = window.current_monitor().map_err(|e| e.to_string())?;
    match current {
        Some(monitor) => Ok(Some(monitor)),
        None => window.primary_monitor().map_err(|e| e.to_string()),
    }
}

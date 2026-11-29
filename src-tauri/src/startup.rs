//! Whether the host could put itself together, and what the person sees when it
//! could not (ADR 221).
//!
//! `setup` never returns an error to Tauri: Tauri panics on one, inside a
//! macOS callback that cannot unwind, and the process aborts with no message.

use crate::host;
use std::{fmt, io};
use tauri::{AppHandle, Manager, State};

#[cfg(any(target_os = "macos", test))]
mod install;

/// What setup could not do. Only the install refusal is a separate state on
/// the wire; other details remain diagnostic.
#[derive(Debug)]
pub enum StartupRefusal {
    #[cfg(any(target_os = "macos", test))]
    InstallRequired,
    /// A Tauri plugin would not register.
    Plugin {
        plugin: &'static str,
        detail: String,
    },
    /// The gateway's settings could not be read, so its port, instance and data
    /// root are unknown and must not be guessed.
    Settings(io::Error),
    /// The home directory could not be resolved.
    Home(String),
    /// No gateway port is defined for this stage.
    Port { stage: String },
    /// The gateway's settings describe a service that cannot exist.
    ServiceConfiguration(String),
    /// The app's bundled resources could not be found.
    Resources(String),
    /// The platform's standard folders could not be resolved.
    PlatformPaths(io::Error),
}

impl fmt::Display for StartupRefusal {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(any(target_os = "macos", test))]
            Self::InstallRequired => write!(
                output,
                "Nessa was opened from a disk image or a translocated bundle"
            ),
            Self::Plugin { plugin, detail } => {
                write!(output, "the {plugin} plugin did not register: {detail}")
            }
            Self::Settings(error) => write!(output, "settings could not be read: {error}"),
            Self::Home(error) => write!(output, "the home folder is unknown: {error}"),
            Self::Port { stage } => {
                write!(output, "no gateway port is defined for stage {stage}")
            }
            Self::ServiceConfiguration(error) => {
                write!(output, "the gateway settings are not valid: {error}")
            }
            Self::Resources(error) => {
                write!(output, "the app's resources could not be found: {error}")
            }
            Self::PlatformPaths(error) => {
                write!(
                    output,
                    "the platform's folders could not be resolved: {error}"
                )
            }
        }
    }
}

/// Managed by `setup` on both of its paths, before it returns. The page's
/// `host_startup` is a synchronous command, so Tauri answers it on the main
/// thread after `setup` has run: the first question always has an answer.
pub enum HostStartup {
    Ready,
    Refused(StartupRefusal),
}

impl HostStartup {
    fn view(&self) -> host::HostStartup {
        match self {
            Self::Ready => host::HostStartup::Ready,
            #[cfg(any(target_os = "macos", test))]
            Self::Refused(StartupRefusal::InstallRequired) => host::HostStartup::InstallRequired,
            Self::Refused(refusal) => host::HostStartup::Refused {
                details: refusal.to_string(),
            },
        }
    }
}

#[tauri::command]
pub fn host_startup(startup: State<'_, HostStartup>) -> host::HostStartup {
    startup.view()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppInstallOutcome {
    #[cfg(any(target_os = "macos", test))]
    Installed,
    #[cfg(target_os = "macos")]
    Existing,
    #[cfg(any(target_os = "macos", test))]
    Busy,
    Failed,
    #[cfg(any(target_os = "macos", test))]
    Uncertain,
}

#[cfg(target_os = "macos")]
fn install_offer(
    window: &tauri::WebviewWindow,
    startup: &HostStartup,
) -> Result<Option<std::sync::Arc<install::InstallOffer>>, &'static str> {
    if window.label() != crate::panel::MAIN_WINDOW
        || !matches!(
            startup,
            HostStartup::Refused(StartupRefusal::InstallRequired)
        )
    {
        return Err("The install action is not available for this window");
    }
    Ok(window
        .app_handle()
        .try_state::<std::sync::Arc<install::InstallOffer>>()
        .map(|offer| std::sync::Arc::clone(offer.inner())))
}

#[tauri::command]
pub async fn copy_nessa_to_applications(
    window: tauri::WebviewWindow,
    startup: State<'_, HostStartup>,
) -> Result<AppInstallOutcome, &'static str> {
    #[cfg(target_os = "macos")]
    {
        let Some(offer) = install_offer(&window, startup.inner())? else {
            return Ok(AppInstallOutcome::Failed);
        };
        Ok(tauri::async_runtime::spawn_blocking(move || offer.copy())
            .await
            .unwrap_or(AppInstallOutcome::Uncertain))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, startup);
        Ok(AppInstallOutcome::Failed)
    }
}

#[tauri::command]
pub async fn observe_nessa_install(
    window: tauri::WebviewWindow,
    startup: State<'_, HostStartup>,
) -> Result<Option<AppInstallOutcome>, &'static str> {
    #[cfg(target_os = "macos")]
    {
        let Some(offer) = install_offer(&window, startup.inner())? else {
            return Ok(None);
        };
        Ok(offer.observe().await)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, startup);
        Ok(None)
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn offer_install(app: &AppHandle, stage: &str, executable: Option<&std::path::Path>) {
    if let (Some(executable), Some(root)) = (executable, crate::local_data::config_root(app, stage))
    {
        if let Some(offer) = install::InstallOffer::capture(root, executable) {
            app.manage(std::sync::Arc::new(offer));
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn allow_exit(app: &AppHandle) -> bool {
    app.try_state::<std::sync::Arc<install::InstallOffer>>()
        .is_none_or(|offer| offer.try_close())
}

#[cfg(any(target_os = "macos", test))]
pub fn present_on_open(
    startup: Option<&HostStartup>,
    show_refusal: impl FnOnce(),
    show_desktop: impl FnOnce(),
) {
    match startup {
        Some(HostStartup::Ready) => show_desktop(),
        Some(HostStartup::Refused(_)) => show_refusal(),
        None => {}
    }
}

/// **Try again** on the refusal: the whole host is put together again from the
/// start, which is the only retry a refused setup has.
#[tauri::command]
pub fn restart_nessa(app: AppHandle) {
    tracing::info!(target: "nessa.retry", command = "restart_nessa", "attempt");
    #[cfg(target_os = "macos")]
    if !allow_exit(&app) {
        tracing::info!(target: "nessa.retry", command = "restart_nessa", outcome = "install-in-progress", "outcome");
        return;
    }
    crate::host_log::flush();
    tracing::info!(
        target: "nessa.retry",
        command = "restart_nessa",
        outcome = "restarting",
        "outcome"
    );
    crate::host_log::flush();
    // A restart skips `RunEvent::Exit`, where notices are taken back.
    crate::review_notices::infrastructure::leave_before_exit(&app);
    app.restart();
}

/// **Quit** on the refusal. With no tray, and a refusal that trying again may
/// not clear, the page has to offer a way out that needs no keyboard shortcut.
#[tauri::command]
pub fn quit_nessa(app: AppHandle) {
    app.exit(0);
}

/// Put the panel on screen for the refusal. Nothing else runs: no gateway, no
/// tray, no shortcut, because each of them needs what setup could not build.
/// Without a tray the panel has to be findable, so it joins the taskbar.
pub fn show_refusal(app: &AppHandle) {
    let Some(window) = app.get_webview_window(crate::panel::MAIN_WINDOW) else {
        crate::host_log::error("no panel to show the startup refusal in");
        return;
    };
    let shown = window
        .set_skip_taskbar(false)
        .and_then(|()| window.show())
        .and_then(|()| window.set_focus());
    if let Err(error) = shown {
        crate::host_log::warn(format!("could not show the startup refusal: {error}"));
    } else {
        crate::host_log::window_shown(crate::panel::MAIN_WINDOW);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_install_refusal_exposes_no_local_path() {
        assert_eq!(
            serde_json::to_value(HostStartup::Refused(StartupRefusal::InstallRequired).view())
                .unwrap(),
            serde_json::json!({"state": "install-required"})
        );
    }

    #[test]
    fn reopening_only_reveals_the_surface_chosen_at_startup() {
        let shown = std::cell::Cell::new(None);
        let refusal = || shown.set(Some("refusal"));
        let desktop = || shown.set(Some("desktop"));
        present_on_open(None, refusal, desktop);
        assert_eq!(shown.get(), None);
        let install = HostStartup::Refused(StartupRefusal::InstallRequired);
        present_on_open(Some(&install), refusal, desktop);
        assert_eq!(shown.get(), Some("refusal"));
        present_on_open(Some(&HostStartup::Ready), refusal, desktop);
        assert_eq!(shown.get(), Some("desktop"));
    }

    #[test]
    fn a_refusal_reaches_the_page_as_its_details() {
        let refused = HostStartup::Refused(StartupRefusal::Settings(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "local storage must be private and owned by the current OS user",
        )));
        assert_eq!(
            serde_json::to_value(refused.view()).unwrap(),
            serde_json::json!({
                "state": "refused",
                "details": "settings could not be read: local storage must be private and owned by the current OS user",
            })
        );
        assert_eq!(
            serde_json::to_value(HostStartup::Ready.view()).unwrap(),
            serde_json::json!({"state": "ready"})
        );
    }
}

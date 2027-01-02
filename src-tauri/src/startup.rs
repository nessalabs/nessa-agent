use crate::host;
#[cfg(target_os = "macos")]
use crate::platform::{InstallCopyReport, InstallSource, APP_INSTALL_DESTINATION};
#[cfg(target_os = "macos")]
use install::{FileInstallReceipt, InstallOffer, ReceiptCheckpoint, ReceiptFailure};
#[cfg(target_os = "macos")]
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use std::{fmt, io};
use tauri::{AppHandle, Manager, State};

#[cfg(any(target_os = "macos", test))]
mod install;

#[cfg(target_os = "macos")]
type NativeInstallOffer = Arc<InstallOffer<InstallCopyReport>>;

#[derive(Debug)]
pub enum StartupRefusal {
    #[cfg(any(target_os = "macos", test))]
    InstallRequired,
    Plugin {
        plugin: &'static str,
        detail: String,
    },
    Settings(io::Error),
    Home(String),
    Port {
        stage: String,
    },
    ServiceConfiguration(String),
    Resources(String),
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

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppInstallOutcome {
    Installed,
    #[cfg(target_os = "macos")]
    Existing,
    Failed,
    Uncertain,
}

#[cfg(target_os = "macos")]
fn install_offer(
    window: &tauri::WebviewWindow,
    startup: &HostStartup,
) -> Result<Option<NativeInstallOffer>, &'static str> {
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
        .try_state::<NativeInstallOffer>()
        .map(|offer| Arc::clone(offer.inner())))
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn copy_nessa_to_applications(
    window: tauri::WebviewWindow,
    startup: State<'_, HostStartup>,
    expected_revision: u32,
) -> Result<Option<install::InstallSnapshot>, &'static str> {
    let Some(offer) = install_offer(&window, startup.inner())? else {
        return Ok(None);
    };
    Ok(Some(offer.start(expected_revision)))
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub(super) async fn observe_nessa_install(
    window: tauri::WebviewWindow,
    startup: State<'_, HostStartup>,
    after: Option<u32>,
) -> Result<Option<install::InstallSnapshot>, &'static str> {
    let Some(offer) = install_offer(&window, startup.inner())? else {
        return Ok(None);
    };
    Ok(Some(offer.observe(after).await))
}

#[cfg(target_os = "macos")]
pub(crate) fn offer_install(app: &AppHandle, stage: &str, executable: Option<&Path>) {
    let Some(root) = crate::local_data::config_root(app, stage) else {
        return;
    };
    let Some(source) = executable.and_then(|path| InstallSource::capture(path).ok()) else {
        return;
    };
    let identity = serde_json::to_value(source.identity())
        .map_err(|error| ReceiptFailure::at(ReceiptCheckpoint::EncodeSource, &error.into()));
    app.manage(Arc::new(InstallOffer::new(
        move || {
            let identity = identity.clone()?;
            let receipt = FileInstallReceipt::new(&root, identity, APP_INSTALL_DESTINATION)?;
            Ok(Box::new(receipt))
        },
        move || source.copy_to_applications(),
    )));
}

#[cfg(target_os = "macos")]
pub(crate) fn allow_exit(app: &AppHandle) -> bool {
    app.try_state::<NativeInstallOffer>()
        .is_none_or(|offer| offer.try_close())
}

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
    if !crate::roles::relaunched_by_nessa(&app) {
        relaunch(&app);
    }
}

#[cfg(target_os = "macos")]
pub fn opens_again_through_macos(
    launcher: &dyn crate::app_link::AppLauncher,
    macos_counts_children_as_own: impl FnOnce() -> std::io::Result<bool>,
) -> bool {
    use crate::app_link::{opens_again, Role};
    use std::io::IsTerminal;

    let answers_for_children = macos_counts_children_as_own().unwrap_or_else(|error| {
        tracing::warn!(target: "nessa.launch", %error, "could not tell what macOS counts as Nessa");
        true
    });
    let is_first_try = std::env::var_os(crate::app_link::OPENED_BY_MACOS).is_none();
    std::env::remove_var(crate::app_link::OPENED_BY_MACOS);
    if !opens_again(
        answers_for_children,
        is_first_try,
        std::io::stdin().is_terminal(),
    ) {
        return false;
    }
    match launcher.launch(Role::Nessa, crate::app_link::Launch::Plain) {
        Ok(_) => {
            tracing::info!(
                target: "nessa.launch",
                "macOS would not count Nessa Panel as Nessa; opening Nessa again through macOS"
            );
            true
        }
        Err(error) => {
            tracing::warn!(
                target: "nessa.launch",
                %error,
                "Nessa could not open again through macOS and goes on"
            );
            false
        }
    }
}

pub struct Relaunch {
    through_macos: bool,
    is_asked: AtomicBool,
}

impl Relaunch {
    pub fn new(through_macos: bool) -> Self {
        Self {
            through_macos,
            is_asked: AtomicBool::new(false),
        }
    }

    pub fn is_asked(&self) -> bool {
        self.is_asked.load(Ordering::SeqCst)
    }
}

const BEFORE_A_RELAUNCH: Duration = Duration::from_secs(2);

pub fn take_notices_back(
    notices: Arc<crate::review_notices::application::ReviewNotices>,
) -> crate::leaving::LastStep {
    crate::leaving::LastStep::new("review notices", move |_| notices.leave())
}

pub fn relaunch(app: &AppHandle) {
    match app.try_state::<Relaunch>() {
        Some(relaunch) if relaunch.through_macos => {
            relaunch.is_asked.store(true, Ordering::SeqCst);
            app.exit(0);
        }
        Some(_) | None => {
            if let Some(shell) = app.try_state::<crate::composition::ShellDeps>() {
                crate::leaving::all_at_once(
                    BEFORE_A_RELAUNCH,
                    vec![take_notices_back(shell.review_notices.clone())],
                );
            }
            app.restart()
        }
    }
}

#[tauri::command]
pub fn quit_nessa(app: AppHandle) {
    #[cfg(target_os = "macos")]
    if !allow_exit(&app) {
        return;
    }
    app.exit(0);
}

pub fn show_refusal(app: &AppHandle) {
    let window = match app.get_webview_window(crate::panel::MAIN_WINDOW) {
        Some(window) => window,
        None => match refusal_window(app) {
            Ok(window) => window,
            Err(error) => {
                crate::host_log::error(format!(
                    "no window to show the startup refusal in: {error}"
                ));
                return;
            }
        },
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

fn refusal_window(app: &AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    tauri::WebviewWindowBuilder::new(
        app,
        crate::panel::MAIN_WINDOW,
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("Nessa")
    .inner_size(420.0, 900.0)
    .center()
    .visible(false)
    .build()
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

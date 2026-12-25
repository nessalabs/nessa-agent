//! The desktop host's composition root.
//!
//! Everything the host reads from outside the process — the settings file, the
//! shortcut cache, the surface credential, the background service, the release
//! endpoint, the file picker and the filesystem behind the files it answers
//! with — is
//! constructed here, once, while `main`'s `setup` is assembling the app.
//! Nothing below this point constructs any of them, and nothing below this
//! point goes looking for them either.
//!
//! ```text
//!   main::setup ──assemble──▶ HostDependencies ──manage──▶ Tauri
//!                                   │                        │
//!                 tray::create, updater, panel size      State<…> on commands
//!                                   │                        │
//!                              plain parameters ◀────────── resolve at handlers
//! ```
//! Arrows mean construction or handing over. The rule they describe:
//! **resolution happens at entry points; logic takes explicit parameters.**
//!
//! The entry points are the three shapes the framework offers, and no others:
//!
//! - `setup`, which builds the bundle and passes it down by hand;
//! - a `#[tauri::command]`, which declares `State<'_, HostDependencies>` and
//!   lets Tauri hand it over — framework-supported injection at the boundary;
//! - a handler the framework calls with only an `&AppHandle` — the tray menu,
//!   the window events, the exit event. A handler built while the bundle is in
//!   hand captures it (the tray menu does); one that is not resolves it with a
//!   single [`resolve`] at the top and passes what it found downwards.
//!
//! What is *not* here is as deliberate. The tray's menu items, the summon
//! registration slot, the pending update, and the settings snapshot a launch was
//! sized from are live objects and mutable slots, not outside things: there is
//! nothing to substitute for a window-server handle. Those stay managed state,
//! reached where they are used.

use std::sync::Arc;

use tauri::{AppHandle, Manager};

use crate::agent_credentials::{
    application::{
        AgentCredentialStore, CredentialSaveAudit, CredentialSaveIds, CredentialSaveTargets,
    },
    infrastructure::{
        CanonicalCredentialSaveTargets, FileCredentialSaveAudit, LocalAgentCredentialStore,
        RandomCredentialSaveIds, UnavailableCredentialSaveAudit,
    },
};
use crate::attachments::{
    self, AttachmentTickets, ChosenFiles, ContentTypes, DragBoard, FilePicker, Readiness,
};
use crate::gateway::domain::value_objects::{ServiceConfiguration, ServiceConfigurationError};
use crate::gateway::{
    self,
    application::{Gateway, GatewayRuntimeDependencies, SystemMonotonicClock},
};
use crate::gateway_endpoint::{self, application::GatewayEndpointAccess};
use crate::linger::application::LingerOffer;
#[cfg(not(target_os = "linux"))]
use crate::linger::application::NotApplicableLinger;
#[cfg(target_os = "linux")]
use crate::linger::{application::LingerSession, infrastructure::SystemLogind};
use crate::local_data;
use crate::permission_grant::infrastructure::PermissionGrants;
use crate::review_notices::application::{NoticeCenter, ReviewNotices};
use crate::saving::{self, SaveDestination, SaveSessions};
use crate::settings::{SettingsFile, SettingsStore};
use crate::shortcuts::{ShortcutStore, ShortcutsFile};
use crate::startup::StartupRefusal;
use crate::surface_credential::{service_namespace, SurfaceCredential, SurfaceCredentials};
#[cfg(desktop)]
use crate::updater::{self, ReleaseSource};

/// Every outside thing the host talks to, in one value.
///
/// Cheap to clone — each field is a pointer — because the bundle is handed to
/// Tauri to manage and kept by `setup` at the same time, and captured by the
/// handlers built during startup. Consumers are given the fields they use, not
/// the bundle: a function that needs the settings file takes
/// `&dyn SettingsStore`, which is also what makes it testable.
#[derive(Clone)]
pub struct HostDependencies {
    /// Gateway transport for locally bound cloud previews.
    pub preview_transport: Arc<dyn crate::preview_forward::PreviewTransport>,
    /// Sender for native browser commands serviced on the app event loop.
    pub browser_commands: crate::preview_pane::BrowserCommands,
    /// One app-lifetime anonymous-pipe vault connection, shared by all windows.
    pub vault: Arc<dyn crate::vault::application::VaultConnection>,
    /// Where a passphrase kept for fingerprint unlock lives, behind its prompt.
    pub biometrics: Arc<crate::vault::application::biometrics::KeptPassphrase>,
    pub doc_keys: Arc<dyn crate::doc_keys::application::DocKeyStore>,
    /// Opens provider-owned CLI login flows without reading their credentials.
    pub provider_login: Arc<dyn crate::provider_authentication::ProviderLogin>,
    /// The settings file: the panel's geometry, the quit policy, and whether
    /// first-run setup has finished.
    pub settings: Arc<dyn SettingsStore>,
    /// Nessa-owned secure storage for supported local-agent API keys.
    pub agent_credentials: Arc<dyn AgentCredentialStore>,
    /// Canonical audited destinations, independent of the effect adapter's claim.
    pub credential_save_targets: Arc<dyn CredentialSaveTargets>,
    /// Correlations for credential-save audit lifecycles.
    pub credential_save_ids: Arc<dyn CredentialSaveIds>,
    /// Durable secret-free intent and outcome records for credential replacement.
    pub credential_save_audit: Arc<dyn CredentialSaveAudit>,
    /// The host-owned shortcut cache the shell hydrates from.
    pub shortcuts: Arc<dyn ShortcutStore>,
    /// The bundled surface's native credential.
    pub credential: Arc<dyn SurfaceCredentials>,
    /// Health-correlated endpoint source bound to the same service namespace.
    pub endpoint: Arc<GatewayEndpointAccess>,
    /// The local gateway's `config.json`, which Settings opens for the
    /// person to edit a server's command by hand; none when the service
    /// namespace was not usable.
    pub gateway_config: Option<std::path::PathBuf>,
    /// Where the person chooses files to attach: the operating system's own
    /// file dialog, which the webview has no way of putting on screen itself.
    pub picker: Arc<dyn FilePicker>,
    /// Where the person chooses to save a file the page hands over: the
    /// operating system's save dialog, which the webview cannot download
    /// through itself (`crate::saving`).
    pub save_destination: Arc<dyn SaveDestination>,
    /// The saves the page has begun and not finished, by token: one ledger
    /// for the process, so a part reaches the save it was begun for.
    pub save_sessions: Arc<SaveSessions>,
    /// What the filesystem says about a file the picker answered with: how long
    /// it is, and what is in it. Its own dependency rather than part of the
    /// picker, because the filesystem is a different outside thing from the
    /// window the choice was made in and refuses for its own reasons — and one
    /// dependency rather than two, because a length and the contents behind it
    /// are that same filesystem asked twice.
    pub files: Arc<dyn ChosenFiles>,
    /// What this machine says a chosen file *is*. Its own dependency rather
    /// than another question on the filesystem, because it is a different
    /// outside thing — Launch Services on macOS, a subprocess on Linux, nothing
    /// at all elsewhere — and because it does not fail: a platform with no
    /// answer shrugs, and the panel's extension fallback carries the file.
    pub types: Arc<dyn ContentTypes>,
    /// The host's memory of the paths a person chose, and the one-shot tickets
    /// that stand in for them.
    ///
    /// One desk for the process, built here, because a ticket minted by one
    /// desk and presented to another is a ticket nobody has heard of. It is
    /// what stops the webview naming a path of its own to read.
    pub tickets: Arc<dyn AttachmentTickets>,
    /// Who can make a chosen file readable when it is not yet. Its own
    /// dependency because it is a service that starts work and reports on it
    /// later, rather than the filesystem answering about a path.
    pub readiness: Arc<Readiness>,
    /// What the drag currently over the panel is carrying besides files.
    ///
    /// Held here because it is state the host keeps between two window events
    /// — the snapshot taken when a drag enters, read when it drops. See
    /// `attachments::dragged` for why it cannot be read at the drop instead.
    pub dragging: Arc<DragBoard>,
    /// The registered background service, in the builds that have one.
    ///
    /// `None` in a development build: the gateway is a packaged runtime that a
    /// dev build does not stage or register, and the panel talks to a gateway
    /// somebody started themselves. It is not an error and nothing waits.
    pub gateway: Option<Arc<Gateway>>,
    /// Where "is there a newer Nessa?" is asked. See
    /// [`crate::updater::release_source`] for which source a build gets.
    ///
    /// Desktop only, matching its one caller: an installed phone app is
    /// replaced by its store, not by itself.
    #[cfg(desktop)]
    pub releases: Arc<dyn ReleaseSource>,
    /// Whether setup may offer linger. Linux asks logind. Every other host
    /// answers `not-applicable` and has no call that enables it.
    pub linger: Arc<dyn LingerOffer>,
    pub permission_grants: PermissionGrants,
    /// The system notices for reviews waiting on the person. A host with no
    /// center it can post to and take back answers `unsupported`.
    pub review_notices: Arc<ReviewNotices>,
    /// Where the window server says the menu bar icon and the setup window
    /// are, so the finished setup window can fly onto the icon.
    pub tray_geometry: Arc<dyn crate::tray::TrayGeometry>,
    /// The call pill: what the desktop window's call looks like, and the
    /// small window that shows it while its composer is out of view
    /// (`crate::call_pill`).
    pub call_pill: Arc<crate::call_pill::CallPill>,
    /// Installed apps' launchers, which run each as an app of its own, and
    /// the system's Install or Cancel before an install
    /// (`crate::installed_apps`). None where no launcher folder resolves.
    pub installed_apps: Option<Arc<crate::installed_apps::InstalledApps>>,
    pub app_folders: Arc<dyn crate::app_folder::AppFolders>,
    pub ssh_hosts: Arc<crate::ssh_hosts::SshHosts>,
    pub gateway_home: Option<Arc<str>>,
}

impl HostDependencies {
    /// Builds every dependency the host has, in the order `setup` used to build
    /// them in.
    ///
    /// `stage` was resolved once before Tauri started. It names both the config
    /// root the settings and shortcut files sit under and the service the
    /// gateway registers; reading the environment again here could disagree.
    ///
    /// # Errors
    ///
    /// A [`StartupRefusal`] when something the host cannot run without is
    /// missing or unreadable. `setup` shows it; it is never returned to Tauri.
    pub fn assemble(
        app: &AppHandle,
        stage: String,
        browser_commands: crate::preview_pane::BrowserCommands,
        role: crate::app_link::Role,
        place: crate::app_link::NessaPlace,
    ) -> Result<Self, StartupRefusal> {
        let config_root = local_data::config_root(app, &stage);
        let settings: Arc<dyn SettingsStore> = Arc::new(SettingsFile::at(config_root.clone()));
        // These fields own the service registration and its credential
        // namespace. A corrupt or unreadable authority cannot be replaced by
        // defaults without potentially starting and addressing another service.
        let durable = settings.load_service().map_err(StartupRefusal::Settings)?;
        let home = app
            .path()
            .home_dir()
            .map_err(|error| StartupRefusal::Home(error.to_string()))?;
        let registers_gateway = !cfg!(debug_assertions);
        let gateway_home = local_data::gateway_home(&home, &durable, registers_gateway, |name| {
            std::env::var_os(name)
        });
        let launcher_scope = gateway_home.launcher_scope(&home, registers_gateway);
        let run_home = (!registers_gateway).then(|| gateway_home.digest());
        let service_configuration = ServiceConfiguration::new(
            stage.clone(),
            gateway_home.data_root,
            gateway_home.instance,
            durable
                .port
                .or_else(|| crate::stage_port::stage_port(&stage))
                .ok_or_else(|| StartupRefusal::Port {
                    stage: stage.clone(),
                })?,
            durable
                .folder_agent
                .configuration_directory
                .into_iter()
                .zip(
                    nessa_types::agents::AgentId::parse(crate::settings::FOLDER_AGENT)
                        .and_then(nessa_types::agents::vendors::compiled),
                )
                .flat_map(|(directory, agent)| {
                    agent
                        .launch
                        .inherited_environment
                        .iter()
                        .map(move |variable| (*variable, directory.clone()))
                })
                .collect(),
        )
        .map_err(|error| {
            StartupRefusal::ServiceConfiguration(match error {
                ServiceConfigurationError::Namespace(_) | ServiceConfigurationError::DataRoot
                    if !registers_gateway =>
                {
                    format!(
                        "{error}; this development run names it in NESSA_DATA_DIR and NESSA_INSTANCE"
                    )
                }
                _ => error.to_string(),
            })
        })?;
        // A dynamic app's server finds this gateway as any Nessa client here
        // does: from the endpoint it publishes under this data root.
        let installed_apps = crate::installed_apps::native_installed_apps(
            app,
            &stage,
            place
                .folder
                .as_deref()
                .filter(|_| role.owns(crate::app_link::Duty::InstalledApps)),
            crate::installed_apps::GatewayPlace {
                stage: service_configuration.stage().to_owned(),
                data_dir: service_configuration
                    .data_root()
                    .to_str()
                    .map(str::to_owned),
                instance: service_configuration.instance().map(str::to_owned),
            },
            launcher_scope.as_deref(),
        );
        let service_namespace = service_namespace(
            Some(service_configuration.data_root().to_path_buf()),
            service_configuration.stage(),
            service_configuration.instance(),
        );
        if let Some(namespace) = &service_namespace {
            let logs = namespace.log_directory();
            match crate::host_log::open(&logs) {
                Ok(path) => tracing::info!(
                    target: "nessa.launch",
                    log = %path.display(),
                    "startup log"
                ),
                Err(error) => tracing::warn!(
                    target: "nessa.launch",
                    directory = %logs.display(),
                    %error,
                    "could not open the startup log"
                ),
            }
        } else {
            tracing::warn!(
                target: "nessa.launch",
                "startup log stayed in the default directory; the service namespace was not usable"
            );
        }
        let credential_save_audit: Arc<dyn CredentialSaveAudit> =
            crate::local_data::shared_config_dir(app)
                .and_then(|trusted_root| {
                    config_root.as_ref().and_then(|config_root| {
                        config_root
                            .strip_prefix(&trusted_root)
                            .ok()
                            .map(|relative| {
                                Arc::new(FileCredentialSaveAudit::beneath(
                                    trusted_root,
                                    relative.join("agent-credential-audit"),
                                )) as Arc<dyn CredentialSaveAudit>
                            })
                    })
                })
                .unwrap_or_else(|| Arc::new(UnavailableCredentialSaveAudit));
        let linger = linger_offer(app, config_root.as_deref());

        // A development build has no staged runtime to register, exactly as
        // before: the branch is on the profile, not on whether a path exists.
        let gateway = if !registers_gateway || !role.owns(crate::app_link::Duty::Gateway) {
            None
        } else {
            let runtime = place
                .resources
                .clone()
                .map_err(StartupRefusal::Resources)?
                .join("runtime");
            let clock = Arc::new(SystemMonotonicClock);
            let platform = gateway::infrastructure::platform_context(home)
                .map_err(StartupRefusal::PlatformPaths)?;
            let reconciliation_audit = gateway::infrastructure::reconciliation_audit(
                config_root.clone(),
                &platform,
                clock.clone(),
            );
            Some(Arc::new(Gateway::bootstrap_with_dependencies(
                GatewayRuntimeDependencies::new(
                    gateway::infrastructure::current(
                        service_configuration.clone(),
                        &platform,
                        clock.clone(),
                    ),
                    gateway::infrastructure::startup_events(
                        app,
                        service_namespace
                            .as_ref()
                            .map(|namespace| {
                                Arc::new(crate::host_log::FileLaunchTimings::at(
                                    namespace
                                        .log_directory()
                                        .join(crate::host_log::LAUNCH_TO_GATEWAY_READY_FILE),
                                ))
                                    as Arc<dyn crate::host_log::LaunchTimingStore>
                            })
                            .unwrap_or_else(|| Arc::new(crate::host_log::UnavailableLaunchTimings)),
                    ),
                    gateway::infrastructure::reconciliation_ids(),
                    reconciliation_audit,
                    clock,
                ),
                runtime,
                stage.clone(),
            )))
        };

        let credential = Arc::new(SurfaceCredential::for_namespace(
            service_namespace.clone(),
            stage.clone(),
        ));
        let gateway_config = service_namespace
            .as_ref()
            .map(|namespace| namespace.config_file());
        let endpoint = Arc::new(GatewayEndpointAccess::new(
            stage.clone(),
            gateway_endpoint::infrastructure::endpoint_discovery(service_namespace),
        ));
        let vault_binary = if cfg!(debug_assertions) {
            std::env::var_os("NESSA_VAULT_BINARY")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| {
                    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../target/debug")
                        .join(if cfg!(windows) { "nessa.exe" } else { "nessa" })
                })
        } else {
            place
                .resources
                .clone()
                .map_err(StartupRefusal::Resources)?
                .join("runtime")
                .join(if cfg!(windows) { "nessa.exe" } else { "nessa" })
        };
        #[cfg(not(unix))]
        let ssh_hosts = Arc::new(crate::ssh_hosts::SshHosts::unsupported());
        #[cfg(unix)]
        let ssh_hosts = {
            Arc::new(crate::ssh_hosts::SshHosts::new(
                crate::ssh_hosts::SshPlace {
                    cli: Some(crate::ssh_hosts::CliPlace {
                        nessa: vault_binary.clone(),
                        stage: service_configuration.stage().to_owned(),
                        data_dir: Some(service_configuration.data_root().to_path_buf()),
                        instance: service_configuration.instance().map(str::to_owned),
                    }),
                    ssh: std::env::var_os("NESSA_SSH_PROGRAM").unwrap_or_else(|| "ssh".into()),
                    home: std::env::var_os("HOME").map(std::path::PathBuf::from),
                    login_path: Arc::new(|| {
                        nessa_login_shell::AccountLoginShell::for_current_user()
                            .capture(
                                &nessa_login_shell::ShellQuestion::default(),
                                &nessa_login_shell::CaptureCancel::default(),
                            )
                            .ok()
                            .map(|report| std::ffi::OsString::from(report.path.as_str()))
                    }),
                },
            ))
        };
        let vault = Arc::new(crate::vault::infrastructure::NativeVault::new(
            vault_binary,
            endpoint.clone(),
            credential.clone(),
            stage,
            service_configuration.port(),
        ));
        #[cfg(target_os = "macos")]
        let biometrics: Arc<dyn crate::vault::application::biometrics::BiometricStore> =
            match service_configuration
                .credential_namespace()
                .account("vault-touch-id")
            {
                Ok(_)
                    if !crate::vault::application::biometrics::stage_keeps_passphrases(
                        service_configuration.stage(),
                    ) =>
                {
                    Arc::new(crate::vault::application::biometrics::NoBiometrics)
                }
                Ok(account) => {
                    Arc::new(crate::vault::infrastructure::TouchIdKeychain::new(account))
                }
                Err(_) => Arc::new(crate::vault::application::biometrics::NoBiometrics),
            };
        #[cfg(not(target_os = "macos"))]
        let biometrics: Arc<dyn crate::vault::application::biometrics::BiometricStore> =
            Arc::new(crate::vault::application::biometrics::NoBiometrics);
        let biometrics = Arc::new(crate::vault::application::biometrics::KeptPassphrase::new(
            biometrics,
        ));
        #[cfg(target_os = "macos")]
        let doc_keys: Arc<dyn crate::doc_keys::application::DocKeyStore> =
            if crate::vault::application::biometrics::stage_keeps_passphrases(
                service_configuration.stage(),
            ) {
                Arc::new(crate::doc_keys::infrastructure::KeychainDocKeys::new(
                    service_configuration.credential_namespace().clone(),
                ))
            } else {
                Arc::new(crate::doc_keys::application::NoDocKeys)
            };
        #[cfg(not(target_os = "macos"))]
        let doc_keys: Arc<dyn crate::doc_keys::application::DocKeyStore> =
            Arc::new(crate::doc_keys::application::NoDocKeys);
        Ok(Self {
            preview_transport: Arc::new(crate::preview_forward::GatewayPreviewTransport),
            browser_commands,
            vault,
            biometrics,
            doc_keys,
            provider_login: Arc::new(crate::platform::PlatformProviderLogin),
            settings,
            agent_credentials: Arc::new(LocalAgentCredentialStore::new(
                service_configuration.credential_namespace().clone(),
            )),
            credential_save_targets: Arc::new(CanonicalCredentialSaveTargets::new(
                service_configuration.credential_namespace().clone(),
            )),
            credential_save_ids: Arc::new(RandomCredentialSaveIds),
            credential_save_audit,
            shortcuts: Arc::new(ShortcutsFile::at(config_root)),
            credential,
            endpoint,
            gateway_config,
            picker: attachments::file_picker(app),
            save_destination: saving::save_destination(app),
            save_sessions: saving::save_sessions(),
            files: attachments::chosen_files(),
            types: attachments::content_types(),
            tickets: attachments::attachment_tickets(),
            readiness: attachments::readiness(),
            dragging: attachments::drag_board(),
            gateway,
            #[cfg(desktop)]
            releases: updater::release_source(app),
            linger,
            permission_grants: crate::permission_grant::infrastructure::assemble(
                app,
                std::env::current_exe().ok().as_deref(),
            ),
            review_notices: Arc::new(ReviewNotices::start(notice_center(app))),
            tray_geometry: crate::tray::tray_geometry(app),
            call_pill: crate::call_pill::call_pill(app),
            installed_apps,
            app_folders: crate::app_folder::native(app),
            ssh_hosts,
            gateway_home: run_home.map(Arc::from),
        })
    }
}

/// macOS posts through the User Notifications framework, but only from the
/// app bundle: the framework aborts a bare binary such as `tauri dev` runs.
#[cfg(target_os = "macos")]
fn notice_center(app: &AppHandle) -> Arc<dyn NoticeCenter> {
    use crate::review_notices::infrastructure::{OpenInDesktopWindow, UserNotificationCenter};
    match UserNotificationCenter::for_bundle(Arc::new(OpenInDesktopWindow::new(app.clone()))) {
        Some(center) => Arc::new(center),
        None => Arc::new(nessa_desktop_notices::NoNoticeCenter),
    }
}

/// Linux posts to the session's notification service.
#[cfg(target_os = "linux")]
fn notice_center(app: &AppHandle) -> Arc<dyn NoticeCenter> {
    use crate::review_notices::infrastructure::{FreedesktopNotices, OpenInDesktopWindow};
    Arc::new(FreedesktopNotices::session(
        "Nessa",
        "",
        Arc::new(OpenInDesktopWindow::new(app.clone())),
    ))
}

/// Other hosts have no center this app can post to and take back.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn notice_center(_app: &AppHandle) -> Arc<dyn NoticeCenter> {
    Arc::new(nessa_desktop_notices::NoNoticeCenter)
}

/// Linux asks logind. Other hosts have no logind API, so they cannot enable it.
#[cfg(target_os = "linux")]
fn linger_offer(_app: &AppHandle, _config_root: Option<&std::path::Path>) -> Arc<dyn LingerOffer> {
    Arc::new(LingerSession::new(Arc::new(SystemLogind)))
}

#[cfg(not(target_os = "linux"))]
fn linger_offer(_app: &AppHandle, _config_root: Option<&std::path::Path>) -> Arc<dyn LingerOffer> {
    Arc::new(NotApplicableLinger)
}

/// The bundle, for a handler the framework calls with only an app handle.
///
/// One of these at the top of an entry point is the whole of what a handler may
/// do to find its dependencies; everything it calls takes them as parameters.
/// `None` only in the window a failed `setup` leaves behind, and the callers
/// treat that the way the host treats every other startup failure: carry on
/// doing the part that still works.
pub fn resolve(app: &AppHandle) -> Option<HostDependencies> {
    app.try_state::<HostDependencies>()
        .map(|state| state.inner().clone())
}

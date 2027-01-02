use std::path::PathBuf;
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
use crate::ask::infrastructure::{asks, AskDeps};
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
use crate::speech::infrastructure::{speech, SpeechDeps};
use crate::startup::StartupRefusal;
use crate::surface_credential::{service_namespace, SurfaceCredential, SurfaceCredentials};
#[cfg(desktop)]
use crate::updater::ReleaseSource;
use crate::updater::UpdateState;

#[derive(Clone)]
pub struct GatewayDeps {
    pub gateway: Option<Arc<Gateway>>,
    pub endpoint: Arc<GatewayEndpointAccess>,
    pub credential: Arc<dyn SurfaceCredentials>,
    pub gateway_config: Option<std::path::PathBuf>,
    pub gateway_home: Option<Arc<str>>,
}

#[derive(Clone)]
pub struct CredentialDeps {
    pub agent_credentials: Arc<dyn AgentCredentialStore>,
    pub credential_save_targets: Arc<dyn CredentialSaveTargets>,
    pub credential_save_ids: Arc<dyn CredentialSaveIds>,
    pub credential_save_audit: Arc<dyn CredentialSaveAudit>,
    pub provider_login: Arc<dyn crate::provider_authentication::ProviderLogin>,
}

#[derive(Clone)]
pub struct VaultDeps {
    pub vault: Arc<dyn crate::vault::application::VaultConnection>,
    pub biometrics: Arc<crate::vault::application::biometrics::KeptPassphrase>,
    pub doc_keys: Arc<dyn crate::doc_keys::application::DocKeyStore>,
}

#[derive(Clone)]
pub struct AttachmentDeps {
    pub picker: Arc<dyn FilePicker>,
    pub files: Arc<dyn ChosenFiles>,
    pub types: Arc<dyn ContentTypes>,
    pub tickets: Arc<dyn AttachmentTickets>,
    pub readiness: Arc<Readiness>,
    pub dragging: Arc<DragBoard>,
}

#[derive(Clone)]
pub struct SavingDeps {
    pub save_destination: Arc<dyn SaveDestination>,
    pub save_sessions: Arc<SaveSessions>,
}

#[derive(Clone)]
pub struct BrowserDeps {
    pub browser_commands: crate::preview_pane::BrowserCommands,
    #[cfg_attr(not(unix), allow(dead_code))]
    pub bridge_directory: Option<PathBuf>,
    pub preview_transport: Arc<dyn crate::preview_forward::PreviewTransport>,
    pub ssh_hosts: Arc<crate::ssh_hosts::SshHosts>,
}

#[derive(Clone)]
pub struct InstalledAppDeps {
    pub installed_apps: Option<Arc<crate::installed_apps::InstalledApps>>,
    pub app_folders: Arc<dyn crate::app_folder::AppFolders>,
}

#[derive(Clone)]
pub struct ShellDeps {
    pub settings: Arc<dyn SettingsStore>,
    pub shortcuts: Arc<dyn ShortcutStore>,
    pub tray_geometry: Arc<dyn crate::tray::TrayGeometry>,
    pub call_pill: Arc<crate::call_pill::CallPill>,
    pub review_notices: Arc<ReviewNotices>,
    pub permission_grants: PermissionGrants,
    pub linger: Arc<dyn LingerOffer>,
}

#[derive(Clone)]
pub struct UpdateDeps {
    #[cfg(desktop)]
    pub releases: Arc<dyn ReleaseSource>,
    pub state: Arc<UpdateState>,
}

#[derive(Clone)]
pub struct HostComposition {
    pub gateway: GatewayDeps,
    pub credentials: CredentialDeps,
    pub vault: VaultDeps,
    pub attachments: AttachmentDeps,
    pub saving: SavingDeps,
    pub speech: SpeechDeps,
    pub ask: Option<AskDeps>,
    pub browser: BrowserDeps,
    pub installed_apps: InstalledAppDeps,
    pub shell: ShellDeps,
    pub update: UpdateDeps,
}

impl HostComposition {
    pub fn manage_all(&self, app: &AppHandle) {
        app.manage(self.gateway.clone());
        app.manage(self.credentials.clone());
        app.manage(self.vault.clone());
        app.manage(self.attachments.clone());
        app.manage(self.saving.clone());
        app.manage(self.speech.clone());
        if let Some(ask) = &self.ask {
            app.manage(ask.clone());
        }
        app.manage(self.browser.clone());
        app.manage(self.installed_apps.clone());
        app.manage(self.shell.clone());
        app.manage(self.update.clone());
    }

    pub fn assemble(
        app: &AppHandle,
        stage: String,
        browser_commands: crate::preview_pane::BrowserCommands,
        role: crate::app_link::Role,
        place: crate::app_link::NessaPlace,
    ) -> Result<Self, StartupRefusal> {
        let config_root = local_data::config_root(app, &stage);
        let settings: Arc<dyn SettingsStore> = Arc::new(SettingsFile::at(config_root.clone()));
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
        let bridge_directory = service_namespace
            .as_ref()
            .map(|namespace| namespace.browser_bridge());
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
            gateway: GatewayDeps {
                gateway,
                endpoint,
                credential,
                gateway_config,
                gateway_home: run_home.map(Arc::from),
            },
            credentials: CredentialDeps {
                agent_credentials: Arc::new(LocalAgentCredentialStore::new(
                    service_configuration.credential_namespace().clone(),
                )),
                credential_save_targets: Arc::new(CanonicalCredentialSaveTargets::new(
                    service_configuration.credential_namespace().clone(),
                )),
                credential_save_ids: Arc::new(RandomCredentialSaveIds),
                credential_save_audit,
                provider_login: Arc::new(crate::platform::PlatformProviderLogin),
            },
            vault: VaultDeps {
                vault,
                biometrics,
                doc_keys,
            },
            attachments: AttachmentDeps {
                picker: attachments::file_picker(app),
                files: attachments::chosen_files(),
                types: attachments::content_types(),
                tickets: attachments::attachment_tickets(),
                readiness: attachments::readiness(),
                dragging: attachments::drag_board(),
            },
            saving: SavingDeps {
                save_destination: saving::save_destination(app),
                save_sessions: saving::save_sessions(),
            },
            speech: speech(app, config_root.clone(), role),
            ask: (role == crate::app_link::Role::Panel).then(|| asks(app, settings.clone())),
            browser: BrowserDeps {
                browser_commands,
                bridge_directory,
                preview_transport: Arc::new(crate::preview_forward::GatewayPreviewTransport),
                ssh_hosts,
            },
            installed_apps: InstalledAppDeps {
                installed_apps,
                app_folders: crate::app_folder::native(app),
            },
            shell: ShellDeps {
                settings,
                shortcuts: Arc::new(ShortcutsFile::at(config_root)),
                tray_geometry: crate::tray::tray_geometry(app),
                call_pill: crate::call_pill::call_pill(app),
                review_notices: Arc::new(ReviewNotices::start(notice_center(app))),
                permission_grants: crate::permission_grant::infrastructure::assemble(
                    app,
                    std::env::current_exe().ok().as_deref(),
                    role,
                ),
                linger,
            },
            update: UpdateDeps {
                #[cfg(desktop)]
                releases: crate::updater::release_source(app),
                state: Arc::new(UpdateState::default()),
            },
        })
    }
}

#[cfg(target_os = "macos")]
fn notice_center(app: &AppHandle) -> Arc<dyn NoticeCenter> {
    use crate::review_notices::infrastructure::{OpenInDesktopWindow, UserNotificationCenter};
    match UserNotificationCenter::for_bundle(Arc::new(OpenInDesktopWindow::new(app.clone()))) {
        Some(center) => Arc::new(center),
        None => Arc::new(nessa_desktop_notices::NoNoticeCenter),
    }
}

#[cfg(target_os = "linux")]
fn notice_center(app: &AppHandle) -> Arc<dyn NoticeCenter> {
    use crate::review_notices::infrastructure::{FreedesktopNotices, OpenInDesktopWindow};
    Arc::new(FreedesktopNotices::session(
        "Nessa",
        "",
        Arc::new(OpenInDesktopWindow::new(app.clone())),
    ))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn notice_center(_app: &AppHandle) -> Arc<dyn NoticeCenter> {
    Arc::new(nessa_desktop_notices::NoNoticeCenter)
}

#[cfg(target_os = "linux")]
fn linger_offer(_app: &AppHandle, _config_root: Option<&std::path::Path>) -> Arc<dyn LingerOffer> {
    Arc::new(LingerSession::new(Arc::new(SystemLogind)))
}

#[cfg(not(target_os = "linux"))]
fn linger_offer(_app: &AppHandle, _config_root: Option<&std::path::Path>) -> Arc<dyn LingerOffer> {
    Arc::new(NotApplicableLinger)
}

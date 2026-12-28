use super::agent::AgentsConfig;
use crate::timer::clock;
#[cfg(unix)]
use crate::{
    conversation::application::ChannelStore,
    workspaces::{
        application::{
            BoatAuthorization, BoatSignIn, BoxCloud, BoxTiming, CloudBoxBackend, CloudBoxes,
            RenewedBoatSettings, Settings, Workspaces,
        },
        domain::Cloud,
        infrastructure::{
            agent37_template, boat_image, Agent37Provider, Agent37VaultSettings, BoatApp,
            BoatOAuthHttps, BoatProvider, BoxReleases, FileCloudBoxAudit, FileCloudBoxStore,
            FileCloudChoice, GitHubBoxReleases, HelperBoxSetup, LocalBoxCloud, LocalBoxHost,
            LocalBoxSettings, LoopbackCallbacks, SdkAgent37Enrollment, TestBoxes, VaultSettings,
            BOAT,
        },
    },
};
#[cfg(unix)]
use nessa_conversation_stores::infrastructure::{LocalChannelStore, ShepherdBackgroundTasks};
use nessa_device_pairing::alerts::application::PhoneAlerts;
use nessa_device_pairing::alerts::infrastructure::FilePhoneAlerts;
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::link::application::ViewCachePersonNames;
use nessa_gateway::providers::Probe;
use nessa_gateway_frame::{FollowOpeners, OnConnections};
use nessa_gateway_simulators::SimulatorsArea;
use nessa_server_backup::backup::CommittedInventory;

#[cfg(unix)]
use super::current_agent::{CurrentAgentResolver, CurrentAgentResolverInput};
#[cfg(unix)]
use super::keyed_profile::{is_keyed, keyed, EffectiveKeyedProfile};
#[cfg(unix)]
use super::warm_up::{CurrentKeyedWarmUp, PreparedRuntime};
#[cfg(unix)]
use crate::agents::application::{RefusedSignIns, SignInEvidenceStore, SignInObserver};
use crate::conversation::application::{ChannelWorkStore, ChannelWorkStores};
use crate::webhooks::infrastructure::{DeliveryDependencies, WebhookRuntime};
#[cfg(unix)]
use crate::{
    agent_warm_up::{
        application::{AgentWarmUp, WarmUpSessionPorts},
        infrastructure::{DurableWarmUpAudit, FileWarmUpRecords},
    },
    agents::infrastructure::AgentLaunchFiles,
    conversation::application::{
        ConversationAgents, ConversationDependencies, ConversationLimits, DriveTools, Environments,
        McpAppPorts,
    },
};
use crate::{
    agents::{
        application::{AgentCredentialKind, AgentCredentialSource, AgentProbe},
        infrastructure::{LaunchedAgentCredentials, LocalAgentCredentials, LocalAgentProbe},
    },
    conversation::application::{
        AgentBilling, AgentBillings, ConversationAccessPolicyEvaluator, ConversationService,
        McpAppAudit, ReceiverAuthority, ReviewNoticeAuditor, ShareGrants, WatchCatalogue,
        WatchRecords,
    },
    core::RunError,
    env::Environment,
    product::{ProductDependencies, ProductRouteState},
};
use nessa_agent_credentials::CredentialNamespace;
use nessa_agent_launch::spec::LaunchAgent;
use nessa_attachments::application::{AttachmentService, HeldReads};
#[cfg(unix)]
use nessa_attachments::infrastructure::ModelImageNormalizer;
use nessa_auth::{
    application::{
        credential_admin::{
            CredentialAdmin, CredentialAdminError, CredentialListing, IssueCredentialOutcome,
            IssueCredentialRequest, ListCredentialsRequest, RevokeCredentialOutcome,
            RevokeCredentialRequest,
        },
        credential_registry::LocalStoreError,
        dto::OrganizationInputDto,
        group_admin::{OwnerWorkStores, WorkStore},
        ports::{AccessError, Clock, PortFuture},
    },
    domain::{AudienceId, OrganizationId, Owner, OwnerRef, Resource, ResourceId},
};
use nessa_auth_adapters::{
    cedar::CedarPolicyEvaluator,
    local::{
        AppStore, DeviceStore, GroupStore, HostedBootstrapRequest, OrganizationStore, PeopleStore,
        RegistryFile, SignInStore,
    },
};
use nessa_auth_pairing::application::pairing::PairingStore;
use nessa_browser_session_store::PersistentSessions;
#[cfg(unix)]
use nessa_contract_machines::shapes::{AgentModelOption, AgentOption, AgentsListResult};
use nessa_conversation_local::mcp_servers::infrastructure::ResourceTicketStore;
#[cfg(unix)]
use nessa_conversation_local::mcp_servers::infrastructure::{ConfigCheck, ConfigJson};
#[cfg(unix)]
use nessa_conversation_local::mcp_servers::OsConfigFiles;
#[cfg(unix)]
use nessa_conversation_stores::infrastructure::NessaRecordWatches;
#[cfg(unix)]
use nessa_conversation_stores::infrastructure::{
    CedarBrowserPolicyEvaluator, CedarToolPolicyEvaluator, DurableAgentToolAudit,
    DurableChangesAudit, DurableConnectorUseAudit, DurableConversationCreationAudit,
    DurableConversationDeletionAudit, DurableConversationFileLinkAudit,
    DurableConversationModeAudit, DurableConversationTurnOriginAudit, DurableDriveToolAudit,
    DurableMcpAppAudit, DurableOwnershipAudit, DurableTrustedApps,
};
use nessa_conversation_stores::infrastructure::{
    CedarConversationAccessPolicy, DurableReviewNoticeAudit, LocalConversationStore,
    LocalReceiverAuthority, MonotonicReviewNoticeClock, NessaCatalogueReadSource,
    NessaRecordReadSource, PairedDevices,
};
use nessa_data::local::OpenError;
use nessa_gateway_cloud::nessa_cloud::{builders::PageKeysNotReady, publish::Approvers};
use nessa_gateway_cloud::ConnectedCloud;
#[cfg(unix)]
use nessa_product_values::shapes::{
    ApprovalMode as WireApprovalMode, ApprovalModeChoice as WireApprovalModeChoice,
};
#[cfg(unix)]
use nessa_projection::{McpToolUis, NoMcpToolUis};
use nessa_protocol::clock::Clock as ServerClock;
#[cfg(unix)]
use nessa_sdk::clock::RuntimeClock;
#[cfg(unix)]
use nessa_sdk::providers::{ApprovalMode, ApprovalModeChoice};
#[cfg(unix)]
use nessa_sdk::session_storage::{InMemoryStorage, SqliteOwnershipStore};
#[cfg(unix)]
use nessa_sdk::subagents::{
    LiveCapacity, OwnershipCoordinator, OwnershipDependencies, OwnershipStore,
};
#[cfg(unix)]
use nessa_sdk::EffortLevel;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::fence_capture::FenceCapture;
use nessa_sync::replication::domain::Id as RecordId;
use nessa_telemetry::Runs;
use nessa_types::agents::AgentId;
use nessa_webhooks::infrastructure::{HttpsWebhook, SystemResolver};
#[cfg(unix)]
use std::collections::HashSet;
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};
#[cfg(unix)]
use tokio::runtime::Handle;
use uuid::Uuid;

pub(super) struct SystemClock;
impl Clock for SystemClock {
    fn unix_milliseconds(&self) -> u64 {
        clock::wall_now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
            })
    }
}

pub(super) struct LocalProduct {
    pub(super) compute: Arc<nessa_gateway_machines::compute::application::ComputeDesk>,
    pub(super) devices: Arc<nessa_gateway_machines::devices::application::Devices>,
    pub(super) routes: ProductRouteState,
    pub(super) workflows: Option<Arc<nessa_workflows::application::Workflows>>,
    pub(super) vault: Arc<nessa_vault::application::Vault>,
    pub(super) desk: super::desk_area::DeskAtWork,
    pub(super) webhooks: Option<Arc<WebhookRuntime>>,
    pub(super) webhook_delivery: Option<DeliveryDependencies>,
    pub(super) record_reader: Option<Arc<NessaRecordReadSource>>,
    pub(super) catalogue_reader: Option<Arc<NessaCatalogueReadSource>>,
    pub(super) warm_ups: Vec<StartupWarmUp>,
    pub(super) mcp: McpParts,
    pub(super) native: Option<super::native_pairing::PreparedNative>,
    #[cfg(unix)]
    pub(super) restart: Arc<crate::core::self_restart::SelfRestart>,
    pub(super) sandboxes: Option<Arc<super::sandboxes::LeaderSandboxes>>,
    pub(super) deployment_secrets: Option<super::stores::secrets::DeploymentSecrets>,
    pub(super) github_app: Option<super::github_app::TeamGithubApp>,
    pub(super) voice: Option<super::voice::Voice>,
    pub(super) github_live: Option<Arc<crate::github_relay::application::LiveEvents>>,
}

#[cfg(unix)]
pub(super) type McpParts = Option<super::mcp_servers::McpComposition>;
#[cfg(not(unix))]
pub(super) type McpParts = Option<std::convert::Infallible>;

pub(super) enum StartupWarmUp {
    #[cfg(unix)]
    Fixed(AgentWarmUp),
    #[cfg(unix)]
    Current(Arc<CurrentAgentResolver>),
}

impl StartupWarmUp {
    #[cfg(unix)]
    pub(super) fn start(&self) {
        match self {
            Self::Fixed(warm_up) => warm_up.start(),
            Self::Current(resolver) => resolver.start_warm_up(),
        }
    }

    #[cfg(not(unix))]
    pub(super) fn start(&self) {}

    #[cfg(unix)]
    pub(super) fn may_hold_resources(&self) -> bool {
        match self {
            Self::Fixed(warm_up) => warm_up.may_hold_resources(),
            Self::Current(resolver) => resolver.warm_up_may_hold_resources(),
        }
    }
}

pub(super) async fn product_state(
    config: &Environment,
    uptime: Arc<dyn ServerClock>,
    bundle: Option<&Path>,
    leader: &super::leader::Leader,
    before_open: Option<Arc<dyn crate::conversation::application::OpenPreparation>>,
) -> Result<LocalProduct, RunError> {
    let directory = config
        .auth_directory
        .as_ref()
        .ok_or_else(|| RunError::Authentication("set NESSA_DATA_DIR or HOME".into()))?;
    let mut settings = if bundle.is_some() {
        super::runtime_config::RuntimeConfig::load_for_desktop(directory).await?
    } else {
        super::runtime_config::RuntimeConfig::load(directory)?
    };
    if let Some(bundle) = bundle {
        super::desktop::configure(
            &mut settings,
            bundle,
            directory
                .parent()
                .ok_or_else(|| setup_error("invalid data root"))?,
        )?;
    }
    let telemetry = super::telemetry::start(
        &settings.telemetry,
        &super::catalog::namespace(directory)?.join("logs"),
    )?;
    let catalog_service = super::catalog::start(directory)?;
    leader.scheduler().spawn(
        "catalog_override",
        Box::pin(nessa_catalog::application::keep_current(
            catalog_service.clone(),
            nessa_catalog::application::OVERRIDE_POLL,
        )),
    );
    let host_environment = super::host_environment::start(bundle);
    let gateway_catalog = nessa_gateway_machines::agents::application::GatewayCatalog::start(
        Arc::new(catalog_service.catalog().clone()),
    );
    #[cfg(unix)]
    let host_launch =
        super::host_adapter::HostLaunch::start(&gateway_catalog, host_environment.clone());
    let policy = Arc::new(
        CedarPolicyEvaluator::new()
            .map_err(setup_error)?
            .with_unavailable_probe(Arc::new(|| {
                nessa_eval_control::flag(nessa_eval_control::Flag::PolicyUnavailable)
            })),
    );
    let owner_phone_policy = Arc::new(
        nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
            .map_err(setup_error)?,
    );
    let file = super::credential_registry::open(
        directory,
        settings.registry,
        policy.clone(),
        super::credential_registry::RegistryOpenContext::GatewayStartup,
        &leader.registry_source(),
    )?;
    let store = Arc::new(SignInStore::new(Arc::clone(&file)));
    let app_store = Arc::new(AppStore::new(Arc::clone(&file)));
    let device_store = Arc::new(DeviceStore::new(Arc::clone(&file)));
    let group_store = Arc::new(GroupStore::new(Arc::clone(&file)));
    let people_store = Arc::new(PeopleStore::new(Arc::clone(&file)));
    let org_registry = Arc::new(OrganizationStore::new(Arc::clone(&file)));
    let org_offers: Arc<dyn nessa_auth::application::org_offers::OrgOffers> = org_registry.clone();
    let identity = match store.identity() {
        Ok(identity) => identity,
        Err(LocalStoreError::NotInitialized) if config.hosted_identity().is_some() => {
            let gateway_id = Uuid::new_v4().to_string();
            let organization_id = Uuid::new_v4().to_string();
            tracing::info!(
                gateway_id = %gateway_id,
                organization_id = %organization_id,
                "initializing hosted credential registry without local credentials",
            );
            store
                .bootstrap_hosted(HostedBootstrapRequest {
                    gateway_id,
                    organization: OrganizationInputDto {
                        id: organization_id,
                    },
                })
                .map_err(|error| RunError::registry(error, None))?
        }
        Err(LocalStoreError::NotInitialized) => {
            return Err(RunError::Authentication(
                "initialize local access with `nessa auth init --local --owner-token-file <new-path>`"
                    .into(),
            ));
        }
        Err(error) => return Err(RunError::registry(error, None)),
    };
    if identity.organization_ids.len() != 1 {
        return Err(RunError::Authentication(
            "local gateway requires exactly one personal organization".into(),
        ));
    }
    let record_origin = RecordId::new(identity.gateway_id.clone())
        .map_err(|error| RunError::Authentication(format!("invalid record origin: {error:?}")))?;
    let gateway = ResourceId::new(identity.gateway_id.clone()).map_err(setup_error)?;
    let audience = AudienceId::new(identity.gateway_id).map_err(setup_error)?;
    let organization =
        OrganizationId::new(identity.organization_ids[0].clone()).map_err(setup_error)?;
    let namespace = directory
        .parent()
        .ok_or_else(|| setup_error("invalid data root"))?;
    if let Some(live) = accepted_restore_live(namespace) {
        bind_restored_catalogue_owner(
            &store,
            namespace,
            &live,
            config.hosted_identity().is_some(),
            super::artifacts::records(leader)
                .filter(|_| leader.is_local())
                .as_ref(),
        )?;
    }
    let vault = super::vault::compose(namespace);
    #[cfg(unix)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    #[cfg(unix)]
    let (workspace_service, cloud_boxes_service, cloud_aws_service, boat_account) = {
        let boat_app = boat_app();
        let boat_oauth: Option<Arc<dyn BoatAuthorization>> = BoatOAuthHttps::new(boat_app.clone())
            .map(|oauth| Arc::new(oauth) as Arc<dyn BoatAuthorization>);
        let vault_settings: Arc<dyn Settings> = Arc::new(VaultSettings(vault.vault.clone()));
        let boat_settings: Arc<dyn Settings> = match &boat_oauth {
            Some(oauth) => Arc::new(RenewedBoatSettings::new(vault_settings, oauth.clone())),
            None => vault_settings,
        };
        let retired: Arc<dyn workspace_sdk::ports::IRetiredKeys> =
            Arc::new(nessa_machine_keys::SqlRetiredKeys::new(
                leader
                    .sql(&super::leader::MACHINE_KEYS)
                    .ok_or_else(|| setup_error("the record of machine keys is not open"))?
                    .store,
            ));
        let boat_provider = Arc::new(BoatProvider {
            api_base: boat_app.api_base(),
            image: boat_image(),
            retired: retired.clone(),
        });
        let agent37_settings = Arc::new(Agent37VaultSettings(vault.vault.clone()));
        let agent37_provider = Arc::new(Agent37Provider {
            endpoints: None,
            retired: retired.clone(),
        });
        let test_boxes = test_boxes()?;
        let timing = BoxTiming {
            machine_stops_after: test_boxes.as_ref().map_or(
                BoxTiming::default().machine_stops_after,
                TestBoxes::machine_stops_after,
            ),
            ..BoxTiming::default()
        };
        let box_host = cloud_box_host();
        let aws_releases: Arc<dyn BoxReleases> = match &box_host {
            Some(host) => Arc::new(host.clone()),
            None => Arc::new(GitHubBoxReleases::default()),
        };
        let (box_settings, box_machines, box_releases): (
            Arc<dyn Settings>,
            Arc<dyn BoxCloud>,
            Arc<dyn BoxReleases>,
        ) = match box_host {
            Some(host) => (
                if std::env::var_os("NESSA_BOAT_APP").is_some() {
                    boat_settings.clone()
                } else {
                    Arc::new(LocalBoxSettings)
                },
                Arc::new(LocalBoxCloud::new(host.clone(), retired)),
                Arc::new(host),
            ),
            None => (
                boat_settings.clone(),
                boat_provider.clone(),
                match test_boxes {
                    Some(boxes) => Arc::new(boxes),
                    None => aws_releases.clone(),
                },
            ),
        };
        let audit = Arc::new(FileCloudBoxAudit::new(namespace.join("cloud-boxes-audit")));
        let workspaces = Arc::new(
            Workspaces::new(box_settings.clone(), box_machines.clone(), audit.clone())
                .with_image(boat_image())
                .with_cloud(
                    Cloud::Agent37,
                    agent37_settings.clone(),
                    agent37_provider.clone(),
                    Arc::new(FileCloudChoice(namespace.join("workspace-cloud"))),
                )
                .with_agent37_enrollment(Arc::new(SdkAgent37Enrollment {
                    template: agent37_template(),
                })),
        );
        let workspaces = match boat_oauth {
            Some(oauth) => {
                let sign_in = Arc::new(BoatSignIn::new(
                    oauth,
                    Arc::new(LoopbackCallbacks(BOAT)),
                    (*workspaces).clone(),
                ));
                Arc::new((*workspaces).clone().with_boat_sign_in(sign_in))
            }
            None => workspaces,
        };
        let cloud_aws = (config.hosted_identity().is_none()
            && config.served_origin()
                == nessa_browser_sessions::served_origin::ServedOrigin::Loopback)
            .then(|| super::cloud_aws::compose(aws_releases, namespace.join("aws-setup-audit")))
            .flatten();
        let cloud_boxes = Arc::new(
            CloudBoxes::new(
                vec![
                    CloudBoxBackend {
                        cloud: Cloud::Boat,
                        settings: box_settings,
                        machines: box_machines,
                    },
                    CloudBoxBackend {
                        cloud: Cloud::Agent37,
                        settings: agent37_settings,
                        machines: agent37_provider,
                    },
                ],
                Arc::new(FileCloudBoxStore::new(namespace.join("cloud-box-records"))),
                Arc::new(HelperBoxSetup::new(box_releases)),
                Arc::new(
                    nessa_gateway_machines::cloud_boxes::infrastructure::WebSocketGatewayProbe,
                ),
                audit,
            )
            .with_timing(timing),
        );
        leader.scheduler().spawn(
            "cloud_box_sweep",
            Box::pin(cloud_boxes.clone().sweep_from_time_to_time()),
        );
        let boat_account = super::compute::BoatAccount {
            settings: boat_settings,
            api: boat_app.api_base(),
        };
        (workspaces, cloud_boxes, cloud_aws, boat_account)
    };
    let away_keys = super::away_keys::compose(namespace, &vault.vault)?;
    let named_secrets = super::named_secrets::compose(namespace, &vault.vault)?;
    #[cfg(unix)]
    let aways = match config.hosted_identity() {
        None => Some(super::away::compose(
            namespace,
            cloud_boxes_service.clone(),
            away_keys.keys.clone(),
            settings.subagents.limits(),
        )?),
        Some(_) => None,
    };
    let inventory =
        Arc::new(CommittedInventory::open(namespace, Arc::new(SystemClock)).map_err(setup_error)?);
    let receivers = if settings.agents.is_some() || settings.native.is_some() {
        Some(receiver_access(
            namespace,
            &device_store,
            &nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::receiver_profile_digest(
                &CedarPolicyEvaluator::profile_digest(),
                &CedarConversationAccessPolicy::profile_sources(),
            ),
        )?)
    } else {
        None
    };
    if settings.agents.is_none() {
        let path = prepare_access_grants_path(namespace)?;
        let links = nessa_conversation_stores::infrastructure::LocalPersonLinks::open(
            &path,
            device_store.clone(),
            Arc::new(SystemClock),
        )
        .map_err(|cause| RunError::opening(crate::core::Dataset::AccessGrants, &path, cause))?;
        device_store.bind_person_links(links).map_err(|error| {
            RunError::Authentication(format!("person attribution reconciliation: {error:?}"))
        })?;
    }
    let org_relay = nessa_conversation_stores::infrastructure::OrgRelayWatch::new();
    let phone_alerts: Arc<dyn PhoneAlerts> =
        Arc::new(FilePhoneAlerts::open(namespace, Arc::new(SystemClock)));
    let native = match (&settings.native, &receivers) {
        (Some(native), Some(receivers)) => {
            let (prepared, commands, peers) = super::native_pairing::prepare(
                native,
                super::native_pairing::NativeInputs {
                    namespace: namespace.to_path_buf(),
                    devices: device_store.clone(),
                    registry: store.clone(),
                    policy: policy.clone(),
                    receivers: receivers.clone(),
                    phone_alerts: phone_alerts.clone(),
                    clock: Arc::new(SystemClock),
                    deadline_clock: uptime.clone(),
                    gateway: Resource::new(organization.clone(), gateway.clone()),
                    audience: audience.clone(),
                    org_relay: Some(org_relay.clone()
                        as Arc<dyn nessa_auth::application::org_relay::OrgRelayCredential>),
                },
            )
            .await?;
            prepared.bind_fence_capture(inventory.clone() as Arc<dyn FenceCapture>);
            Some((prepared, commands, peers))
        }
        _ => None,
    };
    let guest_roster = Arc::new(nessa_auth::adapters::guest_roster::GuestRoster::new(
        organization.clone(),
        live_closure(&file),
        Arc::new(SystemClock),
    ));
    let visitor_closures = Arc::new(nessa_enterprise::link::visitor::VisitorGroupClosures::new(
        guest_roster.clone(),
    ));
    let closures: Arc<dyn nessa_auth::application::group_admin::GroupClosureReader> =
        visitor_closures.clone();
    let guest_calls: Arc<dyn nessa_auth::application::session::GuestCallPolicy> = Arc::new(
        nessa_auth_adapters::cedar::guest_call::CedarGuestCallPolicy::new()
            .map_err(|_| RunError::Agent("the guest call policy did not load".into()))?,
    );
    let link_uses: Arc<dyn nessa_auth::application::org_link::LinkUsePolicy> = Arc::new(
        nessa_auth_adapters::cedar::guest_bridge::CedarLinkUsePolicy::new()
            .map_err(|_| RunError::Agent("the link use policy did not load".into()))?,
    );
    let session_journal: Arc<dyn nessa_auth::application::session::SessionJournal> = Arc::new(
        nessa_conversation_stores::infrastructure::DurableSessionJournal::new(
            conversation_root(namespace).join("audit").join("sessions"),
            Arc::new(SystemClock),
        )
        .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let guest_routes = native.as_ref().map(|(prepared, _, _)| {
        Arc::new(nessa_gateway::product::GuestRoutes {
            roster: guest_roster.clone(),
            this_gateway: prepared.gateway_key(),
            organization: organization.clone(),
            calls: guest_calls.clone(),
        })
    });
    let guest_bridges = native.as_ref().map(|(prepared, _, _)| {
        Arc::new(crate::guest_bridge::application::GuestBridges::new(
            prepared.guest_key().device_key(),
            nessa_auth_pairing::adapters::org_statement::open,
            Arc::new(SystemClock),
            Arc::new(crate::guest_bridge::infrastructure::RelayGuestDialer::new(
                prepared.guest_key(),
                uptime.clone(),
            )),
            link_uses.clone(),
        ))
    });
    #[cfg(unix)]
    let tunnel = match (&settings.native, &native) {
        (Some(config), Some(_)) => config
            .tunnel
            .as_ref()
            .map(|tunnel| super::tunnel::prepare(namespace, tunnel)),
        _ => None,
    };
    #[cfg(unix)]
    if tunnel
        .as_ref()
        .and_then(super::tunnel::PreparedTunnel::setting)
        .is_none()
    {
        super::tunnel::release_kept_on(namespace, leader.scheduler().as_ref());
    }
    let credential_namespace = CredentialNamespace::new(
        config.stage.as_str().to_owned(),
        config.instance().map(str::to_owned),
    )
    .map_err(setup_error)?;
    let lent_keys = Arc::new(
        nessa_gateway_machines::away_keys::infrastructure::LentAgentCredentials::new(Arc::new(
            LocalAgentCredentials::from_environment(credential_namespace.clone()),
        )),
    );
    let launched_credentials =
        Arc::new(crate::agents::infrastructure::LaunchedAgentCredentials::new(lent_keys.clone()));
    let agent_credentials: Arc<dyn AgentCredentialSource> = launched_credentials.clone();
    let packaged_agents = bundle.is_some();
    let limits = settings.limits()?;
    let share_rows = Arc::new(nessa_conversation_stores::infrastructure::LateShareRows::default());
    let deployment_secrets =
        super::stores::secrets::DeploymentSecrets::compose(config, leader).await?;
    let ledger = super::egress::ledger_routes(config);
    let github_app = super::github_app::TeamGithubApp::compose(deployment_secrets.as_ref());
    let sandboxes = super::sandboxes::LeaderSandboxes::compose(
        config,
        leader,
        organization.clone(),
        deployment_secrets.as_ref(),
        ledger.as_ref().map(|ledger| ledger.revocations.clone()),
        github_app.as_ref(),
        telemetry.clone(),
    )?;
    #[cfg(unix)]
    let local_team = match &settings.agents {
        Some(agents) => super::local_team::LocalTeamTurns::compose(
            config,
            namespace,
            &agents.workspace,
            deployment_secrets.as_ref(),
            ledger.as_ref().map(|ledger| ledger.revocations.clone()),
            leader.scheduler().as_ref(),
        )?,
        None => None,
    };
    #[cfg(unix)]
    let team_egress = sandboxes.is_some() || local_team.is_some();
    #[cfg(not(unix))]
    let team_egress = sandboxes.is_some();
    let access_policy: Arc<dyn ConversationAccessPolicyEvaluator> = Arc::new(
        CedarConversationAccessPolicy::new()
            .map_err(RunError::Agent)?
            .with_groups(closures.clone())
            .with_apps(app_store.clone())
            .with_shares(share_rows.clone())
            .with_billings(Arc::new(LaunchBillings {
                credentials: launched_credentials.clone(),
                team_egress,
            })),
    );
    let voice = super::voice::compose(namespace, vault.vault.clone());
    let simulators = super::simulators::compose(namespace, host_environment.clone());
    let compute = super::compute::compose(
        namespace,
        &vault.vault,
        host_environment.clone(),
        #[cfg(unix)]
        boat_account,
    );
    let nessa_cloud = super::nessa_cloud::compose(super::nessa_cloud::Inputs {
        namespace,
        vault: vault.vault.clone(),
        audience: audience.clone(),
        gateway_resource: Resource::new(organization.clone(), gateway.clone()),
        access: store.clone(),
        policy: policy.clone(),
        native: native.as_ref().map(|(prepared, _, _)| prepared),
        copies_store: leader
            .sql(&super::leader::CLOUD_COPIES)
            .map(|opened| opened.store),
        scheduler: leader.scheduler().as_ref(),
    });
    let remote_gateways = super::remote_gateways::compose(namespace, vault.vault.clone());
    let apps = super::installed_apps::compose(namespace);
    let record_tools = super::record_tools::RecordTools::new();
    let lent_tools = super::lent_tools::LentToolsServer::new();
    let lending_policy: Arc<dyn nessa_app_package::LentToolPolicyEvaluator> =
        Arc::new(nessa_app_package::CedarLentToolPolicy::new().map_err(RunError::Agent)?);
    let machine_tools = super::machine_tools::MachineTools::new(compute.clone());
    let secret_tools = super::secret_tools::SecretTools::new(named_secrets.clone());
    let workflow_tools = nessa_gateway_work::workflows::WorkflowTools::new();
    nessa_gateway_work::github::remove_plaintext_sign_in(namespace.join("github"))
        .await
        .map_err(|_| RunError::Agent("the plaintext GitHub sign-in could not be removed".into()))?;
    #[cfg(unix)]
    let github = match &settings.agents {
        Some(_) => super::github::compose(namespace, config, vault.vault.clone()).await,
        None => None,
    };
    #[cfg(unix)]
    let issue_source = github.as_ref().map(|github| {
        super::issues::GithubRepoNames::new(github.connections.clone())
            as Arc<dyn nessa_issues::application::GithubRepos>
    });
    #[cfg(unix)]
    let linked_work = github.as_ref().map(|github| {
        super::issue_linked_work::GithubLinkedWork::new(github.connections.clone())
            as Arc<dyn nessa_issues::application::LinkedWorkSource>
    });
    #[cfg(unix)]
    let github_provider_for = github_provider(
        namespace,
        github.as_ref().map(|github| github.connections.clone()),
    );
    #[cfg(not(unix))]
    let github_provider_for = None;
    #[cfg(not(unix))]
    let issue_source = None;
    #[cfg(not(unix))]
    let linked_work = None;
    let issues = super::issues::compose(
        namespace,
        issue_source,
        github_provider_for,
        linked_work,
        closures.clone(),
        share_rows.clone(),
        leader.scheduler().as_ref(),
    );
    if let (Some(cloud), Some(composed_issues)) = (nessa_cloud.as_ref(), issues.as_ref()) {
        cloud
            .webhooks
            .set_target_resolver(Arc::new(super::issues::IssueWebhookTargetResolver(
                composed_issues.store.clone(),
            )));
    }
    let issue_work = match &issues {
        Some(issues) => WorkStore::Open(issues.store.clone()),
        None => WorkStore::NotOpened,
    };
    let profiles = super::profiles::compose(
        leader,
        Arc::downgrade(
            &(group_store.clone() as Arc<dyn nessa_auth::application::group_admin::GroupAdmin>),
        ),
        Arc::new(super::catalog::CatalogTurnPrices::new(
            super::catalog::namespace(directory)?,
            &catalog_service,
        )),
        Arc::new(super::team_models::KeyedTeamModels::compose(
            super::team_models::Inputs {
                catalog: catalog_service.catalog().clone(),
                secrets: deployment_secrets.as_ref(),
                agents: settings.agents.as_ref(),
                namespace: super::catalog::namespace(directory)?,
                clock: Arc::new(SystemClock),
            },
        )),
    )?;
    #[cfg(unix)]
    let mut moving_chats = None;
    let mut creation_counts: Option<
        Arc<dyn nessa_gateway::conversation::application::ConversationCreations>,
    > = None;
    let agent_accounts = match (&settings.agents, &receivers) {
        (Some(_), Some(_)) => Some(agent_accounts(
            directory,
            credential_namespace.clone(),
            gateway_catalog.reader().clone(),
            #[cfg(unix)]
            host_launch.clone(),
        )?),
        _ => None,
    };
    let admin = Arc::new(LocalAdmin {
        store: store.clone(),
        inventory: Some(inventory.clone()),
    });
    let apps = apps.map(|apps| {
        Arc::new(
            apps.with_credentials(Arc::new(super::app_credentials::LocalAppCredentials {
                apps: app_store.clone(),
                store: store.clone(),
                admin: admin.clone(),
                policy: policy.clone(),
            })),
        )
    });
    let apps_by_principal = apps.as_ref().map(|apps| {
        Arc::new(super::record_tools::AppsByPrincipal {
            apps: apps.clone(),
            store: app_store.clone(),
            organization: organization.clone(),
            audience: audience.clone(),
        })
    });
    let (
        conversations,
        built_agents,
        agent_probe,
        warm_ups,
        mcp,
        (conversation_work, channel_work),
    ) = match (&settings.agents, receivers.clone()) {
        (Some(agents), Some(receivers)) => {
            #[cfg(unix)]
            let doc_person_keys = match &deployment_secrets {
                Some(secrets) => Some(secrets.doc_person_keys().await?),
                None => None,
            };
            let pages = nessa_cloud.as_ref().map(|cloud| ConversationPagesSettings {
                accounts: cloud.accounts.clone(),
                account_key: Some(cloud.account_key.parts.keeper.clone()),
                pages_url: cloud.pages_url.clone(),
                approvers: Approvers {
                    audience: audience.clone(),
                    gateway: nessa_auth::domain::Resource::new(
                        organization.clone(),
                        gateway.clone(),
                    ),
                    access: Arc::new(AdmissionAccess(store.clone())),
                    policy: policy.clone(),
                    clock: Arc::new(SystemClock),
                },
                builders_store: leader
                    .sql(&super::leader::PAGE_BUILDERS)
                    .map(|opened| opened.store),
                #[cfg(unix)]
                shared_account: Some(cloud.account_key.clone()),
            });
            let mut built = conversations(
                agents,
                directory,
                leader,
                receivers,
                agent_credentials.clone(),
                packaged_agents,
                ConversationSettings {
                    catalog_service: catalog_service.clone(),
                    gateway_catalog: gateway_catalog.clone(),
                    host_environment: host_environment.clone(),
                    #[cfg(unix)]
                    host: host_launch.clone(),
                    record_origin: record_origin.clone(),
                    stop_children_on_parent_stop: settings.subagents.stop_children_on_parent_stop,
                    live_threads: settings.subagents.live_threads(),
                    #[cfg(unix)]
                    other_machines: aways.as_ref().map(super::away::Away::other_machines),
                    #[cfg(unix)]
                    working_copies: aways.as_ref().map(super::away::Away::working_copies),
                    #[cfg(unix)]
                    moved_chats: aways.as_ref().map(|away| away.moved.clone() as _),
                    #[cfg(unix)]
                    far_folders: aways.as_ref().map(super::away::Away::far_folders),
                    #[cfg(unix)]
                    home_boxes: Some(
                        nessa_gateway_machines::cloud_boxes::infrastructure::held_cloud_boxes(
                            &cloud_boxes_service,
                        ),
                    ),
                    read_work_budget: limits.read_work_budget(),
                    live_conversations: limits.live_conversations(),
                    agent_idle: limits.agent_idle(),
                    access_policy: access_policy.clone(),
                    share_rows: share_rows.clone(),
                    registry: store.clone(),
                    fence: Arc::new(nessa_auth::adapters::guest_roster::GuestFence {
                        roster: guest_roster.clone(),
                        registry: store.clone(),
                    }),
                    org_relay: org_relay.clone(),
                    #[cfg(unix)]
                    github: github.as_ref().map(|github| github.connections.clone()),
                    telemetry: telemetry.clone(),
                    issues: issues.clone(),
                    record_tools: record_tools.clone(),
                    lent_tools: lent_tools.clone(),
                    machine_tools: machine_tools.clone(),
                    secret_tools: secret_tools.clone(),
                    thread_machine: config.thread_machine(),
                    workflow_tools: workflow_tools.clone(),
                    sandboxes: sandboxes.clone(),
                    #[cfg(unix)]
                    local_team: local_team.clone(),
                    agent_accounts: agent_accounts
                        .clone()
                        .expect("opened for a gateway that composes agents"),
                    before_open,
                    fence_capture: inventory.clone() as Arc<dyn FenceCapture>,
                    credential_devices: device_store.clone(),
                    group_closure: closures.clone(),
                    app_reaches: app_store.clone(),
                    team_profiles: profiles.team.clone(),
                    principal_admission: Arc::new(super::app_credentials::AppUsageAdmission {
                        apps: app_store.clone(),
                        policy: policy.clone(),
                    }),
                    voice_lease_authority: voice.as_ref().map(|voice| {
                        voice.calls.clone()
                            as Arc<dyn crate::conversation::application::VoiceLeaseAuthority>
                    }),
                    apps_by_principal: apps_by_principal.clone(),
                    #[cfg(unix)]
                    lending_policy: lending_policy.clone(),
                    #[cfg(unix)]
                    people: people_store.clone(),
                    #[cfg(unix)]
                    doc_person_keys,
                    pages,
                },
            )
            .await?;
            let links = built
                .metadata
                .bind_person_link_source(device_store.clone(), Arc::new(SystemClock))
                .map_err(|error| {
                    RunError::Authentication(format!("person attribution store: {error}"))
                })?;
            device_store.bind_person_links(links).map_err(|error| {
                RunError::Authentication(format!("person attribution reconciliation: {error:?}"))
            })?;
            #[cfg(unix)]
            nessa_gateway_machines::cloud_boxes::infrastructure::bind_channel_box_homes(
                built.channels.clone(),
                &cloud_boxes_service,
            );
            #[cfg(unix)]
            if let Some(away) = &aways {
                let moving = away.serve(super::away::ServedChats {
                    service: built.service.clone(),
                    saved: built.metadata.clone(),
                    histories: built.histories.clone(),
                    issues: issues.as_ref().map(|issues| issues.store.clone() as _),
                    organization: organization.clone(),
                    gateway: gateway.clone(),
                });
                let scheduler = leader.scheduler();
                let threads = away.threads.clone();
                scheduler.spawn("away_threads", Box::pin(threads.keep_looking()));
                let own = away.own.clone();
                scheduler.spawn(
                    "own_copies",
                    Box::pin(own.keep_looking(super::away::LONGEST_LOOK)),
                );
                let moves = moving.moves.clone();
                scheduler.spawn(
                    "moved_chats",
                    Box::pin(moves.keep_looking(moving.copies.clone())),
                );
                let folders = moving.folders.clone();
                scheduler.spawn("linked_folders", Box::pin(folders.keep_serving()));
                moving_chats = Some(moving);
            }
            if let Some(guests) = &guest_routes {
                leader.scheduler().spawn(
                    "follow_guests",
                    Box::pin(nessa_gateway::product::follow_guests(
                        guests.clone(),
                        built.service.clone(),
                        Arc::new(SystemClock),
                    )),
                );
            }
            creation_counts = Some(built.metadata.clone());
            let owner_work = (
                WorkStore::Open(built.metadata.clone()),
                WorkStore::Open(built.channels.clone()),
            );
            (
                Some((
                    built.service,
                    built.artifacts,
                    built.attachments,
                    built.receivers,
                    built.metadata,
                    built.share_grants,
                    built.record_reader,
                    built.catalogue_reader,
                    built.resource_route,
                    built.mcp_server_settings,
                    built.mcp_authorization,
                    built.record_watches,
                    built.catalogue_watches,
                    built.permission_memory,
                    built.cloud,
                )),
                Some(built.gateway_agents),
                (built.agent_probe, built.standard_sign_ins),
                built.warm_ups,
                built.mcp.take(),
                owner_work,
            )
        }
        _ => (
            None,
            None,
            (
                Arc::new(LocalAgentProbe::from_environment(
                    HashMap::new(),
                    agent_credentials.clone(),
                )) as Arc<dyn AgentProbe>,
                None,
            ),
            Vec::new(),
            None,
            (WorkStore::NotOpened, WorkStore::NotOpened),
        ),
    };
    let group_resources = OwnerWorkStores {
        conversations: conversation_work,
        channels: channel_work,
        issues: issue_work,
        profiles: profiles.work.clone(),
        artifacts: super::artifacts::owned_work(leader),
    };
    inventory.capture().await.map_err(|error| {
        setup_error(format!(
            "the deletion inventory could not be reconciled at startup: {error:?}"
        ))
    })?;
    let webhooks = super::webhooks::prepare(
        &settings,
        directory,
        store.clone(),
        admin.clone(),
        Arc::new(SystemClock),
    )
    .await?;
    let caller_kinds = super::machines_area::caller_kinds(store.clone());
    let groups = group_store.clone();
    let people = people_store.clone();
    let group_admission = store.clone();
    let catalogue_owner = store
        .catalogue_owner()
        .ok()
        .and_then(|(organization, principal)| {
            Some(nessa_auth::domain::Owner::person(
                OrganizationId::new(organization).ok()?,
                nessa_auth::domain::PrincipalId::new(principal).ok()?,
            ))
        });
    let hosted = config
        .hosted_identity()
        .map(|settings| {
            super::identity::HostedSignIn::compose(
                settings,
                audience.as_str(),
                store.clone(),
                people_store.clone(),
                Arc::new(SystemClock),
                leader.epoch().get(),
            )
        })
        .transpose()
        .map_err(setup_error)?;
    let verifier: Arc<dyn nessa_auth::application::ports::CredentialVerifier> = match &hosted {
        Some(hosted) => hosted.verifier.clone(),
        None => store.clone(),
    };
    let agents = built_agents.unwrap_or_else(|| super::shown_agents::GatewayAgents {
        shown: nessa_gateway_machines::agent_programs::ShownAgents {
            #[cfg(unix)]
            runtimes: nessa_gateway_machines::agents::application::SharedHostRuntimes(
                host_launch.runtimes().clone(),
            ),
            gateway_catalog: gateway_catalog.clone(),
            ..Default::default()
        },
        readiness: Arc::new(
            nessa_gateway_machines::agents::application::AgentReadinessCache::new(agent_probe.0),
        ),
    });
    let mut product = ProductRouteState::new(
        gateway,
        organization.clone(),
        audience,
        ProductDependencies {
            verifier,
            owner_phone_purpose: device_store.clone(),
            owner_phone_policy,
            owner_phone_receivers: receivers.as_ref().map(|authority| {
                authority.clone()
                    as Arc<dyn crate::conversation::application::OwnerPhoneReceiverAuthority>
            }),
            access: Arc::new(AdmissionAccess(store.clone())),
            clock: Arc::new(SystemClock),
            policy,
            uptime_clock: uptime,
            agents: agents.served(),
        },
    )
    .with_build_version(crate::env::VERSION)
    .with_windows(admin.clone())
    .with_admin(admin)
    .with_groups(groups, group_admission)
    .with_people(people)
    .with_fence_capture(inventory)
    .with_settings(settings.session()?)
    .with_limits(limits)
    .with_runs(Runs::new(telemetry.clone()))
    .with_browser_sessions(Arc::new({
        let journal = leader
            .sql(&super::leader::BROWSER_SESSIONS)
            .ok_or_else(|| RunError::Authentication("set NESSA_DATA_DIR or HOME".into()))?;
        PersistentSessions::open(journal.store, SystemClock.unix_seconds())
            .map_err(|cause| super::browser_sessions::not_opened(&journal.place, cause))?
    }));
    product = product.with_store_incarnation(leader.store_incarnation());
    if let Some(owner) = catalogue_owner {
        product = product.with_catalogue_owner(owner);
    }
    product = product.with_served_origin(config.served_origin());
    if let Some(hosted) = &hosted {
        hosted
            .seed_first_admin(SystemClock.unix_seconds())
            .await
            .map_err(setup_error)?;
        product = product.with_hosted_sign_in(hosted.descriptor.clone());
    }
    product = product.with_session_journal(session_journal.clone());
    let mut budgets = None;
    let mut worked_on = None;
    if let Some(ledger) = ledger {
        budgets = Some(ledger.budgets.clone());
        if let (Some(issues), Some(conversations)) = (&issues, creation_counts) {
            worked_on = Some(nessa_gateway_machines::WorkedOn {
                usage: ledger.usage.clone(),
                issues: issues.store.clone(),
                conversations,
            });
        }
        ledger.reconcile(
            leader.scheduler().as_ref(),
            organization.as_str().to_owned(),
        );
    }
    let model_keys =
        super::egress::model_keys(profiles.accounts.clone(), deployment_secrets.as_ref());
    let spending = super::machines_area::model_spending(&product, budgets, worked_on, model_keys);
    product = product.with_areas(spending);
    let standard_changes = agent_probe.1.as_ref().map(|sign_ins| sign_ins.changes());
    let standard_sign_ins = agent_probe.1;
    let mut enablements = None;
    #[cfg(unix)]
    {
        agents.readiness.follow(
            Some(gateway_catalog.clone()),
            std::iter::once(host_launch.runtimes().changes()).chain(standard_changes),
        );
    }
    #[cfg(not(unix))]
    agents
        .readiness
        .follow(Some(gateway_catalog.clone()), standard_changes);
    if let Some(guests) = guest_routes {
        product = product.with_guests(guests);
    }
    if let Some(bridges) = guest_bridges {
        product = product.with_guest_bridges(bridges);
    }
    if let Some(runtime) = &webhooks {
        product = product.with_admin(runtime.clone());
    }
    #[cfg(unix)]
    {
        product = product
            .with_areas(super::machines_area::cloud_boxes(cloud_boxes_service))
            .with_areas(super::machines_area::cloud_accounts(&workspace_service));
    }
    #[cfg(unix)]
    let (aws_desk, aws_sign_in) = cloud_aws_service.map(|aws| (aws.desk, aws.sign_in)).unzip();
    #[cfg(not(unix))]
    let (aws_desk, aws_sign_in) = (None, None);
    product = product.with_areas(super::machines_area::aws_setup(aws_desk, aws_sign_in));
    #[cfg(unix)]
    let github_live = github.as_ref().and_then(|github| github.live.clone());
    #[cfg(unix)]
    let github_answered = github
        .as_ref()
        .map(super::github::GithubComposition::answered);
    #[cfg(not(unix))]
    let (github_live, github_answered) = (None, None);
    #[cfg(unix)]
    if let Some(github) = github {
        product = product.with_github(github.connections);
    }
    product = product.with_areas(super::machines_area::rented_machines(compute.clone()));
    let feeds = product.feeds.clone();
    product = product.with_areas(SimulatorsArea { simulators, feeds }.routes());
    let away_key_routes = super::away_keys::routes(
        away_keys,
        lent_keys,
        agents.readiness.clone(),
        config.thread_machine(),
    );
    #[cfg(unix)]
    let alerts_by = nessa_cloud
        .as_ref()
        .map(|cloud| super::phone_alerts::ByAccount::from(&cloud.account_key));
    #[cfg(unix)]
    let mut handed_over = None;
    #[cfg(unix)]
    let handovers_area;
    #[cfg(unix)]
    {
        if let (Some(moving), Some(cloud)) = (&mut moving_chats, &nessa_cloud) {
            let handovers = moving.hands_over(&cloud.account_key);
            cloud
                .webhooks
                .tells_of_invitations(Arc::new(super::away::HearsOfInvitations(handovers.clone())));
            handed_over = Some(handovers.clone());
            leader
                .scheduler()
                .spawn("handed_chats", Box::pin(handovers.keep_looking()));
        }
        handovers_area = moving_chats
            .as_ref()
            .and_then(|moving| moving.handovers.clone());
        product = product.with_areas(super::away::routes(moving_chats));
    }
    product = product.with_areas(away_key_routes).with_areas(
        nessa_gateway_machines::NamedSecretsArea {
            secrets: named_secrets,
        }
        .routes(),
    );
    let nessa_cloud_hooks_admitter = nessa_cloud
        .as_ref()
        .map(|nc| (nc.admitter.clone(), nc.webhooks.clone()));
    let mut cloud = super::cloud_area::Cloud::default();
    let copied_artifacts = nessa_cloud
        .as_ref()
        .map(|cloud| (cloud.copied_artifacts.clone(), cloud.copies.clone()));
    if let Some(nessa_cloud) = nessa_cloud {
        cloud.connected = Some(ConnectedCloud {
            connections: nessa_cloud.connections,
            directory: nessa_cloud.directory,
            usage: nessa_cloud.usage,
        });
        cloud.webhooks = Some(nessa_cloud.webhooks);
        cloud.account_key = Some(nessa_cloud.account_key.parts.clone());
        cloud.copies = nessa_cloud.copies;
    }
    let kept_remotes = nessa_gateway_machines::KeptRemotesArea::new(remote_gateways);
    product = product.with_areas(kept_remotes.routes());
    if let Some(apps) = apps {
        product = product.with_apps(apps);
    }
    let helper = std::env::var_os("NESSA_TERMINAL_HELPER")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .map(|path| path.with_file_name("nessa-terminal-helper"))
        });
    let terminal_host = Arc::new(crate::terminal::SystemTerminalHost);
    let terminals = prepare_terminal_runtime(namespace, helper, &terminal_host);
    let mirrors = issues.as_ref().map(|issues| {
        (
            issues.store.clone() as Arc<dyn nessa_issues::application::MirrorStore>,
            issues.store.clone() as Arc<dyn nessa_issues::application::ProviderWriteJournal>,
        )
    });
    if let Some(probe) = issue_provider(namespace, mirrors) {
        product = product.with_provider_probe(probe);
    }
    if let Some(github) = issues.as_ref().and_then(|issues| issues.github.clone()) {
        product = product.with_github_provider(github);
    }
    if let Some(issues) = issues {
        product = product.with_issues(issues.service);
    }
    #[cfg(unix)]
    let restart = Arc::new(crate::core::self_restart::SelfRestart::default());
    #[cfg(not(unix))]
    let native_linking = None;
    #[cfg(unix)]
    let native_linking = {
        let config = ConfigJson::new(
            Arc::new(OsConfigFiles::new(super::runtime_config::config_path(
                namespace,
            ))),
            ConfigCheck {
                limit: super::runtime_config::MAX_CONFIG_BYTES,
                parses: Box::new(|bytes| {
                    super::runtime_config::RuntimeConfig::parse(bytes).is_ok()
                }),
            },
            Arc::new(RuntimeClock::new()),
        );
        let audit = nessa_device_pairing::infrastructure::DurableLinkingAudit::new(
            conversation_root(namespace)
                .join("audit")
                .join("native-linking"),
            Arc::new(SystemClock),
        );
        let linking = super::native_linking::ConfigLinking::new(
            Arc::new(config),
            Arc::new(audit),
            native.is_some(),
            restart.clone(),
        )
        .with_tunnel(
            nessa_device_pairing::tunnel::infrastructure::files::TunnelFiles::new(namespace),
            match &tunnel {
                Some(tunnel) => tunnel.running(),
                None => tokio::sync::watch::channel(None).1,
            },
        );
        if let Some(tunnel) = &tunnel {
            product = product.with_tunnel(tunnel.view());
        }
        Some(Arc::new(linking) as Arc<dyn nessa_device_pairing::application::NativeLinking>)
    };
    let devices = Arc::new(crate::devices::application::Devices::new(Arc::new(
        crate::devices::infrastructure::SystemMachine::new(namespace.to_path_buf()),
    )));
    product = product.with_areas(super::machines_area::this_computer(devices.clone()));
    let accounts = super::machines_area::agent_accounts(&product, agent_accounts.clone());
    product = product.with_areas(accounts);
    let organization_name = std::env::var("NESSA_ORGANIZATION_NAME")
        .ok()
        .filter(|name| !name.is_empty());
    let statement_signer: Arc<dyn nessa_auth_pairing::adapters::org_statement::StatementSigner> =
        match native.as_ref() {
            Some((prepared, _, _)) => prepared.statement_signer(),
            None => {
                super::native_pairing::restore_statement_signer(
                    namespace,
                    device_store.clone(),
                    store.clone(),
                    Arc::new(SystemClock),
                )
                .await?
            }
        };
    let registry_members: Vec<nessa_auth::domain::PrincipalId> =
        nessa_auth::application::org_publication::OrganizationRegistry::snapshot(
            org_registry.as_ref(),
            &organization,
        )
        .await
        .map_err(|error| {
            RunError::Agent(format!(
                "organization registry snapshot unavailable at startup: {error:?}"
            ))
        })?
        .people
        .into_iter()
        .map(|person| person.principal)
        .collect();
    let address = config.served_origin().address();
    let enterprise = super::enterprise_link::of_one(
        super::enterprise_link::OfOne {
            organization: &organization,
            organization_name: organization_name.as_deref(),
            key: statement_signer.public_key(),
            hosted: config.hosted_identity(),
            gateway: product.gateway.id().as_str(),
            origin: address.clone(),
            clock: product.clock.clone(),
            registry_members: &registry_members,
        },
        leader,
        config,
        statement_signer.clone(),
    )
    .await?;
    file.set_person_standings(Arc::new(
        nessa_enterprise::link::application::ViewCachePersonStandings::with_local_issuer(
            enterprise.link.cache().clone(),
            enterprise
                .link
                .own()
                .local_issuer
                .as_ref()
                .map(|issuer| issuer.as_str().to_owned()),
        ),
    ));
    if let Some(hosted) = &hosted {
        hosted.set_enterprise(Arc::new(
            nessa_enterprise::link::application::EnterpriseLinkSignIn::new(enterprise.link.clone()),
        ));
        if let Some(directory_sync) = enterprise.directory_sync {
            hosted.follow_enterprise(
                leader.scheduler().as_ref(),
                Arc::new(SystemClock),
                enterprise.enterprise_id.clone(),
                directory_sync,
                enterprise.link.clone(),
                enterprise.initial_directory_cursor.clone(),
            );
        }
    }
    leader.scheduler().spawn(
        "enterprise_view",
        Box::pin(nessa_enterprise::link::application::keep_fresh(
            enterprise.link.clone(),
            nessa_enterprise::link::application::LinkRegistry {
                registry: org_registry.clone(),
                revisions: store.clone(),
            },
            nessa_enterprise::domain::DEFAULT_MAX_AGE_MS,
        )),
    );
    let connector = Some(super::enterprise_link::served_connector(
        organization.clone(),
        statement_signer.clone(),
        product.clock.clone(),
    ));
    let enterprise_policy = Arc::new(CedarEnterprisePolicy::new().map_err(setup_error)?);
    let linked = Arc::new(nessa_enterprise::link::application::LinkedOrganization {
        link: enterprise.link.clone(),
        registry: org_registry.clone(),
        fence: store.clone(),
        codec: Some(Arc::new(
            nessa_enterprise::infrastructure::caller_proof::StandardWireCodec,
        )),
        connector,
        admin_relay: std::sync::RwLock::new(Some(enterprise.admin_relay)),
        policy: Some(enterprise_policy),
    });
    let visitor_offers = Arc::new(nessa_enterprise::link::visitor::OfferLedger::new());
    let visitor_policy: Arc<dyn nessa_enterprise::application::VisitorPolicyEvaluator> = Arc::new(
        nessa_enterprise::infrastructure::cedar::CedarVisitorPolicy::new().map_err(setup_error)?,
    );
    let offers = Arc::new(nessa_gateway_people::EnterpriseOffers::new(
        linked.clone(),
        visitor_offers.clone(),
        visitor_policy.clone(),
    ));
    let visitor_roster = Arc::new(nessa_enterprise::link::visitor::VisitorRoster::new(
        nessa_enterprise::link::visitor::VisitorRosterConfig {
            view_cache: enterprise.link.cache().clone(),
            offers: visitor_offers.clone(),
            policy: visitor_policy.clone(),
            journal: Some(session_journal),
            clock: product.clock.clone(),
            audience: product.audience.clone(),
            organization: organization.clone(),
            started_at_ms: product.clock.unix_milliseconds(),
        },
    ));
    visitor_closures.attach(visitor_roster.clone());
    let sweep_linked = linked.clone();
    leader.scheduler().spawn(
        "visitor_age_timer",
        Box::pin(nessa_enterprise::link::visitor::run_age_timer(
            visitor_roster.clone(),
            enterprise.link.cache().clone(),
            product.clock.clone(),
            move || {
                let linked = sweep_linked.clone();
                async move { nessa_enterprise::link::visitor::sharing_out_now(&linked).await }
            },
        )),
    );
    product = product.with_visitor(Arc::new(nessa_gateway::product::visitor::VisitorRuntime {
        roster: visitor_roster,
        offers: visitor_offers,
        policy: visitor_policy,
        calls: guest_calls,
        origin: address.map_or_else(String::new, |address| address.as_str().to_owned()),
        statement_signer,
        seats: Default::default(),
    }));
    let names = ViewCachePersonNames::new(linked.clone(), people_store.clone());
    product = product.with_people(Arc::new(names)).with_enterprise(linked);
    let mut attest = None;
    let prover = native
        .as_ref()
        .map(|(prepared, _, _)| prepared.gateway_prover());
    let native = match native {
        Some((prepared, commands, peers)) => {
            let shared_chats = Arc::new(crate::product::shared_chat::PeerCacheChats::new(
                peers.clone(),
                product.clock.clone(),
                product.uptime_clock.clone(),
            ));
            attest = Some(nessa_gateway_people::OrgAttest::new(
                Arc::new(nessa_gateway_people::SignerSeal(
                    prepared.statement_signer(),
                )),
                org_offers,
                Arc::new(
                    nessa_auth_adapters::offer_policy::cedar::CedarOfferPolicyEvaluator::new()
                        .map_err(setup_error)?,
                ),
                Arc::new(SystemClock),
                organization_name,
                std::env::var("NESSA_ORGANIZATION_RELAY")
                    .ok()
                    .filter(|relay| !relay.is_empty()),
            ));
            product = product
                .with_pairing(Arc::new(commands))
                .with_peers(peers)
                .with_shared_chats(shared_chats)
                .with_tunnel_secrets(prepared.tunnel_secrets())
                .with_served_relay(prepared.relay());
            #[cfg(unix)]
            let prepared = match tunnel {
                Some(tunnel) => prepared.with_tunnel(tunnel),
                None => prepared,
            };
            Some(prepared)
        }
        None => None,
    };
    product = product.with_phone_alerts(phone_alerts.clone());
    let linked = super::machines_area::linked_devices(&product, native_linking);
    product = product.with_areas(linked);
    let mut webhook_delivery = None;
    let mut record_reader = None;
    let mut catalogue_reader = None;
    if let Some((
        service,
        chat_artifacts,
        attachments,
        receivers,
        metadata,
        share_grants,
        reader,
        catalogue,
        resource_route,
        mcp_server_settings,
        mcp_authorization,
        record_watches,
        catalogue_watches,
        permission_memory,
        built_cloud,
    )) = conversations
    {
        let review_audit = DurableReviewNoticeAudit::new(
            directory.join("audit").join("review-notices"),
            Arc::new(SystemClock),
            Uuid::new_v4(),
        )
        .map_err(|error| RunError::Agent(format!("review-notice audit unavailable: {error:?}")))?;
        if webhooks.is_some() {
            webhook_delivery = Some(DeliveryDependencies {
                grants: metadata.clone(),
                conversations: metadata.clone(),
                source: reader.clone(),
                policy: access_policy.clone(),
                capacity: product.admission.record_reads().clone(),
                gateway: product.gateway.clone(),
                http: Arc::new(HttpsWebhook::new(Arc::new(SystemResolver::new()))),
            });
        }
        record_reader = Some(reader.clone());
        catalogue_reader = Some(catalogue.clone());
        let shared_service = Arc::new(service);
        if let Some(by_principal) = apps_by_principal {
            leader.scheduler().spawn(
                "companion_views",
                Box::pin(super::companion_views::keep_told(
                    by_principal.apps.changes(),
                    (*shared_service).clone(),
                )),
            );
            record_tools.attach((*shared_service).clone(), by_principal);
            machine_tools.attach((*shared_service).clone());
        }
        if let Some(((copied, copies), store)) =
            copied_artifacts.zip(chat_artifacts.artifact_store().cloned())
        {
            let changes = store.changes();
            copied.bind(
                store,
                organization.clone(),
                Arc::new(
                    nessa_gateway_cloud::nessa_cloud::copies::infrastructure::CopiedChats {
                        conversations: shared_service.as_ref().clone(),
                        people: product.accounts.people.clone(),
                        organization: organization.clone(),
                    },
                ),
            );
            if let Some(copies) = copies {
                leader.scheduler().spawn(
                    "cloud_copies_artifacts",
                    Box::pin(copies.follows_artifacts(changes)),
                );
            }
        }
        if let Some((ref admitter, ref hooks)) = nessa_cloud_hooks_admitter {
            admitter.set_conversations(shared_service.clone());
            let _ = hooks.list_hooks().await;
        }
        #[cfg(unix)]
        if let Some(hub) = built_cloud.documents {
            cloud.documents = Some(hub);
        }
        if let Some(composed) = built_cloud.pages {
            cloud.pages = Some(composed.pages);
            cloud.builders = composed.builders;
        }
        product = product
            .with_conversations(shared_service)
            .with_artifacts(chat_artifacts)
            .with_permission_rules(permission_memory)
            .with_passive_read(receivers, metadata, share_grants, access_policy)
            .with_review_notice_auditor(Arc::new(ReviewNoticeAuditor::new(
                Arc::new(review_audit),
                Arc::new(MonotonicReviewNoticeClock::new()),
            )))
            .with_change_watches(record_watches, catalogue_watches)
            .with_record_source(reader)
            .with_catalogue_source(catalogue)
            .with_attachments(attachments.0, attachments.1)
            .with_shown_agents(agents.served());
        enablements = Some(Arc::new(
            nessa_gateway_machines::agents::application::EnablementCommands::new(
                Arc::new(super::catalog::CatalogEnabler(catalog_service.clone())),
                Arc::new(
                    nessa_gateway_machines::agents::infrastructure::DurableEnablementAudit::new(
                        super::catalog::namespace(directory)?,
                        Arc::new(SystemClock),
                    )
                    .map_err(|_| setup_error("agent enablement audit could not be opened"))?,
                ),
            ),
        ));
        if let Some((tickets, audit)) = resource_route {
            product = product.with_resource_tickets(tickets, audit);
        }
        if let Some(service) = product.conversation.service.clone() {
            let clock = product.clock.clone();
            let following = offers
                .clone()
                .restore_and_follow(service, organization.clone(), clock);
            let following = Box::pin(following.await);
            leader
                .scheduler()
                .spawn("enterprise_offer_reconcile", following);
        }
        if let Some(settings) = mcp_server_settings {
            product = product.with_mcp_server_settings(settings);
        }
        if let Some(authorization) = mcp_authorization {
            product = product.with_mcp_authorization(authorization);
        }
    }
    if let Some(namespace) = directory.parent() {
        product = product.with_local_timings(Arc::new(
            crate::product::turn_timing::FileFirstTokenStore::new(
                namespace
                    .join("logs")
                    .join(crate::core::local_timings::MESSAGE_TO_FIRST_TOKEN_FILE),
            ),
        ));
    }
    let roster = hosted.as_ref().map(super::identity::HostedSignIn::people);
    if let Some(people) = super::areas::people(
        &product,
        super::areas::GroupWork {
            owned: group_resources,
            documents: cloud.documents.clone(),
        },
        roster,
        org_registry.clone(),
        attest,
        prover,
        offers,
        webhooks.clone(),
    ) {
        product = product.with_areas(people);
    }
    let alerts = super::machines_area::phone_alerts(&product, device_store.clone());
    product = product.with_areas(alerts);
    let (sessions, session_follows) = super::sessions_area::sessions(
        &product,
        voice.as_ref().map(|voice| voice.calls.clone()),
        webhooks.clone(),
    );
    product = product.with_areas(sessions);
    #[cfg(unix)]
    let run_restart = Some(super::machines_area::run_restart(restart.clone()));
    #[cfg(not(unix))]
    let run_restart = None;
    let shown_agents = agents.shown.clone();
    let programs = super::machines_area::agent_programs(
        agents,
        standard_sign_ins,
        enablements,
        run_restart,
        caller_kinds,
    );
    product = product.with_areas(programs);
    let workflows = super::workflows::compose(namespace, product.conversation.service.clone());
    if let Some((service, workflows)) = product.conversation.service.clone().zip(workflows.clone())
    {
        workflow_tools.attach(service, workflows);
    }
    let work = super::work_area::work(
        &product,
        vault.vault.clone(),
        github_answered,
        workflows.clone(),
    );
    product = product.with_areas(work.routes);
    let kept_vault = vault.vault.clone();
    let vault = super::vault::area(vault, product.accounts.github.clone(), cloud.vault_opened());
    let (cloud, documents) = cloud.set_up(&product);
    let desk = super::desk_area::desk(&product, terminals, terminal_host, webhooks.clone());
    product = product.with_areas(vault.routes().join(cloud).join(desk.routes));
    let connected = Arc::new(nessa_gateway_machines::phone_alerts::Connected::default());
    let connection_work = OnConnections::default()
        .and("vault", vault)
        .and("kept-remotes", kept_remotes)
        .and("terminals", desk.terminals)
        .and("windows", desk.windows)
        .and("local pages", desk.local_pages)
        .and("browser pages", desk.browser_pages)
        .and("work", work.transfers)
        .and("phone alerts", connected.clone())
        .and("documents", documents);
    #[cfg(unix)]
    let connection_work = match handovers_area {
        Some(area) => connection_work.and("handovers", area),
        None => connection_work,
    };
    product = product.with_connection_work(connection_work);
    #[cfg(unix)]
    if let Some(account) = alerts_by {
        let parts = super::phone_alerts::Parts {
            product: &product,
            phones: phone_alerts,
            connected,
            account,
            handovers: handed_over,
            clock: Arc::new(SystemClock),
        };
        super::phone_alerts::start(parts, leader.scheduler().as_ref());
    }
    let grants_follow = product
        .reads
        .passive_read
        .clone()
        .map(|(receivers, _, grants)| (receivers, grants));
    product = product.with_follow_openers(
        FollowOpeners::new()
            .and(work.follows)
            .and(Arc::new(session_follows))
            .and(Arc::new(nessa_gateway_machines::AgentsFollow::new(
                shown_agents,
            )))
            .and(Arc::new(nessa_gateway_people::GrantsFollow::new(
                grants_follow,
            ))),
    );
    lent_tools.attach(nessa_gateway::product::lent_tools::LentTools::new(
        product.clone(),
        lending_policy,
    ));
    Ok(LocalProduct {
        vault: kept_vault,
        routes: product,
        compute,
        devices,
        desk: desk.at_work,
        webhooks,
        webhook_delivery,
        record_reader,
        catalogue_reader,
        warm_ups,
        mcp,
        native,
        #[cfg(unix)]
        restart,
        sandboxes,
        deployment_secrets,
        github_app,
        voice,
        github_live,
        workflows,
    })
}

#[cfg(unix)]
const PROVIDER_ENVIRONMENT: [&str; 8] = [
    "HOME",
    "PATH",
    "USER",
    "LANG",
    "TMPDIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "XDG_RUNTIME_DIR",
    "NESSA_GITHUB_APP",
];

#[cfg(unix)]
fn github_provider(
    namespace: &Path,
    connections: Option<Arc<nessa_github_access::GithubConnections>>,
) -> Option<super::issues::GithubProvider> {
    let executable = std::env::current_exe().ok()?;
    let environment = PROVIDER_ENVIRONMENT
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), std::env::var(name).ok()?)))
        .collect();
    let sign_ins = connections?;
    let processes = nessa_gateway::providers::github_host::ServeGithub::new(
        executable,
        environment,
        Arc::new(crate::infrastructure::SupervisedPrograms),
    )?;
    Some(super::issues::GithubProvider {
        processes: Arc::new(processes),
        sign_ins,
        data: namespace.join("providers").join("github"),
    })
}

fn issue_provider(
    namespace: &Path,
    mirrors: Option<(
        Arc<dyn nessa_issues::application::MirrorStore>,
        Arc<dyn nessa_issues::application::ProviderWriteJournal>,
    )>,
) -> Option<Probe> {
    let program = std::path::PathBuf::from(std::env::var_os("NESSA_ISSUE_PROVIDER_PROGRAM")?);
    let scope = std::env::var("NESSA_ISSUE_PROVIDER_SCOPE").ok()?;
    let mcp = match std::env::var("NESSA_ISSUE_PROVIDER_PROTOCOL")
        .ok()
        .as_deref()
    {
        None => false,
        Some("mcp") => true,
        Some(_) => return None,
    };
    let mut scopes: Vec<String> = scope.split_whitespace().map(str::to_owned).collect();
    scopes.sort();
    let probe = Probe::local(
        program,
        if mcp { scopes.first()?.clone() } else { scope },
        std::env::var("NESSA_ISSUE_PROVIDER_ORGANIZATION").ok()?,
        std::env::var("NESSA_ISSUE_PROVIDER_PRINCIPAL").ok()?,
        namespace.join("provider-probe-audit"),
        Arc::new(crate::infrastructure::SupervisedPrograms),
    )?;
    let probe = if mcp {
        let (mirrors, journal) = mirrors?;
        probe.over_mcp(
            scopes,
            mirrors,
            journal,
            super::issues::provider_connections()?,
        )?
    } else {
        probe
    };
    match (
        std::env::var_os("NESSA_ISSUE_PROVIDER_ID"),
        std::env::var_os("NESSA_ISSUE_PROVIDER_PROJECT"),
    ) {
        (None, None) => Some(probe),
        (Some(id), Some(project)) => {
            let bound = probe.for_project(id.into_string().ok()?, project.to_str()?)?;
            match std::env::var_os("NESSA_ISSUE_PROVIDER_INSTANCE") {
                None => Some(bound),
                Some(value) => bound.persistent(value.to_str()?),
            }
        }
        _ => None,
    }
}

#[cfg(unix)]
fn launch_files(
    agents: Option<&AgentsConfig>,
    unavailable: &HashSet<AgentId>,
    captured: &nessa_gateway_machines::agents::application::Capture,
) -> HashMap<AgentId, AgentLaunchFiles> {
    agents
        .map(|agents| {
            agents
                .agents()
                .into_iter()
                .filter(|(id, _)| !unavailable.contains(id))
                .map(|(id, runtime)| {
                    (
                        id,
                        AgentLaunchFiles {
                            command: runtime.command.executable().to_owned(),
                            paths: runtime.paths(),
                            environment: super::agent::launch_environment(id, captured),
                        },
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

struct BuiltConversations {
    service: ConversationService,
    artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>,
    channels: Arc<nessa_conversation_stores::infrastructure::LocalChannelStore>,
    record_reader: Arc<NessaRecordReadSource>,
    catalogue_reader: Arc<NessaCatalogueReadSource>,
    record_watches: Arc<dyn WatchRecords>,
    catalogue_watches: Arc<dyn WatchCatalogue>,
    receivers: Arc<dyn ReceiverAuthority>,
    metadata: Arc<LocalConversationStore>,
    histories: Arc<nessa_sdk::session_storage::RecordStorage>,
    share_grants: Arc<dyn ShareGrants>,
    attachments: (AttachmentService, HeldReads),
    gateway_agents: super::shown_agents::GatewayAgents,
    agent_probe: Arc<dyn AgentProbe>,
    standard_sign_ins: Option<Arc<nessa_gateway_machines::agents::application::StandardSignIns>>,
    warm_ups: Vec<StartupWarmUp>,
    mcp: McpParts,
    mcp_server_settings: Option<Arc<crate::mcp_servers::application::McpServerSettings>>,
    mcp_authorization: Option<Arc<nessa_mcp_authorization::application::AuthorizationOwner>>,
    resource_route: Option<(Arc<ResourceTicketStore>, Arc<dyn McpAppAudit>)>,
    permission_memory: Arc<nessa_conversation_stores::infrastructure::PermissionMemory>,
    cloud: BuiltCloud,
}

struct BuiltCloud {
    #[cfg(unix)]
    documents: Option<nessa_gateway_cloud::live_docs::DocHub>,
    pages: Option<super::pages::Composed>,
}

#[cfg_attr(not(unix), allow(dead_code))]
struct ConversationPagesSettings {
    accounts: Arc<nessa_gateway_cloud::nessa_cloud::publish::SignedInAccounts>,
    account_key: Option<Arc<nessa_account_key::application::AccountKeeper>>,
    pages_url: url::Url,
    approvers: Approvers,
    builders_store: Option<nessa_data::SqlStore>,
    #[cfg(unix)]
    shared_account: Option<super::account_key::AccountKey>,
}

#[cfg_attr(not(unix), allow(dead_code))]
struct ConversationSettings {
    catalog_service: Arc<nessa_catalog::application::CatalogService>,
    gateway_catalog: nessa_gateway_machines::agents::application::GatewayCatalog,
    host_environment: Arc<dyn nessa_gateway_machines::agents::application::HostEnvironment>,
    #[cfg(unix)]
    host: super::host_adapter::HostLaunch,
    stop_children_on_parent_stop: bool,
    live_threads: Option<usize>,
    #[cfg(unix)]
    other_machines: Option<Arc<dyn crate::conversation::application::OtherMachines>>,
    #[cfg(unix)]
    working_copies: Option<Arc<dyn crate::conversation::application::WorkingCopies>>,
    #[cfg(unix)]
    moved_chats: Option<Arc<dyn nessa_conversation::application::ConversationPlaces>>,
    #[cfg(unix)]
    far_folders: Option<Arc<dyn crate::conversation::application::FarFolders>>,
    #[cfg(unix)]
    home_boxes: Option<Arc<dyn crate::conversation::application::HomeBoxes>>,
    read_work_budget: std::time::Duration,
    live_conversations: usize,
    agent_idle: Option<std::time::Duration>,
    access_policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    share_rows: Arc<nessa_conversation_stores::infrastructure::LateShareRows>,
    registry: Arc<SignInStore>,
    fence: Arc<dyn nessa_auth::application::ports::RegistryFence>,
    org_relay: Arc<nessa_conversation_stores::infrastructure::OrgRelayWatch>,
    #[cfg(unix)]
    github: Option<Arc<nessa_github_access::GithubConnections>>,
    telemetry: nessa_telemetry::Telemetry,
    issues: Option<super::issues::ComposedIssues>,
    record_tools: Arc<super::record_tools::RecordTools>,
    lent_tools: Arc<super::lent_tools::LentToolsServer>,
    machine_tools: Arc<super::machine_tools::MachineTools>,
    secret_tools: Arc<super::secret_tools::SecretTools>,
    thread_machine: bool,
    workflow_tools: Arc<nessa_gateway_work::workflows::WorkflowTools>,
    sandboxes: Option<Arc<super::sandboxes::LeaderSandboxes>>,
    #[cfg(unix)]
    local_team: Option<Arc<super::local_team::LocalTeamTurns>>,
    record_origin: RecordId,
    agent_accounts: Arc<nessa_gateway_machines::agents::application::AgentAccounts>,
    before_open: Option<Arc<dyn crate::conversation::application::OpenPreparation>>,
    fence_capture: Arc<dyn FenceCapture>,
    credential_devices: Arc<DeviceStore>,
    group_closure: Arc<dyn nessa_auth::application::group_admin::GroupClosureReader>,
    app_reaches: Arc<AppStore>,
    team_profiles: crate::conversation::application::agent_profiles::TeamProfiles,
    principal_admission: Arc<dyn crate::conversation::application::PrincipalAdmission>,
    voice_lease_authority: Option<Arc<dyn crate::conversation::application::VoiceLeaseAuthority>>,
    apps_by_principal: Option<Arc<super::record_tools::AppsByPrincipal>>,
    #[cfg(unix)]
    lending_policy: Arc<dyn nessa_app_package::LentToolPolicyEvaluator>,
    #[cfg(unix)]
    people: Arc<PeopleStore>,
    #[cfg(unix)]
    doc_person_keys: Option<nessa_gateway_cloud::live_docs::PersonKeys>,
    pages: Option<ConversationPagesSettings>,
}

#[cfg(not(unix))]
async fn conversations(
    _agents: &AgentsConfig,
    _directory: &Path,
    _leader: &super::leader::Leader,
    _receivers: Arc<LocalReceiverAuthority>,
    _credentials: Arc<dyn AgentCredentialSource>,
    _packaged_agents: bool,
    _settings: ConversationSettings,
) -> Result<BuiltConversations, RunError> {
    Err(RunError::Agent(
        "ACP agents require Unix process supervision".into(),
    ))
}

#[cfg(unix)]
pub(super) fn mcp_app_ports(
    mcp: &mut super::mcp_servers::McpComposition,
    audit: Arc<dyn McpAppAudit>,
    trusted: Arc<dyn crate::conversation::application::TrustedApps>,
) -> McpAppPorts {
    let dropped = mcp.start_recorders(audit.clone());
    McpAppPorts {
        apps: Arc::new(
            nessa_conversation_local::mcp_servers::infrastructure::SessionApps(Arc::new(
                mcp.servers.clone(),
            )),
        ),
        audit,
        tickets: mcp.resource_tickets.clone(),
        dropped,
        policy: mcp.app_policy.clone(),
        trusted,
    }
}

fn receiver_access(
    namespace: &Path,
    store: &DeviceStore,
    policy_revision: &str,
) -> Result<Arc<LocalReceiverAuthority>, RunError> {
    open_receiver_journal(
        namespace,
        policy_revision,
        receiver_cleanup_owed(store)?,
        &OsJournalFiles,
    )
}

fn open_receiver_journal(
    namespace: &Path,
    policy_revision: &str,
    cleanup_owed: bool,
    files: &dyn JournalFiles,
) -> Result<Arc<LocalReceiverAuthority>, RunError> {
    let path = receiver_journal(namespace);
    adopt_legacy_journal(namespace, &path, files)?;
    if cleanup_owed {
        return open_owed_journal(&path, policy_revision);
    }
    if journal_absent(&path, files)? {
        let root = path
            .parent()
            .ok_or_else(|| RunError::Agent("invalid receiver journal path".into()))?;
        files
            .create_directory(root)
            .map_err(|error| RunError::Agent(error.to_string()))?;
    }
    LocalReceiverAuthority::open(&path, policy_revision, Arc::new(SystemClock))
        .map(Arc::new)
        .map_err(|cause| RunError::opening(crate::core::Dataset::ReceiverAccess, &path, cause))
}

trait JournalFiles {
    fn metadata(&self, path: &Path) -> io::Result<JournalEntry>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_dir(&self, path: &Path) -> io::Result<()>;
    fn sync_directory(&self, path: &Path) -> io::Result<()>;
    fn create_directory(&self, path: &Path) -> io::Result<()>;
}

enum JournalEntry {
    RegularFile,
    Other,
}

struct OsJournalFiles;

impl JournalFiles for OsJournalFiles {
    fn metadata(&self, path: &Path) -> io::Result<JournalEntry> {
        let metadata = std::fs::symlink_metadata(path)?;
        Ok(if metadata.is_file() {
            JournalEntry::RegularFile
        } else {
            JournalEntry::Other
        })
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir(path)
    }

    fn sync_directory(&self, path: &Path) -> io::Result<()> {
        nessa_local_storage::sync_directory(path)
    }

    fn create_directory(&self, path: &Path) -> io::Result<()> {
        nessa_local_storage::create_directory(path)
    }
}

fn open_owed_journal(
    path: &Path,
    policy_revision: &str,
) -> Result<Arc<LocalReceiverAuthority>, RunError> {
    match LocalReceiverAuthority::open_existing(path, policy_revision, Arc::new(SystemClock)) {
        Ok(authority) => Ok(Arc::new(authority)),
        Err(OpenError::File(error) | OpenError::Directory(error))
            if error.kind() == std::io::ErrorKind::NotFound =>
        {
            Err(RunError::ReceiverJournal(
                crate::core::MissingReceiverJournal::new(path.to_path_buf()),
            ))
        }
        Err(cause) => Err(RunError::opening(
            crate::core::Dataset::ReceiverAccess,
            path,
            cause,
        )),
    }
}

const JOURNAL_SIDECARS: &[&str] = &["-journal", "-wal", "-shm"];

fn adopt_legacy_journal(
    namespace: &Path,
    path: &Path,
    files: &dyn JournalFiles,
) -> Result<(), RunError> {
    let legacy_dir = conversation_root(namespace);
    let legacy = legacy_dir.join("receiver-access.sqlite3");
    let legacy_is_file = match files.metadata(&legacy) {
        Ok(JournalEntry::RegularFile) => true,
        Ok(JournalEntry::Other) => false,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(journal_io(&legacy, error)),
    };
    if legacy_is_file && !journal_absent(path, files)? {
        return Ok(());
    }
    let root = path
        .parent()
        .ok_or_else(|| RunError::Agent("invalid receiver journal path".into()))?;
    let mut moved = false;
    if legacy_is_file {
        files
            .create_directory(root)
            .map_err(|error| RunError::Agent(error.to_string()))?;
        files
            .rename(&legacy, path)
            .map_err(|error| journal_io(&legacy, error))?;
        moved = true;
    }
    if journal_absent(path, files)? {
        return Ok(());
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| RunError::Agent("invalid receiver journal path".into()))?;
    for suffix in JOURNAL_SIDECARS {
        moved |= move_regular_file(
            files,
            &legacy_dir.join(format!("{file_name}{suffix}")),
            &root.join(format!("{file_name}{suffix}")),
        )?;
    }
    if moved {
        sync_journal_directory(files, root)?;
        sync_journal_directory(files, namespace)?;
        sync_journal_directory(files, &legacy_dir)?;
    }
    match files.remove_dir(&legacy_dir) {
        Ok(()) => sync_journal_directory(files, namespace)?,
        Err(error)
            if error.kind() == io::ErrorKind::NotFound
                || error.kind() == io::ErrorKind::DirectoryNotEmpty => {}
        Err(error) => {
            return Err(RunError::Agent(format!(
                "conversations directory at {}: {error}",
                legacy_dir.display()
            )));
        }
    }
    Ok(())
}

fn sync_journal_directory(files: &dyn JournalFiles, path: &Path) -> Result<(), RunError> {
    files
        .sync_directory(path)
        .map_err(|error| journal_io(path, error))
}

fn journal_io(path: &Path, error: io::Error) -> RunError {
    RunError::Agent(format!("receiver access at {}: {error}", path.display()))
}

fn move_regular_file(files: &dyn JournalFiles, from: &Path, to: &Path) -> Result<bool, RunError> {
    match files.metadata(from) {
        Ok(JournalEntry::RegularFile) => {}
        Ok(JournalEntry::Other) => return Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(journal_io(from, error)),
    }
    files
        .rename(from, to)
        .map_err(|error| journal_io(from, error))?;
    Ok(true)
}

fn receiver_cleanup_owed(store: &DeviceStore) -> Result<bool, RunError> {
    let pending = store.pending_pairings().map_err(|error| {
        RunError::Authentication(format!(
            "could not read whether receiver cleanup is owed: {error}"
        ))
    })?;
    Ok(pending.iter().any(|record| record.cleanup_pending()))
}

fn journal_absent(path: &Path, files: &dyn JournalFiles) -> Result<bool, RunError> {
    match files.metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(journal_io(path, error)),
        Ok(_) => Ok(false),
    }
}

pub(super) fn receiver_journal(namespace: &Path) -> std::path::PathBuf {
    namespace
        .join("receiver-access")
        .join("receiver-access.sqlite3")
}

fn prepare_access_grants_path(namespace: &Path) -> Result<std::path::PathBuf, RunError> {
    let path = nessa_conversation_stores::infrastructure::access_grants_path(namespace);
    let parent = path
        .parent()
        .ok_or_else(|| setup_error("invalid grant root"))?;
    nessa_local_storage::create_directory(parent).map_err(setup_error)?;
    Ok(path)
}

pub(crate) fn conversation_root(namespace: &Path) -> std::path::PathBuf {
    namespace.join("conversations")
}

fn accepted_restore_live(namespace: &Path) -> Option<std::path::PathBuf> {
    let text =
        std::fs::read_to_string(namespace.join("backup").join("accepted-restore.txt")).ok()?;
    let pointer = nessa_backup::domain::decode_accepted_restore(&text).ok()?;
    Some(std::path::PathBuf::from(pointer.live))
}

#[cfg(unix)]
async fn conversations(
    agents: &AgentsConfig,
    directory: &Path,
    leader: &super::leader::Leader,
    receivers: Arc<LocalReceiverAuthority>,
    credentials: Arc<dyn AgentCredentialSource>,
    packaged_agents: bool,
    settings: ConversationSettings,
) -> Result<BuiltConversations, RunError> {
    let ConversationSettings {
        catalog_service,
        gateway_catalog,
        host_environment,
        host: host_launch,
        stop_children_on_parent_stop,
        live_threads,
        other_machines,
        #[cfg(unix)]
        working_copies,
        #[cfg(unix)]
        moved_chats,
        #[cfg(unix)]
        far_folders,
        #[cfg(unix)]
        home_boxes,
        read_work_budget,
        live_conversations,
        agent_idle,
        access_policy,
        share_rows,
        registry,
        fence,
        org_relay,
        github,
        telemetry,
        issues,
        record_tools,
        lent_tools,
        machine_tools,
        secret_tools,
        thread_machine,
        workflow_tools,
        record_origin,
        sandboxes,
        local_team,
        agent_accounts,
        before_open,
        fence_capture,
        credential_devices,
        group_closure,
        app_reaches,
        team_profiles,
        principal_admission,
        voice_lease_authority,
        apps_by_principal,
        lending_policy,
        people,
        doc_person_keys,
        pages,
    } = settings;
    let startup_capture =
        nessa_gateway_machines::agents::application::settled(&*host_environment).await;
    let launches: Arc<dyn nessa_gateway_machines::agents::application::AccountLaunches> =
        agent_accounts.clone();
    let gate: Arc<dyn nessa_types::agents::launch::OpeningGate> = Arc::new(
        nessa_gateway_machines::agents::application::AccountGate(agent_accounts),
    );
    let mut warm_ups = Vec::new();
    let namespace = directory
        .parent()
        .ok_or_else(|| RunError::Agent("invalid namespace directory".into()))?;
    let mut agents = agents.clone();
    let conversation_tools =
        nessa_agent_tools::conversation_tools::ConversationTools::new(std::sync::Arc::new(
            nessa_catalog::application::CatalogAgents(gateway_catalog.reader().clone()),
        ));
    let background_tools = super::background_tools::BackgroundTools::new();
    let mut built_in = super::thread_machine_tools::offered(
        thread_machine,
        conversation_tools.clone(),
        background_tools.clone(),
    );
    built_in.push(record_tools);
    built_in.push(machine_tools);
    built_in.push(secret_tools.clone());
    built_in.push(workflow_tools);
    let issue_notes = issues.as_ref().map(|issues| {
        super::issue_notes::IssueNotes::new(issues.outbox.clone(), issues.service.clone())
    });
    let issue_briefs = issues.as_ref().map(|issues| {
        super::issue_briefs::IssueBriefs::new(issues.briefs.clone(), issues.service.clone())
    });
    let issue_tools = issues
        .as_ref()
        .map(|issues| super::issue_tools::IssueTools::new(issues.service.clone()));
    if let Some(tools) = &issue_tools {
        built_in.push(tools.clone());
    }
    let github_tools = github.map(super::github_tools::GithubTools::new);
    if let Some(tools) = &github_tools {
        built_in.push(tools.clone());
    }
    let mut mcp = match child_program() {
        Ok(gateway) => {
            super::mcp_servers::compose(
                &mut agents,
                // SAFETY: geteuid has no preconditions and cannot fail.
                &super::mcp_servers::relay_socket(namespace, leader.slot(), unsafe {
                    libc::geteuid()
                }),
                &gateway,
                super::mcp_servers::server_environment(&startup_capture, |key| {
                    std::env::var_os(key)
                }),
                packaged_agents,
                super::mcp_servers::GatewayServers {
                    offered: built_in,
                    lent_tools: Some(lent_tools),
                },
                Runs::new(telemetry.clone()),
            )
            .await?
        }
        Err(error) => {
            tracing::error!(%error, "MCP servers are off this run: this executable's path is unknown");
            agents.mcp_servers.clear();
            None
        }
    };
    let root = conversation_root(namespace);
    let (mcp_server_settings, mcp_authorization) = match &mcp {
        Some(mcp) => {
            match super::mcp_servers::manage(
                mcp,
                &agents,
                super::runtime_config::config_path(namespace),
                root.join("audit").join("mcp-servers"),
            )? {
                Some(managed) => {
                    let remotes: Vec<_> = mcp
                        .servers
                        .configured_remotes()
                        .into_iter()
                        .map(|remote| (remote.id(), remote.url().as_str().to_owned()))
                        .collect();
                    managed
                        .authorization
                        .revalidate(&remotes)
                        .await
                        .map_err(|_| {
                            RunError::Agent(
                                "remote MCP authorization could not be revalidated".into(),
                            )
                        })?;
                    (
                        Some(Arc::new(managed.settings)),
                        Some(managed.authorization),
                    )
                }
                None => (None, None),
            }
        }
        None => (None, None),
    };
    let agents = &agents;
    let root = conversation_root(
        directory
            .parent()
            .ok_or_else(|| RunError::Agent("invalid namespace directory".into()))?,
    );
    nessa_local_storage::create_directory(&root)
        .map_err(|error| RunError::Agent(error.to_string()))?;
    let channels_path = root.join("channels.sqlite3");
    let channel_file = Arc::new(LocalChannelStore::open(&channels_path).map_err(|cause| {
        RunError::opening(crate::core::Dataset::Channels, &channels_path, cause)
    })?);
    let channel_store: Arc<dyn ChannelStore> = channel_file.clone();
    let setup_steps = crate::conversation::application::SetupSteps::new(
        Arc::new(SystemClock),
        Arc::new(crate::conversation::application::LiveChanges::default()),
    );
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let start_catalog = gateway_catalog.current();
    let keyed_profiles = EffectiveKeyedProfile::decide_all(agents, &start_catalog, packaged_agents);
    for (agent, profile) in &keyed_profiles {
        if let Some(reason) = profile.invalid_reason() {
            tracing::error!(agent = agent.name(), %reason, "configured keyed agent policy is invalid");
        }
    }
    let metadata_path = root.join("metadata.sqlite3");
    let grants_path = prepare_access_grants_path(namespace)?;
    let metadata = Arc::new(
        LocalConversationStore::open_with_grants(&metadata_path, &grants_path)
            .map_err(|cause| match cause {
                nessa_conversation_stores::infrastructure::ConversationStoreOpenError::Metadata(
                    cause,
                ) => RunError::opening(
                    crate::core::Dataset::ConversationMetadata,
                    &metadata_path,
                    cause,
                ),
                nessa_conversation_stores::infrastructure::ConversationStoreOpenError::Grants {
                    path,
                    cause,
                } => RunError::opening(crate::core::Dataset::AccessGrants, &path, cause),
            })?
            .with_access_policy(access_policy.clone()),
    );
    share_rows.bind(Arc::new(
        nessa_conversation_stores::infrastructure::LocalShareRows::new(
            &grants_path,
            &channels_path,
        ),
    ));
    let receivers: Arc<dyn ReceiverAuthority> =
        Arc::new(PairedDevices::new(receivers, credential_devices.clone()));
    let attachments = super::attachments::attachments(
        &directory
            .parent()
            .ok_or_else(|| RunError::Agent("invalid namespace directory".into()))?
            .join("attachments"),
        metadata.clone(),
        access_policy.clone(),
        Arc::new(ModelImageNormalizer::new(
            Arc::new(super::agent::CatalogImageLimits(
                gateway_catalog.reader().clone(),
            )),
            nessa_images::platform_decoder(),
        )),
        clock.clone(),
    )?;
    let host_adapters: HashSet<AgentId> = if packaged_agents {
        nessa_types::agents::vendors::ids()
            .filter(|agent| {
                nessa_types::agents::vendors::compiled(*agent)
                    .is_some_and(|descriptor| descriptor.launch.bundled.is_some())
            })
            .collect()
    } else {
        HashSet::new()
    };
    let configured_keyed: HashSet<AgentId> = keyed_profiles
        .iter()
        .filter(|(_, profile)| profile.configured().is_some())
        .map(|(agent, _)| *agent)
        .collect();
    let mut deferred = configured_keyed.clone();
    deferred.extend(host_adapters.iter().copied());
    let agent_clock: Arc<dyn nessa_sdk::clock::Clock> =
        Arc::new(nessa_sdk::clock::RuntimeClock::new());
    let mut built = super::agent::providers(
        agents,
        &root,
        clock.clone(),
        attachments.images.clone(),
        credentials.clone(),
        &deferred,
        telemetry.clone(),
        agent_clock.clone(),
        local_team
            .as_ref()
            .map(|local_team| local_team.team_homes()),
        gate.clone(),
        gateway_catalog.reader().clone(),
        startup_capture.clone(),
    )?;
    #[cfg(unix)]
    host_launch.read_pins_from(built.launch_sources.clone());
    let permission_memory = built.permission_memory.clone();
    let records = Arc::new(
        FileWarmUpRecords::new(root.join("warm-up"))
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let warm_up_audit = Arc::new(
        DurableWarmUpAudit::new(root.join("audit").join("warm-up"))
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    for agent in built.providers.values_mut() {
        let runtime = super::warm_up::runtime_fingerprint_for(agent.provider.as_ref())
            .map_err(|error| RunError::Agent(error.to_string()))?;
        let prepared = AgentWarmUp::new(
            agent.provider.clone(),
            agent.execution_audit.clone(),
            WarmUpSessionPorts {
                storage: Arc::new(InMemoryStorage::new()),
                message_commit_clock: Arc::new(
                    nessa_sdk::session_storage::RuntimeMessageCommitClock::new(),
                ),
            },
            records.clone(),
            warm_up_audit.clone(),
            clock.clone(),
            runtime,
        );
        agent.readiness = Some(Arc::new(PreparedRuntime(prepared.clone())));
        warm_ups.push(StartupWarmUp::Fixed(prepared));
    }
    let storage = Arc::new(
        leader
            .record_storage(super::leader::local_records(namespace))
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    storage
        .initialize()
        .await
        .map_err(|error| RunError::Agent(error.to_string()))?;
    let record_watches = Arc::new(NessaRecordWatches::new(storage.clone()));
    let catalogue_watches: Arc<dyn WatchCatalogue> = metadata.clone();
    let record_reader = Arc::new(
        NessaRecordReadSource::new(storage.clone(), record_origin.clone(), Handle::current())
            .with_work_budget(read_work_budget)
            .map_err(|error| RunError::RuntimeConfig(error.to_string()))?,
    );
    let catalogue_reader = Arc::new(NessaCatalogueReadSource::new(
        metadata.clone(),
        access_policy.clone(),
        record_origin,
    ));
    let creation_audit = Arc::new(
        DurableConversationCreationAudit::new(root.join("audit").join("creation"))
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let mode_audit = Arc::new(
        DurableConversationModeAudit::new(root.join("audit").join("approval-mode"), clock.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let mcp_app_audit: Arc<dyn McpAppAudit> = Arc::new(
        DurableMcpAppAudit::new(root.join("audit").join("mcp-apps"), clock.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let file_link_audit = Arc::new(
        DurableConversationFileLinkAudit::new(root.join("audit").join("file-links"))
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let turn_origin_audit = Arc::new(
        DurableConversationTurnOriginAudit::new(root.join("audit").join("turn-origins"))
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let deletion_audit = Arc::new(
        DurableConversationDeletionAudit::new(root.join("audit").join("deletion"), clock.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let fixed_probe = LocalAgentProbe::from_environment(
        launch_files(Some(agents), &built.unavailable, &startup_capture)
            .into_iter()
            .filter(|(agent, _)| !is_keyed(*agent))
            .collect(),
        credentials.clone(),
    );
    let warm_current_keyed = configured_keyed
        .iter()
        .any(|agent| super::keyed_profile::warms_up_at_start(*agent));
    let mut configured: HashSet<AgentId> = built.providers.keys().copied().collect();
    configured.extend(configured_keyed.iter().copied());
    configured.extend(host_adapters.iter().copied());
    configured.extend(
        built
            .started_sources
            .mock_missing(agents.agents().into_iter().map(|(agent, _)| agent)),
    );
    let keyed_models = keyed_profiles
        .iter()
        .filter_map(|(_, profile)| profile.configured())
        .map(|profile| (profile.spec().agent, profile.model_id().to_owned()))
        .collect::<Vec<_>>();
    if packaged_agents && sandboxes.is_none() && agents.account.is_none() {
        for &agent in &host_adapters {
            if built.started_sources.get(agent)
                != crate::agents::application::StartedSource::Default
                || !nessa_sdk::acp::vendors::discovery::supported(agent, local_team.is_some())
            {
                continue;
            }
            if agents.runtime(agent).is_some_and(|r| !r.mock) {
                let worker = super::host_adapter::Discovery {
                    sign_in: Arc::new(fixed_probe.with_launch_files(Default::default())),
                    agent,
                    host: host_launch.clone(),
                    catalog: catalog_service.clone(),
                    models: Box::new(super::host_adapter::InstalledModels {
                        config: agents.clone(),
                        credentials: credentials.clone(),
                        host: host_launch.clone(),
                        gate: gate.clone(),
                    }),
                };
                leader
                    .scheduler()
                    .spawn("model_discovery", Box::pin(worker.follow()));
            }
        }
    }
    #[cfg(feature = "eval")]
    super::eval_control::model_choices(&catalog_service);
    let resolver = Arc::new(CurrentAgentResolver::new(CurrentAgentResolverInput {
        fixed: built.providers,
        host_adapters,
        fixed_probe,
        config: agents.clone(),
        keyed: keyed_profiles,
        host: host_launch.clone(),
        credentials,
        provider_directory: root.clone(),
        clock: clock.clone(),
        images: attachments.images.clone(),
        native_hooks: built.native_hooks.clone(),
        started_sources: built.started_sources.clone(),
        catalog: gateway_catalog.reader().clone(),
        permission_memory: permission_memory.clone(),
        warm_up: CurrentKeyedWarmUp::new(records.clone(), warm_up_audit.clone(), clock.clone()),
        telemetry: telemetry.clone(),
        agent_clock,
        team_homes: local_team
            .as_ref()
            .map(|local_team| local_team.team_homes()),
        gate,
        launches,
        host_environment: host_environment.clone(),
        startup_capture: startup_capture.clone(),
    }));
    let selected = resolver.default_agent()?;
    let agents_catalog = ComposedAgentsListing::new(
        gateway_catalog.clone(),
        agents,
        &configured,
        selected,
        &keyed_models,
        built.started_sources.clone(),
    )?
    .compiled_defaults(&start_catalog)?;
    nessa_gateway_machines::agent_programs::AgentsListing::list(&agents_catalog, &start_catalog)
        .map_err(RunError::Agent)?;
    let agents_catalog: Arc<dyn nessa_gateway_machines::agent_programs::AgentsListing> =
        Arc::new(agents_catalog);
    let mut erasers = built.erasers;
    resolver.register_session_eraser(&mut erasers);
    let tool_uis: Arc<dyn McpToolUis> = match &mcp {
        Some(mcp) => Arc::new(
            nessa_conversation_local::mcp_servers::infrastructure::ListedToolUis(Arc::new(
                mcp.servers.clone(),
            )),
        ),
        None => Arc::new(NoMcpToolUis),
    };
    let environment = match &local_team {
        Some(local_team) => local_team.environments(environments(&root)),
        None => environments(&root),
    };
    let environment = match &sandboxes {
        Some(sandboxes) => sandboxes.environments(environment),
        None => environment,
    };
    let environment = match other_machines {
        Some(machines) => environment.with_other_machines(machines),
        None => environment,
    };
    let environment = match working_copies {
        Some(copies) => environment.with_working_copies(copies),
        None => environment,
    };
    let environment = match moved_chats {
        Some(moved) => environment.with_moved_chats(moved),
        None => environment,
    };
    let dependencies = ConversationDependencies {
        input_files: Some(Arc::new(
            crate::conversation::application::InputFileDelivery {
                local: Arc::new(nessa_conversation_stores::infrastructure::LocalInputFiles),
                timer: Arc::new(crate::timer::TokioTimer::new()),
            },
        )),
        agents: ConversationAgents::from_source(configured, selected, resolver.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?,
        storage: storage.clone(),
        metadata: metadata.clone(),
        creation_audit,
        mode_audit,
        file_link_audit,
        turn_origin_audit,
        deletion_audit,
        attachments: Some(attachments.conversations),
        summaries: metadata.clone(),
        listing: metadata.clone(),
        provider_sessions: erasers,
        deletion_budgets: super::agent_budgets::deletion(),
        message_commit_clock: Arc::new(nessa_sdk::session_storage::RuntimeMessageCommitClock::new()),
        clock: clock.clone(),
        environment,
        access_policy: access_policy.clone(),
    };
    let workspace = Some(agents.workspace.to_string_lossy().into_owned());
    let limits = ConversationLimits {
        max_conversations: live_conversations,
        park_after: agent_idle,
        ..ConversationLimits::default()
    };
    let (mcp_apps, resource_route) = match mcp.as_mut() {
        Some(mcp) => (
            Some(mcp_app_ports(
                mcp,
                mcp_app_audit.clone(),
                Arc::new(DurableTrustedApps::new(root.clone())),
            )),
            Some((mcp.resource_tickets.clone(), mcp_app_audit)),
        ),
        None => (None, None),
    };
    let org_links = Arc::new(
        nessa_conversation_stores::infrastructure::PublishedOrgLinks::open(
            metadata.clone(),
            org_relay,
        )
        .await
        .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let agent_tool_audit = Arc::new(
        DurableAgentToolAudit::new(root.join("audit").join("agent-tools"), clock.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let connector_use_audit = Arc::new(
        DurableConnectorUseAudit::new(root.join("audit").join("connector-use"), clock.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let changes_audit = Arc::new(
        DurableChangesAudit::new(root.join("audit").join("changes"), clock.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let window_control_audit = Arc::new(
        nessa_conversation_stores::infrastructure::DurableWindowControlAudit::new(
            root.join("audit").join("window-control"),
            clock.clone(),
        )
        .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let browser_audit = Arc::new(
        nessa_conversation_stores::infrastructure::DurableBrowserAudit::new(
            root.join("audit").join("browser"),
            clock.clone(),
        )
        .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let browser_reads = crate::conversation::application::BrowserReadsWiring {
        bridge: Arc::new(nessa_conversation_stores::infrastructure::BrowserBridgeClient::open()),
        audit: browser_audit.clone(),
        policy: Arc::new(
            nessa_conversation_stores::infrastructure::CedarBrowserPolicyEvaluator::validated()
                .map_err(|_| RunError::Agent("browser policy did not load".to_owned()))?,
        ),
        gateway_local: true,
    };
    let settings_audit = Arc::new(
        nessa_conversation_stores::infrastructure::DurableSettingsAudit::new(
            root.join("audit").join("settings"),
            clock.clone(),
        )
        .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let thread_reports_path = root.join("thread-reports.sqlite3");
    let thread_reports = Arc::new(
        nessa_conversation_stores::infrastructure::LocalThreadReports::open(&thread_reports_path)
            .map_err(|cause| {
            RunError::opening(
                crate::core::Dataset::ThreadReports,
                &thread_reports_path,
                cause,
            )
        })?,
    );
    let project_notices_path = root.join("project-notices.sqlite3");
    let project_notices = Arc::new(
        nessa_conversation_stores::infrastructure::LocalProjectNotices::open(&project_notices_path)
            .map_err(|cause| {
                RunError::opening(
                    crate::core::Dataset::ProjectNotices,
                    &project_notices_path,
                    cause,
                )
            })?,
    );
    let repository_reader = Arc::new(nessa_changes_git::GitRepositoryReader::new("git"));
    let changes_service = Arc::new(nessa_changes::application::ChangesService::new(
        repository_reader.clone(),
        channel_file.clone(),
        Arc::new(nessa_conversation::changes_wire::SchemaGuideShape::new()),
    ));
    let project_files = Arc::new(nessa_changes::application::ProjectFiles::new(
        repository_reader,
        changes_service.clone(),
    ));
    let channel_folders = Arc::new(
        nessa_conversation_stores::infrastructure::LocalChannelFolders::new(
            directory
                .parent()
                .expect("conversation root already validated"),
            crate::env::home_folder_from_system(),
        )
        .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let scheduled_messages_path = root.join("scheduled-chat-messages.sqlite3");
    let scheduled_messages = Arc::new(
        nessa_conversation_stores::infrastructure::LocalScheduledMessages::open(
            &scheduled_messages_path,
        )
        .map_err(|cause| {
            RunError::opening(
                crate::core::Dataset::ScheduledMessages,
                &scheduled_messages_path,
                cause,
            )
        })?,
    );
    let usage_limit_preference_policy = Arc::new(
        nessa_conversation_stores::infrastructure::CedarUsageLimitPreferencePolicy::new().map_err(
            |_| {
                RunError::Agent("the usage-limit preference policy bundle does not validate".into())
            },
        )?,
    );
    let background_path = root.join("background-tasks.sqlite3");
    let background_store =
        nessa_conversation_stores::infrastructure::LocalBackgroundTasks::open(&background_path)
            .map_err(|error| RunError::Agent(format!("background task store: {error}")))?;
    let background_environment: Vec<(std::ffi::OsString, std::ffi::OsString)> =
        super::mcp_servers::server_environment(&startup_capture, |key| std::env::var_os(key))
            .into_iter()
            .collect();
    let supervisor = shepherd::SupervisorBuilder::new().build();
    let (around, processes) = (background_environment.clone(), supervisor.clone());
    let background_runner: Arc<
        dyn crate::conversation::application::background_tasks::BackgroundRunner,
    > = Arc::new(ShepherdBackgroundTasks::new(
        supervisor,
        background_environment,
        Arc::new(shepherd::SystemClock),
    ));
    let background_runner = match &sandboxes {
        Some(sandboxes) => sandboxes.background(background_runner),
        None => background_runner,
    };
    let evaluator = CedarToolPolicyEvaluator::new()
        .map_err(|_| RunError::Agent("the tool policy bundle does not validate".into()))?;
    let drive_audit =
        DurableDriveToolAudit::new(root.join("audit").join("drive-tools"), clock.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?;
    let browser_policy = CedarBrowserPolicyEvaluator::validated()
        .map_err(|_| RunError::Agent("the browser policy bundle does not validate".into()))?;
    let folder_files: Arc<dyn nessa_conversation::application::FolderFiles> =
        Arc::new(nessa_conversation_stores::infrastructure::LocalFolderFiles);
    let named_file_nudges = Arc::new(
        nessa_conversation_stores::infrastructure::DurableNamedFileNudgeAudit::new(
            root.join("audit").join("named-file-nudges"),
        )
        .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let directory_path =
        nessa_conversation_stores::infrastructure::directory_grants_path(namespace);
    let directory_grants = nessa_conversation_stores::infrastructure::SqliteDirectoryGrants::open(
        &directory_path,
        clock.clone(),
    )
    .map_err(|cause| {
        RunError::opening(crate::core::Dataset::AccessGrants, &directory_path, cause)
    })?;
    let directory_access = crate::conversation::application::DirectoryAccessWiring {
        access: Arc::new(nessa_conversation::application::DirectoryAccess::new(
            Arc::new(directory_grants),
            Arc::new(nessa_conversation_stores::infrastructure::CedarDirectoryPolicyEvaluator),
        )),
        files: Arc::new(nessa_conversation_stores::infrastructure::LocalDirectoryFiles),
    };
    let sign_in_evidence = Arc::new(SignInEvidenceStore::default());
    let standard_sign_ins = Arc::new(
        nessa_gateway_machines::agents::application::StandardSignIns::new(resolver.clone()),
    );
    let readiness_probe: Arc<dyn AgentProbe> = Arc::new(
        nessa_gateway_machines::agents::application::StandardReadiness::new(
            resolver.clone(),
            standard_sign_ins.clone(),
        ),
    );
    let sign_in_reports = Arc::new(SignInObserver::new(
        readiness_probe.clone(),
        sign_in_evidence.clone(),
    ));
    let agent_probe: Arc<dyn AgentProbe> =
        Arc::new(RefusedSignIns::new(readiness_probe, sign_in_evidence));
    let gateway_agents = super::shown_agents::GatewayAgents {
        shown: nessa_gateway_machines::agent_programs::ShownAgents {
            runtimes: nessa_gateway_machines::agents::application::SharedHostRuntimes(
                host_launch.runtimes().clone(),
            ),
            gateway_catalog: gateway_catalog.clone(),
            listing: Some(agents_catalog),
            native_hooks: Some(built.native_hooks),
            launch_sources: Some(built.launch_sources),
        },
        readiness: Arc::new(
            nessa_gateway_machines::agents::application::AgentReadinessCache::new(
                agent_probe.clone(),
            ),
        ),
    };
    let (app_holdings, companion_views, lent_tools_names) = match &apps_by_principal {
        Some(by_principal) => {
            let lent = child_program()
                .ok()
                .filter(|_| mcp.is_some())
                .and_then(|program| program.to_str().map(str::to_owned))
                .map(|command| {
                    Arc::new(super::lent_tools::LentNames {
                        apps: by_principal.apps.clone(),
                        policy: lending_policy.clone(),
                        command,
                    })
                        as Arc<dyn crate::conversation::application::LentToolNames>
                });
            (
                Some(by_principal.clone() as Arc<dyn crate::conversation::application::AppHoldings>),
                Some(Arc::new(super::companion_views::DeclaredViews {
                    apps: by_principal.apps.clone(),
                })
                    as Arc<dyn crate::conversation::application::CompanionViews>),
                lent,
            )
        }
        None => (None, None, None),
    };
    let channel_work = ChannelWorkStores {
        issues: match &issues {
            Some(issues) => ChannelWorkStore::Open(Arc::new(super::issues::IssueChannelWork(
                issues.store.clone(),
            ))),
            None => ChannelWorkStore::NotOpened,
        },
    };
    let issue_shares = issues.as_ref().map(|issues| {
        Arc::new(super::issues::IssueShares(issues.service.clone()))
            as Arc<dyn crate::conversation::application::IssueShareAdmission>
    });
    let note_gate = issue_notes.as_ref().map(|notes| notes.note_gate());
    let artifact_store = super::artifacts::open(leader, directory)?;
    let live_docs = artifact_store
        .as_ref()
        .and_then(|store| super::live_docs::open(leader, store, access_policy.clone()));
    let incarnation_bytes = *leader.store_incarnation().as_bytes();
    let ownership_path = root.join("ownership.sqlite3");
    let ownership_store = Arc::new(
        SqliteOwnershipStore::open(&ownership_path)
            .map_err(|error| RunError::Agent(format!("ownership store: {error}")))?,
    );
    let ownership_audit = Arc::new(
        DurableOwnershipAudit::new(root.join("audit").join("ownership"), clock.clone())
            .map_err(|error| RunError::Agent(error.to_string()))?,
    );
    let ownership_store_for_wiring = ownership_store.clone();
    let built_chat_out = Arc::new(std::sync::Mutex::new(None));
    let built_chat_sink = built_chat_out.clone();
    let pages_directory = directory.to_path_buf();
    let folder_files_for_artifacts = folder_files.clone();
    let service = ConversationService::with_wiring(
        dependencies,
        limits,
        workspace,
        crate::conversation::application::ConversationWiring {
            tool_uis: Some(tool_uis),
            mcp_apps,
            telemetry: Some(telemetry),
            drive_tools: Some(DriveTools {
                grants: metadata.clone(),
                evaluator: Arc::new(evaluator),
                audit: Arc::new(drive_audit),
            }),
            directory_access: Some(directory_access),
            setup_steps: Some(setup_steps),
            permission_rules: Some(permission_memory.clone()),
            companion_views,
            lent_tools: lent_tools_names,
            before_open,
            reply_styles: Some(channel_file.clone()),
            step_agents: Some(channel_file.clone()),
            startable_agents: Some(Arc::new(gateway_agents.clone())),
            thread_reports: Some(thread_reports),
            project_notices: Some(project_notices),
            background_tasks: Some(crate::conversation::application::BackgroundTasksWiring {
                store: Arc::new(background_store),
                runner: background_runner,
                matcher: Arc::new(super::background_tools::Arguments),
                timer: Arc::new(crate::timer::TokioTimer::new()),
            }),
            scheduled_messages: Some(scheduled_messages),
            credential_devices: Some(credential_devices),
            sign_in_reports: Some(sign_in_reports),
            usage_limit_preference_policy: Some(usage_limit_preference_policy),
            commands: Some(storage.clone()),
            note_authors: Some(metadata.clone()),
            note_gate,
            unfinished_turns: Some(crate::conversation::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff: crate::conversation::application::FailureBackoff::default(),
            }),
            named_file_nudges: Some(named_file_nudges),
            agent_tool_audit: Some(agent_tool_audit),
            window_control_audit: Some(window_control_audit),
            browser_reads: Some(browser_reads),
            browser_acts: Some(crate::conversation::application::BrowserActsWiring {
                policy: Arc::new(browser_policy),
                rules: permission_memory.clone(),
                audit: browser_audit,
                link: Arc::new(
                    nessa_conversation_stores::infrastructure::BrowserBridgeClient::open(),
                ),
            }),
            app_holdings,
            far_folders,
            voice_lease_authority,
            decision_helper_hook: None,
            connector_use_audit: Some(connector_use_audit),
            team_profiles: Some(team_profiles),
            resource_shares: Some(metadata.clone()),
            org_links: Some(org_links),
            issue_shares,
            shared_use: Some(crate::conversation::application::SharedUseWiring {
                fence,
                revisions: registry
                    as Arc<dyn nessa_auth::application::credential_admin::AuthRevisionSource>,
                rows: share_rows.clone(),
            }),
            principal_admission: Some(principal_admission),
            settings_audit: Some(settings_audit),
            channels: Some(crate::conversation::application::ChannelsWiring {
                store: channel_store,
                folders: channel_folders,
            }),
            home_boxes,
            group_closure: Some(group_closure),
            app_reaches: Some(app_reaches),
            channel_work: Some(channel_work),
            fence_capture: Some(fence_capture),
            changes: Some(changes_service),
            changes_audit: Some(changes_audit),
            project_files: Some(project_files),
            folder_files: Some(folder_files),
            ownership: Some(crate::conversation::application::OwnershipWiring::new(
                move |factory| {
                    OwnershipCoordinator::new(OwnershipDependencies {
                        store: ownership_store_for_wiring,
                        audit: ownership_audit,
                        factory,
                        room: Arc::new(LiveCapacity::new(live_conversations)),
                    })
                },
                stop_children_on_parent_stop,
                live_threads,
            )),
            chat_parts: Some(
                crate::conversation::application::ChatPartsWiring::with_agent_pages(move |facts| {
                    let chat_artifacts = Arc::new(nessa_chat_artifacts::ChatArtifacts::new(facts));
                    let parts: Arc<dyn nessa_chat_ports::ChatParts> =
                        if let Some(store) = artifact_store {
                            if let Some(docs) = live_docs {
                                chat_artifacts.bind_live_docs(docs);
                            }
                            chat_artifacts.bind_artifacts(store, incarnation_bytes);
                            chat_artifacts.clone()
                        } else {
                            Arc::new(nessa_chat_ports::DisabledChatParts)
                        };
                    chat_artifacts.bind_folder_files(folder_files_for_artifacts);
                    let mut documents = None;
                    let mut shared_docs = None;
                    let shared_account = pages
                        .as_ref()
                        .and_then(|pages| pages.shared_account.clone());
                    if let (Some(artifacts), Some(docs)) =
                        (chat_artifacts.artifact_store(), chat_artifacts.live_docs())
                    {
                        let mut hub = nessa_gateway_cloud::live_docs::DocHub::new(
                            docs.clone(),
                            Some(people),
                        );
                        if let Some(keys) = doc_person_keys {
                            hub = hub.with_person_keys(keys);
                        }
                        shared_docs = shared_account.map(|account| super::shared_docs::Inputs {
                            account,
                            docs: docs.clone(),
                            names: Arc::new(hub.clone()),
                            artifacts: artifacts.clone(),
                        });
                        documents = Some(hub);
                    }
                    let composed_pages = pages.and_then(|pages| {
                        super::pages::compose(
                            super::pages::Inputs {
                                directory: &pages_directory,
                                accounts: pages.accounts,
                                account_key: pages.account_key,
                                pages_url: pages.pages_url,
                                artifacts: chat_artifacts.clone(),
                                builders_store: pages.builders_store,
                                approvers: pages.approvers,
                            },
                            |ledger| {
                                if let Some(shared) = shared_docs
                                    .and_then(|inputs| super::shared_docs::start(inputs, ledger))
                                {
                                    return super::pages::Shared {
                                        keys: Arc::new(
                                            nessa_gateway_cloud::nessa_cloud::shared_docs::BuilderKeys::new(
                                                shared.documents.keeper.clone(),
                                            ),
                                        ),
                                        content: shared,
                                    };
                                }
                                super::pages::Shared {
                                    keys: Arc::new(PageKeysNotReady),
                                    content: Arc::new(nessa_publish::application::AppsStay),
                                }
                            },
                        )
                    });
                    let agent_pages = composed_pages
                        .as_ref()
                        .map(|composed| composed.agent_pages.clone());
                    *built_chat_sink
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        Some((chat_artifacts, documents, composed_pages));
                    crate::conversation::application::ChatPartsBuilt { parts, agent_pages }
                }),
            ),
            agent_pages: None,
        },
    )
    .map_err(|error| RunError::Agent(error.to_string()))?;
    let (chat_artifacts, documents, composed_pages) = built_chat_out
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
        .expect("chat_parts closure runs during ConversationService::with_wiring");
    if chat_artifacts.live_docs().is_some() {
        let docs_runner = chat_artifacts.clone();
        leader.scheduler().spawn(
            "live_docs_versions",
            Box::pin(async move { docs_runner.run_live_versions().await }),
        );
    }
    service
        .resume_owned_threads()
        .await
        .map_err(|error| RunError::Agent(error.to_string()))?;
    let ownership_snapshot = OwnershipStore::read(ownership_store.as_ref())
        .await
        .map_err(|error| RunError::Agent(format!("ownership read: {error:?}")))?;
    service
        .recover_owned_threads(&ownership_snapshot)
        .await
        .map_err(|error| RunError::Agent(format!("owned thread recovery: {error:?}")))?;
    service
        .recover_parent_stops(&ownership_snapshot)
        .await
        .map_err(|error| RunError::Agent(error.to_string()))?;
    conversation_tools.attach(service.clone());
    conversation_tools.attach_artifacts(chat_artifacts.clone());
    background_tools.attach(service.clone());
    secret_tools.attach(
        service.clone(),
        Box::new(move |secrets| {
            let mut environment = around.clone();
            environment.retain(|(name, _)| secrets.iter().all(|(secret, _)| secret != name));
            environment.extend(secrets);
            Arc::new(ShepherdBackgroundTasks::new(
                processes.clone(),
                environment,
                Arc::new(shepherd::SystemClock),
            ))
        }),
    );
    if let Some(local_team) = &local_team {
        local_team.attach(&service);
    }
    if let Some(sandboxes) = &sandboxes {
        sandboxes.attach(&service);
    }
    if let Some(tools) = issue_tools {
        tools.attach(service.clone());
    }
    if let Some(notes) = issue_notes {
        notes.attach(service.clone(), leader.scheduler().as_ref());
    }
    if let Some(briefs) = issue_briefs {
        briefs.attach(service.clone(), leader.scheduler().as_ref());
    }
    if let Some(tools) = github_tools {
        tools.attach(service.clone());
    }

    if warm_current_keyed {
        warm_ups.push(StartupWarmUp::Current(resolver.clone()));
    }
    Ok(BuiltConversations {
        service,
        artifacts: chat_artifacts,
        channels: channel_file,
        receivers,
        share_grants: metadata.clone(),
        metadata,
        histories: storage,
        attachments: (attachments.service, attachments.reads),
        gateway_agents,
        record_reader,
        catalogue_reader,
        record_watches,
        catalogue_watches,
        agent_probe,
        standard_sign_ins: Some(standard_sign_ins),
        warm_ups,
        mcp,
        mcp_server_settings,
        mcp_authorization,
        resource_route,
        permission_memory,
        cloud: BuiltCloud {
            documents,
            pages: composed_pages,
        },
    })
}

fn setup_error(error: impl std::fmt::Display) -> RunError {
    RunError::Authentication(error.to_string())
}

#[cfg(unix)]
fn environments(root: &Path) -> Environments {
    Environments::new(
        nessa_conversation_stores::infrastructure::in_process_environment(),
        Arc::new(nessa_conversation_stores::infrastructure::FilePlaces::new(
            root,
        )),
    )
}

#[cfg(unix)]
struct ComposedAgentsListing {
    gateway: nessa_gateway_machines::agents::application::GatewayCatalog,
    defaults: Vec<(AgentId, String, bool)>,
    selected: AgentId,
    started_sources: Arc<super::agent::StartedSources>,
}

#[cfg(unix)]
impl ComposedAgentsListing {
    fn new(
        gateway: nessa_gateway_machines::agents::application::GatewayCatalog,
        config: &AgentsConfig,
        configured: &HashSet<AgentId>,
        selected: AgentId,
        keyed_models: &[(AgentId, String)],
        started_sources: Arc<super::agent::StartedSources>,
    ) -> Result<Self, RunError> {
        let defaults = nessa_types::agents::vendors::ids()
            .filter(|agent| configured.contains(agent))
            .map(|agent| {
                let keyed_model = keyed_models
                    .iter()
                    .find(|(keyed_agent, _)| *keyed_agent == agent);
                let default_model = match keyed(agent) {
                    Some(spec) => keyed_model.map(|(_, model)| model.clone()).ok_or_else(|| {
                        RunError::Agent(format!("{} profile missing", spec.descriptor.display_name))
                    })?,
                    None => config
                        .runtime(agent)
                        .map(|runtime| runtime.model.clone())
                        .ok_or_else(|| RunError::Agent("agent runtime missing".into()))?,
                };
                let one_model =
                    keyed(agent).is_some_and(|spec| !spec.launch.model_per_conversation);
                Ok((agent, default_model, one_model))
            })
            .collect::<Result<Vec<_>, RunError>>()?;
        Ok(Self {
            gateway,
            defaults,
            selected,
            started_sources,
        })
    }

    fn compiled_defaults(
        self,
        start: &nessa_catalog::application::CatalogSnapshot,
    ) -> Result<Self, RunError> {
        for (agent, default_model, _) in &self.defaults {
            let provider = super::agent::catalog_provider(*agent, start);
            if start.added_by_override(provider, default_model) {
                return Err(RunError::Agent(format!(
                    "default model {default_model} is added by override.json; a configured default must be a compiled catalog model"
                )));
            }
        }
        Ok(self)
    }
}

#[cfg(unix)]
impl nessa_gateway_machines::agent_programs::AgentsListing for ComposedAgentsListing {
    fn list(
        &self,
        snapshot: &nessa_catalog::application::CatalogSnapshot,
    ) -> Result<AgentsListResult, String> {
        let wire = self.gateway.wire_of(snapshot);
        let models = snapshot.models().models();
        let standard = snapshot.agents().listed().filter_map(|entry| {
            let enabled = entry.standard()?.enabled()?;
            Some((entry.id(), enabled.model.clone(), false))
        });
        let agents = self
            .defaults
            .iter()
            .filter(|(agent, _, _)| snapshot.agents().get(*agent).is_some())
            .cloned()
            .chain(standard)
            .map(|(agent, configured_model, one_model)| {
                let provider = super::agent::catalog_provider(agent, snapshot);
                let default_model = &match snapshot.account_default(agent) {
                    Some(own) if !snapshot.offered(provider, &configured_model) => own.to_owned(),
                    _ => configured_model,
                };
                let options = models
                    .iter()
                    .filter(|model| {
                        model.provider == provider
                            && (!one_model || &model.model_id == default_model)
                            && (&model.model_id == default_model
                                || snapshot.offered(provider, &model.model_id))
                    })
                    .map(|model| {
                        let modes = super::agent::offered_modes(agent, snapshot, &model.model_id);
                        let effort_levels = model
                            .reasoning
                            .as_ref()
                            .map(|reasoning| reasoning.effort_levels.clone())
                            .unwrap_or_default();
                        AgentModelOption {
                            model_id: model.model_id.clone(),
                            display_name: model.display_name.clone(),
                            max_context_window_tokens: u64::from(model.max_context_window_tokens),
                            reasoning: model.reasoning.is_some(),
                            image_input: super::agent::image_limits_for(
                                snapshot,
                                agent,
                                &model.model_id,
                            )
                            .is_some(),
                            approval_modes: modes.into_iter().map(wire_mode_choice).collect(),
                            start_levels: effort_levels
                                .iter()
                                .filter(|level| {
                                    EffortLevel::new((*level).clone())
                                        .is_ok_and(|level| level.starts())
                                })
                                .cloned()
                                .collect(),
                            effort_levels,
                            fast_mode: model.fast_mode,
                        }
                    })
                    .collect::<Vec<_>>();
                if !options.iter().any(|model| &model.model_id == default_model) {
                    return Err(format!(
                        "default model {default_model} missing from {provider} catalog"
                    ));
                }
                Ok(AgentOption {
                    agent: agent.name().into(),
                    default_model: default_model.clone(),
                    models: options,
                    launch_source: wire_started_source(self.started_sources.get(agent)),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let default_agent = agents
            .iter()
            .find(|option| option.agent == self.selected.name())
            .or_else(|| agents.first())
            .map(|option| option.agent.clone())
            .ok_or_else(|| "the catalog lists no configured agent".to_owned())?;
        Ok(AgentsListResult {
            items: agents,
            default_agent,
            native_hooks: serde_json::from_value(
                crate::agents::application::NativeHooksAgent::all()
                    .map(|agent| {
                        (
                            nessa_types::agents::vendors::named_back(agent.name()),
                            serde_json::json!("off"),
                        )
                    })
                    .collect::<serde_json::Map<_, _>>()
                    .into(),
            )
            .map_err(|error| error.to_string())?,
            launch_sources: Vec::new(),
            runtimes: Vec::new(),
            catalog: nessa_gateway_machines::agent_programs::catalog_status(&wire),
            snapshot_id: wire.snapshot_id,
            gateway_epoch: wire.gateway_epoch,
        })
    }
}

#[cfg(unix)]
fn wire_started_source(
    started: crate::agents::application::StartedSource,
) -> nessa_contract_machines::shapes::AgentStartedSource {
    use crate::agents::application::StartedSource;
    use nessa_contract_machines::shapes::AgentStartedSource;
    match started {
        StartedSource::Default => AgentStartedSource::Default,
        StartedSource::Mock => AgentStartedSource::Mock,
        StartedSource::MockMissing => AgentStartedSource::MockMissing,
    }
}

#[cfg(unix)]
fn wire_mode_choice(choice: ApprovalModeChoice) -> WireApprovalModeChoice {
    WireApprovalModeChoice {
        id: match choice.id {
            ApprovalMode::Ask => WireApprovalMode::Ask,
            ApprovalMode::Auto => WireApprovalMode::Auto,
            ApprovalMode::Full => WireApprovalMode::Full,
        },
        name: choice.name.into(),
        description: choice.description.into(),
    }
}

struct LocalAdmin {
    store: Arc<SignInStore>,
    inventory: Option<Arc<dyn FenceCapture>>,
}
impl nessa_auth::application::credential_admin::WindowCredentials for LocalAdmin {
    fn issue_window<'a>(
        &'a self,
        request: nessa_auth::application::credential_admin::IssueWindowRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError> {
        let store = self.store.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || {
                store.issue_window(
                    request.credential_id,
                    &request.minter_credential_id,
                    &SystemClock,
                    request.lifetime_seconds,
                )
            })
            .await
            .map_err(|_| CredentialAdminError::Unavailable)?
            .map_err(CredentialAdminError::from)
        })
    }
}
impl CredentialAdmin for LocalAdmin {
    fn issue<'a>(
        &'a self,
        request: IssueCredentialRequest,
    ) -> PortFuture<'a, IssueCredentialOutcome, CredentialAdminError> {
        let store = self.store.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || store.issue_sync(request))
                .await
                .map_err(|_| CredentialAdminError::Unavailable)?
                .map_err(CredentialAdminError::from)
        })
    }
    fn list<'a>(
        &'a self,
        request: ListCredentialsRequest,
    ) -> PortFuture<'a, CredentialListing, CredentialAdminError> {
        let store = self.store.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || store.listing_sync(&request))
                .await
                .map_err(|_| CredentialAdminError::Unavailable)?
                .map_err(CredentialAdminError::from)
        })
    }
    fn revoke<'a>(
        &'a self,
        request: RevokeCredentialRequest,
    ) -> PortFuture<'a, RevokeCredentialOutcome, CredentialAdminError> {
        let store = self.store.clone();
        let inventory = self.inventory.clone();
        Box::pin(async move {
            let runtime = tokio::runtime::Handle::current();
            let outcome =
                nessa_telemetry::blocking(move || runtime.block_on(store.revoke(request)))
                    .await
                    .map_err(|_| CredentialAdminError::Unavailable)??;
            if let Some(inventory) = inventory {
                if let Err(error) = inventory.capture().await {
                    tracing::warn!(
                        ?error,
                        "the deletion inventory was not updated after a credential revocation"
                    );
                }
            }
            Ok(outcome)
        })
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/local_auth.rs"]
mod tests;

#[cfg(unix)]
fn child_program() -> io::Result<PathBuf> {
    std::env::current_exe()
}

#[cfg(unix)]
fn cloud_box_host() -> Option<LocalBoxHost> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var_os("NESSA_CLOUD_BOX_HOST").map(|root| LocalBoxHost::new(root.into()))
}

#[cfg(unix)]
fn test_boxes() -> Result<Option<TestBoxes>, RunError> {
    let at = std::env::var_os("NESSA_TEST_BOXES");
    TestBoxes::of(cfg!(debug_assertions), at.as_deref())
        .map_err(|error| setup_error(format!("NESSA_TEST_BOXES can't be read: {error}")))
}

#[cfg(unix)]
fn boat_app() -> BoatApp {
    let Some(path) = std::env::var_os("NESSA_BOAT_APP") else {
        return BoatApp::released();
    };
    match std::fs::read(&path).map(|bytes| BoatApp::parse(&bytes)) {
        Ok(Ok(app)) => app,
        Ok(Err(problem)) => {
            tracing::error!(
                ?problem,
                "NESSA_BOAT_APP does not describe a Boat app; using the released one"
            );
            BoatApp::released()
        }
        Err(error) => {
            tracing::error!(%error, "NESSA_BOAT_APP could not be read; using the released one");
            BoatApp::released()
        }
    }
}

struct LaunchBillings {
    credentials: Arc<LaunchedAgentCredentials>,
    team_egress: bool,
}

impl AgentBillings for LaunchBillings {
    fn billing(
        &self,
        conversation: Option<&ConversationId>,
        owner: &Owner,
        agent: AgentId,
    ) -> Result<AgentBilling, AccessError> {
        let billed = |kind: Option<AgentCredentialKind>| match kind {
            Some(AgentCredentialKind::ApiKey) => AgentBilling::ApiKey,
            Some(AgentCredentialKind::OAuthToken) | None => AgentBilling::Subscription,
        };
        if let Some(started) = conversation.and_then(|conversation| {
            self.credentials
                .started_with(&conversation.to_string(), agent)
        }) {
            return Ok(billed(started));
        }
        if self.team_egress
            && matches!(owner.subject(), OwnerRef::Group(_))
            && LaunchAgent::of(agent).is_some()
        {
            return Ok(AgentBilling::ApiKey);
        }
        match self.credentials.read(agent) {
            Ok(credential) => Ok(billed(credential.map(|credential| credential.kind()))),
            Err(_) => Err(AccessError::Unavailable),
        }
    }
}

fn live_closure(
    file: &Arc<RegistryFile>,
) -> Arc<dyn nessa_auth::application::group_admin::GroupClosureReader> {
    Arc::new(LiveClosure(Arc::downgrade(file)))
}

struct LiveClosure(std::sync::Weak<RegistryFile>);

impl nessa_auth::application::group_admin::GroupClosureReader for LiveClosure {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &nessa_auth::domain::PrincipalId,
    ) -> Result<
        nessa_auth::application::group_admin::GroupClosure,
        nessa_auth::application::ports::AccessError,
    > {
        let file = self
            .0
            .upgrade()
            .ok_or(nessa_auth::application::ports::AccessError::Unavailable)?;
        GroupStore::new(file).closure(organization, principal)
    }
}

fn agent_accounts(
    directory: &std::path::Path,
    credentials: CredentialNamespace,
    catalog: Arc<dyn nessa_catalog::application::CatalogReader>,
    #[cfg(unix)] host: super::host_adapter::HostLaunch,
) -> Result<Arc<nessa_gateway_machines::agents::application::AgentAccounts>, RunError> {
    use nessa_gateway_machines::agents::application::{
        gateway_run, AdmissionParts, AgentAccounts, ProcessGroups,
    };
    use nessa_gateway_machines::agents::infrastructure::accounts::{
        agent_accounts_path, CedarAgentAccountPolicy, DiskAccountFolders, KeychainAccountKeys,
        RandomAccountIds, SqliteAgentAccounts, SystemProcessGroups,
    };
    let unavailable = |_| RunError::Agent("the agent accounts store could not be opened".into());
    let store = SqliteAgentAccounts::open(&agent_accounts_path(directory)).map_err(unavailable)?;
    let policy = CedarAgentAccountPolicy::new()
        .map_err(|_| RunError::Agent("the agent account policy did not validate".into()))?;
    let accounts = AgentAccounts::new(
        Box::new(store.clone()),
        Box::new(policy),
        Box::new(DiskAccountFolders::new(directory)),
        Box::new(RandomAccountIds),
        catalog,
        AdmissionParts {
            records: Box::new(store),
            groups: Box::new(SystemProcessGroups),
            gateway_run: gateway_run(SystemProcessGroups.boot(), &Uuid::new_v4().to_string()),
            now_ms: || {
                nessa_timer::clock::wall_now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| {
                        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
                    })
            },
        },
    )
    .with_keys(Arc::new(KeychainAccountKeys::new(credentials)))
    .with_removal(
        Arc::new(nessa_gateway_machines::agents::application::NoIdleHarnesses),
        Arc::new(crate::infrastructure::ProcessAccountSignOut),
    );
    #[cfg(unix)]
    let accounts = accounts.with_programs(Arc::new(host));
    accounts
        .start()
        .map_err(|_| RunError::Agent("the agent accounts start could not run".into()))?;
    let accounts = Arc::new(accounts);
    let owed = accounts
        .removals_left()
        .map_err(|_| RunError::Agent("the agent accounts store could not be read".into()))?;
    for (agent, id) in owed {
        let accounts = accounts.clone();
        std::thread::Builder::new()
            .name("account-removal".into())
            .spawn(move || {
                if let Err(error) = accounts.finish_removal(agent, &id) {
                    tracing::warn!(
                        agent = agent.name(),
                        ?error,
                        "an account's removal stopped; the next start carries it on"
                    );
                }
            })
            .map_err(|_| RunError::Agent("an account removal could not start".into()))?;
    }
    Ok(accounts)
}

fn prepare_terminal_runtime(
    namespace: &Path,
    helper: Option<PathBuf>,
    host: &Arc<crate::terminal::SystemTerminalHost>,
) -> Option<Arc<crate::terminal::TerminalHub>> {
    match crate::terminal::prepared_engine(namespace, helper) {
        Ok(engine) => {
            let hub = crate::terminal::TerminalHub::with_resume(
                Some(engine),
                Arc::new(crate::terminal::SystemTerminalClock),
                Some(crate::terminal::ResumeParts {
                    store: Arc::new(crate::terminal::FileResumeStore::new(
                        namespace.join("terminals"),
                    )),
                    processes: Arc::new(crate::terminal::SystemProcesses),
                }),
            );
            if hub.restore_when_ready(std::time::Duration::from_secs(2)) {
                let resumed = hub.resume_saved(host.as_ref());
                if resumed > 0 {
                    tracing::info!(resumed, "terminal programs resumed after restart");
                }
            } else {
                let later = Arc::clone(&hub);
                let later_host = Arc::clone(host);
                let _ = std::thread::Builder::new()
                    .name("terminal-restore".into())
                    .spawn(move || {
                        if later.restore_when_ready(std::time::Duration::from_secs(24 * 60 * 60)) {
                            let resumed = later.resume_saved(later_host.as_ref());
                            if resumed > 0 {
                                tracing::info!(resumed, "terminal programs resumed after restart");
                            }
                        }
                    });
            }
            Some(hub)
        }
        Err(unavailable) => {
            tracing::warn!(
                reason = unavailable.reason(),
                detail = %unavailable,
                "terminals unavailable at startup"
            );
            None
        }
    }
}

fn bind_restored_catalogue_owner(
    store: &SignInStore,
    namespace: &Path,
    live: &Path,
    hosted_identity_configured: bool,
    artifacts: Option<&nessa_artifacts::infrastructure::SqlArtifactRecords>,
) -> Result<(), RunError> {
    if !nessa_server_backup::serving_restore::restore_install_matches(namespace, live) {
        return Ok(());
    }
    match store.catalogue_owner() {
        Ok((organization_id, principal_id)) => {
            nessa_server_backup::serving_restore::bind_installed_owner(
                namespace,
                &organization_id,
                &principal_id,
                artifacts,
            )
            .map_err(|error| {
                RunError::Restore(format!(
                    "restored conversations were not bound to this owner: {error}"
                ))
            })
        }
        Err(LocalStoreError::NotInitialized) if hosted_identity_configured => {
            tracing::info!(
                "skipping local owner rebinding for restored conversations on hosted registry without a local owner",
            );
            artifacts
                .map_or(Ok(()), |artifacts| {
                    nessa_server_backup::serving_restore::settle_restored_artifacts(
                        namespace, artifacts, None,
                    )
                })
                .map_err(|error| {
                    RunError::Restore(format!("restored artifacts were not settled: {error}"))
                })
        }
        Err(error) => Err(RunError::Authentication(format!(
            "the local owner could not be read: {error}"
        ))),
    }
}

struct AdmissionAccess<A: ?Sized>(Arc<A>);
impl<A: nessa_auth::application::ports::AccessReader + ?Sized>
    nessa_auth::application::ports::AccessReader for AdmissionAccess<A>
{
    fn read<'a>(
        &'a self,
        credential: &'a nessa_auth::domain::CredentialId,
    ) -> nessa_auth::application::ports::PortFuture<
        'a,
        nessa_auth::application::ports::AccessSnapshot,
    > {
        if nessa_eval_control::flag(nessa_eval_control::Flag::AccessUnavailable) {
            return Box::pin(async {
                Err(nessa_auth::application::ports::AccessError::Unavailable)
            });
        }
        self.0.read(credential)
    }
}

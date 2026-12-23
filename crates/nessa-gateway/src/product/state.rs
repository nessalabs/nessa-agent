use super::admission::Admission;
use super::operational_limits::OperationalLimits;
use super::turn_timing::TurnTimings;
use crate::agents::application::{AgentProbe, AgentReadinessCache};
use crate::agents::infrastructure::NativeHooksPreferences;
use crate::attachments::http::UploadRoute;
use crate::conversation::application::{
    CatalogueReadSource, ConversationAccessPolicyEvaluator, ConversationMetadataReader,
    ConversationRepository, ConversationService, McpAppAudit, OwnerPhonePolicyEvaluator,
    OwnerPhoneReceiverAuthority, ReceiverAuthority, RecordReadSource, RememberedRules,
    ReviewNoticeAuditor, ShareGrants, WatchCatalogue, WatchRecords,
};
pub use crate::core::limit_log::note_limit;
use crate::mcp_servers::{
    application::McpServerSettings, entrypoint::http::ResourceRoute,
    infrastructure::ResourceTicketStore,
};
use crate::providers::Probe;
use crate::timer::clock;
use crate::webhooks::infrastructure::WebhookRuntime;
use axum::extract::FromRef;
use nessa_attachments::{
    application::{AttachmentService, HeldReads},
    entrypoint::socket::SocketUploads,
};
use nessa_auth::application::owner_moves::OwnerMoves;
use nessa_auth::{
    application::{
        credential_admin::CredentialAdmin,
        group_admin::{GroupAdmin, OwnerWorkStores},
        pairing::OwnerPhonePurposeSource,
        ports::{AccessReader, Clock, CredentialVerifier, PolicyEvaluator},
    },
    domain::{AudienceId, OrganizationId, Owner, Resource, ResourceId},
};
use nessa_device_pairing::application::NativeLinking;
use nessa_device_pairing::infrastructure::PairingOwnerCommands;
use nessa_mcp_authorization::application::team_owner::TeamConnectorOwner;
use nessa_mcp_authorization::infrastructure::central_callback::ConsentCallbackHost;
use nessa_peer_gateways::infrastructure::PeerCommands;
use nessa_protocol::clock::Clock as UptimeClock;
use nessa_protocol::conversation::fence_capture::FenceCapture;
use nessa_protocol::product::generated::AgentsListResult;
use nessa_telemetry::Runs;
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

/// The receiver bindings, ownership and read grants a paired device's reads
/// are admitted by.
pub type PassiveReadAuthorities = (
    Arc<dyn ReceiverAuthority>,
    Arc<dyn ConversationRepository>,
    Arc<dyn ShareGrants>,
);

/// The process's one wall timeline, the one every agent's `dueAtMs` is
/// promised on (`nessa_sdk::infrastructure::clock::process_unix_ms`).
struct ProcessTimeline;
impl Clock for ProcessTimeline {
    fn unix_milliseconds(&self) -> u64 {
        nessa_sdk::infrastructure::clock::process_unix_ms()
    }
}

/// Dependencies and trusted gateway selectors for the product route.
///
/// This state is constructed only in composition.
#[derive(Clone)]
pub struct ProductRouteState {
    /// One capacity pool per lane; which lane a method waits in is the
    /// manifest's, how many permits it holds [`OperationalLimits`]'s.
    pub admission: Admission,
    pub follow_name: Arc<nessa_gateway_follows::GatewayName>,
    /// Becomes true once host cleanup begins. Every authenticated socket
    /// then closes `temporary_unavailable`, so a client reconnects after the
    /// restart instead of reading from a gateway that is stopping.
    pub closing: Arc<tokio::sync::watch::Sender<bool>>,
    /// Held through each `server.drain` and `server.reopen`, so a reopen
    /// sent after a drain whose answer was lost waits for that drain and
    /// then undoes it, instead of finding nothing to release and letting
    /// the drain close admission after it.
    pub(crate) drains: Arc<tokio::sync::Mutex<()>>,
    pub settings: SessionSettings,
    /// Admission counts and the cold-read budget. `admission` is built from
    /// it; a socket reads its slot sizes from it too.
    pub limits: OperationalLimits,
    pub(crate) runs: Runs,
    pub gateway: Resource,
    pub audience: AudienceId,
    pub verifier: Arc<dyn CredentialVerifier>,
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
    /// Send-to-first-token samples written under the log directory. Quiet
    /// until composition points it at that file. Nothing leaves the machine.
    pub local_timings: Arc<TurnTimings>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub uptime_clock: Arc<dyn UptimeClock>,
    /// The time a conversation view tells a client, which it measures every
    /// deadline's `dueAtMs` against. It reads the timeline the agents' review
    /// deadlines are promised on, not [`Self::clock`]: the two answer the
    /// same question only until the operating system corrects its wall clock.
    pub view_clock: Arc<dyn Clock>,
    pub agent_readiness: Arc<AgentReadinessCache>,
    // Each feature's dependencies, grouped by the methods that use them. A
    // field is `None` where composition did not set that feature up, and its
    // methods then answer `*_not_configured` or `*_unavailable`.
    pub browser: BrowserRoutes,
    pub owner_phone: OwnerPhoneRoutes,
    pub conversation: ConversationRoutes,
    pub reads: ReadRoutes,
    pub agents: AgentRoutes,
    pub files: FileRoutes,
    pub mcp: McpRoutes,
    pub linking: LinkingRoutes,
    pub machines: MachineRoutes,
    pub accounts: AccountRoutes,
    pub terminals: TerminalRoutes,
    pub live_docs: Option<crate::live_docs::DocHub>,
    pub(crate) provider_probe: Option<Arc<Probe>>,
    pub(crate) github_provider: Option<Arc<crate::providers::github_host::BuiltInGithub>>,
    #[cfg(test)]
    pub(crate) provider_slots: Option<Arc<dyn crate::providers::slots::ProviderSlots>>,
    pub(crate) slot_pages: Option<Arc<std::sync::Mutex<crate::providers::slot_pages::SlotPages>>>,
    /// Issues (`issue.*`, nessa-agent#1540). Without it every method answers
    /// `issues_unavailable`.
    pub issues: Option<Arc<nessa_issues::application::IssuesService>>,
    pub(crate) preview_connections: Option<Arc<dyn super::preview::PreviewConnections>>,
    pub(crate) previews: super::preview::Previews,
}

/// The person's terminals (`terminal.*`). Without a hub every method answers
/// `terminal_unavailable`.
#[derive(Clone, Default)]
pub struct TerminalRoutes {
    pub hub: Option<Arc<crate::terminal::TerminalHub>>,
    /// The machine's folders and login shell, read before a terminal starts.
    pub host: Option<Arc<dyn crate::terminal::TerminalHost>>,
}

/// The browser sign-in a socket or HTTP request arrived with, and the
/// store that remembers browser sessions.
#[derive(Clone, Default)]
pub struct BrowserRoutes {
    pub sessions: Option<Arc<dyn crate::browser_session::application::SessionStore>>,
    pub login_codes: Arc<crate::browser_session::application::LoginCodes>,
    pub session_id: Option<String>,
    pub session_origin: Option<String>,
    /// On a hosted organization gateway, which identity provider signs
    /// people in, as `GET /.well-known/nessa-identity` publishes it.
    pub hosted_sign_in: Option<Arc<nessa_auth::application::identity_verifier::SignInDescriptor>>,
    pub served: crate::core::served_origin::ServedOrigin,
}

#[derive(Clone)]
pub struct HostedPeopleRoutes {
    pub people: Arc<dyn nessa_auth::application::hosted_people::HostedPeople>,
    pub source: nessa_auth::application::identity_verifier::MembershipSource,
    pub epoch: u64,
}

/// How the owner's own phone is told apart and what it may reach.
#[derive(Clone)]
pub struct OwnerPhoneRoutes {
    pub purpose: Arc<dyn OwnerPhonePurposeSource>,
    pub policy: Arc<dyn OwnerPhonePolicyEvaluator>,
    pub receivers: Option<Arc<dyn OwnerPhoneReceiverAuthority>>,
}

/// Conversations and what a turn answers to: the service, remembered
/// permission rules, and the deletion inventory an unshare reconciles.
#[derive(Clone, Default)]
pub struct ConversationRoutes {
    pub service: Option<Arc<ConversationService>>,
    /// Remembered permission rules, and the board a waiting review notifies.
    pub permission_rules: Option<Arc<dyn RememberedRules>>,
    /// Reconciles the deletion inventory after `conversation.unshare`.
    /// Absent, the grant is still revoked.
    pub fence_capture: Option<Arc<dyn FenceCapture>>,
}

/// What a passive read or a subscription reads without opening an Agent,
/// and what decides a paired party's access to it.
#[derive(Clone, Default)]
pub struct ReadRoutes {
    /// What wakes a subscription: committed record changes and changes to
    /// an owner's catalogue.
    pub record_watches: Option<Arc<dyn WatchRecords>>,
    pub catalogue_watches: Option<Arc<dyn WatchCatalogue>>,
    /// Passive reads use these independent authorities without opening an Agent.
    /// The read grants are also what every socket read asks for a paired
    /// device (`read_access`).
    pub passive_read: Option<PassiveReadAuthorities>,
    /// Checked metadata dependency for review notices; composed with passive reads.
    pub review_metadata: Option<ConversationMetadataReader>,
    /// Admitted policy evidence outlives its publisher and precedes UI disclosure.
    /// Host cleanup fences this shared owner and observes its admitted selections.
    pub review_auditor: Option<Arc<ReviewNoticeAuditor>>,
    /// What decides a paired party's access to a conversation or a
    /// catalogue; set with `passive_read`.
    pub conversation_access: Option<Arc<dyn ConversationAccessPolicyEvaluator>>,
    pub catalogue_source: Option<Arc<dyn CatalogueReadSource>>,
    pub record_source: Option<Arc<dyn RecordReadSource>>,
    pub(super) mounted_record_carrier: Option<super::native::MountedRecordCarrier>,
    /// The local catalogue's owner, from the credential registry. A granted
    /// chat is that owner's. Absent, the peer cache is not shown.
    pub(crate) catalogue_owner: Option<Owner>,
}

#[derive(Clone, Default)]
pub struct AgentRoutes {
    pub runtimes: crate::agents::application::SharedHostRuntimes,
    pub rechecks: Arc<crate::agents::application::RecheckCommands>,
    pub gateway_catalog: crate::agents::application::GatewayCatalog,
    pub catalog: Option<Arc<dyn crate::product::agents_listing::AgentsListing>>,
    /// Claude and Codex native-hook choices. None when this route has no
    /// conversation directory. OpenCode is not in the store.
    pub native_hooks: Option<Arc<NativeHooksPreferences>>,
    /// Which program each agent starts from at the next gateway start.
    pub launch_sources: Option<Arc<crate::agents::infrastructure::LaunchSourcePreferences>>,
    pub enablements: Option<Arc<crate::agents::application::EnablementCommands>>,
    /// The run's own restart, which `agents.applyLaunchSources` schedules.
    /// None where the gateway cannot start itself again.
    pub restart: Option<Arc<crate::core::self_restart::SelfRestart>>,
    /// One `agents.applyLaunchSources` at a time from its check of the held
    /// restart to holding it, so two attempts of one command cannot both
    /// find it unheld and both write a requested record.
    pub restart_commands: Arc<tokio::sync::Mutex<()>>,
    /// The registry's principal kinds, for the native-hooks audit. None in a
    /// route that has no registry; a change then records `unknown`.
    pub caller_kinds: Option<Arc<dyn crate::agents::application::CallerKindSource>>,
    /// The account registry, for `agentAccount.*`.
    pub accounts: Option<Arc<crate::agents::application::AgentAccounts>>,
    pub standard_sign_ins: Option<Arc<crate::agents::application::StandardSignIns>>,
}

/// Attachments: uploads in pieces, and held files read back.
#[derive(Clone, Default)]
pub struct FileRoutes {
    pub attachments: Option<AttachmentService>,
    /// Where `artifact.read` reads a held file back, over the same store.
    pub held_reads: Option<HeldReads>,
    /// Uploads `attachment.write` is receiving in pieces, gateway-wide, so a
    /// piece is taken whichever connection it arrives on.
    pub socket_uploads: SocketUploads,
}

/// Stored MCP servers, their remote authorization, and the MCP App
/// resources held behind tickets.
#[derive(Clone, Default)]
pub struct McpRoutes {
    /// The MCP App resources held behind tickets: issued by the conversation
    /// service, redeemed at `GET /mcp-resources`, which records each
    /// redemption in the audit beside it before serving. `None` when no MCP server is
    /// composed, and then that route answers every ticket `404`.
    pub resource_tickets: Option<(Arc<ResourceTicketStore>, Arc<dyn McpAppAudit>)>,
    /// What `mcpServers.list`, `.save`, `.remove` and `.inspect` manage;
    /// `None` where this gateway holds no live MCP server set — not Unix, no
    /// agents configured, or MCP off this run because its relay socket could
    /// not be bound, a path was not UTF-8 or no key for its digests could be
    /// drawn — which they answer `mcp_servers_not_configured`.
    pub settings: Option<Arc<McpServerSettings>>,
    /// Remote MCP authorization. `None` when this gateway is not managing
    /// stored servers. `mcpServers.authorize` and `mcpServers.revoke` use it.
    pub authorization: Option<Arc<nessa_mcp_authorization::application::AuthorizationOwner>>,
    pub team: Option<Arc<TeamConnectorOwner>>,
    pub consent_host: Option<Arc<dyn ConsentCallbackHost>>,
    pub github_app: Option<Arc<crate::github::application::AppRegistrations>>,
    pub github_tokens: Option<Arc<dyn crate::github::application::GithubInstallationTokens>>,
}

/// Pairing devices and peers, native linking, and the web tunnel.
#[derive(Clone, Default)]
pub struct LinkingRoutes {
    /// Owner pairing commands, composed only when `config.json` names a native
    /// listen address. `None` answers every pairing method
    /// `pairing_not_configured`.
    pub commands: Option<Arc<PairingOwnerCommands>>,
    /// Turns native linking on or off (`pairing.setLinking`), composed
    /// whether or not it is on now. `None` — not Unix — answers
    /// `pairing_unavailable`.
    pub native_linking: Option<Arc<dyn NativeLinking>>,
    /// The web tunnel this run serves (`pairing.tunnel`, `server.reach`).
    /// `None` when it runs none.
    pub tunnel: Option<nessa_device_pairing::tunnel::application::TunnelView>,
    pub relay: Option<nessa_protocol::relay::RelayAddress>,
    /// Paired devices' tunnel secrets. `None` when this gateway does not pair devices.
    pub tunnel_secrets:
        Option<std::sync::Arc<dyn nessa_device_pairing::tunnel::application::DeviceTunnelSecrets>>,
    /// This gateway's peer commands, composed with native pairing: a peer is
    /// enrolled with the native key. `None` answers every peer method
    /// `peer_not_configured`.
    pub peers: Option<Arc<PeerCommands>>,
    /// Granted chats, read from the peer cache. Composition injects the
    /// adapter. `None` shows no shared chats.
    pub shared_chats: Option<Arc<dyn super::shared_chat::SharedChats>>,
}

/// The hub's devices, the default device, and channel workspaces.
#[derive(Clone, Default)]
pub struct MachineRoutes {
    /// The hub's devices (`devices.list`). `None` answers
    /// `devices_unavailable`.
    pub devices: Option<Arc<nessa_gateway_machines::devices::application::Devices>>,
    #[cfg(unix)]
    pub workspaces: Option<Arc<nessa_gateway_machines::workspaces::application::Workspaces>>,
    #[cfg(unix)]
    pub cloud_boxes: Option<Arc<nessa_gateway_machines::workspaces::application::CloudBoxes>>,
    pub compute: Option<Arc<crate::compute::application::ComputeDesk>>,
    pub cloud_aws: Option<Arc<nessa_aws_setup::application::Desk>>,
    pub remote_gateways: Option<Arc<crate::remote_gateways::application::RemoteGateways>>,
}

/// Credentials and accounts: credential admin, webhooks, GitHub, voice and
/// the vault.
#[derive(Clone, Default)]
pub struct AccountRoutes {
    /// The session journal: sign-ins, refusals, ends and denied calls of
    /// every session. `None` journals nothing and admits no guest.
    pub sessions: Option<Arc<dyn nessa_auth::application::session::SessionJournal>>,
    pub admin: Option<Arc<dyn CredentialAdmin>>,
    pub windows: Option<Arc<dyn nessa_auth::application::credential_admin::WindowCredentials>>,
    /// The organization's groups (`group.*`). `None` answers
    /// `group_store_unavailable`.
    pub groups: Option<Arc<dyn GroupAdmin>>,
    pub people: Option<Arc<dyn nessa_auth::application::people_admin::PersonAdmin>>,
    pub hosted_people: Option<HostedPeopleRoutes>,
    pub budgets: Option<Arc<super::budgets::BudgetRoutes>>,
    pub usage: Option<Arc<super::usage::UsageRoutes>>,
    pub model_accounts: Option<Arc<super::model_accounts::ModelAccountRoutes>>,
    /// Every store that can own work, asked before a group is deleted.
    pub group_resources: Option<OwnerWorkStores>,
    /// The registry's admission fence: held while work is given to a group,
    /// so no membership change, disable or group delete lands in between.
    pub group_admission: Option<Arc<dyn nessa_auth::application::ports::AccessAdmission>>,
    pub webhooks: Option<Arc<WebhookRuntime>>,
    /// The GitHub sign-in (`github.*`). `None` — no agents run here —
    /// answers `github_not_configured`.
    pub github: Option<Arc<super::GithubRoutes>>,
    /// The voice key and calls (`voice.*`). `None` answers
    /// `voice_not_configured`.
    pub voice: Option<Arc<crate::voice::application::VoiceCalls>>,
    pub nessa_cloud: Option<Arc<crate::nessa_cloud::application::NessaCloudConnections>>,
    pub nessa_cloud_directory:
        Option<Arc<crate::nessa_cloud::directory::application::NessaCloudDirectory>>,
    pub pages: Option<Arc<nessa_publish::application::Pages>>,
    pub nessa_cloud_hooks:
        Option<Arc<crate::nessa_cloud::webhooks::application::NessaCloudWebhooks>>,
    pub page_builders: Option<Arc<super::PageBuilderRoutes>>,
    pub account_key: Option<Arc<super::AccountKeyRoutes>>,
    pub copies: Option<Arc<crate::nessa_cloud::copies::application::CopyKeeper>>,
    pub nessa_cloud_usage: Option<Arc<crate::nessa_cloud::usage::CloudUsageReader>>,
    /// The owner's installed apps (`apps.starter` … `apps.uninstall`).
    /// `None` answers `apps_not_configured`.
    pub apps: Option<Arc<crate::installed_apps::application::InstalledApps>>,
    /// This socket's held app transfers (`apps.transfer*`), attached when
    /// the connection opens and ended with it. `None` holds none.
    pub app_transfers: Option<Arc<std::sync::Mutex<crate::installed_apps::transfer::Transfers>>>,
    /// Shared vault; each socket attaches a distinct non-owning lease.
    pub vault: Option<Arc<super::VaultRoutes>>,
    pub vault_lease: Option<nessa_vault::application::Lease>,
    pub org: Option<Arc<crate::org_attest::application::OrgAttest>>,
    pub enterprise: Option<Arc<nessa_enterprise::link::application::LinkedOrganization>>,
    pub org_rules: Option<Arc<dyn nessa_auth::application::org_publication::OrganizationRegistry>>,
    pub guests: Option<Arc<GuestRoutes>>,
    pub bridges: Option<Arc<crate::guest_bridge::application::GuestBridges>>,
    pub visitor: Option<Arc<super::visitor::VisitorRuntime>>,
}

pub trait GatewayProver: Send + Sync {
    fn prove(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        person: &nessa_auth::domain::PrincipalId,
        proved_at_ms: u64,
    ) -> Option<[u8; 64]>;
}

pub struct GuestRoutes {
    pub prover: Arc<dyn GatewayProver>,
    pub roster: Arc<nessa_auth::adapters::guest_roster::GuestRoster>,
    pub this_gateway: nessa_auth::domain::pairing::DeviceKey,
    pub organization: nessa_auth::domain::OrganizationId,
    pub calls: Arc<dyn nessa_auth::application::session::GuestCallPolicy>,
}

impl FromRef<ProductRouteState> for Arc<AgentReadinessCache> {
    fn from_ref(state: &ProductRouteState) -> Self {
        state.agent_readiness.clone()
    }
}

/// The upload route is given the attachment service and nothing else. It
/// authenticates nobody, so it must not be able to reach a verifier, a policy,
/// or a conversation: a ticket the socket issued is all it acts on.
impl FromRef<ProductRouteState> for UploadRoute {
    fn from_ref(state: &ProductRouteState) -> Self {
        UploadRoute::new(state.files.attachments.clone())
    }
}

/// The resource route is given the ticket store and nothing else, for the
/// same reason as the upload route: a ticket is all it acts on.
impl FromRef<ProductRouteState> for ResourceRoute {
    fn from_ref(state: &ProductRouteState) -> Self {
        ResourceRoute::new(state.mcp.resource_tickets.clone())
    }
}

impl FromRef<ProductRouteState> for crate::agents::application::GatewayCatalog {
    fn from_ref(state: &ProductRouteState) -> Self {
        state.agents.gateway_catalog.clone()
    }
}

impl FromRef<ProductRouteState> for crate::core::served_origin::ServedOrigin {
    fn from_ref(state: &ProductRouteState) -> Self {
        state.browser.served.clone()
    }
}

/// Typed dependencies selected once by the server composition root.
pub struct ProductDependencies {
    /// Verifies opaque proof and resolves a Nessa credential binding.
    pub verifier: Arc<dyn CredentialVerifier>,
    /// Reads a coherent current credential and membership snapshot.
    pub access: Arc<dyn AccessReader>,
    /// Absolute time for expiry checks; never replaced by the uptime fixture.
    pub clock: Arc<dyn Clock>,
    /// Embedded policy engine constructed and validated once at startup.
    pub policy: Arc<dyn PolicyEvaluator>,
    /// Canonical current proof classification, independent of native listener configuration.
    /// Unavailable evidence is a refusal; it cannot become an ordinary owner.
    pub owner_phone_purpose: Arc<dyn OwnerPhonePurposeSource>,
    /// Additional first-party phone method/target policy, constructed before serving.
    pub owner_phone_policy: Arc<dyn OwnerPhonePolicyEvaluator>,
    /// Original receiver holding, independently composed from optional read services.
    /// None is unavailable for a genuine phone purpose, never ordinary owner access.
    pub owner_phone_receivers: Option<Arc<dyn OwnerPhoneReceiverAuthority>>,
    /// Existing server clock used only to report health uptime.
    pub uptime_clock: Arc<dyn UptimeClock>,
    pub agent_probe: Arc<dyn AgentProbe>,
}

impl ProductRouteState {
    /// Begin host cleanup: every authenticated socket closes
    /// `temporary_unavailable` ([`Self::closed`]).
    pub fn close_sockets(&self) {
        self.closing.send_replace(true);
    }

    /// Resolves once [`Self::close_sockets`] has been called, at once if it
    /// already was.
    pub async fn closed(&self) {
        let mut closing = self.closing.subscribe();
        let _ = closing.wait_for(|closing| *closing).await;
    }

    /// Admit no more `mcpServers.save`, `.remove` or `.inspect` — each later
    /// one answers `mcp_servers_stopping` — and stop the inspections under
    /// way now, as cleanup begins rather than after the conversations drain
    /// ([`McpServerSettings::close`]). The changes admitted run on until the
    /// MCP stop drains them before the servers stop
    /// ([`McpServerSettings::shutdown`]).
    pub fn close_mcp_server_admission(&self) {
        if let Some(settings) = &self.mcp.settings {
            settings.close();
        }
    }

    /// Bind trusted gateway ownership and audience to an isolated dependency scope.
    pub fn new(
        gateway_id: ResourceId,
        gateway_organization_id: OrganizationId,
        audience: AudienceId,
        dependencies: ProductDependencies,
    ) -> Self {
        let limits = OperationalLimits::small();
        Self {
            settings: SessionSettings::default(),
            limits,
            runs: Runs::default(),
            admission: Admission::new(limits),
            follow_name: Arc::new(
                nessa_gateway_follows::GatewayName::new(uuid::Uuid::new_v4().simple().to_string())
                    .expect("a random name has letters and digits"),
            ),
            closing: Arc::new(tokio::sync::watch::Sender::new(false)),
            drains: Arc::new(tokio::sync::Mutex::new(())),
            gateway: Resource::new(gateway_organization_id, gateway_id),
            audience,
            verifier: dependencies.verifier,
            access: dependencies.access,
            clock: dependencies.clock,
            local_timings: Arc::new(TurnTimings::quiet()),
            policy: dependencies.policy,
            owner_phone: OwnerPhoneRoutes {
                purpose: dependencies.owner_phone_purpose,
                policy: dependencies.owner_phone_policy,
                receivers: dependencies.owner_phone_receivers,
            },
            browser: BrowserRoutes::default(),
            conversation: ConversationRoutes::default(),
            reads: ReadRoutes::default(),
            agents: AgentRoutes::default(),
            files: FileRoutes::default(),
            mcp: McpRoutes::default(),
            linking: LinkingRoutes::default(),
            machines: MachineRoutes::default(),
            accounts: AccountRoutes::default(),
            terminals: TerminalRoutes::default(),
            live_docs: None,
            issues: None,
            provider_probe: None,
            github_provider: None,
            #[cfg(test)]
            provider_slots: None,
            slot_pages: None,
            preview_connections: None,
            previews: Default::default(),
            uptime_clock: dependencies.uptime_clock,
            view_clock: Arc::new(ProcessTimeline),
            agent_readiness: Arc::new(AgentReadinessCache::new(dependencies.agent_probe)),
        }
    }

    /// Supply the gateway's loopback dialer and the worker socket ownership authority.
    pub fn with_preview_connections(
        mut self,
        connections: Arc<dyn super::preview::PreviewConnections>,
    ) -> Self {
        self.preview_connections = Some(connections);
        self
    }

    pub fn with_github_provider(
        mut self,
        github: Arc<crate::providers::github_host::BuiltInGithub>,
    ) -> Self {
        self.github_provider = Some(github);
        self
    }

    pub fn with_provider_probe(mut self, probe: Probe) -> Self {
        self.provider_probe = Some(Arc::new(probe));
        self
    }

    #[cfg(test)]
    pub(crate) fn with_provider_slots(
        mut self,
        slots: Arc<dyn crate::providers::slots::ProviderSlots>,
    ) -> Self {
        self.provider_slots = Some(slots);
        self
    }

    pub(crate) fn probe_for(
        &self,
        session: &nessa_auth::application::session::AuthenticatedSession,
    ) -> Option<&Arc<Probe>> {
        self.provider_probe
            .as_ref()
            .filter(|probe| probe.matches(session))
    }

    /// Serve `issue.*` from `service`.
    pub fn with_issues(mut self, service: Arc<nessa_issues::application::IssuesService>) -> Self {
        self.issues = Some(service);
        self
    }

    /// Serve `terminal.*` from `hub`, starting terminals on `host`.
    pub fn with_terminals(
        mut self,
        hub: Arc<crate::terminal::TerminalHub>,
        host: Arc<dyn crate::terminal::TerminalHost>,
    ) -> Self {
        self.terminals.hub = Some(hub);
        self.terminals.host = Some(host);
        self
    }

    pub fn with_live_docs(mut self, hub: crate::live_docs::DocHub) -> Self {
        self.live_docs = Some(hub);
        self
    }

    pub fn with_browser_sessions(
        mut self,
        store: Arc<dyn crate::browser_session::application::SessionStore>,
    ) -> Self {
        self.browser.sessions = Some(store);
        self
    }

    /// A hosted organization gateway: publish its identity provider.
    pub fn with_hosted_sign_in(
        mut self,
        descriptor: nessa_auth::application::identity_verifier::SignInDescriptor,
        people: HostedPeopleRoutes,
    ) -> Self {
        self.browser.hosted_sign_in = Some(Arc::new(descriptor));
        self.accounts.hosted_people = Some(people);
        self
    }

    pub fn with_served_origin(mut self, served: crate::core::served_origin::ServedOrigin) -> Self {
        self.browser.served = served;
        self
    }

    pub fn with_local_timings(
        mut self,
        store: Arc<dyn super::turn_timing::FirstTokenStore>,
    ) -> Self {
        self.local_timings = Arc::new(TurnTimings::recording(store));
        self
    }

    pub fn with_settings(mut self, settings: SessionSettings) -> Self {
        self.settings = settings;
        self
    }

    pub fn with_runs(mut self, runs: Runs) -> Self {
        self.runs = runs;
        self
    }

    /// Replace the gateway admission and the limits a socket reads.
    /// Called once, from composition, before anything is served.
    pub fn with_limits(mut self, limits: OperationalLimits) -> Self {
        self.admission = Admission::new(limits);
        self.limits = limits;
        self
    }

    /// Bind the concrete retained webhook/ordinary credential command owner.
    pub fn with_webhooks(mut self, runtime: Arc<WebhookRuntime>) -> Self {
        self.accounts.admin = Some(runtime.clone());
        self.accounts.webhooks = Some(runtime);
        self
    }

    /// Register credential lifecycle operations; missing administration fails closed.
    pub fn with_admin(mut self, admin: Arc<dyn CredentialAdmin>) -> Self {
        self.accounts.admin = Some(admin);
        self
    }

    pub fn with_windows(
        mut self,
        windows: Arc<dyn nessa_auth::application::credential_admin::WindowCredentials>,
    ) -> Self {
        self.accounts.windows = Some(windows);
        self
    }

    /// The registry's admission hold, taken while work is given to a group:
    /// a group change waits for it, so the group the write checked is the
    /// group it writes to. A person owner needs none.
    ///
    /// # Errors
    /// `Unavailable` when no registry is bound or it cannot be held.
    pub(super) async fn group_hold(
        &self,
        credential: &nessa_auth::domain::CredentialId,
        owner: &nessa_auth::domain::Owner,
    ) -> Result<
        Option<nessa_auth::application::ports::AccessHold>,
        nessa_auth::application::ports::AccessError,
    > {
        match owner.subject() {
            nessa_auth::domain::OwnerRef::Person(_) => return Ok(None),
            nessa_auth::domain::OwnerRef::Group(_) => {}
        }
        let admission = self
            .accounts
            .group_admission
            .as_ref()
            .ok_or(nessa_auth::application::ports::AccessError::Unavailable)?;
        admission.hold(credential).await.map(Some)
    }

    pub(super) fn owner_moves(&self) -> OwnerMoves {
        self.conversation
            .service
            .as_ref()
            .map_or_else(Default::default, |service| service.owner_moves().clone())
    }

    /// The registry's admission, held for the whole of a change a
    /// membership decides: a membership change, disable or group delete
    /// waits until it is written. `None` on a gateway with no teams, where
    /// no membership but the caller's own can decide anything.
    ///
    /// # Errors
    /// `Unavailable` when the registry cannot be held.
    pub(super) async fn admission_hold(
        &self,
        credential: &nessa_auth::domain::CredentialId,
    ) -> Result<
        Option<nessa_auth::application::ports::AccessHold>,
        nessa_auth::application::ports::AccessError,
    > {
        match &self.accounts.group_admission {
            Some(admission) => admission.hold(credential).await.map(Some),
            None => Ok(None),
        }
    }

    /// What a change a share admits holds from its check to its write, so a
    /// revoke, a membership change or an unlink waits until the change is
    /// written. Every path takes these in one order: the guest roster (a
    /// guest's bound fence), the registry, owner moves (when `moves`), then
    /// the share rows. A guest is asked again under them whether its
    /// session is still current; a registry caller's hold reads its
    /// credential again.
    ///
    /// # Errors
    /// `InvalidCredential` when the caller is no longer current,
    /// `Unavailable` when the registry or the rows cannot be held.
    pub(super) async fn shared_hold(
        &self,
        session: &nessa_auth::application::session::AuthenticatedSession,
        moves: bool,
    ) -> Result<Box<dyn Send>, nessa_auth::application::ports::AccessError> {
        use nessa_auth::application::ports::AccessError;
        let credential = session.context().credential_id();
        let service = self.conversation.service.as_ref();
        if super::socket::is_guest(session) {
            let service = service.ok_or(AccessError::Unavailable)?;
            let registry = service
                .registry_steady()
                .await
                .map_err(|_| AccessError::Unavailable)?;
            let moving = match moves {
                true => Some(service.owner_moves().steady().await),
                false => None,
            };
            let shares = service.shares_steady().await;
            let guests = self
                .accounts
                .guests
                .as_ref()
                .ok_or(AccessError::InvalidCredential)?;
            if guests.roster.current_by_credential(credential).is_none() {
                return Err(AccessError::InvalidCredential);
            }
            return Ok(Box::new((registry, moving, shares)));
        }
        let registry = self.admission_hold(credential).await?;
        let moving = match moves {
            true => Some(self.owner_moves().steady().await),
            false => None,
        };
        let shares = match service {
            Some(service) => Some(service.shares_steady().await),
            None => None,
        };
        Ok(Box::new((registry, moving, shares)))
    }

    /// Register the organization's groups, and every store that can own
    /// work, asked before a group is deleted; without them `group.*` fails
    /// closed.
    pub fn with_groups(
        mut self,
        groups: Arc<dyn GroupAdmin>,
        resources: OwnerWorkStores,
        admission: Arc<dyn nessa_auth::application::ports::AccessAdmission>,
    ) -> Self {
        self.accounts.groups = Some(groups);
        self.accounts.group_resources = Some(resources);
        self.accounts.group_admission = Some(admission);
        self
    }

    pub fn with_people(
        mut self,
        people: Arc<dyn nessa_auth::application::people_admin::PersonAdmin>,
    ) -> Self {
        self.accounts.people = Some(people);
        self
    }

    pub fn with_budgets(mut self, budgets: Arc<super::budgets::BudgetRoutes>) -> Self {
        self.accounts.budgets = Some(budgets);
        self
    }

    pub fn with_usage(mut self, usage: Arc<super::usage::UsageRoutes>) -> Self {
        self.accounts.usage = Some(usage);
        self
    }

    pub fn with_model_accounts(
        mut self,
        accounts: Arc<super::model_accounts::ModelAccountRoutes>,
    ) -> Self {
        self.accounts.model_accounts = Some(accounts);
        self
    }

    /// Record share revocations in the deletion inventory. Without it, an
    /// unshare still revokes the grant.
    pub fn with_fence_capture(mut self, capture: Arc<dyn FenceCapture>) -> Self {
        self.conversation.fence_capture = Some(capture);
        self
    }

    /// Register what manages this gateway's stored MCP servers. Without it
    /// the `mcpServers.*` methods answer `mcp_servers_not_configured`.
    pub fn with_mcp_server_settings(mut self, settings: Arc<McpServerSettings>) -> Self {
        self.mcp.settings = Some(settings);
        self
    }

    /// Register the remote authorization owner. Without it, authorize and
    /// revoke answer `mcp_servers_not_configured`.
    pub fn with_mcp_authorization(
        mut self,
        authorization: Arc<nessa_mcp_authorization::application::AuthorizationOwner>,
    ) -> Self {
        self.mcp.authorization = Some(authorization);
        self
    }

    pub fn with_team_connectors(
        mut self,
        team: Arc<TeamConnectorOwner>,
        consent_host: Arc<dyn ConsentCallbackHost>,
    ) -> Self {
        self.mcp.team = Some(team);
        self.mcp.consent_host = Some(consent_host);
        self
    }

    pub fn with_github_app(
        mut self,
        registrations: Arc<crate::github::application::AppRegistrations>,
        tokens: Arc<dyn crate::github::application::GithubInstallationTokens>,
    ) -> Self {
        self.mcp.github_app = Some(registrations);
        self.mcp.github_tokens = Some(tokens);
        self
    }

    /// Register the owner pairing commands of this gateway's native enrollment
    /// runtime. Without them the pairing methods answer `pairing_not_configured`.
    pub fn with_pairing(mut self, pairing: Arc<PairingOwnerCommands>) -> Self {
        self.linking.commands = Some(pairing);
        self
    }

    /// Register the organization's `org.*` and `share.offer*` methods.
    pub fn with_org(mut self, org: Arc<crate::org_attest::application::OrgAttest>) -> Self {
        self.accounts.org = Some(org);
        self
    }

    pub fn with_enterprise(
        mut self,
        linked: Arc<nessa_enterprise::link::application::LinkedOrganization>,
    ) -> Self {
        self.accounts.enterprise = Some(linked);
        self
    }

    pub fn with_visitor(mut self, visitor: Arc<super::visitor::VisitorRuntime>) -> Self {
        self.accounts.visitor = Some(visitor);
        self
    }

    pub fn with_org_rules(
        mut self,
        rules: Arc<dyn nessa_auth::application::org_publication::OrganizationRegistry>,
    ) -> Self {
        self.accounts.org_rules = Some(rules);
        self
    }

    /// Register what turns native linking on or off from Settings.
    pub fn with_native_linking(mut self, linking: Arc<dyn NativeLinking>) -> Self {
        self.linking.native_linking = Some(linking);
        self
    }

    /// Register channel workspace allocation.
    #[cfg(unix)]
    pub fn with_workspaces(
        mut self,
        workspaces: Arc<nessa_gateway_machines::workspaces::application::Workspaces>,
    ) -> Self {
        self.machines.workspaces = Some(workspaces);
        self
    }
    /// Register persistent cloud gateway VM orchestration.
    #[cfg(unix)]
    pub fn with_cloud_boxes(
        mut self,
        cloud_boxes: Arc<nessa_gateway_machines::workspaces::application::CloudBoxes>,
    ) -> Self {
        self.machines.cloud_boxes = Some(cloud_boxes);
        self
    }
    pub fn with_cloud_aws(mut self, desk: Arc<nessa_aws_setup::application::Desk>) -> Self {
        self.machines.cloud_aws = Some(desk);
        self
    }
    pub fn with_remote_gateways(
        mut self,
        remotes: Arc<crate::remote_gateways::application::RemoteGateways>,
    ) -> Self {
        self.machines.remote_gateways = Some(remotes);
        self
    }
    /// Register the reusable vault independently of provider configuration.
    pub fn with_session_journal(
        mut self,
        journal: Arc<dyn nessa_auth::application::session::SessionJournal>,
    ) -> Self {
        self.accounts.sessions = Some(journal);
        self
    }

    pub fn with_guests(mut self, guests: Arc<GuestRoutes>) -> Self {
        self.accounts.guests = Some(guests);
        self
    }

    pub fn with_guest_bridges(
        mut self,
        bridges: Arc<crate::guest_bridge::application::GuestBridges>,
    ) -> Self {
        self.accounts.bridges = Some(bridges);
        self
    }

    pub fn with_vault(mut self, vault: Arc<super::VaultRoutes>) -> Self {
        self.accounts.vault = Some(vault);
        self
    }

    /// Register the web tunnel this run serves (Unix only).
    #[cfg_attr(not(unix), allow(dead_code))]
    pub fn with_tunnel(
        mut self,
        tunnel: nessa_device_pairing::tunnel::application::TunnelView,
    ) -> Self {
        self.linking.tunnel = Some(tunnel);
        self
    }

    pub fn with_served_relay(mut self, relay: Option<nessa_protocol::relay::RelayAddress>) -> Self {
        self.linking.relay = relay;
        self
    }

    /// Register the tunnel secrets issued at pairing.
    pub fn with_tunnel_secrets(
        mut self,
        secrets: std::sync::Arc<dyn nessa_device_pairing::tunnel::application::DeviceTunnelSecrets>,
    ) -> Self {
        self.linking.tunnel_secrets = Some(secrets);
        self
    }

    pub fn with_compute(mut self, desk: Arc<crate::compute::application::ComputeDesk>) -> Self {
        self.machines.compute = Some(desk);
        self
    }

    pub fn with_devices(
        mut self,
        devices: Arc<nessa_gateway_machines::devices::application::Devices>,
    ) -> Self {
        self.machines.devices = Some(devices);
        self
    }

    /// Register the GitHub sign-in the github methods answer for.
    pub fn with_github(mut self, github: Arc<super::GithubRoutes>) -> Self {
        self.accounts.github = Some(github);
        self
    }

    /// Register the voice key and calls the voice methods answer for.
    pub fn with_voice(mut self, voice: Arc<crate::voice::application::VoiceCalls>) -> Self {
        if let Some(service) = self.conversation.service.as_ref() {
            service.bind_voice_lease_authority(voice.clone());
        }
        self.accounts.voice = Some(voice);
        self
    }

    pub fn with_nessa_cloud(
        mut self,
        nessa_cloud: Arc<crate::nessa_cloud::application::NessaCloudConnections>,
    ) -> Self {
        self.accounts.nessa_cloud = Some(nessa_cloud);
        self
    }

    pub fn with_nessa_cloud_directory(
        mut self,
        directory: Arc<crate::nessa_cloud::directory::application::NessaCloudDirectory>,
    ) -> Self {
        self.accounts.nessa_cloud_directory = Some(directory);
        self
    }

    pub fn with_pages(mut self, pages: Arc<nessa_publish::application::Pages>) -> Self {
        self.accounts.pages = Some(pages);
        self
    }

    pub fn with_page_builders(mut self, builders: Arc<super::PageBuilderRoutes>) -> Self {
        self.accounts.page_builders = Some(builders);
        self
    }

    pub fn with_nessa_cloud_hooks(
        mut self,
        hooks: Arc<crate::nessa_cloud::webhooks::application::NessaCloudWebhooks>,
    ) -> Self {
        self.accounts.nessa_cloud_hooks = Some(hooks);
        self
    }

    pub fn with_copies(
        mut self,
        copies: Arc<crate::nessa_cloud::copies::application::CopyKeeper>,
    ) -> Self {
        self.accounts.copies = Some(copies);
        self
    }

    pub fn with_account_key(mut self, account_key: Arc<super::AccountKeyRoutes>) -> Self {
        self.accounts.account_key = Some(account_key);
        self
    }

    pub fn with_nessa_cloud_usage(
        mut self,
        usage: Arc<crate::nessa_cloud::usage::CloudUsageReader>,
    ) -> Self {
        self.accounts.nessa_cloud_usage = Some(usage);
        self
    }

    /// Register the installed-app store the apps methods answer for.
    pub fn with_apps(
        mut self,
        apps: Arc<crate::installed_apps::application::InstalledApps>,
    ) -> Self {
        self.accounts.apps = Some(apps);
        self
    }

    /// Register this gateway's peer commands. Without them the peer methods
    /// answer `peer_not_configured`.
    pub fn with_peers(mut self, peers: Arc<PeerCommands>) -> Self {
        self.linking.peers = Some(peers);
        self
    }

    /// The registry's catalogue owner. Shared chats are admitted as this
    /// owner's, by Cedar's `owner.read` and `owner.list`.
    pub fn with_catalogue_owner(mut self, owner: Owner) -> Self {
        self.reads.catalogue_owner = Some(owner);
        self
    }

    /// Read granted chats through `chats`. Composition passes the peer cache.
    /// A test passes a stand-in.
    pub fn with_shared_chats(mut self, chats: Arc<dyn super::shared_chat::SharedChats>) -> Self {
        self.linking.shared_chats = Some(chats);
        self
    }

    /// Share server-owned Agents across authenticated sockets. No socket owns cleanup.
    pub fn with_conversations(mut self, service: Arc<ConversationService>) -> Self {
        if let Some(voice) = self.accounts.voice.as_ref() {
            service.bind_voice_lease_authority(voice.clone());
        }
        self.conversation.service = Some(service);
        self
    }

    /// Bind the remembered permission rules and the waiting-review notices.
    pub fn with_permission_rules(mut self, rules: Arc<dyn RememberedRules>) -> Self {
        self.conversation.permission_rules = Some(rules);
        self
    }

    /// Bind the server-owned receiver state and conversation ownership
    /// source, and the access policy a paired party's reads are decided by.
    pub fn with_passive_read(
        mut self,
        receivers: Arc<dyn ReceiverAuthority>,
        conversations: Arc<dyn ConversationRepository>,
        share_grants: Arc<dyn ShareGrants>,
        access: Arc<dyn ConversationAccessPolicyEvaluator>,
    ) -> Self {
        self.reads.review_metadata = Some(ConversationMetadataReader::new(conversations.clone()));
        self.reads.passive_read = Some((receivers, conversations, share_grants));
        self.reads.conversation_access = Some(access);
        self
    }

    /// Bind the shared application owner of unpaired review-policy audit attempts.
    /// A route with metadata but without this dependency refuses review publication.
    pub fn with_review_notice_auditor(mut self, auditor: Arc<ReviewNoticeAuditor>) -> Self {
        self.reads.review_auditor = Some(auditor);
        self
    }

    /// Compose the local producers of committed record and catalogue
    /// changes that wake subscriptions.
    pub fn with_change_watches(
        mut self,
        records: Arc<dyn WatchRecords>,
        catalogue: Arc<dyn WatchCatalogue>,
    ) -> Self {
        self.reads.record_watches = Some(records);
        self.reads.catalogue_watches = Some(catalogue);
        self
    }

    /// Inject current catalogue metadata reads behind passive admission.
    pub fn with_catalogue_source(mut self, source: Arc<dyn CatalogueReadSource>) -> Self {
        self.reads.catalogue_source = Some(source);
        self
    }

    /// Inject the bounded SDK record adapter without opening a conversation Agent.
    pub fn with_record_source(mut self, source: Arc<dyn RecordReadSource>) -> Self {
        self.reads.record_source = Some(source);
        self
    }

    pub fn with_host_runtimes(
        mut self,
        runtimes: Arc<dyn crate::agents::application::HostRuntimes>,
    ) -> Self {
        self.agents.runtimes = crate::agents::application::SharedHostRuntimes(runtimes);
        self
    }

    pub fn with_standard_sign_ins(
        mut self,
        sign_ins: Arc<crate::agents::application::StandardSignIns>,
    ) -> Self {
        self.agents.rechecks.follow(sign_ins.clone());
        self.agents.standard_sign_ins = Some(sign_ins);
        self
    }

    pub fn with_gateway_catalog(
        mut self,
        catalog: crate::agents::application::GatewayCatalog,
    ) -> Self {
        self.agents.gateway_catalog = catalog;
        self
    }

    /// Publish the validated choices composed for this gateway.
    /// Replace the clock a conversation view's `serverNowMs` is read from.
    /// Composition keeps the default, the agents' own timeline; a test
    /// injects a clock it controls.
    pub fn with_view_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.view_clock = clock;
        self
    }

    pub fn with_agents_catalog(mut self, catalog: AgentsListResult) -> Self {
        self.agents.catalog = Some(Arc::new(catalog));
        self
    }

    pub fn with_agents_listing(
        mut self,
        listing: Arc<dyn crate::product::agents_listing::AgentsListing>,
    ) -> Self {
        self.agents.catalog = Some(listing);
        self
    }

    pub fn lists_agents(&self) -> bool {
        self.agents.catalog.is_some()
    }

    pub fn agents_listing(&self) -> Option<AgentsListResult> {
        self.listed_now().map(|(_, listed)| listed)
    }

    fn listed_now(
        &self,
    ) -> Option<(
        Arc<nessa_catalog::application::CatalogSnapshot>,
        AgentsListResult,
    )> {
        let listing = self.agents.catalog.as_ref()?;
        let snapshot = self.agents.gateway_catalog.current();
        match listing.list(&snapshot) {
            Ok(listed) => Some((snapshot, listed)),
            Err(error) => {
                tracing::error!(%error, snapshot = snapshot.id().get(), "the agent catalog could not be listed from the current catalog snapshot");
                None
            }
        }
    }

    /// The stored launch sources `agents.setLaunchSource` changes.
    pub fn with_launch_sources(
        mut self,
        launch_sources: Arc<crate::agents::infrastructure::LaunchSourcePreferences>,
    ) -> Self {
        self.agents.launch_sources = Some(launch_sources);
        self
    }

    pub fn with_agent_enablements(
        mut self,
        enablements: Arc<crate::agents::application::EnablementCommands>,
    ) -> Self {
        self.agents.enablements = Some(enablements);
        self
    }

    /// The account registry, started before the gateway serves.
    pub fn with_agent_accounts(
        mut self,
        accounts: Arc<crate::agents::application::AgentAccounts>,
    ) -> Self {
        self.agents.accounts = Some(accounts);
        self
    }

    /// The run's restart, for `agents.applyLaunchSources`.
    pub fn with_self_restart(
        mut self,
        restart: Arc<crate::core::self_restart::SelfRestart>,
    ) -> Self {
        self.agents.restart = Some(restart);
        self
    }

    /// The native-hook choices Claude and Codex launches read.
    pub fn with_native_hooks(mut self, native_hooks: Arc<NativeHooksPreferences>) -> Self {
        self.agents.native_hooks = Some(native_hooks);
        self
    }

    /// Where a native-hooks change reads the caller's kind.
    pub fn with_caller_kinds(
        mut self,
        caller_kinds: Arc<dyn crate::agents::application::CallerKindSource>,
    ) -> Self {
        self.agents.caller_kinds = Some(caller_kinds);
        self
    }

    pub fn agents_catalog_now(&self) -> Option<Value> {
        let (snapshot, composed) = self.listed_now()?;
        let mut catalog = serde_json::to_value(&composed).expect("generated catalog serializes");
        // The stored hooks choice, read now. The composed catalog's own copy
        // is never shown.
        let selection = self
            .agents
            .native_hooks
            .as_ref()
            .map(|hooks| hooks.selection())
            .unwrap_or_else(crate::agents::application::NativeHooksSelection::off);
        catalog["nativeHooks"] = native_hooks_value(selection);
        let wire = self.agents.gateway_catalog.wire_of(&snapshot);
        catalog["snapshotId"] = wire.snapshot_id.into();
        catalog["catalog"] = serde_json::to_value(catalog_status(&wire))
            .expect("generated catalog status serializes");
        catalog["gatewayEpoch"] = wire.gateway_epoch.into();
        catalog["runtimes"] = serde_json::to_value(
            self.agents
                .runtimes
                .0
                .statuses()
                .iter()
                .map(super::agent_runtime::wire_status)
                .collect::<Vec<_>>(),
        )
        .expect("generated runtime status serializes");
        let sources = self
            .agents
            .launch_sources
            .as_ref()
            .map(|sources| sources.selection())
            .unwrap_or_default();
        catalog["launchSources"] = Value::Array(
            sources
                .choices()
                .map(|(agent, choice)| serde_json::json!({ "agent": agent.name(), "source": choice.name() }))
                .collect(),
        );
        Some(catalog)
    }

    /// A wake after each change of a stored choice the catalog shows.
    pub fn agent_choice_changes(&self) -> Vec<watch::Receiver<u64>> {
        self.native_hooks_changes()
            .into_iter()
            .chain(
                self.agents
                    .launch_sources
                    .as_ref()
                    .map(|sources| sources.changes()),
            )
            .collect()
    }

    pub fn runtime_status_changes(&self) -> watch::Receiver<()> {
        self.agents.runtimes.0.changes()
    }

    /// A wake-up after each native hooks command, seen as of now; `None`
    /// where hooks are not configured.
    pub fn native_hooks_changes(&self) -> Option<watch::Receiver<u64>> {
        Some(self.agents.native_hooks.as_ref()?.changes())
    }

    /// Share one attachment service between the socket that issues tickets and
    /// the route that redeems them, and read held files back over the same
    /// store. Composed only alongside conversations.
    pub fn with_attachments(mut self, service: AttachmentService, reads: HeldReads) -> Self {
        self.files.attachments = Some(service);
        self.files.held_reads = Some(reads);
        self
    }

    /// Share one resource ticket store between the conversation service that
    /// issues tickets and the route that redeems them, and the audit the
    /// service records an app's calls in, which the route records each
    /// redemption in. Composed only with MCP servers.
    pub fn with_resource_tickets(
        mut self,
        tickets: Arc<ResourceTicketStore>,
        audit: Arc<dyn McpAppAudit>,
    ) -> Self {
        self.mcp.resource_tickets = Some((tickets, audit));
        self
    }

    pub fn gateway_id(&self) -> &ResourceId {
        self.gateway.id()
    }

    pub fn audience(&self) -> &AudienceId {
        &self.audience
    }
}

/// Validated per-route connection deadlines; no process-wide mutable settings.
///
/// Every deadline here becomes a timer on an authenticated socket, and a zero
/// interval is not a fast timer but a panic inside `tokio::time::interval`. The
/// fields are private and [`SessionSettings::new`] is fallible so that a caller
/// embedding this server reaches the same rejection the configuration file does,
/// rather than a panicking socket task after authentication has already
/// succeeded. A test builds deadlines a server must never be given through a
/// `#[cfg(test)]` seam, which is what keeps that out of the running server —
/// the privacy here is what keeps it out of every other caller's reach.
#[derive(Clone, Copy, Debug)]
pub struct SessionSettings {
    handshake_timeout: Duration,
    write_timeout: Duration,
    current_state_interval: Duration,
}

/// Which deadline could not be turned into a timer.
///
/// A variant rather than a field name, so a caller decides on the deadline
/// rather than on the wording of a message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSessionSettings {
    /// How long the challenge, authentication, and its reply may take together.
    HandshakeTimeout,
    /// How long one write to a socket may take.
    WriteTimeout,
    /// How often an authenticated session rechecks its own current authority.
    CurrentStateInterval,
}
impl InvalidSessionSettings {
    /// The rejected deadline's name, for a message.
    pub fn field(self) -> &'static str {
        match self {
            Self::HandshakeTimeout => "handshake_timeout",
            Self::WriteTimeout => "write_timeout",
            Self::CurrentStateInterval => "current_state_interval",
        }
    }
}
impl std::fmt::Display for InvalidSessionSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} must be positive and representable as a deadline",
            self.field()
        )
    }
}
impl std::error::Error for InvalidSessionSettings {}

impl SessionSettings {
    /// Validate connection deadlines before any of them can become a timer.
    ///
    /// Each duration must be positive — a zero interval panics inside
    /// `tokio::time::interval` — and must be small enough to add to the current
    /// instant, which is a sanity bound on the configured magnitude rather than a
    /// guarantee about the clock a timer is later built on. Returns the first
    /// field that fails.
    pub fn new(
        handshake_timeout: Duration,
        write_timeout: Duration,
        current_state_interval: Duration,
    ) -> Result<Self, InvalidSessionSettings> {
        for (field, value) in [
            (InvalidSessionSettings::HandshakeTimeout, handshake_timeout),
            (InvalidSessionSettings::WriteTimeout, write_timeout),
            (
                InvalidSessionSettings::CurrentStateInterval,
                current_state_interval,
            ),
        ] {
            if value.is_zero() || clock::now().checked_add(value).is_none() {
                return Err(field);
            }
        }
        Ok(Self {
            handshake_timeout,
            write_timeout,
            current_state_interval,
        })
    }

    /// How long the challenge, authentication, and its reply may take together.
    pub fn handshake_timeout(&self) -> Duration {
        self.handshake_timeout
    }
    /// How long one write to a socket may take before the session is abandoned.
    pub fn write_timeout(&self) -> Duration {
        self.write_timeout
    }
    /// How often an authenticated session rechecks its own current authority.
    pub fn current_state_interval(&self) -> Duration {
        self.current_state_interval
    }

    /// Deadlines a test needs but a running server must never be given, such as
    /// one that has already elapsed. Not compiled into the server itself.
    #[cfg(test)]
    pub fn with_deadlines(
        mut self,
        handshake_timeout: Option<Duration>,
        write_timeout: Option<Duration>,
    ) -> Self {
        if let Some(value) = handshake_timeout {
            self.handshake_timeout = value;
        }
        if let Some(value) = write_timeout {
            self.write_timeout = value;
        }
        self
    }
}
impl Default for SessionSettings {
    /// Through [`SessionSettings::new`], so the built-in deadlines answer to the
    /// same rule as every other set and the invariant keeps one owner.
    fn default() -> Self {
        Self::new(
            Duration::from_secs(10),
            Duration::from_secs(5),
            Duration::from_secs(1),
        )
        .expect("the built-in deadlines are positive and representable")
    }
}

fn native_hooks_value(selection: crate::agents::application::NativeHooksSelection) -> Value {
    use nessa_protocol::product::generated::NativeHooksChoice;
    let choice = |enabled| {
        if enabled {
            NativeHooksChoice::On
        } else {
            NativeHooksChoice::Off
        }
    };
    Value::Object(
        selection
            .choices()
            .map(|(agent, enabled)| {
                let choice = serde_json::to_value(choice(enabled))
                    .expect("generated hooks choice serializes");
                (agent.name().to_owned(), choice)
            })
            .collect(),
    )
}

pub fn catalog_status(
    wire: &crate::agents::application::CatalogWire,
) -> nessa_protocol::product::generated::AgentCatalogStatus {
    nessa_protocol::product::generated::AgentCatalogStatus {
        revision: wire.revision,
        source: wire.source.into(),
        override_state: wire.override_state.into(),
        override_problem: wire.override_problem.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_deadline_is_rejected_at_construction_rather_than_at_its_timer() {
        for (field, settings) in [
            (
                InvalidSessionSettings::HandshakeTimeout,
                SessionSettings::new(
                    Duration::ZERO,
                    Duration::from_secs(5),
                    Duration::from_secs(1),
                ),
            ),
            (
                InvalidSessionSettings::WriteTimeout,
                SessionSettings::new(
                    Duration::from_secs(10),
                    Duration::ZERO,
                    Duration::from_secs(1),
                ),
            ),
            (
                InvalidSessionSettings::CurrentStateInterval,
                SessionSettings::new(
                    Duration::from_secs(10),
                    Duration::from_secs(5),
                    Duration::ZERO,
                ),
            ),
        ] {
            assert_eq!(settings.unwrap_err(), field);
        }
        assert_eq!(
            SessionSettings::new(
                Duration::from_secs(10),
                Duration::from_secs(5),
                Duration::MAX
            )
            .unwrap_err(),
            InvalidSessionSettings::CurrentStateInterval
        );
    }

    #[test]
    fn valid_deadlines_are_kept_exactly_and_match_the_defaults() {
        let settings = SessionSettings::new(
            Duration::from_millis(1),
            Duration::from_secs(5),
            Duration::from_millis(250),
        )
        .unwrap();
        assert_eq!(settings.handshake_timeout(), Duration::from_millis(1));
        assert_eq!(settings.write_timeout(), Duration::from_secs(5));
        assert_eq!(
            settings.current_state_interval(),
            Duration::from_millis(250)
        );

        // The built-in deadlines themselves, so changing one has to be deliberate
        // rather than silently round-tripping through the constructor.
        let default = SessionSettings::default();
        assert_eq!(default.handshake_timeout(), Duration::from_secs(10));
        assert_eq!(default.write_timeout(), Duration::from_secs(5));
        assert_eq!(default.current_state_interval(), Duration::from_secs(1));
    }
}

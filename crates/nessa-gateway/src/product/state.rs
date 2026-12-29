use super::admission::Admission;
use super::operational_limits::OperationalLimits;
use super::turn_timing::TurnTimings;
use crate::attachments::http::UploadRoute;
use crate::conversation::application::{
    CatalogueReadSource, ConversationAccessPolicyEvaluator, ConversationMetadataReader,
    ConversationRepository, ConversationService, McpAppAudit, OwnerPhonePolicyEvaluator,
    OwnerPhoneReceiverAuthority, ReceiverAuthority, RecordReadSource, RememberedRules,
    ResourceTicketRedeemer, ReviewNoticeAuditor, ShareGrants, WatchCatalogue, WatchRecords,
};
use crate::mcp_servers::{application::McpServerSettings, entrypoint::http::ResourceRoute};
use crate::providers::Probe;
use crate::timer::clock;
use axum::extract::FromRef;
use nessa_attachments::application::{AttachmentService, HeldReads};
use nessa_auth::{
    application::{
        credential_admin::CredentialAdmin,
        group_admin::GroupAdmin,
        owner_moves::OwnerMoves,
        ports::{AccessReader, Clock, CredentialVerifier, PolicyEvaluator},
    },
    domain::{AudienceId, OrganizationId, Owner, Resource, ResourceId},
};
use nessa_auth_pairing::application::pairing::OwnerPhonePurposeSource;
pub use nessa_conversation::limit_log::note_limit;
use nessa_device_pairing::application::AccountDevicesChoice;
use nessa_device_pairing::infrastructure::PairingOwnerCommands;
use nessa_mcp_authorization::application::team_owner::TeamConnectorOwner;
use nessa_mcp_authorization::infrastructure::central_callback::ConsentCallbackHost;
use nessa_peer_gateways::infrastructure::PeerCommands;
use nessa_protocol::clock::Clock as UptimeClock;
use nessa_session_view::fence_capture::FenceCapture;
use nessa_telemetry::Runs;
use std::{sync::Arc, time::Duration};

use super::shown_agents::ShownAgents;

pub type PassiveReadAuthorities = (
    Arc<dyn ReceiverAuthority>,
    Arc<dyn ConversationRepository>,
    Arc<dyn ShareGrants>,
);

struct ProcessTimeline;
impl Clock for ProcessTimeline {
    fn unix_milliseconds(&self) -> u64 {
        nessa_agent_ports::clock::process_unix_ms()
    }
}

#[derive(Clone)]
pub struct ProductRouteState {
    pub admission: Admission,
    pub follow_name: Arc<nessa_gateway_follows::GatewayName>,
    pub closing: Arc<tokio::sync::watch::Sender<bool>>,
    pub feeds: Arc<nessa_gateway_frame::Feeds>,
    pub(crate) tasks: Arc<nessa_deployment::TermTasks>,
    pub settings: SessionSettings,
    pub limits: OperationalLimits,
    pub(crate) runs: Runs,
    pub(super) areas: Arc<super::areas::Areas>,
    pub(crate) follow_openers: nessa_gateway_frame::FollowOpeners,
    pub build_version: String,
    pub gateway: Resource,
    pub audience: AudienceId,
    pub verifier: Arc<dyn CredentialVerifier>,
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
    pub local_timings: Arc<TurnTimings>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub uptime_clock: Arc<dyn UptimeClock>,
    pub view_clock: Arc<dyn Clock>,
    pub browser: BrowserRoutes,
    pub owner_phone: OwnerPhoneRoutes,
    pub conversation: ConversationRoutes,
    pub reads: ReadRoutes,
    pub agents: Arc<dyn ShownAgents>,
    pub files: FileRoutes,
    pub mcp: McpRoutes,
    pub linking: LinkingRoutes,
    pub accounts: AccountRoutes,
    pub(crate) connection_work: Arc<super::socket::connection_work::ConnectionWork>,
    pub(crate) provider_probe: Option<Arc<Probe>>,
    pub(crate) github_provider: Option<Arc<crate::providers::github_host::BuiltInGithub>>,
    #[cfg(test)]
    pub(crate) provider_slots: Option<Arc<dyn crate::providers::slots::ProviderSlots>>,
    pub(super) provider_connections:
        Arc<nessa_gateway_frame::PerConnection<super::provider_connection::ProviderConnection>>,
    pub(super) browsers: Arc<nessa_gateway_frame::PerConnection<BrowserRoutes>>,
    pub follow_focus:
        Arc<nessa_gateway_frame::PerConnection<crate::conversation::application::WindowFocus>>,
    pub event_readers: Arc<nessa_gateway_frame::PerConnection<tokio::sync::Semaphore>>,
    pub issues: Option<Arc<nessa_issues::application::IssuesService>>,
}

#[derive(Clone, Default)]
pub struct BrowserRoutes {
    pub sessions: Option<Arc<dyn nessa_browser_sessions::application::SessionStore>>,
    pub login_codes: Arc<nessa_browser_sessions::application::LoginCodes>,
    pub session_id: Option<String>,
    pub session_origin: Option<String>,
    pub hosted_sign_in: Option<Arc<nessa_auth::application::identity_verifier::SignInDescriptor>>,
    pub served: nessa_browser_sessions::served_origin::ServedOrigin,
}

impl BrowserRoutes {
    fn signed_out() -> Self {
        Self {
            session_id: Some(String::new()),
            ..Self::default()
        }
    }
}

#[derive(Clone)]
pub struct OwnerPhoneRoutes {
    pub purpose: Arc<dyn OwnerPhonePurposeSource>,
    pub policy: Arc<dyn OwnerPhonePolicyEvaluator>,
    pub receivers: Option<Arc<dyn OwnerPhoneReceiverAuthority>>,
}

#[derive(Clone, Default)]
pub struct ConversationRoutes {
    pub service: Option<Arc<ConversationService>>,
    pub artifacts: Option<Arc<nessa_chat_artifacts::ChatArtifacts>>,
    pub permission_rules: Option<Arc<dyn RememberedRules>>,
    pub fence_capture: Option<Arc<dyn FenceCapture>>,
}

#[derive(Clone, Default)]
pub struct ReadRoutes {
    pub record_watches: Option<Arc<dyn WatchRecords>>,
    pub catalogue_watches: Option<Arc<dyn WatchCatalogue>>,
    pub passive_read: Option<PassiveReadAuthorities>,
    pub review_metadata: Option<ConversationMetadataReader>,
    pub review_auditor: Option<Arc<ReviewNoticeAuditor>>,
    pub conversation_access: Option<Arc<dyn ConversationAccessPolicyEvaluator>>,
    pub catalogue_source: Option<Arc<dyn CatalogueReadSource>>,
    pub record_source: Option<Arc<dyn RecordReadSource>>,
    pub(super) mounted_record_carrier: Option<super::native::MountedRecordCarrier>,
    pub(crate) catalogue_owner: Option<Owner>,
}

#[derive(Clone, Default)]
pub struct FileRoutes {
    pub attachments: Option<AttachmentService>,
    pub held_reads: Option<HeldReads>,
}

#[derive(Clone, Default)]
pub struct McpRoutes {
    pub resource_tickets: Option<(Arc<dyn ResourceTicketRedeemer>, Arc<dyn McpAppAudit>)>,
    pub settings: Option<Arc<McpServerSettings>>,
    pub authorization: Option<Arc<nessa_mcp_authorization::application::AuthorizationOwner>>,
    pub team: Option<Arc<TeamConnectorOwner>>,
    pub consent_host: Option<Arc<dyn ConsentCallbackHost>>,
    pub github_app: Option<Arc<nessa_github_access::AppRegistrations>>,
    pub github_tokens: Option<Arc<dyn nessa_github_access::GithubInstallationTokens>>,
}

#[derive(Clone, Default)]
pub struct LinkingRoutes {
    pub commands: Option<Arc<PairingOwnerCommands>>,
    pub tunnel: Option<nessa_device_pairing::tunnel::application::TunnelView>,
    pub relay: Option<nessa_protocol::relay::RelayAddress>,
    pub tunnel_secrets:
        Option<std::sync::Arc<dyn nessa_device_pairing::tunnel::application::DeviceTunnelSecrets>>,
    pub phone_alerts: Option<Arc<dyn nessa_device_pairing::alerts::application::PhoneAlerts>>,
    pub peers: Option<Arc<PeerCommands>>,
    pub shared_chats: Option<Arc<dyn super::shared_chat::SharedChats>>,
    pub account_devices: AccountDevicesChoice,
}

#[derive(Clone, Default)]
pub struct AccountRoutes {
    pub sessions: Option<Arc<dyn nessa_auth::application::session::SessionJournal>>,
    pub admin: Option<Arc<dyn CredentialAdmin>>,
    pub windows: Option<Arc<dyn nessa_auth::application::credential_admin::WindowCredentials>>,
    pub groups: Option<Arc<dyn GroupAdmin>>,
    pub people: Option<Arc<dyn nessa_auth::application::people_admin::PersonAdmin>>,
    pub group_admission: Option<Arc<dyn nessa_auth::application::ports::AccessAdmission>>,
    pub github: Option<Arc<nessa_github_access::GithubConnections>>,
    pub apps: Option<Arc<nessa_installed_apps::application::InstalledApps>>,
    pub held_transfers: Arc<
        nessa_gateway_frame::PerConnection<
            std::sync::Mutex<nessa_installed_apps::transfer::Transfers>,
        >,
    >,
    pub enterprise: Option<Arc<nessa_enterprise::link::application::LinkedOrganization>>,
    pub guests: Option<Arc<GuestRoutes>>,
    pub bridges: Option<Arc<crate::guest_bridge::application::GuestBridges>>,
    pub visitor: Option<Arc<super::visitor::VisitorRuntime>>,
}

pub struct GuestRoutes {
    pub roster: Arc<nessa_auth::adapters::guest_roster::GuestRoster>,
    pub this_gateway: nessa_auth_pairing::domain::pairing::DeviceKey,
    pub organization: nessa_auth::domain::OrganizationId,
    pub calls: Arc<dyn nessa_auth::application::session::GuestCallPolicy>,
}

impl FromRef<ProductRouteState> for Arc<dyn ShownAgents> {
    fn from_ref(state: &ProductRouteState) -> Self {
        state.agents.clone()
    }
}

impl FromRef<ProductRouteState> for UploadRoute {
    fn from_ref(state: &ProductRouteState) -> Self {
        UploadRoute::new(state.files.attachments.clone())
    }
}

impl FromRef<ProductRouteState> for ResourceRoute {
    fn from_ref(state: &ProductRouteState) -> Self {
        ResourceRoute::new(state.mcp.resource_tickets.clone())
    }
}

impl FromRef<ProductRouteState> for nessa_browser_sessions::served_origin::ServedOrigin {
    fn from_ref(state: &ProductRouteState) -> Self {
        state.browser.served.clone()
    }
}

pub struct ProductDependencies {
    pub verifier: Arc<dyn CredentialVerifier>,
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub owner_phone_purpose: Arc<dyn OwnerPhonePurposeSource>,
    pub owner_phone_policy: Arc<dyn OwnerPhonePolicyEvaluator>,
    pub owner_phone_receivers: Option<Arc<dyn OwnerPhoneReceiverAuthority>>,
    pub uptime_clock: Arc<dyn UptimeClock>,
    pub agents: Arc<dyn ShownAgents>,
}

fn name_of(stores: uuid::Uuid) -> nessa_gateway_follows::GatewayName {
    nessa_gateway_follows::GatewayName::new(stores.simple().to_string())
        .expect("an id has letters and digits")
}

impl ProductRouteState {
    pub fn close_sockets(&self) {
        self.closing.send_replace(true);
    }

    pub async fn closed(&self) {
        let mut closing = self.closing.subscribe();
        let _ = closing.wait_for(|closing| *closing).await;
    }

    pub fn close_mcp_server_admission(&self) {
        if let Some(settings) = &self.mcp.settings {
            settings.close();
        }
    }

    pub fn new(
        gateway_id: ResourceId,
        gateway_organization_id: OrganizationId,
        audience: AudienceId,
        dependencies: ProductDependencies,
    ) -> Self {
        let limits = OperationalLimits::small();
        let closing = Arc::new(tokio::sync::watch::Sender::new(false));
        Self {
            feeds: nessa_gateway_frame::Feeds::new(closing.subscribe()),
            tasks: Arc::new(nessa_deployment::TermTasks::new()),
            settings: SessionSettings::default(),
            limits,
            runs: Runs::default(),
            areas: Arc::new(super::areas::none_set_up()),
            follow_openers: nessa_gateway_frame::FollowOpeners::new(),
            build_version: String::new(),
            admission: Admission::new(limits),
            follow_name: Arc::new(name_of(uuid::Uuid::new_v4())),
            closing,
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
            agents: dependencies.agents,
            files: FileRoutes::default(),
            mcp: McpRoutes::default(),
            linking: LinkingRoutes::default(),
            accounts: AccountRoutes::default(),
            connection_work: Arc::default(),
            issues: None,
            provider_probe: None,
            github_provider: None,
            #[cfg(test)]
            provider_slots: None,
            provider_connections: Arc::default(),
            browsers: Arc::default(),
            follow_focus: Arc::default(),
            event_readers: Arc::default(),
            uptime_clock: dependencies.uptime_clock,
            view_clock: Arc::new(ProcessTimeline),
        }
    }

    pub(super) fn on(&self, caller: &nessa_gateway_frame::Caller) -> Self {
        let mut here = self.clone();
        if let nessa_gateway_frame::AdmittedAs::App { .. } = caller.admitted_as() {
            return here;
        }
        here.browser = match self.browsers.find(caller.connection()) {
            Some(browser) => browser.as_ref().clone(),
            None => BrowserRoutes::signed_out(),
        };
        here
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

    pub fn with_issues(mut self, service: Arc<nessa_issues::application::IssuesService>) -> Self {
        self.issues = Some(service);
        self
    }

    pub fn with_connection_work(mut self, areas: nessa_gateway_frame::OnConnections) -> Self {
        self.connection_work = Arc::new(super::socket::connection_work::ConnectionWork::of(areas));
        self
    }

    pub fn with_areas(mut self, areas: nessa_gateway_frame::Routes) -> Self {
        self.areas = Arc::new(super::areas::set_up(&self.areas, areas));
        self
    }

    pub fn with_follow_openers(mut self, openers: nessa_gateway_frame::FollowOpeners) -> Self {
        self.follow_openers = openers;
        self
    }

    pub fn with_build_version(mut self, version: impl Into<String>) -> Self {
        self.build_version = version.into();
        self
    }

    pub fn methods_not_set_up(&self) -> Vec<&'static str> {
        self.areas.routes().waiting()
    }

    pub fn with_browser_sessions(
        mut self,
        store: Arc<dyn nessa_browser_sessions::application::SessionStore>,
    ) -> Self {
        self.browser.sessions = Some(store);
        self
    }

    pub fn with_hosted_sign_in(
        mut self,
        descriptor: nessa_auth::application::identity_verifier::SignInDescriptor,
    ) -> Self {
        self.browser.hosted_sign_in = Some(Arc::new(descriptor));
        self
    }

    pub fn with_served_origin(
        mut self,
        served: nessa_browser_sessions::served_origin::ServedOrigin,
    ) -> Self {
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

    #[cfg(test)]
    pub(super) fn with_only_area(mut self, routes: nessa_gateway_frame::Routes) -> Self {
        self.areas = Arc::new(super::areas::only(routes));
        self
    }

    pub fn with_limits(mut self, limits: OperationalLimits) -> Self {
        self.admission = Admission::new(limits);
        self.limits = limits;
        self
    }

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

    pub fn owner_moves(&self) -> OwnerMoves {
        self.conversation
            .service
            .as_ref()
            .map_or_else(Default::default, |service| service.owner_moves().clone())
    }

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

    pub(super) async fn shared_hold(
        &self,
        session: &nessa_auth::application::session::AuthenticatedSession,
        moves: bool,
    ) -> Result<Box<dyn Send>, nessa_auth::application::ports::AccessError> {
        use nessa_auth::application::ports::AccessError;
        let credential = session.context().credential_id();
        let service = self.conversation.service.as_ref();
        if super::socket::is_outside(session) {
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
            let current = if super::socket::is_visitor(session) {
                let visitors = self.accounts.visitor.as_ref();
                let seat = visitors.and_then(|visitors| visitors.seat(credential));
                seat.is_some_and(|seat| seat.ended().is_none())
            } else {
                let guests = self.accounts.guests.as_ref();
                guests
                    .is_some_and(|guests| guests.roster.current_by_credential(credential).is_some())
            };
            if !current {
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

    pub fn with_groups(
        mut self,
        groups: Arc<dyn GroupAdmin>,
        admission: Arc<dyn nessa_auth::application::ports::AccessAdmission>,
    ) -> Self {
        self.accounts.groups = Some(groups);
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

    pub fn with_fence_capture(mut self, capture: Arc<dyn FenceCapture>) -> Self {
        self.conversation.fence_capture = Some(capture);
        self
    }

    pub fn with_mcp_server_settings(mut self, settings: Arc<McpServerSettings>) -> Self {
        self.mcp.settings = Some(settings);
        self
    }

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
        registrations: Arc<nessa_github_access::AppRegistrations>,
        tokens: Arc<dyn nessa_github_access::GithubInstallationTokens>,
    ) -> Self {
        self.mcp.github_app = Some(registrations);
        self.mcp.github_tokens = Some(tokens);
        self
    }

    pub fn with_pairing(mut self, pairing: Arc<PairingOwnerCommands>) -> Self {
        self.linking.commands = Some(pairing);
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

    pub fn with_session_journal(
        mut self,
        journal: Arc<dyn nessa_auth::application::session::SessionJournal>,
    ) -> Self {
        self.accounts.sessions = Some(journal);
        self
    }

    pub fn with_store_incarnation(mut self, store: nessa_deployment::StoreIncarnation) -> Self {
        self.follow_name = Arc::new(name_of(uuid::Uuid::from_bytes(*store.as_bytes())));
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

    pub fn with_tunnel_secrets(
        mut self,
        secrets: std::sync::Arc<dyn nessa_device_pairing::tunnel::application::DeviceTunnelSecrets>,
    ) -> Self {
        self.linking.tunnel_secrets = Some(secrets);
        self
    }

    pub fn with_phone_alerts(
        mut self,
        alerts: Arc<dyn nessa_device_pairing::alerts::application::PhoneAlerts>,
    ) -> Self {
        self.linking.phone_alerts = Some(alerts);
        self
    }

    pub fn with_github(mut self, github: Arc<nessa_github_access::GithubConnections>) -> Self {
        self.accounts.github = Some(github);
        self
    }

    pub fn with_apps(
        mut self,
        apps: Arc<nessa_installed_apps::application::InstalledApps>,
    ) -> Self {
        self.accounts.apps = Some(apps);
        self
    }

    pub fn with_peers(mut self, peers: Arc<PeerCommands>) -> Self {
        self.linking.peers = Some(peers);
        self
    }

    pub fn with_account_devices(mut self, choice: AccountDevicesChoice) -> Self {
        self.linking.account_devices = choice;
        self
    }

    pub fn with_catalogue_owner(mut self, owner: Owner) -> Self {
        self.reads.catalogue_owner = Some(owner);
        self
    }

    pub fn with_shared_chats(mut self, chats: Arc<dyn super::shared_chat::SharedChats>) -> Self {
        self.linking.shared_chats = Some(chats);
        self
    }

    pub fn with_conversations(mut self, service: Arc<ConversationService>) -> Self {
        self.conversation.service = Some(service);
        self
    }

    pub fn with_artifacts(mut self, artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>) -> Self {
        self.conversation.artifacts = Some(artifacts);
        self
    }

    pub fn with_permission_rules(mut self, rules: Arc<dyn RememberedRules>) -> Self {
        self.conversation.permission_rules = Some(rules);
        self
    }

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

    pub fn with_review_notice_auditor(mut self, auditor: Arc<ReviewNoticeAuditor>) -> Self {
        self.reads.review_auditor = Some(auditor);
        self
    }

    pub fn with_change_watches(
        mut self,
        records: Arc<dyn WatchRecords>,
        catalogue: Arc<dyn WatchCatalogue>,
    ) -> Self {
        self.reads.record_watches = Some(records);
        self.reads.catalogue_watches = Some(catalogue);
        self
    }

    pub fn with_catalogue_source(mut self, source: Arc<dyn CatalogueReadSource>) -> Self {
        self.reads.catalogue_source = Some(source);
        self
    }

    pub fn with_record_source(mut self, source: Arc<dyn RecordReadSource>) -> Self {
        self.reads.record_source = Some(source);
        self
    }

    pub fn with_view_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.view_clock = clock;
        self
    }

    pub fn with_shown_agents(mut self, agents: Arc<dyn ShownAgents>) -> Self {
        self.agents = agents;
        self
    }

    pub fn with_attachments(mut self, service: AttachmentService, reads: HeldReads) -> Self {
        self.files.attachments = Some(service);
        self.files.held_reads = Some(reads);
        self
    }

    pub fn with_resource_tickets(
        mut self,
        tickets: Arc<dyn ResourceTicketRedeemer>,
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

#[derive(Clone, Copy, Debug)]
pub struct SessionSettings {
    handshake_timeout: Duration,
    write_timeout: Duration,
    current_state_interval: Duration,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSessionSettings {
    HandshakeTimeout,
    WriteTimeout,
    CurrentStateInterval,
}
impl InvalidSessionSettings {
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

    pub fn handshake_timeout(&self) -> Duration {
        self.handshake_timeout
    }
    pub fn write_timeout(&self) -> Duration {
        self.write_timeout
    }
    pub fn current_state_interval(&self) -> Duration {
        self.current_state_interval
    }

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
    fn default() -> Self {
        Self::new(
            Duration::from_secs(10),
            Duration::from_secs(5),
            Duration::from_secs(1),
        )
        .expect("the built-in deadlines are positive and representable")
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

        let default = SessionSettings::default();
        assert_eq!(default.handshake_timeout(), Duration::from_secs(10));
        assert_eq!(default.write_timeout(), Duration::from_secs(5));
        assert_eq!(default.current_state_interval(), Duration::from_secs(1));
    }
}

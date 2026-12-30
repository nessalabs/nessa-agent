use super::agent::AgentsConfig;
use super::mcp_transport_authorization::TransportAuthorization;
use super::runtime_config::{RuntimeConfig, MAX_CONFIG_BYTES};
use crate::conversation::application::{AppCallPolicyEvaluator, DroppedContexts, McpAppAudit};
use crate::core::RunError;
use crate::mcp_servers::{
    application::{BuiltInServer, McpServerSettings, TeamSession, Unfinished},
    domain::{relay_arguments, ConfigurationKey},
};
use crate::timer::clock;
use nessa_conversation_local::mcp_servers::infrastructure::{
    built_in_digest, launch_digest, team_digest, ticket_event_channel, ConfigCheck, ConfigFiles,
    ConfigJsonStore, ConversationGrants, LaunchSettings, LiveMcpServers, McpServerInspector,
    OsTokens, Relay, ResourceTicketStore, TeamSlot, TicketEventReceiver, TokenSource,
    TICKET_EVENT_CHANNEL_CAPACITY,
};
use nessa_conversation_local::mcp_servers::relay_socket::{bind, BoundRelay};
use nessa_conversation_local::mcp_servers::{
    DurableMcpServerAudit, OsConfigFiles, ReqwestExchange,
};
use nessa_conversation_stores::infrastructure::CedarAppCallPolicyEvaluator;
use nessa_deployment::SlotId;
use nessa_gateway_work::mcp_servers::list_fits;
use nessa_mcp_authorization::application::AuthorizationOwner;
use nessa_mcp_authorization::infrastructure::{
    FileAuthorizationAudit, FileRecords, HttpsOAuth, LoopbackCallback,
};
use nessa_sdk::mcp_servers::NoAuthorization;
use nessa_sdk::search_path::LaunchSearchPath;
use nessa_sdk::sessions::SessionId;
use nessa_sdk::{
    acp::sessions::{McpServerList, McpServerSource, StandInSessions, StdioMcpServer},
    clock::RuntimeClock,
    mcp::McpServers,
};
use nessa_telemetry::Runs;
use nessa_timer::{OsEntropy, SystemWallClock};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::mpsc::unbounded_channel;

pub(super) const RESOURCE_TICKET_SWEEP: Duration = Duration::from_secs(5);
pub(super) const RECORDERS_FINISH: Duration = Duration::from_secs(10);

pub(super) struct McpComposition {
    pub(super) servers: McpServers,
    pub(super) launches: LaunchSettings,
    pub(super) relay: Arc<Relay>,
    pub(super) listener: BoundRelay,
    pub(super) key: ConfigurationKey,
    pub(super) resource_tickets: Arc<ResourceTicketStore>,
    pub(super) ticket_events: Option<TicketEventReceiver>,
    pub(super) ticket_recorder: Option<AuditRecorder>,
    pub(super) context_drop_recorder: Option<AuditRecorder>,
    pub(super) team: TeamSlot,
    pub(super) app_policy: Arc<dyn AppCallPolicyEvaluator>,
}

impl McpComposition {
    pub(super) fn start_recorders(
        &mut self,
        audit: Arc<dyn McpAppAudit>,
    ) -> Arc<dyn DroppedContexts> {
        if let Some(events) = self.ticket_events.take() {
            let (stop, stopping) = tokio::sync::oneshot::channel();
            self.ticket_recorder = Some(AuditRecorder {
                what: "ticket ends",
                stop,
                task: tokio::spawn(
                    nessa_conversation_local::mcp_servers::infrastructure::audit_ticket_ends(
                        events,
                        audit.clone(),
                        stopping,
                    ),
                ),
            });
        }
        let (dropped, drops) = unbounded_channel();
        let (stop, stopping) = tokio::sync::oneshot::channel();
        self.context_drop_recorder = Some(AuditRecorder {
            what: "context drops",
            stop,
            task: tokio::spawn(
                nessa_conversation_stores::infrastructure::audit_context_drops(
                    drops, audit, stopping,
                ),
            ),
        });
        Arc::new(nessa_conversation_stores::infrastructure::ContextDropReports(dropped))
    }
}

pub(super) struct AuditRecorder {
    pub(super) what: &'static str,
    pub(super) stop: tokio::sync::oneshot::Sender<()>,
    pub(super) task: tokio::task::JoinHandle<()>,
}

pub(super) async fn finish_recorders(
    recorders: impl IntoIterator<Item = AuditRecorder>,
    bound: Duration,
) {
    let deadline = clock::now() + bound;
    futures_util::future::join_all(recorders.into_iter().map(|recorder| async move {
        let what = recorder.what;
        let _ = recorder.stop.send(());
        match nessa_timer::clock::timeout_at(deadline, recorder.task).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::error!(%error, what, "an MCP App recorder failed"),
            Err(_) => tracing::warn!(
                what,
                "an MCP App recorder was still recording when the gateway stopped"
            ),
        }
    }))
    .await;
}

pub(super) fn relay_socket(namespace: &Path, slot: &SlotId, uid: u32) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(namespace.as_os_str().as_encoded_bytes());
    hasher.update([0]);
    hasher.update(slot.as_str().as_bytes());
    let digest = hasher.finalize();
    let name: String = digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    PathBuf::from(format!("/tmp/nessa-mcp-{uid}")).join(format!("{name}.sock"))
}

pub(super) fn server_environment(
    lookup: impl Fn(&str) -> Option<OsString>,
) -> BTreeMap<OsString, OsString> {
    [
        "HOME", "USER", "LOGNAME", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE", "TZ",
    ]
    .into_iter()
    .filter_map(|key| lookup(key).map(|value| (key.into(), value)))
    .collect()
}

pub(super) fn stand_ins(
    servers: &McpServers,
    gateway: &str,
    socket: &str,
    key: &ConfigurationKey,
    built_in: &[Arc<dyn BuiltInServer>],
) -> Vec<StdioMcpServer> {
    let taken = |name: &str| built_in.iter().any(|server| server.name() == name);
    let mut stand_ins: Vec<StdioMcpServer> = servers
        .configured()
        .iter()
        .filter(|launch| !taken(launch.server.name.as_str()))
        .map(|launch| StdioMcpServer {
            name: launch.server.name.clone(),
            command: gateway.into(),
            args: relay_arguments(socket, &launch.server.name, &launch_digest(key, launch)),
        })
        .collect();
    for remote in servers
        .configured_remotes()
        .into_iter()
        .filter(|remote| !taken(remote.name()))
    {
        stand_ins.push(StdioMcpServer {
            name: remote.name().to_owned(),
            command: gateway.into(),
            args: relay_arguments(
                socket,
                remote.name(),
                &crate::mcp_servers::domain::remote_configuration_digest(
                    key,
                    &remote.id().to_string(),
                    remote.url().as_str(),
                ),
            ),
        });
    }
    for server in built_in {
        stand_ins.push(StdioMcpServer {
            name: server.name().to_owned(),
            command: gateway.into(),
            args: relay_arguments(
                socket,
                server.name(),
                &built_in_digest(key, server.as_ref()),
            ),
        });
    }
    stand_ins
}

pub(super) struct StandIns {
    servers: McpServers,
    gateway: String,
    socket: String,
    key: ConfigurationKey,
    built_in: Vec<Arc<dyn BuiltInServer>>,
    team: TeamSlot,
}
impl StandIns {
    pub(super) fn new(
        servers: McpServers,
        gateway: &Path,
        socket: &Path,
        key: ConfigurationKey,
    ) -> Option<Self> {
        Some(Self {
            servers,
            gateway: gateway.to_str()?.to_owned(),
            socket: socket.to_str()?.to_owned(),
            key,
            built_in: Vec::new(),
            team: TeamSlot::default(),
        })
    }

    pub(super) fn with_team(mut self, team: TeamSlot) -> Self {
        self.team = team;
        self
    }

    fn team_stand_ins(
        &self,
        team: &[crate::mcp_servers::application::TeamStandIn],
    ) -> Vec<StdioMcpServer> {
        let built_in: Vec<_> = self
            .built_in
            .iter()
            .filter(|server| !server.person_credentials())
            .cloned()
            .collect();
        let room = nessa_sdk::acp::sessions::MAX_MCP_SERVERS.saturating_sub(built_in.len());
        let offered: Vec<_> = team.iter().collect();
        if offered.len() > room {
            tracing::warn!(
                offered = offered.len(),
                room,
                "a profile has more remote connectors than an agent takes MCP servers; only the first are offered"
            );
        }
        let mut stand_ins: Vec<StdioMcpServer> = offered
            .into_iter()
            .take(room)
            .map(|stand_in| StdioMcpServer {
                name: stand_in.name.clone(),
                command: self.gateway.clone().into(),
                args: relay_arguments(
                    &self.socket,
                    &stand_in.name,
                    &team_digest(&self.key, stand_in),
                ),
            })
            .collect();
        stand_ins.extend(built_in.iter().map(|server| StdioMcpServer {
            name: server.name().to_owned(),
            command: self.gateway.clone().into(),
            args: relay_arguments(
                &self.socket,
                server.name(),
                &built_in_digest(&self.key, server.as_ref()),
            ),
        }));
        stand_ins
    }

    pub(super) fn with_built_in(mut self, server: Vec<Arc<dyn BuiltInServer>>) -> Self {
        self.built_in = server;
        self
    }
}
impl McpServerSource for StandIns {
    fn servers(&self) -> Vec<StdioMcpServer> {
        stand_ins(
            &self.servers,
            &self.gateway,
            &self.socket,
            &self.key,
            &self.built_in,
        )
    }

    fn servers_for<'a>(
        &'a self,
        session: &'a SessionId,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Vec<StdioMcpServer>> + Send + 'a>> {
        Box::pin(async move {
            let Some(team) = self.team.get().cloned() else {
                tracing::warn!(
                    "a session opened before team connectors were wired; it gets no MCP servers"
                );
                return Vec::new();
            };
            let answer = team.opened(session).await;
            match answer {
                TeamSession::Personal => self.servers(),
                TeamSession::Team(stand_ins) => self.team_stand_ins(&stand_ins),
                TeamSession::Unknown => Vec::new(),
            }
        })
    }
}

pub(super) fn configuration_key(tokens: &dyn TokenSource) -> Option<ConfigurationKey> {
    let mut bytes = [0; 32];
    tokens.fill(&mut bytes).ok()?;
    Some(ConfigurationKey::new(bytes))
}

#[derive(Default)]
pub(super) struct GatewayServers {
    pub(super) offered: Vec<Arc<dyn BuiltInServer>>,
    pub(super) lent_tools: Option<Arc<dyn BuiltInServer>>,
}

pub(super) struct ServerBase {
    pub(super) environment: BTreeMap<OsString, OsString>,
    pub(super) search_path: Arc<dyn LaunchSearchPath>,
    pub(super) hosted: bool,
}

pub(super) async fn compose(
    agents: &mut AgentsConfig,
    socket: &Path,
    gateway: &Path,
    base: ServerBase,
    bundled: bool,
    served: GatewayServers,
    runs: Runs,
) -> Result<Option<McpComposition>, RunError> {
    let ServerBase {
        environment,
        search_path,
        hosted,
    } = base;
    let GatewayServers {
        offered: built_in,
        lent_tools,
    } = served;
    let mut names = HashSet::new();
    if built_in.iter().any(|server| !names.insert(server.name())) {
        return Err(RunError::Agent(
            "built-in MCP server names must be distinct".into(),
        ));
    }
    if built_in
        .iter()
        .any(|server| !crate::mcp_servers::domain::reserved_for_built_in(server.name()))
    {
        return Err(RunError::Agent(format!(
            "built-in MCP server names must start with {}",
            crate::mcp_servers::domain::BUILT_IN_SERVER_PREFIX
        )));
    }
    let app_policy: Arc<dyn AppCallPolicyEvaluator> =
        Arc::new(CedarAppCallPolicyEvaluator::new().map_err(|_| {
            RunError::Agent("the MCP App call policy bundle does not validate".into())
        })?);
    let configured = std::mem::take(&mut agents.mcp_servers);
    let launches = LaunchSettings::new(&configured, bundled, agents.workspace.clone(), environment);
    let (launch_set, remotes) = launches
        .launch_set(&configured)
        .map_err(|problem| RunError::Agent(problem.to_string()))?;
    let servers = McpServers::new(Vec::new(), Arc::new(RuntimeClock::new()))
        .map_err(|error| RunError::Agent(error.to_string()))?;
    servers.give_search_path(search_path);
    servers
        .replace_all(launch_set, remotes)
        .map_err(|error| RunError::Agent(error.to_string()))?;
    let exchange = if hosted {
        ReqwestExchange::hosted()
    } else {
        ReqwestExchange::new()
    };
    if let Some(http) = exchange {
        servers.set_remote_transport(Arc::new(http), Arc::new(NoAuthorization));
    } else {
        tracing::error!("remote MCP is unreachable this run: the HTTP client could not be built");
    }
    for server in &built_in {
        let named = |name: &str| name == server.name();
        if servers
            .configured()
            .iter()
            .any(|launch| named(&launch.server.name))
            || servers
                .configured_remotes()
                .iter()
                .any(|remote| named(remote.name()))
        {
            tracing::warn!(server = server.name(), "a configured MCP server has the name of one the gateway serves itself; it is not offered while that one is");
        }
    }
    let Some(key) = configuration_key(&OsTokens) else {
        tracing::error!(
            "MCP servers are off this run: no key for their configuration digests could be drawn"
        );
        return Ok(None);
    };
    let team = TeamSlot::default();
    let Some(stand_ins) =
        StandIns::new(servers.clone(), gateway, socket, key.clone()).map(|stand_ins| {
            stand_ins
                .with_built_in(built_in.clone())
                .with_team(team.clone())
        })
    else {
        tracing::error!(socket = %socket.display(), gateway = %gateway.display(), "MCP servers are off this run: the gateway's or the relay socket's path is not UTF-8");
        return Ok(None);
    };
    let listener = match bind(socket).await {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!(socket = %socket.display(), %error, "MCP servers are off this run: the relay socket could not be bound");
            return Ok(None);
        }
    };
    let tokens = Arc::new(OsTokens);
    let grants = match &lent_tools {
        Some(_) => ConversationGrants::lending(tokens, socket.to_path_buf()),
        None => ConversationGrants::new(tokens),
    };
    agents.mcp_stand_ins = McpServerList::read_from(Arc::new(stand_ins));
    agents.stand_ins = StandInSessions::granted_by(Arc::new(grants.clone()));
    let relay = Relay::new(Arc::new(servers.clone()), grants, key.clone())
        .with_team(team.clone())
        .with_runs(runs);
    let relay = built_in
        .into_iter()
        .fold(relay, |relay, server| relay.with_built_in(server));
    let relay = lent_tools
        .into_iter()
        .fold(relay, |relay, server| relay.with_lent_tools(server));
    let (ticket_ends, ticket_events) = ticket_event_channel(TICKET_EVENT_CHANNEL_CAPACITY);
    Ok(Some(McpComposition {
        relay: Arc::new(relay),
        team,
        key,
        servers,
        launches,
        listener,
        resource_tickets: Arc::new(ResourceTicketStore::new(
            Arc::new(super::local_auth::SystemClock),
            Arc::new(OsTokens),
            ticket_ends,
        )),
        ticket_events: Some(ticket_events),
        ticket_recorder: None,
        context_drop_recorder: None,
        app_policy,
    }))
}

pub(super) struct ManagedMcp {
    pub(super) settings: McpServerSettings,
    pub(super) authorization: Arc<AuthorizationOwner>,
}

#[cfg_attr(not(all(test, unix)), allow(dead_code))]
pub(super) fn settings(
    mcp: &McpComposition,
    agents: &AgentsConfig,
    config: PathBuf,
    audit: PathBuf,
) -> Result<Option<McpServerSettings>, RunError> {
    Ok(manage(mcp, agents, config, audit)?.map(|managed| managed.settings))
}

pub(super) fn manage(
    mcp: &McpComposition,
    agents: &AgentsConfig,
    config: PathBuf,
    audit: PathBuf,
) -> Result<Option<ManagedMcp>, RunError> {
    manage_over(mcp, agents, Arc::new(OsConfigFiles::new(config)), audit)
}

#[cfg_attr(not(all(test, unix)), allow(dead_code))]
pub(super) fn settings_over(
    mcp: &McpComposition,
    agents: &AgentsConfig,
    files: Arc<dyn ConfigFiles>,
    audit: PathBuf,
) -> Result<Option<McpServerSettings>, RunError> {
    Ok(manage_over(mcp, agents, files, audit)?.map(|managed| managed.settings))
}

fn manage_over(
    mcp: &McpComposition,
    agents: &AgentsConfig,
    files: Arc<dyn ConfigFiles>,
    audit: PathBuf,
) -> Result<Option<ManagedMcp>, RunError> {
    let Some(fallback) = fallback_agents(agents) else {
        tracing::error!(
            "MCP server settings are off this run: the workspace path is not UTF-8, \
             so a first write could not store it as it is"
        );
        return Ok(None);
    };
    let store = ConfigJsonStore::new(
        files,
        ConfigCheck {
            limit: MAX_CONFIG_BYTES,
            parses: Box::new(|bytes| RuntimeConfig::parse(bytes).is_ok()),
        },
        fallback,
        Arc::new(RuntimeClock::new()),
        mcp.key.clone(),
    );
    let audit_clock = Arc::new(super::local_auth::SystemClock);
    let server_audit = DurableMcpServerAudit::new(audit.clone(), audit_clock)
        .map_err(|_| RunError::Agent("the MCP server audit could not be opened".into()))?;
    let parent = audit
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| audit.clone());
    let records = Arc::new(FileRecords::new(parent.join("mcp-authorization")));
    let writer = records.writer_available();
    let http: Arc<dyn nessa_mcp_authorization::application::OAuthHttp> = match HttpsOAuth::new() {
        Some(client) => Arc::new(client),
        None => Arc::new(RefusingOAuth),
    };
    let authorization = Arc::new(AuthorizationOwner::new(
        records,
        Arc::new(FileAuthorizationAudit::new(
            parent.join("mcp-authorization-audit.jsonl"),
        )),
        http,
        Arc::new(LoopbackCallback),
        Arc::new(SystemWallClock),
        Arc::new(OsEntropy),
        Arc::new(NamedDrain(mcp.servers.clone())),
        Arc::new(ConfiguredResources(mcp.servers.clone())),
        writer,
    ));
    mcp.servers
        .set_authorization(Arc::new(TransportAuthorization::new(authorization.clone())));
    Ok(Some(ManagedMcp {
        settings: McpServerSettings::new(
            Arc::new(store),
            Arc::new(server_audit),
            Arc::new(LiveMcpServers::new(
                Arc::new(mcp.servers.clone()),
                mcp.launches.clone(),
            )),
            Arc::new(McpServerInspector::new(
                Arc::new(mcp.servers.clone()),
                mcp.launches.clone(),
                Arc::new(RuntimeClock::new()),
            )),
            list_fits,
            authorization.clone(),
        ),
        authorization,
    }))
}

struct ConfiguredResources(McpServers);

impl nessa_mcp_authorization::application::ResourceLookup for ConfiguredResources {
    fn resource(&self, server: uuid::Uuid) -> Option<String> {
        self.0
            .configured_remotes()
            .into_iter()
            .find(|remote| remote.id() == server)
            .map(|remote| remote.url().as_str().to_owned())
    }
}

struct NamedDrain(McpServers);

#[async_trait::async_trait]
impl nessa_mcp_authorization::application::SessionDrain for NamedDrain {
    async fn drain(&self, server_name: &str) {
        self.0.close_named(server_name);
    }
}

struct RefusingOAuth;

#[async_trait::async_trait]
impl nessa_mcp_authorization::application::OAuthHttp for RefusingOAuth {
    async fn get(
        &self,
        _url: &str,
    ) -> Result<
        nessa_mcp_authorization::application::OAuthResponse,
        nessa_mcp_authorization::application::OAuthCallFailure,
    > {
        Err(nessa_mcp_authorization::application::OAuthCallFailure::NotSent)
    }

    async fn post_form(
        &self,
        _url: &str,
        _body: &str,
    ) -> Result<
        nessa_mcp_authorization::application::OAuthResponse,
        nessa_mcp_authorization::application::OAuthCallFailure,
    > {
        Err(nessa_mcp_authorization::application::OAuthCallFailure::NotSent)
    }

    async fn post_json(
        &self,
        _url: &str,
        _body: &str,
    ) -> Result<
        nessa_mcp_authorization::application::OAuthResponse,
        nessa_mcp_authorization::application::OAuthCallFailure,
    > {
        Err(nessa_mcp_authorization::application::OAuthCallFailure::NotSent)
    }
}

fn fallback_agents(agents: &AgentsConfig) -> Option<serde_json::Map<String, serde_json::Value>> {
    Some(serde_json::Map::from_iter([(
        "workspace".to_owned(),
        agents.workspace.to_str()?.into(),
    )]))
}

pub(super) async fn stop(
    settings: Option<&McpServerSettings>,
    servers: &McpServers,
) -> Result<(), Unfinished> {
    let drained = match settings {
        Some(settings) => settings.shutdown().await,
        None => Ok(()),
    };
    servers.stop().await;
    drained
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/mcp_servers.rs"]
mod tests;

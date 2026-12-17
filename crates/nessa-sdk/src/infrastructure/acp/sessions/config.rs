//! Trusted host configuration for launching and supervising an ACP process.
#![deny(missing_docs)]

use super::StandInSessions;
use crate::application::agent_execution::{
    agents::AgentError,
    permissions::{ConfiguredRefusal, PermissionRules, ReviewNotices},
    providers::{ExecutableUseSnapshot, HarnessHost, HarnessMcpRelay, UserImageSource},
};
use crate::domain::agent_execution::permissions::{
    PermissionDeadlinePolicy, PermissionOfferPolicy,
};
use crate::domain::agent_execution::sessions::SessionId;
use crate::infrastructure::acp::executions::prompt_content;
use crate::infrastructure::clock::Clock;
use crate::infrastructure::workspace_paths::WorkspacePaths;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, HashSet},
    ffi::{OsStr, OsString},
    fmt,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

/// Trusted stdio MCP server. This is host configuration, never model-supplied input.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdioMcpServer {
    /// Unique ASCII server name (letters, digits, hyphen, underscore; at most
    /// [`MAX_MCP_SERVER_NAME_BYTES`]).
    pub name: String,
    /// Absolute UTF-8 executable path, launched directly without shell interpolation.
    pub command: PathBuf,
    /// Ordered UTF-8 arguments. Never put credentials here: any process list shows them.
    #[serde(default)]
    pub args: Vec<String>,
}
impl StdioMcpServer {
    /// Why this server cannot be launched as configured, or `None` when it
    /// can: a name of ASCII letters, digits, `-` and `_`, 1 to
    /// [`MAX_MCP_SERVER_NAME_BYTES`] bytes, without
    /// `__` and neither starting nor ending with `_` (a harness names a tool
    /// `mcp__<server>__<tool>`, so the server's name must not run into the
    /// separators on either side); an absolute UTF-8
    /// executable; at most [`MAX_MCP_SERVER_ARGS`] arguments of at most
    /// [`MAX_MCP_SERVER_ARG_BYTES`] bytes, none holding NUL. The rules for
    /// one server; [`Self::problem_in`] adds the set's.
    pub fn problem(&self) -> Option<McpServerProblem> {
        if server_name_unacceptable(&self.name) {
            return Some(McpServerProblem::Name {
                server: self.name.clone(),
            });
        }
        if !self.command.is_absolute() || self.command.to_str().is_none() {
            return Some(McpServerProblem::Command {
                server: self.name.clone(),
            });
        }
        if self.args.len() > MAX_MCP_SERVER_ARGS
            || self
                .args
                .iter()
                .any(|arg| arg.len() > MAX_MCP_SERVER_ARG_BYTES || arg.contains('\0'))
        {
            return Some(McpServerProblem::Arguments {
                server: self.name.clone(),
            });
        }
        None
    }
    /// Why `servers` cannot be launched together, or `None` when they can:
    /// at most [`MAX_MCP_SERVERS`], each without a [`Self::problem`], each
    /// under a name of its own. The one statement of the set's rules: an ACP
    /// binding ([`AcpConfig`]) and the MCP client
    /// ([`McpServers`](crate::infrastructure::mcp::McpServers), when it is
    /// built and when its set is replaced) both ask it. The first problem
    /// found is the one returned, the count before any server's.
    pub fn problem_in<'a>(
        servers: impl IntoIterator<Item = &'a StdioMcpServer>,
    ) -> Option<McpServerProblem> {
        let servers: Vec<_> = servers.into_iter().collect();
        if servers.len() > MAX_MCP_SERVERS {
            return Some(McpServerProblem::TooMany);
        }
        let mut names = HashSet::new();
        servers.into_iter().find_map(|server| {
            server.problem().or_else(|| {
                (!names.insert(&server.name)).then(|| McpServerProblem::DuplicateName {
                    server: server.name.clone(),
                })
            })
        })
    }
}

/// Whether `name` cannot be an MCP server name: empty, longer than
/// [`MAX_MCP_SERVER_NAME_BYTES`], holding `__`, starting or ending with `_`,
/// or holding anything but ASCII letters, digits, `-` and `_`. The one check
/// [`StdioMcpServer::problem`] and a remote server's name both ask.
pub fn server_name_unacceptable(name: &str) -> bool {
    name.is_empty()
        || name.len() > MAX_MCP_SERVER_NAME_BYTES
        || name.contains("__")
        || name.starts_with('_')
        || name.ends_with('_')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The most MCP servers one set may hold: what an ACP binding is given and
/// what the MCP client runs ([`StdioMcpServer::problem_in`]).
pub const MAX_MCP_SERVERS: usize = 16;
/// The most bytes in an MCP server's name ([`StdioMcpServer::problem`]).
pub const MAX_MCP_SERVER_NAME_BYTES: usize = 64;
/// The most arguments an MCP server is started with
/// ([`StdioMcpServer::problem`]).
pub const MAX_MCP_SERVER_ARGS: usize = 64;
/// The most bytes in one of an MCP server's arguments
/// ([`StdioMcpServer::problem`]).
pub const MAX_MCP_SERVER_ARG_BYTES: usize = 8192;

/// Why a server, or a set of servers, cannot be launched as configured. The
/// one owner of those rules is [`StdioMcpServer::problem_in`] (with
/// [`StdioMcpServer::problem`] for one server's), and, for what a server
/// process is started with,
/// [`McpServerLaunch::problem`](crate::infrastructure::mcp::McpServerLaunch::problem).
/// Branch on the variant; the text is for people. No variant carries an
/// environment variable's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpServerProblem {
    /// More than [`MAX_MCP_SERVERS`] servers.
    TooMany,
    /// Two servers are configured under this name.
    DuplicateName {
        /// The name configured twice.
        server: String,
    },
    /// The name is empty, longer than [`MAX_MCP_SERVER_NAME_BYTES`], holds `__`, starts or ends
    /// with `_`, or holds anything but ASCII letters, digits, `-` and `_`.
    Name {
        /// The name as it is configured.
        server: String,
    },
    /// The executable is not an absolute UTF-8 path.
    Command {
        /// The server's name.
        server: String,
    },
    /// More than [`MAX_MCP_SERVER_ARGS`] arguments, or one longer than
    /// [`MAX_MCP_SERVER_ARG_BYTES`] or holding NUL.
    Arguments {
        /// The server's name.
        server: String,
    },
    /// An environment variable's name is empty, longer than
    /// [`MAX_MCP_ENVIRONMENT_NAME_BYTES`](crate::infrastructure::mcp::MAX_MCP_ENVIRONMENT_NAME_BYTES),
    /// starts with a digit, or holds anything but ASCII letters, digits and
    /// `_`.
    EnvironmentName {
        /// The server's name.
        server: String,
        /// The variable's name, any byte that is not UTF-8 replaced; never
        /// its value.
        name: String,
    },
    /// An environment variable's name is one a server may not be given:
    /// [`MCP_SESSION_VARIABLE`](crate::infrastructure::mcp::MCP_SESSION_VARIABLE),
    /// which carries a host's session token to its stand-ins.
    ReservedEnvironmentName {
        /// The server's name.
        server: String,
        /// The reserved name.
        name: String,
    },
    /// An environment variable's value holds NUL, which no process can be
    /// given.
    EnvironmentValue {
        /// The server's name.
        server: String,
        /// The variable's name; never its value.
        name: String,
    },
    /// A remote server's URL is not HTTPS, or HTTP on an explicit loopback
    /// host, or it carries userinfo or a fragment.
    Url {
        /// The server's name.
        server: String,
    },
    /// Two remote servers are stored under this id.
    DuplicateServerId {
        /// One of the servers.
        server: String,
    },
}
impl fmt::Display for McpServerProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMany => write!(f, "at most {MAX_MCP_SERVERS} MCP servers"),
            Self::DuplicateName { server } => {
                write!(f, "two MCP servers are configured as {server:?}")
            }
            Self::Name { server } => write!(f, "invalid MCP server name {server:?}"),
            Self::Command { server } => write!(
                f,
                "the MCP server {server:?}'s executable must be an absolute UTF-8 path"
            ),
            Self::Arguments { server } => {
                write!(f, "invalid arguments for the MCP server {server:?}")
            }
            Self::EnvironmentName { server, name } => write!(
                f,
                "invalid environment variable name {name:?} for the MCP server {server:?}"
            ),
            Self::ReservedEnvironmentName { server, name } => write!(
                f,
                "{name} is reserved and cannot be given to the MCP server {server:?}"
            ),
            Self::EnvironmentValue { server, name } => write!(
                f,
                "the environment variable {name} of the MCP server {server:?} holds NUL"
            ),
            Self::Url { server } => write!(
                f,
                "the MCP server {server:?}'s URL must be https, or http on loopback, with no userinfo or fragment"
            ),
            Self::DuplicateServerId { server } => {
                write!(f, "two remote MCP servers share an id ({server:?})")
            }
        }
    }
}
impl std::error::Error for McpServerProblem {}

/// Where an ACP binding reads its MCP servers from: a host's live set, read
/// once at each provider open ([`McpServerList::opened`]).
pub trait McpServerSource: Send + Sync {
    /// The servers a provider open is given now. Called on the open's task,
    /// so it must not block; it may be called from several opens at once.
    fn servers(&self) -> Vec<StdioMcpServer>;

    /// The servers an open of `session` is given now; [`Self::servers`]
    /// unless the source tells sessions apart.
    fn servers_for<'a>(
        &'a self,
        _session: &'a SessionId,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Vec<StdioMcpServer>> + Send + 'a>> {
        let servers = self.servers();
        Box::pin(async move { servers })
    }
}

/// The MCP servers an [`AcpConfig`] gives its provider opens: a fixed list,
/// or a host's [`McpServerSource`] read once for each open. An open keeps
/// what it read for its provider session's life, through every restart of
/// its process, so a harness already running keeps the servers it was given
/// while a later open is given the source's servers then.
#[derive(Clone, Default)]
pub struct McpServerList {
    source: Option<Arc<dyn McpServerSource>>,
    servers: Arc<[StdioMcpServer]>,
}
impl McpServerList {
    /// No MCP servers.
    pub fn none() -> Self {
        Self::default()
    }
    /// The same `servers` for every open.
    pub fn fixed(servers: Vec<StdioMcpServer>) -> Self {
        Self {
            source: None,
            servers: servers.into(),
        }
    }
    /// What `source` says at each open.
    pub fn read_from(source: Arc<dyn McpServerSource>) -> Self {
        Self {
            source: Some(source),
            servers: Arc::new([]),
        }
    }
    /// The servers as they are now: the fixed list, or what the source says
    /// now. Two calls on a list read from a source may differ; a provider
    /// open reads once, through [`Self::opened`].
    pub fn current(&self) -> Arc<[StdioMcpServer]> {
        match &self.source {
            Some(source) => source.servers().into(),
            None => self.servers.clone(),
        }
    }
    /// For one provider open: the servers as they are now, fixed for that
    /// open. The ACP binding asks this itself, once per open; a host calls it
    /// only to check what an open would be given.
    pub fn opened(&self) -> Self {
        Self {
            source: None,
            servers: self.current(),
        }
    }
    /// [`Self::opened`] for an open of `session`: what the source says for
    /// that session now.
    pub async fn opened_for(&self, session: Option<&SessionId>) -> Self {
        let servers = match (&self.source, session) {
            (Some(source), Some(session)) => source.servers_for(session).await.into(),
            _ => self.current(),
        };
        Self {
            source: None,
            servers,
        }
    }
}
struct Relayed {
    servers: McpServerList,
    relay: Arc<dyn HarnessMcpRelay>,
}

impl Relayed {
    fn mapped(&self, servers: &[StdioMcpServer]) -> Vec<StdioMcpServer> {
        servers
            .iter()
            .filter_map(|server| {
                let (command, args) = self.relay.command(&server.command, &server.args)?;
                Some(StdioMcpServer {
                    name: server.name.clone(),
                    command,
                    args,
                })
            })
            .collect()
    }
}

impl McpServerSource for Relayed {
    fn servers(&self) -> Vec<StdioMcpServer> {
        self.mapped(&self.servers.current())
    }

    fn servers_for<'a>(
        &'a self,
        session: &'a SessionId,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Vec<StdioMcpServer>> + Send + 'a>> {
        Box::pin(async move {
            let opened = self.servers.opened_for(Some(session)).await;
            self.mapped(&opened.current())
        })
    }
}

impl fmt::Debug for McpServerList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.source {
            Some(_) => f.write_str("McpServerList(read at each open)"),
            None => f.debug_list().entries(self.servers.iter()).finish(),
        }
    }
}

/// Where an ACP binding reads credentials that can change while it is
/// configured: a host's current ones, read once at each provider open and
/// added to that open's [`AcpConfig::credential_environment`].
pub trait OpenCredentialSource: Send + Sync {
    /// The variables a provider open is given now. Called on the open's task,
    /// so it must not block; it may be called from several opens at once.
    fn variables(&self) -> BTreeMap<OsString, OsString>;
}

/// The credentials an [`AcpConfig`] reads at each provider open: none, or a
/// host's [`OpenCredentialSource`]. An open keeps what it read for its
/// provider session's life, through every restart of its process, so a
/// harness already running keeps the credentials it was given while a later
/// open is given the source's then.
#[derive(Clone, Default)]
pub struct OpenCredentials {
    source: Option<Arc<dyn OpenCredentialSource>>,
}
impl OpenCredentials {
    /// Nothing beyond [`AcpConfig::credential_environment`].
    pub fn none() -> Self {
        Self::default()
    }
    /// What `source` says at each open.
    pub fn read_from(source: Arc<dyn OpenCredentialSource>) -> Self {
        Self {
            source: Some(source),
        }
    }
    /// The variables as they are now; empty without a source.
    pub(crate) fn current(&self) -> BTreeMap<OsString, OsString> {
        self.source
            .as_ref()
            .map(|source| source.variables())
            .unwrap_or_default()
    }
}
impl std::fmt::Debug for OpenCredentials {
    /// Names whether there is a source, never a value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenCredentials")
            .field("source", &self.source.is_some())
            .finish()
    }
}

/// The session settings keys of [`ProviderSettings::session`] a binding
/// passes on: the provider's model mapping and credential helpers. Any other
/// key is dropped, whatever the host put there.
pub const PROVIDER_SESSION_KEYS: [&str; 5] = [
    "modelOverrides",
    "awsAuthRefresh",
    "awsCredentialExport",
    "gcpAuthRefresh",
    "apiKeyHelper",
];

/// What the agent's own user settings ask for, read by the host for one
/// account and forwarded without the settings file itself being loaded, so
/// nothing else in it (permission rules, plugins, hooks, extra directories)
/// can widen the host's approval preset. Only the Claude binding reads it; every
/// other binding ignores it.
///
/// Excluded from restoration identity: the host moves each provider selector
/// it names out of this map into [`AcpConfig::environment`], which is hashed,
/// so nothing here may be one.
/// Never persisted by the SDK and never placed on a command line, because
/// `environment` may hold the provider's credentials.
#[derive(Clone, Default, PartialEq)]
pub struct ProviderSettings {
    /// Variables the settings set for the agent's process. A name the binding
    /// sets for its own launch, or one already set by the host's environment
    /// maps, is left out.
    pub environment: BTreeMap<OsString, OsString>,
    /// Settings the agent applies to its session, sent beside the host's own
    /// session settings, which win where both name a key.
    pub session: serde_json::Map<String, serde_json::Value>,
    /// The ID the account's provider serves a catalog model under, keyed by
    /// the catalog ID, where the two differ: on Amazon Bedrock, `gpt-6-astra`
    /// is sent as `global.openai.gpt-6-astra`. A profile that selects the
    /// model by ID sends and checks this one; the session's identity keeps
    /// the catalog ID.
    pub model_ids: BTreeMap<String, String>,
}

impl ProviderSettings {
    /// The ID to send for the catalog model `model_id`.
    pub fn model_id<'a>(&'a self, model_id: &'a str) -> &'a str {
        self.model_ids
            .get(model_id)
            .map_or(model_id, String::as_str)
    }
}

impl std::fmt::Debug for ProviderSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderSettings")
            .field("environment", &self.environment.keys().collect::<Vec<_>>())
            .field("session", &self.session.keys().collect::<Vec<_>>())
            .field("model_ids", &self.model_ids)
            .finish()
    }
}

/// Host-owned launch configuration. Environment is explicit, never inherited by
/// the adapter. Use the normal HOME/auth environment without extracting secrets.
/// Only trusted composition may choose the executable and its arguments.
#[derive(Clone)]
pub struct AcpConfig {
    /// Trusted provider executable and the authority required before each launch.
    /// The adapter admits a distinct use generation immediately before spawning it.
    pub executable: ExecutableUseSnapshot,
    /// Noncredential arguments passed verbatim in order, after
    /// [`Self::staged_runtime_arguments`]. Every entry enters the restoration
    /// fingerprint, including an absolute path: `--config /profiles/staging.toml`
    /// selects a profile. Nothing infers a staged runtime path from the
    /// argument's shape. The fingerprint's inputs are listed on `fingerprint`
    /// in `acp/sessions/identity.rs`. Never place secrets in arguments. Only
    /// trusted composition may supply them.
    pub arguments: Vec<OsString>,
    /// Bundled runtime paths this host placed, forwarded ahead of
    /// [`Self::arguments`]. Composition sets these from the staged runtime it
    /// owns — the adapter entry beside the bundled executable — and a release
    /// moves them with that executable. They are hashed only into the launch
    /// fingerprint. Empty when the executable is the ACP implementation
    /// itself. A path left in [`Self::arguments`] is not one of these.
    pub staged_runtime_arguments: Vec<OsString>,
    /// Identity environment forwarded to the child. Every entry enters the
    /// restoration fingerprint, in key order: vendor account directories and
    /// endpoint or profile selectors (`ANTHROPIC_BASE_URL` and the same kind
    /// of variable). Process plumbing belongs in [`Self::runtime_environment`];
    /// credentials belong in [`Self::credential_environment`]. The fingerprint's
    /// inputs are listed on `fingerprint` in `acp/sessions/identity.rs`. Parent
    /// variables are cleared; this map, `runtime_environment`, and
    /// `credential_environment` supply the child.
    pub environment: BTreeMap<OsString, OsString>,
    /// Process plumbing forwarded to the child and hashed only into the launch
    /// fingerprint: `PATH`, `TMPDIR`, `USER`, `LOGNAME`, `CODEX_PATH`, and
    /// `CLAUDE_CODE_EXECUTABLE`. Composition puts those keys here rather than in
    /// [`Self::environment`]. They do not select a saved native session.
    pub runtime_environment: BTreeMap<OsString, OsString>,
    /// Host-supplied credentials forwarded verbatim, without discovery or extraction.
    /// Excluded from restoration identity so credentials may rotate; the fingerprint's inputs
    /// are listed on `fingerprint` in `acp/sessions/identity.rs`. Do not put context
    /// selectors here. Rotation assumes the same intended provider account/context;
    /// keep account/profile namespaces in environment when switching accounts.
    /// Keys must not overlap environment. Never persisted by the SDK.
    pub credential_environment: BTreeMap<OsString, OsString>,
    /// Credentials read again at each provider open and added to that open's
    /// [`Self::credential_environment`]: a host's sign-in that can begin or
    /// end while this configuration is in use. Excluded from restoration
    /// identity, like [`Self::credential_environment`]. Where any of its
    /// names is already set by [`Self::environment`],
    /// [`Self::runtime_environment`] or [`Self::credential_environment`], that
    /// setting wins and the open credentials are left out whole, logged.
    pub open_credentials: OpenCredentials,
    /// The agent's own user settings for this launch's account, forwarded as
    /// [`ProviderSettings`] describes. Empty when the host forwards none.
    pub provider_settings: ProviderSettings,
    /// Absolute path used as the child working directory and ACP session workspace. It must exist
    /// and be accessible when the process starts. Must be UTF-8 because ACP encodes
    /// the workspace in JSON; invalid paths return Configuration before launch.
    pub workspace: PathBuf,
    /// Whether this binding accepts provider tool events and permission requests. When false,
    /// tool events are protocol errors and permission requests are cancelled; this switch is not
    /// an OS filesystem sandbox.
    pub tools_enabled: bool,
    /// Trusted MCP servers exposed by profiles that support MCP, read once at each provider
    /// open ([`McpServerList::opened`]) and kept for that provider session's life. None
    /// disables custom tools. Servers require tools_enabled.
    /// Excluded from restoration identity: like `stand_ins`, they are attached to each provider
    /// open rather than selecting the provider context, so changing them leaves a saved session
    /// restorable; the fingerprint's inputs are listed on `fingerprint` in
    /// `acp/sessions/identity.rs`.
    pub mcp_servers: McpServerList,
    /// Where each provider open's MCP server processes get their per-open environment, and the
    /// results its stand-ins forward are taken from: a host's grant for the SDK session being
    /// opened, held for that provider session's life.
    /// Excluded from restoration identity, like credentials; the fingerprint's inputs are listed
    /// on `fingerprint` in `acp/sessions/identity.rs`. Held in memory only: no session
    /// snapshot records it, since a snapshot records the provider context, not the launch.
    pub stand_ins: StandInSessions,
    /// Allowed permission decisions offered for provider requests. Provider choices are
    /// restricted to this policy; the selected profile must support every configured scope. An
    /// answer still requires verified caller attribution and audit delivery.
    pub permissions: PermissionOfferPolicy,
    /// What a refusal does. Continue leaves the turn running. A stopping
    /// outcome is refused at startup when this binding cannot honor it.
    pub refusal: ConfiguredRefusal,
    /// How long an unanswered permission waits, and the outcome taken when
    /// that wait ends. Host policy for this open, like [`Self::refusal`]: it
    /// is not part of the restoration fingerprint. Composition installs
    /// [`PermissionDeadlinePolicy::standard`].
    pub permission_deadlines: PermissionDeadlinePolicy,
    /// Deadline for the whole `initialize` exchange, which is mostly the operating system's work
    /// rather than the provider's: `exec`, any first-execution scan of a newly written
    /// executable, the runtime's own boot, and only then a short protocol round trip. A freshly
    /// installed or updated runtime is scanned on first use and can take tens of seconds longer
    /// than the same executable a second time, so size this for the cold case.
    ///
    /// It is measured from the start of the adapter's worker task, which is spawned immediately
    /// after the process is: scheduling that task is not charged to this budget, and neither is
    /// anything before the process is launched. Provider notifications and provider-originated
    /// requests arriving during the exchange are answered within the same budget rather than
    /// extending it.
    ///
    /// Expiry fails with [`AgentError::StartupDeadline`] naming
    /// [`AgentStartupPhase::Initialize`](crate::application::agent_execution::agents::AgentStartupPhase::Initialize).
    /// Must be positive and fit the runtime clock. It is not required to exceed
    /// [`Self::startup_timeout`], but a launch budget smaller than the protocol budget inverts
    /// the intent of having two.
    pub launch_timeout: Duration,
    /// Deadline for protocol work after the child has answered `initialize`: session creation or
    /// restoration, and session configuration. It starts when that answer arrives, so it is not
    /// reduced by a slow launch, and it does not need to allow for one. Expiry fails with
    /// [`AgentError::StartupDeadline`] naming the step that was still waiting. Must be positive
    /// and fit the runtime clock; represented as a Duration, not an integer number of
    /// milliseconds.
    pub startup_timeout: Duration,
    /// None leaves execution unbounded in time (the default policy).
    /// Some sets an explicit total runtime limit, not a stuck-agent detector.
    /// It starts when the request is submitted and runs without restarting
    /// through reading the message's images, prompt writing, and execution:
    /// time spent on a slow image source is time the agent does not get. The
    /// read also has a bound of its own that this value can only shorten; see
    /// `images`.
    /// The duration must be positive and fit the runtime clock; expiry cancels
    /// the execution and starts process cleanup.
    pub execution_timeout: Option<Duration>,
    /// Positive shared grace interval for cooperative cancellation delivery and process exit.
    /// Initial and fallback cancellation writes consume the same interval; forced cleanup
    /// uses `kill_timeout` afterward. Each mandatory audit call has its own interval, so this
    /// is not a total close deadline. Must fit the runtime clock.
    pub shutdown_grace: Duration,
    /// Positive wait interval for forced process cleanup and child reaping. Cleanup may use this
    /// bound for multiple stages; it is not a total shutdown deadline. Must fit the runtime
    /// clock.
    pub kill_timeout: Duration,
    /// Maximum number of buffered execution events, from 1 through 4096 inclusive. A full event
    /// buffer fails execution rather than silently dropping audit-relevant updates. All process
    /// generations also share a 32 MiB budget for queued event storage and decoded payloads.
    /// An event exceeding the remaining byte budget fails with Backpressure even with free slots.
    /// Dequeue/drop releases its charge; consumer-retained events, domain state, decoding,
    /// audit copies, and allocator/channel overhead are outside this queue budget.
    pub event_capacity: usize,
    /// Maximum size in bytes of a frame this host writes, from 1024 through 16 MiB
    /// inclusive. An oversized outgoing frame fails transport processing. A user message
    /// that cannot fit one frame once encoded is refused when it is submitted, before it is
    /// accepted, with `AgentError::MessageTooLarge`; about 2 KiB of every frame is reserved
    /// for the request around the message. Writing a frame may take one second, plus one
    /// more for each whole mebibyte of it. What the agent may send is bounded separately by
    /// `max_incoming_frame_bytes`.
    pub max_frame_bytes: usize,
    /// Maximum size in bytes of a frame this host accepts from the agent process, from 1024
    /// through 16 MiB inclusive. An oversized incoming frame fails transport processing.
    ///
    /// This is the buffer the agent subprocess can make the host allocate for one frame, so
    /// it is set from the largest answer an agent is expected to send rather than from the
    /// largest prompt this host writes: raising `max_frame_bytes` to carry images does not
    /// have to raise what an agent can demand. Incoming frames also share a fixed limit of
    /// 65,536 JSON values and object keys, including ignored fields, to bound collection
    /// allocation before envelope validation.
    pub max_incoming_frame_bytes: usize,
    /// Where the bytes of a user message's images come from. `None` means this
    /// process cannot deliver images, so its binding offers no image input. With
    /// a source, an image is still sent only to an agent that advertised
    /// `promptCapabilities.image`, and one encoded message must fit
    /// `max_frame_bytes`: base64 grows image bytes by a third.
    ///
    /// The source is read on the task that submitted the message, never on the
    /// task that owns the agent process, so a slow source delays that one
    /// message and nothing else: the active execution, permission answers, and
    /// close all go on. All the images of one message are given ten seconds
    /// together, less when `execution_timeout` (or, for native steering, the
    /// five-second steering deadline) is shorter, and ten seconds even when
    /// `execution_timeout` is `None`. Past that, or when the source panics, the
    /// message fails with `UserImageError::Unavailable`, nothing is sent, and
    /// the context stays usable. Closing the context abandons the read.
    ///
    /// Reading is not free of the operation's own deadline: it spends that
    /// deadline rather than adding to it, so an execution bounded by
    /// `execution_timeout`, and a native steering, are finished or failed
    /// within the interval they were promised. Writing the frame may still take
    /// the extra time its size is allowed.
    ///
    /// Encoded bytes wait in the session's command queue until the worker turns
    /// them into a frame, so one session holds at most twice `max_frame_bytes`
    /// of them at a time. A message whose images would exceed that waits behind
    /// nothing and is refused with `AgentError::Busy` before a byte is read.
    pub images: Option<Arc<dyn UserImageSource>>,
    /// Where every protocol deadline above is measured — `launch_timeout`,
    /// `startup_timeout`, `execution_timeout`, the steering acknowledgement,
    /// cooperative cancellation and audit within `shutdown_grace`, an image
    /// read, a frame's write allowance, and session deletion's.
    /// [`RuntimeClock`](crate::infrastructure::clock::RuntimeClock) outside
    /// tests. Waiting for the process itself to exit is not measured on it:
    /// see [`crate::infrastructure::clock`].
    pub clock: Arc<dyn Clock>,
    /// Where a read or search review's target paths resolve, so its deadline
    /// class can tell a path inside [`Self::workspace`] from one that leaves.
    /// [`FilesystemPaths`](crate::infrastructure::workspace_paths::FilesystemPaths)
    /// outside tests. It is called off the worker's task and given up on after
    /// a short bound, so a stuck mount makes the review the deny class.
    pub workspace_paths: Arc<dyn WorkspacePaths>,
    /// Scoped allow and deny rules for this workspace. Idle rules ask every
    /// time. Claude and Codex composition installs the gateway's store;
    /// OpenCode keeps the idle one. Not part of the restoration fingerprint:
    /// a rule is the owner's decision about a tool, not which provider context
    /// a saved session restores.
    pub permission_rules: Arc<dyn PermissionRules>,
    /// Where a review that is left waiting is announced, and cleared when it
    /// ends. Idle notices announce nothing.
    pub review_notices: Arc<dyn ReviewNotices>,
}
impl AcpConfig {
    /// Arguments the child is given: the staged runtime paths, then
    /// [`Self::arguments`].
    pub(crate) fn command_arguments(&self) -> impl Iterator<Item = &OsStr> {
        self.staged_runtime_arguments
            .iter()
            .chain(&self.arguments)
            .map(OsString::as_os_str)
    }

    /// This configuration for one provider open: its open credentials read
    /// now and added to [`Self::credential_environment`], and no source left
    /// to read again. Each binding builds its open's process factory from
    /// this, so every start of that open's process — a relaunch included —
    /// is given what was read here, and a sign-in that begins or ends later
    /// reaches the next open. A variable configured for the agent under a
    /// name they use wins, and the open credentials are left out whole,
    /// logged, so two halves of one setting never mix.
    pub(crate) fn with_open_credentials(&self) -> Self {
        let mut config = self.clone();
        let read = self.open_credentials.current();
        if read.keys().any(|name| {
            config.environment.contains_key(name)
                || config.runtime_environment.contains_key(name)
                || config.credential_environment.contains_key(name)
        }) {
            tracing::warn!("a configured agent credential has the name of an open credential; the open credentials are left out");
        } else {
            config.credential_environment.extend(read);
        }
        config.open_credentials = OpenCredentials::none();
        config
    }

    /// This configuration for a harness `host` starts. Its provider
    /// credentials (open credentials included) are always left behind: the
    /// host supplies the model credential. A host that runs the harness on
    /// this machine ([`HarnessHost::paths_here`]) keeps everything else,
    /// the chat's own resolved workspace included,
    /// its MCP servers read per session as for any open here, and adds its
    /// [`HarnessHost::context_environment`] to the identity environment; any
    /// other host gets [`Self::on_host`].
    pub(crate) fn for_host(&self, host: &Arc<dyn HarnessHost>) -> Self {
        if !host.paths_here() {
            return self.on_host(
                host.workspace().to_path_buf(),
                crate::application::agent_execution::providers::relay_of(host),
            );
        }
        let mut environment = without_provider_variables(&self.environment);
        environment.extend(host.context_environment());
        Self {
            environment,
            runtime_environment: without_provider_variables(&self.runtime_environment),
            credential_environment: BTreeMap::new(),
            open_credentials: OpenCredentials::none(),
            provider_settings: ProviderSettings::default(),
            ..self.clone()
        }
    }

    /// This configuration with `environment` choosing the agent's native
    /// context, as [`HarnessHost::context_environment`] chose it for a host
    /// that ran the agent here.
    pub(crate) fn in_context(&self, environment: Vec<(OsString, OsString)>) -> Self {
        let mut config = self.clone();
        config.environment.extend(environment);
        config
    }

    /// The [`HarnessLaunch`] for one start on `host`, with the binding's own
    /// `launch` variables: what this configuration starts here, without
    /// credentials, when the host runs its harness here.
    pub(crate) fn host_launch(
        &self,
        host: &Arc<dyn HarnessHost>,
        launch: BTreeMap<OsString, OsString>,
    ) -> crate::application::agent_execution::providers::HarnessLaunch {
        let here = host.paths_here().then(|| {
            let mut environment = self.environment.clone();
            environment.extend(self.runtime_environment.clone());
            environment.extend(launch.clone());
            crate::application::agent_execution::providers::HereLaunch {
                executable: self.executable.clone(),
                arguments: self.command_arguments().map(OsStr::to_owned).collect(),
                environment,
                workspace: self.workspace.clone(),
            }
        });
        crate::application::agent_execution::providers::HarnessLaunch {
            environment: launch,
            here,
        }
    }

    /// This configuration for a harness a host elsewhere starts, working in
    /// `workspace` there. What names this machine is left behind: its
    /// account's variables, its provider credentials (open credentials
    /// included). MCP stand-ins are absent unless the host explicitly maps
    /// them through its relay; only those mapped commands retain the scoped
    /// per-open MCP grant. The host supplies its own executable, variables and
    /// credentials, so `executable`, `staged_runtime_arguments`, and
    /// `arguments` are never launched from here. This machine's filesystem
    /// says nothing about the host's paths, so none resolves and every read
    /// review there is the deny class.
    pub(crate) fn on_host(
        &self,
        workspace: PathBuf,
        relay: Option<Arc<dyn HarnessMcpRelay>>,
    ) -> Self {
        let relayed = relay.is_some();
        let mcp_servers = relay.map(|relay| {
            McpServerList::read_from(Arc::new(Relayed {
                servers: self.mcp_servers.clone(),
                relay,
            }))
        });
        Self {
            environment: BTreeMap::new(),
            runtime_environment: BTreeMap::new(),
            credential_environment: BTreeMap::new(),
            open_credentials: OpenCredentials::none(),
            provider_settings: ProviderSettings::default(),
            workspace,
            workspace_paths: Arc::new(crate::infrastructure::workspace_paths::UnresolvedPaths),
            mcp_servers: mcp_servers.unwrap_or_else(McpServerList::none),
            stand_ins: if relayed {
                self.stand_ins.clone()
            } else {
                StandInSessions::none()
            },
            ..self.clone()
        }
    }
    /// The most bytes, beyond what its sender wrote, that one message takes
    /// of a frame when it is as large as `UserMessage` allows: the request
    /// around it (about 2 KiB) and every block's keys, quotes and braces —
    /// the text's, the app-context block's preamble and each of the at most
    /// `UserMessage::MAX_APP_MODEL_CONTEXTS` app entries in it, the notes
    /// block's preamble and each of the at most `UserMessage::MAX_NOTES`
    /// notes in it, the at most
    /// `UserMessage::MAX_IMAGES` images', and the at most
    /// `UserMessage::MAX_FILES` file links' with their `file://`. In bytes.
    ///
    /// What the sender wrote — the text, each image's base64, each app's
    /// names and context, each file's path and name, and each note's surface
    /// and text, each with whatever JSON escaping it takes — is not in it: a host that bounds those adds its
    /// bounds to this to size `max_frame_bytes`, so that no message it admits
    /// is refused with `AgentError::MessageTooLarge`. Derived from the figure
    /// a message is measured by when it is submitted, so it grows when that
    /// figure's allowances do.
    pub const LARGEST_MESSAGE_SYNTAX_BYTES: usize =
        prompt_content::LARGEST_MESSAGE_SYNTAX_BYTES as usize;

    /// The ACP `mcpServers` entries for `session/new` and `session/resume`:
    /// each trusted server as configured, with this open's environment. The
    /// one statement of the entry every profile sends.
    pub(crate) fn mcp_server_entries(&self) -> Vec<serde_json::Value> {
        let environment: Vec<_> = self
            .stand_ins
            .environment()
            .iter()
            .map(|(name, value)| serde_json::json!({ "name": name, "value": value }))
            .collect();
        self.mcp_servers
            .current()
            .iter()
            .map(|server| {
                serde_json::json!({
                    "name": server.name,
                    "command": server.command,
                    "args": server.args,
                    "env": environment,
                })
            })
            .collect()
    }
    /// The longest an ACP binding's
    /// [`ProviderSessionDeleter::delete_session`](crate::application::agent_execution::providers::ProviderSessionDeleter::delete_session)
    /// takes to answer with these budgets: `launch_timeout` (until
    /// `initialize` is answered) + `startup_timeout` (the delete) +
    /// `startup_timeout` (every `session/list` page, for the workspace, read
    /// only after a refusal) + `shutdown_grace` + 4 ×
    /// `kill_timeout`. Stopping the process waits out the grace, then a
    /// terminate, a kill, and reaping, each for at most `kill_timeout`; a
    /// binding that launches in a private directory then releases it within
    /// one more. Bindings without one finish a `kill_timeout` sooner; this is
    /// the bound for all of them. A launch that fails spends at most one
    /// `kill_timeout` releasing what it made, well inside it.
    ///
    /// The one statement of that sum in code. Nessa's gateway publishes its
    /// whole delete bound from it — its own waits plus this — and a gateway
    /// test holds the published number to this function.
    pub fn session_deletion_limit(&self) -> Duration {
        self.launch_timeout + self.startup_timeout * 2 + self.shutdown_grace + self.kill_timeout * 4
    }
    pub(crate) fn validate(&self) -> Result<(), AgentError> {
        let mcp_servers = self.mcp_servers.current();
        if let Some(problem) = StdioMcpServer::problem_in(mcp_servers.iter()) {
            return Err(AgentError::Configuration(problem.to_string()));
        }
        if !self.tools_enabled && !mcp_servers.is_empty() {
            return Err(AgentError::Configuration(
                "MCP servers require tools enabled".into(),
            ));
        }
        if !cfg!(unix) {
            return Err(AgentError::Unsupported("native ACP process supervision requires Unix; Windows needs an owned Job Object adapter".into()));
        }
        let overlaps = |left: &BTreeMap<OsString, OsString>,
                        right: &BTreeMap<OsString, OsString>| {
            left.keys().any(|key| right.contains_key(key))
        };
        if overlaps(&self.environment, &self.credential_environment)
            || overlaps(&self.environment, &self.runtime_environment)
            || overlaps(&self.runtime_environment, &self.credential_environment)
        {
            return Err(AgentError::Configuration(
                "context, runtime, and credential environment keys must be disjoint".into(),
            ));
        }
        if !self.executable.executable().is_absolute() || !self.workspace.is_absolute() {
            return Err(AgentError::Configuration(
                "executable and workspace must be absolute paths".into(),
            ));
        }
        if self.workspace.to_str().is_none() {
            return Err(AgentError::Configuration(
                "ACP workspace must be valid UTF-8".into(),
            ));
        }
        if [
            self.launch_timeout,
            self.startup_timeout,
            self.shutdown_grace,
            self.kill_timeout,
        ]
        .iter()
        .chain(self.execution_timeout.iter())
        .any(|duration| {
            duration.is_zero() || nessa_timer::clock::now().checked_add(*duration).is_none()
        }) || !(1..=4096).contains(&self.event_capacity)
            || !(1024..=16 * 1024 * 1024).contains(&self.max_frame_bytes)
            || !(1024..=16 * 1024 * 1024).contains(&self.max_incoming_frame_bytes)
        {
            return Err(AgentError::Configuration(
                "positive deadlines and bounded frame/event capacities are required".into(),
            ));
        }
        Ok(())
    }
}

fn without_provider_variables(
    environment: &BTreeMap<OsString, OsString>,
) -> BTreeMap<OsString, OsString> {
    let provider: std::collections::BTreeSet<&str> = nessa_types::agents::vendors::descriptors()
        .flat_map(|descriptor| descriptor.launch.shell_environment.iter())
        .filter(|variable| {
            variable.role != nessa_types::agents::launch::ShellVariableRole::Plumbing
        })
        .map(|variable| variable.name)
        .collect();
    environment
        .iter()
        .filter(|(name, _)| name.to_str().is_none_or(|name| !provider.contains(name)))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

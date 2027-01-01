use crate::domain::{ConfiguredMcpServer, StoredMcpServer};
use nessa_agent_domain::mcp_apps::{UiCsp, UiPermissions};
use std::{
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::watch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredServers {
    pub revision: String,
    pub servers: Vec<StoredMcpServer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    ConfigInvalid,
    ConfigTooLarge,
    Busy,
    RevisionConflict { revision: String },
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub revision: String,
    pub durable: bool,
}

pub type StoreLock = Box<dyn Send>;

pub type StoreFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, StoreError>> + Send + 'a>>;

pub trait McpServerStore: Send + Sync {
    fn lock(&self) -> StoreFuture<'_, StoreLock>;
    fn lock_wait(&self) -> Duration;
    fn read(&self) -> Result<StoredServers, StoreError>;
    fn write(&self, revision: &str, servers: &[StoredMcpServer]) -> Result<Written, StoreError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerProblem {
    TooMany,
    DuplicateName { server: String },
    Name { server: String },
    Command { server: String },
    Arguments { server: String },
    EnvironmentName { server: String, name: String },
    ReservedEnvironmentName { server: String, name: String },
    EnvironmentValue { server: String, name: String },
    Url { server: String },
    DuplicateServerId { server: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveSetKept;

pub trait LiveServerSet: Send + Sync {
    fn managed(&self) -> Option<ConfiguredMcpServer>;
    fn bundled(&self) -> bool;
    fn problem(&self, stored: &[StoredMcpServer]) -> Option<ServerProblem>;
    fn replace(&self, stored: &[StoredMcpServer]) -> Result<(), LiveSetKept>;
    fn withdraw(&self, name: &str) -> Result<bool, LiveSetKept>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveSetOutcome {
    Replaced,
    Withdrawn,
    Kept,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerAuditRecord {
    pub operation_id: String,
    pub cause: McpServerCause,
    pub request: McpServerChangeRequest,
    pub phase: McpServerAuditPhase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpServerCause {
    CallerRequested(McpServerInitiator),
    GatewayStopping,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerInitiator {
    pub organization_id: String,
    pub principal_id: String,
    pub credential_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpServerChangeRequest {
    pub action: McpServerAction,
    pub target: String,
    pub previous_name: Option<String>,
    pub revision: String,
    pub server: Option<Box<AuditedServer>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McpServerAction {
    Save,
    Remove,
    Inspect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpServerAuditPhase {
    Requested,
    Outcome(McpServerOutcome),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpServerOutcome {
    Applied {
        before: ServerNames,
        after: ServerNames,
        live_set: LiveSetOutcome,
        durable: bool,
    },
    Refused {
        reason: &'static str,
        before: Option<ServerNames>,
    },
    Failed {
        reason: &'static str,
        before: Option<ServerNames>,
    },
    InspectFailed {
        reason: &'static str,
        started: bool,
    },
    Inspected {
        tools: usize,
        cut: Option<InspectCut>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerNames {
    pub revision: String,
    pub names: Vec<String>,
    pub target: Option<Box<AuditedServer>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditedServer {
    pub name: String,
    pub command: PathBuf,
    pub args: Vec<String>,
    pub enabled: bool,
    pub env_names: Vec<String>,
    pub url: Option<String>,
    pub remote_id: Option<String>,
}
impl AuditedServer {
    pub fn of(server: &StoredMcpServer) -> Self {
        match server {
            StoredMcpServer::Stdio(server) => Self {
                name: server.server().name().to_owned(),
                command: server.server().command().to_owned(),
                args: server.server().args().to_vec(),
                enabled: server.enabled(),
                env_names: server.env_names(),
                url: None,
                remote_id: None,
            },
            StoredMcpServer::Remote(remote) => Self {
                name: remote.name().to_owned(),
                command: std::path::PathBuf::new(),
                args: Vec::new(),
                enabled: remote.enabled(),
                env_names: Vec::new(),
                url: Some(remote.url().to_owned()),
                remote_id: Some(remote.id().to_string()),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditUnavailable;

pub trait McpServerAudit: Send + Sync {
    fn record(&self, record: &McpServerAuditRecord) -> Result<(), AuditUnavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InspectBounds {
    pub deadline: Duration,
    pub max_tool_pages: usize,
    pub max_ui_reads: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectCut {
    Tools,
    Ui,
    Bytes,
    Stopping,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inspection {
    pub tools: Vec<InspectedTool>,
    pub cut: Option<InspectCut>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectedTool {
    pub name: String,
    pub read_only_hint: Option<bool>,
    pub destructive_hint: Option<bool>,
    pub ui: Option<InspectedUi>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectedUi {
    pub uri: String,
    pub csp: UiCsp,
    pub permissions: UiPermissions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InspectFailure {
    Invalid(ServerProblem),
    StartFailed,
    Stopping,
    TimedOut,
    Gone,
    Malformed,
    RemoteError { code: i64, message: String },
    Unreachable,
    Unauthorized,
    InsufficientScope,
    SessionCollision,
}
impl InspectFailure {
    pub fn started(&self) -> bool {
        !matches!(
            self,
            Self::Invalid(_)
                | Self::StartFailed
                | Self::Stopping
                | Self::Unreachable
                | Self::SessionCollision
        )
    }
}

#[derive(Clone, Debug)]
pub struct InspectStop(watch::Receiver<bool>);
impl InspectStop {
    pub fn new(given: watch::Receiver<bool>) -> Self {
        Self(given)
    }
    pub fn given(&self) -> bool {
        *self.0.borrow()
    }
    pub async fn wait(&mut self) {
        if self.0.wait_for(|given| *given).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LaunchBegun(Arc<AtomicBool>);
impl LaunchBegun {
    pub fn over(flag: Arc<AtomicBool>) -> Self {
        Self(flag)
    }
    pub fn mark(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn marked(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub type InspectFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Inspection, InspectFailure>> + Send + 'a>>;

pub trait ServerInspector: Send + Sync {
    fn inspect(
        &self,
        server: &StoredMcpServer,
        bounds: InspectBounds,
        stop: InspectStop,
        launch: LaunchBegun,
    ) -> InspectFuture<'_>;
}

pub type BuiltInFuture = Pin<Box<dyn Future<Output = BuiltInAnswer> + Send + 'static>>;

pub type OfferedFuture = Pin<Box<dyn Future<Output = Vec<serde_json::Value>> + Send + 'static>>;

pub struct BuiltInAnswer {
    pub result: serde_json::Value,
    pub delivered: Option<Box<dyn FnOnce() + Send>>,
}

impl From<serde_json::Value> for BuiltInAnswer {
    fn from(result: serde_json::Value) -> Self {
        Self {
            result,
            delivered: None,
        }
    }
}

pub trait BuiltInServer: Send + Sync {
    fn name(&self) -> &str;
    fn configuration(&self) -> Vec<String>;
    fn tools(&self) -> Vec<serde_json::Value>;
    fn offered(
        &self,
        _session: &nessa_agent_domain::agent_execution::sessions::SessionId,
    ) -> OfferedFuture {
        Box::pin(std::future::ready(self.tools()))
    }
    fn skills(&self) -> Option<&nessa_agent_domain::mcp_skills::SkillCatalog> {
        None
    }
    fn person_credentials(&self) -> bool {
        false
    }
    fn call(
        &self,
        session: &nessa_agent_domain::agent_execution::sessions::SessionId,
        call: String,
        tool: String,
        arguments: serde_json::Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture;
}

pub const MAX_BUILT_IN_LINE_BYTES: usize = 64 * 1024 + 12 * (256 * 1024 + 4096);

pub const MAX_BUILT_IN_CALLS: usize = 8;

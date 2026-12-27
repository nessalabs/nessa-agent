use super::ports::{
    AuditUnavailable, AuditedServer, InspectBounds, InspectCut, InspectFailure, InspectStop,
    Inspection, LaunchBegun, LiveServerSet, LiveSetOutcome, McpServerAction, McpServerAudit,
    McpServerAuditPhase, McpServerAuditRecord, McpServerCause, McpServerChangeRequest,
    McpServerInitiator, McpServerOutcome, McpServerStore, ServerInspector, ServerNames,
    ServerProblem, StoreError, StoreLock, StoredServers,
};
use crate::domain::{
    EditRefusal, RemoteServerSave, ServerEdit, ServerSave, StdioServer, StoredMcpServer,
    MANAGED_SERVER_NAME,
};
use nessa_mcp_authorization::application::{AuthorizationHandoff, BindingChange};
use nessa_product_values::limits::{
    MCP_SERVER_INSPECT_DEADLINE_MS, MCP_SERVER_INSPECT_MAX_CONCURRENT,
    MCP_SERVER_INSPECT_MAX_TOOL_PAGES, MCP_SERVER_INSPECT_MAX_UI_READS,
};
use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::Duration,
};
use tokio::sync::{watch, Semaphore};

pub const INSPECT_BOUNDS: InspectBounds = InspectBounds {
    deadline: Duration::from_millis(MCP_SERVER_INSPECT_DEADLINE_MS),
    max_tool_pages: MCP_SERVER_INSPECT_MAX_TOOL_PAGES,
    max_ui_reads: MCP_SERVER_INSPECT_MAX_UI_READS,
};

pub const DRAIN_GRACE: Duration = Duration::from_secs(5);

pub fn drain_bound(lock_wait: Duration) -> Duration {
    lock_wait + DRAIN_GRACE
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedServer {
    pub server: StdioServer,
    pub env_names: Vec<String>,
    pub enabled: bool,
    pub managed: bool,
    pub remote_id: Option<String>,
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerList {
    pub revision: String,
    pub servers: Vec<ListedServer>,
}

pub type ListFits = fn(&ServerList) -> bool;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edited {
    pub revision: String,
    pub live_set: LiveSetOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditProblem {
    Server(ServerProblem),
    EnvironmentValueMissing { server: String, name: String },
    EnvironmentNameRepeated { server: String, name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum McpServerSettingsError {
    Invalid(EditProblem),
    ReservedName,
    NotFound,
    RevisionConflict {
        revision: String,
    },
    Busy,
    ConfigInvalid,
    ConfigTooLarge,
    StorageUnavailable {
        applied: bool,
    },
    Stopping,
    AuditUnavailable {
        applied: bool,
        cause: Option<Box<McpServerSettingsError>>,
    },
    Inspect(InspectFailure),
    AuthorizationHeld,
}

impl McpServerSettingsError {
    fn reason(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid",
            Self::ReservedName => "reserved_name",
            Self::NotFound => "not_found",
            Self::RevisionConflict { .. } => "revision_conflict",
            Self::Busy => "busy",
            Self::ConfigInvalid => "config_invalid",
            Self::ConfigTooLarge => "config_too_large",
            Self::StorageUnavailable { .. } => "storage_unavailable",
            Self::Stopping => "stopping",
            Self::AuditUnavailable { .. } => "audit_unavailable",
            Self::AuthorizationHeld => AUTHORIZATION_HELD,
            Self::Inspect(failure) => match failure {
                InspectFailure::Invalid(_) => "invalid",
                InspectFailure::StartFailed => "start_failed",
                InspectFailure::TimedOut => "timed_out",
                InspectFailure::Gone => "gone",
                InspectFailure::Malformed => "malformed",
                InspectFailure::RemoteError { .. } => "remote_error",
                InspectFailure::Unreachable => "unreachable",
                InspectFailure::Unauthorized => "unauthorized",
                InspectFailure::InsufficientScope => "insufficient_scope",
                InspectFailure::SessionCollision => "session_collision",
                InspectFailure::Stopping => "stopping",
            },
        }
    }
    fn refused(&self) -> bool {
        !matches!(
            self,
            Self::Busy
                | Self::StorageUnavailable { .. }
                | Self::Stopping
                | Self::AuditUnavailable { .. }
                | Self::Inspect(_)
                | Self::AuthorizationHeld
        )
    }
}

impl From<StoreError> for McpServerSettingsError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::ConfigInvalid => Self::ConfigInvalid,
            StoreError::ConfigTooLarge => Self::ConfigTooLarge,
            StoreError::Busy => Self::Busy,
            StoreError::RevisionConflict { revision } => Self::RevisionConflict { revision },
            StoreError::Unavailable => Self::StorageUnavailable { applied: false },
        }
    }
}

pub struct McpServerSettings {
    operations: Arc<Operations>,
    admissions: Admissions,
}

struct Operations {
    store: Arc<dyn McpServerStore>,
    audit: Arc<dyn McpServerAudit>,
    live: Arc<dyn LiveServerSet>,
    inspector: Arc<dyn ServerInspector>,
    list_fits: ListFits,
    handoff: Arc<dyn AuthorizationHandoff>,
    inspections: Arc<Semaphore>,
    stop: watch::Sender<bool>,
}

impl McpServerSettings {
    pub fn new(
        store: Arc<dyn McpServerStore>,
        audit: Arc<dyn McpServerAudit>,
        live: Arc<dyn LiveServerSet>,
        inspector: Arc<dyn ServerInspector>,
        list_fits: ListFits,
        handoff: Arc<dyn AuthorizationHandoff>,
    ) -> Self {
        Self {
            operations: Arc::new(Operations {
                store,
                audit,
                live,
                inspector,
                list_fits,
                handoff,
                inspections: Arc::new(Semaphore::new(MCP_SERVER_INSPECT_MAX_CONCURRENT)),
                stop: watch::channel(false).0,
            }),
            admissions: Admissions::default(),
        }
    }

    pub async fn list(&self) -> Result<ServerList, McpServerSettingsError> {
        self.operations.list().await
    }

    pub async fn edit(
        &self,
        initiator: McpServerInitiator,
        revision: String,
        edit: ServerEdit,
    ) -> Result<Edited, McpServerSettingsError> {
        let operations = self.operations.clone();
        self.owned(
            |reached| async move { operations.edit(initiator, revision, edit, &reached).await },
        )
        .await
    }

    pub async fn inspect(
        &self,
        initiator: McpServerInitiator,
        name: &str,
    ) -> Result<Inspection, McpServerSettingsError> {
        if name == MANAGED_SERVER_NAME {
            return Err(McpServerSettingsError::ReservedName);
        }
        let operations = self.operations.clone();
        let name = name.to_owned();
        self.owned(|reached| async move { operations.inspect(initiator, &name, &reached).await })
            .await
    }

    pub fn close(&self) {
        self.admissions.close();
        self.operations.stop.send_replace(true);
    }

    pub fn drain_bound(&self) -> Duration {
        drain_bound(self.operations.store.lock_wait())
    }

    pub async fn shutdown(&self) -> Result<(), Unfinished> {
        self.close();
        self.admissions.drained(self.drain_bound()).await
    }

    async fn owned<T: Send + 'static, F>(
        &self,
        work: impl FnOnce(Reached) -> F,
    ) -> Result<T, McpServerSettingsError>
    where
        F: Future<Output = Result<T, McpServerSettingsError>> + Send + 'static,
    {
        let running = self
            .admissions
            .admit()
            .ok_or(McpServerSettingsError::Stopping)?;
        let reached = Reached::default();
        let work = work(reached.clone());
        let operations = self.operations.clone();
        let answered = nessa_telemetry::spawn({
            let reached = reached.clone();
            async move {
                let _running = running;
                match nessa_telemetry::spawn(work).await {
                    Ok(answer) => answer,
                    Err(_) => Err(operations.panicked(&reached).await),
                }
            }
        })
        .await;
        answered.unwrap_or(Err(McpServerSettingsError::AuditUnavailable {
            applied: reached.applied(),
            cause: None,
        }))
    }
}

#[derive(Clone, Default)]
struct Reached {
    applied: Arc<AtomicBool>,
    if_panicked: Arc<Mutex<Option<McpServerAuditRecord>>>,
}
impl Reached {
    fn applied(&self) -> bool {
        self.applied.load(Ordering::SeqCst)
    }
    fn mark_applied(&self) {
        self.applied.store(true, Ordering::SeqCst);
    }
    fn launch(&self) -> LaunchBegun {
        LaunchBegun::over(self.applied.clone())
    }
    fn requested(&self, outcome: McpServerAuditRecord) {
        *self
            .if_panicked
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(outcome);
    }
    fn read(&self, stored: &ServerNames) {
        let mut armed = self
            .if_panicked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(McpServerAuditRecord {
            phase: McpServerAuditPhase::Outcome(McpServerOutcome::Failed { before, .. }),
            ..
        }) = armed.as_mut()
        {
            *before = Some(stored.clone());
        }
    }
    fn panic_outcome(&self) -> Option<McpServerAuditRecord> {
        self.if_panicked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unfinished {
    pub running: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct Admitted {
    closed: bool,
    running: usize,
}

struct Admissions(watch::Sender<Admitted>);
impl Default for Admissions {
    fn default() -> Self {
        Self(watch::channel(Admitted::default()).0)
    }
}
impl Admissions {
    fn admit(&self) -> Option<Running> {
        let mut admitted = false;
        self.0.send_if_modified(|state| {
            if state.closed {
                return false;
            }
            state.running += 1;
            admitted = true;
            true
        });
        admitted.then(|| Running(self.0.clone()))
    }

    fn close(&self) {
        self.0.send_modify(|state| state.closed = true);
    }

    async fn drained(&self, bound: Duration) -> Result<(), Unfinished> {
        let mut state = self.0.subscribe();
        let drained =
            nessa_timer::clock::timeout(bound, state.wait_for(|state| state.running == 0)).await;
        match drained {
            Ok(_) => Ok(()),
            Err(_) => Err(Unfinished {
                running: self.0.borrow().running,
            }),
        }
    }
}

struct Running(watch::Sender<Admitted>);
impl Drop for Running {
    fn drop(&mut self) {
        self.0.send_modify(|state| state.running -= 1);
    }
}

impl Operations {
    async fn list(&self) -> Result<ServerList, McpServerSettingsError> {
        let store = self.store.clone();
        let stored = blocking(move || store.read())
            .await
            .unwrap_or(Err(StoreError::Unavailable))?;
        Ok(self.listing(stored.revision, &stored.servers))
    }

    fn listing(&self, revision: String, servers: &[StoredMcpServer]) -> ServerList {
        let mut listed: Vec<ListedServer> = servers
            .iter()
            .filter(|server| !server.managed())
            .map(|server| match server {
                StoredMcpServer::Stdio(server) => ListedServer {
                    server: server.server().clone(),
                    env_names: server.env_names(),
                    enabled: server.enabled(),
                    managed: false,
                    remote_id: None,
                    url: None,
                },
                StoredMcpServer::Remote(remote) => ListedServer {
                    server: StdioServer::new(remote.name(), "/", Vec::new()),
                    env_names: Vec::new(),
                    enabled: remote.enabled(),
                    managed: false,
                    remote_id: Some(remote.id().to_string()),
                    url: Some(remote.url().to_owned()),
                },
            })
            .collect();
        if let Some(managed) = self.live.managed() {
            listed.push(ListedServer {
                env_names: managed.env_names(),
                enabled: managed.enabled(),
                server: managed.server().clone(),
                managed: true,
                remote_id: None,
                url: None,
            });
        }
        ServerList {
            revision,
            servers: listed,
        }
    }

    async fn edit(
        &self,
        initiator: McpServerInitiator,
        revision: String,
        edit: ServerEdit,
        reached: &Reached,
    ) -> Result<Edited, McpServerSettingsError> {
        let request = McpServerChangeRequest {
            action: match edit {
                ServerEdit::Save(_) | ServerEdit::SaveRemote(_) => McpServerAction::Save,
                ServerEdit::Remove { .. } => McpServerAction::Remove,
            },
            target: edit.target().to_owned(),
            previous_name: match &edit {
                ServerEdit::Save(save) => save.previous_name.clone(),
                ServerEdit::SaveRemote(save) => save.previous_name.clone(),
                ServerEdit::Remove { .. } => None,
            },
            revision: revision.clone(),
            server: match &edit {
                ServerEdit::Save(save) => Some(Box::new(requested(save))),
                ServerEdit::SaveRemote(save) => Some(Box::new(requested_remote(save))),
                ServerEdit::Remove { .. } => None,
            },
        };
        let operation_id = operation_id();
        let record = |phase| McpServerAuditRecord {
            operation_id: operation_id.clone(),
            cause: McpServerCause::CallerRequested(initiator.clone()),
            request: request.clone(),
            phase,
        };
        self.record(record(McpServerAuditPhase::Requested))
            .await
            .map_err(|_| McpServerSettingsError::AuditUnavailable {
                applied: false,
                cause: None,
            })?;
        reached.requested(record(McpServerAuditPhase::Outcome(
            McpServerOutcome::Failed {
                reason: PANICKED,
                before: None,
            },
        )));
        let result = self.change(&revision, &edit, reached).await;
        let outcome = match &result {
            Ok(change) => McpServerOutcome::Applied {
                before: change.before.clone(),
                after: change.after.clone(),
                live_set: change.live_set,
                durable: change.durable,
            },
            Err((error, before)) if error.refused() => McpServerOutcome::Refused {
                reason: error.reason(),
                before: before.clone(),
            },
            Err((error, before)) => McpServerOutcome::Failed {
                reason: error.reason(),
                before: before.clone(),
            },
        };
        let recorded = self
            .record(record(McpServerAuditPhase::Outcome(outcome)))
            .await;
        let not_durable = McpServerSettingsError::StorageUnavailable { applied: true };
        match (result, recorded) {
            (Ok(change), Ok(())) if change.durable => Ok(Edited {
                revision: change.after.revision,
                live_set: change.live_set,
            }),
            (Ok(_), Ok(())) => Err(not_durable),
            (Ok(change), Err(AuditUnavailable)) => Err(McpServerSettingsError::AuditUnavailable {
                applied: true,
                cause: (!change.durable).then(|| Box::new(not_durable)),
            }),
            (Err((error, _)), Ok(())) => Err(error),
            (Err((McpServerSettingsError::AuthorizationHeld, _)), Err(AuditUnavailable)) => {
                Err(McpServerSettingsError::AuditUnavailable {
                    applied: true,
                    cause: Some(Box::new(McpServerSettingsError::AuthorizationHeld)),
                })
            }
            (Err((error, _)), Err(AuditUnavailable)) => {
                Err(McpServerSettingsError::AuditUnavailable {
                    applied: false,
                    cause: Some(Box::new(error)),
                })
            }
        }
    }

    async fn inspect(
        &self,
        initiator: McpServerInitiator,
        name: &str,
        reached: &Reached,
    ) -> Result<Inspection, McpServerSettingsError> {
        let _slot = self
            .inspections
            .clone()
            .try_acquire_owned()
            .map_err(|_| McpServerSettingsError::Busy)?;
        let store = self.store.clone();
        let stored = blocking(move || store.read())
            .await
            .unwrap_or(Err(StoreError::Unavailable))?;
        let server = stored
            .servers
            .iter()
            .find(|each| each.name() == name)
            .ok_or(McpServerSettingsError::NotFound)?;
        let operation_id = operation_id();
        let record = |cause, phase| McpServerAuditRecord {
            operation_id: operation_id.clone(),
            cause,
            request: McpServerChangeRequest {
                action: McpServerAction::Inspect,
                target: name.to_owned(),
                previous_name: None,
                revision: stored.revision.clone(),
                server: Some(Box::new(AuditedServer::of(server))),
            },
            phase,
        };
        let caller = || McpServerCause::CallerRequested(initiator.clone());
        self.record(record(caller(), McpServerAuditPhase::Requested))
            .await
            .map_err(|_| McpServerSettingsError::AuditUnavailable {
                applied: false,
                cause: None,
            })?;
        reached.requested(record(
            caller(),
            McpServerAuditPhase::Outcome(McpServerOutcome::InspectFailed {
                reason: PANICKED,
                started: false,
            }),
        ));
        let stop = InspectStop::new(self.stop.subscribe());
        let result = self
            .inspector
            .inspect(server, INSPECT_BOUNDS, stop, reached.launch())
            .await;
        let cause = match &result {
            Err(InspectFailure::Stopping) => McpServerCause::GatewayStopping,
            Ok(inspection) if inspection.cut == Some(InspectCut::Stopping) => {
                McpServerCause::GatewayStopping
            }
            Ok(_) | Err(_) => caller(),
        };
        let outcome = match &result {
            Ok(inspection) => McpServerOutcome::Inspected {
                tools: inspection.tools.len(),
                cut: inspection.cut,
            },
            Err(failure) => McpServerOutcome::InspectFailed {
                reason: McpServerSettingsError::Inspect(failure.clone()).reason(),
                started: failure.started(),
            },
        };
        let recorded = self
            .record(record(cause, McpServerAuditPhase::Outcome(outcome)))
            .await;
        match (result, recorded) {
            (Ok(inspection), Ok(())) => Ok(inspection),
            (Ok(_), Err(AuditUnavailable)) => Err(McpServerSettingsError::AuditUnavailable {
                applied: true,
                cause: None,
            }),
            (Err(failure), Ok(())) => Err(McpServerSettingsError::Inspect(failure)),
            (Err(failure), Err(AuditUnavailable)) => {
                Err(McpServerSettingsError::AuditUnavailable {
                    applied: failure.started(),
                    cause: Some(Box::new(McpServerSettingsError::Inspect(failure))),
                })
            }
        }
    }

    async fn change(
        &self,
        revision: &str,
        edit: &ServerEdit,
        reached: &Reached,
    ) -> Result<Change, (McpServerSettingsError, Option<ServerNames>)> {
        let lock = self
            .store
            .lock()
            .await
            .map_err(|error| (error.into(), None))?;
        let store = self.store.clone();
        let (stored, lock) = blocking(move || (store.read(), lock)).await.ok_or((
            McpServerSettingsError::StorageUnavailable { applied: false },
            None,
        ))?;
        let stored = stored.map_err(|error| (error.into(), None))?;
        let before_target = match edit {
            ServerEdit::Save(save) => save.previous_name.as_deref().unwrap_or(edit.target()),
            ServerEdit::SaveRemote(save) => save.previous_name.as_deref().unwrap_or(edit.target()),
            ServerEdit::Remove { name } => name,
        };
        let before = names(&stored.revision, &stored.servers, Some(before_target));
        reached.read(&before);
        let result = self.publish(revision, edit, stored, lock, reached).await;
        match result {
            Ok(published) => Ok(Change {
                before,
                after: published.after,
                live_set: published.live_set,
                durable: published.durable,
            }),
            Err(error) => Err((error, Some(before))),
        }
    }

    async fn publish(
        &self,
        revision: &str,
        edit: &ServerEdit,
        stored: StoredServers,
        lock: StoreLock,
        reached: &Reached,
    ) -> Result<Published, McpServerSettingsError> {
        if stored.revision != revision {
            return Err(McpServerSettingsError::RevisionConflict {
                revision: stored.revision,
            });
        }
        let mut kept = stored.servers;
        if self.live.bundled() {
            kept.retain(|server| !server.managed());
        }
        let edited = edit.apply(&kept).map_err(|refusal| match refusal {
            EditRefusal::ReservedName => McpServerSettingsError::ReservedName,
            EditRefusal::NotFound => McpServerSettingsError::NotFound,
            EditRefusal::EnvironmentValueMissing { name } => {
                McpServerSettingsError::Invalid(EditProblem::EnvironmentValueMissing {
                    server: edit.target().to_owned(),
                    name,
                })
            }
            EditRefusal::EnvironmentNameRepeated { name } => {
                McpServerSettingsError::Invalid(EditProblem::EnvironmentNameRepeated {
                    server: edit.target().to_owned(),
                    name,
                })
            }
        })?;
        let problem = match edit {
            ServerEdit::Save(_) | ServerEdit::SaveRemote(_) => self.live.problem(&edited),
            ServerEdit::Remove { .. } => None,
        };
        if let Some(problem) = problem {
            return Err(McpServerSettingsError::Invalid(EditProblem::Server(
                problem,
            )));
        }
        if matches!(edit, ServerEdit::Save(_) | ServerEdit::SaveRemote(_))
            && !(self.list_fits)(&self.listing(stored.revision.clone(), &edited))
        {
            return Err(McpServerSettingsError::ConfigTooLarge);
        }
        let store = self.store.clone();
        let written = edited.clone();
        let expected = stored.revision;
        let (written, lock) = blocking(move || (store.write(&expected, &written), lock))
            .await
            .ok_or(McpServerSettingsError::StorageUnavailable { applied: false })?;
        let written = written?;
        reached.mark_applied();
        let changes = binding_changes(&kept, &edited);
        if self.handoff.fence(&changes).await.is_err() {
            drop(lock);
            return Err(McpServerSettingsError::AuthorizationHeld);
        }
        let live_set = match (self.live.replace(&edited), edit) {
            (Ok(()), _) => LiveSetOutcome::Replaced,
            (Err(_), ServerEdit::Remove { name }) if self.live.withdraw(name) == Ok(true) => {
                LiveSetOutcome::Withdrawn
            }
            (Err(_), _) => LiveSetOutcome::Kept,
        };
        drop(lock);
        let after_target = match edit {
            ServerEdit::Save(save) => Some(save.server.name()),
            ServerEdit::SaveRemote(save) => Some(save.name.as_str()),
            ServerEdit::Remove { .. } => None,
        };
        Ok(Published {
            after: names(&written.revision, &edited, after_target),
            live_set,
            durable: written.durable,
        })
    }

    async fn panicked(&self, reached: &Reached) -> McpServerSettingsError {
        if reached.applied() {
            return McpServerSettingsError::AuditUnavailable {
                applied: true,
                cause: None,
            };
        }
        let failed = McpServerSettingsError::StorageUnavailable { applied: false };
        let Some(outcome) = reached.panic_outcome() else {
            return failed;
        };
        match self.record(outcome).await {
            Ok(()) => failed,
            Err(AuditUnavailable) => McpServerSettingsError::AuditUnavailable {
                applied: false,
                cause: Some(Box::new(failed)),
            },
        }
    }

    async fn record(&self, record: McpServerAuditRecord) -> Result<(), AuditUnavailable> {
        let audit = self.audit.clone();
        blocking(move || audit.record(&record))
            .await
            .unwrap_or(Err(AuditUnavailable))
    }
}

fn binding_changes(before: &[StoredMcpServer], after: &[StoredMcpServer]) -> Vec<BindingChange> {
    let mut changes = Vec::new();
    for previous in before.iter().filter_map(StoredMcpServer::remote) {
        match after
            .iter()
            .filter_map(StoredMcpServer::remote)
            .find(|server| server.id() == previous.id())
        {
            Some(next) if next.url() != previous.url() => {
                changes.push(BindingChange::ResourceChanged {
                    id: previous.id(),
                    previous_url: previous.url().to_owned(),
                    url: next.url().to_owned(),
                })
            }
            Some(_) => {}
            None => changes.push(BindingChange::Removed {
                id: previous.id(),
                url: previous.url().to_owned(),
            }),
        }
    }
    changes
}

fn names(revision: &str, servers: &[StoredMcpServer], target: Option<&str>) -> ServerNames {
    ServerNames {
        revision: revision.to_owned(),
        names: servers.iter().map(|each| each.name().to_owned()).collect(),
        target: target
            .and_then(|name| servers.iter().find(|each| each.name() == name))
            .map(|each| Box::new(AuditedServer::of(each))),
    }
}

fn requested(save: &ServerSave) -> AuditedServer {
    let mut env_names: Vec<String> = save.env.iter().map(|(name, _)| name.clone()).collect();
    env_names.sort();
    AuditedServer {
        name: save.server.name().to_owned(),
        command: save.server.command().to_owned(),
        args: save.server.args().to_vec(),
        enabled: save.enabled,
        env_names,
        url: None,
        remote_id: None,
    }
}

fn requested_remote(save: &RemoteServerSave) -> AuditedServer {
    AuditedServer {
        name: save.name.clone(),
        command: std::path::PathBuf::new(),
        args: Vec::new(),
        enabled: save.enabled,
        env_names: Vec::new(),
        url: Some(save.url.clone()),
        remote_id: Some(save.id.to_string()),
    }
}

struct Change {
    before: ServerNames,
    after: ServerNames,
    live_set: LiveSetOutcome,
    durable: bool,
}

struct Published {
    after: ServerNames,
    live_set: LiveSetOutcome,
    durable: bool,
}

const PANICKED: &str = "panicked";
pub const AUTHORIZATION_HELD: &str = "authorization_held";

fn operation_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    nessa_telemetry::blocking(work).await.ok()
}

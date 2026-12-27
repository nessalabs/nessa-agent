use crate::mcp_servers::infrastructure::{
    ConfigCheck, ConfigFiles, ConfigJsonStore, LaunchSettings, LiveMcpServers, Published,
};
use nessa_agent_ports::clock::{Clock, ClockInstant, ClockSleep, RuntimeClock};
use nessa_mcp_authorization::application::PermissiveHandoff;
use nessa_mcp_client::McpServers;
use nessa_mcp_servers::application::ListFits;
#[cfg(unix)]
use nessa_mcp_servers::application::McpServerInitiator;
use nessa_mcp_servers::application::{
    AuditUnavailable, InspectBounds, InspectCut, InspectFailure, InspectFuture, InspectStop,
    Inspection, LaunchBegun, LiveServerSet, McpServerAudit, McpServerAuditPhase,
    McpServerAuditRecord, McpServerSettings, ServerInspector, StoreLock,
};
use nessa_mcp_servers::domain::{
    ConfigurationKey, ConfiguredMcpServer, StdioServer, StoredMcpServer, MANAGED_SERVER_NAME,
};
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    io,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
#[cfg(unix)]
use tokio::sync::watch;
use tokio::sync::Semaphore;

pub const UNPARSEABLE: &str = "refused-by-the-runtime-configuration";

#[derive(Default)]
pub struct MemoryFiles {
    pub bytes: Mutex<Option<Vec<u8>>>,
    pub held: Arc<AtomicBool>,
    pub fail_publish: AtomicBool,
    pub fail_sync: AtomicBool,
    pub publishes: AtomicUsize,
    pub locks: AtomicUsize,
    pub reads: AtomicUsize,
    pub after_next_read: Mutex<Option<Vec<u8>>>,
    pub publishing: AtomicBool,
    pub publish_gate: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
}
impl MemoryFiles {
    pub fn holding(document: Value) -> Arc<Self> {
        let files = Self::default();
        *files.bytes.lock().unwrap() = Some(serde_json::to_vec(&document).unwrap());
        Arc::new(files)
    }
    pub fn document(&self) -> Value {
        serde_json::from_slice(self.bytes.lock().unwrap().as_ref().unwrap()).unwrap()
    }
}
#[cfg(unix)]
impl MemoryFiles {
    pub fn raw(bytes: &[u8]) -> Arc<Self> {
        let files = Self::default();
        *files.bytes.lock().unwrap() = Some(bytes.to_vec());
        Arc::new(files)
    }
    pub fn current(&self) -> Option<Vec<u8>> {
        self.bytes.lock().unwrap().clone()
    }
}

struct Held(Arc<AtomicBool>);
impl Drop for Held {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl ConfigFiles for MemoryFiles {
    fn read(&self, limit: usize) -> io::Result<Option<Vec<u8>>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let mut bytes = self.bytes.lock().unwrap();
        let read = bytes
            .as_ref()
            .map(|bytes| bytes[..bytes.len().min(limit + 1)].to_vec());
        if let Some(edited) = self.after_next_read.lock().unwrap().take() {
            *bytes = Some(edited);
        }
        Ok(read)
    }
    fn publish(&self, bytes: &[u8]) -> io::Result<Published> {
        self.publishing.store(true, Ordering::SeqCst);
        let gate = self.publish_gate.lock().unwrap().take();
        if let Some(gate) = gate {
            let _ = gate.recv();
        }
        if self.fail_publish.load(Ordering::SeqCst) {
            return Err(io::Error::other("publish refused"));
        }
        self.publishes.fetch_add(1, Ordering::SeqCst);
        *self.bytes.lock().unwrap() = Some(bytes.to_vec());
        Ok(if self.fail_sync.load(Ordering::SeqCst) {
            Published::NotDurable
        } else {
            Published::Durable
        })
    }
    fn try_lock(&self) -> io::Result<Option<StoreLock>> {
        if self.held.swap(true, Ordering::SeqCst) {
            return Ok(None);
        }
        self.locks.fetch_add(1, Ordering::SeqCst);
        Ok(Some(Box::new(Held(self.held.clone()))))
    }
}

#[derive(Default)]
pub struct RecordingAudit {
    pub records: Mutex<Vec<McpServerAuditRecord>>,
    pub fail_requested: AtomicBool,
    pub fail_outcome: AtomicBool,
}
impl RecordingAudit {
    pub fn records(&self) -> Vec<McpServerAuditRecord> {
        self.records.lock().unwrap().clone()
    }
}
impl McpServerAudit for RecordingAudit {
    fn record(&self, record: &McpServerAuditRecord) -> Result<(), AuditUnavailable> {
        let fail = match record.phase {
            McpServerAuditPhase::Requested => &self.fail_requested,
            McpServerAuditPhase::Outcome(_) => &self.fail_outcome,
        };
        if fail.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

#[derive(Default)]
pub struct LeapingClock(Mutex<Duration>);
impl Clock for LeapingClock {
    fn now(&self) -> ClockInstant {
        ClockInstant::from_origin(*self.0.lock().unwrap())
    }
    fn unix_ms_at(&self, at: ClockInstant) -> u64 {
        u64::try_from(at.since_origin().as_millis()).unwrap_or(u64::MAX)
    }
    fn sleep_until(&self, deadline: ClockInstant) -> ClockSleep {
        let mut now = self.0.lock().unwrap();
        *now = (*now).max(deadline.since_origin());
        Box::pin(async {})
    }
}

#[cfg(unix)]
pub struct ManualClock(watch::Sender<Duration>);
#[cfg(unix)]
impl Default for ManualClock {
    fn default() -> Self {
        Self(watch::channel(Duration::ZERO).0)
    }
}
#[cfg(unix)]
impl ManualClock {
    pub fn advance(&self, by: Duration) {
        self.0.send_modify(|now| *now += by);
    }
}
#[cfg(unix)]
impl Clock for ManualClock {
    fn now(&self) -> ClockInstant {
        ClockInstant::from_origin(*self.0.borrow())
    }
    fn unix_ms_at(&self, at: ClockInstant) -> u64 {
        u64::try_from(at.since_origin().as_millis()).unwrap_or(u64::MAX)
    }
    fn sleep_until(&self, deadline: ClockInstant) -> ClockSleep {
        let mut now = self.0.subscribe();
        Box::pin(async move {
            let _ = now.wait_for(|now| *now >= deadline.since_origin()).await;
        })
    }
}

pub struct ScriptedInspector {
    pub answer: Mutex<Result<Inspection, InspectFailure>>,
    pub asked: Mutex<Vec<(StoredMcpServer, InspectBounds)>>,
    pub gate: Arc<Semaphore>,
}
impl Default for ScriptedInspector {
    fn default() -> Self {
        Self {
            answer: Mutex::new(Ok(Inspection {
                tools: Vec::new(),
                cut: None,
            })),
            asked: Mutex::default(),
            gate: Arc::new(Semaphore::new(Semaphore::MAX_PERMITS)),
        }
    }
}
impl ServerInspector for ScriptedInspector {
    fn inspect(
        &self,
        server: &StoredMcpServer,
        bounds: InspectBounds,
        mut stop: InspectStop,
        launch: LaunchBegun,
    ) -> InspectFuture<'_> {
        self.asked.lock().unwrap().push((server.clone(), bounds));
        Box::pin(async move {
            if stop.given() {
                return Err(InspectFailure::Stopping);
            }
            launch.mark();
            tokio::select! {
                passed = self.gate.acquire() => {
                    let _passed = passed.unwrap();
                    self.answer.lock().unwrap().clone()
                }
                () = stop.wait() => Ok(Inspection {
                    tools: Vec::new(),
                    cut: Some(InspectCut::Stopping),
                }),
            }
        })
    }
}

pub fn absolute(unix: &str) -> String {
    if cfg!(windows) {
        format!("C:{unix}")
    } else {
        unix.to_owned()
    }
}

#[cfg(unix)]
pub fn server(name: &str) -> StdioServer {
    StdioServer::new(
        name,
        absolute("/usr/bin/python3"),
        vec![format!("/{name}.py")],
    )
}

pub fn managed() -> ConfiguredMcpServer {
    let server = StdioServer::new(
        MANAGED_SERVER_NAME,
        absolute("/bundle/nessa-mcp"),
        vec!["--workspace".into(), "/w".into()],
    );
    ConfiguredMcpServer::new(server, true, []).unwrap()
}

pub fn entry(name: &str) -> Value {
    json!({"name": name, "command": absolute("/usr/bin/python3"),
        "args": [format!("/{name}.py")]})
}

pub fn config(servers: Vec<Value>) -> Value {
    json!({
        "session": {"writeTimeoutMs": 75},
        "agents": {"workspace": "/w", "mcpServers": servers},
    })
}

#[cfg(unix)]
pub fn initiator() -> McpServerInitiator {
    McpServerInitiator {
        organization_id: "organization".into(),
        principal_id: "principal".into(),
        credential_id: "credential".into(),
    }
}

pub fn key() -> ConfigurationKey {
    ConfigurationKey::new([7; 32])
}

pub fn settings_over(
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
    clock: Arc<dyn Clock>,
) -> (McpServerSettings, McpServers) {
    inspected_over(files, audit, clock, Arc::new(ScriptedInspector::default()))
}

pub fn inspected_over(
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
    clock: Arc<dyn Clock>,
    inspector: Arc<dyn ServerInspector>,
) -> (McpServerSettings, McpServers) {
    started_with(files, audit, clock, inspector, &[managed()])
}

#[cfg(unix)]
pub fn settings_started_with(
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
    startup: &[ConfiguredMcpServer],
    bundled: bool,
) -> (McpServerSettings, McpServers) {
    live_through(
        files,
        audit,
        Arc::new(LeapingClock::default()),
        Arc::new(ScriptedInspector::default()),
        (startup, bundled),
        CONFIG_LIMIT,
        |live| Arc::new(live),
    )
}

fn started_with(
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
    clock: Arc<dyn Clock>,
    inspector: Arc<dyn ServerInspector>,
    startup: &[ConfiguredMcpServer],
) -> (McpServerSettings, McpServers) {
    live_through(
        files,
        audit,
        clock,
        inspector,
        (startup, true),
        CONFIG_LIMIT,
        |live| Arc::new(live),
    )
}

#[cfg(unix)]
pub fn settings_through(
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
    clock: Arc<dyn Clock>,
    inspector: Arc<dyn ServerInspector>,
    live: impl FnOnce(LiveMcpServers) -> Arc<dyn LiveServerSet>,
) -> (McpServerSettings, McpServers) {
    live_through(
        files,
        audit,
        clock,
        inspector,
        (&[managed()], true),
        CONFIG_LIMIT,
        live,
    )
}

const CONFIG_LIMIT: usize = 4096;

#[cfg(unix)]
pub fn settings_at_full_size(
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
    list_fits: ListFits,
) -> (McpServerSettings, McpServers) {
    live_through_fitting(
        list_fits,
        files,
        audit,
        Arc::new(LeapingClock::default()),
        Arc::new(ScriptedInspector::default()),
        (&[managed()], true),
        65_536,
        |live| Arc::new(live),
    )
}

fn live_through(
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
    clock: Arc<dyn Clock>,
    inspector: Arc<dyn ServerInspector>,
    startup: (&[ConfiguredMcpServer], bool),
    limit: usize,
    live: impl FnOnce(LiveMcpServers) -> Arc<dyn LiveServerSet>,
) -> (McpServerSettings, McpServers) {
    live_through_fitting(
        |_| true,
        files,
        audit,
        clock,
        inspector,
        startup,
        limit,
        live,
    )
}

#[allow(clippy::too_many_arguments)]
fn live_through_fitting(
    list_fits: ListFits,
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
    clock: Arc<dyn Clock>,
    inspector: Arc<dyn ServerInspector>,
    (startup, bundled): (&[ConfiguredMcpServer], bool),
    limit: usize,
    live: impl FnOnce(LiveMcpServers) -> Arc<dyn LiveServerSet>,
) -> (McpServerSettings, McpServers) {
    let store = ConfigJsonStore::new(
        files.clone(),
        ConfigCheck {
            limit,
            parses: Box::new(|bytes| {
                serde_json::from_slice::<Value>(bytes).is_ok()
                    && !String::from_utf8_lossy(bytes).contains(UNPARSEABLE)
            }),
        },
        Map::from_iter([("workspace".to_owned(), json!("/w"))]),
        clock,
        key(),
    );
    let startup_stored: Vec<StoredMcpServer> = startup
        .iter()
        .cloned()
        .map(StoredMcpServer::Stdio)
        .collect();
    let launches = LaunchSettings::new(
        &startup_stored,
        bundled,
        std::env::temp_dir(),
        BTreeMap::new(),
    );
    let servers = McpServers::new(
        launches.launch_set(&[]).unwrap().0,
        Arc::new(RuntimeClock::new()),
    )
    .unwrap();
    let settings = McpServerSettings::new(
        Arc::new(store),
        audit,
        live(LiveMcpServers::new(Arc::new(servers.clone()), launches)),
        inspector,
        list_fits,
        Arc::new(PermissiveHandoff),
    );
    (settings, servers)
}

pub fn settings_for(
    files: Arc<MemoryFiles>,
    audit: Arc<RecordingAudit>,
) -> (McpServerSettings, McpServers) {
    settings_over(files, audit, Arc::new(LeapingClock::default()))
}

#[cfg(unix)]
pub fn live(servers: &McpServers) -> Vec<String> {
    servers
        .configured()
        .into_iter()
        .map(|launch| launch.server.name)
        .collect()
}

use super::*;
use nessa_catalog::application::{Catalog, CatalogReader};
use nessa_catalog::domain::CatalogSource;
use nessa_catalog::infrastructure::{baseline, parse_runtime_rules};
use nessa_gateway::agents::application::{
    AdmittedRuntime, CandidateFacts, CandidateRefusal, CapturedEnvironment, FileIdentity,
    RuntimeCommandRefusal,
};
use nessa_types::agents::runtimes::{AgentRuntimeStatus, CatalogRevision, SnapshotId};
use std::sync::Mutex;
use tokio::sync::watch;

struct FakeRuntimes {
    program: Mutex<PathBuf>,
    status: Mutex<AgentRuntimeStatus>,
    changes: watch::Sender<()>,
    pin_changes: Mutex<Vec<AgentId>>,
}

impl FakeRuntimes {
    fn ready(agent: AgentId, program: &str) -> Arc<Self> {
        Arc::new(Self {
            program: Mutex::new(PathBuf::from(program)),
            status: Mutex::new(AgentRuntimeStatus {
                state: RuntimeState::Ready,
                path: Some(program.to_owned()),
                ..AgentRuntimeStatus::resolving(agent, 1)
            }),
            changes: watch::channel(()).0,
            pin_changes: Mutex::new(Vec::new()),
        })
    }
}

impl HostRuntimes for FakeRuntimes {
    fn status(&self, _: AgentId) -> AgentRuntimeStatus {
        self.status.lock().unwrap().clone()
    }

    fn statuses(&self) -> Vec<AgentRuntimeStatus> {
        vec![self.status.lock().unwrap().clone()]
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    fn recheck(&self, _: Option<AgentId>) -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal> {
        Err(RuntimeCommandRefusal::Unavailable)
    }

    fn validate_candidate(&self, _: AgentId, _: &Path) -> Result<CandidateFacts, CandidateRefusal> {
        Err(CandidateRefusal::Unavailable)
    }

    fn after_pin_change(&self, agent: AgentId) -> u64 {
        self.pin_changes.lock().unwrap().push(agent);
        0
    }

    fn admit(
        &self,
        _: AgentId,
        admission: &CatalogAdmission,
    ) -> Result<AdmittedRuntime, RuntimeRefusal> {
        if admission.snapshot().id() > SnapshotId::FIRST {
            return Err(RuntimeRefusal::Blocked);
        }
        Ok(AdmittedRuntime {
            executable: self.program.lock().unwrap().clone(),
            identity: FileIdentity {
                device: 1,
                inode: 1,
                length: 1,
                modified_nanoseconds: 1,
            },
            version: "2.1.257".into(),
            environment: Arc::new(CapturedEnvironment::new(
                Vec::new(),
                BTreeMap::new(),
                BTreeMap::new(),
                Vec::new(),
            )),
            generation: 1,
        })
    }
}

fn adapter() -> AgentRuntime {
    serde_json::from_value(serde_json::json!({
        "command": "/bundle/node",
        "args": ["/bundle/adapter.js"],
        "model": "test",
        "toolsEnabled": false
    }))
    .unwrap()
}

fn publish(catalog: &Catalog) -> SnapshotId {
    catalog.publish(
        CatalogRevision::new(2).unwrap(),
        CatalogSource::Baseline,
        parse_runtime_rules(include_bytes!("../../../../catalog/runtimes.json")).unwrap(),
    )
}

#[test]
fn spec_hostrt_019_wrapped_adapter_runs_checked_cli() {
    for (agent, variable) in [
        (AgentId::CLAUDE, "CLAUDE_CODE_EXECUTABLE"),
        (AgentId::CODEX, "CODEX_PATH"),
    ] {
        let catalog = baseline().unwrap();
        let runtimes = FakeRuntimes::ready(agent, "/home/person/.local/bin/cli");
        let launch = HostLaunch::new(runtimes, Arc::new(catalog));
        let HostProgram::Ready(program) = launch.program(agent) else {
            panic!("not ready");
        };
        let hosted = HostAdapter::new(agent, &adapter(), program, &launch).unwrap();
        assert_eq!(
            hosted.runtime.command.executable(),
            Path::new("/bundle/node")
        );
        assert_eq!(
            hosted.environment.get(&OsString::from(variable)).unwrap(),
            "/home/person/.local/bin/cli"
        );
        let mut guard = hosted.runtime.command.admit().unwrap();
        guard.spawned();
        guard.release().unwrap();
    }
}

#[test]
fn spec_hostrt_022_publish_during_admit() {
    let catalog = baseline().unwrap();
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/cli");
    let launch = HostLaunch::new(runtimes, Arc::new(catalog.clone()));
    let command = launch.use_of(
        AgentId::CLAUDE,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/cli"),
    );
    let mut guard = command.admit().unwrap();
    let publisher = catalog.clone();
    let (done, published) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || done.send(publish(&publisher)).unwrap());
    assert!(published
        .recv_timeout(std::time::Duration::from_millis(200))
        .is_err());
    guard.spawned();
    assert_eq!(
        published
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap(),
        SnapshotId::FIRST.next()
    );
    handle.join().unwrap();
    guard.release().unwrap();
}

#[test]
fn spec_hostrt_019_adapter_cli_rechecked() {
    let catalog = baseline().unwrap();
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/cli");
    let launch = HostLaunch::new(runtimes, Arc::new(catalog.clone()));
    let command = launch.use_of(
        AgentId::CLAUDE,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/cli"),
    );
    let mut guard = command.admit().unwrap();
    guard.spawned();
    assert!(command.check_session().is_ok());
    publish(&catalog);
    assert_eq!(
        command.check_session().unwrap_err().to_string(),
        "agent_runtime_blocked"
    );
    assert_eq!(
        command.admit().err().unwrap().error().to_string(),
        "agent_runtime_blocked"
    );
}

#[test]
fn spec_hostrt_003_moved_program_changed() {
    let catalog = baseline().unwrap();
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/cli");
    let launch = HostLaunch::new(runtimes.clone(), Arc::new(catalog));
    let command = launch.use_of(
        AgentId::CLAUDE,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/cli"),
    );
    *runtimes.program.lock().unwrap() = PathBuf::from("/other/cli");
    assert_eq!(
        command.admit().err().unwrap().error().to_string(),
        "agent_runtime_changed"
    );
    assert_eq!(
        command.check_session().unwrap_err().to_string(),
        "agent_runtime_changed"
    );
}

#[test]
fn spec_hostrt_018_only_settled_ready() {
    let catalog = baseline().unwrap();
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/cli");
    let launch = HostLaunch::new(runtimes.clone(), Arc::new(catalog));
    for (state, provisional, expected) in [
        (
            RuntimeState::Ready,
            true,
            HostProgram::NotRunnable(RuntimeRefusal::Resolving),
        ),
        (RuntimeState::Missing, false, HostProgram::Absent),
        (RuntimeState::Unresolved, false, HostProgram::Absent),
        (
            RuntimeState::Outdated,
            false,
            HostProgram::NotRunnable(RuntimeRefusal::Outdated),
        ),
        (
            RuntimeState::Shadowed,
            false,
            HostProgram::NotRunnable(RuntimeRefusal::Shadowed),
        ),
    ] {
        {
            let mut status = runtimes.status.lock().unwrap();
            status.state = state;
            status.provisional = provisional;
        }
        assert_eq!(launch.program(AgentId::CLAUDE), expected, "{state:?}");
    }
}

#[test]
fn spec_hostrt_020_adapter_version_exact() {
    let snapshot = baseline().unwrap().current();
    let rules = snapshot.runtimes();
    for (agent, adapter) in bundled_adapters() {
        let BandAdapter::Bundled(version) = &adapter else {
            panic!("a wrapped agent runs its bundled adapter");
        };
        let shipped = if agent == AgentId::CLAUDE {
            nessa_agent_launch::vendors::claude::VERSION
        } else {
            nessa_agent_launch::vendors::codex::VERSION
        };
        assert_eq!(version.to_string(), shipped);
        assert!(rules.agent(agent).unwrap().band(&adapter).is_some());
    }
}

struct Pinned(AgentId);

impl RuntimePins for Pinned {
    fn pin(&self, agent: AgentId) -> Option<PathBuf> {
        (agent == self.0).then(|| PathBuf::from("/opt/claude/bin/claude"))
    }
}

#[test]
fn spec_runupd_004_stored_pins_reach_the_runtimes_once_and_start_a_generation_for_each_pin() {
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/usr/bin/claude");
    let pins = Arc::new(StoredPins::default());
    let launch = HostLaunch::with_pins(
        runtimes.clone(),
        Arc::new(baseline().unwrap()),
        pins.clone(),
    );
    assert_eq!(pins.pin(AgentId::CLAUDE), None);
    launch.read_pins_from(Arc::new(Pinned(AgentId::CLAUDE)));
    assert_eq!(
        pins.pin(AgentId::CLAUDE),
        Some(PathBuf::from("/opt/claude/bin/claude"))
    );
    assert_eq!(pins.pin(AgentId::CODEX), None);
    assert_eq!(*runtimes.pin_changes.lock().unwrap(), vec![AgentId::CLAUDE]);
    launch.read_pins_from(Arc::new(Pinned(AgentId::CODEX)));
    assert_eq!(pins.pin(AgentId::CODEX), None);
    assert_eq!(*runtimes.pin_changes.lock().unwrap(), vec![AgentId::CLAUDE]);
}

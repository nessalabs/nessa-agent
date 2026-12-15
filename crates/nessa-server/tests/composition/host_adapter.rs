use super::*;
use nessa_catalog::application::{Catalog, CatalogReader};
use nessa_catalog::domain::CatalogSource;
use nessa_catalog::infrastructure::baseline;
use nessa_gateway::agents::application::{
    AdmittedRuntime, CandidateRefusal, CapturedEnvironment, FileIdentity, RuntimeCommandRefusal,
};
use nessa_sdk::application::agent_execution::providers::VersionFit;
use nessa_types::agents::runtimes::{AgentRuntimeStatus, CatalogRevision, SnapshotId};
use std::sync::Mutex;
use tokio::sync::watch;

struct FakeRuntimes {
    program: Mutex<PathBuf>,
    inode: Mutex<u64>,
    status: Mutex<AgentRuntimeStatus>,
    changes: watch::Sender<()>,
    pin_changes: Mutex<Vec<AgentId>>,
}

impl FakeRuntimes {
    fn ready(agent: AgentId, program: &str) -> Arc<Self> {
        Arc::new(Self {
            program: Mutex::new(PathBuf::from(program)),
            inode: Mutex::new(1),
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

    fn validate_candidate(&self, _: AgentId, _: &Path) -> Result<(), CandidateRefusal> {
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
        let program = self.program.lock().unwrap().clone();
        Ok(AdmittedRuntime {
            executable: Path::new("/resolved")
                .join(program.strip_prefix("/").expect("an absolute program")),
            program,
            identity: FileIdentity {
                device: 1,
                inode: *self.inode.lock().unwrap(),
                length: 1,
                modified_nanoseconds: 1,
            },
            version: verified("2.1.257"),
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
    catalog
        .publish(
            catalog.current().id().next(),
            CatalogRevision::new(2).unwrap(),
            CatalogSource::Baseline,
            catalog.current().members().clone(),
            nessa_catalog::domain::OverrideState::None,
        )
        .unwrap()
}

#[test]
fn spec_hostrt_019_wrapped_adapter_runs_checked_cli() {
    for (agent, variable) in [
        (AgentId::CLAUDE, "CLAUDE_CODE_EXECUTABLE"),
        (AgentId::CODEX, "CODEX_PATH"),
    ] {
        let catalog = baseline().unwrap();
        let runtimes = FakeRuntimes::ready(agent, "/home/person/.local/bin/cli");
        let launch = HostLaunch::new(
            runtimes,
            Arc::new(catalog),
            Arc::new(crate::agents::application::UncapturedEnvironment::default()),
        );
        let HostProgram::Ready(program) = launch.program(agent) else {
            panic!("not ready");
        };
        let hosted = HostAdapter::new(
            agent,
            &adapter(),
            program,
            &launch,
            &crate::agents::application::HostEnvironment::current(
                &crate::agents::application::UncapturedEnvironment::default(),
            ),
        )
        .unwrap();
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
    let launch = HostLaunch::new(
        runtimes,
        Arc::new(catalog.clone()),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
    let command = launch.use_of(
        AgentId::CLAUDE,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/cli"),
        &crate::agents::application::HostEnvironment::current(
            &crate::agents::application::UncapturedEnvironment::default(),
        ),
        None,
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
    let launch = HostLaunch::new(
        runtimes,
        Arc::new(catalog.clone()),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
    let command = launch.use_of(
        AgentId::CLAUDE,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/cli"),
        &crate::agents::application::HostEnvironment::current(
            &crate::agents::application::UncapturedEnvironment::default(),
        ),
        None,
    );
    let mut guard = command.admit().unwrap();
    guard.spawned();
    let process = guard.reported_version().unwrap();
    assert!(command.check_session().is_ok());
    assert_eq!(process.check_session(), Ok(()));
    publish(&catalog);
    assert_eq!(process.check_session(), Err(RuntimeRefusal::Blocked));
    assert_eq!(
        command.admit().err().unwrap().error().to_string(),
        "agent_runtime_blocked"
    );
}

#[test]
fn spec_hostrt_003_moved_program_changed() {
    let catalog = baseline().unwrap();
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/cli");
    let launch = HostLaunch::new(
        runtimes.clone(),
        Arc::new(catalog),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
    let command = launch.use_of(
        AgentId::CLAUDE,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/cli"),
        &crate::agents::application::HostEnvironment::current(
            &crate::agents::application::UncapturedEnvironment::default(),
        ),
        None,
    );
    let process = command.admit().unwrap().reported_version().unwrap();
    *runtimes.program.lock().unwrap() = PathBuf::from("/other/cli");
    assert_eq!(
        command.admit().err().unwrap().error().to_string(),
        "agent_runtime_changed"
    );
    assert_eq!(process.check_session(), Err(RuntimeRefusal::Changed));
}

#[test]
fn spec_hostrt_042_file_changed_behind_its_path_after_spawn() {
    let catalog = baseline().unwrap();
    let runtimes = FakeRuntimes::ready(AgentId::OPENCODE, "/bin/opencode");
    let environment = crate::agents::application::UncapturedEnvironment::default();
    let launch = HostLaunch::new(
        runtimes.clone(),
        Arc::new(catalog),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
    let command = launch.use_of(
        AgentId::OPENCODE,
        PathBuf::from("/bin/opencode"),
        PathBuf::from("/bin/opencode"),
        &crate::agents::application::HostEnvironment::current(&environment),
        None,
    );
    let first = command.admit().unwrap().reported_version().unwrap();
    assert_eq!(first.check_session(), Ok(()));
    *runtimes.inode.lock().unwrap() = 2;
    let second = command.admit().unwrap().reported_version().unwrap();
    assert!(command.check_session().is_ok());
    assert_eq!(first.check_session(), Err(RuntimeRefusal::Changed));
    assert_eq!(second.check_session(), Ok(()));
}

#[test]
fn spec_hostrt_018_only_settled_ready() {
    let catalog = baseline().unwrap();
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/cli");
    let launch = HostLaunch::new(
        runtimes.clone(),
        Arc::new(catalog),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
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
            nessa_agent_launch::vendors::claude::version()
        } else {
            nessa_agent_launch::vendors::codex::version()
        };
        assert_eq!(version.to_string(), shipped);
        assert!(rules.agent(agent).unwrap().band(&adapter).is_some());
    }
}

struct Recapturing {
    current: Mutex<crate::agents::application::Capture>,
    changes: watch::Sender<crate::agents::application::CaptureGeneration>,
}

impl Recapturing {
    fn new() -> Arc<Self> {
        let first = crate::agents::application::CaptureGeneration::FIRST;
        Arc::new(Self {
            current: Mutex::new(crate::agents::application::Capture {
                generation: first,
                state: crate::agents::application::CaptureState::Ready(Arc::new(
                    CapturedEnvironment::new(
                        vec![PathBuf::from("/login/bin")],
                        Default::default(),
                        Default::default(),
                        Vec::new(),
                    ),
                )),
            }),
            changes: watch::channel(first).0,
        })
    }
}

impl crate::agents::application::HostEnvironment for Recapturing {
    fn current(&self) -> crate::agents::application::Capture {
        self.current.lock().unwrap().clone()
    }

    fn recapture(&self) -> crate::agents::application::CaptureGeneration {
        let mut current = self.current.lock().unwrap();
        current.generation = current.generation.next();
        self.changes.send_replace(current.generation);
        current.generation
    }

    fn changes(&self) -> watch::Receiver<crate::agents::application::CaptureGeneration> {
        self.changes.subscribe()
    }
}

struct Pinned(AgentId);

impl RuntimePins for Pinned {
    fn pin(&self, agent: AgentId) -> Option<PathBuf> {
        (agent == self.0).then(|| PathBuf::from("/opt/claude/bin/claude"))
    }
}

#[test]
fn spec_hostrt_017_a_launch_built_on_an_older_capture_is_refused_at_spawn() {
    let environment = Recapturing::new();
    let launch = HostLaunch::new(
        FakeRuntimes::ready(AgentId::CLAUDE, "/cli"),
        Arc::new(baseline().unwrap()),
        environment.clone(),
    );
    let built_with = crate::agents::application::HostEnvironment::current(&*environment);
    let command = launch.use_of(
        AgentId::CLAUDE,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/cli"),
        &built_with,
        None,
    );
    command.admit().unwrap().release().unwrap();
    crate::agents::application::HostEnvironment::recapture(&*environment);
    assert!(command.admit().is_err());
    assert!(command.check_session().is_ok());
}

fn verified(version: &str) -> nessa_gateway::agents::application::VerifiedVersion {
    let version = nessa_catalog::domain::CliVersion::parse(version).unwrap();
    nessa_gateway::agents::application::VerifiedVersion {
        agent: AgentId::OPENCODE,
        version: version.clone(),
        band: nessa_catalog::domain::Band {
            adapter: nessa_catalog::domain::BandAdapter::Direct,
            min_cli_version: version.clone(),
            max_tested_cli_version: version,
            enforce_max_tested: false,
            blocked_cli_versions: Vec::new(),
        },
        detection: nessa_catalog::infrastructure::baseline()
            .unwrap()
            .current()
            .runtimes()
            .agent(AgentId::OPENCODE)
            .unwrap()
            .detection
            .clone(),
    }
}

#[test]
fn spec_hostrt_020_direct_version_is_the_verified_one() {
    let catalog = baseline().unwrap();
    let launch = HostLaunch::new(
        FakeRuntimes::ready(AgentId::OPENCODE, "/home/person/.opencode/bin/opencode"),
        Arc::new(catalog.clone()),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
    let program = PathBuf::from("/home/person/.opencode/bin/opencode");
    let command = direct_program_use(
        AgentId::OPENCODE,
        launch.use_of(
            AgentId::OPENCODE,
            program.clone(),
            program,
            &crate::agents::application::HostEnvironment::current(
                &crate::agents::application::UncapturedEnvironment::default(),
            ),
            None,
        ),
        Arc::new(catalog),
        None,
    );
    let mut guard = command.admit().unwrap();
    let reported = guard
        .reported_version()
        .expect("a direct agent's version is checked");
    guard.spawned();
    assert_eq!(reported.check(Some("2.1.257")), Ok(VersionFit::Tested));
    assert_eq!(
        reported.check(Some("1.18.31")),
        Err(RuntimeRefusal::Changed)
    );
    guard.release().unwrap();
}

#[test]
fn spec_hostrt_021_wrapped_cli_answers_for_the_verified_file() {
    let catalog = baseline().unwrap();
    let launch = HostLaunch::new(
        FakeRuntimes::ready(AgentId::CODEX, "/cli"),
        Arc::new(catalog),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
    let command = launch.use_of(
        AgentId::CODEX,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/cli"),
        &crate::agents::application::HostEnvironment::current(
            &crate::agents::application::UncapturedEnvironment::default(),
        ),
        None,
    );
    let mut guard = command.admit().unwrap();
    let verified = guard
        .reported_version()
        .expect("a wrapped CLI's admission answers for the file it verified");
    assert_eq!(verified.check(None), Ok(VersionFit::Tested));
    guard.spawned();
    guard.release().unwrap();
}

#[test]
fn spec_hostrt_020_direct_version_in_band() {
    let catalog = baseline().unwrap();
    let band = catalog
        .current()
        .runtimes()
        .agent(AgentId::OPENCODE)
        .unwrap()
        .band(&BandAdapter::Direct)
        .unwrap()
        .clone();
    let command = direct_program_use(
        AgentId::OPENCODE,
        ExecutableUseSnapshot::unmanaged(PathBuf::from("/mock/mock-opencode")),
        Arc::new(catalog),
        None,
    );
    assert_eq!(command.executable(), Path::new("/mock/mock-opencode"));
    let mut guard = command.admit().unwrap();
    let reported = guard
        .reported_version()
        .expect("an unverified program is held to its band");
    guard.spawned();
    let tested = band.max_tested_cli_version.to_string();
    assert_eq!(reported.check(Some(&tested)), Ok(VersionFit::Tested));
    assert_eq!(reported.check(Some("0.0.1")), Err(RuntimeRefusal::Outdated));
    assert_eq!(reported.check(Some("99.0.0")), Err(RuntimeRefusal::Blocked));
    assert_eq!(
        reported.check(Some("not a version")),
        Err(RuntimeRefusal::Invalid)
    );
    guard.release().unwrap();
}

#[test]
fn spec_runupd_004_stored_pins_reach_the_runtimes_once_and_start_a_generation_for_each_pin() {
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/usr/bin/claude");
    let pins = Arc::new(StoredPins::default());
    let environment = Recapturing::new();
    let launch = HostLaunch::with_pins(
        runtimes.clone(),
        Arc::new(baseline().unwrap()),
        environment.clone(),
        pins.clone(),
    );
    assert_eq!(pins.pin(AgentId::CLAUDE), None);
    assert_eq!(
        launch.program(AgentId::CLAUDE),
        HostProgram::NotRunnable(RuntimeRefusal::Resolving)
    );
    let command = launch.use_of(
        AgentId::CLAUDE,
        PathBuf::from("/bundle/node"),
        PathBuf::from("/usr/bin/claude"),
        &crate::agents::application::HostEnvironment::current(&*environment),
        None,
    );
    assert!(command.admit().is_err());
    launch.read_pins_from(Arc::new(Pinned(AgentId::CLAUDE)));
    assert_eq!(
        launch.program(AgentId::CLAUDE),
        HostProgram::Ready(PathBuf::from("/usr/bin/claude"))
    );
    command.admit().unwrap().release().unwrap();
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

#[test]
fn spec_hostrt_022_publish_during_direct_admit() {
    let catalog = baseline().unwrap();
    let command = direct_program_use(
        AgentId::OPENCODE,
        ExecutableUseSnapshot::unmanaged(PathBuf::from("/mock/mock-opencode")),
        Arc::new(catalog.clone()),
        None,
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
fn a_direct_program_with_no_band_is_refused_and_its_generation_handed_back() {
    let command = direct_program_use(
        AgentId::CLAUDE,
        ExecutableUseSnapshot::unmanaged(PathBuf::from("/mock/mock-claude")),
        Arc::new(baseline().unwrap()),
        None,
    );
    let failure = command.admit().err().expect("no direct band, no admission");
    let (error, owner) = failure.into_parts();
    assert_eq!(error.to_string(), RuntimeRefusal::Unresolved.code());
    owner
        .expect("the program's own generation is handed back")
        .into_guard()
        .release()
        .unwrap();
}

#[test]
fn a_direct_admission_released_before_spawn_lets_a_publish_land() {
    let catalog = baseline().unwrap();
    let command = direct_program_use(
        AgentId::OPENCODE,
        ExecutableUseSnapshot::unmanaged(PathBuf::from("/mock/mock-opencode")),
        Arc::new(catalog.clone()),
        None,
    );
    let mut guard = command.admit().unwrap();
    guard.release().unwrap();
    assert_eq!(publish(&catalog), SnapshotId::FIRST.next());
}

fn codex_account(
    kind: nessa_types::agents::AccountKind,
    home: Option<PathBuf>,
) -> nessa_gateway::agents::application::AccountLaunch {
    nessa_gateway::agents::application::AccountLaunch {
        agent: AgentId::CODEX,
        id: nessa_types::agents::accounts::AgentAccountId::default_account(),
        kind,
        home,
        key: None,
    }
}

#[test]
fn spec_hostrt_010_an_account_is_asked_about_in_its_own_launch_environment() {
    use nessa_gateway::agents::application::{AgentPrograms, SignInProvider};
    let launch = HostLaunch::new(
        FakeRuntimes::ready(AgentId::CODEX, "/cli"),
        Arc::new(baseline().unwrap()),
        Recapturing::new(),
    );
    let folder = tempfile::tempdir().unwrap();
    let account = codex_account(
        nessa_types::agents::AccountKind::Folder,
        Some(folder.path().to_owned()),
    );
    let own = launch.account_sign_in(&account);
    assert_eq!(own.provider, SignInProvider::Own);
    assert_eq!(own.home.as_deref(), Some(folder.path()));
    std::fs::write(
        folder.path().join("config.toml"),
        "model_provider = \"corp\"\n[model_providers.corp]\nname = \"Corp\"\n",
    )
    .unwrap();
    assert_eq!(
        launch.account_sign_in(&account).provider,
        SignInProvider::ThirdParty
    );
    let default = launch.account_sign_in(&codex_account(
        nessa_types::agents::AccountKind::Default,
        None,
    ));
    assert_eq!(
        default.home,
        std::env::var_os("CODEX_HOME").map(PathBuf::from),
        "the default account signs in where its launch keeps the login"
    );
}

fn listing(agents: &[AgentId]) -> Catalog {
    nessa_catalog::infrastructure::baseline_listing(
        nessa_types::agents::AgentRegistry::of_compiled(agents).unwrap(),
    )
    .unwrap()
}

fn retire_all_but(catalog: &Catalog, kept: &[AgentId]) -> SnapshotId {
    catalog
        .publish(
            catalog.current().id().next(),
            CatalogRevision::new(2).unwrap(),
            CatalogSource::Baseline,
            listing(kept).current().members().clone(),
            nessa_catalog::domain::OverrideState::None,
        )
        .unwrap()
}

#[test]
fn spec_agent_031_an_unlisted_agent_gets_no_wrapped_open() {
    let catalog = listing(&[AgentId::CLAUDE]);
    let runtimes = FakeRuntimes::ready(AgentId::CLAUDE, "/home/person/.local/bin/cli");
    let launch = HostLaunch::new(
        runtimes,
        Arc::new(catalog.clone()),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
    let HostProgram::Ready(program) = launch.program(AgentId::CLAUDE) else {
        panic!("not ready");
    };
    let hosted = HostAdapter::new(
        AgentId::CLAUDE,
        &adapter(),
        program,
        &launch,
        &crate::agents::application::HostEnvironment::current(
            &crate::agents::application::UncapturedEnvironment::default(),
        ),
    )
    .unwrap();
    hosted.runtime.command.check_session().unwrap();
    hosted.runtime.command.check_turn().unwrap();
    assert!(hosted.runtime.command.offered());
    retire_all_but(&catalog, &[AgentId::CODEX]);
    assert!(!hosted.runtime.command.offered());
    let failure = hosted
        .runtime
        .command
        .admit()
        .err()
        .expect("a retired agent is not admitted");
    let (error, owner) = failure.into_parts();
    assert!(error.is_agent_unavailable());
    assert_eq!(error.to_string(), "agent_unavailable");
    assert!(owner.is_none());
    assert_eq!(
        hosted
            .runtime
            .command
            .check_session()
            .unwrap_err()
            .to_string(),
        "agent_unavailable"
    );
    assert_eq!(
        hosted.runtime.command.check_turn().unwrap_err(),
        ExecutableUseError::agent_unavailable()
    );
}

#[test]
fn spec_agent_031_an_unlisted_agent_gets_no_direct_open() {
    let catalog = listing(&[AgentId::OPENCODE]);
    let command = direct_program_use(
        AgentId::OPENCODE,
        ExecutableUseSnapshot::unmanaged(PathBuf::from("/mock/mock-opencode")),
        Arc::new(catalog.clone()),
        None,
    );
    command.admit().unwrap().release().unwrap();
    retire_all_but(&catalog, &[AgentId::CODEX]);
    let failure = command
        .admit()
        .err()
        .expect("a retired agent is not admitted");
    let (error, owner) = failure.into_parts();
    assert!(error.is_agent_unavailable());
    owner
        .expect("the unspawned generation is handed back")
        .into_guard()
        .release()
        .unwrap();
    assert_eq!(
        command.check_session().unwrap_err().to_string(),
        "agent_unavailable"
    );
}

#[test]
fn spec_agent_033_change_reaches_next_open() {
    let catalog = listing(&[AgentId::OPENCODE]);
    let command = direct_program_use(
        AgentId::OPENCODE,
        ExecutableUseSnapshot::unmanaged(PathBuf::from("/mock/mock-opencode")),
        Arc::new(catalog.clone()),
        None,
    );
    let mut running = command.admit().unwrap();
    running.spawned();
    command.check_turn().unwrap();
    retire_all_but(&catalog, &[AgentId::CODEX]);
    assert_eq!(
        command.check_turn().unwrap_err().to_string(),
        "agent_unavailable"
    );
    running.release().unwrap();
    let (error, _) = command
        .admit()
        .err()
        .expect("a retired agent is not admitted")
        .into_parts();
    assert_eq!(error.to_string(), "agent_unavailable");
    catalog
        .publish(
            catalog.current().id().next(),
            CatalogRevision::new(3).unwrap(),
            CatalogSource::Baseline,
            listing(&[AgentId::OPENCODE]).current().members().clone(),
            nessa_catalog::domain::OverrideState::None,
        )
        .unwrap();
    command.admit().unwrap().release().unwrap();
    command.check_turn().unwrap();
}

#[test]
fn spec_agent_031_a_configured_bundled_program_gets_no_open_or_turn_once_unlisted() {
    let catalog = listing(&[AgentId::CLAUDE]);
    let command = super::listed_program_use(
        AgentId::CLAUDE,
        ExecutableUseSnapshot::unmanaged(PathBuf::from("/configured/claude-acp")),
        Arc::new(catalog.clone()),
    );
    let mut running = command.admit().unwrap();
    running.spawned();
    command.check_turn().unwrap();
    retire_all_but(&catalog, &[AgentId::CODEX]);
    assert_eq!(
        command.check_turn().unwrap_err().to_string(),
        "agent_unavailable"
    );
    assert_eq!(
        command.check_session().unwrap_err().to_string(),
        "agent_unavailable"
    );
    running.release().unwrap();
    let (error, owner) = command
        .admit()
        .err()
        .expect("a retired agent is not admitted")
        .into_parts();
    assert_eq!(error.to_string(), "agent_unavailable");
    owner.unwrap().into_guard().release().unwrap();
}

fn quokka() -> AgentId {
    AgentId::parse("quokka").unwrap()
}

fn quokka_members(
    program: &str,
    enabled_for: Option<&str>,
) -> nessa_catalog::application::CatalogMembers {
    use nessa_catalog::application::{CatalogInputs, CatalogSources};
    let layer = serde_json::json!({
        "agents": [{
            "name": "quokka",
            "kind": "standard-acp",
            "displayName": "Quokka",
            "program": program,
            "arguments": ["acp"],
            "harness": "Quokka ACP",
            "catalogProvider": "quokka",
            "defaultModel": "quokka-one",
            "signIn": { "terminal": "quokka sign-in" },
            "offeredAtSetup": false,
            "mark": null
        }],
        "models": [{
            "provider": "quokka",
            "modelId": "quokka-one",
            "displayName": "Quokka One",
            "input": { "text": true, "image": false, "audio": false },
            "output": { "text": true, "image": false, "audio": false },
            "toolUse": true,
            "reasoning": null,
            "fastMode": false,
            "maxContextWindowTokens": 400000,
            "maxOutputTokens": 32000,
            "knowledgeCutoff": "2026-01",
            "documentationUrl": "https://example.invalid/quokka-one"
        }],
        "runtimes": { "quokka": {
            "detection": {
                "names": [program],
                "fallbackPaths": { "macos": [], "linux": [] },
                "versionArguments": ["--version"],
                "versionPattern": "([0-9]+\\.[0-9]+\\.[0-9]+)"
            },
            "bands": [{
                "adapter": "direct",
                "minCliVersion": "1.0.0",
                "maxTestedCliVersion": "1.0.0",
                "enforceMaxTested": false,
                "blockedCliVersions": []
            }],
            "display": {
                "installCommand": { "macos": "quokka install", "linux": "quokka install" },
                "updateCommand": { "macos": "quokka update", "linux": "quokka update" }
            }
        }}
    });
    let enablements = enabled_for
        .map(|digest| {
            (
                quokka(),
                nessa_types::agents::EnabledLaunch {
                    launch_digest: digest.to_owned(),
                    model: "quokka-one".into(),
                    context_tokens: 200_000,
                    output_tokens: 32_000,
                },
            )
        })
        .into_iter()
        .collect();
    nessa_catalog::infrastructure::CompiledBaseline::listing(
        nessa_types::agents::AgentRegistry::of_compiled(&[AgentId::CODEX]).unwrap(),
    )
    .unwrap()
    .members_with(
        None,
        &CatalogSources {
            layer: Some(serde_json::to_vec(&layer).unwrap()),
            enablements,
            ..Default::default()
        },
    )
    .unwrap()
}

fn digest_of(program: &str) -> String {
    quokka_members(program, None)
        .agents()
        .described(quokka())
        .and_then(|entry| entry.standard())
        .map(|facts| facts.entry().launch_digest.clone())
        .unwrap()
}

fn publish_members(catalog: &Catalog, members: nessa_catalog::application::CatalogMembers) {
    catalog
        .publish(
            catalog.current().id().next(),
            CatalogRevision::new(2).unwrap(),
            CatalogSource::Baseline,
            members,
            nessa_catalog::domain::OverrideState::None,
        )
        .unwrap();
}

#[test]
fn spec_agent_037_a_launch_runs_only_while_its_digest_is_enabled() {
    let first = digest_of("quokka");
    let next = digest_of("quokka-next");
    let catalog = Catalog::start(
        CatalogRevision::new(1).unwrap(),
        CatalogSource::Baseline,
        quokka_members("quokka", Some(&first)),
        nessa_catalog::domain::OverrideState::None,
    );
    let program = || ExecutableUseSnapshot::unmanaged(PathBuf::from("/mock/quokka"));
    let enabled = direct_program_use(
        quokka(),
        program(),
        Arc::new(catalog.clone()),
        Some(first.clone()),
    );
    let mut running = enabled.admit().unwrap();
    running.spawned();
    enabled.check_turn().unwrap();
    for built in [None, Some(next.clone())] {
        let other = direct_program_use(quokka(), program(), Arc::new(catalog.clone()), built);
        let (error, _) = other
            .admit()
            .err()
            .expect("a launch nobody enabled is not admitted")
            .into_parts();
        assert_eq!(error.to_string(), "agent_unavailable");
    }

    publish_members(&catalog, quokka_members("quokka-next", Some(&first)));
    assert!(catalog.current().agents().get(quokka()).is_none());
    assert_eq!(
        enabled.check_turn().unwrap_err().to_string(),
        "agent_unavailable"
    );

    publish_members(&catalog, quokka_members("quokka-next", Some(&next)));
    assert_eq!(
        enabled.check_turn().unwrap_err().to_string(),
        "agent_unavailable"
    );
    let renewed = direct_program_use(quokka(), program(), Arc::new(catalog.clone()), Some(next));
    renewed.admit().unwrap().release().unwrap();
    renewed.check_turn().unwrap();
    running.release().unwrap();
}

#[tokio::test]
async fn spec_catalog_017_discovery_requires_a_stable_sign_in() {
    use nessa_gateway::agents::application::{AgentProbe, AgentProbeEvidence};
    use nessa_gateway::agents::domain::SignInVersion;
    use tokio::sync::Semaphore;

    struct SignIn(Option<SignInVersion>);
    impl AgentProbe for SignIn {
        fn evidence(&self, _: AgentId) -> Option<AgentProbeEvidence> {
            None
        }

        fn sign_in_version(&self, _: AgentId) -> Option<SignInVersion> {
            self.0.clone()
        }
    }

    let agent = AgentId::CODEX;
    let host = HostLaunch::new(
        FakeRuntimes::ready(agent, "/home/person/.local/bin/cli"),
        Arc::new(baseline().unwrap()),
        Arc::new(crate::agents::application::UncapturedEnvironment::default()),
    );
    let reads = Arc::new(Semaphore::new(1));
    let observe = |version: Option<&str>| {
        discovery::Runtime::observe(
            &host,
            agent,
            Arc::new(SignIn(version.map(|v| SignInVersion::new(v.into())))),
            &reads,
        )
    };
    assert!(observe(None).await.is_none());
    let before = observe(Some("one")).await.unwrap();
    assert!(before == observe(Some("one")).await.unwrap());
    assert!(before != observe(Some("two")).await.unwrap());
    let _busy = reads.acquire().await.unwrap();
    assert!(observe(Some("one")).await.is_none());
}

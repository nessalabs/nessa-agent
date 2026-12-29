use super::*;
use crate::agents::application::{CaptureFailure, CaptureGeneration};
use nessa_catalog::application::Catalog;
use nessa_catalog::domain::CatalogSource;
use nessa_catalog::infrastructure::{baseline, parse_runtime_rules};
use nessa_types::agents::runtimes::RuntimeUpdateState;
use nessa_types::agents::runtimes::{CatalogRevision, RuntimeNoteKind, RuntimeState};
use std::collections::HashSet;
use std::time::Duration;
use tokio::sync::oneshot;

const IN_BAND: &str = "1.18.31";

fn opencode() -> AgentId {
    AgentId::parse("opencode").unwrap()
}

struct FakeEnvironment {
    capture: Mutex<Capture>,
    changes: watch::Sender<CaptureGeneration>,
    recaptures: Mutex<usize>,
}

impl FakeEnvironment {
    fn new(state: CaptureState) -> Arc<Self> {
        Arc::new(Self {
            capture: Mutex::new(Capture {
                generation: CaptureGeneration::FIRST,
                state,
            }),
            changes: watch::channel(CaptureGeneration::FIRST).0,
            recaptures: Mutex::new(0),
        })
    }

    fn land(&self, state: CaptureState) {
        let generation = {
            let mut capture = self.capture.lock().unwrap();
            capture.generation = capture.generation.next();
            capture.state = state;
            capture.generation
        };
        self.changes.send_replace(generation);
    }
}

impl HostEnvironment for FakeEnvironment {
    fn current(&self) -> Capture {
        self.capture.lock().unwrap().clone()
    }

    fn recapture(&self) -> CaptureGeneration {
        *self.recaptures.lock().unwrap() += 1;
        self.capture.lock().unwrap().generation
    }

    fn changes(&self) -> watch::Receiver<CaptureGeneration> {
        self.changes.subscribe()
    }
}

fn abs(path: &str) -> PathBuf {
    #[cfg(windows)]
    if let Some(rest) = path.strip_prefix('/') {
        return PathBuf::from(format!("C:\\{}", rest.replace('/', "\\")));
    }
    PathBuf::from(path)
}

fn abs_path(path: &Path) -> PathBuf {
    abs(&path.to_string_lossy())
}

fn abs_str(path: &str) -> String {
    abs(path).to_string_lossy().into_owned()
}

fn login(folders: &[&Path]) -> CaptureState {
    CaptureState::Ready(Arc::new(CapturedEnvironment::new(
        folders.iter().map(|folder| abs_path(folder)).collect(),
        BTreeMap::new(),
        BTreeMap::new(),
        Vec::new(),
    )))
}

#[derive(Default)]
struct FakeProbe {
    files: Mutex<BTreeMap<PathBuf, (FileIdentity, String)>>,
    held: Mutex<BTreeMap<PathBuf, oneshot::Receiver<()>>>,
    asked: Mutex<Vec<PathBuf>>,
    search_paths: Mutex<Vec<Vec<PathBuf>>>,
    silent: Mutex<HashSet<PathBuf>>,
    links: Mutex<BTreeMap<PathBuf, PathBuf>>,
    by_name_only: Mutex<HashSet<PathBuf>>,
    move_on_ask: Mutex<Option<(PathBuf, PathBuf)>>,
}

impl FakeProbe {
    fn install(&self, path: &str, inode: u64, version: &str) {
        self.files.lock().unwrap().insert(
            abs(path),
            (
                FileIdentity {
                    device: 1,
                    inode,
                    length: 1,
                    modified_nanoseconds: 1,
                },
                version.to_owned(),
            ),
        );
    }

    fn link(&self, path: &str, target: &str) {
        self.links.lock().unwrap().insert(abs(path), abs(target));
    }

    fn file_of(&self, path: &Path) -> PathBuf {
        self.links
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .unwrap_or_else(|| path.to_path_buf())
    }

    fn remove(&self, path: &str) {
        self.files.lock().unwrap().remove(&abs(path));
    }

    fn hold(&self, path: &str) -> oneshot::Sender<()> {
        let (release, held) = oneshot::channel();
        self.held.lock().unwrap().insert(abs(path), held);
        release
    }
}

impl RuntimeProbe for FakeProbe {
    fn inspect(&self, path: &Path) -> Inspection {
        let file = self.file_of(path);
        match self.files.lock().unwrap().get(&file) {
            Some((identity, _)) => Inspection::File {
                executable: file.clone(),
                identity: *identity,
            },
            None => Inspection::Absent,
        }
    }

    fn version(&self, program: &Path, _: &[String], search_path: &[PathBuf]) -> VersionAnswer {
        self.asked.lock().unwrap().push(program.to_path_buf());
        self.search_paths.lock().unwrap().push(search_path.to_vec());
        let executable = &self.file_of(program);
        let silent = self.silent.lock().unwrap().contains(executable)
            || (program == executable.as_path()
                && self.by_name_only.lock().unwrap().contains(executable));
        let answer = self
            .files
            .lock()
            .unwrap()
            .get(executable)
            .filter(|_| !silent)
            .map(|(_, version)| format!("opencode {version}"));
        let held = self.held.lock().unwrap().remove(executable);
        if let Some((link, target)) = self.move_on_ask.lock().unwrap().take() {
            self.links.lock().unwrap().insert(link, target);
        }
        Box::pin(async move {
            if let Some(held) = held {
                let _ = held.await;
            }
            answer
        })
    }
}

#[derive(Default)]
struct SettingsNotes {
    model: Mutex<bool>,
}

impl RuntimeNotes for SettingsNotes {
    fn notes(&self, _: AgentId, capture: &Capture) -> Vec<RuntimeNote> {
        let model = (*self.model.lock().unwrap()).then(|| RuntimeNote {
            kind: RuntimeNoteKind::ModelInSettings,
            names: vec!["MODEL".to_owned()],
        });
        let shell = match &capture.state {
            CaptureState::Ready(environment) if !environment.credential_names().is_empty() => {
                Some(RuntimeNote {
                    kind: RuntimeNoteKind::CredentialsInShell,
                    names: environment.credential_names().to_vec(),
                })
            }
            _ => None,
        };
        model.into_iter().chain(shell).collect()
    }
}

struct FixedPins(Mutex<Option<PathBuf>>);

impl RuntimePins for FixedPins {
    fn pin(&self, _: AgentId) -> Option<PathBuf> {
        self.0.lock().unwrap().clone()
    }
}

struct World {
    notes: Arc<SettingsNotes>,
    environment: Arc<FakeEnvironment>,
    probe: Arc<FakeProbe>,
    pins: Arc<FixedPins>,
    catalog: Catalog,
    runtimes: LocalHostRuntimes,
}

fn world(state: CaptureState, process_path: &[&str]) -> World {
    world_on(baseline().unwrap(), state, process_path)
}

fn world_on(catalog: Catalog, state: CaptureState, process_path: &[&str]) -> World {
    world_capped(catalog, state, process_path, 16)
}

fn world_capped(
    catalog: Catalog,
    state: CaptureState,
    process_path: &[&str],
    max_candidates: usize,
) -> World {
    let environment = FakeEnvironment::new(state);
    let probe = Arc::new(FakeProbe::default());
    let pins = Arc::new(FixedPins(Mutex::new(None)));
    let notes = Arc::new(SettingsNotes::default());
    let runtimes = LocalHostRuntimes::start(HostRuntimeParts {
        environment: environment.clone(),
        catalog: Arc::new(catalog.clone()),
        probe: probe.clone(),
        pins: pins.clone(),
        notes: notes.clone(),
        settings: HostRuntimeSettings {
            platform: Platform::Linux,
            home: Some(abs("/home/person")),
            process_path: process_path.iter().map(|path| abs(path)).collect(),
            adapters: BTreeMap::new(),
            probe_permits: 2,
            max_candidates,
        },
    });
    World {
        environment,
        probe,
        pins,
        notes,
        catalog,
        runtimes,
    }
}

async fn settle(world: &World) -> AgentRuntimeStatus {
    tokio::time::timeout(
        Duration::from_secs(5),
        settled_status(&world.runtimes, opencode()),
    )
    .await
    .unwrap()
}

fn publish_blocking(catalog: &Catalog, version: &str) {
    publish_rules(catalog, |band| {
        band["blockedCliVersions"] = serde_json::json!([version]);
    });
}

fn publish_rules(catalog: &Catalog, change: impl FnOnce(&mut serde_json::Value)) {
    let mut rules: serde_json::Value =
        serde_json::from_str(include_str!("../../../../catalog/runtimes.json")).unwrap();
    change(&mut rules["agents"]["opencode"]["bands"][0]);
    catalog
        .publish(
            catalog.current().id().next(),
            CatalogRevision::new(2).unwrap(),
            CatalogSource::Baseline,
            catalog.current().members().with_runtimes(
                parse_runtime_rules(
                    &serde_json::to_vec(&rules).unwrap(),
                    &nessa_types::agents::AgentRegistry::compiled(),
                )
                .unwrap(),
            ),
            nessa_catalog::domain::OverrideState::None,
        )
        .unwrap();
}

#[tokio::test]
async fn the_login_path_copy_wins_and_is_admitted_with_the_captured_environment() {
    let world = world(login(&[Path::new("/login")]), &["/process"]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    world.probe.install("/process/opencode", 2, IN_BAND);
    world.runtimes.recheck(None).unwrap();
    let status = settle(&world).await;
    assert_eq!(status.state, RuntimeState::Ready);
    assert_eq!(
        status.path.as_deref(),
        Some(abs_str("/login/opencode").as_str())
    );
    let admitted = world
        .runtimes
        .admit(opencode(), &world.catalog.admission())
        .unwrap();
    assert_eq!(admitted.executable, abs("/login/opencode"));
    assert_eq!(admitted.environment.search_path(), [abs("/login")]);
}

#[tokio::test]
async fn a_failed_capture_falls_back_to_the_process_path_and_says_unresolved_when_nothing_is_found()
{
    let world = world(
        CaptureState::Failed(CaptureFailure::TimedOut),
        &["/process"],
    );
    assert_eq!(settle(&world).await.state, RuntimeState::Unresolved);
    world.probe.install("/process/opencode", 2, IN_BAND);
    world.runtimes.recheck(Some(opencode())).unwrap();
    let status = settle(&world).await;
    assert_eq!(status.state, RuntimeState::Ready);
    assert_eq!(
        status.path.as_deref(),
        Some(abs_str("/process/opencode").as_str())
    );
    assert!(world
        .runtimes
        .admit(opencode(), &world.catalog.admission())
        .is_ok());
}

#[tokio::test]
async fn spec_hostrt_017_capture_in_flight() {
    let world = world(CaptureState::InFlight, &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    world.runtimes.recheck(None).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        world.runtimes.status(opencode()).state,
        RuntimeState::Resolving
    );
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Resolving
    );
    world.environment.land(login(&[Path::new("/login")]));
    tokio::time::timeout(Duration::from_secs(5), async {
        while settle(&world).await.state != RuntimeState::Ready {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn spec_hostrt_002_out_of_order_probe_dropped() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, "0.1.0");
    settle(&world).await;
    let release = world.probe.hold("/login/opencode");
    world.runtimes.recheck(None).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    world.probe.install("/login/opencode", 3, IN_BAND);
    let generations = world.runtimes.recheck(Some(opencode())).unwrap();
    let status = settle(&world).await;
    assert_eq!(status.state, RuntimeState::Ready);
    release.send(()).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let after = world.runtimes.status(opencode());
    assert_eq!(after.state, RuntimeState::Ready);
    assert_eq!(after.generation, generations[0].1);
}

#[tokio::test]
async fn spec_hostrt_003_file_swapped_before_spawn() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    let before = settle(&world).await;
    world.probe.install("/login/opencode", 9, IN_BAND);
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Changed
    );
    let after = settle(&world).await;
    assert!(after.generation > before.generation);
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap()
            .identity
            .inode,
        9
    );
}

#[tokio::test]
async fn spec_hostrt_021_blocked_never_runs() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    settle(&world).await;
    let admission = world.catalog.admission();
    assert!(world.runtimes.admit(opencode(), &admission).is_ok());
    let publisher = world.catalog.clone();
    let published = std::thread::spawn(move || publish_blocking(&publisher, IN_BAND));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!published.is_finished());
    drop(admission);
    tokio::task::spawn_blocking(move || published.join().unwrap())
        .await
        .unwrap();
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Blocked
    );
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        world.runtimes.status(opencode()).state,
        RuntimeState::Blocked
    );
}

#[tokio::test]
async fn spec_catalog_006_publish_raises_minimum() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    let ready = settle(&world).await;
    assert_eq!(ready.state, RuntimeState::Ready);
    let before = world.catalog.current().id();
    publish_rules(&world.catalog, |band| {
        band["minCliVersion"] = serde_json::json!("1.18.32");
        band["maxTestedCliVersion"] = serde_json::json!("1.18.32");
    });
    assert!(world.catalog.current().id() > before);
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Outdated
    );
    let outdated = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let status = world.runtimes.status(opencode());
            if status.state == RuntimeState::Outdated {
                break status;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert!(outdated.generation > ready.generation);
    assert_eq!(outdated.required.as_deref(), Some("1.18.32"));
}

#[tokio::test]
async fn spec_hostrt_012_pinned_missing() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    *world.pins.0.lock().unwrap() = Some(abs("/pinned/opencode"));
    world.runtimes.after_pin_change(opencode());
    let status = settle(&world).await;
    assert_eq!(status.state, RuntimeState::Invalid);
    assert_eq!(status.invalid_reason, Some(InvalidReason::PinnedMissing));
    assert!(status.pinned);
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Invalid
    );
}

fn with_quokka() -> (Catalog, nessa_catalog::application::CatalogMembers) {
    use nessa_catalog::application::{CatalogInputs, CatalogSources};
    let rules: serde_json::Value =
        serde_json::from_str(include_str!("../../../../catalog/runtimes.json")).unwrap();
    let mut quokka = rules["agents"]["opencode"].clone();
    quokka["detection"]["names"] = serde_json::json!(["quokka"]);
    quokka["detection"]["fallbackPaths"] = serde_json::json!({ "macos": [], "linux": [] });
    quokka["detection"]["versionArguments"] = serde_json::json!(["--version"]);
    quokka["bands"] = serde_json::json!([{
        "adapter": "direct",
        "minCliVersion": "0.0.1",
        "maxTestedCliVersion": "99.0.0",
        "enforceMaxTested": false,
        "blockedCliVersions": []
    }]);
    let layer = serde_json::json!({
        "agents": [{
            "name": "quokka", "kind": "standard-acp", "displayName": "Quokka",
            "program": "quokka", "arguments": ["acp"], "harness": "Quokka ACP",
            "catalogProvider": "quokka", "defaultModel": "quokka-one",
            "signIn": { "terminal": "quokka sign-in" }, "offeredAtSetup": false, "mark": null
        }],
        "models": [{
            "provider": "quokka", "modelId": "quokka-one", "displayName": "Quokka One",
            "input": { "text": true, "image": false, "audio": false },
            "output": { "text": true, "image": false, "audio": false },
            "toolUse": true, "reasoning": null, "fastMode": false,
            "maxContextWindowTokens": 400000, "maxOutputTokens": 32000,
            "knowledgeCutoff": "2026-01", "documentationUrl": "https://example.invalid/q"
        }],
        "runtimes": { "quokka": quokka }
    });
    let inputs = nessa_catalog::infrastructure::CompiledBaseline::load().unwrap();
    let mut sources = CatalogSources {
        layer: Some(serde_json::to_vec(&layer).unwrap()),
        ..Default::default()
    };
    let offered = inputs.members_with(None, &sources).unwrap();
    let facts = offered
        .agents()
        .described(AgentId::parse("quokka").unwrap())
        .and_then(|entry| entry.standard())
        .unwrap()
        .clone();
    let catalog = Catalog::start(
        CatalogRevision::new(1).unwrap(),
        CatalogSource::Baseline,
        offered,
        nessa_catalog::domain::OverrideState::None,
    );
    sources
        .enablements
        .insert(facts.entry().name, facts.enabling());
    (catalog, inputs.members_with(None, &sources).unwrap())
}

#[tokio::test]
async fn spec_agent_037_a_hot_enabled_catalog_agent_is_found_and_never_runs_a_pin() {
    let quokka = AgentId::parse("quokka").unwrap();
    let (catalog, enabled) = with_quokka();
    let world = world_on(catalog, login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/quokka", 1, IN_BAND);
    world.probe.install("/pinned/quokka", 2, IN_BAND);
    assert!(world
        .runtimes
        .statuses()
        .iter()
        .all(|status| status.agent != quokka));
    world
        .catalog
        .publish(
            world.catalog.current().id().next(),
            CatalogRevision::new(1).unwrap(),
            CatalogSource::Baseline,
            enabled,
            nessa_catalog::domain::OverrideState::None,
        )
        .unwrap();
    let settled = || async {
        tokio::time::timeout(
            Duration::from_secs(5),
            settled_status(&world.runtimes, quokka),
        )
        .await
        .unwrap()
    };
    let login = abs("/login/quokka");
    assert_eq!(settled().await.path.as_deref(), login.to_str());
    assert!(world
        .runtimes
        .admit(quokka, &world.catalog.admission())
        .is_ok());
    *world.pins.0.lock().unwrap() = Some(abs("/pinned/quokka"));
    world.runtimes.after_pin_change(quokka);
    let status = settled().await;
    assert!(status.pinned);
    assert_eq!(
        world
            .runtimes
            .admit(quokka, &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Invalid
    );
}

#[tokio::test]
async fn spec_hostrt_003_pin_changed_before_spawn() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    world.probe.install("/pinned/opencode", 2, IN_BAND);
    settle(&world).await;
    *world.pins.0.lock().unwrap() = Some(abs("/pinned/opencode"));
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Changed
    );
    let status = settle(&world).await;
    assert_eq!(
        status.path.as_deref(),
        Some(abs_str("/pinned/opencode").as_str())
    );
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap()
            .executable,
        abs("/pinned/opencode")
    );
}

#[tokio::test]
async fn an_older_copy_first_on_the_path_is_shadowed_by_a_newer_one_and_never_admitted() {
    let world = world(login(&[Path::new("/login")]), &["/process"]);
    world.probe.install("/login/opencode", 1, "1.0.0");
    world.probe.install("/process/opencode", 2, IN_BAND);
    let status = settle(&world).await;
    assert_eq!(status.state, RuntimeState::Shadowed);
    assert_eq!(
        status.newer_path.as_deref(),
        Some(abs_str("/process/opencode").as_str())
    );
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Shadowed
    );
}

#[tokio::test]
async fn spec_hostrt_005_recheck_settles() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    settle(&world).await;
    world.probe.remove("/login/opencode");
    world.runtimes.recheck(None).unwrap();
    assert_eq!(settle(&world).await.state, RuntimeState::Missing);
    assert_eq!(*world.environment.recaptures.lock().unwrap(), 1);
}

#[tokio::test]
async fn a_program_is_asked_for_its_version_once_per_identity_until_a_recheck() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    settle(&world).await;
    world.environment.land(login(&[Path::new("/login")]));
    settle(&world).await;
    let asked = |world: &World| {
        world
            .probe
            .asked
            .lock()
            .unwrap()
            .iter()
            .filter(|path| path.ends_with("opencode"))
            .count()
    };
    assert_eq!(asked(&world), 1);
    world.runtimes.recheck(Some(opencode())).unwrap();
    settle(&world).await;
    assert_eq!(asked(&world), 2);
}

#[tokio::test]
async fn spec_hostrt_002_generation_per_agent() {
    let world = world(login(&[Path::new("/login")]), &[]);
    let agents: HashSet<_> = world
        .runtimes
        .statuses()
        .iter()
        .map(|status| status.agent)
        .collect();
    assert_eq!(agents.len(), nessa_types::agents::vendors::ids().count());
    let first = settle(&world).await.generation;
    let next = world.runtimes.after_pin_change(opencode());
    assert!(next > first);
    assert_eq!(world.runtimes.status(opencode()).generation, next);
}

#[tokio::test]
async fn spec_hostrt_005_unanswered_version_asked_again() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    world
        .probe
        .silent
        .lock()
        .unwrap()
        .insert(abs("/login/opencode"));
    assert_eq!(settle(&world).await.state, RuntimeState::Invalid);
    world.probe.silent.lock().unwrap().clear();
    world.environment.land(login(&[Path::new("/login")]));
    tokio::time::timeout(Duration::from_secs(5), async {
        while settle(&world).await.state != RuntimeState::Ready {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn the_version_question_searches_the_folder_the_program_was_found_in_first() {
    let world = world(login(&[Path::new("/login")]), &["/process"]);
    world.probe.install("/process/opencode", 1, IN_BAND);
    settle(&world).await;
    let asked = world.probe.search_paths.lock().unwrap().clone();
    assert_eq!(
        asked.last().unwrap(),
        &[abs("/process"), abs("/login"), abs("/process")]
    );
}

#[tokio::test]
async fn spec_hostrt_024_publish_with_new_detection_reprobes() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode-next", 1, IN_BAND);
    assert_eq!(settle(&world).await.state, RuntimeState::Missing);
    let mut rules: serde_json::Value =
        serde_json::from_str(include_str!("../../../../catalog/runtimes.json")).unwrap();
    rules["agents"]["opencode"]["detection"]["names"] = serde_json::json!(["opencode-next"]);
    world
        .catalog
        .publish(
            world.catalog.current().id().next(),
            CatalogRevision::new(2).unwrap(),
            CatalogSource::Baseline,
            world.catalog.current().members().with_runtimes(
                parse_runtime_rules(
                    &serde_json::to_vec(&rules).unwrap(),
                    &nessa_types::agents::AgentRegistry::compiled(),
                )
                .unwrap(),
            ),
            nessa_catalog::domain::OverrideState::None,
        )
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while settle(&world).await.state != RuntimeState::Ready {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn spec_hostrt_020_admission_verifies_the_probed_version() {
    use nessa_agent_ports::agent_execution::providers::{ReportedVersion, VersionFit};
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    world.probe.install("/login/kiro-cli", 2, "kiro-cli 3.8.1");
    settle(&world).await;
    tokio::time::timeout(
        Duration::from_secs(5),
        settled_status(&world.runtimes, AgentId::KIRO),
    )
    .await
    .unwrap();
    let admission = world.catalog.admission();
    let opencode = world
        .runtimes
        .admit(opencode(), &admission)
        .unwrap()
        .version;
    assert_eq!(opencode.agent, AgentId::OPENCODE);
    assert_eq!(opencode.version.to_string(), IN_BAND);
    assert_eq!(
        Some(&opencode.band),
        admission
            .snapshot()
            .runtimes()
            .agent(AgentId::OPENCODE)
            .and_then(|rules| rules.band(&BandAdapter::Direct))
    );
    assert_eq!(opencode.check(Some(IN_BAND)), Ok(VersionFit::Tested));
    assert_eq!(
        opencode.check(Some("1.18.32")),
        Err(RuntimeRefusal::Changed)
    );
    let kiro = world
        .runtimes
        .admit(AgentId::KIRO, &admission)
        .unwrap()
        .version;
    assert_eq!(
        kiro.check(Some("3.8.1")),
        Ok(VersionFit::AboveTested {
            agent: "kiro".into(),
            version: "3.8.1".into(),
            max_tested: "3.8.0".into(),
        })
    );
}

fn login_with_credentials(folder: &Path, credentials: &[&str]) -> CaptureState {
    CaptureState::Ready(Arc::new(CapturedEnvironment::new(
        vec![abs_path(folder)],
        BTreeMap::new(),
        BTreeMap::new(),
        credentials.iter().map(|name| (*name).to_owned()).collect(),
    )))
}

#[tokio::test]
async fn spec_hostrt_030_a_status_carries_the_notes_of_the_capture_it_was_resolved_from() {
    let world = world(
        login_with_credentials(Path::new("/login"), &["SECRET_KEY"]),
        &[],
    );
    world.probe.install("/login/opencode", 1, IN_BAND);
    world.runtimes.recheck(None).unwrap();
    let noted = settle(&world).await;
    assert_eq!(noted.state, RuntimeState::Ready);
    assert_eq!(
        noted.notes,
        [RuntimeNote {
            kind: RuntimeNoteKind::CredentialsInShell,
            names: vec!["SECRET_KEY".to_owned()],
        }]
    );
    assert!(world
        .runtimes
        .admit(opencode(), &world.catalog.admission())
        .is_ok());
    world.environment.land(login(&[Path::new("/login")]));
    let cleared = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let status = settle(&world).await;
            if status.generation > noted.generation {
                return status;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(cleared.notes.is_empty());
}

#[tokio::test]
async fn spec_hostrt_027_a_settings_note_is_read_again_on_check_again() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/login/opencode", 1, IN_BAND);
    world.runtimes.recheck(None).unwrap();
    let before = settle(&world).await;
    assert!(before.notes.is_empty());
    *world.notes.model.lock().unwrap() = true;
    world.runtimes.recheck(Some(opencode())).unwrap();
    let after = settle(&world).await;
    assert!(after.generation > before.generation);
    assert_eq!(
        after.notes.iter().map(|note| note.kind).collect::<Vec<_>>(),
        [RuntimeNoteKind::ModelInSettings]
    );
    assert_eq!(after.state, RuntimeState::Ready);
}

#[tokio::test]
async fn spec_hostrt_042_multiplexer_answers_by_name() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/tools/launcher", 4, IN_BAND);
    world
        .probe
        .by_name_only
        .lock()
        .unwrap()
        .insert(abs("/tools/launcher"));
    world.probe.link("/login/opencode", "/tools/launcher");
    world.runtimes.recheck(None).unwrap();
    let status = settle(&world).await;
    assert_eq!(status.state, RuntimeState::Ready);
    assert_eq!(
        status.path.as_deref(),
        Some(abs_str("/login/opencode").as_str())
    );
    let launcher = abs("/tools/launcher");
    assert!(world
        .probe
        .asked
        .lock()
        .unwrap()
        .iter()
        .all(|asked| asked != launcher.as_path()));
    let admitted = world
        .runtimes
        .admit(opencode(), &world.catalog.admission())
        .unwrap();
    assert_eq!(admitted.program, abs("/login/opencode"));
    assert_eq!(admitted.executable, launcher);
}

#[tokio::test]
async fn spec_hostrt_042_link_moved_before_spawn() {
    let world = world(login(&[Path::new("/login")]), &[]);
    world.probe.install("/tools/a", 4, IN_BAND);
    world.probe.install("/tools/b", 5, "0.1.0");
    world.probe.link("/login/opencode", "/tools/a");
    world.runtimes.recheck(None).unwrap();
    let before = settle(&world).await;
    assert_eq!(before.state, RuntimeState::Ready);
    world.probe.link("/login/opencode", "/tools/b");
    assert_eq!(
        world
            .runtimes
            .admit(opencode(), &world.catalog.admission())
            .unwrap_err(),
        RuntimeRefusal::Changed
    );
    let after = settle(&world).await;
    assert!(after.generation > before.generation);
    assert_ne!(after.state, RuntimeState::Ready);
    assert!(world
        .runtimes
        .admit(opencode(), &world.catalog.admission())
        .is_err());
}

#[tokio::test]
async fn spec_hostrt_042_link_moved_while_asked() {
    let world = world(login(&[Path::new("/login")]), &[]);
    settle(&world).await;
    world.probe.asked.lock().unwrap().clear();
    world.probe.install("/tools/a", 4, IN_BAND);
    world.probe.install("/tools/b", 5, "0.1.0");
    world.probe.link("/login/opencode", "/tools/a");
    *world.probe.move_on_ask.lock().unwrap() = Some((abs("/login/opencode"), abs("/tools/b")));
    world.runtimes.recheck(None).unwrap();
    let status = settle(&world).await;
    assert_ne!(status.state, RuntimeState::Ready);
    assert_eq!(world.probe.asked.lock().unwrap().len(), 2);
    world.probe.link("/login/opencode", "/tools/a");
    world.runtimes.after_pin_change(opencode());
    let back = settle(&world).await;
    assert_eq!(back.state, RuntimeState::Ready);
    assert_eq!(world.probe.asked.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn spec_hostrt_041_fallback_past_long_path() {
    let folders: Vec<PathBuf> = (0..24)
        .map(|n| PathBuf::from(format!("/path{n}")))
        .collect();
    let borrowed: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
    let world = world_capped(baseline().unwrap(), login(&borrowed), &["/process"], 4);
    world
        .probe
        .install("/home/person/.opencode/bin/opencode", 1, IN_BAND);
    world.runtimes.recheck(None).unwrap();
    let status = settle(&world).await;
    assert_eq!(status.state, RuntimeState::Ready);
    let expected = abs("/home/person/.opencode/bin/opencode");
    assert_eq!(status.path.as_deref(), expected.to_str());
    let asked = world.probe.asked.lock().unwrap().clone();
    assert!(!asked.is_empty());
    assert!(asked.iter().all(|path| path == expected.as_path()));
}

fn update_of(world: &World) -> Option<RuntimeUpdateState> {
    world.runtimes.status(opencode()).update
}

async fn found(world: &World, version: &str) -> AgentRuntimeStatus {
    world.probe.install("/login/opencode", 1, version);
    world.runtimes.recheck(None).unwrap();
    settle(world).await
}

#[tokio::test]
async fn spec_runupd_023_only_a_settled_program_with_a_supported_target_can_be_updated() {
    let world = world(login(&[Path::new("/login")]), &[]);
    assert!(matches!(
        world.runtimes.begin_update(opencode()),
        UpdateStart::Nothing
    ));
    let old = found(&world, "1.0.0").await;
    assert_eq!(old.state, RuntimeState::Outdated);
    assert_eq!(old.update, Some(RuntimeUpdateState::Possible));
    assert_eq!(
        old.update_command.as_deref(),
        Some("opencode upgrade 1.18.31")
    );
    for (version, state) in [
        (IN_BAND, RuntimeState::Ready),
        ("99.0.0", RuntimeState::Blocked),
    ] {
        let status = found(&world, version).await;
        assert_eq!((status.state, status.update), (state, None), "{version}");
        assert_eq!(status.update_command, None, "{version}");
        assert!(matches!(
            world.runtimes.begin_update(opencode()),
            UpdateStart::Nothing
        ));
        assert_eq!(world.runtimes.status(opencode()), status);
    }
    found(&world, "1.0.0").await;
    world.probe.remove("/login/opencode");
    assert!(matches!(
        world.runtimes.begin_update(opencode()),
        UpdateStart::Nothing
    ));
    assert_eq!(settle(&world).await.state, RuntimeState::Missing);
}

#[tokio::test]
async fn spec_runupd_024_an_update_runs_from_its_start_until_it_is_finished() {
    let world = world(login(&[Path::new("/login")]), &["/process"]);
    let before = found(&world, "1.0.0").await;
    let UpdateStart::Started(update) = world.runtimes.begin_update(opencode()) else {
        panic!("not started");
    };
    assert_eq!(update.generation, before.generation + 1);
    assert_eq!(update.plan.program, abs("/login/opencode"));
    assert_eq!(update.plan.version.to_string(), "1.0.0");
    assert_eq!(update.plan.arguments, ["upgrade", IN_BAND]);
    assert_eq!(
        update.search_path,
        [abs("/login"), abs("/login"), abs("/process")]
    );
    assert!(matches!(
        world.runtimes.begin_update(opencode()),
        UpdateStart::Running(generation) if generation == update.generation
    ));
    assert_eq!(update_of(&world), Some(RuntimeUpdateState::Running));
    world.runtimes.recheck(None).unwrap();
    assert_eq!(update_of(&world), Some(RuntimeUpdateState::Running));
    settle(&world).await;
    publish_blocking(&world.catalog, "1.0.0");
    tokio::task::yield_now().await;
    assert_eq!(update_of(&world), Some(RuntimeUpdateState::Running));
    world.probe.install("/login/opencode", 1, IN_BAND);
    world.runtimes.updater_ended(opencode());
    assert_eq!(update_of(&world), Some(RuntimeUpdateState::Running));
    let after = settle(&world).await;
    assert_eq!(after.version.as_deref(), Some(IN_BAND));
    assert_eq!(after.update, Some(RuntimeUpdateState::Running));
    world.runtimes.finish_update(opencode(), None);
    let ended = world.runtimes.status(opencode());
    assert_eq!((ended.state, ended.update), (RuntimeState::Ready, None));
    assert!(ended.generation > after.generation);
}

#[tokio::test]
async fn spec_runupd_025_a_failed_update_stays_shown_until_the_next_look_or_update() {
    let world = world(login(&[Path::new("/login")]), &[]);
    found(&world, "1.0.0").await;
    let trouble = Some(UpdateTrouble::NotEnough);
    let trouble_of = || world.runtimes.status(opencode()).update_trouble;
    let fail = || {
        assert!(matches!(
            world.runtimes.begin_update(opencode()),
            UpdateStart::Started(_)
        ));
        world
            .runtimes
            .finish_update(opencode(), Some(UpdateTrouble::NotEnough));
        assert_eq!(trouble_of(), trouble);
    };
    fail();
    fail();
    world.runtimes.recheck(Some(opencode())).unwrap();
    let looked = settle(&world).await;
    assert_eq!(looked.update, Some(RuntimeUpdateState::Possible));
    assert_eq!(looked.update_trouble, None);
    assert!(matches!(
        world.runtimes.begin_update(opencode()),
        UpdateStart::Started(_)
    ));
    world.probe.remove("/login/opencode");
    world.runtimes.updater_ended(opencode());
    world
        .runtimes
        .finish_update(opencode(), Some(UpdateTrouble::NotEnough));
    let gone = settle(&world).await;
    assert_eq!((gone.state, gone.update), (RuntimeState::Missing, None));
    assert_eq!(gone.update_trouble, trouble);
}

#[tokio::test]
async fn spec_runupd_023_an_update_is_wanted_only_while_its_program_and_target_stay() {
    let world = world(login(&[Path::new("/login")]), &[]);
    found(&world, "1.0.0").await;
    let UpdateStart::Started(update) = world.runtimes.begin_update(opencode()) else {
        panic!("not started");
    };
    assert!(world.runtimes.still_wanted(&update));
    let other = RuntimeUpdate {
        plan: UpdatePlan {
            arguments: vec!["upgrade".into(), "1.0.1".into()],
            ..update.plan.clone()
        },
        ..(*update).clone()
    };
    assert!(!world.runtimes.still_wanted(&other));
    world.probe.install("/login/opencode", 2, "1.0.0");
    assert!(!world.runtimes.still_wanted(&update));
    world.runtimes.recheck(None).unwrap();
    assert_eq!(settle(&world).await.version.as_deref(), Some("1.0.0"));
    assert!(!world.runtimes.still_wanted(&update));
    found(&world, "1.0.0").await;
    assert!(world.runtimes.still_wanted(&update));
    found(&world, "1.0.1").await;
    assert!(!world.runtimes.still_wanted(&update));
}

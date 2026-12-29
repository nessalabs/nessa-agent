use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;

use nessa_catalog::application::CatalogAdmission;
use nessa_gateway_machines::agents::application::{
    AdmittedRuntime, CandidateRefusal, HostRuntimes, LaunchSourceAudit, LaunchSourceAuditFailed,
    LaunchSourceChange, LaunchSourceEvidence, LaunchSourcePhase, LaunchSourceRestart,
    LaunchSourceRestartPhase, RequestedUpdate, RuntimeCommandRefusal, RuntimeUpdate,
    RuntimeUpdater, SharedHostRuntimes, UpdateAudit, UpdateAuditFailed, UpdateCommands,
    UpdateOutcome, UpdaterRun, RECHECKS_PER_WINDOW,
};
use nessa_types::agents::runtimes::{
    AgentRuntimeStatus, InvalidReason, RuntimeRefusal, RuntimeState,
};

use tokio::sync::watch;

use super::*;

#[derive(Default)]
struct Audit {
    records: Mutex<Vec<LaunchSourceEvidence>>,
    failing: Mutex<Option<LaunchSourcePhase>>,
}

impl LaunchSourceAudit for Audit {
    fn requested(
        &self,
        change: &LaunchSourceChange,
    ) -> Result<Option<LaunchSourceEvidence>, LaunchSourceAuditFailed> {
        Ok(self
            .records
            .lock()
            .unwrap()
            .iter()
            .find(|record| {
                record.phase == LaunchSourcePhase::Requested
                    && record.change.request_id == change.request_id
                    && record.change.agent == change.agent
            })
            .cloned())
    }

    fn finished(&self, change: &LaunchSourceChange) -> Result<bool, LaunchSourceAuditFailed> {
        Ok(self.records.lock().unwrap().iter().any(|record| {
            record.phase == LaunchSourcePhase::Outcome
                && record.change.request_id == change.request_id
                && record.change.agent == change.agent
        }))
    }

    fn record(&self, evidence: &LaunchSourceEvidence) -> Result<(), LaunchSourceAuditFailed> {
        if *self.failing.lock().unwrap() == Some(evidence.phase) {
            return Err(LaunchSourceAuditFailed);
        }
        self.records.lock().unwrap().push(evidence.clone());
        Ok(())
    }

    fn record_restart(
        &self,
        _: &LaunchSourceRestart,
        _: LaunchSourceRestartPhase,
    ) -> Result<(), LaunchSourceAuditFailed> {
        Ok(())
    }
}

struct Runtimes {
    managed: bool,
    invalid: Mutex<Option<InvalidReason>>,
    unavailable: bool,
    generation: AtomicU64,
    rechecks: AtomicUsize,
    admissions: AtomicUsize,
    validated: Mutex<Vec<PathBuf>>,
    pins_seen: Mutex<Vec<Option<String>>>,
    sources: OnceLock<Arc<LaunchSourcePreferences>>,
    changes: watch::Sender<()>,
}

impl Runtimes {
    fn new(managed: bool, invalid: Option<InvalidReason>) -> Arc<Self> {
        Arc::new(Self {
            managed,
            invalid: Mutex::new(invalid),
            unavailable: false,
            generation: AtomicU64::new(1),
            rechecks: AtomicUsize::new(0),
            admissions: AtomicUsize::new(0),
            validated: Mutex::new(Vec::new()),
            pins_seen: Mutex::new(Vec::new()),
            sources: OnceLock::new(),
            changes: watch::channel(()).0,
        })
    }

    fn bump(&self) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.changes.send_replace(());
        generation
    }
}

impl HostRuntimes for Runtimes {
    fn status(&self, agent: AgentId) -> AgentRuntimeStatus {
        let mut status =
            AgentRuntimeStatus::resolving(agent, self.generation.load(Ordering::SeqCst));
        if self.managed {
            status.state = RuntimeState::Managed;
        }
        if let Some(pin) = self.sources.get().and_then(|sources| {
            sources
                .selection()
                .pin(agent)
                .map(|pin| pin.as_str().to_owned())
        }) {
            status.pinned = true;
            status.path = Some(pin);
        }
        status
    }

    fn statuses(&self) -> Vec<AgentRuntimeStatus> {
        nessa_types::agents::vendors::ids()
            .map(|agent| self.status(agent))
            .collect()
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    fn recheck(
        &self,
        agent: Option<AgentId>,
    ) -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal> {
        self.rechecks.fetch_add(1, Ordering::SeqCst);
        if self.unavailable {
            return Err(RuntimeCommandRefusal::Unavailable);
        }
        let generation = self.bump();
        Ok(agent
            .map_or_else(
                || nessa_types::agents::vendors::ids().collect(),
                |agent| vec![agent],
            )
            .into_iter()
            .map(|agent| (agent, generation))
            .collect())
    }

    fn validate_candidate(&self, _: AgentId, path: &Path) -> Result<(), CandidateRefusal> {
        self.validated.lock().unwrap().push(path.to_owned());
        if self.unavailable {
            return Err(CandidateRefusal::Unavailable);
        }
        if let Some(reason) = *self.invalid.lock().unwrap() {
            return Err(CandidateRefusal::Invalid(reason));
        }
        Ok(())
    }

    fn after_pin_change(&self, agent: AgentId) -> u64 {
        self.pins_seen
            .lock()
            .unwrap()
            .push(self.sources.get().and_then(|sources| {
                sources
                    .selection()
                    .pin(agent)
                    .map(|pin| pin.as_str().to_owned())
            }));
        self.bump()
    }

    fn admit(&self, _: AgentId, _: &CatalogAdmission) -> Result<AdmittedRuntime, RuntimeRefusal> {
        self.admissions.fetch_add(1, Ordering::SeqCst);
        Err(RuntimeRefusal::Resolving)
    }
}

struct Setup {
    area: AgentProgramsArea,
    runtimes: Arc<Runtimes>,
    audit: Arc<Audit>,
    sources: Arc<LaunchSourcePreferences>,
    directory: tempfile::TempDir,
}

fn rate_limited(answer: Result<Value, Said>) -> u64 {
    let Err((Happened::Nothing, "rate_limited", Some(details))) = answer else {
        panic!("expected the wait: {answer:?}")
    };
    details["retryAfterMs"].as_u64().unwrap()
}

fn setup(runtimes: Arc<Runtimes>) -> Setup {
    let directory = tempfile::tempdir().unwrap();
    let audit = Arc::new(Audit::default());
    let sources =
        LaunchSourcePreferences::open(directory.path().join("agents"), &[], audit.clone()).unwrap();
    runtimes.sources.set(sources.clone()).ok().unwrap();
    let mut parts = parts();
    parts.shown.runtimes = SharedHostRuntimes(runtimes.clone());
    parts.shown.launch_sources = Some(sources.clone());
    parts.shown.listing = Some(Arc::new(catalog()));
    Setup {
        area: AgentProgramsArea::new(parts),
        runtimes,
        audit,
        sources,
        directory,
    }
}

async fn pin(setup: &Setup, path: Value, request_id: &str) -> Result<Value, Said> {
    call::<AgentsSetExecutablePath>(
        &setup.area,
        json!({ "agent": "claude", "path": path, "requestId": request_id }),
    )
    .await
}

#[tokio::test]
async fn spec_runupd_003_pin_recorded_before_answer() {
    let setup = setup(Runtimes::new(false, None));
    let answer = pin(&setup, json!("/usr/local/bin/claude"), "pin-1")
        .await
        .unwrap();
    assert_eq!(
        *setup.runtimes.validated.lock().unwrap(),
        vec![PathBuf::from("/usr/local/bin/claude")]
    );
    let stored = "/usr/local/bin/claude";
    assert_eq!(
        setup
            .sources
            .selection()
            .pin(AgentId::CLAUDE)
            .map(|pin| pin.as_str().to_owned()),
        Some(stored.to_owned())
    );
    assert_eq!(
        *setup.runtimes.pins_seen.lock().unwrap(),
        vec![Some(stored.to_owned())]
    );
    assert_eq!(answer["status"]["pinned"], true);
    assert_eq!(answer["status"]["path"], stored);
    assert_eq!(answer["status"]["generation"], 2);
    assert_eq!(answer["gatewayEpoch"].as_str().unwrap().len(), 32);
    let phases: Vec<_> = setup
        .audit
        .records
        .lock()
        .unwrap()
        .iter()
        .map(|record| (record.phase, record.change.principal_id.clone()))
        .collect();
    assert_eq!(phases.len(), 2);
    assert_eq!(phases[0].0, LaunchSourcePhase::Requested);
    assert_eq!(phases[1].0, LaunchSourcePhase::Outcome);

    assert_eq!(
        pin(&setup, json!("/opt/other"), "pin-1").await,
        nothing("request_reused")
    );
    assert_eq!(
        setup
            .sources
            .selection()
            .pin(AgentId::CLAUDE)
            .map(|pin| pin.as_str().to_owned()),
        Some(stored.to_owned())
    );

    let answer = pin(&setup, Value::Null, "pin-2").await.unwrap();
    assert_eq!(setup.sources.selection().pin(AgentId::CLAUDE), None);
    assert_eq!(answer["status"]["pinned"], false);
    assert_eq!(setup.runtimes.validated.lock().unwrap().len(), 1);
    assert_eq!(setup.runtimes.pins_seen.lock().unwrap().last(), Some(&None));
}

#[tokio::test]
async fn spec_runupd_003_invalid_pin_stores_nothing() {
    let setup = setup(Runtimes::new(false, Some(InvalidReason::UnsupportedShim)));
    let details = json!({ "reason": "unsupported_shim" });
    assert_eq!(
        pin(&setup, json!("/home/a/.shims/claude"), "pin-1").await,
        Err((Happened::Nothing, "agent_executable_invalid", Some(details)))
    );
    assert_eq!(setup.sources.selection().pin(AgentId::CLAUDE), None);
    assert!(setup.audit.records.lock().unwrap().is_empty());
    assert!(setup.runtimes.pins_seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_runupd_007_managed_refuses_commands() {
    let setup = setup(Runtimes::new(true, None));
    assert_eq!(
        pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await,
        nothing("agent_runtime_managed")
    );
    assert_eq!(
        pin(&setup, Value::Null, "pin-2").await,
        nothing("agent_runtime_managed")
    );
    for params in [
        json!({ "requestId": "r" }),
        json!({ "agent": "codex", "requestId": "r" }),
    ] {
        assert_eq!(
            call::<AgentsCheckRuntimes>(&setup.area, params).await,
            nothing("agent_runtime_managed")
        );
    }
    assert!(setup.runtimes.validated.lock().unwrap().is_empty());
    assert_eq!(setup.runtimes.rechecks.load(Ordering::SeqCst), 0);
    assert!(setup.audit.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_runupd_009_a_burst_past_the_budget_is_rate_limited_and_starts_nothing() {
    let setup = setup(Runtimes::new(false, None));
    for attempt in 0..RECHECKS_PER_WINDOW {
        let answer = call::<AgentsCheckRuntimes>(
            &setup.area,
            json!({ "agent": "claude", "requestId": format!("r{attempt}") }),
        )
        .await
        .unwrap();
        assert_eq!(
            answer["generations"],
            json!([{ "agent": "claude", "generation": attempt as u64 + 2 }])
        );
    }
    let wait = rate_limited(
        call::<AgentsCheckRuntimes>(&setup.area, json!({ "requestId": "r-late" })).await,
    );
    assert!(wait > 0 && wait <= 60_000, "{wait}");
    assert_eq!(
        setup.runtimes.rechecks.load(Ordering::SeqCst),
        RECHECKS_PER_WINDOW
    );
}

#[tokio::test]
async fn spec_runupd_002_the_catalog_carries_the_published_statuses() {
    let setup = setup(Runtimes::new(false, None));
    let mut wake = setup.runtimes.changes();
    wake.mark_unchanged();
    pin(&setup, json!("/usr/local/bin/claude"), "pin-1")
        .await
        .unwrap();
    assert!(wake.has_changed().unwrap());
    let listed = call::<AgentsList>(&setup.area, json!({})).await.unwrap();
    let status = call::<AgentsListRuntimes>(&setup.area, json!({}))
        .await
        .unwrap();
    assert_eq!(listed["runtimes"], status["items"]);
    assert_eq!(listed["runtimes"][0]["pinned"], true);
    assert_eq!(listed["runtimes"][0]["generation"], 2);
}

#[tokio::test]
async fn spec_runupd_002_status_starts_no_runtime_check() {
    let setup = setup(Runtimes::new(false, None));
    for _ in 0..3 {
        let status = call::<AgentsListRuntimes>(&setup.area, json!({}))
            .await
            .unwrap();
        assert_eq!(status["items"][0]["generation"], 1);
        let listed = call::<AgentsList>(&setup.area, json!({})).await.unwrap();
        assert_eq!(listed["runtimes"][0]["generation"], 1, "{listed}");
    }
    assert_eq!(setup.runtimes.admissions.load(Ordering::SeqCst), 0);
    assert_eq!(setup.runtimes.rechecks.load(Ordering::SeqCst), 0);
    assert!(setup.runtimes.validated.lock().unwrap().is_empty());
    assert!(setup.runtimes.pins_seen.lock().unwrap().is_empty());
    assert_eq!(setup.runtimes.generation.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn spec_runupd_003_a_retry_of_a_stored_pin_answers_again_without_validating() {
    let setup = setup(Runtimes::new(false, None));
    let first = pin(&setup, json!("/usr/local/bin/claude"), "pin-1")
        .await
        .unwrap();
    *setup.runtimes.invalid.lock().unwrap() = Some(InvalidReason::PinnedMissing);
    let again = pin(&setup, json!("/usr/local/bin/claude"), "pin-1")
        .await
        .unwrap();
    assert_eq!(again["status"]["path"], first["status"]["path"]);
    assert_eq!(setup.runtimes.validated.lock().unwrap().len(), 1);
    assert_eq!(
        pin(&setup, json!("/canonical/usr/local/bin/claude"), "pin-1").await,
        nothing("request_reused")
    );
}

#[tokio::test]
async fn spec_runupd_009_a_retried_recheck_answers_its_first_generations_and_spends_nothing() {
    let setup = setup(Runtimes::new(false, None));
    let ask = |agent: Option<&str>, id: &str| {
        let mut params = json!({ "requestId": id });
        if let Some(agent) = agent {
            params["agent"] = json!(agent);
        }
        call::<AgentsCheckRuntimes>(&setup.area, params)
    };
    let first = ask(Some("claude"), "r1").await.unwrap();
    for _ in 0..RECHECKS_PER_WINDOW {
        let again = ask(Some("claude"), "r1").await.unwrap();
        assert_eq!(again["generations"], first["generations"]);
    }
    assert_eq!(setup.runtimes.rechecks.load(Ordering::SeqCst), 1);
    assert_eq!(ask(None, "r1").await, nothing("request_reused"));
    for attempt in 1..RECHECKS_PER_WINDOW {
        ask(None, &format!("next-{attempt}")).await.unwrap();
    }
    rate_limited(ask(None, "late").await);
}

#[tokio::test]
async fn spec_runupd_009_a_recheck_the_resolver_cannot_start_still_counts() {
    let runtimes = Arc::new(Runtimes {
        unavailable: true,
        ..Arc::into_inner(Runtimes::new(false, None)).unwrap()
    });
    let setup = setup(runtimes);
    for attempt in 0..=RECHECKS_PER_WINDOW {
        let answer =
            call::<AgentsCheckRuntimes>(&setup.area, json!({ "requestId": format!("r{attempt}") }))
                .await;
        if attempt < RECHECKS_PER_WINDOW {
            assert_eq!(answer, unknown("unavailable"));
        } else {
            rate_limited(answer);
        }
    }
}

#[tokio::test]
async fn spec_runupd_007_a_managed_gateway_without_launch_sources_still_says_managed() {
    let mut parts = parts();
    parts.shown.runtimes = SharedHostRuntimes(Runtimes::new(true, None));
    let params = json!({ "agent": "claude", "path": null, "requestId": "pin" });
    assert_eq!(
        call::<AgentsSetExecutablePath>(&AgentProgramsArea::new(parts), params).await,
        nothing("agent_runtime_managed")
    );
}

#[tokio::test]
async fn spec_runupd_004_a_pin_whose_records_fail_still_announces_what_is_stored() {
    let setup = setup(Runtimes::new(false, None));
    *setup.audit.failing.lock().unwrap() = Some(LaunchSourcePhase::Requested);
    assert_eq!(
        pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await,
        unknown("agent_runtime_audit_failed")
    );
    assert_eq!(setup.sources.selection().pin(AgentId::CLAUDE), None);
    assert_eq!(*setup.runtimes.pins_seen.lock().unwrap(), vec![None]);

    *setup.audit.failing.lock().unwrap() = Some(LaunchSourcePhase::Outcome);
    assert_eq!(
        pin(&setup, json!("/usr/local/bin/claude"), "pin-2").await,
        unknown("agent_runtime_audit_failed")
    );
    let stored = "/usr/local/bin/claude".to_owned();
    assert_eq!(
        setup
            .sources
            .selection()
            .pin(AgentId::CLAUDE)
            .map(|pin| pin.as_str().to_owned()),
        Some(stored.clone())
    );
    assert_eq!(
        *setup.runtimes.pins_seen.lock().unwrap(),
        vec![None, Some(stored)]
    );
}

#[tokio::test]
async fn spec_runupd_003_path_refused_before_check() {
    let setup = setup(Runtimes::new(false, None));
    let asked = format!("/{}", "a".repeat(4096));
    assert_eq!(
        pin(&setup, json!(asked), "pin-1").await,
        nothing("invalid_request")
    );
    assert_eq!(setup.sources.selection().pin(AgentId::CLAUDE), None);
    assert!(setup.runtimes.validated.lock().unwrap().is_empty());
    assert!(setup.runtimes.pins_seen.lock().unwrap().is_empty());

    assert_eq!(
        pin(&setup, json!("usr/local/bin/claude"), "pin-3").await,
        nothing("invalid_request")
    );

    assert_eq!(
        pin(&setup, json!("/opt/a\tb/claude"), "pin-2").await,
        nothing("invalid_request")
    );
}

#[tokio::test]
async fn spec_runupd_003_retry_after_other_agent() {
    let setup = setup(Runtimes::new(false, None));
    *setup.audit.failing.lock().unwrap() = Some(LaunchSourcePhase::Outcome);
    let first = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert_eq!(first, unknown("agent_runtime_audit_failed"));
    *setup.audit.failing.lock().unwrap() = None;
    call::<AgentsSetLaunchSource>(
        &setup.area,
        json!({ "agent": "codex", "source": "mock", "requestId": "source-1" }),
    )
    .await
    .unwrap();
    let answer = pin(&setup, json!("/usr/local/bin/claude"), "pin-1")
        .await
        .unwrap();
    assert_eq!(answer["status"]["path"], "/usr/local/bin/claude");
}

#[tokio::test]
async fn a_pin_that_can_not_be_checked_or_stored_says_whether_it_may_be_in_effect() {
    let mut runtimes = Arc::into_inner(Runtimes::new(false, None)).unwrap();
    runtimes.unavailable = true;
    let unchecked = setup(Arc::new(runtimes));
    let path = json!("/usr/local/bin/claude");
    assert_eq!(
        pin(&unchecked, path.clone(), "pin-1").await,
        nothing("unavailable")
    );
    assert!(unchecked.audit.records.lock().unwrap().is_empty());
    let unstored = setup(Runtimes::new(false, None));
    std::fs::remove_dir_all(unstored.directory.path()).unwrap();
    assert_eq!(
        pin(&unstored, path, "pin-1").await,
        unknown("agent_runtime_storage_failed")
    );
}

#[tokio::test]
async fn a_launch_source_that_can_not_be_stored_or_reuses_a_request_says_so() {
    let setup = setup(Runtimes::new(false, None));
    let choose = |source: &str, request_id: &str| {
        let params = json!({ "agent": "codex", "source": source, "requestId": request_id });
        call::<AgentsSetLaunchSource>(&setup.area, params)
    };
    choose("mock", "r1").await.unwrap();
    assert_eq!(choose("default", "r1").await, nothing("request_reused"));
    std::fs::remove_dir_all(setup.directory.path()).unwrap();
    assert_eq!(
        choose("default", "r2").await,
        unknown("agent_runtime_storage_failed")
    );
}

struct NeverRuns;

impl RuntimeUpdater for NeverRuns {
    fn run(&self, _: &RuntimeUpdate) -> UpdaterRun {
        panic!("nothing was started")
    }
}

impl UpdateAudit for NeverRuns {
    fn requested(&self, _: &RequestedUpdate) -> Result<(), UpdateAuditFailed> {
        panic!("nothing was started")
    }

    fn finished(&self, _: &RequestedUpdate, _: &UpdateOutcome) -> Result<(), UpdateAuditFailed> {
        panic!("nothing was started")
    }
}

fn updating(runtimes: Arc<Runtimes>) -> AgentProgramsArea {
    AgentProgramsArea::new(AgentProgramsParts {
        shown: ShownAgents {
            runtimes: SharedHostRuntimes(runtimes),
            ..Default::default()
        },
        updates: Some(Arc::new(UpdateCommands::new(
            Arc::new(NeverRuns),
            Arc::new(NeverRuns),
        ))),
        ..parts()
    })
}

#[tokio::test]
async fn spec_runupd_024_agents_with_nothing_to_update_are_left_out_of_the_answer() {
    let area = updating(Runtimes::new(false, None));
    let answer = call::<AgentsUpdateRuntimes>(&area, json!({ "requestId": "all" }))
        .await
        .unwrap();
    assert_eq!(answer["generations"], json!([]));
    assert_eq!(
        call::<AgentsUpdateRuntimes>(&area, json!({ "agent": "codex", "requestId": "all" })).await,
        nothing("request_reused")
    );
}

#[tokio::test]
async fn spec_runupd_007_an_update_is_refused_where_programs_are_not_this_gateways() {
    for (area, code) in [
        (updating(Runtimes::new(true, None)), "agent_runtime_managed"),
        (AgentProgramsArea::new(parts()), "not_supported"),
    ] {
        assert_eq!(
            call::<AgentsUpdateRuntimes>(&area, json!({ "requestId": "all" })).await,
            nothing(code)
        );
    }
}

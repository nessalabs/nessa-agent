use super::*;
use nessa_gateway_machines::agents::application::{
    AdmittedRuntime, CandidateRefusal, HostRuntimes,
    LaunchSourceAudit, LaunchSourceAuditFailed, LaunchSourceChange, LaunchSourceEvidence,
    LaunchSourcePhase, LaunchSourceRestart, LaunchSourceRestartPhase,
    RuntimeCommandRefusal, RECHECKS_PER_WINDOW,
};
use nessa_gateway_machines::agents::infrastructure::LaunchSourcePreferences;
use nessa_catalog::application::CatalogAdmission;
use nessa_types::agents::runtimes::{AgentRuntimeStatus, InvalidReason, RuntimeRefusal, RuntimeState};
use nessa_types::agents::AgentId;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;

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
        nessa_types::agents::vendors::ids().map(|agent| self.status(agent)).collect()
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
            .map_or_else(|| nessa_types::agents::vendors::ids().collect(), |agent| vec![agent])
            .into_iter()
            .map(|agent| (agent, generation))
            .collect())
    }

    fn validate_candidate(
        &self,
        _: AgentId,
        path: &Path,
    ) -> Result<(), CandidateRefusal> {
        self.validated.lock().unwrap().push(path.to_owned());
        if let Some(reason) = *self.invalid.lock().unwrap() {
            return Err(CandidateRefusal::Invalid(reason));
        }
        Ok(())
    }

    fn after_pin_change(&self, agent: AgentId) -> u64 {
        self.pins_seen.lock().unwrap().push(
            self.sources
                .get()
                .and_then(|sources| sources.selection().pin(agent).map(|pin| pin.as_str().to_owned())),
        );
        self.bump()
    }

    fn admit(
        &self,
        _: AgentId,
        _: &CatalogAdmission,
    ) -> Result<AdmittedRuntime, RuntimeRefusal> {
        self.admissions.fetch_add(1, Ordering::SeqCst);
        Err(RuntimeRefusal::Resolving)
    }
}

struct Setup {
    state: ProductRouteState,
    session: AuthenticatedSession,
    runtimes: Arc<Runtimes>,
    audit: Arc<Audit>,
    sources: Arc<LaunchSourcePreferences>,
    _directory: tempfile::TempDir,
}

async fn setup(role: MembershipRole, runtimes: Arc<Runtimes>) -> Setup {
    let directory = tempfile::tempdir().unwrap();
    let audit = Arc::new(Audit::default());
    let sources =
        LaunchSourcePreferences::open(directory.path().join("agents"), &[], audit.clone()).unwrap();
    runtimes.sources.set(sources.clone()).ok().unwrap();
    let (state, authority) = fixture(role);
    *authority
        .snapshot
        .lock()
        .unwrap_or_else(|error| error.into_inner()) =
        snapshot_with(role, MembershipStatus::Active, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    let state = state
        .with_launch_sources(sources.clone())
        .with_host_runtimes(runtimes.clone());
    let session = authenticate(&state).await;
    Setup {
        state,
        session,
        runtimes,
        audit,
        sources,
        _directory: directory,
    }
}

async fn call(setup: &Setup, method: &str, params: Value) -> (bool, Value) {
    mcp_servers_call(&setup.state, &setup.session, method, params).await
}

async fn pin(setup: &Setup, path: Value, request_id: &str) -> (bool, Value) {
    call(
        setup,
        "agents.setExecutablePath",
        json!({ "agent": "claude", "path": path, "requestId": request_id }),
    )
    .await
}

#[tokio::test]
async fn spec_runupd_003_pin_recorded_before_answer() {
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    let (ok, answer) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(ok, "{answer}");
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

    let (ok, answer) = pin(&setup, json!("/opt/other"), "pin-1").await;
    assert!(!ok);
    assert_eq!(answer["code"], "request_reused");
    assert_eq!(
        setup
            .sources
            .selection()
            .pin(AgentId::CLAUDE)
            .map(|pin| pin.as_str().to_owned()),
        Some(stored.to_owned())
    );

    let (ok, answer) = pin(&setup, Value::Null, "pin-2").await;
    assert!(ok, "{answer}");
    assert_eq!(setup.sources.selection().pin(AgentId::CLAUDE), None);
    assert_eq!(answer["status"]["pinned"], false);
    assert_eq!(setup.runtimes.validated.lock().unwrap().len(), 1);
    assert_eq!(
        setup.runtimes.pins_seen.lock().unwrap().last(),
        Some(&None)
    );
}

#[tokio::test]
async fn spec_runupd_003_invalid_pin_stores_nothing() {
    let setup = setup(
        MembershipRole::Admin,
        Runtimes::new(false, Some(InvalidReason::UnsupportedShim)),
    )
    .await;
    let (ok, answer) = pin(&setup, json!("/home/a/.shims/claude"), "pin-1").await;
    assert!(!ok);
    assert_eq!(answer["code"], "agent_executable_invalid");
    assert_eq!(answer["details"]["reason"], "unsupported_shim");
    assert_eq!(setup.sources.selection().pin(AgentId::CLAUDE), None);
    assert!(setup.audit.records.lock().unwrap().is_empty());
    assert!(setup.runtimes.pins_seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_runupd_007_managed_refuses_commands() {
    let setup = setup(MembershipRole::Admin, Runtimes::new(true, None)).await;
    let (ok, answer) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(!ok);
    assert_eq!(answer["code"], "agent_runtime_managed");
    let (ok, answer) = pin(&setup, Value::Null, "pin-2").await;
    assert!(!ok);
    assert_eq!(answer["code"], "agent_runtime_managed");
    for params in [json!({ "requestId": "r" }), json!({ "agent": "codex", "requestId": "r" })] {
        let (ok, answer) = call(&setup, "agents.recheckRuntimes", params).await;
        assert!(!ok);
        assert_eq!(answer["code"], "agent_runtime_managed");
    }
    assert!(setup.runtimes.validated.lock().unwrap().is_empty());
    assert_eq!(setup.runtimes.rechecks.load(Ordering::SeqCst), 0);
    assert!(setup.audit.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_runupd_009_a_burst_past_the_budget_is_rate_limited_and_starts_nothing() {
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    for attempt in 0..RECHECKS_PER_WINDOW {
        let (ok, answer) = call(
            &setup,
            "agents.recheckRuntimes",
            json!({ "agent": "claude", "requestId": format!("r{attempt}") }),
        )
        .await;
        assert!(ok, "{answer}");
        assert_eq!(
            answer["generations"],
            json!([{ "agent": "claude", "generation": attempt as u64 + 2 }])
        );
    }
    let (ok, answer) = call(&setup, "agents.recheckRuntimes", json!({ "requestId": "r-late" })).await;
    assert!(!ok);
    assert_eq!(answer["code"], "rate_limited");
    let wait = answer["details"]["retryAfterMs"].as_u64().unwrap();
    assert!(wait > 0 && wait <= 60_000, "{wait}");
    assert_eq!(
        setup.runtimes.rechecks.load(Ordering::SeqCst),
        RECHECKS_PER_WINDOW
    );
}

#[tokio::test]
async fn spec_runupd_001_a_member_is_refused_before_anything_is_read_or_spent() {
    let setup = setup(MembershipRole::Member, Runtimes::new(false, None)).await;
    let (ok, answer) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(!ok);
    assert_eq!(answer["code"], "forbidden");
    let (ok, answer) = call(&setup, "agents.recheckRuntimes", json!({ "requestId": "r" })).await;
    assert!(!ok);
    assert_eq!(answer["code"], "forbidden");
    assert!(setup.runtimes.validated.lock().unwrap().is_empty());
    assert_eq!(setup.runtimes.rechecks.load(Ordering::SeqCst), 0);
    assert!(setup.audit.records.lock().unwrap().is_empty());
    let (ok, answer) = call(&setup, "agents.runtimeStatus", json!({})).await;
    assert!(ok, "{answer}");
}

#[tokio::test]
async fn spec_runupd_002_the_catalog_carries_the_published_statuses() {
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    let catalog = serde_json::from_value::<nessa_protocol::product::generated::AgentsListResult>(json!({
        "agents": [], "defaultAgent": "claude",
        "nativeHooks": { "claude": "off", "codex": "off" },
        "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"},
        "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef",
        "launchSources": [], "runtimes": []
    }))
    .unwrap();
    let state = setup.state.clone().with_agents_catalog(catalog);
    let mut wake = state.runtime_status_changes();
    wake.mark_unchanged();
    let (ok, _) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(ok);
    assert!(wake.has_changed().unwrap());
    let listed = state.agents_catalog_now().unwrap();
    let (_, status) = call(&setup, "agents.runtimeStatus", json!({})).await;
    assert_eq!(listed["runtimes"], status["agents"]);
    assert_eq!(listed["runtimes"][0]["pinned"], true);
    assert_eq!(listed["runtimes"][0]["generation"], 2);
}

#[tokio::test]
async fn spec_runupd_002_status_starts_no_runtime_check() {
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    let catalog = serde_json::from_value::<nessa_protocol::product::generated::AgentsListResult>(json!({
        "agents": [], "defaultAgent": "claude",
        "nativeHooks": { "claude": "off", "codex": "off" },
        "catalog": {"revision": 1, "source": "baseline", "overrideState": "none"},
        "snapshotId": 1, "gatewayEpoch": "0123456789abcdef0123456789abcdef",
        "launchSources": [], "runtimes": []
    }))
    .unwrap();
    let state = setup.state.clone().with_agents_catalog(catalog);
    for _ in 0..3 {
        let (ok, status) = call(&setup, "agents.runtimeStatus", json!({})).await;
        assert!(ok, "{status}");
        assert_eq!(status["agents"][0]["generation"], 1);
        let listed = state.agents_catalog_now().unwrap();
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
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    let (ok, first) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(ok, "{first}");
    *setup.runtimes.invalid.lock().unwrap() = Some(InvalidReason::PinnedMissing);
    let (ok, again) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(ok, "{again}");
    assert_eq!(again["status"]["path"], first["status"]["path"]);
    assert_eq!(setup.runtimes.validated.lock().unwrap().len(), 1);
    let (ok, answer) = pin(&setup, json!("/canonical/usr/local/bin/claude"), "pin-1").await;
    assert!(!ok);
    assert_eq!(answer["code"], "request_reused");
}

#[tokio::test]
async fn spec_runupd_009_a_retried_recheck_answers_its_first_generations_and_spends_nothing() {
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    let ask = |agent: Option<&str>, id: &str| {
        let mut params = json!({ "requestId": id });
        if let Some(agent) = agent {
            params["agent"] = json!(agent);
        }
        call(&setup, "agents.recheckRuntimes", params)
    };
    let (ok, first) = ask(Some("claude"), "r1").await;
    assert!(ok, "{first}");
    for _ in 0..RECHECKS_PER_WINDOW {
        let (ok, again) = ask(Some("claude"), "r1").await;
        assert!(ok);
        assert_eq!(again["generations"], first["generations"]);
    }
    assert_eq!(setup.runtimes.rechecks.load(Ordering::SeqCst), 1);
    let (ok, answer) = ask(None, "r1").await;
    assert!(!ok);
    assert_eq!(answer["code"], "request_reused");
    for attempt in 1..RECHECKS_PER_WINDOW {
        let (ok, _) = ask(None, &format!("next-{attempt}")).await;
        assert!(ok);
    }
    let (ok, answer) = ask(None, "late").await;
    assert!(!ok);
    assert_eq!(answer["code"], "rate_limited");
}

#[tokio::test]
async fn spec_runupd_009_a_recheck_the_resolver_cannot_start_still_counts() {
    let runtimes = Arc::new(Runtimes {
        unavailable: true,
        ..Arc::into_inner(Runtimes::new(false, None)).unwrap()
    });
    let setup = setup(MembershipRole::Admin, runtimes).await;
    for attempt in 0..=RECHECKS_PER_WINDOW {
        let (ok, answer) = call(
            &setup,
            "agents.recheckRuntimes",
            json!({ "requestId": format!("r{attempt}") }),
        )
        .await;
        assert!(!ok);
        let expected = if attempt < RECHECKS_PER_WINDOW {
            "temporarily_unavailable"
        } else {
            "rate_limited"
        };
        assert_eq!(answer["code"], expected);
    }
}

#[tokio::test]
async fn spec_runupd_007_a_managed_gateway_without_launch_sources_still_says_managed() {
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority
        .snapshot
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]),
    );
    let state = state.with_host_runtimes(Runtimes::new(true, None));
    let session = authenticate(&state).await;
    let (ok, answer) = mcp_servers_call(
        &state,
        &session,
        "agents.setExecutablePath",
        json!({ "agent": "claude", "path": null, "requestId": "pin" }),
    )
    .await;
    assert!(!ok);
    assert_eq!(answer["code"], "agent_runtime_managed");
}

#[tokio::test]
async fn spec_runupd_004_a_pin_whose_records_fail_still_announces_what_is_stored() {
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    *setup.audit.failing.lock().unwrap() = Some(LaunchSourcePhase::Requested);
    let (ok, answer) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(!ok);
    assert_eq!(answer["code"], "agent_runtime_audit_failed");
    assert_eq!(setup.sources.selection().pin(AgentId::CLAUDE), None);
    assert_eq!(*setup.runtimes.pins_seen.lock().unwrap(), vec![None]);

    *setup.audit.failing.lock().unwrap() = Some(LaunchSourcePhase::Outcome);
    let (ok, answer) = pin(&setup, json!("/usr/local/bin/claude"), "pin-2").await;
    assert!(!ok);
    assert_eq!(answer["code"], "agent_runtime_audit_failed");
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
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    let asked = format!("/{}", "a".repeat(4096));
    let (ok, answer) = pin(&setup, json!(asked), "pin-1").await;
    assert!(!ok);
    assert_eq!(answer["code"], "invalid_request");
    assert_eq!(setup.sources.selection().pin(AgentId::CLAUDE), None);
    assert!(setup.runtimes.validated.lock().unwrap().is_empty());
    assert!(setup.runtimes.pins_seen.lock().unwrap().is_empty());

    let (ok, answer) = pin(&setup, json!("usr/local/bin/claude"), "pin-3").await;
    assert!(!ok);
    assert_eq!(answer["code"], "invalid_request");

    let (ok, answer) = pin(&setup, json!("/opt/a\tb/claude"), "pin-2").await;
    assert!(!ok);
    assert_eq!(answer["code"], "invalid_request");
}

#[tokio::test]
async fn spec_runupd_003_retry_after_other_agent() {
    let setup = setup(MembershipRole::Admin, Runtimes::new(false, None)).await;
    *setup.audit.failing.lock().unwrap() = Some(LaunchSourcePhase::Outcome);
    let (ok, _) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(!ok);
    *setup.audit.failing.lock().unwrap() = None;
    let (ok, answer) = call(
        &setup,
        "agents.setLaunchSource",
        json!({ "agent": "codex", "source": "mock", "requestId": "source-1" }),
    )
    .await;
    assert!(ok, "{answer}");
    let (ok, answer) = pin(&setup, json!("/usr/local/bin/claude"), "pin-1").await;
    assert!(ok, "{answer}");
    assert_eq!(answer["status"]["path"], "/usr/local/bin/claude");
}

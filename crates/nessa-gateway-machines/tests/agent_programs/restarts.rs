use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use nessa_gateway_machines::agent_programs::{GatewayRestart, RestartEnded, RestartHold};
use nessa_gateway_machines::agents::application::{
    LaunchSourceAudit, LaunchSourceAuditFailed, LaunchSourceChange, LaunchSourceChoice,
    LaunchSourceEvidence, LaunchSourceRestart, LaunchSourceRestartPhase,
};
use nessa_protocol::product::generated::MAX_LAUNCH_SOURCE_REQUEST_ID_BYTES;
use nessa_telemetry::RunId;

use super::*;

#[derive(Default)]
struct Restarts {
    phases: Mutex<Vec<(String, LaunchSourceRestartPhase)>>,
    runs: Mutex<Vec<RunId>>,
    refuse: AtomicBool,
}

impl LaunchSourceAudit for Restarts {
    fn requested(
        &self,
        _: &LaunchSourceChange,
    ) -> Result<Option<LaunchSourceEvidence>, LaunchSourceAuditFailed> {
        Ok(None)
    }
    fn finished(&self, _: &LaunchSourceChange) -> Result<bool, LaunchSourceAuditFailed> {
        Ok(false)
    }
    fn record(&self, _: &LaunchSourceEvidence) -> Result<(), LaunchSourceAuditFailed> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(LaunchSourceAuditFailed);
        }
        Ok(())
    }
    fn record_restart(
        &self,
        restart: &LaunchSourceRestart,
        phase: LaunchSourceRestartPhase,
    ) -> Result<(), LaunchSourceAuditFailed> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(LaunchSourceAuditFailed);
        }
        self.runs
            .lock()
            .unwrap()
            .push(nessa_telemetry::Run::here().id());
        self.phases
            .lock()
            .unwrap()
            .push((restart.request_id.clone(), phase));
        Ok(())
    }
}

#[derive(Default)]
struct TheRun {
    held: Mutex<Option<(String, RestartEnded)>>,
    begun: AtomicUsize,
}

impl GatewayRestart for TheRun {
    fn holds(&self, command: &str) -> bool {
        self.held
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|held| held.0 == command)
    }

    fn hold(&self, command: &str, ended: RestartEnded) -> RestartHold {
        if self.holds(command) {
            return RestartHold::AlreadyHeld;
        }
        let mut held = self.held.lock().unwrap();
        if held.is_some() {
            return RestartHold::Refused;
        }
        *held = Some((command.to_owned(), ended));
        RestartHold::Held
    }

    fn begin(&self) {
        self.begun.fetch_add(1, Ordering::SeqCst);
    }
}

struct Setup {
    area: AgentProgramsArea,
    sources: Arc<LaunchSourcePreferences>,
    audit: Arc<Restarts>,
    _directory: tempfile::TempDir,
}

fn change(source: LaunchSourceChoice, request_id: &str) -> LaunchSourceChange {
    LaunchSourceChange {
        agent: AgentId::CODEX,
        setting: source.into(),
        asked: None,
        request_id: request_id.into(),
        organization_id: "org".into(),
        principal_id: "principal".into(),
        surface_id: "surface".into(),
        caller_kind: "person".into(),
    }
}

fn setup(stored_mock: bool, restart: Option<Arc<TheRun>>) -> Setup {
    let mut listed = catalog();
    listed.agents = serde_json::from_value(json!([
        { "agent": "codex", "defaultModel": "m", "models": [], "launchSource": "default" }
    ]))
    .unwrap();
    listing(stored_mock, restart, Arc::new(listed))
}

fn listing(
    stored_mock: bool,
    restart: Option<Arc<TheRun>>,
    listed: Arc<dyn AgentsListing>,
) -> Setup {
    let directory = tempfile::tempdir().unwrap();
    let audit = Arc::new(Restarts::default());
    let sources =
        LaunchSourcePreferences::open(directory.path().join("agents"), &[], audit.clone()).unwrap();
    if stored_mock {
        sources
            .set(change(LaunchSourceChoice::Mock, "set-1"))
            .unwrap();
    }
    let mut parts = parts();
    parts.shown.launch_sources = Some(sources.clone());
    parts.shown.listing = Some(listed);
    parts.restart = restart.map(|run| run as Arc<dyn GatewayRestart>);
    Setup {
        area: AgentProgramsArea::new(parts),
        sources,
        audit,
        _directory: directory,
    }
}

async fn apply(setup: &Setup, request_id: &str) -> Result<Value, Said> {
    let params = json!({ "requestId": request_id });
    let asked = call::<AgentsApplyLaunchSources>(&setup.area, params);
    nessa_telemetry::Run::of_work("test").carry(asked).await
}

fn restarting(restarting: bool) -> Result<Value, Said> {
    Ok(json!({ "restarting": restarting }))
}

fn phases(setup: &Setup) -> Vec<(String, LaunchSourceRestartPhase)> {
    setup.audit.phases.lock().unwrap().clone()
}

#[tokio::test]
async fn nothing_owed_answers_no_restart_and_records_nothing() {
    let setup = setup(false, Some(Arc::new(TheRun::default())));
    assert_eq!(apply(&setup, "r1").await, restarting(false));
    assert!(phases(&setup).is_empty());
}

#[tokio::test]
async fn a_request_id_outside_the_schema_bounds_is_refused() {
    let setup = setup(true, Some(Arc::new(TheRun::default())));
    assert_eq!(apply(&setup, "").await, nothing("invalid_request"));
    let long = "x".repeat(MAX_LAUNCH_SOURCE_REQUEST_ID_BYTES + 1);
    assert_eq!(apply(&setup, &long).await, nothing("invalid_request"));
    assert!(phases(&setup).is_empty());
}

#[tokio::test]
async fn a_set_with_a_request_id_outside_the_schema_bounds_is_refused() {
    let setup = setup(false, None);
    for request_id in [
        String::new(),
        "x".repeat(MAX_LAUNCH_SOURCE_REQUEST_ID_BYTES + 1),
    ] {
        let params = json!({ "requestId": request_id, "agent": "codex", "source": "mock" });
        assert_eq!(
            call::<AgentsSetLaunchSource>(&setup.area, params).await,
            nothing("invalid_request")
        );
    }
}

async fn choose(setup: &Setup, agent: &str, source: &str, request_id: &str) -> Result<Value, Said> {
    let params = json!({ "requestId": request_id, "agent": agent, "source": source });
    call::<AgentsSetLaunchSource>(&setup.area, params).await
}

#[tokio::test]
async fn a_launch_source_that_can_not_be_set_says_whether_it_may_be() {
    let setup = setup(true, None);
    assert_eq!(
        choose(&setup, "quokka", "mock", "r1").await,
        nothing("invalid_request")
    );
    setup.audit.refuse.store(true, Ordering::SeqCst);
    assert_eq!(
        choose(&setup, "codex", "default", "r2").await,
        unknown("agent_runtime_audit_failed")
    );
}

#[tokio::test]
async fn a_restart_waits_for_agents_that_can_be_listed() {
    let setup = listing(true, None, Arc::new(Unlistable));
    assert_eq!(
        apply(&setup, "r1").await,
        nothing("temporarily_unavailable")
    );
}

#[tokio::test]
async fn a_gateway_that_cannot_restart_says_so() {
    let setup = setup(true, None);
    assert_eq!(apply(&setup, "r1").await, nothing("gateway_cannot_restart"));
    assert!(phases(&setup).is_empty());
}

#[tokio::test]
async fn an_unrecorded_restart_does_not_happen() {
    let restart = Arc::new(TheRun::default());
    let setup = setup(true, Some(restart.clone()));
    setup.audit.refuse.store(true, Ordering::SeqCst);
    assert_eq!(
        apply(&setup, "r1").await,
        nothing("agent_runtime_audit_failed")
    );
    assert!(restart.held.lock().unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn the_restart_is_recorded_held_and_a_retry_is_told_it_holds_it() {
    let restart = Arc::new(TheRun::default());
    let setup = setup(true, Some(restart.clone()));
    assert_eq!(apply(&setup, "r1").await, restarting(true));
    let back = change(LaunchSourceChoice::Default, "set-2");
    setup.sources.set(back).unwrap();
    assert_eq!(apply(&setup, "r1").await, restarting(true));
    assert_eq!(
        phases(&setup),
        vec![("r1".to_owned(), LaunchSourceRestartPhase::Requested)]
    );
    assert_eq!(restart.begun.load(Ordering::SeqCst), 0);
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert_eq!(restart.begun.load(Ordering::SeqCst), 1);
    (restart.held.lock().unwrap().as_ref().unwrap().1)(LaunchSourceRestartPhase::Exec);
    assert_eq!(
        phases(&setup).last(),
        Some(&("r1".to_owned(), LaunchSourceRestartPhase::Exec))
    );
    let runs = setup.audit.runs.lock().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0], runs[1]);
}

#[tokio::test]
async fn another_command_while_one_is_held_is_refused_and_recorded_cancelled() {
    let restart = Arc::new(TheRun::default());
    let other = restart.hold("someone else", Box::new(|_| {}));
    assert_eq!(other, RestartHold::Held);
    let setup = setup(true, Some(restart));
    assert_eq!(
        apply(&setup, "r2").await,
        nothing("temporarily_unavailable")
    );
    assert_eq!(
        phases(&setup),
        vec![
            ("r2".to_owned(), LaunchSourceRestartPhase::Requested),
            ("r2".to_owned(), LaunchSourceRestartPhase::Cancelled)
        ]
    );
}

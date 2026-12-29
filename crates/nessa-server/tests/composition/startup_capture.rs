use super::*;
use crate::agents::application::{
    CaptureFailure, CaptureGeneration, CaptureState, CapturedEnvironment,
};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::watch;

pub(crate) struct Shell {
    capture: Mutex<Capture>,
    changes: watch::Sender<CaptureGeneration>,
}

impl Shell {
    pub(crate) fn running() -> Arc<Self> {
        Arc::new(Self {
            capture: Mutex::new(Capture {
                generation: CaptureGeneration::FIRST,
                state: CaptureState::InFlight,
            }),
            changes: watch::channel(CaptureGeneration::FIRST).0,
        })
    }

    pub(crate) fn settles(&self, state: CaptureState) {
        let generation = {
            let mut capture = self.capture.lock().unwrap();
            capture.state = state;
            capture.generation
        };
        self.changes.send_replace(generation);
    }
}

impl HostEnvironment for Shell {
    fn current(&self) -> Capture {
        self.capture.lock().unwrap().clone()
    }

    fn recapture(&self) -> CaptureGeneration {
        let generation = {
            let mut capture = self.capture.lock().unwrap();
            capture.generation = capture.generation.next();
            capture.state = CaptureState::InFlight;
            capture.generation
        };
        self.changes.send_replace(generation);
        generation
    }

    fn changes(&self) -> watch::Receiver<CaptureGeneration> {
        self.changes.subscribe()
    }
}

fn configured_by_hand(agents: &[AgentId]) -> AgentsConfig {
    let runtime = serde_json::json!({
        "command": "/bundle/node",
        "args": [],
        "model": "test",
        "toolsEnabled": false
    });
    let runtimes: serde_json::Map<_, _> = agents
        .iter()
        .map(|agent| (agent.name().to_owned(), runtime.clone()))
        .collect();
    serde_json::from_value(serde_json::json!({ "workspace": "/w", "runtimes": runtimes })).unwrap()
}

pub(crate) fn found(path: &str) -> CaptureState {
    CaptureState::Ready(Arc::new(CapturedEnvironment::new(
        vec![path.into()],
        BTreeMap::new(),
        BTreeMap::new(),
        Vec::new(),
    )))
}

async fn still_waiting<T>(waiting: &mut (impl std::future::Future<Output = T> + Unpin)) -> bool {
    nessa_timer::clock::timeout(Duration::from_millis(50), waiting)
        .await
        .is_err()
}

fn inherited() -> Option<OsString> {
    Some("/usr/bin".into())
}

#[tokio::test]
async fn spec_hostrt_011_programs_wait_for_the_first_capture_and_get_its_path() {
    let shell = Shell::running();
    let search_path = StartupSearchPath::of(shell.clone(), inherited());
    let mut asked = search_path.search_path();
    assert!(still_waiting(&mut asked).await);
    shell.settles(found("/login/bin"));
    assert_eq!(asked.await, Some("/login/bin:/usr/bin".into()));
}

#[tokio::test]
async fn spec_hostrt_011_a_later_capture_leaves_the_startup_path() {
    let shell = Shell::running();
    let search_path = StartupSearchPath::of(shell.clone(), inherited());
    shell.settles(found("/login/bin"));
    tokio::task::yield_now().await;
    shell.recapture();
    shell.settles(found("/other/bin"));
    assert_eq!(
        search_path.search_path().await,
        Some("/login/bin:/usr/bin".into())
    );
}

#[tokio::test]
async fn spec_hostrt_011_a_recheck_during_the_first_capture_is_waited_for() {
    let shell = Shell::running();
    let search_path = StartupSearchPath::of(shell.clone(), inherited());
    let mut asked = search_path.search_path();
    assert!(still_waiting(&mut asked).await);
    shell.recapture();
    assert!(still_waiting(&mut asked).await);
    shell.settles(found("/login/bin"));
    assert_eq!(asked.await, Some("/login/bin:/usr/bin".into()));
}

#[tokio::test]
async fn spec_hostrt_011_a_failed_capture_gives_the_gateways_own_path() {
    for inherited in [inherited(), None] {
        let shell = Shell::running();
        let search_path = StartupSearchPath::of(shell.clone(), inherited.clone());
        shell.settles(CaptureState::Failed(CaptureFailure::TimedOut));
        assert_eq!(search_path.search_path().await, inherited);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_hostrt_011_a_recheck_past_the_first_captures_limit_still_gives_its_path() {
    let shell = Shell::running();
    let search_path = StartupSearchPath::of(shell.clone(), inherited());
    let mut asked = search_path.search_path();
    for _ in 0..3 {
        assert!(
            nessa_timer::clock::timeout(Duration::from_secs(9), &mut asked)
                .await
                .is_err()
        );
        shell.recapture();
    }
    shell.settles(found("/login/bin"));
    assert_eq!(asked.await, Some("/login/bin:/usr/bin".into()));
}

#[tokio::test]
async fn spec_hostrt_011_startup_waits_only_for_an_agent_it_builds_from_the_capture() {
    let bundled = HashSet::from([AgentId::CLAUDE, AgentId::CODEX]);
    for (agents, deferred) in [
        (&[][..], HashSet::new()),
        (&[AgentId::OPENCODE], HashSet::new()),
        (&[AgentId::CLAUDE, AgentId::CODEX], bundled.clone()),
    ] {
        let shell = Shell::running();
        let config = configured_by_hand(agents);
        let capture = nessa_timer::clock::timeout(
            Duration::from_secs(1),
            capture_to_build_from(&config, &deferred, &*shell),
        )
        .await
        .expect("nothing is built from the capture at startup");
        assert_eq!(capture.state, CaptureState::InFlight, "{agents:?}");
    }
    let shell = Shell::running();
    let config = configured_by_hand(&[AgentId::CODEX, AgentId::OPENCODE]);
    let deferred = HashSet::from([AgentId::CLAUDE]);
    let mut waiting = Box::pin(capture_to_build_from(&config, &deferred, &*shell));
    assert!(still_waiting(&mut waiting).await);
    shell.settles(found("/login/bin"));
    assert_eq!(waiting.await.state, found("/login/bin"));
}

use super::*;
use crate::agents::application::ReadAgentReadiness;
use crate::agents::domain::Readiness;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::Semaphore;

fn quokka() -> AgentId {
    AgentId::parse("quokka").unwrap()
}

fn launch(generation: u64) -> StandardLaunch {
    let mut capture = CaptureGeneration::FIRST;
    for _ in 1..generation {
        capture = capture.next();
    }
    StandardLaunch {
        digest: "digest".into(),
        program: PathBuf::from("/usr/local/bin/quokka"),
        capture,
    }
}

struct Sessions {
    launch: Mutex<Result<Option<StandardLaunch>, ProbeFailure>>,
    answer: Mutex<StandardSignIn>,
    opened: AtomicUsize,
    panics: AtomicBool,
    release: Arc<Semaphore>,
}

impl Sessions {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            launch: Mutex::new(Ok(Some(launch(1)))),
            answer: Mutex::new(StandardSignIn::SignedIn),
            opened: AtomicUsize::new(0),
            panics: AtomicBool::new(false),
            release: Arc::new(Semaphore::new(0)),
        })
    }

    fn answer(&self, sign_in: StandardSignIn) {
        *self.answer.lock().unwrap() = sign_in;
    }

    fn relaunch(&self, next: Result<Option<StandardLaunch>, ProbeFailure>) {
        *self.launch.lock().unwrap() = next;
    }
}

impl StandardAgentSessions for Sessions {
    fn agents(&self) -> Vec<AgentId> {
        vec![quokka()]
    }

    fn launch(&self, _agent: AgentId) -> Result<Option<StandardLaunch>, ProbeFailure> {
        self.launch.lock().unwrap().clone()
    }

    fn settled_launch(&self, agent: AgentId) -> StandardLaunchFuture {
        let launch = self.launch(agent);
        Box::pin(async move { launch })
    }

    fn try_session(&self, _agent: AgentId, _launch: StandardLaunch) -> StandardSessionFuture {
        self.opened.fetch_add(1, Ordering::SeqCst);
        let release = self.release.clone();
        let answer = *self.answer.lock().unwrap();
        let panics = self.panics.load(Ordering::SeqCst);
        Box::pin(async move {
            release.acquire().await.unwrap().forget();
            assert!(!panics, "the session check came apart");
            answer
        })
    }
}

async fn landed(changes: &mut watch::Receiver<()>) {
    tokio::time::timeout(Duration::from_secs(5), changes.changed())
        .await
        .expect("the check lands")
        .unwrap();
}

async fn opened(sessions: &Sessions, count: usize) {
    for _ in 0..500 {
        if sessions.opened.load(Ordering::SeqCst) >= count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(sessions.opened.load(Ordering::SeqCst), count);
}

fn current(sessions: &Sessions) -> Option<StandardLaunch> {
    sessions.launch(quokka()).unwrap()
}

#[tokio::test]
async fn spec_agent_038_ready_only_after_a_session_opened_for_the_current_launch() {
    let sessions = Sessions::new();
    let sign_ins = StandardSignIns::new(sessions.clone());
    let mut changes = sign_ins.changes();
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Err(ProbeFailure::NothingToAsk),
        "nothing asked yet is not signed in"
    );
    sign_ins.applied(None);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Ok(true)
    );
    sessions.relaunch(Ok(Some(launch(2))));
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Err(ProbeFailure::NothingToAsk),
        "an answer for another launch is not read"
    );
}

#[tokio::test]
async fn spec_agent_038_signed_out_and_undetermined_are_kept_as_such() {
    let sessions = Sessions::new();
    let sign_ins = StandardSignIns::new(sessions.clone());
    let mut changes = sign_ins.changes();
    sessions.answer(StandardSignIn::SignedOut);
    sign_ins.applied(Some(quokka()));
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Ok(false)
    );
    sessions.answer(StandardSignIn::Undetermined);
    sign_ins.applied(Some(quokka()));
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Err(ProbeFailure::Unanswered)
    );
    sign_ins.applied(Some(AgentId::CLAUDE));
    opened(&sessions, 2).await;
}

#[tokio::test]
async fn spec_agent_038_rechecks_during_a_check_owe_one_more_and_no_more() {
    let sessions = Sessions::new();
    let sign_ins = StandardSignIns::new(sessions.clone());
    let mut changes = sign_ins.changes();
    sessions.answer(StandardSignIn::SignedOut);
    sign_ins.applied(None);
    sign_ins.applied(None);
    sign_ins.applied(None);
    opened(&sessions, 1).await;
    sessions.answer(StandardSignIn::SignedIn);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    opened(&sessions, 2).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Ok(true),
        "the owed check answers the Re-checks made during the first"
    );
}

#[tokio::test]
async fn spec_agent_038_a_status_read_asks_once_per_launch() {
    let sessions = Sessions::new();
    let sign_ins = StandardSignIns::new(sessions.clone());
    let mut changes = sign_ins.changes();
    sessions.answer(StandardSignIn::SignedOut);
    sign_ins.status_read();
    sign_ins.status_read();
    opened(&sessions, 1).await;
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    sign_ins.status_read();
    opened(&sessions, 1).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Ok(false),
        "a signed-out answer is asked again only by a Re-check"
    );
    sessions.relaunch(Ok(Some(launch(2))));
    sign_ins.status_read();
    opened(&sessions, 2).await;
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    sessions.relaunch(Ok(None));
    sign_ins.status_read();
    sessions.relaunch(Err(ProbeFailure::Unanswered));
    sign_ins.status_read();
    opened(&sessions, 2).await;
}

#[tokio::test]
async fn spec_agent_038_a_check_that_comes_apart_leaves_nothing_running() {
    let sessions = Sessions::new();
    let sign_ins = StandardSignIns::new(sessions.clone());
    let mut changes = sign_ins.changes();
    sessions.panics.store(true, Ordering::SeqCst);
    sign_ins.applied(None);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Err(ProbeFailure::Unanswered),
        "kept as undetermined for the launch it was checking"
    );
    sign_ins.status_read();
    opened(&sessions, 1).await;
    sessions.panics.store(false, Ordering::SeqCst);
    sign_ins.applied(None);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    opened(&sessions, 2).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Ok(true)
    );
}

struct Elsewhere;

impl AgentProbe for Elsewhere {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        None
    }
}

#[tokio::test]
async fn spec_agent_038_readiness_of_a_catalog_agent_follows_its_sign_in_check() {
    let sessions = Sessions::new();
    let sign_ins = Arc::new(StandardSignIns::new(sessions.clone()));
    let mut changes = sign_ins.changes();
    let probe = StandardReadiness::new(Arc::new(Elsewhere), sign_ins.clone());
    let readiness = || ReadAgentReadiness { probe: &probe }.execute(quokka());
    assert_eq!(readiness(), Readiness::AuthenticationUnknown);
    assert_eq!(
        ReadAgentReadiness { probe: &probe }.execute(AgentId::CLAUDE),
        Readiness::NotConfigured,
        "an agent it does not cover is asked of the probe it wraps"
    );
    assert_eq!(probe.sign_in_version(quokka()), None);
    sign_ins.applied(None);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(readiness(), Readiness::Ready);
    let first = probe.sign_in_version(quokka());
    assert!(first.is_some(), "a kept answer has a version");
    for _ in 0..5 {
        readiness();
    }
    opened(&sessions, 1).await;
    sessions.relaunch(Ok(None));
    assert_eq!(readiness(), Readiness::NotInstalled);
    sessions.relaunch(Err(ProbeFailure::Unanswered));
    assert_eq!(readiness(), Readiness::NotInstalled);
    sessions.relaunch(Ok(Some(launch(2))));
    assert_eq!(readiness(), Readiness::AuthenticationUnknown);
    opened(&sessions, 1).await;
    sign_ins.applied(None);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_ne!(
        probe.sign_in_version(quokka()),
        first,
        "a new check is a new sign-in version, so a refused turn before it no longer counts"
    );
}

#[tokio::test]
async fn spec_agent_038_a_check_already_running_does_not_release_a_later_refusal() {
    let sessions = Sessions::new();
    let sign_ins = Arc::new(StandardSignIns::new(sessions.clone()));
    let mut changes = sign_ins.changes();
    sign_ins.applied(None);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    sign_ins.applied(None);
    opened(&sessions, 2).await;
    let at_refusal = sign_ins.sign_in_version(quokka());
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(
        sign_ins.sign_in_version(quokka()),
        at_refusal,
        "a check that started before the refusal lands under the same version"
    );
    sign_ins.applied(None);
    opened(&sessions, 3).await;
    assert_ne!(
        sign_ins.sign_in_version(quokka()),
        at_refusal,
        "a check started after the refusal releases it"
    );
    sessions.release.add_permits(1);
    landed(&mut changes).await;
}

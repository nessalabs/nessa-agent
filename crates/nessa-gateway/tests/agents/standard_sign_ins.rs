use super::*;
use crate::agents::application::ReadAgentReadiness;
use crate::agents::domain::Readiness;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::Semaphore;

fn quokka() -> AgentId {
    AgentId::parse("quokka").unwrap()
}

fn launch(digest: &str) -> StandardLaunch {
    StandardLaunch {
        digest: digest.into(),
        program: PathBuf::from("/usr/local/bin/quokka"),
    }
}

struct Sessions {
    launch: Mutex<Result<Option<StandardLaunch>, ProbeFailure>>,
    answer: Mutex<StandardSignIn>,
    opened: AtomicUsize,
    release: Arc<Semaphore>,
}

impl Sessions {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            launch: Mutex::new(Ok(Some(launch("one")))),
            answer: Mutex::new(StandardSignIn::SignedIn),
            opened: AtomicUsize::new(0),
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

    fn try_session(&self, _agent: AgentId) -> StandardSessionFuture {
        self.opened.fetch_add(1, Ordering::SeqCst);
        let launch = self.launch.lock().unwrap().clone().ok().flatten();
        let release = self.release.clone();
        let answer = *self.answer.lock().unwrap();
        Box::pin(async move {
            release.acquire().await.unwrap().forget();
            StandardSession {
                launch,
                sign_in: answer,
            }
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
    sign_ins.recheck(None);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Ok(true)
    );
    sessions.relaunch(Ok(Some(launch("two"))));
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
    sign_ins.recheck(Some(quokka()));
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Ok(false)
    );
    sessions.answer(StandardSignIn::Undetermined);
    sign_ins.recheck(Some(quokka()));
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(
        sign_ins.read(quokka(), current(&sessions).as_ref()),
        Err(ProbeFailure::Unanswered)
    );
}

#[tokio::test]
async fn spec_agent_038_asks_during_a_check_owe_one_more_and_no_more() {
    let sessions = Sessions::new();
    let sign_ins = StandardSignIns::new(sessions.clone());
    let mut changes = sign_ins.changes();
    sessions.answer(StandardSignIn::SignedOut);
    sign_ins.recheck(None);
    sign_ins.recheck(None);
    sign_ins.status_read();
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
        "the owed check answers the asks made during the first"
    );
}

#[tokio::test]
async fn spec_agent_038_a_status_read_does_not_ask_again_once_signed_in() {
    let sessions = Sessions::new();
    let sign_ins = StandardSignIns::new(sessions.clone());
    let mut changes = sign_ins.changes();
    sign_ins.status_read();
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    sign_ins.status_read();
    opened(&sessions, 1).await;
    sign_ins.recheck(None);
    opened(&sessions, 2).await;
    sessions.release.add_permits(1);
    landed(&mut changes).await;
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
    sign_ins.recheck(None);
    sessions.release.add_permits(1);
    landed(&mut changes).await;
    assert_eq!(readiness(), Readiness::Ready);
    sessions.relaunch(Ok(None));
    assert_eq!(readiness(), Readiness::NotInstalled);
    sessions.relaunch(Err(ProbeFailure::Unanswered));
    assert_eq!(readiness(), Readiness::NotInstalled);
    sessions.relaunch(Ok(Some(launch("two"))));
    assert_eq!(readiness(), Readiness::AuthenticationUnknown);
}

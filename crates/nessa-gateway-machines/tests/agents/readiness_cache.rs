use super::*;
use crate::agents::application::AgentProbeEvidence;
use crate::agents_test_support::WaitingAgentProbe;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

fn every_agent(readiness: Readiness) -> Vec<(AgentId, Readiness)> {
    nessa_types::agents::vendors::ids()
        .map(|agent| (agent, readiness))
        .collect()
}

fn cache(probe: Arc<dyn AgentProbe>, deadline: Duration) -> Arc<AgentReadinessCache> {
    Arc::new(AgentReadinessCache::with_deadline(probe, deadline))
}

#[derive(Default)]
struct Switchable {
    installed: AtomicBool,
    asked: AtomicUsize,
}

impl AgentProbe for Switchable {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Some(AgentProbeEvidence {
            installed: Ok(self.installed.load(Ordering::SeqCst)),
            authenticated: Some(Ok(true)),
        })
    }
}

#[tokio::test]
async fn spec_hostrt_009_reading_what_is_kept_never_asks_the_machine() {
    let probe = Arc::new(Switchable::default());
    let readiness = cache(probe.clone(), Duration::from_millis(200));
    for _ in 0..3 {
        assert_eq!(readiness.kept().await, Err(ReadingFailure::Undetermined));
    }
    assert_eq!(probe.asked.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_refresh_fills_what_later_reads_are_given() {
    let probe = Arc::new(Switchable::default());
    let readiness = cache(probe.clone(), Duration::from_secs(2));
    readiness.refresh();
    assert_eq!(
        readiness.kept().await,
        Ok(every_agent(Readiness::NotInstalled))
    );
    let asked = probe.asked.load(Ordering::SeqCst);
    probe.installed.store(true, Ordering::SeqCst);
    assert_eq!(
        readiness.kept().await,
        Ok(every_agent(Readiness::NotInstalled))
    );
    assert_eq!(probe.asked.load(Ordering::SeqCst), asked);
    readiness.refresh();
    assert_eq!(readiness.kept().await, Ok(every_agent(Readiness::Ready)));
}

#[tokio::test]
async fn spec_hostrt_009_a_refresh_during_a_probe_is_answered_by_one_after_it() {
    let probe = Arc::new(WaitingAgentProbe::default());
    let readiness = cache(probe.clone(), Duration::from_secs(2));
    readiness.refresh();
    probe.started().await;
    readiness.refresh();
    readiness.refresh();
    let waiting = tokio::spawn({
        let readiness = readiness.clone();
        async move { readiness.kept().await }
    });
    probe.release();
    assert_eq!(waiting.await.unwrap(), Ok(every_agent(Readiness::Ready)));
    assert_eq!(probe.most_at_once(), 1);
    assert_eq!(
        probe.runs(),
        2 * nessa_types::agents::vendors::ids().count()
    );
}

#[tokio::test]
async fn a_reader_stops_waiting_at_its_deadline() {
    let probe = Arc::new(WaitingAgentProbe::default());
    let readiness = cache(probe.clone(), Duration::from_millis(50));
    readiness.refresh();
    let began = Instant::now();
    assert_eq!(readiness.kept().await, Err(ReadingFailure::Undetermined));
    assert!(began.elapsed() < Duration::from_secs(1));
    probe.release();
}

#[derive(Default)]
struct PanicsAfterFirst {
    asked: AtomicUsize,
}

impl AgentProbe for PanicsAfterFirst {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        if self.asked.fetch_add(1, Ordering::SeqCst) >= nessa_types::agents::vendors::ids().count()
        {
            panic!("this machine came apart while being asked");
        }
        Some(AgentProbeEvidence {
            installed: Ok(true),
            authenticated: Some(Ok(true)),
        })
    }
}

#[tokio::test]
async fn spec_hostrt_009_a_probe_that_comes_apart_empties_what_was_kept() {
    let readiness = cache(
        Arc::new(PanicsAfterFirst::default()),
        Duration::from_secs(2),
    );
    readiness.refresh();
    assert_eq!(readiness.kept().await, Ok(every_agent(Readiness::Ready)));
    readiness.refresh();
    assert_eq!(readiness.kept().await, Err(ReadingFailure::Lost));
}

struct Evidenced {
    inner: Switchable,
    changes: watch::Sender<()>,
}

impl AgentProbe for Evidenced {
    fn evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence> {
        self.inner.evidence(agent)
    }

    fn changes(&self) -> Option<watch::Receiver<()>> {
        Some(self.changes.subscribe())
    }
}

async fn eventually(readiness: &AgentReadinessCache, wanted: Readiness) {
    for _ in 0..500 {
        if readiness.kept().await == Ok(every_agent(wanted)) {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("the kept answer never became {wanted:?}");
}

#[tokio::test]
async fn spec_hostrt_009_a_change_from_the_probes_own_owner_refreshes_it() {
    let probe = Arc::new(Evidenced {
        inner: Switchable::default(),
        changes: watch::channel(()).0,
    });
    let readiness = cache(probe.clone(), Duration::from_secs(2));
    readiness.follow(None, None);
    eventually(&readiness, Readiness::NotInstalled).await;
    probe.inner.installed.store(true, Ordering::SeqCst);
    probe.changes.send_replace(());
    eventually(&readiness, Readiness::Ready).await;
}

#[tokio::test(start_paused = true)]
async fn spec_hostrt_009_an_unsettled_answer_is_asked_again_by_the_gateway() {
    let probe = Arc::new(Switchable::default());
    let readiness = cache(probe.clone(), Duration::from_secs(2));
    readiness.follow(None, None);
    eventually(&readiness, Readiness::NotInstalled).await;
    probe.installed.store(true, Ordering::SeqCst);
    tokio::time::sleep(UNSETTLED_RECHECK_FIRST + Duration::from_millis(1)).await;
    eventually(&readiness, Readiness::Ready).await;
    let asked = probe.asked.load(Ordering::SeqCst);
    tokio::time::sleep(UNSETTLED_RECHECK_MOST * 3).await;
    assert_eq!(probe.asked.load(Ordering::SeqCst), asked);
}

struct PanickingProbe;

impl AgentProbe for PanickingProbe {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        panic!("this machine came apart while being asked");
    }
}

#[tokio::test]
async fn a_probe_that_comes_apart_is_not_reported_as_a_slow_machine() {
    let readiness = cache(Arc::new(PanickingProbe), Duration::from_secs(2));
    readiness.refresh();
    assert_eq!(readiness.kept().await, Err(ReadingFailure::Lost));
}

#[tokio::test]
async fn following_runtime_changes_refreshes_on_each_one() {
    let probe = Arc::new(Switchable::default());
    let readiness = cache(probe.clone(), Duration::from_secs(2));
    let (changes, receiver) = watch::channel(());
    readiness.follow(None, Some(receiver));
    eventually(&readiness, Readiness::NotInstalled).await;
    probe.installed.store(true, Ordering::SeqCst);
    changes.send(()).unwrap();
    eventually(&readiness, Readiness::Ready).await;
}

#[tokio::test(start_paused = true)]
async fn spec_hostrt_009_with_setup_closed_the_gateway_does_not_ask_again() {
    let probe = Arc::new(Switchable::default());
    let readiness = cache(probe.clone(), Duration::from_secs(2));
    readiness.follow(None, None);
    for _ in 0..500 {
        if probe.asked.load(Ordering::SeqCst) >= nessa_types::agents::vendors::ids().count() {
            break;
        }
        tokio::task::yield_now().await;
    }
    tokio::time::sleep(Duration::from_millis(10)).await;
    let asked = probe.asked.load(Ordering::SeqCst);
    assert_eq!(asked, nessa_types::agents::vendors::ids().count());
    tokio::time::sleep(SETUP_OPEN_FOR * 5).await;
    assert_eq!(probe.asked.load(Ordering::SeqCst), asked);
    assert_eq!(
        readiness.kept().await,
        Ok(every_agent(Readiness::NotInstalled))
    );
    tokio::time::sleep(UNSETTLED_RECHECK_FIRST * 2).await;
    assert!(probe.asked.load(Ordering::SeqCst) > asked);
    tokio::time::sleep(SETUP_OPEN_FOR * 5).await;
    let after_setup = probe.asked.load(Ordering::SeqCst);
    tokio::time::sleep(SETUP_OPEN_FOR * 5).await;
    assert_eq!(probe.asked.load(Ordering::SeqCst), after_setup);
}

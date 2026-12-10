use super::*;
use crate::agents::application::AgentProbeEvidence;
use crate::agents_test_support::WaitingAgentProbe;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

fn every_agent(readiness: Readiness) -> Vec<(AgentId, Readiness)> {
    AgentId::ALL
        .iter()
        .map(|agent| (*agent, readiness))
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
    assert_eq!(probe.runs(), 2 * AgentId::ALL.len());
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

struct PanickingProbe;

impl AgentProbe for PanickingProbe {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        panic!("this machine came apart while being asked");
    }
}

#[tokio::test]
async fn spec_hostrt_009_a_probe_that_comes_apart_leaves_no_answer_kept() {
    let readiness = cache(Arc::new(PanickingProbe), Duration::from_secs(2));
    readiness.refresh();
    assert_eq!(readiness.kept().await, Err(ReadingFailure::Undetermined));
}

#[tokio::test]
async fn following_changes_refreshes_on_each_one() {
    let probe = Arc::new(Switchable::default());
    let readiness = cache(probe.clone(), Duration::from_secs(2));
    let (changes, receiver) = watch::channel(());
    readiness.follow(receiver);
    assert_eq!(
        readiness.kept().await,
        Ok(every_agent(Readiness::NotInstalled))
    );
    probe.installed.store(true, Ordering::SeqCst);
    changes.send(()).unwrap();
    for _ in 0..200 {
        if readiness.kept().await == Ok(every_agent(Readiness::Ready)) {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("a change was not followed by a refresh");
}

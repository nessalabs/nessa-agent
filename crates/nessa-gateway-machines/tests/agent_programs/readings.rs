use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use nessa_types::agents::AgentId;

use super::name;
use crate::agent_programs::ShownAgents;
use crate::agents::application::{
    AgentProbe, AgentProbeEvidence, AgentReadinessCache, ProbeFailure, ReadingFailure,
};
use crate::agents::domain::Readiness;
use crate::agents_test_support::{StubAgentProbe, WaitingAgentProbe};

const DEADLINE: Duration = Duration::from_secs(5);

fn cache(probe: Arc<dyn AgentProbe>, deadline: Duration) -> Arc<AgentReadinessCache> {
    Arc::new(AgentReadinessCache::with_deadline(probe, deadline))
}

async fn claude(probe: StubAgentProbe) -> &'static str {
    let readiness = cache(Arc::new(probe), DEADLINE);
    readiness.refresh();
    let readings = ShownAgents::default().readings(&readiness).await.unwrap();
    assert_eq!(readings[0].0, AgentId::CLAUDE);
    readings[0].1
}

#[tokio::test]
async fn each_answer_of_the_machine_has_its_name() {
    let unsure = |installed, authenticated| StubAgentProbe {
        installed,
        authenticated,
    };
    for (probe, told) in [
        (StubAgentProbe::answering(true, true), "ready"),
        (
            StubAgentProbe::answering(true, false),
            "needs-authentication",
        ),
        (StubAgentProbe::answering(false, false), "not-installed"),
        (
            unsure(Err(ProbeFailure::Unusable), Err(ProbeFailure::Unusable)),
            "unverified",
        ),
        (
            unsure(Ok(true), Err(ProbeFailure::Unanswered)),
            "needs-authentication",
        ),
    ] {
        assert_eq!(claude(probe).await, told);
    }
}

#[derive(Default)]
struct CountingProbe(AtomicUsize);

impl AgentProbe for CountingProbe {
    fn evidence(&self, _: AgentId) -> Option<AgentProbeEvidence> {
        self.0.fetch_add(1, Ordering::SeqCst);
        None
    }
}

#[tokio::test]
async fn spec_hostrt_009_a_reading_never_asks_the_machine_itself() {
    let probe = Arc::new(CountingProbe::default());
    let readiness = cache(probe.clone(), Duration::from_millis(20));
    let shown = ShownAgents::default();
    let unasked = shown.readings(&readiness).await;
    assert_eq!(unasked, Err(ReadingFailure::Undetermined));
    assert_eq!(probe.0.load(Ordering::SeqCst), 0);
    readiness.refresh();
    shown.readings(&readiness).await.unwrap();
    let once = probe.0.load(Ordering::SeqCst);
    for _ in 0..4 {
        shown.readings(&readiness).await.unwrap();
    }
    assert_eq!(probe.0.load(Ordering::SeqCst), once);
}

#[tokio::test]
async fn spec_hostrt_009_readers_wait_for_a_probe_already_running_without_starting_another() {
    let probe = Arc::new(WaitingAgentProbe::default());
    let readiness = cache(probe.clone(), DEADLINE);
    readiness.refresh();
    probe.started().await;
    let readers: Vec<_> = (0..8)
        .map(|_| {
            let readiness = readiness.clone();
            tokio::spawn(async move { ShownAgents::default().readings(&readiness).await })
        })
        .collect();
    tokio::task::yield_now().await;
    assert!(readers.iter().all(|reader| !reader.is_finished()));
    probe.release();
    for reader in readers {
        assert!(reader.await.unwrap().is_ok());
    }
    assert_eq!(probe.most_at_once(), 1);
    assert_eq!(probe.runs(), nessa_types::agents::vendors::ids().count());
}

struct PanickingProbe;

impl AgentProbe for PanickingProbe {
    fn evidence(&self, _: AgentId) -> Option<AgentProbeEvidence> {
        panic!("this machine came apart while being asked");
    }
}

#[tokio::test]
async fn a_probe_that_came_apart_and_one_that_never_answers_are_told_apart() {
    let shown = ShownAgents::default();
    let broken = cache(Arc::new(PanickingProbe), DEADLINE);
    broken.refresh();
    assert_eq!(shown.readings(&broken).await, Err(ReadingFailure::Lost));
    let probe = Arc::new(WaitingAgentProbe::default());
    let silent = cache(probe.clone(), Duration::from_millis(50));
    silent.refresh();
    let unanswered = shown.readings(&silent).await;
    assert_eq!(unanswered, Err(ReadingFailure::Undetermined));
    probe.release();
}

fn after(readiness: Readiness) -> Option<Readiness> {
    match readiness {
        Readiness::Ready => Some(Readiness::NeedsAuthentication),
        Readiness::NeedsAuthentication => Some(Readiness::AuthenticationUnknown),
        Readiness::AuthenticationUnknown => Some(Readiness::NotInstalled),
        Readiness::NotInstalled => Some(Readiness::NotConfigured),
        Readiness::NotConfigured => Some(Readiness::Unverified),
        Readiness::Unverified => None,
    }
}

#[test]
fn the_setup_screen_knows_every_name() {
    let adapter = include_str!("../../../../src/onboarding/adapters/agents.ts");
    for readiness in std::iter::successors(Some(Readiness::Ready), |last| after(*last)) {
        let name = name(readiness);
        assert!(adapter.contains(&format!("\"{name}\"")), "{name}");
    }
}

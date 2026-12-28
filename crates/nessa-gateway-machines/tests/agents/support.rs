use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use crate::agents::application::{AgentProbe, AgentProbeEvidence, ProbeFailure};
use nessa_types::agents::AgentId;

pub struct StubAgentProbe {
    pub installed: Result<bool, ProbeFailure>,
    pub authenticated: Result<bool, ProbeFailure>,
}

impl StubAgentProbe {
    pub fn answering(installed: bool, authenticated: bool) -> Self {
        Self {
            installed: Ok(installed),
            authenticated: Ok(authenticated),
        }
    }
}

impl AgentProbe for StubAgentProbe {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        Some(AgentProbeEvidence {
            installed: self.installed,
            authenticated: Some(self.authenticated),
        })
    }
}

const GATE_SAFETY_LIMIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct WaitingAgentProbe {
    released: Mutex<bool>,
    wakeup: Condvar,
    runs: AtomicUsize,
    inside: AtomicUsize,
    most_at_once: AtomicUsize,
}

impl WaitingAgentProbe {
    pub fn release(&self) {
        *self
            .released
            .lock()
            .unwrap_or_else(|held| held.into_inner()) = true;
        self.wakeup.notify_all();
    }

    pub fn runs(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }

    pub fn most_at_once(&self) -> usize {
        self.most_at_once.load(Ordering::SeqCst)
    }

    pub async fn started(&self) {
        for _ in 0..500 {
            if self.runs() > 0 {
                return;
            }
            #[allow(
                clippy::disallowed_methods,
                reason = "a test fixture polls on the tokio clock its tests pause"
            )]
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        panic!("the probe never started");
    }

    fn probe(&self) {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let inside = self.inside.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_at_once.fetch_max(inside, Ordering::SeqCst);
        let mut released = self
            .released
            .lock()
            .unwrap_or_else(|held| held.into_inner());
        while !*released {
            let (next, timed_out) = self
                .wakeup
                .wait_timeout(released, GATE_SAFETY_LIMIT)
                .unwrap_or_else(|held| held.into_inner());
            released = next;
            if timed_out.timed_out() {
                break;
            }
        }
        drop(released);
        self.inside.fetch_sub(1, Ordering::SeqCst);
    }
}

impl AgentProbe for WaitingAgentProbe {
    fn evidence(&self, _agent: AgentId) -> Option<AgentProbeEvidence> {
        self.probe();
        Some(AgentProbeEvidence {
            installed: Ok(true),
            authenticated: Some(Ok(true)),
        })
    }
}

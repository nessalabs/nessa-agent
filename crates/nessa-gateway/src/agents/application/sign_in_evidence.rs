use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::agents::application::ports::{AgentProbe, AgentProbeEvidence};
use crate::agents::domain::{SignInEvidence, SignInVersion};
use nessa_conversation::application::{AgentSignInReports, TurnSignIn};
use nessa_protocol::agents::AgentId;

/// The newest settled turn's sign-in evidence for each agent. It is the one
/// owner of that fact; nothing is kept across a restart.
#[derive(Default)]
pub struct SignInEvidenceStore {
    kept: Mutex<HashMap<AgentId, SignInEvidence>>,
}

impl SignInEvidenceStore {
    /// Keep `evidence` for `agent` when it settled later than what is kept.
    pub fn observe(&self, agent: AgentId, evidence: SignInEvidence) {
        let mut kept = lock(&self.kept);
        if evidence.replaces(kept.get(&agent)) {
            kept.insert(agent, evidence);
        }
    }

    /// What is kept for `agent`.
    pub fn get(&self, agent: AgentId) -> Option<SignInEvidence> {
        lock(&self.kept).get(&agent).cloned()
    }
}

/// The machine's probe, with a credential that a settled turn was refused
/// with reported as not signed in until it changes.
pub struct RefusedSignIns {
    probe: Arc<dyn AgentProbe>,
    store: Arc<SignInEvidenceStore>,
}

impl RefusedSignIns {
    /// Report `probe`'s answers, corrected by what `store` kept.
    pub fn new(probe: Arc<dyn AgentProbe>, store: Arc<SignInEvidenceStore>) -> Self {
        Self { probe, store }
    }
}

impl AgentProbe for RefusedSignIns {
    fn evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence> {
        let mut evidence = self.probe.evidence(agent)?;
        if evidence.authenticated == Some(Ok(true))
            && self.store.get(agent).is_some_and(|kept| {
                kept.is_refusal() && kept.still_refused(self.probe.sign_in_version(agent).as_ref())
            })
        {
            evidence.authenticated = Some(Ok(false));
        }
        Some(evidence)
    }

    fn sign_in_version(&self, agent: AgentId) -> Option<SignInVersion> {
        self.probe.sign_in_version(agent)
    }
}

/// Turns each settled turn's report into kept evidence. A refusal reads the
/// credential's version when it is observed, on a blocking thread.
pub struct SignInObserver {
    probe: Arc<dyn AgentProbe>,
    store: Arc<SignInEvidenceStore>,
}

impl SignInObserver {
    /// Observe into `store`, reading versions from `probe`.
    pub fn new(probe: Arc<dyn AgentProbe>, store: Arc<SignInEvidenceStore>) -> Self {
        Self { probe, store }
    }

    /// Observe one report now, on the calling thread.
    pub fn observe_now(&self, agent: AgentId, settled_at_ms: u64, outcome: TurnSignIn) {
        observe(
            self.probe.as_ref(),
            &self.store,
            agent,
            settled_at_ms,
            outcome,
        );
    }
}

impl AgentSignInReports for SignInObserver {
    fn turn_settled(&self, agent: AgentId, settled_at_ms: u64, outcome: TurnSignIn) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return self.observe_now(agent, settled_at_ms, outcome);
        };
        let probe = self.probe.clone();
        let store = self.store.clone();
        runtime.spawn_blocking(move || {
            observe(probe.as_ref(), &store, agent, settled_at_ms, outcome);
        });
    }
}

fn observe(
    probe: &dyn AgentProbe,
    store: &SignInEvidenceStore,
    agent: AgentId,
    settled_at_ms: u64,
    outcome: TurnSignIn,
) {
    let evidence = match outcome {
        TurnSignIn::Worked => SignInEvidence::worked(settled_at_ms),
        TurnSignIn::Refused => SignInEvidence::refused(settled_at_ms, probe.sign_in_version(agent)),
    };
    store.observe(agent, evidence);
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
#[path = "../../../tests/agents/sign_in_evidence.rs"]
mod tests;

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use crate::agents::application::ports::{AgentProbe, AgentProbeEvidence, ProbeFailure};
use crate::agents::domain::SignInVersion;
use nessa_protocol::agents::AgentId;

pub const STANDARD_SESSION_DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandardLaunch {
    pub digest: String,
    pub program: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardSignIn {
    SignedIn,
    SignedOut,
    Undetermined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandardSession {
    pub launch: Option<StandardLaunch>,
    pub sign_in: StandardSignIn,
}

pub type StandardSessionFuture = Pin<Box<dyn Future<Output = StandardSession> + Send>>;

pub trait StandardAgentSessions: Send + Sync {
    fn agents(&self) -> Vec<AgentId>;
    fn launch(&self, agent: AgentId) -> Result<Option<StandardLaunch>, ProbeFailure>;
    fn try_session(&self, agent: AgentId) -> StandardSessionFuture;
}

#[derive(Default)]
struct Slot {
    running: bool,
    owed: bool,
    kept: Option<StandardSession>,
}

pub struct StandardSignIns {
    sessions: Arc<dyn StandardAgentSessions>,
    slots: Arc<Mutex<HashMap<AgentId, Slot>>>,
    changes: watch::Sender<()>,
}

impl StandardSignIns {
    pub fn new(sessions: Arc<dyn StandardAgentSessions>) -> Self {
        Self {
            sessions,
            slots: Arc::default(),
            changes: watch::channel(()).0,
        }
    }

    pub fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    pub fn covers(&self, agent: AgentId) -> bool {
        self.sessions.agents().contains(&agent)
    }

    pub fn recheck(&self, agent: Option<AgentId>) {
        for listed in self.sessions.agents() {
            if agent.is_none_or(|asked| asked == listed) {
                self.ask(listed);
            }
        }
    }

    pub fn status_read(&self) {
        for agent in self.sessions.agents() {
            let launch = self.sessions.launch(agent).ok().flatten();
            if self.read(agent, launch.as_ref()) != Ok(true) {
                self.ask(agent);
            }
        }
    }

    pub fn read(
        &self,
        agent: AgentId,
        current: Option<&StandardLaunch>,
    ) -> Result<bool, ProbeFailure> {
        let slots = lock(&self.slots);
        let Some(kept) = slots.get(&agent).and_then(|slot| slot.kept.as_ref()) else {
            return Err(ProbeFailure::NothingToAsk);
        };
        if current.is_none() || kept.launch.as_ref() != current {
            return Err(ProbeFailure::NothingToAsk);
        }
        match kept.sign_in {
            StandardSignIn::SignedIn => Ok(true),
            StandardSignIn::SignedOut => Ok(false),
            StandardSignIn::Undetermined => Err(ProbeFailure::Unanswered),
        }
    }

    fn ask(&self, agent: AgentId) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            tracing::warn!(
                agent = agent.name(),
                "a catalog agent sign-in check was asked for outside a runtime"
            );
            return;
        };
        {
            let mut slots = lock(&self.slots);
            let slot = slots.entry(agent).or_default();
            if slot.running {
                slot.owed = true;
                return;
            }
            slot.running = true;
        }
        runtime.spawn(ask_until_settled(
            agent,
            self.sessions.clone(),
            self.slots.clone(),
            self.changes.clone(),
        ));
    }
}

async fn ask_until_settled(
    agent: AgentId,
    sessions: Arc<dyn StandardAgentSessions>,
    slots: Arc<Mutex<HashMap<AgentId, Slot>>>,
    changes: watch::Sender<()>,
) {
    loop {
        let session = sessions.try_session(agent).await;
        tracing::info!(
            agent = agent.name(),
            sign_in = ?session.sign_in,
            "a catalog agent sign-in check finished"
        );
        let again = {
            let mut slots = lock(&slots);
            let slot = slots.entry(agent).or_default();
            slot.kept = Some(session);
            let again = slot.owed;
            slot.owed = false;
            slot.running = again;
            again
        };
        changes.send_replace(());
        if !again {
            break;
        }
    }
}

pub struct StandardReadiness {
    probe: Arc<dyn AgentProbe>,
    sign_ins: Arc<StandardSignIns>,
}

impl StandardReadiness {
    pub fn new(probe: Arc<dyn AgentProbe>, sign_ins: Arc<StandardSignIns>) -> Self {
        Self { probe, sign_ins }
    }
}

impl AgentProbe for StandardReadiness {
    fn evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence> {
        if !self.sign_ins.covers(agent) {
            return self.probe.evidence(agent);
        }
        let launch = self.sign_ins.sessions.launch(agent);
        let authenticated = match &launch {
            Ok(Some(current)) => self.sign_ins.read(agent, Some(current)),
            Ok(None) => Err(ProbeFailure::NothingToAsk),
            Err(failure) => Err(*failure),
        };
        Some(AgentProbeEvidence {
            installed: launch.map(|launch| launch.is_some()),
            authenticated: Some(authenticated),
        })
    }

    fn sign_in_version(&self, agent: AgentId) -> Option<SignInVersion> {
        self.probe.sign_in_version(agent)
    }

    fn changes(&self) -> Option<watch::Receiver<()>> {
        self.probe.changes()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
#[path = "../../../tests/agents/standard_sign_ins.rs"]
mod tests;

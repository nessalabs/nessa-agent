use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use crate::agents::application::host_environment::CaptureGeneration;
use crate::agents::application::ports::{AgentProbe, AgentProbeEvidence, ProbeFailure};
use crate::agents::domain::SignInVersion;
use nessa_protocol::agents::AgentId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandardLaunch {
    pub digest: String,
    pub program: PathBuf,
    pub capture: CaptureGeneration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardSignIn {
    SignedIn,
    SignedOut,
    Undetermined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    launch: Option<StandardLaunch>,
    sign_in: StandardSignIn,
}

pub type StandardLaunchFuture =
    Pin<Box<dyn Future<Output = Result<Option<StandardLaunch>, ProbeFailure>> + Send>>;
pub type StandardSessionFuture = Pin<Box<dyn Future<Output = StandardSignIn> + Send>>;

pub trait StandardAgentSessions: Send + Sync {
    fn agents(&self) -> Vec<AgentId>;
    fn launch(&self, agent: AgentId) -> Result<Option<StandardLaunch>, ProbeFailure>;
    fn settled_launch(&self, agent: AgentId) -> StandardLaunchFuture;
    fn try_session(&self, agent: AgentId, launch: StandardLaunch) -> StandardSessionFuture;
}

pub trait RecheckFollower: Send + Sync {
    fn applied(&self, agent: Option<AgentId>);
}

#[derive(Default)]
struct Slot {
    running: bool,
    owed: bool,
    checking: Option<StandardLaunch>,
    started: u64,
    kept: Option<Kept>,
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

    pub fn status_read(&self) {
        for agent in self.sessions.agents() {
            let Ok(Some(launch)) = self.sessions.launch(agent) else {
                continue;
            };
            let start = {
                let mut slots = lock(&self.slots);
                let slot = slots.entry(agent).or_default();
                let answered = slot
                    .kept
                    .as_ref()
                    .is_some_and(|kept| kept.launch.as_ref() == Some(&launch));
                let start = !slot.running && !answered;
                if start {
                    slot.running = true;
                }
                start
            };
            if start {
                self.spawn(agent);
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

    pub fn sign_in_version(&self, agent: AgentId) -> Option<SignInVersion> {
        let slots = lock(&self.slots);
        let slot = slots.get(&agent)?;
        slot.kept
            .as_ref()
            .map(|_| SignInVersion::new(format!("standard:{}", slot.started)))
    }

    fn ask(&self, agent: AgentId) {
        {
            let mut slots = lock(&self.slots);
            let slot = slots.entry(agent).or_default();
            if slot.running {
                slot.owed = true;
                return;
            }
            slot.running = true;
        }
        self.spawn(agent);
    }

    fn spawn(&self, agent: AgentId) {
        let runtime = tokio::runtime::Handle::try_current();
        let finished = Finished {
            agent,
            slots: self.slots.clone(),
            changes: self.changes.clone(),
            done: false,
        };
        let Ok(runtime) = runtime else {
            tracing::warn!(
                agent = agent.name(),
                "a catalog agent sign-in check was asked for outside a runtime"
            );
            return;
        };
        let sessions = self.sessions.clone();
        runtime.spawn(async move {
            loop {
                let launch = sessions.settled_launch(agent).await;
                let sign_in = match launch {
                    Ok(Some(launch)) => {
                        finished.checking(&launch);
                        sessions.try_session(agent, launch).await
                    }
                    Ok(None) | Err(_) => StandardSignIn::Undetermined,
                };
                tracing::info!(
                    agent = agent.name(),
                    ?sign_in,
                    "a catalog agent sign-in check finished"
                );
                if !finished.land(sign_in) {
                    break;
                }
            }
            finished.finish();
        });
    }
}

impl RecheckFollower for StandardSignIns {
    fn applied(&self, agent: Option<AgentId>) {
        for listed in self.sessions.agents() {
            if agent.is_none_or(|asked| asked == listed) {
                self.ask(listed);
            }
        }
    }
}

struct Finished {
    agent: AgentId,
    slots: Arc<Mutex<HashMap<AgentId, Slot>>>,
    changes: watch::Sender<()>,
    done: bool,
}

impl Finished {
    fn finish(mut self) {
        self.done = true;
    }

    fn checking(&self, launch: &StandardLaunch) {
        let mut slots = lock(&self.slots);
        let slot = slots.entry(self.agent).or_default();
        slot.checking = Some(launch.clone());
        slot.started = slot.started.wrapping_add(1);
    }

    fn land(&self, sign_in: StandardSignIn) -> bool {
        let again = {
            let mut slots = lock(&self.slots);
            let slot = slots.entry(self.agent).or_default();
            slot.kept = Some(Kept {
                launch: slot.checking.take(),
                sign_in,
            });
            let again = slot.owed;
            slot.owed = false;
            slot.running = again;
            again
        };
        self.changes.send_replace(());
        again
    }
}

impl Drop for Finished {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        {
            let mut slots = lock(&self.slots);
            let slot = slots.entry(self.agent).or_default();
            slot.kept = Some(Kept {
                launch: slot.checking.take(),
                sign_in: StandardSignIn::Undetermined,
            });
            slot.owed = false;
            slot.running = false;
        }
        self.changes.send_replace(());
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
        if self.sign_ins.covers(agent) {
            return self.sign_ins.sign_in_version(agent);
        }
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

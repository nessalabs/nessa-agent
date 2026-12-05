//! What each running agent was started with: the one record a share's use
//! is asked about while that agent runs.
//!
//! The credential a launch reads is the stored one at that moment. Changing
//! the stored credential later changes nothing for a process already running;
//! it applies from that conversation's next start, which records again. A
//! record lasts while its process runs: the launcher holds its lease, and
//! dropping it (the process ended) retires the record, so a parked agent is
//! asked about what its next start would read.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use crate::agents::application::{
    AgentCredential, AgentCredentialFailure, AgentCredentialKind, AgentCredentialSource,
    LaunchLease,
};

type Launches = Mutex<HashMap<String, (u64, Option<AgentCredentialKind>)>>;
use nessa_protocol::agents::AgentId;

/// A credential source that also keeps, for each session, the kind of
/// credential its agent's latest process started with.
pub struct LaunchedAgentCredentials {
    source: Arc<dyn AgentCredentialSource>,
    launches: Arc<Launches>,
    starts: AtomicU64,
}

/// Retires one launch's record when dropped, unless a later start of the
/// same session replaced it.
struct Retire {
    launches: Weak<Launches>,
    session: String,
    start: u64,
}

impl Drop for Retire {
    fn drop(&mut self) {
        let Some(launches) = self.launches.upgrade() else {
            return;
        };
        let mut launches = launches.lock().unwrap_or_else(PoisonError::into_inner);
        if launches
            .get(&self.session)
            .is_some_and(|(start, _)| *start == self.start)
        {
            launches.remove(&self.session);
        }
    }
}

impl LaunchedAgentCredentials {
    pub fn new(source: Arc<dyn AgentCredentialSource>) -> Self {
        Self {
            source,
            launches: Arc::new(Mutex::new(HashMap::new())),
            starts: AtomicU64::new(0),
        }
    }

    /// What `session`'s running process started with: `Some(None)` for none
    /// of Nessa's credentials, `None` when no process runs for it here.
    pub fn started_with(&self, session: &str) -> Option<Option<AgentCredentialKind>> {
        self.launches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(session)
            .map(|(_, kind)| *kind)
    }
}

impl AgentCredentialSource for LaunchedAgentCredentials {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        self.source.read(agent)
    }

    fn launched(&self, session: &str, kind: Option<AgentCredentialKind>) -> Option<LaunchLease> {
        let start = self.starts.fetch_add(1, Ordering::Relaxed);
        self.launches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(session.to_owned(), (start, kind));
        Some(LaunchLease::new(Retire {
            launches: Arc::downgrade(&self.launches),
            session: session.to_owned(),
            start,
        }))
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/launched_credentials.rs"]
mod tests;

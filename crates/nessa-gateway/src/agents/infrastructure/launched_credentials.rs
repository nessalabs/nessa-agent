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

type Launches = Mutex<HashMap<String, (u64, AgentId, Option<AgentCredentialKind>)>>;
use nessa_protocol::agents::AgentId;

/// A credential source that also keeps, for each session, the kind of
/// credential its agent's latest process started with.
pub struct LaunchedAgentCredentials {
    source: Arc<dyn AgentCredentialSource>,
    records: Arc<Records>,
}

/// The one record of what each session's latest process started with,
/// shared by every source a launch reads through.
#[derive(Default)]
struct Records {
    launches: Arc<Launches>,
    starts: AtomicU64,
}

impl Records {
    fn launched(
        &self,
        session: &str,
        agent: AgentId,
        kind: Option<AgentCredentialKind>,
    ) -> LaunchLease {
        let start = self.starts.fetch_add(1, Ordering::Relaxed);
        self.launches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(session.to_owned(), (start, agent, kind));
        LaunchLease::new(Retire {
            launches: Arc::downgrade(&self.launches),
            session: session.to_owned(),
            start,
        })
    }
}

/// Another credential, such as an account's own key, read as it is and
/// recorded in the same records.
struct Recorded {
    source: Arc<dyn AgentCredentialSource>,
    records: Arc<Records>,
}

impl AgentCredentialSource for Recorded {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        self.source.read(agent)
    }

    fn launched(
        &self,
        session: &str,
        agent: AgentId,
        kind: Option<AgentCredentialKind>,
    ) -> Option<LaunchLease> {
        Some(self.records.launched(session, agent, kind))
    }

    fn recording(&self, source: Arc<dyn AgentCredentialSource>) -> Arc<dyn AgentCredentialSource> {
        Arc::new(Recorded {
            source,
            records: self.records.clone(),
        })
    }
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
            .is_some_and(|(start, _, _)| *start == self.start)
        {
            launches.remove(&self.session);
        }
    }
}

impl LaunchedAgentCredentials {
    pub fn new(source: Arc<dyn AgentCredentialSource>) -> Self {
        Self {
            source,
            records: Arc::default(),
        }
    }

    /// What `session`'s running process of `agent` started with: `Some(None)`
    /// for none of Nessa's credentials, `None` when no process of that agent
    /// runs for it here.
    pub fn started_with(
        &self,
        session: &str,
        agent: AgentId,
    ) -> Option<Option<AgentCredentialKind>> {
        self.records
            .launches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(session)
            .filter(|(_, launched, _)| *launched == agent)
            .map(|(_, _, kind)| *kind)
    }
}

impl AgentCredentialSource for LaunchedAgentCredentials {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        self.source.read(agent)
    }

    fn launched(
        &self,
        session: &str,
        agent: AgentId,
        kind: Option<AgentCredentialKind>,
    ) -> Option<LaunchLease> {
        Some(self.records.launched(session, agent, kind))
    }

    fn recording(&self, source: Arc<dyn AgentCredentialSource>) -> Arc<dyn AgentCredentialSource> {
        Arc::new(Recorded {
            source,
            records: self.records.clone(),
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/launched_credentials.rs"]
mod tests;

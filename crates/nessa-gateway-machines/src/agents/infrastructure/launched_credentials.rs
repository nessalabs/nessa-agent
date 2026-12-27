use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use crate::agents::application::{
    AgentCredential, AgentCredentialFailure, AgentCredentialKind, AgentCredentialSource,
    LaunchLease,
};

type Launches = Mutex<HashMap<String, (u64, AgentId, Option<AgentCredentialKind>)>>;
use nessa_types::agents::AgentId;

pub struct LaunchedAgentCredentials {
    source: Arc<dyn AgentCredentialSource>,
    records: Arc<Records>,
}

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

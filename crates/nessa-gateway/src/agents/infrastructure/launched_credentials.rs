//! What each running agent was started with: the one record a share's use
//! is asked about while that agent runs.
//!
//! The credential a launch reads is the stored one at that moment. Changing
//! the stored credential later changes nothing for a process already running;
//! it applies from that conversation's next start, which records again.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::agents::application::{
    AgentCredential, AgentCredentialFailure, AgentCredentialKind, AgentCredentialSource,
};
use nessa_protocol::agents::AgentId;

/// A credential source that also keeps, for each session, the kind of
/// credential its agent's latest process started with.
pub struct LaunchedAgentCredentials {
    source: Arc<dyn AgentCredentialSource>,
    launches: Mutex<HashMap<String, Option<AgentCredentialKind>>>,
}

impl LaunchedAgentCredentials {
    pub fn new(source: Arc<dyn AgentCredentialSource>) -> Self {
        Self {
            source,
            launches: Mutex::new(HashMap::new()),
        }
    }

    /// What `session`'s latest process started with: `Some(None)` for none of
    /// Nessa's credentials, `None` when no process was started for it here.
    pub fn started_with(&self, session: &str) -> Option<Option<AgentCredentialKind>> {
        self.launches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(session)
            .copied()
    }
}

impl AgentCredentialSource for LaunchedAgentCredentials {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        self.source.read(agent)
    }

    fn launched(&self, session: &str, kind: Option<AgentCredentialKind>) {
        self.launches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(session.to_owned(), kind);
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/launched_credentials.rs"]
mod tests;

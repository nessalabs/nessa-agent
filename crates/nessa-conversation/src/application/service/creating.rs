pub(super) mod create;
pub(super) mod creation;
pub(super) mod identity;
pub(super) mod open;
pub(super) mod opening_resources;
mod other_machines;
pub(super) mod owned_threads;
pub(super) mod reply_styles;
pub(super) mod sandboxes;
pub(super) mod step_agents;

use super::OpenPreparation;
use crate::application::ConversationCreationAudit;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::MessageCommitClock;
use std::collections::HashMap;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, OnceLock};
use tokio::sync::{Mutex, Semaphore};

pub(super) struct CreatingState {
    input_file_slots: Arc<Semaphore>,
    message_commit_clock: Arc<dyn MessageCommitClock>,
    creation_audit: Arc<dyn ConversationCreationAudit>,
    /// Fetches restored history before a serving session is opened, so a send
    /// cannot create an empty stream that a later fetch then refuses to replace.
    before_open: OnceLock<Arc<dyn OpenPreparation>>,
    ownership_preparations: Mutex<HashMap<SessionId, owned_threads::PendingPreparation>>,
    /// How agents talk; unbound, no agent is told a style.
    reply_styles: reply_styles::ReplyStyleBinding,
    step_agents: step_agents::StepAgentBinding,
    /// Places held by creations between their capacity check and their slot:
    /// a creation writes its metadata and audit in between, so two creations
    /// of different conversations at the last place must not both pass the
    /// check and one then be refused after it was saved. Taken only under the
    /// `conversations` lock, and counted by every capacity check there.
    creating: AtomicUsize,
}

impl CreatingState {
    pub(super) fn new(
        message_commit_clock: Arc<dyn MessageCommitClock>,
        creation_audit: Arc<dyn ConversationCreationAudit>,
    ) -> Self {
        Self {
            input_file_slots: Arc::new(Semaphore::new(16)),
            message_commit_clock,
            creation_audit,
            before_open: OnceLock::new(),
            ownership_preparations: Mutex::new(HashMap::new()),
            reply_styles: Default::default(),
            step_agents: Default::default(),
            creating: AtomicUsize::new(0),
        }
    }

    #[cfg(test)]
    pub(super) fn replace_audit(&mut self, audit: Arc<dyn ConversationCreationAudit>) {
        self.creation_audit = audit;
    }

    #[cfg(test)]
    pub(super) fn replace_commit_clock(&mut self, clock: Arc<dyn MessageCommitClock>) {
        self.message_commit_clock = clock;
    }
}

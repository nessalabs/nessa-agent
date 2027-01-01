pub(super) mod chat_databases;
pub(super) mod chat_setup;
mod chat_work;
mod combining;
pub(super) mod create;
pub(super) mod creation;
pub(super) mod identity;
pub(super) mod open;
pub(super) mod opening_failures;
pub(super) mod opening_resources;
mod other_machines;
mod owned_places;
pub(super) mod owned_threads;
pub(super) mod reply_styles;
pub(super) mod sandboxes;
mod saved_starts;
pub(super) mod step_agents;
pub(super) mod tools;

use super::OpenPreparation;
use crate::application::{ConversationCreationAudit, SavedStarts};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::MessageCommitClock;
use std::collections::HashMap;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use tokio::sync::{Mutex, Semaphore};

pub(super) struct CreatingState {
    input_file_slots: Arc<Semaphore>,
    message_commit_clock: Arc<dyn MessageCommitClock>,
    creation_audit: Arc<dyn ConversationCreationAudit>,
    before_open: Option<Arc<dyn OpenPreparation>>,
    ownership_preparations: Mutex<HashMap<SessionId, owned_threads::PendingPreparation>>,
    reply_styles: reply_styles::ReplyStyleBinding,
    saved_starts: Option<Arc<dyn SavedStarts>>,
    step_agents: step_agents::StepAgentBinding,
    tools: tools::ToolBinding,
    creating: AtomicUsize,
}

impl CreatingState {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        message_commit_clock: Arc<dyn MessageCommitClock>,
        creation_audit: Arc<dyn ConversationCreationAudit>,
        before_open: Option<Arc<dyn OpenPreparation>>,
        reply_styles: Option<Arc<dyn reply_styles::ReplyStyleStore>>,
        saved_starts: Option<Arc<dyn SavedStarts>>,
        step_agents: Option<Arc<dyn step_agents::StepAgentStore>>,
        startable_agents: Option<Arc<dyn step_agents::StartableAgents>>,
        tools: Option<Arc<dyn tools::ToolStore>>,
    ) -> Self {
        Self {
            input_file_slots: Arc::new(Semaphore::new(16)),
            message_commit_clock,
            creation_audit,
            before_open,
            ownership_preparations: Mutex::new(HashMap::new()),
            reply_styles: reply_styles::ReplyStyleBinding::new(reply_styles),
            saved_starts,
            step_agents: step_agents::StepAgentBinding::new(step_agents, startable_agents),
            tools: tools::ToolBinding::new(tools),
            creating: AtomicUsize::new(0),
        }
    }

    #[cfg(test)]
    pub(super) fn replace_commit_clock(&mut self, clock: Arc<dyn MessageCommitClock>) {
        self.message_commit_clock = clock;
    }
}

//! The ready-made parts, each from the crate that has it.

pub(crate) mod claude;

use nessa_agent_domain::agent_execution::prompts::SystemPrompt;
use nessa_agent_ports::agent_execution::{
    executions::ExecutionAudit,
    providers::ApprovalMode,
    sessions::{MessageCommitClock, SessionStorage},
};
use nessa_session_store::{InMemoryStorage, RuntimeMessageCommitClock};
use std::{path::PathBuf, sync::Arc};

/// What was asked of an agent program.
pub(crate) struct Wanted {
    /// The folder it works in.
    pub workspace: PathBuf,
    /// The model's id, or `None` for the agent's default.
    pub model: Option<String>,
    /// What it may do before it asks.
    pub access: ApprovalMode,
    /// What replaces its own instructions.
    pub instructions: Option<SystemPrompt>,
    /// Who is told of permissions.
    pub audit: Arc<dyn ExecutionAudit>,
}

/// Sessions that are gone with this process.
pub(crate) fn sessions_in_memory() -> Arc<dyn SessionStorage> {
    Arc::new(InMemoryStorage::new())
}

/// The clock of this computer.
pub(crate) fn commit_clock() -> Arc<dyn MessageCommitClock> {
    Arc::new(RuntimeMessageCommitClock::new())
}

//! The ready-made parts, each from the crate that has it.

pub(crate) mod vendors;

use nessa_agent_domain::agent_execution::prompts::SystemPrompt;
use nessa_agent_engine::handles::StartFault;
use nessa_agent_ports::agent_execution::{
    executions::ExecutionAudit,
    providers::{AgentProvider, ApprovalMode},
    sessions::{MessageCommitClock, SessionStorage},
};
use nessa_session_store::{InMemoryStorage, RuntimeMessageCommitClock};
use std::{path::PathBuf, sync::Arc};

/// An agent that [`AgentBuilder`](crate::AgentBuilder) can run, such as
/// [`Claude`](crate::Claude). Only this crate has them.
pub trait AgentProgram: Provides {}

/// How an [`AgentProgram`] becomes a provider.
pub trait Provides: Send + Sync + 'static {
    /// Nothing is started or read from the agent here.
    ///
    /// # Errors
    /// A setting is wrong, or the agent does not offer it.
    fn provider(&self, wanted: Wanted) -> Result<Arc<dyn AgentProvider>, StartFault>;
}

/// What was asked of an agent program.
#[derive(Clone)]
pub struct Wanted {
    /// The folder it works in.
    pub workspace: PathBuf,
    /// The model's id, or `None` for the agent's default.
    pub model: Option<String>,
    /// What it may do before it asks.
    pub approval_mode: ApprovalMode,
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

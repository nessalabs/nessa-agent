//! What an agent does, read in one moment.
//!
//! ```text
//! lifecycle state, one lock -> phase, every message taken and not ended
//! ```

use super::lifecycle::Named;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_ports::agent_execution::agents::AttachmentStatus;
use tokio::sync::watch;

/// What an agent can do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Its program was not started. Messages can wait already.
    NotStarted,
    /// Its program starts, or is started again.
    Starting,
    /// It takes messages and runs them.
    Ready,
    /// It stopped after a failure and goes on by itself, at the latest with the
    /// next message.
    Recovering,
    /// It stopped after a failure and cannot go on. Close it.
    NeedsClose,
    /// A close has begun. It takes no new message.
    Closing,
    /// It takes nothing any more. When its program may still run, the close
    /// failed: close it again.
    Closed,
}

/// How far a message is that was taken and has not ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// It waits for its turn.
    Waits,
    /// Its turn has come, and the agent program does not have it yet.
    Starts,
    /// The agent program has it.
    Runs,
    /// Its outcome is known, or it was stopped, and that is being saved.
    Ends,
}

/// One reading of an agent.
pub(crate) struct Reading {
    pub phase: Phase,
    /// In the order they were taken.
    pub unfinished: Vec<(Named, Stage)>,
    pub may_hold_program: bool,
    pub program_group: Option<watch::Receiver<u32>>,
    pub attachment: AttachmentStatus,
    /// The run whose turn it is.
    pub running: Option<ExecutionId>,
}

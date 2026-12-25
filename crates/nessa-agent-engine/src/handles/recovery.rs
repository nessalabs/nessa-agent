//! The messages whose turn was cut, and going on with them.

use super::{
    errors::{self, EvidenceFault, RecoveryError},
    Agent, Turn,
};
use crate::agent_execution::{
    agents::{AgentError, NextRun, RecoveryFailure},
    providers::ApprovalMode,
};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiation};

/// The messages that a restart, a crash or a failure that passes cut, and that are not
/// over. From [`Agent::recovery`](super::Agent::recovery).
///
/// Opening or starting an agent goes on with none of them: a program does that here, or
/// ends them. A call goes on when its caller stops waiting.
#[derive(Clone, Debug)]
pub struct Recovery {
    handle: Agent,
}

/// A message that is owed a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owed {
    id: ExecutionId,
    run: ExecutionId,
    sent_by: String,
    started_by: Initiation,
    ran: bool,
}

impl Owed {
    /// The message's id.
    pub fn id(&self) -> &str {
        self.id.as_str()
    }

    /// The id that the session's records have for its newest run, for a host that reads
    /// them.
    pub fn run(&self) -> &str {
        self.run.as_str()
    }

    /// Who sent it: the [`Actor::principal`](super::Actor::principal) of the agent it was
    /// sent through.
    pub fn sent_by(&self) -> &str {
        &self.sent_by
    }

    /// What started it, for a host that has several kinds.
    pub fn started_by(&self) -> &Initiation {
        &self.started_by
    }

    /// Whether the agent may have begun on it. It is told so when the message goes on, and
    /// looks at what is done already.
    pub fn may_have_begun(&self) -> bool {
        self.ran
    }
}

/// Which message to go on with. Its id is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resume {
    id: String,
    mode: Option<ApprovalMode>,
}

impl Resume {
    /// Go on with the message `id`.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            mode: None,
        }
    }

    /// Only while the agent has this approval mode.
    #[must_use]
    pub fn approval_mode(mut self, mode: ApprovalMode) -> Self {
        self.mode = Some(mode);
        self
    }
}
impl From<&str> for Resume {
    fn from(id: &str) -> Self {
        Self::new(id)
    }
}
impl From<String> for Resume {
    fn from(id: String) -> Self {
        Self::new(id)
    }
}

impl Recovery {
    pub(super) fn new(handle: Agent) -> Self {
        Self { handle }
    }

    /// Every message that [`Recovery::resume`] can go on with, in the order they were
    /// sent. One that a later message or a usage limit holds back is not in it.
    pub async fn list(&self) -> Vec<Owed> {
        let owed = self.handle.engine().owed_messages().await.into_iter();
        owed.map(|owed| Owed {
            id: owed.message,
            run: owed.turn.execution_id().clone(),
            sent_by: owed.turn.submitted_by().principal_id().to_owned(),
            started_by: owed.turn.initiation().clone(),
            ran: owed.ran,
        })
        .collect()
    }

    /// Go on with a message. The agent gets it again, with a notice that it was cut and
    /// that some of it may be done, and the returned [`Turn`] has the same id. It is
    /// recorded as asked by who acts, and the message as sent by who sent it.
    ///
    /// # Errors
    /// [`RecoveryError::NotOwed`] when another call goes on with it already.
    pub async fn resume(&self, message: impl Into<Resume>) -> Result<Turn, RecoveryError> {
        let Resume { id, mode } = message.into();
        let id = known(id)?;
        let engine = self.handle.engine();
        let resumed = engine.resume_message(id, self.handle.acts(), mode).await;
        let NextRun {
            message,
            run,
            feed,
            result,
            unrecorded,
        } = resumed.map_err(|failure| errors::recovery_failure(failure, engine.stopped()))?;
        let turn = self.handle.turn_of(message, run, feed, result);
        match unrecorded {
            None => Ok(turn),
            Some(error) => Err(RecoveryError::Unrecorded {
                turn: Some(turn),
                missing: match error {
                    AgentError::Storage(_) => EvidenceFault::Store,
                    _ => EvidenceFault::Audit,
                },
            }),
        }
    }

    /// End a message without the turn it is owed, also one that something holds back. It
    /// never stops a turn that runs, and it needs no started agent, nor an open one:
    /// [`Turn::stop`] is for a person who wants the message to end. Ok also when it was
    /// declined before.
    ///
    /// # Errors
    /// [`RecoveryError::NotOwed`] when it runs, waits or is over.
    pub async fn decline(&self, message: &str) -> Result<(), RecoveryError> {
        let id = known(message.to_owned())?;
        let engine = self.handle.engine();
        let declined = engine.decline_message(&id, self.handle.acts()).await;
        declined.map_err(|failure| errors::recovery_failure(failure, engine.stopped()))
    }

    /// Write down every ending that is known and was not saved: of turns that had ended
    /// when the process died, and of earlier stops and declines whose save failed. It asks
    /// the agent nothing, and needs no started one.
    ///
    /// # Errors
    /// One of them could not be written. The others were tried.
    pub async fn settle(&self) -> Result<(), RecoveryError> {
        let settled = self.handle.engine().settle_known().await;
        settled.map_err(|error| errors::settle_failure(&error))
    }
}

fn known(id: String) -> Result<ExecutionId, RecoveryError> {
    ExecutionId::new(id).map_err(|_| errors::recovery_failure(RecoveryFailure::NotOwed, None))
}

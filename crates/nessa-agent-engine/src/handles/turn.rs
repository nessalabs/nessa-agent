//! One message, and what the agent does with it.

use super::{
    agent::Actor,
    errors::{ended_by, stop_failure, StopError, TurnError},
    reviews::{Permission, Question, Review, ReviewId},
};
use crate::agent_execution::{
    agents::{Agent as Engine, AgentError, Fed, Settlement, TurnFeed, WeakAgent},
    caller_wake::{contain_caller_wake, CallerWaiter},
    executions::{ExecutionUpdate, PlanProgress},
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, ExecutionOutcome, MessageKind, SchedulingCause},
    permissions::ReviewDeclineStage,
    sessions::SessionId,
    tools::{ToolCallId, ToolCallUpdate},
};
use std::{fmt, sync::Arc};
use tokio::sync::watch;
use uuid::Uuid;

/// A message to send. A `&str` or a `String` turns into one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTurn {
    id: String,
    text: String,
}

impl NewTurn {
    /// Say `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            text: text.into(),
        }
    }

    /// Name the turn. Keep the id before sending, and the same call can be made
    /// again after a lost answer without sending the message twice.
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    pub(super) fn into_parts(self) -> (String, String) {
        (self.id, self.text)
    }
}

impl From<&str> for NewTurn {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}
impl From<String> for NewTurn {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

/// Something the agent did in a turn.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TurnEvent {
    /// The next piece of the answer.
    Text(String),
    /// The next piece of what the agent shows of its thinking.
    Thought(String),
    /// A tool call began or changed. Only the fields that changed are set.
    Tool(ToolCallUpdate),
    /// The same, for a tool call of a subagent.
    SubagentTool {
        /// The tool call that runs the subagent.
        parent: ToolCallId,
        /// What began or changed.
        update: ToolCallUpdate,
    },
    /// The agent waits for a person. Answer it through
    /// [`Agent::reviews`](super::Agent::reviews).
    Review(Review),
    /// This review ended without an answer from a person: it was withdrawn or
    /// its time ran out. For a question, this also follows an answer.
    ReviewClosed(ReviewId),
    /// A tool call was refused without asking anybody: this agent may not use
    /// that tool here. The turn goes on, or ends if a rule says so.
    ToolRefused {
        /// The tool, as the agent named it.
        tool: Option<String>,
    },
    /// How far the agent is through its plan. Each replaces the one before.
    Plan(PlanProgress),
    /// Events are missing here: the reader was slow, or joined a turn that had
    /// begun. A missed one may have been a review, and
    /// [`Reviews::list`](super::Reviews::list) still has it.
    Skipped,
}

impl TurnEvent {
    fn of(fed: Fed) -> Option<Self> {
        let event = match fed {
            Fed::Gap => return Some(Self::Skipped),
            Fed::Event(event) => event,
        };
        let turn = event.execution_id().clone();
        Some(match event.into_update() {
            ExecutionUpdate::Message(chunk) => match chunk.kind() {
                MessageKind::Text => Self::Text(chunk.as_str().to_owned()),
                MessageKind::Thought => Self::Thought(chunk.as_str().to_owned()),
            },
            ExecutionUpdate::Tool(update) => Self::Tool(update),
            ExecutionUpdate::SubagentTool { parent_id, update } => Self::SubagentTool {
                parent: parent_id,
                update,
            },
            ExecutionUpdate::PermissionRequested {
                id,
                observation,
                input,
                options,
                ..
            } => Self::Review(Review::Permission(Permission::asked(
                turn,
                id,
                observation.title().clone(),
                input,
                options,
            ))),
            ExecutionUpdate::QuestionAsked { id, question } => {
                Self::Review(Review::Question(Question::asked(turn, id, question)))
            }
            ExecutionUpdate::PermissionCancelled(record) => {
                Self::ReviewClosed(ReviewId::of_permission(record.request().id()))
            }
            ExecutionUpdate::DeadlineAnswered { id, .. } => {
                Self::ReviewClosed(ReviewId::of_permission(&id))
            }
            ExecutionUpdate::QuestionClosed { id } => {
                Self::ReviewClosed(ReviewId::of_question(&id))
            }
            ExecutionUpdate::Plan(progress) => Self::Plan(progress),
            ExecutionUpdate::ReviewDeclined(refused)
                if refused.stage() == ReviewDeclineStage::Selected =>
            {
                Self::ToolRefused {
                    tool: refused.decline().declared().map(str::to_owned),
                }
            }
            ExecutionUpdate::ReviewDeclined(_) | ExecutionUpdate::Finished(_) => return None,
        })
    }
}

/// One turn of an agent, for one reader.
///
/// Dropping it stops nothing. It does not keep the agent either: hold an
/// [`Agent`](super::Agent) while its reviews may need an answer.
pub struct Turn {
    id: ExecutionId,
    engine: WeakAgent,
    actor: Arc<Actor>,
    session: SessionId,
    feed: Arc<TurnFeed>,
    result: watch::Receiver<Settlement>,
    ended: bool,
}

impl fmt::Debug for Turn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Turn")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Turn {
    pub(super) fn new(
        id: ExecutionId,
        engine: &Engine,
        actor: Arc<Actor>,
        feed: Arc<TurnFeed>,
        result: watch::Receiver<Settlement>,
    ) -> Self {
        Self {
            id,
            engine: engine.downgrade(),
            actor,
            session: engine.session_manager().id().clone(),
            feed,
            result,
            ended: false,
        }
    }

    /// The turn's id, which [`NewTurn::id`] set or a random one.
    pub fn id(&self) -> &str {
        self.id.as_str()
    }

    /// The next event, or `None` once the turn has ended and every event was
    /// given. It keeps at most 256 unread events and 32 MiB of them, and the
    /// newest always. The oldest go first, and [`TurnEvent::Skipped`] says so.
    ///
    /// Dropping the returned future loses no event.
    pub async fn next(&mut self) -> Option<TurnEvent> {
        contain_caller_wake(CallerWaiter::Events(self.session.clone()), async {
            loop {
                self.ended |= self.result.borrow_and_update().is_some();
                while let Some(fed) = self.feed.take() {
                    if let Some(event) = TurnEvent::of(fed) {
                        return Some(event);
                    }
                }
                if self.ended {
                    return None;
                }
                tokio::select! {
                    () = self.feed.arrived() => {}
                    changed = self.result.changed() => self.ended |= changed.is_err(),
                }
            }
        })
        .await
    }

    /// Stop this turn, whether it waits, is being prepared or runs. The turns behind
    /// it go on. It answers before the turn has ended; [`Turn::result`] waits for
    /// that. It goes on when the caller stops waiting.
    ///
    /// The turn is recorded as stopped by who acts through the agent. That is saved
    /// with how the turn ends, unless it waited: a crash or a full disk before then can
    /// leave the turn owed.
    ///
    /// # Errors
    /// [`StopError::Ended`] when there is nothing left to stop, and
    /// [`StopError::Unsupported`] when this agent cannot stop one turn that runs.
    /// [`StopError::Closed`] when a close or a failure ends the turn already. In the
    /// other cases the stop may have worked: [`StopError::Undelivered`] when the agent
    /// may not have been told, and [`StopError::Unrecorded`] when a record is missing.
    pub async fn stop(&self) -> Result<(), StopError> {
        let Some(engine) = self.engine.upgrade() else {
            return Err(StopError::Ended);
        };
        let stopped = engine.stop_turn(self.id.clone(), self.actor.acts()).await;
        stopped.map_err(stop_failure)
    }

    /// How the turn ended. It waits for that, needs no event to be read, and can
    /// be asked again.
    ///
    /// A stopped turn ends as cancelled, also one that never ran. One that failed
    /// before it saw the stop, or that ended first, says that.
    /// A turn that [`Close::ForRestart`](super::Close::ForRestart) cuts ends as
    /// cancelled too, and the session still owes it.
    ///
    /// # Errors
    /// The turn failed, or ended well and something after it failed
    /// ([`TurnFault::AfterEnd`](super::TurnFault::AfterEnd)).
    pub async fn result(&self) -> Result<ExecutionOutcome, TurnError> {
        let mut result = self.result.clone();
        contain_caller_wake(CallerWaiter::Receipt(self.id.clone()), async move {
            let settled = result.wait_for(Option::is_some).await;
            let settled = settled.ok().and_then(|settled| settled.clone());
            let (error, record) = match settled {
                Some(settled) => match settled.result {
                    Ok(outcome) => return Ok(outcome),
                    Err(AgentError::Closed)
                        if ended_by(settled.record, SchedulingCause::Withdrawn)
                            || ended_by(settled.record, SchedulingCause::TurnStopped) =>
                    {
                        return Ok(ExecutionOutcome::Cancelled)
                    }
                    Err(error) => (error, settled.record),
                },
                None => (AgentError::SubmissionUnresolved, None),
            };
            Err(TurnError::new(&error, record))
        })
        .await
    }
}

#[cfg(test)]
#[path = "../../tests/handles/turn.rs"]
mod tests;

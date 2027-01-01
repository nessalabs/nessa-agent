//! One message, and what the agent does with it.

use super::{
    actor::Actor,
    errors::{ended_by, stop_failure, StopError, TurnError},
    reviews::{Permission, Question, Review, ReviewId},
};
use crate::agent_execution::{
    agents::{
        Agent as Engine, AgentError, Fed, Settlement, StoppedTurn as Stopped, TurnFeed, WeakAgent,
    },
    caller_wake::{contain_caller_wake, CallerWaiter},
    executions::{AdmissionNotice, AfterSaveCheck, ExecutionUpdate, PlanProgress},
    providers::ApprovalMode,
    sessions::NoteCandidates,
};
use nessa_agent_domain::agent_execution::{
    executions::{
        ExecutionId, ExecutionOutcome, HostTurnFacts, Initiation, MessageKind, SchedulingCause,
    },
    permissions::ReviewDeclineStage,
    prompts::{LinkedFile, PromptText, UserMessage},
    sessions::SessionId,
    tools::{ToolCallId, ToolCallUpdate},
    ExecutionError,
};
use std::{fmt, sync::Arc};
use tokio::sync::watch;
use uuid::Uuid;

/// A message to send. A `&str` or a `String` turns into one.
#[derive(Clone, Debug)]
pub struct NewTurn {
    pub(super) id: String,
    says: Says,
    files: Vec<String>,
    pub(super) mode: Option<ApprovalMode>,
    pub(super) host: HostTurn,
}

#[derive(Clone, Debug)]
enum Says {
    Text(String),
    Built(Box<UserMessage>),
}

/// What only a host that serves many people says about a message, such as our own
/// server. Any other program needs none of it.
#[derive(Clone)]
pub struct HostTurn {
    /// What started the turn.
    pub started_by: Initiation,
    /// What the host saves with the turn. The next run of the message has it too, and the
    /// same message sent again has to have it.
    pub facts: Option<HostTurnFacts>,
    /// Which notes that were left in the session the turn may take, and which not any
    /// more. A turn that waits behind another takes none.
    pub notes: NoteCandidates,
    /// How much of the model's window is kept free for its answer, or `None` for the most
    /// that the model answers.
    pub answer_tokens: Option<u32>,
    /// Told once when [`Agent::send`](super::Agent::send) has queued the message, before
    /// it runs.
    pub admitted: Option<Arc<dyn AdmissionNotice>>,
    /// Asked once when [`Agent::steer`](super::Agent::steer) has saved the message, before
    /// the agent gets it. It is not asked on an agent that cannot take a message into a
    /// turn that runs.
    pub check: Option<Arc<dyn AfterSaveCheck>>,
}

impl HostTurn {
    /// A turn that `started_by` started, and nothing else.
    pub fn new(started_by: Initiation) -> Self {
        Self {
            started_by,
            facts: None,
            notes: NoteCandidates::default(),
            answer_tokens: None,
            admitted: None,
            check: None,
        }
    }
}

impl fmt::Debug for HostTurn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostTurn")
            .field("started_by", &self.started_by)
            .finish_non_exhaustive()
    }
}

impl NewTurn {
    /// Say `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            says: Says::Text(text.into()),
            files: Vec::new(),
            mode: None,
            host: HostTurn::new(Initiation::owner()),
        }
    }

    /// For a host only: a message that it built, with images, for example, or with a word
    /// on who sent it.
    pub fn built(message: UserMessage) -> Self {
        Self {
            says: Says::Built(Box::new(message)),
            ..Self::new("")
        }
    }

    /// Name the turn. Keep the id before sending, and the same call can be made
    /// again after a lost answer without sending the message twice.
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }

    /// Point the agent at the file at this absolute path. The agent opens it by itself,
    /// so it has to be allowed to. With a file the text may be empty. A [`NewTurn::built`]
    /// message has its own files.
    #[must_use]
    pub fn file(mut self, path: impl Into<String>) -> Self {
        self.files.push(path.into());
        self
    }

    /// Send it only while the agent has this approval mode, so that a mode somebody
    /// changed meanwhile never meets a message written for the old one.
    #[must_use]
    pub fn approval_mode(mut self, mode: ApprovalMode) -> Self {
        self.mode = Some(mode);
        self
    }

    /// For a host only: what it says about the message.
    #[must_use]
    pub fn host(mut self, host: HostTurn) -> Self {
        self.host = host;
        self
    }

    pub(super) fn message(&self) -> Result<UserMessage, ExecutionError> {
        let text = match &self.says {
            Says::Built(message) => return Ok((**message).clone()),
            Says::Text(text) => text,
        };
        let files = self.files.iter().cloned().map(LinkedFile::new);
        let files = files.collect::<Result<Vec<_>, _>>()?;
        let bare = text.is_empty() && !files.is_empty();
        let text = (!bare).then(|| PromptText::new(text.clone()));
        UserMessage::new(text.transpose()?, Vec::new(), files, Vec::new())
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
    fn of(fed: Fed, message: &ExecutionId) -> Option<Self> {
        let event = match fed {
            Fed::Gap => return Some(Self::Skipped),
            Fed::Event(event) => event,
        };
        let run = event.execution_id().clone();
        let turn = message.clone();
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
                run,
                id,
                observation.title().clone(),
                input,
                options,
            ))),
            ExecutionUpdate::QuestionAsked { id, question } => {
                Self::Review(Review::Question(Question::asked(turn, run, id, question)))
            }
            ExecutionUpdate::PermissionCancelled(record) => {
                Self::ReviewClosed(ReviewId::of_permission(&run, record.request().id()))
            }
            ExecutionUpdate::DeadlineAnswered { id, .. } => {
                Self::ReviewClosed(ReviewId::of_permission(&run, &id))
            }
            ExecutionUpdate::QuestionClosed { id }
            | ExecutionUpdate::QuestionAnswered { id, .. } => {
                Self::ReviewClosed(ReviewId::of_question(&run, &id))
            }
            ExecutionUpdate::Plan(progress) => Self::Plan(progress),
            ExecutionUpdate::ReviewDeclined(refused)
                if refused.stage() == ReviewDeclineStage::Selected =>
            {
                Self::ToolRefused {
                    tool: refused.decline().declared().map(str::to_owned),
                }
            }
            ExecutionUpdate::PermissionAnswered { .. }
            | ExecutionUpdate::ReviewDeclined(_)
            | ExecutionUpdate::Finished(_) => return None,
        })
    }
}

/// One message and the turn it has, for one reader.
///
/// A message whose turn was cut by a restart goes on in another turn once
/// [`Recovery::resume`](super::Recovery::resume) says so. This reads the one that was the
/// newest when it was made, and [`Agent::turn`](super::Agent::turn) gives a new one.
///
/// Dropping it stops nothing. It does not keep the agent either: hold an
/// [`Agent`](super::Agent) while its reviews may need an answer.
pub struct Turn {
    id: ExecutionId,
    run: ExecutionId,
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
        run: ExecutionId,
        engine: &Engine,
        actor: Arc<Actor>,
        feed: Arc<TurnFeed>,
        result: watch::Receiver<Settlement>,
    ) -> Self {
        Self {
            id,
            run,
            engine: engine.downgrade(),
            actor,
            session: engine.session_manager().id().clone(),
            feed,
            result,
            ended: false,
        }
    }

    /// The message's id, which [`NewTurn::id`] set or a random one. It stays the same in
    /// every turn that the message goes on in.
    pub fn id(&self) -> &str {
        self.id.as_str()
    }

    /// The id that the session's records have for this run of the message, for a host that
    /// reads them.
    pub fn run(&self) -> &str {
        self.run.as_str()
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
                    if let Some(event) = TurnEvent::of(fed, &self.id) {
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

    /// Stop the message, whether it waits, is being prepared or runs, or is owed a turn.
    /// It acts on its newest turn, also when this one is an earlier one. The messages
    /// behind it go on. While an ending is being saved it waits for that.
    ///
    /// Ok means that the stop is saved, under the name of who acts through the agent, and
    /// that nothing goes on with the message, also after a crash. It can come before the
    /// turn has ended; [`Turn::result`] waits for that. The stop goes on when the caller
    /// stops waiting.
    ///
    /// # Errors
    /// [`StopError::Ended`] when the message is over for good, and
    /// [`StopError::Unsupported`] when this agent cannot stop one turn that runs.
    /// [`StopError::Closed`] when the agent is closed or closing, or when nobody holds it
    /// any more: the message may still be owed. In the
    /// other cases the stop may have worked: [`StopError::Undelivered`] when the agent
    /// may not have been told, and [`StopError::Unrecorded`] when a record is missing.
    pub async fn stop(&self) -> Result<Stopped, StopError> {
        let Some(engine) = self.engine.upgrade() else {
            return Err(StopError::Closed);
        };
        let stopped = engine.stop_turn(self.id.clone(), self.actor.acts()).await;
        stopped.map_err(stop_failure)
    }

    /// How the turn ended. It waits for that, needs no event to be read, and can
    /// be asked again.
    ///
    /// Ok means that the message is over for good. A stopped turn ends as cancelled, also
    /// one that never ran. One that failed before it saw the stop, or that ended first,
    /// says that.
    ///
    /// # Errors
    /// The turn failed, or ended well and something after it failed
    /// ([`TurnFault::AfterEnd`](super::TurnFault::AfterEnd)). One that
    /// [`Close::ForRestart`](super::Close::ForRestart) cut is
    /// [`TurnFault::Closed`](super::TurnFault::Closed), and
    /// [`TurnError::owed`] says that the session still owes it.
    pub async fn result(&self) -> Result<ExecutionOutcome, TurnError> {
        let mut result = self.result.clone();
        contain_caller_wake(CallerWaiter::Receipt(self.id.clone()), async move {
            let settled = result.wait_for(Option::is_some).await;
            let settled = settled.ok().and_then(|settled| settled.clone());
            let (error, record) = match settled {
                Some(settled) => match settled.result {
                    Ok(ExecutionOutcome::Cancelled)
                        if settled.record.is_some_and(|record| record.owed) =>
                    {
                        (AgentError::Closed, settled.record)
                    }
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

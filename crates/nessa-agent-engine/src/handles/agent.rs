//! The agent a program holds.

use super::{
    errors::{
        self, Aftermath, CloseError, EvidenceFault, InputRefusal, Leftover, Refused, SendError,
        StartError, StartFault,
    },
    turn::NewTurn,
    Close, CloseReport, Queue, Reviews, Turn,
};
use crate::agent_execution::{
    agents::{
        AdmissionEvidence, Agent as Engine, AgentError, AttachmentRequest, AttachmentWait, Stopped,
    },
    executions::{ExecutionAudit, ExecutionRequest, Submitter},
    permissions::ActionContext,
    providers::{AgentProvider, ResourceCleanup},
    sessions::{MessageCommitClock, SessionManager, SessionStorage},
};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    prompts::{PromptText, UserMessage},
    sessions::SessionId,
};
use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};
use uuid::Uuid;

/// What an [`Agent`] is made of. nessa-sdk's builder fills it in.
pub struct AgentParts {
    /// The agent program.
    pub provider: Arc<dyn AgentProvider>,
    /// Where sessions are kept.
    pub storage: Arc<dyn SessionStorage>,
    /// The session to open, or `None` for a new one.
    pub session: Option<SessionId>,
    /// The clock that groups small saves.
    pub commit_clock: Arc<dyn MessageCommitClock>,
    /// Who is told of every consequential step.
    pub audit: Arc<dyn ExecutionAudit>,
    /// Who acts through the handles, as the records name them.
    pub principal: String,
    /// Which program they act through.
    pub surface: String,
}

/// One agent and its session.
///
/// Clones are the same agent. Dropping a handle returns at once and stops no
/// turn; [`Agent::close`] ends the agent and says what was released. Once closed
/// it stays closed: a new agent takes the session up again.
#[derive(Clone)]
pub struct Agent {
    inner: Arc<Inner>,
}

struct Inner {
    engine: Engine,
    actor: Arc<Actor>,
    start: Mutex<Option<Result<AttachmentWait, AgentError>>>,
}

/// Who acts through the handles of an agent.
pub(super) struct Actor {
    principal: String,
    surface: String,
}

impl Actor {
    /// A new act, under a request id of its own.
    pub(super) fn acts(&self) -> ActionContext {
        ActionContext::new(
            self.principal.as_str(),
            self.surface.as_str(),
            Uuid::new_v4().to_string(),
        )
        .expect("the names were checked when the agent was opened")
    }
}

impl fmt::Debug for Agent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Agent")
            .field("session", &self.session_id())
            .finish_non_exhaustive()
    }
}

impl Agent {
    /// Open the session, without starting the agent program. Messages can be sent
    /// already; they wait for [`Agent::start`].
    ///
    /// # Errors
    /// [`StartError::Failed`]: the session could not be opened, or a part does
    /// not fit it.
    pub async fn open(parts: AgentParts) -> Result<Self, StartError> {
        let AgentParts {
            provider,
            storage,
            session,
            commit_clock,
            audit,
            principal,
            surface,
        } = parts;
        ActionContext::new(principal.as_str(), surface.as_str(), "open").map_err(|error| {
            StartError::Failed {
                why: StartFault::Settings(error.to_string()),
                also: Aftermath::default(),
            }
        })?;
        let failed = |error: &AgentError| errors::start_failure(error, None);
        let manager = SessionManager::open(session, storage, commit_clock)
            .await
            .map_err(|error| failed(&AgentError::Storage(error)))?;
        let engine = Engine::prepare(provider, manager, audit)
            .await
            .map_err(|error| failed(error.cause()))?;
        engine.close_for_good();
        Ok(Self {
            inner: Arc::new(Inner {
                engine,
                actor: Arc::new(Actor { principal, surface }),
                start: Mutex::new(None),
            }),
        })
    }

    /// Start the agent program, and answer once it can take a turn.
    ///
    /// Calling it again joins the first call and gets its answer, unless the agent
    /// has stopped for good since. When the caller stops waiting, the start goes on.
    /// After a failed start, build a new agent.
    ///
    /// # Errors
    /// [`StartError::Failed`] when nothing runs any more, [`StartError::Left`]
    /// when the program may still run and the agent has to be closed.
    pub async fn start(&self) -> Result<(), StartError> {
        let begun = {
            let mut start = self
                .inner
                .start
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            start.get_or_insert_with(|| self.begin()).clone()
        };
        let started = match begun {
            Ok(wait) => wait.wait().await,
            Err(error) => Err(error),
        };
        let engine = &self.inner.engine;
        let started = started.and_then(|()| match engine.stopped() {
            None | Some(Stopped::Recovering) => Ok(()),
            Some(Stopped::ByCaller) => Err(AgentError::Closed),
            Some(Stopped::NeedsClose) => Err(AgentError::CleanupUncertain),
        });
        let started = started.map_err(|error| {
            let left = engine.may_hold_provider_resources()
                || engine.stopped() == Some(Stopped::NeedsClose);
            errors::start_failure(&error, left.then(|| self.clone()))
        });
        if matches!(started, Err(StartError::Failed { .. })) {
            engine.tasks_ended().await;
        }
        started
    }

    fn begin(&self) -> Result<AttachmentWait, AgentError> {
        let engine = &self.inner.engine;
        let request = AttachmentRequest::CallerRequested(self.acts());
        engine.start_attachment(engine.authorize_attachment(request)?)
    }

    /// Send a message and get its turn. It runs when the turns before it have
    /// ended, and goes on without the returned [`Turn`].
    ///
    /// Sending a message again with the same [`NewTurn::id`] joins the turn it
    /// already has and sends nothing.
    ///
    /// # Errors
    /// After any error, [`SendError::applied`] says whether it is safe to send the
    /// message again as a new one.
    pub async fn send(&self, message: impl Into<NewTurn>) -> Result<Turn, SendError> {
        let engine = &self.inner.engine;
        let invalid =
            |error: &dyn fmt::Display| SendError::Refused(InputRefusal::Invalid(error.to_string()));
        let (id, text) = message.into().into_parts();
        let id = ExecutionId::new(id).map_err(|error| invalid(&error))?;
        let text = PromptText::new(text).map_err(|error| invalid(&error))?;
        let actor = ActionContext::new(
            self.inner.actor.principal.as_str(),
            self.inner.actor.surface.as_str(),
            id.as_str(),
        )
        .map_err(|error| invalid(&error))?;
        let manager = engine.session_manager();
        let feed = engine.follow(id.clone());
        let held = manager.held(&id).await;
        if held.is_some_and(|held| held.began) {
            feed.began_late();
        }
        let (estimated_input_tokens, reserved_output_tokens) = match held {
            Some(held) => (held.estimated_input_tokens, held.reserved_output_tokens),
            None => {
                let limits = engine.capabilities().limits();
                let reserved = limits.max_output();
                let rest = limits.input_beside(reserved).ok_or_else(|| {
                    invalid(&"the model's answer may fill its window, which leaves no room")
                })?;
                (rest.into(), reserved)
            }
        };
        let request = ExecutionRequest {
            execution_id: id.clone(),
            estimated_input_tokens,
            reserved_output_tokens,
            user_message: UserMessage::text_only(text),
        };
        match engine.enqueue(request, Submitter::owner(actor)).await {
            Ok(admission) => {
                let (result, evidence) = admission.into_parts();
                let turn = Turn::new(id, engine, self.inner.actor.clone(), feed, result);
                match evidence {
                    AdmissionEvidence::Acknowledged => Ok(turn),
                    AdmissionEvidence::Failed(failure) => Err(SendError::Unrecorded {
                        turn,
                        missing: if failure.audit().is_some() {
                            EvidenceFault::Audit
                        } else {
                            EvidenceFault::Store
                        },
                    }),
                }
            }
            Err(error) => {
                let refused = Refused {
                    start: engine
                        .attachment_status()
                        .failure()
                        .map(|failure| failure.error().clone()),
                    held: manager.held(&id).await.is_some(),
                    stopped: engine.stopped(),
                };
                Err(errors::send_failure(&error, refused))
            }
        }
    }

    /// The messages that wait for their turn.
    pub fn queue(&self) -> Queue {
        Queue::new(self.clone())
    }

    /// What the agent waits on a person for.
    pub fn reviews(&self) -> Reviews {
        Reviews::new(self.clone())
    }

    /// The session's id. [`AgentParts::session`] opens it again.
    pub fn session_id(&self) -> &str {
        self.inner.engine.session_manager().id().as_str()
    }

    /// End the agent the way `how` says, and answer once that is done.
    ///
    /// It goes on when the caller stops waiting. A second call joins the first;
    /// one that cuts takes over from one that waits.
    ///
    /// # Errors
    /// [`CloseError::Kept`] when something could not be released: call it again
    /// to try again.
    pub async fn close(&self, how: Close) -> Result<CloseReport, CloseError> {
        let engine = &self.inner.engine;
        let report = match engine.close_report(how, self.acts()).await {
            Ok(report) => report,
            Err(error) => {
                let left = engine
                    .may_hold_provider_resources()
                    .then_some(Leftover::Program);
                return Err(errors::close_failure(&error, left, false));
            }
        };
        let cleanup = report.cleanup();
        let forced = cleanup.physical_outcome().is_some_and(|end| end.forced);
        let left = match cleanup.resources() {
            ResourceCleanup::Confirmed(_) => None,
            ResourceCleanup::ReleasePending { .. } => Some(Leftover::ExecutableUse),
            ResourceCleanup::Unconfirmed(_) => Some(Leftover::Program),
        };
        if left.is_none() {
            engine.session_manager().tasks_ended().await;
        }
        let earlier = cleanup.operation_failure().map(errors::aftermath);
        match report.into_result() {
            Ok(_) => Ok(CloseReport::new(true, forced, earlier.unwrap_or_default())),
            Err(error) => Err(errors::close_failure(&error, left, forced)),
        }
    }

    pub(super) fn engine(&self) -> &Engine {
        &self.inner.engine
    }

    /// Who acts, under a request id of its own.
    pub(super) fn acts(&self) -> ActionContext {
        self.inner.actor.acts()
    }
}

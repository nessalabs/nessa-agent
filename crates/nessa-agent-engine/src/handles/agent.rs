//! The agent a program holds.

use super::{
    dropping,
    errors::{
        self, Aftermath, CloseError, EvidenceFault, InputRefusal, Leftover, Refused, SendError,
        StartError, StartFault,
    },
    turn::NewTurn,
    About, Actor, Close, CloseReport, Queue, Reviews, Settings, State, Turn,
};
use crate::agent_execution::{
    agents::{
        AdmissionEvidence, Agent as Engine, AgentError, AttachmentRequest, AttachmentWait, Stopped,
    },
    executions::{ExecutionAudit, ExecutionRequest, Submitter},
    hooks::InvocationHook,
    permissions::ActionContext,
    providers::{AgentProvider, ApprovalMode, ModelConfiguration, ResourceCleanup},
    sessions::{MessageCommitClock, SessionManager, SessionStorage, StorageError},
};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    prompts::{PromptText, UserMessage},
    sessions::SessionId,
};
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_ports::host_context::HostContext;
use std::{
    fmt,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::runtime::Handle;

/// Makes the provider that runs the same agent with the model of an id, or says why
/// there is none. It is given its approval mode and its effort after that.
pub type Models = Arc<dyn Fn(&str) -> Result<Arc<dyn AgentProvider>, StartFault> + Send + Sync>;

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
    /// Who acts through the handles.
    pub actor: Actor,
    /// What [`Settings::set_model`] asks, and [`Agent::open`] for a session that has
    /// another model than `provider`. Without it, only [`Settings::use_provider`] changes
    /// the model, and `provider` has to run the one of the session.
    pub models: Option<Models>,
    /// Told of every turn, in this order.
    pub hooks: Vec<Arc<dyn InvocationHook>>,
    /// What the agent's tasks carry of the host, or `None` for nothing.
    pub host_context: Option<Arc<dyn HostContext>>,
}

/// One agent and its session.
///
/// Clones are the same agent. [`Agent::close`] ends it and says what was released.
/// Once closed it stays closed: a new agent takes the session up again.
///
/// Dropping it returns at once. When the last handle goes, and with it every
/// [`Queue`], [`Reviews`] and [`Settings`], the turns it has taken still end, what
/// waits for a person is declined, and then the agent closes. That needs the Tokio
/// runtime it was opened on, and nothing says how it went: a program that ends has to
/// close it. A [`Turn`] keeps no agent.
#[derive(Clone)]
pub struct Agent {
    inner: Arc<Inner>,
    actor: Arc<Actor>,
}

struct Inner {
    engine: Engine,
    opened_by: Arc<Actor>,
    models: Option<Models>,
    runtime: Handle,
    start: Mutex<Option<Result<AttachmentWait, AgentError>>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        dropping::finish(self.engine.clone(), self.opened_by.acts(), &self.runtime);
    }
}

impl fmt::Debug for Agent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Agent")
            .field("session", &self.session_id())
            .finish_non_exhaustive()
    }
}

/// `provider` with this mode, and with this effort when its model offers that.
pub(super) fn with_settings(
    provider: &dyn AgentProvider,
    mode: Option<ApprovalMode>,
    effort: Option<EffortLevel>,
) -> Result<Arc<dyn AgentProvider>, AgentError> {
    let offered = provider.capabilities().effort_levels();
    let effort = effort.filter(|level| offered.is_some_and(|offered| offered.contains(level)));
    ModelConfiguration::new(mode, effort).configured_provider(provider, provider.traces())
}

/// `opens` with the model that the session has, when that is another one of the same
/// agent program.
async fn keeping(
    manager: &SessionManager,
    opens: &dyn AgentProvider,
    models: &Models,
) -> Result<Option<Arc<dyn AgentProvider>>, StartError> {
    let saved = manager.saved_session().await;
    let saved = saved.map_err(|error| errors::start_failure(&error, None))?;
    let Some(saved) = saved.filter(|saved| saved.provider.name() == opens.identity().name()) else {
        return Ok(None);
    };
    let kept = models(saved.provider.model_id()).map_err(|why| StartError::Failed {
        why,
        also: Aftermath::default(),
    })?;
    if saved.current_configuration.is_some() {
        return Ok(Some(kept));
    }
    let kept = with_settings(kept.as_ref(), opens.approval_mode(), opens.effort_level());
    kept.map(Some)
        .map_err(|error| errors::start_failure(&error, None))
}

impl Agent {
    /// Open the session, without starting the agent program. Messages can be sent
    /// already; they wait for [`Agent::start`].
    ///
    /// A session that was opened before keeps its model, whatever `parts` say. Once
    /// any of its [`Settings`] was changed, it keeps all of them as they were then, also
    /// what the agent may do before it asks.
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
            actor,
            models,
            hooks,
            host_context,
        } = parts;
        let failed = |error: &AgentError| errors::start_failure(error, None);
        let manager = SessionManager::open(session, storage, commit_clock)
            .await
            .map_err(|error| failed(&AgentError::Storage(error)))?;
        let mut manager = match host_context {
            Some(host) => manager.with_host_context(host),
            None => manager,
        };
        let mut provider = provider;
        let mut prepared = manager.prepare(provider.as_ref()).await;
        if prepared == Err(AgentError::Storage(StorageError::IdentityMismatch)) {
            if let Some(models) = &models {
                if let Some(kept) = keeping(&manager, provider.as_ref(), models).await? {
                    provider = kept;
                    prepared = manager.prepare(provider.as_ref()).await;
                }
            }
        }
        let context = prepared.map_err(|error| failed(&error))?;
        let engine = Engine::prepared(provider, manager, context, audit)
            .await
            .map_err(|error| failed(error.cause()))?;
        engine.close_for_good();
        for hook in hooks {
            engine.add_invocation_hook(hook);
        }
        let actor = Arc::new(actor);
        Ok(Self {
            inner: Arc::new(Inner {
                engine,
                opened_by: actor.clone(),
                models,
                runtime: Handle::current(),
                start: Mutex::new(None),
            }),
            actor,
        })
    }

    /// The same agent, for somebody else: what is asked through it is recorded as
    /// theirs. This handle goes on as before.
    #[must_use = "it changes nothing on this handle"]
    pub fn acting_as(&self, actor: Actor) -> Self {
        Self {
            inner: self.inner.clone(),
            actor: Arc::new(actor),
        }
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
        let actor = self
            .actor
            .asks(id.as_str())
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
                let turn = Turn::new(id, engine, self.actor.clone(), feed, result);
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

    /// What it runs with.
    pub fn settings(&self) -> Settings {
        Settings::new(self.clone())
    }

    /// What it does now, in one reading.
    pub fn state(&self) -> State {
        State::of(self.engine())
    }

    /// What it is and can do.
    pub fn about(&self) -> About {
        About::of(self.engine())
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

    pub(super) fn models(&self) -> Option<&Models> {
        self.inner.models.as_ref()
    }

    pub(super) fn engine(&self) -> &Engine {
        &self.inner.engine
    }

    /// Who acts, under a request id of its own.
    pub(super) fn acts(&self) -> ActionContext {
        self.actor.acts()
    }
}

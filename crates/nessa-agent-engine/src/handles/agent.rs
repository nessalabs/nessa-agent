//! The agent a program holds.

use super::{
    dropping,
    errors::{
        self, Aftermath, CloseError, EvidenceFault, InputRefusal, Leftover, Lost, Refused,
        SendError, StartError, StartFault,
    },
    turn::{HostTurn, NewTurn},
    About, Actor, Close, CloseReport, Queue, Recovery, Reviews, Settings, State, Turn,
};
use crate::agent_execution::{
    agents::{
        AdmissionEvidence, AdmissionEvidenceFailure, Agent as Engine, AgentError,
        AttachmentRequest, Followed, OwnedLifetime, QueueAdmission, Settlement, SteeringDelivery,
        SteeringEvidence, Stopped, TurnFeed,
    },
    executions::{ExecutionAudit, ExecutionRequest, SubmissionMode, Submitter},
    hooks::InvocationHook,
    permissions::ActionContext,
    providers::{AgentProvider, ApprovalMode, ModelConfiguration, ResourceCleanup},
    sessions::{NoteCandidates, SessionManager, StorageError},
};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, InvocationStage, Resumption};
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use std::{
    fmt,
    future::{ready, Future},
    sync::{Arc, Mutex, PoisonError},
};
use tokio::{runtime::Handle, sync::watch};

/// Makes the provider that runs the same agent with the model of an id, or says why
/// there is none. It is given its approval mode and its effort after that.
pub type Models = Arc<dyn Fn(&str) -> Result<Arc<dyn AgentProvider>, StartFault> + Send + Sync>;

/// What an [`Agent`] is made of. nessa-sdk's builder fills it in.
pub struct AgentParts {
    /// The agent program.
    pub provider: Arc<dyn AgentProvider>,
    /// The session it works on, which [`SessionManager::open`] gives. The host's context for
    /// its tasks is in it.
    pub session: SessionManager,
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
    /// For a host whose agents own other agents: asked before the program starts, and told
    /// when this agent is let go. `None` for an agent that owns none.
    pub lifetime: Option<Arc<dyn OwnedLifetime>>,
}

/// Where a message went that [`Agent::steer`] took.
#[derive(Debug)]
pub enum Steered {
    /// The agent took it into the turn that ran, and this is that turn. The message has no
    /// turn of its own, and [`Agent::turn`] finds this one by the message's id too.
    Joined(Turn),
    /// It waits for a turn of its own, ahead of the messages that were sent.
    Waits(Turn),
}

/// A message on its way to the engine.
struct Sending {
    request: ExecutionRequest,
    submitter: Submitter,
    notes: NoteCandidates,
    /// Open before the message is taken, so that no event is missed. `None` for a message
    /// that the session has already.
    feed: Option<Arc<TurnFeed>>,
    /// How the session has it already.
    sent_as: Option<SubmissionMode>,
}

fn missing(failure: &AdmissionEvidenceFailure) -> EvidenceFault {
    if failure.audit().is_some() {
        EvidenceFault::Audit
    } else {
        EvidenceFault::Store
    }
}

/// One agent and its session.
///
/// Clones are the same agent. [`Agent::close`] ends it and says what was released.
/// Once closed it stays closed: a new agent takes the session up again.
///
/// Dropping it returns at once. When the last handle goes, and with it every
/// [`Queue`], [`Recovery`], [`Reviews`] and [`Settings`], the turns it has taken still end, what
/// waits for a person is declined, and then the agent closes. That needs the Tokio
/// runtime it was opened on, and nothing says how it went: a program that ends has to
/// close it. A [`Turn`] keeps no agent.
#[derive(Clone)]
pub struct Agent {
    inner: Arc<Inner>,
    actor: Arc<Actor>,
}

type StartAnswer = watch::Receiver<Option<Result<(), AgentError>>>;

struct Inner {
    engine: Engine,
    opened_by: Arc<Actor>,
    models: Option<Models>,
    runtime: Handle,
    start: Mutex<Option<StartAnswer>>,
    held: watch::Sender<()>,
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
    /// Put an agent on its session, without starting the agent program. Messages can be sent
    /// already; they wait for [`Agent::start`].
    ///
    /// A session that was opened before keeps its model, whatever `parts` say. Once
    /// any of its [`Settings`] was changed, it keeps all of them as they were then, also
    /// what the agent may do before it asks.
    ///
    /// # Errors
    /// [`StartError::Failed`]: the session could not be read, or a part does not fit it.
    pub async fn open(parts: AgentParts) -> Result<Self, StartError> {
        let AgentParts {
            provider,
            session: mut manager,
            audit,
            actor,
            models,
            hooks,
            lifetime,
        } = parts;
        let failed = |error: &AgentError| errors::start_failure(error, None);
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
        if let Some(lifetime) = lifetime {
            engine
                .install_owned_lifetime(lifetime)
                .map_err(|error| failed(&error))?;
        }
        for hook in hooks {
            engine.add_invocation_hook(hook);
        }
        Ok(Self::holding(engine, actor, models))
    }

    fn holding(engine: Engine, actor: Actor, models: Option<Models>) -> Self {
        let actor = Arc::new(actor);
        Self {
            inner: Arc::new(Inner {
                engine,
                opened_by: actor.clone(),
                models,
                runtime: Handle::current(),
                start: Mutex::new(None),
                held: watch::channel(()).0,
            }),
            actor,
        }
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
        self.start_after(ready(())).await
    }

    /// [`Self::start`], for a host whose machine is not ready yet: `ready` is waited for
    /// before the program starts. The start counts as begun when this returns, so
    /// [`State::phase`] is `Starting` from then on, and a close ends the wait.
    ///
    /// # Errors
    /// As [`Self::start`], and [`StartFault::Closed`] when a close came first.
    pub fn start_after<Ready>(
        &self,
        ready: Ready,
    ) -> impl Future<Output = Result<(), StartError>> + Send + 'static
    where
        Ready: Future<Output = ()> + Send + 'static,
    {
        let mut begun = {
            let mut start = self
                .inner
                .start
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            start.get_or_insert_with(|| self.begin(ready)).clone()
        };
        let handle = self.clone();
        async move {
            let started = begun.wait_for(Option::is_some).await;
            let started = started.ok().and_then(|started| started.clone());
            handle
                .started(started.unwrap_or(Err(AgentError::Closed)))
                .await
        }
    }

    async fn started(&self, started: Result<(), AgentError>) -> Result<(), StartError> {
        let engine = &self.inner.engine;
        let started = started.and_then(|()| match engine.stopped() {
            None | Some(Stopped::Recovering) => Ok(()),
            Some(Stopped::ByCaller) => Err(AgentError::Closed),
            Some(Stopped::NeedsClose) => Err(AgentError::CleanupUncertain),
        });
        let started = started.map_err(|error| {
            let status = engine.attachment_status();
            let error = match status.failure() {
                Some(cause) => AgentError::OperationAndCleanupFailure {
                    operation_error: Box::new(cause.error().clone()),
                    cleanup_error: Box::new(error),
                },
                None => error,
            };
            let left = engine.may_hold_provider_resources()
                || engine.stopped() == Some(Stopped::NeedsClose);
            errors::start_failure(&error, left.then(|| self.clone()))
        });
        if matches!(started, Err(StartError::Failed { .. })) {
            engine.tasks_ended().await;
        }
        started
    }

    fn begin<Ready>(&self, ready: Ready) -> StartAnswer
    where
        Ready: Future<Output = ()> + Send + 'static,
    {
        let engine = self.inner.engine.clone();
        let (told, answer) = watch::channel(None);
        let request = AttachmentRequest::CallerRequested(self.acts());
        let allowed = match engine.authorize_attachment(request) {
            Ok(allowed) => allowed,
            Err(error) => {
                told.send_replace(Some(Err(error)));
                return answer;
            }
        };
        let manager = self.inner.engine.session_manager();
        let mut held = self.inner.held.subscribe();
        manager.start(async move {
            let closed = allowed.cancellation().wait();
            tokio::select! {
                biased;
                () = closed => {
                    told.send_replace(Some(Err(AgentError::Closed)));
                    return;
                }
                () = ready => {}
                _ = held.changed() => return,
            }
            let started = match engine.start_attachment(allowed) {
                Ok(wait) => wait.wait().await,
                Err(error) => Err(error),
            };
            drop(engine);
            told.send_replace(Some(started));
        });
        answer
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
        let Sending {
            request,
            submitter,
            notes,
            feed,
            ..
        } = self.sending(message.into()).await?;
        let id = request.execution_id.clone();
        let engine = &self.inner.engine;
        match engine.enqueue_with_notes(request, submitter, notes).await {
            Ok(admission) => self.queued(id, feed, admission).await,
            Err(error) => Err(errors::send_failure(&error, self.refused(&id).await)),
        }
    }

    /// Give a message to the turn that runs now, without waiting for its end. It waits,
    /// ahead of the messages that were sent, when nothing runs, when that turn is about to
    /// end or was started by somebody else, and when this agent cannot take a message in.
    ///
    /// Doing it again with the same [`NewTurn::id`] gets the same answer and gives the
    /// agent nothing.
    ///
    /// # Errors
    /// After any error, [`SendError::applied`] says whether the agent may have the message.
    /// The turn that runs goes on.
    pub async fn steer(&self, message: impl Into<NewTurn>) -> Result<Steered, SendError> {
        let Sending {
            request,
            submitter,
            feed,
            sent_as,
            ..
        } = self.sending(message.into()).await?;
        let id = request.execution_id.clone();
        let engine = &self.inner.engine;
        let takes_in = match sent_as {
            Some(sent_as) => sent_as != SubmissionMode::BoundarySteering,
            None => engine.operation_capabilities().native_steering(),
        };
        let given = if takes_in {
            engine.steer(request, submitter).await
        } else {
            let waits = engine.enqueue_steering(request, submitter).await;
            waits.map(SteeringDelivery::Queued)
        };
        match given {
            Ok(SteeringDelivery::Queued(admission)) => {
                self.queued(id, feed, admission).await.map(Steered::Waits)
            }
            Ok(SteeringDelivery::Injected { evidence, .. }) => {
                let turn = self.turn(id.as_str()).await.ok_or(SendError::Unresolved)?;
                match evidence {
                    SteeringEvidence::Acknowledged => Ok(Steered::Joined(turn)),
                    SteeringEvidence::Failed(failure) => Err(SendError::Unrecorded {
                        turn,
                        missing: missing(&failure),
                    }),
                }
            }
            Err(error) => {
                let refused = self.refused(&id).await;
                let lost = self.lost(&id).await;
                Err(errors::steer_failure(&error, refused, lost))
            }
        }
    }

    /// The turn of a message that was sent before, by this agent or an earlier one of its
    /// session, and in whichever turn it went on. `None` when the session does not know
    /// the id. A message that joined a turn that ran has that one.
    ///
    /// Events from before are missing: [`TurnEvent::Skipped`](super::TurnEvent::Skipped)
    /// says so.
    pub async fn turn(&self, id: &str) -> Option<Turn> {
        let id = ExecutionId::new(id).ok()?;
        let Followed {
            message,
            run,
            feed,
            result,
        } = self.inner.engine.follow_message(&id).await?;
        Some(self.turn_of(message, run, feed, result))
    }

    pub(super) fn turn_of(
        &self,
        message: ExecutionId,
        run: ExecutionId,
        feed: Arc<TurnFeed>,
        result: watch::Receiver<Settlement>,
    ) -> Turn {
        Turn::new(
            message,
            run,
            &self.inner.engine,
            self.actor.clone(),
            feed,
            result,
        )
    }

    async fn sending(&self, new: NewTurn) -> Result<Sending, SendError> {
        let engine = &self.inner.engine;
        let invalid =
            |error: &dyn fmt::Display| SendError::Refused(InputRefusal::Invalid(error.to_string()));
        let user_message = new.message().map_err(|error| invalid(&error))?;
        let NewTurn { id, mode, host, .. } = new;
        let id = ExecutionId::new(id).map_err(|error| invalid(&error))?;
        if Resumption::of(&id).attempt() > 0 {
            return Err(invalid(&"the id is one that a session gives by itself"));
        }
        let actor = self
            .actor
            .asks(id.as_str())
            .map_err(|error| invalid(&error))?;
        let HostTurn {
            started_by,
            facts,
            notes,
            answer_tokens,
            admitted,
            check,
        } = host;
        let mut submitter = Submitter::new(actor, started_by).with_host_facts(facts);
        if let Some(mode) = mode {
            submitter = submitter.with_approval_mode(mode);
        }
        if let Some(notice) = admitted {
            submitter = submitter.when_admitted(notice);
        }
        if let Some(check) = check {
            submitter = submitter.with_after_save(check);
        }
        let manager = engine.session_manager();
        let feed = engine.follow(id.clone());
        let held = manager.held(&id).await;
        let (estimated_input_tokens, reserved_output_tokens) = match held {
            Some(held) => (held.estimated_input_tokens, held.reserved_output_tokens),
            None => {
                let limits = engine.capabilities().limits();
                let reserved = answer_tokens.unwrap_or(limits.max_output());
                let rest = limits.input_beside(reserved).ok_or_else(|| {
                    invalid(&"the model's answer may fill its window, which leaves no room")
                })?;
                (rest.into(), reserved)
            }
        };
        let sent_as = match held {
            Some(_) => manager.submission(&id).await.map(|saved| saved.submission),
            None => None,
        };
        Ok(Sending {
            request: ExecutionRequest {
                execution_id: id,
                estimated_input_tokens,
                reserved_output_tokens,
                user_message,
            },
            submitter,
            notes,
            feed: held.is_none().then_some(feed),
            sent_as,
        })
    }

    /// The turn of a message that is in the queue, or that was sent before.
    async fn queued(
        &self,
        id: ExecutionId,
        feed: Option<Arc<TurnFeed>>,
        admission: QueueAdmission,
    ) -> Result<Turn, SendError> {
        let (result, evidence) = admission.into_parts();
        let turn = match feed {
            Some(feed) => self.turn_of(id.clone(), id, feed, result),
            None => self.turn(id.as_str()).await.ok_or(SendError::Unresolved)?,
        };
        match evidence {
            AdmissionEvidence::Acknowledged => Ok(turn),
            AdmissionEvidence::Failed(failure) => Err(SendError::Unrecorded {
                turn,
                missing: missing(&failure),
            }),
        }
    }

    async fn refused(&self, id: &ExecutionId) -> Refused {
        let engine = &self.inner.engine;
        Refused {
            start: engine
                .attachment_status()
                .failure()
                .map(|failure| failure.error().clone()),
            held: engine.session_manager().held(id).await.is_some(),
            stopped: engine.stopped(),
        }
    }

    async fn lost(&self, id: &ExecutionId) -> Option<Lost> {
        let manager = self.inner.engine.session_manager();
        let saved = manager.submission(id).await?;
        let last = saved.scheduling.last()?;
        Some(Lost {
            failure: last.steering_failure?,
            cut: last.stage == InvocationStage::Cancelled,
        })
    }

    /// The messages that wait for their turn.
    pub fn queue(&self) -> Queue {
        Queue::new(self.clone())
    }

    /// The messages whose turn was cut and that are owed another one.
    pub fn recovery(&self) -> Recovery {
        Recovery::new(self.clone())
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

    /// The session it works on: its history, and the host's own records in it.
    pub fn session(&self) -> &SessionManager {
        self.inner.engine.session_manager()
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

//! An agent that asks a person before it answers, and parts that fail on demand.
use super::super::support::{
    capabilities, AgentError, AgentFuture, AgentProvider, CleanupFuture, CleanupReport,
    CloseOutcome, ExecutionAudit, ExecutionAuditRecord, ExecutionController, ExecutionEventStream,
    ExecutionReport, ExecutionUpdate, HarnessHostIdentity, OpenedProviderSession, PermissionAnswer,
    PermissionAuthority, PermissionAuthorityError, PermissionCancellation,
    PermissionCancellationRequest, PermissionResolution, ProviderCleanup, ProviderExecutionFuture,
    ProviderExecutionReply, ProviderIdentity, ProviderInputFuture, ProviderObservationFuture,
    ProviderOpenError, ProviderOpenFuture, ProviderOpenRequest, ProviderOperationFailure,
    ProviderOperationFuture, ProviderSession, ProviderSessionBackend, ProviderSessionState,
    QuestionAnswer, SessionCloseRequest, ToolReviewInput,
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, ExecutionOutcome, MessageChunk},
    permissions::{
        PermissionCancellationReason, PermissionDecision, PermissionEffect, PermissionId,
        PermissionOfferPolicy, PermissionOption, PermissionOptionId, PermissionOptions,
        PermissionScope,
    },
    questions::{AgentQuestion, AnswerOption, AnswerShape, Question, QuestionId},
    sessions::{ExecutionSessionId, SessionId},
    tools::{ToolCallId, ToolCallUpdate},
};
use nessa_agent_domain::effective_capabilities::value_objects::EffectiveCapabilities;
use nessa_agent_engine::agent_execution::{
    executions::ExecutionEvent,
    permissions::{REMEMBER_ALLOW, REMEMBER_DENY},
    providers::NativeExecutionHandoff,
    sessions::{
        SessionLoad, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit, SessionStorage,
        SessionStorageLease, StorageError, StorageFuture,
    },
};
use nessa_session_store::InMemoryStorage;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Barrier, Mutex,
};
use tokio::sync::{mpsc, oneshot, watch, Notify};

/// Refuses every record while `refusing`, and one after `refuse_once`.
#[derive(Default)]
pub struct Audit {
    pub refusing: AtomicBool,
    pub refuse_once: AtomicBool,
}
impl ExecutionAudit for Audit {
    fn record(&self, _: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async {
            let once = self.refuse_once.swap(false, Ordering::SeqCst);
            if once || self.refusing.load(Ordering::SeqCst) {
                Err(AgentError::AuditFailure)
            } else {
                Ok(())
            }
        })
    }
}

/// Refuses every save while `refusing`. While `misreporting` it keeps each save
/// and says that it failed. A save
/// that says what `holding` names waits, and panics after that when `panicking`.
#[derive(Default)]
pub struct Storage {
    kept: InMemoryStorage,
    pub refusing: Arc<AtomicBool>,
    pub misreporting: Arc<AtomicBool>,
    pub panicking: Arc<AtomicBool>,
    pub holding: Arc<watch::Sender<Option<&'static str>>>,
    held: Arc<watch::Sender<Option<&'static str>>>,
}
impl Storage {
    /// Wait until a save waits that says what `holding` names.
    pub async fn held(&self) {
        let named = *self.holding.borrow();
        let mut held = self.held.subscribe();
        held.wait_for(|held| *held == named).await.unwrap();
    }
}
struct Lease {
    kept: Box<dyn SessionStorageLease>,
    refusing: Arc<AtomicBool>,
    misreporting: Arc<AtomicBool>,
    panicking: Arc<AtomicBool>,
    holding: Arc<watch::Sender<Option<&'static str>>>,
    held: Arc<watch::Sender<Option<&'static str>>>,
}
fn disk_full() -> StorageError {
    StorageError::Io("disk full".into())
}
impl SessionStorage for Storage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async {
            Ok(Box::new(Lease {
                kept: self.kept.open(id).await?,
                refusing: self.refusing.clone(),
                misreporting: self.misreporting.clone(),
                panicking: self.panicking.clone(),
                holding: self.holding.clone(),
                held: self.held.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for Lease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.kept.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        if self.refusing.load(Ordering::SeqCst) {
            return Box::pin(async { Err(disk_full()) });
        }
        if self.misreporting.load(Ordering::SeqCst) {
            let save = self.kept.save_changes(binding, units);
            return Box::pin(async { save.await.and(Err(disk_full())) });
        }
        let named = |words: &str| format!("{units:?}").contains(words);
        let waits = self.holding.borrow().filter(|words| named(words));
        let save = self.kept.save_changes(binding, units);
        Box::pin(async move {
            if waits.is_some() {
                self.held.send_replace(waits);
                let mut holding = self.holding.subscribe();
                holding.wait_for(|now| *now != waits).await.unwrap();
                if self.panicking.swap(false, Ordering::SeqCst) {
                    panic!("the store panicked")
                }
            }
            save.await
        })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.kept.erase()
    }
}

/// A stand-in that does not open. With a program left, that one runs until `ended`.
pub struct Broken {
    capabilities: EffectiveCapabilities,
    left: Option<Arc<AtomicBool>>,
}
impl Broken {
    pub fn new(left: Option<Arc<AtomicBool>>) -> Self {
        Self {
            capabilities: capabilities(),
            left,
        }
    }
}
struct Program {
    ended: Arc<AtomicBool>,
}
impl ProviderCleanup for Program {
    fn retry_cleanup(&self) -> CleanupFuture<'_> {
        Box::pin(async {
            if self.ended.load(Ordering::SeqCst) {
                CleanupReport::confirmed(CloseOutcome { forced: true })
            } else {
                CleanupReport::unconfirmed(AgentError::CleanupUncertain)
            }
        })
    }
}
impl AgentProvider for Broken {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("stand-in", "stand-in", "stand-in").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }
    fn open(&self, _: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async {
            let error = AgentError::AuthenticationRequired { diagnostic: None };
            Err(match self.left.clone() {
                Some(ended) => ProviderOpenError::with_cleanup(error, Arc::new(Program { ended })),
                None => ProviderOpenError::no_resources(error),
            })
        })
    }
}

/// Asks for a permission when a message says so, or a question, and says which
/// answer it got. On "break" the turn is lost and the program has to be released.
pub struct Asking(Arc<Session>);

/// A stand-in whose program never gets ready, until it is told to stop.
pub struct NeverOpens {
    capabilities: EffectiveCapabilities,
    pub opening: Arc<Notify>,
}
impl NeverOpens {
    pub fn new() -> Self {
        Self {
            capabilities: capabilities(),
            opening: Arc::default(),
        }
    }
}
impl AgentProvider for NeverOpens {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("stand-in", "stand-in", "stand-in").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        self.opening.notify_one();
        let (_, _, mut control) = request.into_parts();
        Box::pin(async move {
            control.wait().await;
            Err(ProviderOpenError::no_resources(AgentError::Closed))
        })
    }
}

/// What releasing the program does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Release {
    Works,
    Waits,
    Fails,
}

/// What the program does when it is asked to stop its turn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stopping {
    /// It cannot stop one turn.
    Cannot,
    /// It agrees, and goes on.
    Agrees,
    /// It never answers.
    Waits,
    /// It says that it failed, and goes on.
    Fails,
    /// It refuses the first stop once a second one is there, which it agrees to.
    RefusesTheFirst,
}

struct Session {
    capabilities: EffectiveCapabilities,
    stopping: Mutex<Stopping>,
    asked_to_stop: Notify,
    dead: AtomicBool,
    second_stop: AtomicBool,
    handing_over: Mutex<Option<Arc<Barrier>>>,
    refuse_first: Notify,
    preparing: Notify,
    ready: watch::Sender<Release>,
    controller: Mutex<ExecutionController>,
    said: Mutex<Option<mpsc::UnboundedSender<ExecutionEvent>>>,
    waiting: Mutex<Option<oneshot::Sender<String>>>,
    release: watch::Sender<Release>,
    releasing: watch::Sender<bool>,
}

impl Asking {
    pub fn new() -> Self {
        let id = ExecutionSessionId::new("asking").unwrap();
        Self(Arc::new(Session {
            capabilities: capabilities(),
            stopping: Mutex::new(Stopping::Cannot),
            asked_to_stop: Notify::new(),
            dead: AtomicBool::new(false),
            second_stop: AtomicBool::new(false),
            handing_over: Mutex::default(),
            refuse_first: Notify::new(),
            preparing: Notify::new(),
            ready: watch::Sender::new(Release::Works),
            controller: Mutex::new(ExecutionController::new(id)),
            said: Mutex::default(),
            waiting: Mutex::default(),
            release: watch::Sender::new(Release::Works),
            releasing: watch::Sender::new(false),
        }))
    }

    pub fn release(&self, release: Release) {
        self.0.release.send_replace(release);
    }

    pub fn stopping(self, stopping: Stopping) -> Self {
        *self.0.stopping.lock().unwrap() = stopping;
        self
    }

    /// Right before it takes its next turn, meet the test at `gate` twice.
    pub fn meeting_at_handoff(self, gate: Arc<Barrier>) -> Self {
        *self.0.handing_over.lock().unwrap() = Some(gate);
        self
    }

    /// The program is gone in the middle of its turn.
    pub fn dies(&self) {
        self.0.dead.store(true, Ordering::SeqCst);
        self.0.waiting.lock().unwrap().take();
    }

    /// Wait until the program was asked to stop its turn.
    pub async fn asked_to_stop(&self) {
        self.0.asked_to_stop.notified().await;
    }

    /// Say whether the program gets ready for its next turns.
    pub fn ready(&self, ready: Release) {
        self.0.ready.send_replace(ready);
    }

    /// Wait until the program gets ready for a turn.
    pub async fn preparing(&self) {
        self.0.preparing.notified().await;
    }

    /// Wait until the program is being released.
    pub async fn releasing(&self) {
        let mut releasing = self.0.releasing.subscribe();
        releasing.wait_for(|begun| *begun).await.unwrap();
    }
}

struct Said(mpsc::UnboundedReceiver<ExecutionEvent>);
impl ExecutionEventStream for Said {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async { Ok(self.0.recv().await) })
    }
}

impl AgentProvider for Asking {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("asking", "asking", "asking").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.0.capabilities
    }
    fn open(&self, _: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async {
            let (said, events) = mpsc::unbounded_channel();
            *self.0.said.lock().unwrap() = Some(said);
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    ExecutionSessionId::new("asking").unwrap(),
                    self.0.clone(),
                    capabilities(),
                ),
                events: Box::new(Said(events)),
            })
        })
    }
}

fn option(id: &str, effect: PermissionEffect) -> PermissionOption {
    let decision = PermissionDecision::new(effect, PermissionScope::request());
    PermissionOption::new(PermissionOptionId::new(id).unwrap(), id, decision).unwrap()
}

pub fn asked() -> AgentQuestion {
    let options = ["blue", "green"].map(|name| AnswerOption::new(name, name, None).unwrap());
    let color = Question::new(
        "color",
        "Color?",
        None,
        AnswerShape::One,
        options.to_vec(),
        None,
        true,
    );
    AgentQuestion::new("Choose", vec![color.unwrap()]).unwrap()
}

impl Session {
    async fn released(&self) -> CleanupReport {
        self.releasing.send_replace(true);
        let mut release = self.release.subscribe();
        let release = release.wait_for(|how| *how != Release::Waits).await;
        if *release.unwrap() == Release::Fails {
            return CleanupReport::unconfirmed(AgentError::CleanupUncertain);
        }
        CleanupReport::confirmed(CloseOutcome { forced: false })
    }

    fn lost(&self, turn: &ExecutionId) -> ProviderExecutionReply {
        self.said.lock().unwrap().take();
        let failed = Err(PermissionCancellationReason::execution_failed());
        let mut controller = self.controller.lock().unwrap();
        controller.finish_execution(turn, failed).unwrap();
        ProviderExecutionReply::Finished(ExecutionReport::new(
            None,
            Some(AgentError::Transport("pipe".into())),
            ProviderSessionState::CleanupRequired,
        ))
    }

    fn say(&self, event: ExecutionEvent) {
        let said = self.said.lock().unwrap();
        said.as_ref().unwrap().send(event).unwrap();
    }

    fn ask(&self, turn: &ExecutionId, what: &str) {
        let mut controller = self.controller.lock().unwrap();
        let event = if what == "question" {
            controller
                .ask_question(turn, QuestionId::new("ask").unwrap(), asked())
                .unwrap()
                .event()
        } else {
            let mut options = vec![option("no", PermissionEffect::Deny)];
            if what != "only-deny" {
                options.push(option("yes", PermissionEffect::Allow));
            }
            if what == "longer-first" {
                let always = option("always", PermissionEffect::Allow);
                let never = option("never", PermissionEffect::Deny);
                options.splice(
                    0..0,
                    [
                        always.kept_by_the_harness(),
                        option(REMEMBER_ALLOW, PermissionEffect::Allow),
                        never.kept_by_the_harness(),
                        option(REMEMBER_DENY, PermissionEffect::Deny),
                    ],
                );
            }
            let options = PermissionOptions::new(options, &PermissionOfferPolicy::once_only());
            let tool = ToolCallId::new("tool").unwrap();
            controller
                .request_permission(
                    turn,
                    PermissionId::new("review").unwrap(),
                    ToolCallUpdate::new(tool, None, None, None, None, None),
                    ToolReviewInput {
                        name: "Write".into(),
                        arguments_json: "{\"path\":\"a\"}".into(),
                    },
                    options.unwrap(),
                    None,
                )
                .unwrap()
        };
        self.say(event);
    }
}

fn refused(error: AgentError) -> ProviderOperationFailure {
    ProviderOperationFailure::before_effect(error)
}

impl ProviderSessionBackend for Session {
    fn permission_authority(
        &self,
    ) -> Result<Option<PermissionAuthority>, PermissionAuthorityError> {
        let controller = self.controller.lock().unwrap();
        controller.permission_authority_source().read()
    }
    fn supports_turn_cancel(&self) -> bool {
        *self.stopping.lock().unwrap() != Stopping::Cannot
    }
    fn cancel_turn(&self, _: ExecutionId) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            self.asked_to_stop.notify_one();
            let stopping = *self.stopping.lock().unwrap();
            match stopping {
                Stopping::Agrees => Ok(()),
                Stopping::Waits => std::future::pending().await,
                Stopping::RefusesTheFirst => {
                    if self.second_stop.load(Ordering::SeqCst) {
                        self.refuse_first.notify_one();
                        return Ok(());
                    }
                    self.second_stop.store(true, Ordering::SeqCst);
                    self.refuse_first.notified().await;
                    Err(refused(AgentError::Unsupported("not active".into())))
                }
                Stopping::Cannot | Stopping::Fails => {
                    Err(refused(AgentError::Transport("pipe".into())))
                }
            }
        })
    }
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            self.preparing.notify_one();
            let mut ready = self.ready.subscribe();
            let ready = ready.wait_for(|how| *how != Release::Waits).await;
            if *ready.unwrap() == Release::Fails {
                return Err(refused(AgentError::Transport("pipe".into())));
            }
            Ok(())
        })
    }
    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            let input = input.await;
            if let Some(gate) = self.handing_over.lock().unwrap().take() {
                tokio::task::block_in_place(|| {
                    gate.wait();
                    gate.wait();
                });
            }
            let input = match input.and_then(|input| handoff().map(|()| input)) {
                Ok(input) => input,
                Err(error) => return ProviderExecutionReply::Rejected(error),
            };
            let turn = input.execution_id;
            let (answer, answered) = oneshot::channel();
            *self.waiting.lock().unwrap() = Some(answer);
            let begun = self
                .controller
                .lock()
                .unwrap()
                .begin_execution(turn.clone());
            begun.unwrap();
            if input.user_message.text_str() == "break" {
                return self.lost(&turn);
            }
            self.ask(&turn, input.user_message.text_str());
            let outcome = match answered.await {
                Ok(words) => {
                    let words = ExecutionUpdate::Message(MessageChunk::text(words));
                    self.say(ExecutionEvent::new(turn.clone(), words));
                    ExecutionOutcome::Completed
                }
                Err(_dead) if self.dead.load(Ordering::SeqCst) => return self.lost(&turn),
                Err(_closed) => ExecutionOutcome::Cancelled,
            };
            let mut controller = self.controller.lock().unwrap();
            controller.finish_execution(&turn, Ok(outcome)).unwrap();
            self.say(ExecutionEvent::new(
                turn,
                ExecutionUpdate::Finished(outcome),
            ));
            ProviderExecutionReply::Finished(ExecutionReport::new(
                Some(Ok(outcome)),
                None,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_question(&self, answer: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            let controller = self.controller.lock().unwrap();
            let Some(key) = controller.question_key(&answer.id) else {
                return Err(refused(AgentError::InvalidInput("no such question".into())));
            };
            if answer.key.is_some_and(|shown| shown != key) {
                return Err(refused(AgentError::StalePermission));
            }
            controller.close_question(&answer.id);
            let words = answer.choices.map_or("declined".into(), |choices| {
                choices[0].values().collect::<Vec<_>>().join(",")
            });
            let waiting = self.waiting.lock().unwrap().take();
            waiting.unwrap().send(words).unwrap();
            Ok(())
        })
    }
    fn answer_permission(
        &self,
        answer: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async move {
            let words = answer.option_id.as_str().to_owned();
            let answered = self.controller.lock().unwrap().answer_permission(answer);
            let resolution = answered.map_err(refused)?;
            let waiting = self.waiting.lock().unwrap().take();
            waiting.unwrap().send(words).unwrap();
            Ok(resolution)
        })
    }
    fn cancel_permission(
        &self,
        _: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async { Err(refused(AgentError::StalePermission)) })
    }
    fn close(&self, _: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async {
            self.waiting.lock().unwrap().take();
            self.released().await
        })
    }
}

//! An agent that asks a person before it answers, and parts that fail on demand.
use super::super::support::{
    capabilities, capabilities_thinking, AgentError, AgentFuture, AgentProvider, ApprovalMode,
    CleanupFuture, CleanupReport, CloseOutcome, ExecutionAudit, ExecutionAuditRecord,
    ExecutionController, ExecutionEventStream, ExecutionReport, ExecutionUpdate,
    HarnessHostIdentity, ModelChange, ModelChangeEffect, ModelChangeTiming, OpenedProviderSession,
    PermissionAnswer, PermissionAuthority, PermissionAuthorityError, PermissionCancellation,
    PermissionCancellationRequest, PermissionResolution, ProviderCleanup, ProviderExecutionFuture,
    ProviderExecutionReply, ProviderIdentity, ProviderInputFuture, ProviderObservationFuture,
    ProviderOpenError, ProviderOpenFuture, ProviderOpenRequest, ProviderOperationCapabilities,
    ProviderOperationFailure, ProviderOperationFuture, ProviderSession, ProviderSessionBackend,
    ProviderSessionState, QuestionAnswer, SessionCloseRequest, SteeringOutcome, ToolReviewInput,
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
use nessa_agent_domain::model_metadata::value_objects::{EffortLevel, EffortLevels};
use nessa_agent_engine::agent_execution::{
    agents::{UsageLimit, UsageLimitKind, UsageLimitProvider},
    executions::ExecutionEvent,
    permissions::{REMEMBER_ALLOW, REMEMBER_DENY},
    providers::NativeExecutionHandoff,
    sessions::{
        SessionLoad, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit, SessionStorage,
        SessionStorageLease, StorageError, StorageFuture,
    },
    traces::LocalTraceStore,
};
use nessa_session_store::InMemoryStorage;
use nessa_types::agents::AgentId;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Barrier, Mutex,
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, watch, Notify};

/// Refuses every record while `refusing`, and one after `refuse_once`.
#[derive(Default)]
pub struct Audit {
    pub refusing: AtomicBool,
    pub refuse_once: AtomicBool,
    refusing_named: Mutex<Option<&'static str>>,
    kept: Mutex<Vec<ExecutionAuditRecord>>,
}
impl Audit {
    /// Refuse every record that names `word`.
    pub fn refusing_named(&self, word: &'static str) {
        *self.refusing_named.lock().unwrap() = Some(word);
    }

    /// Every record that names all of `words`.
    pub fn naming(&self, words: &[&str]) -> usize {
        let kept = self.kept.lock().unwrap();
        let named = |record: &&ExecutionAuditRecord| {
            let said = format!("{record:?}");
            words.iter().all(|word| said.contains(word))
        };
        kept.iter().filter(named).count()
    }
}
impl ExecutionAudit for Audit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async {
            let once = self.refuse_once.swap(false, Ordering::SeqCst);
            let refused = *self.refusing_named.lock().unwrap();
            let named = refused.is_some_and(|word| format!("{record:?}").contains(word));
            if once || named || self.refusing.load(Ordering::SeqCst) {
                Err(AgentError::AuditFailure)
            } else {
                self.kept.lock().unwrap().push(record);
                Ok(())
            }
        })
    }
}

/// Refuses every save while `refusing`. With `pausing` each step waits a moment. While `misreporting` it keeps each save
/// and says that it failed. A save
/// that says what `holding` names waits, and panics after that when `panicking`.
#[derive(Default)]
pub struct Storage {
    kept: InMemoryStorage,
    pub refusing: Arc<AtomicBool>,
    pub pausing: Arc<AtomicBool>,
    pub misreporting: Arc<AtomicBool>,
    pub panicking: Arc<AtomicBool>,
    pub holding: Arc<watch::Sender<Option<&'static str>>>,
    held: Arc<watch::Sender<Option<&'static str>>>,
    saves: Arc<Mutex<Vec<Vec<SessionSaveUnit>>>>,
}
impl Storage {
    /// How many saves it has kept.
    pub fn saves(&self) -> usize {
        self.saves.lock().unwrap().len()
    }

    /// A store that has the first `count` saves of `session` alone, as a process that
    /// ends there leaves it.
    pub async fn after(&self, session: SessionId, count: usize) -> Self {
        let left = Self::default();
        let lease = left.kept.open(session).await.unwrap();
        let saves = self.saves.lock().unwrap()[..count].to_vec();
        for units in saves {
            let binding = lease.load().await.unwrap().binding().clone();
            lease.save_changes(binding, units.clone()).await.unwrap();
            left.saves.lock().unwrap().push(units);
        }
        left
    }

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
    pausing: Arc<AtomicBool>,
    misreporting: Arc<AtomicBool>,
    panicking: Arc<AtomicBool>,
    holding: Arc<watch::Sender<Option<&'static str>>>,
    held: Arc<watch::Sender<Option<&'static str>>>,
    saves: Arc<Mutex<Vec<Vec<SessionSaveUnit>>>>,
}
async fn pause(pausing: &AtomicBool) {
    if pausing.load(Ordering::SeqCst) {
        tokio::task::yield_now().await;
    }
}
fn disk_full() -> StorageError {
    StorageError::Io("disk full".into())
}
impl SessionStorage for Storage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async {
            pause(&self.pausing).await;
            Ok(Box::new(Lease {
                kept: self.kept.open(id).await?,
                refusing: self.refusing.clone(),
                pausing: self.pausing.clone(),
                misreporting: self.misreporting.clone(),
                panicking: self.panicking.clone(),
                holding: self.holding.clone(),
                held: self.held.clone(),
                saves: self.saves.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for Lease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        Box::pin(async {
            pause(&self.pausing).await;
            self.kept.load().await
        })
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
        let saving = units.clone();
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
            pause(&self.pausing).await;
            let saved = save.await?;
            self.saves.lock().unwrap().push(saving);
            Ok(saved)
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
/// Clones are the same program.
#[derive(Clone)]
pub struct Asking {
    session: Arc<Session>,
    model: String,
    context: &'static str,
    capabilities: EffectiveCapabilities,
    mode: Option<ApprovalMode>,
    effort: Option<EffortLevel>,
}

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
    /// Its turn has just ended, so it refuses.
    EndsFirst,
}

/// What the program does with a message for the turn that runs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Steering {
    /// It has no way to take one in.
    Cannot,
    /// It takes it in.
    Takes,
    /// It wants it as a turn of its own.
    Declines,
    /// It is busy with another one.
    Busy,
    /// It was sent, and then the program said that it failed.
    Fails,
    /// It was sent, and is not answered.
    Waits,
}

/// What the program does with a changed setting.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Changing {
    /// It has it, a model from the next turn on.
    Works,
    /// It has it, a model already for the rest of the turn that runs.
    WorksNow,
    /// It is not sent.
    Refuses,
    /// It says that it failed.
    Fails,
}

/// When the program meets a test that lists the reviews.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// Before it says which turn asks.
    Before,
    /// After that, and before the reviews of that turn are read.
    After,
}

struct Session {
    steering: Mutex<Steering>,
    steered: Notify,
    changing: Mutex<Changing>,
    sent: Mutex<Vec<String>>,
    reading: Mutex<Option<(Reading, Arc<Barrier>)>>,
    group: watch::Sender<u32>,
    held: Mutex<Option<Vec<ExecutionEvent>>>,
    asked: Notify,
    stopping: Mutex<Stopping>,
    asked_to_stop: Notify,
    dead: AtomicBool,
    second_stop: AtomicBool,
    handing_over: Mutex<Option<Arc<Barrier>>>,
    refuse_first: Notify,
    preparing: Notify,
    ready: watch::Sender<Release>,
    looking_up: Notify,
    rules: watch::Sender<Release>,
    controller: Mutex<ExecutionController>,
    said: Mutex<Option<mpsc::UnboundedSender<ExecutionEvent>>>,
    waiting: Mutex<Option<oneshot::Sender<String>>>,
    release: watch::Sender<Release>,
    releasing: watch::Sender<bool>,
}

impl Asking {
    pub fn new() -> Self {
        let id = ExecutionSessionId::new("asking").unwrap();
        let session = Session {
            steering: Mutex::new(Steering::Cannot),
            steered: Notify::new(),
            changing: Mutex::new(Changing::Works),
            sent: Mutex::default(),
            reading: Mutex::default(),
            group: watch::Sender::new(7),
            held: Mutex::default(),
            asked: Notify::new(),
            stopping: Mutex::new(Stopping::Cannot),
            asked_to_stop: Notify::new(),
            dead: AtomicBool::new(false),
            second_stop: AtomicBool::new(false),
            handing_over: Mutex::default(),
            refuse_first: Notify::new(),
            preparing: Notify::new(),
            ready: watch::Sender::new(Release::Works),
            looking_up: Notify::new(),
            rules: watch::Sender::new(Release::Works),
            controller: Mutex::new(ExecutionController::new(id)),
            said: Mutex::default(),
            waiting: Mutex::default(),
            release: watch::Sender::new(Release::Works),
            releasing: watch::Sender::new(false),
        };
        Self {
            session: Arc::new(session),
            model: "small".into(),
            context: "asking",
            capabilities: capabilities_thinking("small"),
            mode: Some(ApprovalMode::Ask),
            effort: None,
        }
    }

    /// The same program with another model.
    pub fn running(&self, model: &str) -> Self {
        Self {
            model: model.into(),
            capabilities: capabilities_thinking(model),
            ..self.clone()
        }
    }

    /// The same program for another context.
    pub fn elsewhere(self) -> Self {
        Self {
            context: "elsewhere",
            ..self
        }
    }

    /// Say nothing until [`Self::let_events_go`].
    pub fn hold_events(&self) {
        *self.session.held.lock().unwrap() = Some(Vec::new());
    }

    pub fn let_events_go(&self) {
        let held = self.session.held.lock().unwrap().take();
        for event in held.into_iter().flatten() {
            self.session.say(event);
        }
    }

    /// Wait until the program waits on a person.
    pub async fn asked(&self) {
        self.session.asked.notified().await;
    }

    /// The same program with another approval mode.
    pub fn allowing(self, mode: ApprovalMode) -> Self {
        Self {
            mode: Some(mode),
            ..self
        }
    }

    pub fn changing(&self, changing: Changing) {
        *self.session.changing.lock().unwrap() = changing;
    }

    /// Each setting and each answer that the program was sent, with who sent it.
    pub fn sent(&self) -> Vec<String> {
        self.session.sent.lock().unwrap().clone()
    }

    /// The next time the reviews are read, meet the test at the gate twice.
    pub fn meeting_a_reader(&self, when: Reading) -> Arc<Barrier> {
        let gate = Arc::new(Barrier::new(2));
        *self.session.reading.lock().unwrap() = Some((when, gate.clone()));
        gate
    }

    pub fn release(&self, release: Release) {
        self.session.release.send_replace(release);
    }

    pub fn steering(self, steering: Steering) -> Self {
        *self.session.steering.lock().unwrap() = steering;
        self
    }

    /// Wait until the program was given a message for the turn that runs.
    pub async fn steered(&self) {
        self.session.steered.notified().await;
    }

    pub fn stopping(self, stopping: Stopping) -> Self {
        *self.session.stopping.lock().unwrap() = stopping;
        self
    }

    /// Right before it takes its next turn, meet the test at `gate` twice.
    pub fn meeting_at_handoff(self, gate: Arc<Barrier>) -> Self {
        *self.session.handing_over.lock().unwrap() = Some(gate);
        self
    }

    /// The program is gone in the middle of its turn.
    pub fn dies(&self) {
        self.session.dead.store(true, Ordering::SeqCst);
        self.session.waiting.lock().unwrap().take();
    }

    /// Wait until the program was asked to stop its turn.
    pub async fn asked_to_stop(&self) {
        self.session.asked_to_stop.notified().await;
    }

    /// Say whether the program gets ready for its next turns.
    pub fn ready(&self, ready: Release) {
        self.session.ready.send_replace(ready);
    }

    /// Say whether the program finds out if a remembered rule answers a review.
    pub fn rules(&self, rules: Release) {
        self.session.rules.send_replace(rules);
    }

    /// Wait until the program looks for a remembered rule.
    pub async fn looking_up(&self) {
        self.session.looking_up.notified().await;
    }

    /// Wait until the program gets ready for a turn.
    pub async fn preparing(&self) {
        self.session.preparing.notified().await;
    }

    /// Wait until the program is being released.
    pub async fn releasing(&self) {
        let mut releasing = self.session.releasing.subscribe();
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
        let context = format!("{}:{}", self.context, self.model);
        ProviderIdentity::new("asking", &self.model, context).unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }
    fn approval_mode(&self) -> Option<ApprovalMode> {
        self.mode
    }
    fn effort_level(&self) -> Option<EffortLevel> {
        self.effort.clone()
    }
    fn model_change_context(&self) -> Option<String> {
        Some(self.context.into())
    }
    fn with_model_configuration(
        &self,
        mode: Option<ApprovalMode>,
        effort: Option<EffortLevel>,
        _: Option<Arc<LocalTraceStore>>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        Ok(Arc::new(Self {
            mode,
            effort,
            ..self.clone()
        }))
    }
    fn open(&self, _: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async {
            let (said, events) = mpsc::unbounded_channel();
            *self.session.said.lock().unwrap() = Some(said);
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    ExecutionSessionId::new("asking").unwrap(),
                    self.session.clone(),
                    self.capabilities.clone(),
                ),
                events: Box::new(Said(events)),
            })
        })
    }
}

pub fn effort(level: &str) -> EffortLevel {
    EffortLevel::new(level.into()).unwrap()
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
    fn change(&self, setting: String) -> Result<(), ProviderOperationFailure> {
        let changing = *self.changing.lock().unwrap();
        if changing == Changing::Refuses {
            return Err(refused(AgentError::Unsupported("not this one".into())));
        }
        self.sent.lock().unwrap().push(setting);
        if changing == Changing::Fails {
            return Err(ProviderOperationFailure::new(
                AgentError::Transport("pipe".into()),
                ProviderSessionState::CleanupRequired,
            ));
        }
        Ok(())
    }

    fn meet_a_reader(&self, now: Reading) {
        let mut reading = self.reading.lock().unwrap();
        let Some((_, gate)) = reading.take_if(|(when, _)| *when == now) else {
            return;
        };
        drop(reading);
        gate.wait();
        gate.wait();
    }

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
        let pipe = AgentError::Transport("pipe".into());
        self.fails(turn, pipe, ProviderSessionState::CleanupRequired)
    }

    fn fails(
        &self,
        turn: &ExecutionId,
        why: AgentError,
        left: ProviderSessionState,
    ) -> ProviderExecutionReply {
        self.said.lock().unwrap().take();
        let failed = Err(PermissionCancellationReason::execution_failed());
        let mut controller = self.controller.lock().unwrap();
        controller.finish_execution(turn, failed).unwrap();
        ProviderExecutionReply::Finished(ExecutionReport::new(None, Some(why), left))
    }

    fn say(&self, event: ExecutionEvent) {
        if let Some(held) = self.held.lock().unwrap().as_mut() {
            held.push(event);
            return;
        }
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
            if what == "only-allow" {
                options.clear();
            }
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
        self.asked.notify_one();
    }
}

fn refused(error: AgentError) -> ProviderOperationFailure {
    ProviderOperationFailure::before_effect(error)
}

impl ProviderSessionBackend for Session {
    fn permission_authority(
        &self,
    ) -> Result<Option<PermissionAuthority>, PermissionAuthorityError> {
        self.meet_a_reader(Reading::Before);
        let read = {
            let controller = self.controller.lock().unwrap();
            controller.permission_authority_source().read()
        };
        self.meet_a_reader(Reading::After);
        read
    }
    fn preview_group(&self) -> Option<watch::Receiver<u32>> {
        Some(self.group.subscribe())
    }
    fn operation_capabilities(&self) -> ProviderOperationCapabilities {
        ProviderOperationCapabilities {
            negotiated: true,
            native_steering: *self.steering.lock().unwrap() != Steering::Cannot,
            effort_levels: EffortLevels::new(["low", "high"].map(effort).to_vec())
                .unwrap()
                .offered_by(["low", "high"]),
            ..Default::default()
        }
    }
    fn steer<'a>(
        &'a self,
        _: ExecutionId,
        input: ProviderInputFuture,
        _: &'a EffectiveCapabilities,
        started: &'a (dyn Fn() + Send + Sync),
    ) -> ProviderOperationFuture<'a, SteeringOutcome> {
        Box::pin(async move {
            let input = input.await.map_err(refused)?;
            let words = input.user_message.text_str();
            self.sent.lock().unwrap().push(format!("steer {words}"));
            started();
            self.steered.notify_one();
            let steering = *self.steering.lock().unwrap();
            match steering {
                Steering::Takes => Ok(SteeringOutcome::Injected),
                Steering::Cannot | Steering::Declines => Ok(SteeringOutcome::PromptRequired),
                Steering::Busy => Err(refused(AgentError::Busy)),
                Steering::Fails => Err(ProviderOperationFailure::new(
                    AgentError::Transport("pipe".into()),
                    ProviderSessionState::Usable,
                )),
                Steering::Waits => std::future::pending().await,
            }
        })
    }
    fn set_model(
        &self,
        change: ModelChange,
        capabilities: EffectiveCapabilities,
    ) -> ProviderOperationFuture<'_, ModelChangeEffect> {
        Box::pin(async move {
            let model = change.after().clone();
            let changing = *self.changing.lock().unwrap();
            if changing == Changing::Refuses {
                let why = AgentError::InvalidInput("not this one".into());
                return Err(change.declined_before_send(why));
            }
            self.change(format!("model {}", model.model_id()))?;
            Ok(ModelChangeEffect::new(
                model,
                capabilities,
                Some(ApprovalMode::Ask),
                None,
                if changing == Changing::WorksNow {
                    ModelChangeTiming::SubsequentResponses
                } else {
                    ModelChangeTiming::NextTurn
                },
            ))
        })
    }
    fn set_approval_mode(&self, mode: ApprovalMode) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move { self.change(format!("mode {mode:?}")) })
    }
    fn set_effort_level(&self, level: EffortLevel) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move { self.change(format!("effort {}", level.as_str())) })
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
                Stopping::EndsFirst => {
                    self.waiting.lock().unwrap().take();
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    Err(refused(AgentError::Unsupported("not active".into())))
                }
                Stopping::Cannot | Stopping::Fails => {
                    Err(refused(AgentError::Transport("pipe".into())))
                }
            }
        })
    }
    fn consult_remembered_allow(
        &self,
        _: &PermissionId,
    ) -> ProviderOperationFuture<'_, Option<PermissionAnswer>> {
        Box::pin(async {
            self.looking_up.notify_one();
            let mut rules = self.rules.subscribe();
            let _ = rules.wait_for(|how| *how != Release::Waits).await;
            Ok(None)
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
            if input.user_message.text_str() == "limit" {
                let limit = UsageLimit::unknown(
                    UsageLimitProvider::of(AgentId::CLAUDE),
                    UsageLimitKind::SevenDay,
                    None,
                );
                let limit = AgentError::UsageLimitReached(limit);
                return self.fails(&turn, limit, ProviderSessionState::Usable);
            }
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
            self.sent.lock().unwrap().push(format!("{answer:?}"));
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
            self.sent.lock().unwrap().push(format!("{answer:?}"));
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
        request: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async move {
            self.sent.lock().unwrap().push(format!("{request:?}"));
            let ended = self.controller.lock().unwrap().cancel_review(request);
            let ended = ended.map_err(refused)?;
            let waiting = self.waiting.lock().unwrap().take();
            waiting.unwrap().send("withdrawn".into()).unwrap();
            Ok(ended)
        })
    }
    fn close(&self, _: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async {
            self.waiting.lock().unwrap().take();
            self.released().await
        })
    }
}

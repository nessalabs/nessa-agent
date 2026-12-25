//! Owns this Agent’s live session, accepted work, and provider cleanup.
//! Saved conversation history belongs to SessionManager.
//! SDK tasks keep their work permits through recording and physical recovery.
//! Scheduling retires a queued receipt's original permit before publication.
//! Cleanup alone does not allow a new execution while accepted work is finishing.
#![deny(missing_docs)]
pub(super) use super::attachment_evidence::CloseAttempt;
use super::audit_observation::{AuditObservationFailure, AuditObserver};
use super::reading::{Phase, Reading, Stage};
use super::OwnedLifetime;
use super::{
    attachment_evidence::{
        AttachmentEvidenceCompletion, AttachmentEvidenceSlot, AttachmentEvidenceTransition,
    },
    AgentError, AttachmentAuthorization, AttachmentFailure, AttachmentFailureCode, AttachmentPhase,
    AttachmentRequest, AttachmentStatus, AttachmentWait,
};
use crate::agent_execution::{
    executions::{
        AttachmentAuditCause, AttachmentAuditRecord, AttachmentAuditStage, ExecutionAuditRecord,
        ExecutionEvent, ExecutionUpdate,
    },
    permissions::ActionContext,
    providers::{
        AgentProvider, CleanupReport, NativeExecutionHandoff, OperationCapabilities,
        ProviderOpenControl, ProviderOperationFailure, ProviderSession, ProviderSessionState,
        SessionCloseRequest,
    },
    sessions::{
        attachment::AttachmentLease, AttachedProvider, InvocationCancellationEvent, SessionManager,
    },
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, SchedulingCause},
    permissions::PermissionId,
    questions::QuestionId,
    sessions::{AttachmentCause, SessionId},
};
use nessa_agent_ports::runner::{
    attachment_failure, attachment_status, AttachmentTransition, ProviderSessionControls as _,
};
#[cfg(test)]
use std::sync::mpsc::Receiver;
use std::{
    collections::HashMap,
    future::Future,
    panic::{catch_unwind, AssertUnwindSafe},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    task::{Context, Poll},
};
#[cfg(test)]
use tokio::sync::oneshot;
use tokio::sync::{watch, Mutex as AsyncMutex};

// Stopping invalidates commands accepted in the previous work generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WorkGeneration(u64);
// Restoring the provider connection starts a new provider generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ProviderGeneration(u64);
// Supervisor diagnostics retain identity without keeping completed work admitted.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct ControlOrigin {
    work_generation: WorkGeneration,
    provider_generation: ProviderGeneration,
}

struct Stop {
    ticket: CloseAttempt,
    finalized: bool,
    recovery: RecoveryPolicy,
}
#[derive(Clone, Copy)]
enum RecoveryPolicy {
    Automatic,
    CleanupNotStarted,
    NeedsExplicitClose,
    ExplicitClose,
}
enum WorkStatus {
    Open,
    Stopping(Stop),
    Blocked(Stop),
}
struct Cleanup {
    provider_generation: ProviderGeneration,
    attempt_id: u64,
    completion: watch::Sender<Option<CleanupReport>>,
    result: watch::Receiver<Option<CleanupReport>>,
}
#[derive(Clone, Copy)]
enum WorkPhase {
    Waiting,
    // Automatic attachment failure owns final settlement for this queued input.
    Settling,
    Active,
    // The serialized native executor accepted the input after preparation.
    Executing,
}
struct OwnedWork {
    work_generation: WorkGeneration,
    phase: WorkPhase,
    /// The message this is the work of. A control is of none.
    message: Option<Named>,
    /// The run that a stop finds.
    execution: Option<ExecutionId>,
    /// Its outcome is known.
    retired: bool,
    asks: StopAsks,
    // The first stop affecting this owner; later cleanup/close cannot replace its cause.
    cancellation: watch::Sender<Option<InvocationCancellationEvent>>,
}
/// A message under the id it was sent with, and its run that this agent holds. They
/// differ when the message goes on after a restart.
#[derive(Clone)]
pub(crate) struct Named {
    pub(crate) message: ExecutionId,
    pub(crate) run: ExecutionId,
}
/// Who asked the agent program to stop one turn. An ask counts from the moment it is
/// made, until the program refuses it: an answer that got lost may have stopped the turn.
#[derive(Default)]
struct StopAsks {
    accepted: Option<ActionContext>,
    unanswered: Vec<(u64, ActionContext)>,
}
impl StopAsks {
    fn first(&self) -> Option<&ActionContext> {
        let unanswered = self.unanswered.first().map(|(_, actor)| actor);
        self.accepted.as_ref().or(unanswered)
    }
    fn answered(&mut self, ask: u64, refused: bool) {
        let Some(at) = self.unanswered.iter().position(|(id, _)| *id == ask) else {
            return;
        };
        let (_, actor) = self.unanswered.remove(at);
        if !refused {
            self.accepted.get_or_insert(actor);
        }
    }
}
impl OwnedWork {
    /// Whether a stop of `id`, a message or a run of it, finds this work.
    fn answers_to(&self, id: &ExecutionId) -> bool {
        self.execution.as_ref().is_some_and(|run| {
            let message = self.message.as_ref().map(|named| &named.message);
            run == id || message == Some(id)
        })
    }
    fn stage(&self) -> Stage {
        let stopped = self.cancellation.borrow().is_some();
        match self.phase {
            _ if self.retired => Stage::Ends,
            WorkPhase::Settling => Stage::Ends,
            WorkPhase::Waiting if stopped => Stage::Ends,
            WorkPhase::Waiting => Stage::Waits,
            WorkPhase::Active => Stage::Starts,
            WorkPhase::Executing => Stage::Runs,
        }
    }
    fn stopped_before_handoff(&self) -> bool {
        let first = self.cancellation.borrow();
        let stopped = first
            .as_ref()
            .is_some_and(|stop| stop.cause == SchedulingCause::TurnStopped);
        stopped && !matches!(self.phase, WorkPhase::Executing)
    }
}
#[derive(Clone)]
pub(super) struct ActiveExecution {
    work_generation: WorkGeneration,
    pub(super) id: ExecutionId,
    pub(super) configured: Arc<dyn AgentProvider>,
    /// The reviews of the turn that people were told of.
    published: Vec<Published>,
}
/// A review of the running turn that people were told of.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Published {
    Permission(PermissionId),
    Question(QuestionId),
}
pub(super) fn turn_stopped(actor: Option<ActionContext>) -> InvocationCancellationEvent {
    InvocationCancellationEvent {
        cause: SchedulingCause::TurnStopped,
        actor,
    }
}
/// What a stop of one turn found, and did, in one look.
pub(super) enum TurnStop {
    /// No turn here has that id: it waits, its outcome is known, or it has ended.
    Absent,
    /// It is never given to the agent program, and `run` ends by `stop`.
    Stopped {
        run: ExecutionId,
        stop: InvocationCancellationEvent,
    },
    /// It ends with the agent, for the reason that was there first.
    Closing,
    /// The agent program has it and cannot stop one turn.
    Unsupported,
    /// The agent program has it, and is to be asked. The answer goes to
    /// [`SessionLifecycle::turn_stop_answered`].
    Ask {
        run: ExecutionId,
        session: ProviderSession,
        permit: WorkPermit,
        turn: u64,
    },
}
/// Why something asks to be let in, which decides whether a close that waits
/// for the taken work to end still lets it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    NewTurn,
    TakenTurn,
    Control,
    Setting,
}
/// A close that waits for the work already taken. The stop that ends the wait,
/// its own or one that cuts the work, is handed to everyone waiting.
struct Drain {
    actor: ActionContext,
    stopped: watch::Sender<Option<CloseAttempt>>,
}
/// Why an agent takes no new work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stopped {
    /// A caller closes it, or has.
    ByCaller,
    /// It stopped after a failure, and goes on once it has cleaned up.
    Recovering,
    /// It stopped after a failure, and only a close ends it.
    NeedsClose,
}
struct State {
    draining: Option<Drain>,
    /// How many callers are closing the agent ([`Closer`]).
    closers: usize,
    work_generation: WorkGeneration,
    provider_generation: ProviderGeneration,
    // Only successful preparation enables controls for this provider generation.
    provider_ready: bool,
    work_status: WorkStatus,
    cleanup: Option<Cleanup>,
    active: Option<ActiveExecution>,
    next_work: u64,
    work: HashMap<u64, OwnedWork>,
    attachment_generation: u64,
    next_attachment_authorization: u64,
    attachment: AttachmentState,
    attachment_evidence_failure: Option<AttachmentFailure>,
    attachment_evidence: Vec<AttachmentEvidenceSlot>,
    automatic_recovery_ready: bool,
    // The attachment generation a stop's own retirement of the attachment it
    // closed produced: its cleanup proof still names the one it retired.
    stop_retirement: Option<StopRetirement>,
    // Set when the first caller close is the host's own shutdown
    // (`Agent::suspend`): the work it stops stays owed rather than final.
    suspended: bool,
    closes_for_good: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct StopRetirement {
    stop: u64,
    attachment_generation: u64,
}
#[cfg(test)]
struct AttachmentAuditPause {
    stage: AttachmentAuditStage,
    entered: oneshot::Sender<()>,
    release: oneshot::Receiver<()>,
}
struct AttachmentAuthority {
    id: u64,
    work_generation: WorkGeneration,
    attachment_generation: u64,
    cause: AttachmentCause,
    actor: Option<ActionContext>,
    cancelled: watch::Sender<bool>,
}
enum AttachmentState {
    Absent {
        recorded: bool,
    },
    Authorized(AttachmentAuthority),
    Abandoning {
        generation: u64,
        recorded: bool,
    },
    Starting {
        generation: u64,
        cause: AttachmentCause,
        actor: Option<ActionContext>,
        recorded: bool,
        open_stop: watch::Sender<Option<SessionCloseRequest>>,
    },
    Attached {
        generation: u64,
        cause: AttachmentCause,
        actor: Option<ActionContext>,
        provider: AttachedProvider,
    },
    Failed {
        failure: AttachmentFailure,
        recorded: bool,
    },
}
pub(super) struct SessionLifecycle {
    #[cfg(test)]
    work_admission_pause: Mutex<Option<(oneshot::Sender<()>, Receiver<()>)>>,
    #[cfg(test)]
    preparation_pause: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
    #[cfg(test)]
    cleanup_started: Mutex<Option<oneshot::Sender<()>>>,
    #[cfg(test)]
    finalization_pause: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
    #[cfg(test)]
    attachment_audit_pause: Mutex<Option<AttachmentAuditPause>>,
    /// Armed once, taken after a native steer's provider future exists and
    /// before [`Agent::run_control`](super::Agent::run_control) polls it.
    #[cfg(test)]
    before_native_steer_poll: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
    state: Mutex<State>,
    resource_transition: AsyncMutex<()>,
    close: watch::Sender<Option<ActionContext>>,
    stop: watch::Sender<()>,
    changed: watch::Sender<()>,
    attachment: Arc<AttachmentLease>,
    manager: Arc<SessionManager>,
    session_id: SessionId,
    audit: Arc<AuditObserver>,
    owned: OnceLock<OwnedSlot>,
}
struct OwnedSlot {
    gate: Arc<dyn OwnedLifetime>,
    scope: Arc<Mutex<()>>,
    sealed: Arc<AtomicBool>,
}
pub(super) struct WorkPermit {
    owner: Arc<SessionLifecycle>,
    id: u64,
    binding: Mutex<(WorkGeneration, ProviderGeneration)>,
    stop: watch::Receiver<()>,
    cancellation: watch::Receiver<Option<InvocationCancellationEvent>>,
}
pub(super) struct AttachmentStart {
    pub(super) generation: u64,
    pub(super) cause: AttachmentCause,
    pub(super) record: AttachmentAuditRecord,
    pub(super) result: watch::Sender<Option<Result<(), AgentError>>>,
    pub(super) open_control: ProviderOpenControl,
    pub(super) started_evidence: watch::Sender<Option<Result<(), AgentError>>>,
}
/// One caller's part in an explicit stop. The agent does not open again while
/// any caller still settles that stop, so none of them meets newer work.
pub(super) struct Closer(Arc<SessionLifecycle>);
impl Closer {
    fn enter(lifecycle: &Arc<SessionLifecycle>, state: &mut State) -> Self {
        state.closers += 1;
        Self(lifecycle.clone())
    }
    /// Leave the stop, and wait for the others that share it.
    pub(super) async fn leave(self) {
        let lifecycle = self.0.clone();
        let mut changed = lifecycle.changed.subscribe();
        drop(self);
        loop {
            {
                let state = lifecycle.state.lock().expect("session lifecycle");
                if state.closers == 0 || !SessionLifecycle::closing_explicitly(&state) {
                    return;
                }
            }
            let _ = changed.changed().await;
        }
    }
}
impl Drop for Closer {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().expect("session lifecycle");
        state.closers -= 1;
        self.0.maybe_reopen(&mut state);
        self.0.changed.send_replace(());
    }
}
/// One caller's wait for the work already taken to end.
pub(super) struct IdleStop {
    closer: Closer,
    changed: watch::Receiver<()>,
    stopped: watch::Receiver<Option<CloseAttempt>>,
}
pub(super) enum IdleStep {
    Stopped(CloseAttempt),
    /// Work that ends by itself is still there.
    Working,
    /// Every message left waits for a start that only a holder of the agent can ask for.
    NeedsStart,
}
impl IdleStop {
    pub(super) fn into_closer(self) -> Closer {
        self.closer
    }
    pub(super) fn step(&mut self) -> IdleStep {
        let mut state = self.closer.0.state.lock().expect("session lifecycle");
        if let Some(attempt) = self.stopped.borrow_and_update().clone() {
            return IdleStep::Stopped(attempt);
        }
        if state.work.is_empty() {
            let drain = state.draining.as_ref().expect("a wait that was not ended");
            let request = SessionCloseRequest::Explicit(drain.actor.clone());
            let attempt = self.closer.0.start_stop_locked(&mut state, request, false);
            return IdleStep::Stopped(attempt);
        }
        let detached = matches!(
            state.attachment,
            AttachmentState::Absent { .. } | AttachmentState::Failed { .. }
        );
        let waits = |work: &OwnedWork| matches!(work.phase, WorkPhase::Waiting);
        if detached && state.work.values().all(waits) {
            IdleStep::NeedsStart
        } else {
            IdleStep::Working
        }
    }
    pub(super) async fn changed(&mut self) {
        tokio::select! {
            _ = self.changed.changed() => {}
            _ = self.stopped.changed() => {}
        }
    }
}
impl WorkPermit {
    pub(super) fn provider_generation(&self) -> u64 {
        self.provider_generation_value().0
    }
    fn provider_generation_value(&self) -> ProviderGeneration {
        self.binding.lock().expect("work binding").1
    }
    fn generations(&self) -> (WorkGeneration, ProviderGeneration) {
        *self.binding.lock().expect("work binding")
    }
    /// This is the work of a message until its run has ended.
    pub(super) fn takes(&self, named: Named) {
        let mut state = self.owner.state.lock().expect("session lifecycle");
        let work = state.work.get_mut(&self.id).expect("owned work permit");
        work.message = Some(named);
    }
    pub(super) fn activate(&self) -> Result<(), AgentError> {
        self.owner.activate_waiting(self, None)
    }
    /// [`Self::activate`] for the turn `id`, which a stop finds from here on.
    pub(super) fn select(&self, id: ExecutionId) -> Result<(), AgentError> {
        self.owner.activate_waiting(self, Some(id))
    }
    pub(super) fn defer(&self) -> Result<(), AgentError> {
        self.owner.defer_active(self)
    }
    pub(super) fn require_no_unstarted_work(&self) -> Result<(), AgentError> {
        let state = self.owner.state.lock().expect("session lifecycle");
        let unstarted = state.work.iter().any(|(id, work)| {
            *id != self.id
                && match work.phase {
                    WorkPhase::Waiting | WorkPhase::Active | WorkPhase::Settling => true,
                    WorkPhase::Executing => false,
                }
        });
        if unstarted {
            Err(AgentError::Busy)
        } else {
            Ok(())
        }
    }
    pub(super) fn native_handoff(&self) -> NativeExecutionHandoff {
        let owner = Arc::downgrade(&self.owner);
        let id = self.id;
        let (generation, provider_generation) = self.generations();
        Arc::new(move || {
            let owner = owner.upgrade().ok_or(AgentError::Closed)?;
            let mut state = owner.state.lock().expect("session lifecycle");
            if state.work_generation != generation
                || state.provider_generation != provider_generation
                || !matches!(state.work_status, WorkStatus::Open)
            {
                return Err(AgentError::Closed);
            }
            let work = state.work.get_mut(&id).ok_or(AgentError::Closed)?;
            if work.work_generation != generation || work.cancellation.borrow().is_some() {
                return Err(AgentError::Closed);
            }
            match work.phase {
                WorkPhase::Active | WorkPhase::Executing => {
                    work.phase = WorkPhase::Executing;
                    Ok(())
                }
                WorkPhase::Waiting | WorkPhase::Settling => Err(AgentError::Closed),
            }
        })
    }
    pub(super) fn execution_started(&self) -> bool {
        let state = self.owner.state.lock().expect("session lifecycle");
        matches!(
            state.work.get(&self.id).expect("owned work permit").phase,
            WorkPhase::Executing
        )
    }
    #[cfg(test)]
    pub(super) fn work_generation(&self) -> WorkGeneration {
        self.binding.lock().expect("work binding").0
    }
    pub(super) fn control_origin(&self) -> ControlOrigin {
        let (work_generation, provider_generation) = self.generations();
        ControlOrigin {
            work_generation,
            provider_generation,
        }
    }
    pub(super) fn cancellation(&self) -> Option<InvocationCancellationEvent> {
        self.cancellation.borrow().clone()
    }
    /// Whether a stop of this one turn reached it before the agent program did.
    pub(super) fn turn_stopped(&self) -> bool {
        let state = self.owner.state.lock().expect("session lifecycle");
        let work = state.work.get(&self.id).expect("owned work permit");
        work.stopped_before_handoff()
    }
    /// The outcome of the turn is known, so no later stop finds it. True when a stop
    /// came first and the agent program never gets the turn.
    pub(super) fn retire_turn(&self) -> bool {
        let mut state = self.owner.state.lock().expect("session lifecycle");
        let work = state.work.get_mut(&self.id).expect("owned work permit");
        work.execution = None;
        work.retired = true;
        work.stopped_before_handoff()
    }
    /// The first stop that reached the turn, or else the one that the agent program
    /// accepted first, or else the first it has not answered. No later stop finds the turn. Whether that stop ended
    /// the turn is for the turn's outcome to say.
    pub(super) fn end_turn(&self) -> Option<InvocationCancellationEvent> {
        let mut state = self.owner.state.lock().expect("session lifecycle");
        let work = state.work.get_mut(&self.id).expect("owned work permit");
        work.execution = None;
        work.retired = true;
        let first = work.cancellation.borrow().clone();
        let asked = || work.asks.first().cloned();
        first.or_else(|| asked().map(|actor| turn_stopped(Some(actor))))
    }
    pub(super) fn stop_notice(&self) -> watch::Receiver<Option<InvocationCancellationEvent>> {
        self.cancellation.clone()
    }
}
impl Drop for WorkPermit {
    fn drop(&mut self) {
        let mut state = self.owner.state.lock().expect("session lifecycle");
        // An admitted owner's unwind requires cleanup even before native entry.
        // The captured generations prevent a retired owner fencing its replacement.
        if std::thread::panicking() {
            self.owner.apply_control_state(
                &mut state,
                self,
                &ProviderSessionState::CleanupRequired,
            );
        }
        state.work.remove(&self.id);
        self.owner.maybe_reopen(&mut state);
        self.owner.changed.send_replace(());
    }
}

impl SessionLifecycle {
    pub(super) fn new(
        attachment: Arc<AttachmentLease>,
        manager: Arc<SessionManager>,
        recorded_context: bool,
        session_id: SessionId,
        audit: Arc<AuditObserver>,
    ) -> Arc<Self> {
        Arc::new(Self {
            #[cfg(test)]
            work_admission_pause: Mutex::new(None),
            #[cfg(test)]
            preparation_pause: Mutex::new(None),
            #[cfg(test)]
            cleanup_started: Mutex::new(None),
            #[cfg(test)]
            finalization_pause: Mutex::new(None),
            #[cfg(test)]
            attachment_audit_pause: Mutex::new(None),
            #[cfg(test)]
            before_native_steer_poll: Mutex::new(None),
            resource_transition: AsyncMutex::new(()),
            state: Mutex::new(State {
                draining: None,
                closers: 0,
                work_generation: WorkGeneration(0),
                provider_generation: ProviderGeneration(0),
                provider_ready: false,
                work_status: WorkStatus::Open,
                cleanup: None,
                active: None,
                next_work: 0,
                work: HashMap::new(),
                attachment_generation: 0,
                next_attachment_authorization: 0,
                attachment: AttachmentState::Absent {
                    recorded: recorded_context,
                },
                attachment_evidence_failure: None,
                attachment_evidence: Vec::new(),
                automatic_recovery_ready: false,
                stop_retirement: None,
                suspended: false,
                closes_for_good: false,
            }),
            close: watch::channel(None).0,
            stop: watch::channel(()).0,
            changed: watch::channel(()).0,
            attachment,
            manager,
            session_id,
            audit,
            owned: OnceLock::new(),
        })
    }
    pub(super) fn install_owned_lifetime(
        &self,
        gate: Arc<dyn OwnedLifetime>,
    ) -> Result<(), AgentError> {
        let slot = OwnedSlot {
            scope: gate.admission_scope(),
            sealed: gate.seal(),
            gate,
        };
        self.owned
            .set(slot)
            .map_err(|_| AgentError::InvalidInput("owned lifetime is already installed".into()))
    }
    fn hold_tree_admission(&self) -> Result<Option<std::sync::MutexGuard<'_, ()>>, AgentError> {
        let Some(slot) = self.owned.get() else {
            return Ok(None);
        };
        let guard = slot.scope.lock().expect("tree admission");
        if slot.sealed.load(Ordering::Acquire) {
            return Err(AgentError::Closed);
        }
        Ok(Some(guard))
    }
    pub(super) fn owned_gate(&self) -> Option<Arc<dyn OwnedLifetime>> {
        self.owned.get().map(|slot| Arc::clone(&slot.gate))
    }
    fn lifetime_sealed(&self) -> bool {
        self.owned
            .get()
            .is_some_and(|slot| slot.sealed.load(Ordering::Acquire))
    }
    fn seal_disposal_if_requested(&self, request: &SessionCloseRequest) {
        if matches!(request, SessionCloseRequest::SessionHandlesDropped) {
            if let Some(slot) = self.owned.get() {
                slot.gate.seal_for_disposal();
            }
        }
    }
    pub(super) fn is_closed(&self) -> bool {
        !matches!(
            self.state.lock().expect("session lifecycle").work_status,
            WorkStatus::Open
        )
    }
    /// Stopped by itself with no way back but its owner's close (see
    /// `Agent::awaits_close`). A stop that may still reopen it — cleanup
    /// under way, or confirmed with work left to drain, or not yet started
    /// while the work that will start it is still held — is not, and neither
    /// is an explicit close or a sealed lifetime, which its owner is already
    /// ending. A provider-state fence whose cleanup nothing is left to start
    /// is: a failed turn starts its own once it settles, but a review's
    /// answer or withdrawal only fences, and leaves the agent for its owner's
    /// close (`provider_controls_latch_every_uncertain_cleanup_wrapper_until_explicit_recovery`).
    pub(super) fn awaits_close(&self) -> bool {
        !self.lifetime_sealed() && Self::needs_close(&self.state.lock().expect("session lifecycle"))
    }
    fn needs_close(state: &State) -> bool {
        let stop = match &state.work_status {
            WorkStatus::Open => return false,
            WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop) => stop,
        };
        if matches!(stop.ticket.request, SessionCloseRequest::Explicit(_)) {
            return false;
        }
        match stop.recovery {
            RecoveryPolicy::NeedsExplicitClose => true,
            RecoveryPolicy::CleanupNotStarted => state.work.is_empty(),
            RecoveryPolicy::ExplicitClose => false,
            RecoveryPolicy::Automatic => {
                stop.finalized
                    && !stop
                        .ticket
                        .result
                        .borrow()
                        .as_ref()
                        .is_some_and(|report| report.is_confirmed() && report.audit().is_ok())
            }
        }
    }
    /// Wait until a close waits for the taken work to end.
    pub(super) async fn drains(&self) {
        let mut changed = self.changed.subscribe();
        while self
            .state
            .lock()
            .expect("session lifecycle")
            .draining
            .is_none()
        {
            let _ = changed.changed().await;
        }
    }
    /// Why the agent takes no new work, or `None` when it does.
    pub(super) fn stopped(&self) -> Option<Stopped> {
        self.stopped_in(&self.state.lock().expect("session lifecycle"))
    }
    fn stopped_in(&self, state: &State) -> Option<Stopped> {
        let closing = state.draining.is_some() || Self::closing_explicitly(state);
        if !closing && matches!(state.work_status, WorkStatus::Open) {
            return None;
        }
        Some(if closing || self.lifetime_sealed() {
            Stopped::ByCaller
        } else if Self::needs_close(state) {
            Stopped::NeedsClose
        } else {
            Stopped::Recovering
        })
    }
    /// What the agent does now, from one look. The program counts as there from the
    /// moment its start begins until a close has released it.
    pub(super) fn reading(&self) -> Reading {
        let state = self.state.lock().expect("session lifecycle");
        let phase = match self.stopped_in(&state) {
            Some(Stopped::ByCaller) if state.closers == 0 => Phase::Closed,
            Some(Stopped::ByCaller) => Phase::Closing,
            Some(Stopped::NeedsClose) => Phase::NeedsClose,
            Some(Stopped::Recovering) => Phase::Recovering,
            None => match Self::phase(&state) {
                AttachmentPhase::Absent if state.automatic_recovery_ready => Phase::Recovering,
                AttachmentPhase::Absent => Phase::NotStarted,
                AttachmentPhase::Waiting | AttachmentPhase::Starting => Phase::Starting,
                AttachmentPhase::Attached => Phase::Ready,
                AttachmentPhase::Failed(_) => Phase::NeedsClose,
            },
        };
        let (starts, program_group) = match &state.attachment {
            AttachmentState::Starting { .. } => (true, None),
            AttachmentState::Attached { provider, .. } if state.provider_ready => {
                (false, provider.session.preview_group())
            }
            _ => (false, None),
        };
        let mut unfinished: Vec<_> = state
            .work
            .iter()
            .filter_map(|(id, work)| Some((*id, (work.message.clone()?, work.stage()))))
            .collect();
        unfinished.sort_unstable_by_key(|(id, _)| *id);
        Reading {
            phase,
            unfinished: unfinished.into_iter().map(|(_, found)| found).collect(),
            may_hold_program: starts || self.attachment.may_hold_resources(),
            program_group,
            attachment: Self::status(&state),
            running: state.active.as_ref().map(|active| active.id.clone()),
        }
    }
    pub(super) fn close_for_good(&self) {
        self.state
            .lock()
            .expect("session lifecycle")
            .closes_for_good = true;
    }
    pub(super) fn close_notice(&self) -> watch::Receiver<Option<ActionContext>> {
        self.close.subscribe()
    }
    /// Whether the first caller close was the host's own shutdown, so the
    /// work it stopped is owed. A person's close that came first keeps its
    /// cause (`a_suspend_after_a_persons_close_keeps_the_close_final`).
    pub(super) fn closed_by_suspend(&self) -> bool {
        self.state.lock().expect("session lifecycle").suspended
    }
    /// The cause a caller close records on the work it stops.
    pub(super) fn caller_close_cause(&self) -> SchedulingCause {
        if self.closed_by_suspend() {
            SchedulingCause::Suspended
        } else {
            SchedulingCause::SessionClosed
        }
    }
    /// [`Self::start_stop`] for a caller. The first caller close decides whether
    /// stopped work is owed, for the host's own shutdown, or final.
    pub(super) fn start_close(
        self: &Arc<Self>,
        actor: ActionContext,
        for_restart: bool,
    ) -> (Closer, CloseAttempt) {
        let mut state = self.state.lock().expect("session lifecycle");
        let closer = Closer::enter(self, &mut state);
        if for_restart && self.close.borrow().is_none() {
            state.suspended = true;
        }
        let request = SessionCloseRequest::Explicit(actor);
        (closer, self.start_stop_locked(&mut state, request, false))
    }
    pub(super) fn attachment_status(&self) -> AttachmentStatus {
        Self::status(&self.state.lock().expect("session lifecycle"))
    }
    fn status(state: &State) -> AttachmentStatus {
        let phase = Self::phase(state);
        let failure = match &state.attachment {
            AttachmentState::Failed { failure, .. } => Some(failure.clone()),
            _ => None,
        };
        attachment_status(phase, failure, state.attachment_evidence_failure.clone())
    }
    fn phase(state: &State) -> AttachmentPhase {
        match &state.attachment {
            AttachmentState::Absent { .. } => AttachmentPhase::Absent,
            AttachmentState::Authorized(_) | AttachmentState::Abandoning { .. } => {
                AttachmentPhase::Waiting
            }
            AttachmentState::Starting { .. } => AttachmentPhase::Starting,
            AttachmentState::Attached { .. } if state.provider_ready => AttachmentPhase::Attached,
            AttachmentState::Attached { .. } => AttachmentPhase::Starting,
            AttachmentState::Failed { failure, .. } => AttachmentPhase::Failed(failure.code()),
        }
    }
    pub(super) fn preview_group(&self) -> Option<tokio::sync::watch::Receiver<u32>> {
        let state = self.state.lock().expect("session lifecycle");
        match &state.attachment {
            AttachmentState::Attached { provider, .. } if state.provider_ready => {
                provider.session.preview_group()
            }
            _ => None,
        }
    }
    pub(super) fn supports_turn_cancel(&self) -> bool {
        let state = self.state.lock().expect("session lifecycle");
        match &state.attachment {
            AttachmentState::Attached { provider, .. } if state.provider_ready => {
                provider.session.supports_turn_cancel()
            }
            _ => false,
        }
    }
    pub(super) fn operation_capabilities(&self) -> OperationCapabilities {
        let state = self.state.lock().expect("session lifecycle");
        match &state.attachment {
            AttachmentState::Attached { provider, .. } if state.provider_ready => {
                provider.session.operation_capabilities()
            }
            _ => OperationCapabilities::default(),
        }
    }
    pub(super) fn authorize_attachment(
        self: &Arc<Self>,
        request: AttachmentRequest,
    ) -> Result<AttachmentAuthorization, AgentError> {
        let _tree = self.hold_tree_admission()?;
        let mut state = self.state.lock().expect("session lifecycle");
        if matches!(state.work_status, WorkStatus::Open) {
            if let Some(report) = state
                .cleanup
                .as_ref()
                .and_then(|cleanup| cleanup.result.borrow().clone())
                .filter(|report| report.is_confirmed() && report.audit().is_ok())
            {
                self.attachment.confirm_cleanup(&report);
                state.cleanup = None;
            }
        }
        if !matches!(state.work_status, WorkStatus::Open) || state.cleanup.is_some() {
            return Err(AgentError::Closed);
        }
        let recorded = match &state.attachment {
            AttachmentState::Absent { recorded } => *recorded,
            AttachmentState::Failed { recorded, .. } if !self.attachment.needs_cleanup() => {
                *recorded
            }
            AttachmentState::Authorized(_)
            | AttachmentState::Abandoning { .. }
            | AttachmentState::Starting { .. }
            | AttachmentState::Attached { .. }
            | AttachmentState::Failed { .. } => {
                return Err(AgentError::AttachmentAuthorizationStale)
            }
        };
        let (cause, actor) = match request {
            AttachmentRequest::CallerRequested(actor) => (
                if recorded {
                    AttachmentCause::Reopen
                } else {
                    AttachmentCause::Initial
                },
                Some(actor),
            ),
            AttachmentRequest::AutomaticRecovery if recorded && state.automatic_recovery_ready => {
                (AttachmentCause::AutomaticRecovery, None)
            }
            AttachmentRequest::AutomaticRecovery => {
                return Err(AgentError::AttachmentAuthorizationStale)
            }
        };
        let id = state.next_attachment_authorization;
        state.next_attachment_authorization += 1;
        let (cancelled, cancellation) = watch::channel(false);
        state.attachment_evidence.clear();
        let authority = AttachmentAuthority {
            id,
            work_generation: state.work_generation,
            attachment_generation: state.attachment_generation,
            cause,
            actor: actor.clone(),
            cancelled,
        };
        state.attachment = AttachmentState::Authorized(authority);
        Ok(AttachmentAuthorization {
            id,
            work_generation: state.work_generation.0,
            attachment_generation: state.attachment_generation,
            cause,
            actor,
            owner: Arc::downgrade(self),
            cancelled: cancellation,
            consumed: false,
        })
    }
    pub(super) fn start_attachment(
        self: &Arc<Self>,
        mut authorization: AttachmentAuthorization,
    ) -> Result<(AttachmentStart, AttachmentWait), AgentError> {
        let mut state = self.state.lock().expect("session lifecycle");
        let matches = authorization
            .owner
            .upgrade()
            .is_some_and(|owner| Arc::ptr_eq(&owner, self))
            && matches!(&state.attachment, AttachmentState::Authorized(authority)
            if authority.id == authorization.id
                && authority.work_generation.0 == authorization.work_generation
                && authority.attachment_generation == authorization.attachment_generation
                && authority.cause == authorization.cause
                && authority.actor == authorization.actor)
            && state.work_generation.0 == authorization.work_generation
            && state.attachment_generation == authorization.attachment_generation
            && matches!(state.work_status, WorkStatus::Open)
            && state.cleanup.is_none();
        if !matches {
            return Err(AgentError::AttachmentAuthorizationStale);
        }
        authorization.consumed = true;
        let (result, wait) = watch::channel(None);
        let (open_stop, open_control) = watch::channel(None);
        let (started_evidence, started_result) = watch::channel(None);
        let attachment_generation = state.attachment_generation;
        state.attachment_evidence.push(AttachmentEvidenceSlot {
            generation: attachment_generation,
            transition: AttachmentEvidenceTransition::Started,
            result: started_result,
        });
        let start = AttachmentStart {
            generation: attachment_generation,
            cause: authorization.cause,
            record: AttachmentTransition {
                session_id: self.session_id.clone(),
                generation: attachment_generation,
                before: AttachmentAuditStage::Waiting,
                after: AttachmentAuditStage::Starting,
                cause: AttachmentAuditCause::Started(authorization.cause),
                actor: authorization.actor.clone(),
            }
            .recorded(),
            result,
            open_control: ProviderOpenControl::new(open_control),
            started_evidence,
        };
        // Starting a replacement establishes its resource generation before
        // provider I/O begins, so a delayed control from the retired attachment
        // cannot report cleanup against the replacement while it is opening.
        state.provider_generation.0 += 1;
        state.attachment = AttachmentState::Starting {
            generation: start.generation,
            cause: start.cause,
            actor: authorization.actor.clone(),
            recorded: !matches!(start.cause, AttachmentCause::Initial),
            open_stop,
        };
        let wait = AttachmentWait {
            generation: start.generation,
            result: wait,
        };
        Ok((start, wait))
    }
    pub(super) fn abandon_attachment_authorization(
        self: &Arc<Self>,
        authorization: &AttachmentAuthorization,
    ) {
        let (generation, recorded, cause, record, completion) = {
            let mut state = self.state.lock().expect("session lifecycle");
            let matching = matches!(&state.attachment, AttachmentState::Authorized(authority)
                if authority.id == authorization.id
                    && authority.work_generation.0 == authorization.work_generation
                    && authority.attachment_generation == authorization.attachment_generation);
            if !matching {
                return;
            }
            let (cause, actor) = match &state.attachment {
                AttachmentState::Authorized(authority) => {
                    authority.cancelled.send_replace(true);
                    (authority.cause, authority.actor.clone())
                }
                _ => unreachable!("matching authorization"),
            };
            let recorded = !matches!(cause, AttachmentCause::Initial);
            state.attachment_generation += 1;
            let generation = state.attachment_generation;
            state.attachment = AttachmentState::Abandoning {
                generation,
                recorded,
            };
            let record = AttachmentTransition {
                session_id: self.session_id.clone(),
                generation: authorization.attachment_generation,
                before: AttachmentAuditStage::Waiting,
                after: AttachmentAuditStage::Absent,
                cause: AttachmentAuditCause::AuthorizationAbandoned,
                actor,
            }
            .recorded();
            let (completion, result) = watch::channel(None);
            state.attachment_evidence.push(AttachmentEvidenceSlot {
                generation: authorization.attachment_generation,
                transition: AttachmentEvidenceTransition::AuthorizationAbandoned,
                result,
            });
            self.changed.send_replace(());
            (generation, recorded, cause, record, completion)
        };
        let owner = self.clone();
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            let mut state = self.state.lock().expect("session lifecycle");
            let failure = attachment_failure(
                AttachmentFailureCode::Audit,
                generation,
                cause,
                AgentError::Protocol("attachment abandonment has no runtime".into()),
            );
            state.attachment_evidence_failure = Some(failure.clone());
            if state.attachment_generation == generation
                && matches!(state.attachment, AttachmentState::Abandoning { generation: current, .. } if current == generation)
            {
                state.attachment = AttachmentState::Failed { failure, recorded };
            }
            completion.send_replace(Some(Err(AgentError::AuditFailure)));
            self.changed.send_replace(());
            return;
        };
        let work = self.manager.carried(async move {
            let outcome = owner
                .record_new_attachment_evidence(ExecutionAuditRecord::Attachment(record))
                .await;
            let mut state = owner.state.lock().expect("session lifecycle");
            if state.attachment_generation == generation
                && matches!(state.attachment, AttachmentState::Abandoning { generation: current, .. } if current == generation)
            {
                if let Err(error) = &outcome {
                    let failure = attachment_failure(
                        AttachmentFailureCode::Audit,
                        generation,
                        cause,
                        error.clone(),
                    );
                    state.attachment_evidence_failure = Some(failure.clone());
                    state.attachment = AttachmentState::Failed {
                        failure,
                        recorded,
                    };
                } else {
                    state.attachment = AttachmentState::Absent { recorded };
                }
                owner.changed.send_replace(());
            } else if let Err(error) = &outcome {
                state.attachment_evidence_failure = Some(attachment_failure(
                    AttachmentFailureCode::Audit,
                    generation,
                    cause,
                    error.clone(),
                ));
                owner.changed.send_replace(());
            }
            completion.send_replace(Some(outcome));
        });
        runtime.spawn(work);
    }
    pub(super) async fn record_attachment_audit(
        &self,
        record: ExecutionAuditRecord,
    ) -> Result<(), AgentError> {
        #[cfg(test)]
        let pause = {
            let stage = match &record {
                ExecutionAuditRecord::Attachment(record) => Some(record.after()),
                _ => None,
            };
            let mut pause = self.attachment_audit_pause.lock().unwrap();
            if pause
                .as_ref()
                .is_some_and(|pause| Some(pause.stage) == stage)
            {
                pause.take()
            } else {
                None
            }
        };
        #[cfg(test)]
        if let Some(pause) = pause {
            let _ = pause.entered.send(());
            let _ = pause.release.await;
        }
        self.audit
            .record(record, "attachment_evidence", || {})
            .await
            .map_err(AuditObservationFailure::into_agent_error)
    }
    pub(super) fn attachment_current(&self, generation: u64) -> bool {
        let state = self.state.lock().expect("session lifecycle");
        state.attachment_generation == generation
            && matches!(state.work_status, WorkStatus::Open)
            && matches!(state.attachment, AttachmentState::Starting { generation: current, .. } if current == generation)
    }
    pub(super) fn attachment_published(&self, generation: u64) -> bool {
        let state = self.state.lock().expect("session lifecycle");
        state.attachment_generation == generation
            && matches!(state.work_status, WorkStatus::Open)
            && matches!(state.attachment, AttachmentState::Attached { generation: current, .. } if current == generation)
    }
    pub(super) async fn run_attachment_transition<T, E>(
        &self,
        generation: u64,
        operation: impl Future<Output = Result<T, E>>,
    ) -> Result<T, E>
    where
        E: From<AgentError>,
    {
        let _transition = self.resource_transition.lock().await;
        if !self.attachment_current(generation) {
            return Err(AgentError::Closed.into());
        }
        operation.await
    }
    async fn retire_cleanup_proof(&self) -> Result<(), AgentError> {
        if let Some(scope) = self.owned_gate().and_then(|gate| gate.cleanup_scope()) {
            self.manager
                .retire_sdk_cleanup(&scope)
                .await
                .map_err(AgentError::Storage)?;
        }
        Ok(())
    }
    pub(super) async fn record_new_attachment_evidence(
        &self,
        record: ExecutionAuditRecord,
    ) -> Result<(), AgentError> {
        {
            let _transition = self.resource_transition.lock().await;
            self.retire_cleanup_proof().await?;
        }
        // The actual audit receipt is independent of physical resource release.
        self.record_attachment_audit(record).await
    }
    pub(super) async fn run_attachment<T, E>(
        &self,
        generation: u64,
        operation: impl Future<Output = Result<T, E>>,
    ) -> Result<T, E>
    where
        E: From<AgentError>,
    {
        #[cfg(test)]
        let operation = async {
            let pause = self.preparation_pause.lock().unwrap().take();
            if let Some((entered, release)) = pause {
                let _ = entered.send(());
                let _ = release.await;
            }
            operation.await
        };
        self.run_attachment_transition(generation, operation).await
    }
    // The same resource fence orders durable proof publication against a
    // replacement's acknowledged retirement before its first external effect.
    pub(super) async fn record_cleanup_proof(
        &self,
        ticket: &CloseAttempt,
        operation: impl Future<Output = Result<(), AgentError>>,
    ) -> Result<(), AgentError> {
        let _transition = self.resource_transition.lock().await;
        let current = {
            let state = self.state.lock().expect("session lifecycle");
            state.provider_generation.0 == ticket.provider_generation
                && (state.attachment_generation == ticket.attachment_generation
                    || state.stop_retirement
                        == Some(StopRetirement {
                            stop: ticket.id,
                            attachment_generation: state.attachment_generation,
                        }))
        };
        if !current {
            return Err(AgentError::AttachmentAuthorizationStale);
        }
        operation.await
    }
    pub(super) fn publish_attachment(
        &self,
        generation: u64,
        attached: AttachedProvider,
    ) -> Result<(AttachmentAuditRecord, AttachmentEvidenceCompletion), Box<AttachedProvider>> {
        let mut state = self.state.lock().expect("session lifecycle");
        if state.attachment_generation != generation
            || !matches!(state.work_status, WorkStatus::Open)
            || !matches!(state.attachment, AttachmentState::Starting { generation: current, .. } if current == generation)
        {
            return Err(Box::new(attached));
        }
        let (cause, actor) = match &state.attachment {
            AttachmentState::Starting { cause, actor, .. } => (*cause, actor.clone()),
            _ => unreachable!("matching starting attachment"),
        };
        let record = AttachmentTransition {
            session_id: self.session_id.clone(),
            generation,
            before: AttachmentAuditStage::Starting,
            after: AttachmentAuditStage::ContextPublished,
            cause: AttachmentAuditCause::Published,
            actor: actor.clone(),
        }
        .recorded();
        state.provider_ready = false;
        state.automatic_recovery_ready = false;
        state.attachment = AttachmentState::Attached {
            generation,
            cause,
            actor,
            provider: attached,
        };
        let (completion, result) = watch::channel(None);
        state.attachment_evidence.push(AttachmentEvidenceSlot {
            generation,
            transition: AttachmentEvidenceTransition::ContextPublished,
            result,
        });
        self.changed.send_replace(());
        Ok((record, completion))
    }
    pub(super) fn acknowledge_attachment_publication(&self, generation: u64) -> bool {
        let mut state = self.state.lock().expect("session lifecycle");
        if state.attachment_generation != generation
            || !matches!(state.work_status, WorkStatus::Open)
            || !matches!(state.attachment, AttachmentState::Attached { generation: current, .. } if current == generation)
        {
            return false;
        }
        state.provider_ready = true;
        self.changed.send_replace(());
        true
    }
    pub(super) fn fail_attachment(
        &self,
        generation: u64,
        code: AttachmentFailureCode,
        error: AgentError,
        recorded_context: bool,
    ) -> Result<Option<(AttachmentAuditRecord, AttachmentEvidenceCompletion)>, ()> {
        let mut state = self.state.lock().expect("session lifecycle");
        if state.attachment_generation == generation
            && matches!(state.attachment,
                AttachmentState::Starting { generation: current, .. }
                | AttachmentState::Attached { generation: current, .. }
                if current == generation)
        {
            let (recorded, cause, before, actor) = match &state.attachment {
                AttachmentState::Starting {
                    recorded,
                    cause,
                    actor,
                    ..
                } => (
                    *recorded || recorded_context,
                    *cause,
                    AttachmentAuditStage::Starting,
                    actor.clone(),
                ),
                AttachmentState::Attached { cause, actor, .. } => (
                    true,
                    *cause,
                    if state.provider_ready {
                        AttachmentAuditStage::Attached
                    } else {
                        AttachmentAuditStage::ContextPublished
                    },
                    actor.clone(),
                ),
                _ => unreachable!("matching attachment attempt"),
            };
            state.provider_ready = false;
            state.attachment = AttachmentState::Failed {
                failure: attachment_failure(code, generation, cause, error),
                recorded,
            };
            let completion = if code == AttachmentFailureCode::Audit {
                None
            } else {
                let (completion, result) = watch::channel(None);
                state.attachment_evidence.push(AttachmentEvidenceSlot {
                    generation,
                    transition: AttachmentEvidenceTransition::Failed,
                    result,
                });
                let record = AttachmentTransition {
                    session_id: self.session_id.clone(),
                    generation,
                    before,
                    after: AttachmentAuditStage::Failed,
                    cause: AttachmentAuditCause::Failed,
                    actor,
                }
                .recorded();
                Some((record, completion))
            };
            self.changed.send_replace(());
            Ok(completion)
        } else {
            Err(())
        }
    }

    pub(super) fn retain_attachment_evidence_failure(
        &self,
        generation: u64,
        cause: AttachmentCause,
        error: AgentError,
    ) {
        let mut state = self.state.lock().expect("session lifecycle");
        state.attachment_evidence_failure = Some(attachment_failure(
            AttachmentFailureCode::Audit,
            generation,
            cause,
            error,
        ));
        self.changed.send_replace(());
    }
    pub(super) fn accept_work(self: &Arc<Self>) -> Result<WorkPermit, AgentError> {
        self.accept_active(Purpose::NewTurn)
    }
    /// Admits one more step of a turn that was already taken.
    pub(super) fn accept_preparation(self: &Arc<Self>) -> Result<WorkPermit, AgentError> {
        self.accept_active(Purpose::TakenTurn)
    }
    fn accept_active(self: &Arc<Self>, purpose: Purpose) -> Result<WorkPermit, AgentError> {
        let work = self.accept_work_kind(WorkPhase::Active, purpose)?;
        #[cfg(test)]
        {
            let pause = self.work_admission_pause.lock().unwrap().take();
            if let Some((entered, release)) = pause {
                tokio::task::block_in_place(|| {
                    entered.send(()).unwrap();
                    release.recv().unwrap();
                });
            }
        }
        Ok(work)
    }
    #[cfg(test)]
    pub(super) fn pause_next_work_admission(
        &self,
        entered: oneshot::Sender<()>,
        release: Receiver<()>,
    ) {
        *self.work_admission_pause.lock().unwrap() = Some((entered, release));
    }
    pub(super) fn accept_waiting_work(self: &Arc<Self>) -> Result<WorkPermit, AgentError> {
        self.accept_work_kind(WorkPhase::Waiting, Purpose::NewTurn)
    }
    pub(super) fn accept_control(self: &Arc<Self>) -> Result<WorkPermit, AgentError> {
        self.accept_work_kind(WorkPhase::Active, Purpose::Control)
    }
    /// [`Self::accept_control`] for a change to later turns, which an agent
    /// that waits to close takes no more of.
    pub(super) fn accept_setting(self: &Arc<Self>) -> Result<WorkPermit, AgentError> {
        self.accept_work_kind(WorkPhase::Active, Purpose::Setting)
    }
    pub(super) fn claim_waiting_failure(
        &self,
        permits: &[&WorkPermit],
    ) -> Vec<Option<InvocationCancellationEvent>> {
        let mut state = self.state.lock().expect("session lifecycle");
        permits
            .iter()
            .map(|permit| {
                let work = state
                    .work
                    .get_mut(&permit.id)
                    .expect("owned queued work permit");
                if let Some(cancellation) = work.cancellation.borrow().clone() {
                    Some(cancellation)
                } else {
                    assert!(matches!(work.phase, WorkPhase::Waiting));
                    work.phase = WorkPhase::Settling;
                    None
                }
            })
            .collect()
    }
    fn accept_work_kind(
        self: &Arc<Self>,
        phase: WorkPhase,
        purpose: Purpose,
    ) -> Result<WorkPermit, AgentError> {
        let _tree = self.hold_tree_admission()?;
        let mut state = self.state.lock().expect("session lifecycle");
        self.accept_work_locked(&mut state, phase, purpose)
    }
    fn accept_work_locked(
        self: &Arc<Self>,
        state: &mut State,
        phase: WorkPhase,
        purpose: Purpose,
    ) -> Result<WorkPermit, AgentError> {
        if matches!(phase, WorkPhase::Waiting)
            && matches!(state.attachment, AttachmentState::Failed { .. })
        {
            return Err(AgentError::AttachmentUnavailable(Self::phase(state)));
        }
        if state.draining.is_some() && matches!(purpose, Purpose::NewTurn | Purpose::Setting) {
            return Err(AgentError::Closed);
        }
        // Stated as what is accepted and then negated once, rather than as two
        // negations joined: an open session takes work, and a closing one still
        // takes the waiting kind for as long as it accepts it.
        let accepted = matches!(state.work_status, WorkStatus::Open)
            || (matches!(phase, WorkPhase::Waiting) && self.accepts_waiting(state));
        if !accepted {
            if let Some(error) = state
                .cleanup
                .as_ref()
                .filter(|_| {
                    matches!(&state.work_status, WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop)
                    if matches!(stop.recovery, RecoveryPolicy::Automatic))
                })
                .and_then(|cleanup| {
                    cleanup.result.borrow().as_ref().and_then(|report| {
                        report
                            .is_confirmed()
                            .then(|| report.audit().clone().err())
                            .flatten()
                    })
                })
            {
                return Err(error);
            }
            return Err(AgentError::Closed);
        }
        if matches!(phase, WorkPhase::Active)
            && (!state.provider_ready
                || !matches!(state.attachment, AttachmentState::Attached { .. }))
        {
            let phase = match &state.attachment {
                AttachmentState::Absent { .. } => AttachmentPhase::Absent,
                AttachmentState::Authorized(_) | AttachmentState::Abandoning { .. } => {
                    AttachmentPhase::Waiting
                }
                AttachmentState::Starting { .. } => AttachmentPhase::Starting,
                AttachmentState::Failed { failure, .. } => AttachmentPhase::Failed(failure.code()),
                AttachmentState::Attached { .. } => AttachmentPhase::Starting,
            };
            return Err(AgentError::AttachmentUnavailable(phase));
        }
        if matches!(purpose, Purpose::Control | Purpose::Setting) && !state.provider_ready {
            return Err(AgentError::AttachmentUnavailable(Self::phase(state)));
        }
        let id = state.next_work;
        state.next_work += 1;
        let work_generation = state.work_generation;
        let (cancellation, cancellation_notice) = watch::channel(None);
        state.work.insert(
            id,
            OwnedWork {
                work_generation,
                phase,
                message: None,
                execution: None,
                retired: false,
                asks: StopAsks::default(),
                cancellation,
            },
        );
        Ok(WorkPermit {
            owner: self.clone(),
            id,
            binding: Mutex::new((work_generation, state.provider_generation)),
            stop: self.stop.subscribe(),
            cancellation: cancellation_notice,
        })
    }
    fn activate_waiting(
        &self,
        permit: &WorkPermit,
        execution: Option<ExecutionId>,
    ) -> Result<(), AgentError> {
        let mut state = self.state.lock().expect("session lifecycle");
        if !matches!(state.work_status, WorkStatus::Open)
            || !state.provider_ready
            || !matches!(state.attachment, AttachmentState::Attached { .. })
        {
            return Err(AgentError::AttachmentUnavailable(match &state.attachment {
                AttachmentState::Absent { .. } => AttachmentPhase::Absent,
                AttachmentState::Authorized(_) | AttachmentState::Abandoning { .. } => {
                    AttachmentPhase::Waiting
                }
                AttachmentState::Starting { .. } => AttachmentPhase::Starting,
                AttachmentState::Attached { .. } if state.provider_ready => {
                    AttachmentPhase::Attached
                }
                AttachmentState::Attached { .. } => AttachmentPhase::Starting,
                AttachmentState::Failed { failure, .. } => AttachmentPhase::Failed(failure.code()),
            }));
        }
        let work_generation = state.work_generation;
        let provider_generation = state.provider_generation;
        let work = state.work.get_mut(&permit.id).ok_or(AgentError::Closed)?;
        if !matches!(work.phase, WorkPhase::Waiting) || work.cancellation.borrow().is_some() {
            return Err(AgentError::Closed);
        }
        work.work_generation = work_generation;
        work.phase = WorkPhase::Active;
        work.execution = execution;
        *permit.binding.lock().expect("work binding") = (work_generation, provider_generation);
        Ok(())
    }
    fn defer_active(&self, permit: &WorkPermit) -> Result<(), AgentError> {
        let mut state = self.state.lock().expect("session lifecycle");
        let (work_generation, provider_generation) = permit.generations();
        if state.work_generation != work_generation
            || state.provider_generation != provider_generation
            || !matches!(state.work_status, WorkStatus::Open)
        {
            return Err(AgentError::Closed);
        }
        let work = state.work.get_mut(&permit.id).ok_or(AgentError::Closed)?;
        if !matches!(work.phase, WorkPhase::Active) || work.cancellation.borrow().is_some() {
            return Err(AgentError::Closed);
        }
        work.phase = WorkPhase::Waiting;
        Ok(())
    }
    pub(super) fn attached_provider(
        &self,
        permit: &WorkPermit,
    ) -> Result<AttachedProvider, AgentError> {
        let state = self.state.lock().expect("session lifecycle");
        let (work_generation, provider_generation) = permit.generations();
        if state.work_generation != work_generation
            || state.provider_generation != provider_generation
        {
            return Err(AgentError::Closed);
        }
        match &state.attachment {
            AttachmentState::Attached { provider, .. } if state.provider_ready => {
                Ok(provider.clone())
            }
            _ => Err(AgentError::AttachmentUnavailable(Self::phase(&state))),
        }
    }
    pub(super) fn permission_read_context(
        &self,
        execution: &ExecutionId,
    ) -> Option<(ControlOrigin, AttachedProvider)> {
        let state = self.state.lock().expect("session lifecycle");
        if !state.provider_ready
            || !matches!(state.work_status, WorkStatus::Open)
            || !state.active.as_ref().is_some_and(|active| {
                active.work_generation == state.work_generation && &active.id == execution
            })
        {
            return None;
        }
        match &state.attachment {
            AttachmentState::Attached { provider, .. } => Some((
                ControlOrigin {
                    work_generation: state.work_generation,
                    provider_generation: state.provider_generation,
                },
                provider.clone(),
            )),
            _ => None,
        }
    }
    pub(super) fn active(&self) -> Option<ExecutionId> {
        self.state
            .lock()
            .expect("session lifecycle")
            .active
            .as_ref()
            .map(|active| active.id.clone())
    }
    pub(super) fn publish(&self, event: &ExecutionEvent) {
        let review = match event.update() {
            ExecutionUpdate::PermissionRequested { id, .. } => Published::Permission(id.clone()),
            ExecutionUpdate::QuestionAsked { id, .. } => Published::Question(id.clone()),
            _ => return,
        };
        let mut state = self.state.lock().expect("session lifecycle");
        let active = state.active.as_mut();
        if let Some(active) = active.filter(|active| &active.id == event.execution_id()) {
            active.published.push(review);
        }
    }
    pub(super) fn published(&self, turn: &ExecutionId) -> Vec<Published> {
        let state = self.state.lock().expect("session lifecycle");
        let active = state.active.as_ref().filter(|active| &active.id == turn);
        active.map_or_else(Vec::new, |active| active.published.clone())
    }
    pub(super) fn active_configuration(&self) -> Option<ActiveExecution> {
        self.state.lock().expect("session lifecycle").active.clone()
    }
    pub(super) fn acknowledge_active_configuration(&self, configured: Arc<dyn AgentProvider>) {
        let mut state = self.state.lock().expect("session lifecycle");
        // The configuration control holds Scheduler through publication. A new
        // invocation cannot replace this owner while the control awaits its ACK.
        if let Some(active) = state.active.as_mut() {
            active.configured = configured;
        }
    }
    pub(super) fn start_execution(
        &self,
        id: ExecutionId,
        configured: Arc<dyn AgentProvider>,
        work: &WorkPermit,
    ) -> Result<WorkGeneration, AgentError> {
        let mut state = self.state.lock().expect("session lifecycle");
        if !matches!(state.work_status, WorkStatus::Open) {
            return Err(AgentError::Closed);
        }
        let work_generation = state.work_generation;
        if let Some(owned) = state.work.get_mut(&work.id) {
            owned.execution = Some(id.clone());
        }
        state.active = Some(ActiveExecution {
            work_generation,
            id,
            configured,
            published: Vec::new(),
        });
        Ok(work_generation)
    }
    /// Whether `run` was selected and its outcome is not known.
    pub(super) fn runs(&self, run: &ExecutionId) -> bool {
        let state = self.state.lock().expect("session lifecycle");
        let mut work = state.work.values();
        work.any(|work| work.execution.as_ref() == Some(run))
    }
    /// The message whose run `run` this agent holds, and `run` itself when it holds
    /// no such run.
    pub(super) fn message_of(&self, run: &ExecutionId) -> ExecutionId {
        let state = self.state.lock().expect("session lifecycle");
        let mut held = state.work.values().filter_map(|work| work.message.as_ref());
        let named = held.find(|named| &named.run == run);
        named.map_or(run, |named| &named.message).clone()
    }
    /// Stop the turn `id`, or say what has it. One look decides, under the lock that
    /// native_handoff, a close and the ending of the turn take too. Linear in the
    /// turns that wait or run. `actor` is recorded with the stop.
    pub(super) fn stop_turn(
        self: &Arc<Self>,
        id: &ExecutionId,
        actor: Option<&ActionContext>,
    ) -> TurnStop {
        let tree = self.hold_tree_admission();
        let mut state = self.state.lock().expect("session lifecycle");
        let open = tree.is_ok() && matches!(state.work_status, WorkStatus::Open);
        let session = match &state.attachment {
            AttachmentState::Attached { provider, .. } if open && state.provider_ready => {
                Some(provider.session.clone())
            }
            _ => None,
        };
        let known = |(_, work): &(&u64, &mut OwnedWork)| work.answers_to(id);
        let Some((key, work)) = state.work.iter_mut().find(known) else {
            return TurnStop::Absent;
        };
        let run = work.execution.clone().expect("the run that was found");
        if let Some(first) = work.cancellation.borrow().as_ref() {
            return match first.cause {
                SchedulingCause::TurnStopped => TurnStop::Stopped {
                    run,
                    stop: first.clone(),
                },
                _ => TurnStop::Closing,
            };
        }
        if !matches!(work.phase, WorkPhase::Executing) {
            let stop = turn_stopped(actor.cloned());
            work.cancellation.send_replace(Some(stop.clone()));
            return TurnStop::Stopped { run, stop };
        }
        let Some(session) = session else {
            return TurnStop::Closing;
        };
        if !session.supports_turn_cancel() {
            return TurnStop::Unsupported;
        }
        let turn = *key;
        let accepted = self.accept_work_locked(&mut state, WorkPhase::Active, Purpose::Control);
        let Ok(permit) = accepted else {
            return TurnStop::Closing;
        };
        if let (Some(actor), Some(work)) = (actor, state.work.get_mut(&turn)) {
            work.asks.unanswered.push((permit.id, actor.clone()));
        }
        TurnStop::Ask {
            run,
            session,
            permit,
            turn,
        }
    }
    /// The agent program answered the stop that `ask` carried, or its answer got lost.
    /// A refused one leaves nothing behind. Answers the stop that came first of those
    /// that stand, or `None` when there is none or the turn is gone.
    pub(super) fn turn_stop_answered(
        &self,
        turn: u64,
        ask: &WorkPermit,
        refused: bool,
    ) -> Option<InvocationCancellationEvent> {
        let mut state = self.state.lock().expect("session lifecycle");
        let work = state.work.get_mut(&turn)?;
        work.asks.answered(ask.id, refused);
        let first = work.asks.first()?.clone();
        Some(turn_stopped(Some(first)))
    }
    pub(super) fn finish_execution(&self, work_generation: WorkGeneration) {
        let mut state = self.state.lock().expect("session lifecycle");
        if state
            .active
            .as_ref()
            .is_some_and(|active| active.work_generation == work_generation)
        {
            state.active = None;
        }
    }
    #[cfg(test)]
    pub(super) fn pause_next_preparation(
        &self,
        entered: oneshot::Sender<()>,
        release: oneshot::Receiver<()>,
    ) {
        *self.preparation_pause.lock().unwrap() = Some((entered, release));
    }
    #[cfg(test)]
    pub(super) fn notify_next_cleanup_start(&self, entered: oneshot::Sender<()>) {
        *self.cleanup_started.lock().unwrap() = Some(entered);
    }
    #[cfg(test)]
    pub(super) fn pause_next_stop_finalization(
        &self,
        entered: oneshot::Sender<()>,
        release: oneshot::Receiver<()>,
    ) {
        *self.finalization_pause.lock().unwrap() = Some((entered, release));
    }
    #[cfg(test)]
    pub(super) fn pause_before_native_steer_poll(
        &self,
        entered: oneshot::Sender<()>,
        release: oneshot::Receiver<()>,
    ) {
        *self.before_native_steer_poll.lock().unwrap() = Some((entered, release));
    }
    #[cfg(test)]
    pub(super) fn take_before_native_steer_poll(
        &self,
    ) -> Option<(oneshot::Sender<()>, oneshot::Receiver<()>)> {
        self.before_native_steer_poll.lock().unwrap().take()
    }
    #[cfg(test)]
    pub(super) fn pause_next_attachment_audit(
        &self,
        stage: AttachmentAuditStage,
        entered: oneshot::Sender<()>,
        release: oneshot::Receiver<()>,
    ) {
        *self.attachment_audit_pause.lock().unwrap() = Some(AttachmentAuditPause {
            stage,
            entered,
            release,
        });
    }
    pub(super) fn attachment_needs_cleanup(&self) -> bool {
        self.attachment.needs_cleanup()
    }
    pub(super) fn attachment_may_hold_resources(&self) -> bool {
        self.attachment.may_hold_resources()
    }
    /// Capture the work generation before polling a provider operation. Late failures only
    /// affect that work generation, never a restored or newly admitted provider generation.
    pub(super) fn work_generation(&self) -> WorkGeneration {
        self.state
            .lock()
            .expect("session lifecycle")
            .work_generation
    }
    pub(super) fn record_provider_state(
        &self,
        permit: &WorkPermit,
        provider_state: &ProviderSessionState,
    ) {
        if matches!(provider_state, ProviderSessionState::Usable) {
            return;
        }
        let mut state = self.state.lock().expect("session lifecycle");
        let (work_generation, provider_generation) = permit.generations();
        if state.provider_generation == provider_generation {
            self.apply_provider_state(&mut state, work_generation, provider_state);
        }
    }
    // Control receipts can arrive after restoration. Return their result, but
    // apply resource effects only to the attachment that admitted the control.
    pub(super) fn record_control_state(
        &self,
        permit: &WorkPermit,
        provider_state: &ProviderSessionState,
    ) {
        let mut state = self.state.lock().expect("session lifecycle");
        self.apply_control_state(&mut state, permit, provider_state);
    }
    fn apply_control_state(
        &self,
        state: &mut State,
        permit: &WorkPermit,
        provider_state: &ProviderSessionState,
    ) {
        let reported = matches!(provider_state, ProviderSessionState::CleanupReported(_));
        let (work_generation, provider_generation) = permit.generations();
        if state.provider_generation == provider_generation
            && (state.work_generation == work_generation || reported)
        {
            self.apply_provider_state(state, work_generation, provider_state);
        }
    }
    pub(super) fn start_control_cleanup(
        self: &Arc<Self>,
        permit: &WorkPermit,
    ) -> Option<CloseAttempt> {
        let mut state = self.state.lock().expect("session lifecycle");
        if state.provider_generation != permit.provider_generation_value() {
            return None;
        }
        // Applying this control's failure may already have stopped its work
        // generation. Cleanup still belongs to that same provider attachment.
        Some(self.start_stop_locked(&mut state, SessionCloseRequest::ExecutionFailed, false))
    }
    fn apply_provider_state(
        &self,
        state: &mut State,
        work_generation: WorkGeneration,
        provider_state: &ProviderSessionState,
    ) {
        if let ProviderSessionState::CleanupReported(report) = provider_state {
            let report = self.attachment.reconcile_cleanup(report.clone());
            if report.is_confirmed() {
                // Resource confirmation belongs to the provider attachment, even
                // when a concurrent stop already advanced the work generation.
                // Control callers checked the provider generation before this call;
                // execution reports are serialized with provider restoration.
                if Self::retire_confirmed_provider_generation(state) {
                    state.automatic_recovery_ready = report.audit().is_ok();
                }
                let replacement = match &state.work_status {
                    WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop)
                        if stop.finalized
                            && state.cleanup.as_ref().is_some_and(|cleanup| {
                                cleanup
                                    .result
                                    .borrow()
                                    .as_ref()
                                    .is_some_and(|prior| !prior.is_confirmed())
                            }) =>
                    {
                        Some(stop.ticket.clone())
                    }
                    _ => None,
                };
                if let Some(prior) = replacement {
                    let attempt_id = prior.attempt_id + 1;
                    let (physical_completion, physical) = watch::channel(Some(report.clone()));
                    state.cleanup = Some(Cleanup {
                        provider_generation: state.provider_generation,
                        attempt_id,
                        completion: physical_completion,
                        result: physical,
                    });
                    let mut ticket = CloseAttempt::from_physical_report(
                        prior.id,
                        attempt_id,
                        prior.request.clone(),
                        report.clone(),
                        prior.evidence.clone(),
                        state.provider_generation.0,
                        state.attachment_generation,
                    );
                    ticket.folded_evidence = prior.folded_evidence;
                    let recovery = match &state.work_status {
                        WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop) => stop.recovery,
                        WorkStatus::Open => unreachable!("replacement requires a stop"),
                    };
                    state.work_status = if report.audit().is_ok() {
                        WorkStatus::Stopping(Stop {
                            ticket,
                            finalized: false,
                            recovery,
                        })
                    } else {
                        WorkStatus::Blocked(Stop {
                            ticket,
                            finalized: false,
                            recovery,
                        })
                    };
                    self.notify_stop(state, &prior.request, report.audit().is_err());
                    return;
                }
                if let Some(cleanup) = &state.cleanup {
                    cleanup.completion.send_replace(Some(report.clone()));
                } else {
                    let (completion, result) = watch::channel(Some(report.clone()));
                    state.cleanup = Some(Cleanup {
                        provider_generation: state.provider_generation,
                        attempt_id: 0,
                        completion,
                        result: result.clone(),
                    });
                }
                if report.audit().is_err() && matches!(state.work_status, WorkStatus::Open) {
                    // Physical retirement and audit acknowledgement are separate facts.
                    // The completed report is the stop owner: every admission mode
                    // observes the same failed acknowledgement, while an earlier
                    // stop keeps its original request and work generation.
                    state.work_generation.0 += 1;
                    let attempt_id = state
                        .cleanup
                        .as_ref()
                        .map_or(0, |cleanup| cleanup.attempt_id);
                    let ticket = CloseAttempt::from_physical_report(
                        state.work_generation.0,
                        attempt_id,
                        SessionCloseRequest::ExecutionFailed,
                        report.clone(),
                        state.attachment_evidence.clone(),
                        state.provider_generation.0,
                        state.attachment_generation,
                    );
                    state.work_status = WorkStatus::Blocked(Stop {
                        ticket,
                        finalized: false,
                        recovery: RecoveryPolicy::Automatic,
                    });
                }
                self.notify_stop(
                    state,
                    &SessionCloseRequest::ExecutionFailed,
                    report.audit().is_err(),
                );
                return;
            }
        }
        if matches!(provider_state, ProviderSessionState::Usable)
            || state.work_generation != work_generation
        {
            return;
        }
        // The caller starts cleanup through start_stop; this fence immediately
        // prevents another control between observing failure and starting cleanup.
        if matches!(state.work_status, WorkStatus::Open) {
            let report = match provider_state {
                ProviderSessionState::CleanupReported(report) => Some(report.clone()),
                _ => None,
            };
            let report =
                report.unwrap_or_else(|| CleanupReport::unconfirmed(AgentError::CleanupUncertain));
            let ticket = CloseAttempt::from_physical_report(
                state.work_generation.0 + 1,
                0,
                SessionCloseRequest::ExecutionFailed,
                report,
                state.attachment_evidence.clone(),
                state.provider_generation.0,
                state.attachment_generation,
            );
            state.work_generation.0 += 1;
            state.work_status = WorkStatus::Blocked(Stop {
                ticket,
                finalized: false,
                recovery: RecoveryPolicy::CleanupNotStarted,
            });
            self.notify_stop(state, &SessionCloseRequest::ExecutionFailed, true);
        }
    }
    fn retire_confirmed_provider_generation(state: &mut State) -> bool {
        state.active = None;
        state.provider_ready = false;
        if matches!(state.attachment, AttachmentState::Attached { .. }) {
            state.attachment_generation += 1;
            state.attachment = AttachmentState::Absent { recorded: true };
            state.stop_retirement = match &state.work_status {
                WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop) => Some(StopRetirement {
                    stop: stop.ticket.id,
                    attachment_generation: state.attachment_generation,
                }),
                WorkStatus::Open => None,
            };
            true
        } else {
            false
        }
    }
    /// Save each admitted owner's first causal stop before waking any operation. A
    /// person who asked the agent program to stop the turn came first.
    fn notify_stop(&self, state: &mut State, request: &SessionCloseRequest, include_waiting: bool) {
        let actor = match request {
            SessionCloseRequest::Explicit(actor) => Some(actor.clone()),
            _ => None,
        };
        let cancellation = InvocationCancellationEvent {
            cause: if actor.is_some() {
                if state.suspended {
                    SchedulingCause::Suspended
                } else {
                    SchedulingCause::SessionClosed
                }
            } else {
                SchedulingCause::RunnerStopped
            },
            actor,
        };
        for work in state.work.values_mut() {
            if !matches!(work.phase, WorkPhase::Settling)
                && (include_waiting || !matches!(work.phase, WorkPhase::Waiting))
                && work.cancellation.borrow().is_none()
            {
                let asked = work.asks.first().cloned();
                let first = asked.map(|actor| turn_stopped(Some(actor)));
                let first = first.unwrap_or_else(|| cancellation.clone());
                work.cancellation.send_replace(Some(first));
            }
        }
        self.stop.send_replace(());
    }
    pub(super) fn block_control(&self, origin: ControlOrigin) {
        let mut state = self.state.lock().expect("session lifecycle");
        if state.provider_generation == origin.provider_generation {
            self.block_work(&mut state, origin.work_generation);
        }
    }
    pub(super) fn block(&self, work_generation: WorkGeneration) {
        let mut state = self.state.lock().expect("session lifecycle");
        self.block_work(&mut state, work_generation);
    }
    fn block_work(&self, state: &mut State, work_generation: WorkGeneration) {
        if state.work_generation != work_generation {
            return;
        }
        self.apply_provider_state(
            state,
            work_generation,
            &ProviderSessionState::CleanupRequired,
        );
        // A supervisor or storage failure cannot prove that local settlement is
        // complete merely because provider resources were released.
        if let WorkStatus::Blocked(stop) | WorkStatus::Stopping(stop) = &mut state.work_status {
            if matches!(
                stop.recovery,
                RecoveryPolicy::CleanupNotStarted | RecoveryPolicy::Automatic
            ) {
                stop.recovery = RecoveryPolicy::NeedsExplicitClose;
            }
        }
    }
    pub(super) fn start_stop(self: &Arc<Self>, request: SessionCloseRequest) -> CloseAttempt {
        self.seal_disposal_if_requested(&request);
        let mut state = self.state.lock().expect("session lifecycle");
        self.start_stop_locked(&mut state, request, false)
    }
    /// Take no new work, and wait for the work already taken to end by itself.
    /// The first caller's actor closes the agent; later ones join that wait.
    /// An explicit stop that comes first ends the wait and is what it answers.
    pub(super) fn wait_to_stop(self: &Arc<Self>, actor: ActionContext) -> IdleStop {
        let changed = self.changed.subscribe();
        let mut state = self.state.lock().expect("session lifecycle");
        let closer = Closer::enter(self, &mut state);
        let stopped = if Self::closing_explicitly(&state) {
            let request = SessionCloseRequest::Explicit(actor);
            let attempt = self.start_stop_locked(&mut state, request, false);
            watch::channel(Some(attempt)).1
        } else {
            let drain = state.draining.get_or_insert_with(|| Drain {
                actor,
                stopped: watch::channel(None).0,
            });
            drain.stopped.subscribe()
        };
        self.changed.send_replace(());
        IdleStop {
            closer,
            changed,
            stopped,
        }
    }
    fn closing_explicitly(state: &State) -> bool {
        match &state.work_status {
            WorkStatus::Open => false,
            WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop) => {
                matches!(stop.recovery, RecoveryPolicy::ExplicitClose)
            }
        }
    }
    // The CleanupRequired settlement owns a policy refusal or a missed end-turn
    // grace. It may name an unstarted execution-failed fence. Every other stop,
    // including an observation deadline, keeps that fence.
    pub(super) fn start_stop_naming_fence(
        self: &Arc<Self>,
        request: SessionCloseRequest,
    ) -> CloseAttempt {
        self.seal_disposal_if_requested(&request);
        let mut state = self.state.lock().expect("session lifecycle");
        self.start_stop_locked(&mut state, request, true)
    }
    // Old invocation evidence cannot stop a newer work generation.
    pub(super) fn start_stop_for(
        self: &Arc<Self>,
        work_generation: WorkGeneration,
        request: SessionCloseRequest,
    ) -> Option<CloseAttempt> {
        let mut state = self.state.lock().expect("session lifecycle");
        if state.work_generation != work_generation {
            return None;
        }
        Some(self.start_stop_locked(&mut state, request, false))
    }
    fn start_stop_locked(
        self: &Arc<Self>,
        state: &mut State,
        request: SessionCloseRequest,
        name_unstarted_fence: bool,
    ) -> CloseAttempt {
        let explicit = matches!(request, SessionCloseRequest::Explicit(_));
        let attempt = self.begin_stop(state, request, name_unstarted_fence);
        if explicit {
            if let Some(drain) = state.draining.take() {
                drain.stopped.send_replace(Some(attempt.clone()));
            }
        }
        attempt
    }
    fn begin_stop(
        self: &Arc<Self>,
        state: &mut State,
        request: SessionCloseRequest,
        name_unstarted_fence: bool,
    ) -> CloseAttempt {
        let fresh_queue_stop = self.accepts_waiting(state)
            && state
                .work
                .values()
                .any(|work| work.work_generation == state.work_generation);
        let prior_stop = match &state.work_status {
            WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop) => Some(stop.ticket.clone()),
            WorkStatus::Open => None,
        };
        let existing = if fresh_queue_stop {
            None
        } else {
            prior_stop.clone()
        };
        let recovery = match &state.work_status {
            WorkStatus::Blocked(stop) | WorkStatus::Stopping(stop)
                if !matches!(request, SessionCloseRequest::Explicit(_)) =>
            {
                // The provider-state fence blocks admission before its owner
                // can start cleanup. Once owned cleanup starts, confirmed
                // cleanup and audit may recover it automatically. A concurrent
                // explicit close keeps ownership of its completion boundary.
                match stop.recovery {
                    RecoveryPolicy::CleanupNotStarted => RecoveryPolicy::Automatic,
                    recovery => recovery,
                }
            }
            _ if matches!(request, SessionCloseRequest::Explicit(_)) => {
                RecoveryPolicy::ExplicitClose
            }
            _ => RecoveryPolicy::Automatic,
        };
        // A provider-state fence blocks admission before its owner names the
        // cause. Cleanup has not started, so only the CleanupRequired settlement
        // may replace that unstarted execution-failed request: a policy refusal
        // or a missed end-turn grace. An observation deadline keeps the fence.
        // A later join keeps the cause that already started cleanup.
        let fence_only = name_unstarted_fence
            && matches!(
                (&state.work_status, &request),
                (
                    WorkStatus::Blocked(stop),
                    SessionCloseRequest::PolicyRefusal | SessionCloseRequest::DeadlineExceeded,
                ) if matches!(stop.recovery, RecoveryPolicy::CleanupNotStarted)
                    && matches!(stop.ticket.request, SessionCloseRequest::ExecutionFailed)
            );
        let first_request = if fence_only {
            request.clone()
        } else {
            existing
                .as_ref()
                .map_or_else(|| request.clone(), |ticket| ticket.request.clone())
        };
        let stop_id = existing
            .as_ref()
            .map_or(state.work_generation.0 + 1, |ticket| ticket.id);
        if existing.is_none() {
            let closing_attachment = match &state.attachment {
                AttachmentState::Authorized(authority) => Some((
                    state.attachment_generation,
                    AttachmentAuditStage::Waiting,
                    authority.cause,
                )),
                AttachmentState::Starting {
                    generation, cause, ..
                } => Some((*generation, AttachmentAuditStage::Starting, *cause)),
                _ => None,
            };
            state.work_generation.0 += 1;
            let recorded = match &state.attachment {
                AttachmentState::Absent { recorded }
                | AttachmentState::Abandoning { recorded, .. }
                | AttachmentState::Starting { recorded, .. }
                | AttachmentState::Failed { recorded, .. } => *recorded,
                AttachmentState::Authorized(authority) => {
                    !matches!(authority.cause, AttachmentCause::Initial)
                }
                AttachmentState::Attached { .. } => true,
            };
            let retained_failure = match &state.attachment {
                AttachmentState::Failed { failure, .. } => Some(failure.clone()),
                _ => None,
            };
            if let AttachmentState::Authorized(authority) = &state.attachment {
                authority.cancelled.send_replace(true);
            }
            if let AttachmentState::Starting { open_stop, .. } = &state.attachment {
                open_stop.send_if_modified(|current| {
                    if current.is_none() {
                        *current = Some(request.clone());
                        true
                    } else {
                        false
                    }
                });
            }
            state.attachment_generation += 1;
            state.attachment = match retained_failure {
                Some(failure) => AttachmentState::Failed { failure, recorded },
                None => AttachmentState::Absent { recorded },
            };
            if let Some((generation, before, attachment_cause)) = closing_attachment {
                let record = AttachmentTransition {
                    session_id: self.session_id.clone(),
                    generation,
                    before,
                    after: AttachmentAuditStage::Absent,
                    cause: AttachmentAuditCause::Closed,
                    actor: match &request {
                        SessionCloseRequest::Explicit(actor) => Some(actor.clone()),
                        _ => None,
                    },
                }
                .recorded();
                let (completion, result) = watch::channel(None);
                state.attachment_evidence.push(AttachmentEvidenceSlot {
                    generation,
                    transition: AttachmentEvidenceTransition::Closed,
                    result,
                });
                let owner = self.clone();
                self.manager.start(async move {
                    let outcome = owner
                        .record_new_attachment_evidence(ExecutionAuditRecord::Attachment(record))
                        .await;
                    if let Err(error) = &outcome {
                        owner.retain_attachment_evidence_failure(
                            generation,
                            attachment_cause,
                            error.clone(),
                        );
                    }
                    completion.send_replace(Some(outcome));
                    owner.changed.send_replace(());
                });
            }
        }
        if let SessionCloseRequest::Explicit(actor) = &request {
            self.close.send_replace(Some(actor.clone()));
        }
        // Joining cleanup does not reuse its cause for newly affected work.
        // notify_stop preserves first causes for owners that already stopped.
        self.notify_stop(
            state,
            &request,
            !matches!(recovery, RecoveryPolicy::Automatic),
        );
        state.provider_ready = false;
        let shared = existing.is_some()
            && state.cleanup.as_ref().is_some_and(|cleanup| {
                let reusable = cleanup.provider_generation == state.provider_generation
                    && match cleanup.result.borrow().as_ref() {
                        Some(report) => report.is_confirmed(),
                        None => cleanup.result.has_changed().is_ok(),
                    };
                reusable
            });
        if shared {
            if let WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop) = &mut state.work_status {
                stop.recovery = recovery;
            }
            return existing.expect("a reusable cleanup belongs to the existing stop");
        }
        let attempt_id = state
            .cleanup
            .as_ref()
            .map_or(0, |cleanup| cleanup.attempt_id + 1);
        let (physical_completion, physical) = watch::channel(None);
        let (completion, result) = watch::channel(None);
        let evidence = existing.as_ref().map_or_else(
            || state.attachment_evidence.clone(),
            |ticket| ticket.evidence.clone(),
        );
        let ticket = CloseAttempt {
            id: stop_id,
            attempt_id,
            provider_generation: state.provider_generation.0,
            attachment_generation: state.attachment_generation,
            request: first_request,
            physical: physical.clone(),
            result,
            completion,
            evidence,
            folded_evidence: existing
                .as_ref()
                .or(prior_stop.as_ref())
                .map_or_else(Vec::new, |ticket| ticket.folded_evidence.clone()),
        };
        let provider_generation = state.provider_generation;
        state.cleanup = Some(Cleanup {
            provider_generation,
            attempt_id,
            completion: physical_completion.clone(),
            result: physical,
        });
        state.work_status = WorkStatus::Stopping(Stop {
            ticket: ticket.clone(),
            finalized: false,
            recovery,
        });
        let owner = self.clone();
        let cleanup_request = ticket.request.clone();
        self.manager.start(async move {
            #[cfg(test)]
            if let Some(entered) = owner.cleanup_started.lock().unwrap().take() {
                let _ = entered.send(());
            }
            let _transition = owner.resource_transition.lock().await;
            owner.attachment.request_cleanup(cleanup_request);
            let report = owner.attachment.cleanup().await;
            let _state = owner.state.lock().expect("session lifecycle");
            let report = owner.attachment.reconcile_cleanup(report);
            physical_completion.send_replace(Some(report));
            owner.changed.send_replace(());
        });
        ticket
    }
    /// Called only after queue cancellation and evidence settlement have completed.
    /// Work permits delay reopening until every previously admitted owner retires.
    async fn finalize_stop(&self, ticket: &CloseAttempt, report: &CleanupReport) -> CleanupReport {
        #[cfg(test)]
        let pause = { self.finalization_pause.lock().unwrap().take() };
        #[cfg(test)]
        if let Some((entered, release)) = pause {
            let _ = entered.send(());
            let _ = release.await;
        }
        let _transition = self.resource_transition.lock().await;
        let mut state = self.state.lock().expect("session lifecycle");
        let current = matches!(&state.work_status, WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop)
            if stop.ticket.id == ticket.id && stop.ticket.attempt_id == ticket.attempt_id);
        if !current {
            ticket.completion.send_replace(Some(report.clone()));
            return report.clone();
        }
        if matches!(&state.work_status, WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop)
            if stop.finalized)
        {
            let report = ticket
                .result
                .borrow()
                .clone()
                .unwrap_or_else(|| report.clone());
            // An explicit caller may join an already-finalized automatic stop and
            // change only its recovery authority. Apply that authoritative policy
            // under the same attempt-id fence; outstanding work owners still gate
            // reopening in `maybe_reopen`.
            self.maybe_reopen(&mut state);
            return report;
        }
        // A concurrent retry or operation may have supplied newer evidence while
        // this waiter was settling work. Never republish its earlier snapshot.
        let latest = state
            .cleanup
            .as_ref()
            .filter(|cleanup| cleanup.attempt_id == ticket.attempt_id)
            .and_then(|cleanup| cleanup.result.borrow().clone())
            .unwrap_or_else(|| report.clone());
        let report = match report.audit() {
            Ok(()) => latest,
            Err(error) => latest.with_audit(Err(error.clone())),
        };
        let report = self.attachment.publish_final_cleanup(report);
        let stop = match &mut state.work_status {
            WorkStatus::Stopping(stop) | WorkStatus::Blocked(stop)
                if stop.ticket.id == ticket.id && stop.ticket.attempt_id == ticket.attempt_id =>
            {
                stop
            }
            _ => return report,
        };
        stop.finalized = true;
        let mut finalized_ticket = stop.ticket.clone();
        for slot in &ticket.evidence {
            let identity = (slot.generation, slot.transition);
            if !finalized_ticket.folded_evidence.contains(&identity) {
                finalized_ticket.folded_evidence.push(identity);
            }
        }
        let updated = Stop {
            ticket: finalized_ticket,
            finalized: true,
            recovery: stop.recovery,
        };
        state.work_status = if report.is_confirmed() {
            WorkStatus::Stopping(updated)
        } else {
            WorkStatus::Blocked(updated)
        };
        ticket.completion.send_replace(Some(report.clone()));
        if report.is_confirmed()
            && state
                .cleanup
                .as_ref()
                .is_some_and(|cleanup| cleanup.provider_generation == state.provider_generation)
        {
            Self::retire_confirmed_provider_generation(&mut state);
        }
        if !report.is_confirmed() || report.audit().is_err() {
            // Final cleanup failure removes the promised restoration boundary.
            // Waiting receipts must settle instead of waiting for a future close.
            self.notify_stop(&mut state, &ticket.request, true);
        }
        self.maybe_reopen(&mut state);
        report
    }
    /// Join physical cleanup and attachment audit ownership, then publish one
    /// common stop result. Every explicit and automatic stop uses this boundary.
    pub(super) async fn complete_stop(&self, ticket: &CloseAttempt) -> CleanupReport {
        let (cleanup, attachment_evidence) =
            tokio::join!(ticket.clone().wait_physical(), ticket.wait_evidence());
        let cleanup = match attachment_evidence {
            Ok(()) => cleanup,
            Err(error) => {
                let audit = match cleanup.audit() {
                    Ok(()) => error,
                    Err(first_error) => AgentError::MultipleOperationFailures {
                        first_error: Box::new(first_error.clone()),
                        subsequent_error: Box::new(error),
                    },
                };
                cleanup.with_audit(Err(audit))
            }
        };
        if self.lifetime_sealed() {
            if let Some(slot) = self.owned.get() {
                slot.gate
                    .note_attachment(cleanup.is_confirmed(), cleanup.audit().is_ok())
                    .await;
            }
        }
        self.finalize_stop(ticket, &cleanup).await
    }
    pub(super) fn accepts_queued(&self) -> bool {
        if self.lifetime_sealed() {
            return false;
        }
        let state = self.state.lock().unwrap();
        matches!(state.work_status, WorkStatus::Open) || self.accepts_waiting(&state)
    }
    fn accepts_waiting(&self, state: &State) -> bool {
        if self.lifetime_sealed() {
            return false;
        }
        matches!(&state.work_status, WorkStatus::Stopping(stop) if stop.finalized
            && matches!(stop.recovery, RecoveryPolicy::Automatic)
            && !matches!(stop.ticket.request, SessionCloseRequest::Explicit(_))
            && stop.ticket.result.borrow().as_ref().is_some_and(|report| report.is_confirmed() && report.audit().is_ok()))
    }
    fn maybe_reopen(&self, state: &mut State) {
        if self.lifetime_sealed() || (state.closes_for_good && Self::closing_explicitly(state)) {
            return;
        }
        let ready = match &state.work_status {
            WorkStatus::Stopping(stop)
                if stop.finalized
                    && (state.closers == 0
                        || !matches!(stop.recovery, RecoveryPolicy::ExplicitClose))
                    && matches!(
                        stop.recovery,
                        RecoveryPolicy::Automatic | RecoveryPolicy::ExplicitClose
                    )
                    && state.work.values().all(|work| {
                        matches!(work.phase, WorkPhase::Waiting)
                            || work.work_generation == state.work_generation
                    }) =>
            {
                stop.ticket
                    .result
                    .borrow()
                    .as_ref()
                    .is_some_and(|report| report.is_confirmed() && report.audit().is_ok())
            }
            _ => false,
        };
        if ready {
            let automatic = matches!(
                &state.work_status,
                WorkStatus::Stopping(stop)
                    if matches!(stop.recovery, RecoveryPolicy::Automatic)
            );
            state.work_status = WorkStatus::Open;
            state.active = None;
            state.automatic_recovery_ready = automatic;
            // A suspend decides one stop's cause, not the next one's.
            state.suspended = false;
            self.close.send_replace(None);
        }
    }
    pub(super) async fn wait_for_work(&self) {
        let mut changed = self.changed.subscribe();
        loop {
            if self
                .state
                .lock()
                .expect("session lifecycle")
                .work
                .is_empty()
            {
                return;
            }
            let _ = changed.changed().await;
        }
    }
    pub(super) async fn run_control<T>(
        &self,
        permit: &WorkPermit,
        operation: impl Future<Output = Result<T, ProviderOperationFailure>>,
    ) -> Result<T, AgentError> {
        self.run_provider_operation(permit, operation, false)
            .await
            .map_err(ProviderOperationFailure::into_error)
    }
    pub(super) async fn run_control_observed<T>(
        &self,
        permit: &WorkPermit,
        operation: impl Future<Output = Result<T, ProviderOperationFailure>>,
    ) -> Result<T, ProviderOperationFailure> {
        self.run_provider_operation(permit, operation, false).await
    }
    pub(super) async fn run_preparation<T>(
        &self,
        permit: &WorkPermit,
        operation: impl Future<Output = Result<T, ProviderOperationFailure>>,
    ) -> Result<T, AgentError> {
        let value = self
            .run_provider_operation(permit, operation, true)
            .await
            .map_err(ProviderOperationFailure::into_error)?;
        let mut state = self.state.lock().expect("session lifecycle");
        let (work_generation, provider_generation) = permit.generations();
        if state.work_generation != work_generation
            || state.provider_generation != provider_generation
            || !matches!(state.work_status, WorkStatus::Open)
            || state.cleanup.is_some()
        {
            return Err(AgentError::Closed);
        }
        state.provider_ready = true;
        Ok(value)
    }
    async fn run_provider_operation<T>(
        &self,
        permit: &WorkPermit,
        operation: impl Future<Output = Result<T, ProviderOperationFailure>>,
        preparation: bool,
    ) -> Result<T, ProviderOperationFailure> {
        let mut stop = permit.stop.clone();
        tokio::pin!(operation);
        let mut started = false;
        let stopped = stop.changed();
        tokio::pin!(stopped);
        std::future::poll_fn(|cx| {
            match self.poll_control(permit, operation.as_mut(), cx, preparation, &mut started) {
                Poll::Ready(result) => Poll::Ready(result),
                Poll::Pending if stopped.as_mut().poll(cx).is_ready() => {
                    // Shutdown may have won the lock just after the first poll.
                    // Give a concurrently delivered receipt the same final check.
                    match self.poll_control(
                        permit,
                        operation.as_mut(),
                        cx,
                        preparation,
                        &mut started,
                    ) {
                        Poll::Ready(result) => Poll::Ready(result),
                        Poll::Pending => Poll::Ready(Err(ProviderOperationFailure::new(
                            AgentError::Closed,
                            ProviderSessionState::CleanupRequired,
                        ))),
                    }
                }
                Poll::Pending => Poll::Pending,
            }
        })
        .await
    }
    fn poll_control<T>(
        &self,
        permit: &WorkPermit,
        operation: Pin<&mut impl Future<Output = Result<T, ProviderOperationFailure>>>,
        cx: &mut Context<'_>,
        preparation: bool,
        started: &mut bool,
    ) -> Poll<Result<T, ProviderOperationFailure>> {
        let mut state = self.state.lock().expect("session lifecycle");
        let (work_generation, provider_generation) = permit.generations();
        let stopped = state.work_generation != work_generation
            || state.provider_generation != provider_generation
            || (!preparation && !state.provider_ready)
            || !matches!(state.work_status, WorkStatus::Open);
        // Never start provider work after its admission closes. Once started,
        // retain an already-ready acknowledgement before honoring a concurrent
        // stop; otherwise a confirmed external effect would be lost.
        if stopped && (!*started || preparation) {
            return Poll::Ready(Err(ProviderOperationFailure::new(
                AgentError::Closed,
                ProviderSessionState::CleanupRequired,
            )));
        }
        *started = true;
        let result = catch_unwind(AssertUnwindSafe(|| {
            if stopped {
                // One final poll must see a ready acknowledgement even when this
                // task has spent its cooperative budget. Never await after stop.
                let final_poll = tokio::task::unconstrained(operation);
                tokio::pin!(final_poll);
                final_poll.poll(cx)
            } else {
                operation.poll(cx)
            }
        }))
        .unwrap_or_else(|_| {
            Poll::Ready(Err(ProviderOperationFailure::new(
                AgentError::Protocol("provider control panicked".into()),
                ProviderSessionState::CleanupRequired,
            )))
        });
        match result {
            Poll::Ready(Err(failure)) => {
                self.apply_control_state(&mut state, permit, failure.session_state());
                Poll::Ready(Err(failure))
            }
            Poll::Ready(Ok(value)) => Poll::Ready(Ok(value)),
            Poll::Pending if stopped => Poll::Ready(Err(ProviderOperationFailure::new(
                AgentError::Closed,
                ProviderSessionState::CleanupRequired,
            ))),
            Poll::Pending => Poll::Pending,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/agents/lifecycle_cleanup_proof.rs"]
mod cleanup_proof_tests;

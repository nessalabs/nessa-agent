use super::{StopCause, StopFault};
use crate::timer::clock;
use futures_util::FutureExt;
use nessa_agent_domain::{
    agent_execution::{
        executions::ExecutionId,
        leases::{
            AgentWork, EnvironmentRef, Lease, LeaseCleanup, LeaseDeadline, LeaseEndCause,
            LeaseGrants, LeaseId, LeasePhase, LeaseRefusal, LeaseRevision, LeaseTerms, LeaseWork,
            SandboxProfile, SandboxProfiles,
        },
        sessions::ExecutionSessionId,
    },
    effective_capabilities::value_objects::EffectiveCapabilities,
    model_metadata::value_objects::EffortLevel,
};
use nessa_agent_engine::agent_execution::sessions::{
    LeaseCommit, LeaseRecordError, SessionManager,
};
use nessa_agent_engine::handles::{Agent, Close, CloseError, CloseReport};
use nessa_agent_ports::agent_execution::{
    agents::AgentError,
    permissions::ActionContext,
    providers::{
        AgentProvider, ApprovalMode, CloseOutcome, ExecutionEventStream, HarnessHostIdentity,
        OpenedProviderSession, ProviderIdentity, ProviderObservationFuture, ProviderOpenError,
        ProviderOpenFuture, ProviderOpenRequest,
    },
    sessions::{CurrentLease, CurrentLeaseState, LeaseRecord},
    traces::LocalTraceStore,
};
use nessa_auth_ports::application::ports::Clock;
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentDeclaration {
    pub environment: EnvironmentRef,
    pub sandbox: SandboxProfiles,
    pub lease_scope: LeaseScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseScope {
    Conversation,
    Turn,
}

pub type EnvironmentFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Environment: Send + Sync {
    fn declaration(&self) -> EnvironmentDeclaration;
    fn open<'a>(
        &'a self,
        lease: &'a LeaseId,
        grant: &'a LeaseTerms,
        binding: Arc<dyn AgentProvider>,
    ) -> EnvironmentFuture<'a, Result<EnvironmentLease, LeaseRefusal>>;
    fn account<'a>(&'a self, lease: &'a LeaseId) -> EnvironmentFuture<'a, Option<LeaseCleanup>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrantedTerms {
    pub sandbox: SandboxProfile,
    pub timeout_ms: Option<u64>,
    pub lease_ms: Option<u64>,
}

pub struct EnvironmentLease {
    pub provider: Arc<dyn AgentProvider>,
    pub hold: Arc<dyn LeaseHold>,
    pub granted: GrantedTerms,
    pub workspace: Option<String>,
}

pub trait LeaseHold: Send + Sync {
    fn model_provider(
        &self,
        binding: Arc<dyn AgentProvider>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError>;

    fn ends(&self) -> Option<EnvironmentFuture<'static, LeaseEndCause>>;
    fn end(&self, cause: LeaseEndCause) -> EnvironmentFuture<'_, LeaseRelease>;
    fn accounted(&self) -> Option<EnvironmentFuture<'static, ()>> {
        None
    }
    fn turn_starting(&self, _execution: &str) {}
}

pub trait HeldSource: Send + Sync {
    fn read(
        &self,
        offset: u64,
        max: usize,
    ) -> EnvironmentFuture<'_, Result<Vec<u8>, HeldSourceFailure>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldSourceFailure {
    NotHeld,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(unix),
    allow(dead_code, reason = "answered by the Unix gateway's SSH adapter")
)]
pub enum LeaseRelease {
    ByAgentClose,
    Released(LeaseCleanup),
    Unanswered,
}

pub struct LeaseRequest {
    pub work: AgentWork,
    pub sandbox: SandboxProfile,
    pub binding: SandboxProfiles,
}

pub struct LeaseOpening {
    pub lease: LeaseId,
    pub terms: LeaseTerms,
    pub refusal: Option<LeaseRefusal>,
    pub fence: Arc<LeaseFence>,
    pub hold: Option<Arc<dyn LeaseHold>>,
    pub workspace: Option<String>,
    pub scope: LeaseScope,
}

pub async fn open_lease(
    environment: &dyn Environment,
    request: LeaseRequest,
    binding: Arc<dyn AgentProvider>,
    clock: &dyn Clock,
) -> LeaseOpening {
    let declaration = environment.declaration();
    let lease = LeaseId::new(uuid::Uuid::new_v4().to_string())
        .expect("a UUID is a portable lease identity");
    let terms = |sandbox, deadline| LeaseTerms {
        environment: declaration.environment.clone(),
        work: LeaseWork::Agent(request.work.clone()),
        sandbox,
        grants: LeaseGrants::Opening,
        deadline,
    };
    let admitted = match declaration
        .sandbox
        .intersect(request.binding)
        .admit(request.sandbox)
    {
        Ok(granted) => {
            let asked_at = clock.unix_milliseconds();
            let asked = GrantedTerms {
                sandbox: granted,
                timeout_ms: None,
                lease_ms: None,
            };
            match environment
                .open(
                    &lease,
                    &terms(granted, LeaseDeadline::UntilEnded),
                    binding.clone(),
                )
                .await
            {
                Ok(opened)
                    if GrantedTerms {
                        lease_ms: None,
                        ..opened.granted
                    } == asked =>
                {
                    let deadline = match opened.granted.lease_ms {
                        Some(ms) => LeaseDeadline::At(asked_at.saturating_add(ms)),
                        None => LeaseDeadline::UntilEnded,
                    };
                    Ok((terms(opened.granted.sandbox, deadline), opened))
                }
                Ok(opened) => {
                    tracing::warn!(
                        lease = lease.as_str(),
                        asked = ?asked,
                        granted = ?opened.granted,
                        "the environment granted other terms than asked; the lease is refused"
                    );
                    Err(LeaseRefusal::EnvironmentNotGranted)
                }
                Err(refusal) => Err(refusal),
            }
        }
        Err(refusal) => Err(refusal),
    };
    match admitted {
        Ok((terms, opened)) => LeaseOpening {
            fence: LeaseFence::new(lease.clone(), opened.provider, FencePhase::Live),
            lease,
            terms,
            refusal: None,
            hold: Some(opened.hold),
            workspace: opened.workspace,
            scope: declaration.lease_scope,
        },
        Err(refusal) => LeaseOpening {
            fence: LeaseFence::new(lease.clone(), binding, FencePhase::Closed),
            lease,
            terms: terms(request.sandbox, LeaseDeadline::UntilEnded),
            refusal: Some(refusal),
            hold: None,
            workspace: None,
            scope: declaration.lease_scope,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FencePhase {
    Live,
    Ending,
    Closed,
}

const MAX_KEPT_DROPS: u64 =
    (CurrentLease::MAX_RECORDS - 4 - Lease::MAX_LIVE_COMMANDS - CurrentLease::MAX_ASKED_FETCHES)
        as u64;

#[derive(Debug)]
struct FenceState {
    phase: FencePhase,
    drops: Vec<(ExecutionId, u64)>,
    kept: u64,
    uncounted: u64,
    cursor: u64,
}

pub struct LeaseFence {
    input_files: Arc<
        std::sync::OnceLock<
            Arc<dyn nessa_agent_ports::agent_execution::providers::InputFileResolver>,
        >,
    >,
    lease: LeaseId,
    inner: Arc<dyn AgentProvider>,
    state: Arc<Mutex<FenceState>>,
    not_live: tokio::sync::watch::Sender<bool>,
}
impl LeaseFence {
    fn new(lease: LeaseId, inner: Arc<dyn AgentProvider>, phase: FencePhase) -> Arc<Self> {
        Arc::new(Self {
            lease,
            inner,
            input_files: Arc::default(),
            not_live: tokio::sync::watch::Sender::new(phase != FencePhase::Live),
            state: Arc::new(Mutex::new(FenceState {
                phase,
                drops: Vec::new(),
                kept: 0,
                uncounted: 0,
                cursor: 0,
            })),
        })
    }
    fn with_inner(&self, inner: Arc<dyn AgentProvider>) -> Arc<Self> {
        Arc::new(Self {
            lease: self.lease.clone(),
            inner,
            state: self.state.clone(),
            not_live: self.not_live.clone(),
            input_files: self.input_files.clone(),
        })
    }
    pub fn set_input_files(
        &self,
        source: Arc<dyn nessa_agent_ports::agent_execution::providers::InputFileResolver>,
    ) {
        assert!(
            self.input_files.set(source).is_ok(),
            "one input resolver per lease"
        );
    }
    pub fn input_stop(&self) -> tokio::sync::watch::Receiver<bool> {
        self.not_live.subscribe()
    }
    fn state(&self) -> std::sync::MutexGuard<'_, FenceState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    pub fn ending(&self) {
        let mut state = self.state();
        if state.phase == FencePhase::Live {
            state.phase = FencePhase::Ending;
        }
        self.not_live.send_replace(true);
    }
    pub fn is_live(&self) -> bool {
        self.state().phase == FencePhase::Live
    }
    pub fn close(&self) {
        self.state().phase = FencePhase::Closed;
        self.not_live.send_replace(true);
    }
    pub fn take_drops(&self) -> Vec<LeaseRecord> {
        let mut state = self.state();
        if state.uncounted > 0 {
            tracing::warn!(
                lease = self.lease.as_str(),
                dropped = state.uncounted,
                "events dropped after their lease ended were counted but not kept"
            );
            state.uncounted = 0;
        }
        state
            .drops
            .drain(..)
            .map(|(turn, cursor)| LeaseRecord::EventDropped {
                lease: self.lease.clone(),
                turn,
                cursor,
            })
            .collect()
    }
}
impl AgentProvider for LeaseFence {
    fn offered(&self) -> bool {
        self.inner.offered()
    }
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        self.inner.harness_host_identity()
    }
    fn native_hooks_allowed(&self) -> bool {
        self.inner.native_hooks_allowed()
    }
    fn instructed(&self) -> bool {
        self.inner.instructed()
    }
    fn restores_saved_context(&self, saved: &ExecutionSessionId, has_invocations: bool) -> bool {
        self.inner.restores_saved_context(saved, has_invocations)
    }
    fn model_change_context(&self) -> Option<String> {
        self.inner
            .model_change_context()
            .map(|context| format!("lease:{}:{context}", self.lease.as_str()))
    }
    fn served_model_id(&self) -> Option<&str> {
        self.inner.served_model_id()
    }
    fn with_model_configuration(
        &self,
        mode: Option<ApprovalMode>,
        effort: Option<EffortLevel>,
        traces: Option<Arc<LocalTraceStore>>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        Ok(self.with_inner(self.inner.with_model_configuration(mode, effort, traces)?))
    }
    fn approval_mode(&self) -> Option<ApprovalMode> {
        self.inner.approval_mode()
    }
    fn effort_level(&self) -> Option<EffortLevel> {
        self.inner.effort_level()
    }
    fn launch_fingerprint(&self) -> String {
        self.inner.launch_fingerprint()
    }
    fn identity(&self) -> ProviderIdentity {
        self.inner.identity()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        self.inner.capabilities()
    }
    fn traces(&self) -> Option<Arc<LocalTraceStore>> {
        self.inner.traces()
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        match self.state().phase {
            FencePhase::Live => {}
            FencePhase::Ending => {
                let (_, _, mut control) = request.into_parts();
                return Box::pin(async move {
                    control.wait().await;
                    Err(ProviderOpenError::no_resources(AgentError::Closed))
                });
            }
            FencePhase::Closed => {
                return Box::pin(async {
                    Err(ProviderOpenError::no_resources(AgentError::Closed))
                });
            }
        }
        let state = self.state.clone();
        let input_files = self.input_files.get().cloned();
        let opening = self.inner.open(request);
        async move {
            opening.await.map(|opened| OpenedProviderSession {
                session: match input_files {
                    Some(source) => opened.session.with_input_files(source),
                    None => opened.session,
                },
                events: Box::new(FencedEvents {
                    inner: opened.events,
                    state,
                }),
            })
        }
        .boxed()
    }
}

struct FencedEvents {
    inner: Box<dyn ExecutionEventStream>,
    state: Arc<Mutex<FenceState>>,
}
impl ExecutionEventStream for FencedEvents {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async move {
            loop {
                let Some(event) = self.inner.next().await? else {
                    return Ok(None);
                };
                let mut state = self
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state.cursor = state.cursor.saturating_add(1);
                if state.phase != FencePhase::Closed {
                    return Ok(Some(event));
                }
                if state.kept < MAX_KEPT_DROPS {
                    state.kept += 1;
                    let cursor = state.cursor;
                    state.drops.push((event.execution_id().clone(), cursor));
                } else {
                    state.uncounted = state.uncounted.saturating_add(1);
                    if state.uncounted == 1 {
                        tracing::warn!(
                            turn = event.execution_id().as_str(),
                            cursor = state.cursor,
                            "a lease dropped more late events than it keeps; the rest are counted"
                        );
                    }
                }
            }
        })
    }
}

pub async fn issue(
    manager: &SessionManager,
    environment: &dyn Environment,
    opening: &LeaseOpening,
    actor: &ActionContext,
) -> Result<LeaseCommit<Option<LeaseRefusal>>, LeaseIssueError> {
    let earlier = manager
        .snapshot()
        .await
        .and_then(|snapshot| snapshot.lease)
        .and_then(|current| current.held().cloned());
    let accounted = match &earlier {
        Some(lease) if needs_accounting(lease) => Some(environment.account(lease.id()).await),
        _ => None,
    };
    let commit = manager
        .record_lease(|current| {
            if current.is_some_and(|current| {
                matches!(current.state(), CurrentLeaseState::Unreadable { .. })
            }) {
                return (Vec::new(), Err(LeaseIssueError::OverUnreadable));
            }
            let mut records = Vec::new();
            if let (Some(lease), Some(answer)) = (current.and_then(CurrentLease::held), accounted) {
                records.extend(account_earlier(lease, answer));
            }
            let revision = next_revision(current, &records);
            records.push(match opening.refusal {
                None => LeaseRecord::Issued {
                    lease: opening.lease.clone(),
                    revision,
                    terms: opening.terms.clone(),
                    actor: actor.clone(),
                },
                Some(refusal) => LeaseRecord::Refused {
                    lease: opening.lease.clone(),
                    revision,
                    terms: opening.terms.clone(),
                    refusal,
                    actor: actor.clone(),
                },
            });
            (records, Ok(opening.refusal))
        })
        .await
        .map_err(LeaseIssueError::Record)?;
    Ok(LeaseCommit {
        decided: commit.decided?,
        saved: commit.saved,
    })
}

#[derive(Debug)]
pub enum LeaseIssueError {
    Record(LeaseRecordError),
    OverUnreadable,
}

impl From<LeaseIssueError> for super::ConversationError {
    fn from(error: LeaseIssueError) -> Self {
        match error {
            LeaseIssueError::OverUnreadable => Self::LeaseUnreadable,
            LeaseIssueError::Record(
                LeaseRecordError::Refused(error) | LeaseRecordError::Storage(error),
            ) => Self::Storage(error),
            LeaseIssueError::Record(LeaseRecordError::NotLoaded | LeaseRecordError::Unreadable) => {
                Self::Unavailable
            }
        }
    }
}

impl std::fmt::Display for LeaseIssueError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Record(error) => error.fmt(formatter),
            Self::OverUnreadable => {
                formatter.write_str("the latest lease is one this build cannot read")
            }
        }
    }
}

fn needs_accounting(lease: &Lease) -> bool {
    matches!(
        lease.phase(),
        LeasePhase::Live
            | LeasePhase::Ending { .. }
            | LeasePhase::Interrupted {
                late_cleanup: None,
                ..
            }
    )
}

fn account_earlier(lease: &Lease, answer: Option<LeaseCleanup>) -> Vec<LeaseRecord> {
    let id = lease.id().clone();
    let Some(cleanup) = answer else {
        return match lease.phase() {
            LeasePhase::Live => vec![
                LeaseRecord::Ending {
                    lease: id.clone(),
                    cause: LeaseEndCause::Lost,
                    actor: None,
                },
                LeaseRecord::Interrupted { lease: id },
            ],
            LeasePhase::Ending { .. } => vec![LeaseRecord::Interrupted { lease: id }],
            LeasePhase::Ended { .. } | LeasePhase::Interrupted { .. } => Vec::new(),
        };
    };
    match lease.phase() {
        LeasePhase::Live => vec![
            LeaseRecord::Ending {
                lease: id.clone(),
                cause: LeaseEndCause::Lost,
                actor: None,
            },
            LeaseRecord::Ended { lease: id, cleanup },
        ],
        LeasePhase::Ending { .. } => vec![LeaseRecord::Ended { lease: id, cleanup }],
        LeasePhase::Interrupted {
            late_cleanup: None, ..
        } => vec![LeaseRecord::CleanupReported { lease: id, cleanup }],
        LeasePhase::Ended { .. } | LeasePhase::Interrupted { .. } => Vec::new(),
    }
}

fn next_revision(current: Option<&CurrentLease>, accounting: &[LeaseRecord]) -> LeaseRevision {
    let mut folded = current.cloned();
    for record in accounting {
        folded = CurrentLease::apply(folded.as_ref(), record).ok().or(folded);
    }
    let phase = folded
        .as_ref()
        .and_then(CurrentLease::held)
        .map(Lease::phase);
    let known = folded.as_ref().and_then(CurrentLease::revision);
    Lease::next_revision(phase, known).unwrap_or_else(|_| known.unwrap_or(LeaseRevision::FIRST))
}

pub fn confirmed_despite(
    fault: &StopFault,
    resources: Option<LeaseCleanup>,
) -> Option<CloseOutcome> {
    match resources {
        Some(LeaseCleanup::Confirmed { forced }) if fault.is_only_unsaved_records() => {
            Some(CloseOutcome { forced })
        }
        _ => None,
    }
}

fn report_of(closed: &Result<CloseReport, CloseError>) -> &CloseReport {
    closed.as_ref().unwrap_or_else(|error| error.report())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentEnd {
    Close,
    Suspend,
}

pub struct LiveLease {
    lease: LeaseId,
    fence: Arc<LeaseFence>,
    hold: Option<Arc<dyn LeaseHold>>,
    release: tokio::sync::Mutex<Option<LeaseRelease>>,
    cleanup: Mutex<Option<LeaseCleanup>>,
    scope: LeaseScope,
}
impl LiveLease {
    pub fn new(opening: &LeaseOpening) -> Self {
        Self {
            lease: opening.lease.clone(),
            fence: opening.fence.clone(),
            hold: opening.hold.clone(),
            release: tokio::sync::Mutex::new(None),
            cleanup: Mutex::new(None),
            scope: opening.scope,
        }
    }

    pub fn scope(&self) -> LeaseScope {
        self.scope
    }

    async fn release(&self, cause: LeaseEndCause, deadline: Duration) -> LeaseRelease {
        let release = std::panic::AssertUnwindSafe(nessa_timer::clock::timeout(deadline, async {
            let mut retained = self.release.lock().await;
            if let Some(release) = *retained {
                return release;
            }
            let release = match &self.hold {
                None => LeaseRelease::ByAgentClose,
                Some(hold) => hold.end(cause).await,
            };
            if release != LeaseRelease::Unanswered {
                *retained = Some(release);
            }
            release
        }))
        .catch_unwind()
        .await;
        match release {
            Ok(result) => result.unwrap_or(LeaseRelease::Unanswered),
            Err(payload) => {
                std::mem::forget(payload);
                tracing::error!(
                    lease = self.lease.as_str(),
                    "environment release panicked; cleanup remains unanswered"
                );
                LeaseRelease::Unanswered
            }
        }
    }
    pub fn accounted(&self) -> Option<EnvironmentFuture<'static, ()>> {
        if self.release_answered() {
            return None;
        }
        self.hold.as_ref().and_then(|hold| hold.accounted())
    }

    pub fn release_answered(&self) -> bool {
        self.release
            .try_lock()
            .is_ok_and(|release| release.is_some())
    }
    pub async fn release_preparation(&self, deadline: Duration) -> bool {
        self.fence.ending();
        let released =
            self.release(LeaseEndCause::Closed, deadline).await != LeaseRelease::Unanswered;
        if released {
            self.fence.close();
        }
        released
    }
    pub fn cleanup(&self) -> Option<LeaseCleanup> {
        *self
            .cleanup
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn model_provider(
        &self,
        provider: Arc<dyn AgentProvider>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        if !self.is_live() {
            return Err(AgentError::Closed);
        }
        let hold = self.hold.as_ref().ok_or_else(|| {
            AgentError::Configuration("model target has no established environment lease".into())
        })?;
        Ok(self.fence.with_inner(hold.model_provider(provider)?))
    }

    pub fn ends(&self) -> Option<EnvironmentFuture<'static, LeaseEndCause>> {
        self.hold.as_ref().and_then(|hold| hold.ends())
    }

    pub fn id(&self) -> &LeaseId {
        &self.lease
    }

    pub fn is_live(&self) -> bool {
        self.fence.is_live()
    }
}

impl LiveLease {
    pub async fn close(
        &self,
        agent: &Agent,
        cause: LeaseEndCause,
        actor: ActionContext,
        cleanup_deadline: Duration,
        end: AgentEnd,
    ) -> Result<CloseOutcome, StopFault> {
        let manager = agent.session();
        let lease = self.lease.clone();
        let ending_actor = actor.clone();
        let _ = self
            .record(manager, move |held| match held.map(Lease::phase) {
                Some(LeasePhase::Live) => vec![LeaseRecord::Ending {
                    lease,
                    cause,
                    actor: Some(ending_actor),
                }],
                _ => Vec::new(),
            })
            .await;
        self.fence.ending();
        let how = match end {
            AgentEnd::Close => Close::Now,
            AgentEnd::Suspend => Close::ForRestart,
        };
        let agent = agent.acting_as(actor.into());
        let close = agent.close(how);
        tokio::pin!(close);
        let within = tokio::select! {
            closed = &mut close => Some(closed),
            () = clock::sleep(cleanup_deadline) => None,
        };
        let mut closed = match within {
            Some(closed) => closed,
            None => {
                self.interrupt(manager).await;
                close.await
            }
        };
        let release_deadline = clock::now() + cleanup_deadline;
        let release = self.release(cause, cleanup_deadline).await;
        if matches!(release, LeaseRelease::Released(_)) && !report_of(&closed).released() {
            let retry = clock::timeout_at(release_deadline, agent.close(how));
            if let Ok(retried) = retry.await {
                if let Err(first) = std::mem::replace(&mut closed, retried) {
                    tracing::warn!(lease = self.lease.as_str(), %first, "an agent's first close failed, and it was closed again");
                }
            }
        }
        let report = report_of(&closed);
        let confirmed = report.released().then_some(CloseOutcome {
            forced: report.forced(),
        });
        let evidence = match release {
            LeaseRelease::ByAgentClose => confirmed.map(|outcome| LeaseCleanup::Confirmed {
                forced: outcome.forced,
            }),
            LeaseRelease::Released(LeaseCleanup::Confirmed { forced }) => {
                Some(LeaseCleanup::Confirmed {
                    forced: forced || confirmed.is_some_and(|outcome| outcome.forced),
                })
            }
            LeaseRelease::Released(LeaseCleanup::NotHeld) => Some(match confirmed {
                Some(outcome) => LeaseCleanup::Confirmed {
                    forced: outcome.forced,
                },
                None => LeaseCleanup::NotHeld,
            }),
            LeaseRelease::Unanswered => None,
        };
        *self
            .cleanup
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            if confirmed.is_some() { evidence } else { None };
        match evidence {
            Some(cleanup) => self.cleaned(manager, cleanup).await,
            None => self.interrupt(manager).await,
        }
        self.fence.close();
        self.record_drops(manager).await;
        let saved = manager.save_retained_lease_records().await;
        if let Err(error) = &saved {
            tracing::error!(lease = self.lease.as_str(), %error, "a close's lease records were not saved");
        }
        let forced = matches!(evidence, Some(LeaseCleanup::Confirmed { forced: true }));
        let outcome = CloseOutcome {
            forced: forced || report_of(&closed).forced(),
        };
        let unanswered = matches!(release, LeaseRelease::Unanswered);
        let causes = [
            closed.err().map(StopCause::Close),
            unanswered.then_some(StopCause::Unreleased),
            saved.err().map(StopCause::LeaseUnsaved),
        ];
        StopFault::check(causes.into_iter().flatten()).map(|()| outcome)
    }

    pub(super) async fn close_opening(
        &self,
        agent: &Agent,
        actor: ActionContext,
        deadline: Duration,
    ) -> Result<(), StopFault> {
        let manager = agent.session();
        let issued = manager
            .record_lease(|current| {
                let held = current.and_then(CurrentLease::held);
                (
                    Vec::new(),
                    held.is_some_and(|lease| lease.id() == self.id()),
                )
            })
            .await
            .map_err(|_| StopCause::Unreleased)?
            .decided;
        if !issued {
            if let Err(error) = agent.acting_as(actor.into()).close(Close::Now).await {
                tracing::error!(lease = self.lease.as_str(), %error, "a failed preparation's close did not finish");
            }
            if agent.state().may_hold_program() || !self.release_preparation(deadline).await {
                return Err(StopCause::Unreleased.into());
            }
            return Ok(());
        }
        self.close(
            agent,
            LeaseEndCause::Closed,
            actor,
            deadline,
            AgentEnd::Close,
        )
        .await?;
        let accounted = manager
            .read_snapshot(|snapshot| {
                snapshot
                    .lease
                    .as_ref()
                    .and_then(CurrentLease::held)
                    .is_some_and(|held| held.id() == self.id() && !needs_accounting(held))
            })
            .await;
        if self.cleanup().is_none() || accounted != Some(true) {
            return Err(StopCause::Unreleased.into());
        }
        Ok(())
    }

    async fn cleaned(&self, manager: &SessionManager, cleanup: LeaseCleanup) {
        let lease = self.lease.clone();
        let _ = self
            .record(manager, move |held| match held.map(Lease::phase) {
                Some(LeasePhase::Ending { .. }) => vec![LeaseRecord::Ended { lease, cleanup }],
                Some(LeasePhase::Interrupted {
                    late_cleanup: None, ..
                }) => vec![LeaseRecord::CleanupReported { lease, cleanup }],
                _ => Vec::new(),
            })
            .await;
    }

    async fn interrupt(&self, manager: &SessionManager) {
        let lease = self.lease.clone();
        let _ = self
            .record(manager, move |held| match held.map(Lease::phase) {
                Some(LeasePhase::Ending { .. }) => vec![LeaseRecord::Interrupted { lease }],
                _ => Vec::new(),
            })
            .await;
    }

    async fn record_drops(&self, manager: &SessionManager) {
        let drops = self.fence.take_drops();
        if !drops.is_empty() {
            let _ = self.record(manager, move |_| drops).await;
        }
    }

    async fn record(
        &self,
        manager: &SessionManager,
        decide: impl FnOnce(Option<&Lease>) -> Vec<LeaseRecord>,
    ) -> Result<(), LeaseRecordError> {
        let lease = &self.lease;
        let commit = manager
            .record_lease(|current| {
                let held = current
                    .and_then(CurrentLease::held)
                    .filter(|held| held.id() == lease);
                (decide(held), ())
            })
            .await;
        let failure = match commit {
            Ok(LeaseCommit { saved: Ok(()), .. }) => return Ok(()),
            Ok(LeaseCommit {
                saved: Err(error), ..
            })
            | Err(error) => error,
        };
        tracing::error!(lease = lease.as_str(), %failure, "a lease record was not saved");
        Err(failure)
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/environment.rs"]
mod tests;

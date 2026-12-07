#![cfg_attr(
    not(any(target_os = "macos", target_os = "linux")),
    allow(
        dead_code,
        reason = "native gateway lifecycle state is exercised only by the macOS adapter"
    )
)]

use super::host_ownership::DesktopHostOwnership;
#[cfg(any(target_os = "macos", test))]
use super::RuntimeCopyProgress;
#[cfg(test)]
use super::SystemMonotonicClock;
#[cfg(any(target_os = "macos", test))]
use super::{DeferredStageLaunch, DeferredStageReporter, StageMessage};
use super::{DesktopHostClaim, DesktopHostLease};
use super::{
    GatewayError, GatewayHost, GatewayPhysicalResult, GatewayReconciliationAttempt,
    GatewayReconciliationAudit, GatewayReconciliationEffect, GatewayReconciliationEffectTiming,
    GatewayReconciliationIds, GatewayReconciliationIntent, GatewayReconciliationIntentDelivery,
    GatewayReconciliationJournalSession, GatewayReconciliationOutcome,
    GatewayReconciliationOutcomeError, GatewayReconciliationProgress, GatewayReconciliationRequest,
    GatewayStartup, GatewayStartupEvents, GatewayStartupPhase, GatewayStopRequest,
    GatewayStopSession, LoginShellPath, MonotonicClock, ReconciledGateway,
    ReconciliationHistoryFact, StartupStep,
};
use crate::gateway::domain::value_objects::{
    AuditDeliveryReceipt, BundledSurface, LifecycleCommandResult, LifecycleEffect,
    LifecycleEffectPredicate, LifecycleFailedPhase, LifecycleObservation,
    LifecycleObservationSource, LifecyclePhysicalOutcome, LifecyclePlanStep, ReconciliationCause,
    ReconciliationCleanupDecision, ReconciliationCorrelation, ReconciliationEvidence,
    ReconciliationIncarnation, ReconciliationInitiator, SearchPath,
};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{mpsc, Arc, Condvar, Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};

/// How often [`Gateway::settled_startup`] reads the startup again: one lock
/// of the lifecycle, so a waiting reader sees `Ready` within this.
const STARTUP_POLL: Duration = Duration::from_millis(50);

struct Lifecycle {
    startup: GatewayStartup,
    retained_gateway: Option<ReconciledGateway>,
    ready_gateway: Option<ReconciledGateway>,
    running: Option<Arc<AttemptReceipt>>,
}

struct AttemptReceipt {
    request: GatewayReconciliationAttempt,
    state: Mutex<AttemptState>,
    settled: Condvar,
    journal: Mutex<JournalState>,
    journal_ready: Condvar,
}

#[derive(Clone)]
enum JournalState {
    Pending,
    Ready(Arc<dyn GatewayReconciliationJournalSession>),
    Failed(GatewayError),
}

struct AttemptState {
    settlement: Option<AttemptSettlement>,
    /// Set once the gateway is ready and a deferred publication may still be
    /// running. Surface waiters return here. The receipt stays unsettled until
    /// that publication's real completion is journaled.
    surface_ready: bool,
    waiters: usize,
}

#[cfg(test)]
#[derive(Default)]
struct OwnerLaunchGate {
    state: Mutex<OwnerLaunchGateState>,
    changed: Condvar,
}

#[cfg(test)]
#[derive(Default)]
struct OwnerLaunchGateState {
    armed: bool,
    arrived: bool,
}

#[cfg(test)]
impl OwnerLaunchGate {
    fn arm(&self) {
        let mut state = self.state.lock().expect("owner launch gate");
        state.armed = true;
        state.arrived = false;
    }

    fn pause_if_armed(&self) {
        let mut state = self.state.lock().expect("owner launch gate");
        if !state.armed {
            return;
        }
        state.arrived = true;
        self.changed.notify_all();
        while state.armed {
            state = self.changed.wait(state).expect("owner launch gate");
        }
    }

    fn wait_until_arrived(&self) -> bool {
        self.changed
            .wait_timeout_while(
                self.state.lock().expect("owner launch gate"),
                Duration::from_secs(2),
                |state| !state.arrived,
            )
            .map(|(state, timeout)| state.arrived && !timeout.timed_out())
            .unwrap_or(false)
    }

    fn release(&self) {
        let mut state = self.state.lock().expect("owner launch gate");
        state.armed = false;
        self.changed.notify_all();
    }
}

#[derive(Clone)]
struct AttemptSettlement {
    physical: Result<ReconciledGateway, GatewayError>,
    reported: Result<(), GatewayError>,
}

impl AttemptReceipt {
    fn pending(request: GatewayReconciliationAttempt) -> Self {
        Self {
            request,
            state: Mutex::new(AttemptState {
                settlement: None,
                surface_ready: false,
                waiters: 0,
            }),
            settled: Condvar::new(),
            journal: Mutex::new(JournalState::Pending),
            journal_ready: Condvar::new(),
        }
    }

    fn publish_journal(
        &self,
        journal: Result<Arc<dyn GatewayReconciliationJournalSession>, GatewayError>,
    ) -> Result<(), GatewayError> {
        let mut state = self.journal.lock().map_err(|_| state_unavailable())?;
        *state = match journal {
            Ok(journal) => JournalState::Ready(journal),
            Err(error) => JournalState::Failed(error),
        };
        self.journal_ready.notify_all();
        Ok(())
    }

    fn wait_journal(&self) -> Result<Arc<dyn GatewayReconciliationJournalSession>, GatewayError> {
        let state = self
            .journal_ready
            .wait_while(
                self.journal.lock().map_err(|_| state_unavailable())?,
                |state| matches!(state, JournalState::Pending),
            )
            .map_err(|_| state_unavailable())?;
        match &*state {
            JournalState::Ready(journal) => Ok(journal.clone()),
            JournalState::Failed(error) => Err(error.clone()),
            JournalState::Pending => Err(state_unavailable()),
        }
    }

    fn wait(&self) -> Result<(), GatewayError> {
        let mut state = self.state.lock().map_err(|_| state_unavailable())?;
        state.waiters += 1;
        self.settled.notify_all();
        loop {
            if let Some(settlement) = &state.settlement {
                return settlement.reported.clone();
            }
            // A deferred publication keeps this receipt until the copy is
            // journaled. Endpoint and credential reads return at Ready.
            if state.surface_ready {
                return Ok(());
            }
            state = self.settled.wait(state).map_err(|_| state_unavailable())?;
        }
    }

    fn release_surface(&self) -> Result<(), GatewayError> {
        let mut state = self.state.lock().map_err(|_| state_unavailable())?;
        state.surface_ready = true;
        self.settled.notify_all();
        Ok(())
    }

    /// The attempt has published Ready and is still finishing deferred work.
    ///
    /// Quit reads this instead of waiting for settlement. A later attempt that
    /// is only starting has not released the surface, so it still waits.
    fn surface_released(&self) -> bool {
        self.state
            .lock()
            .map(|state| state.surface_ready)
            .unwrap_or(false)
    }

    fn wait_physical_until(
        &self,
        deadline: Instant,
        clock: &dyn MonotonicClock,
    ) -> Result<ReconciledGateway, GatewayError> {
        let state = self.state.lock().map_err(|_| state_unavailable())?;
        let Some(remaining) = deadline.checked_duration_since(clock.now()) else {
            return Err(GatewayError::Stop(
                "Gateway stop deadline passed while reconciliation was active".into(),
            ));
        };
        let (state, timeout) = self
            .settled
            .wait_timeout_while(state, remaining, |state| state.settlement.is_none())
            .map_err(|_| state_unavailable())?;
        if timeout.timed_out() {
            return Err(GatewayError::Stop(
                "Gateway stop deadline passed while reconciliation was active".into(),
            ));
        }
        state
            .settlement
            .as_ref()
            .ok_or_else(state_unavailable)?
            .physical
            .clone()
    }

    fn settle(&self, result: AttemptSettlement) -> Result<(), GatewayError> {
        self.state
            .lock()
            .map_err(|_| state_unavailable())?
            .settlement = Some(result);
        self.settled.notify_all();
        Ok(())
    }

    #[cfg(test)]
    fn wait_for_waiters(&self, expected: usize) -> bool {
        self.settled
            .wait_timeout_while(
                self.state.lock().expect("attempt state"),
                Duration::from_secs(2),
                |state| state.waiters < expected,
            )
            .map(|(state, timeout)| state.waiters >= expected && !timeout.timed_out())
            .unwrap_or(false)
    }
}

struct StartupProgress {
    #[cfg_attr(
        all(not(any(target_os = "macos", target_os = "linux")), not(test)),
        expect(
            dead_code,
            reason = "native reconciliation is supported only on macOS and Linux"
        )
    )]
    lifecycle: Arc<Mutex<Lifecycle>>,
    #[cfg_attr(
        all(not(any(target_os = "macos", target_os = "linux")), not(test)),
        expect(
            dead_code,
            reason = "native reconciliation is supported only on macOS and Linux"
        )
    )]
    attempt: Arc<AttemptReceipt>,
    // Read on every platform. The deferred copy forwards sync progress
    // through this port while the gateway is already ready.
    events: Arc<dyn GatewayStartupEvents>,
    // Read on every platform: quit yields this session's writer gate while a
    // deferred copy runs.
    journal: Arc<dyn GatewayReconciliationJournalSession>,
    state: Arc<Mutex<ProgressState>>,
    deferred_stage: Mutex<Option<DeferredStageWait>>,
}

struct DeferredStageWait {
    plan_id: String,
    step_id: String,
    fingerprint: String,
    #[cfg(any(target_os = "macos", test))]
    launch: DeferredStageLaunch,
}

impl DeferredStageWait {
    /// The publication result. The copy starts here, after the plan was accepted.
    ///
    /// Sync progress is forwarded while this waits. It does not write startup.
    fn publication_result(&mut self, events: &dyn GatewayStartupEvents) -> Result<(), String> {
        #[cfg(any(target_os = "macos", test))]
        {
            let (reporter, incoming) = DeferredStageReporter::pair();
            self.launch.start(reporter);
            loop {
                match incoming.recv() {
                    Ok(StageMessage::Progress(progress)) => events.runtime_copy(&progress),
                    Ok(StageMessage::Finished(result)) => return result,
                    Err(_) => {
                        return Err("deferred runtime publication ended without a result".into())
                    }
                }
            }
        }
        #[cfg(not(any(target_os = "macos", test)))]
        {
            let _ = events;
            Err("deferred runtime publication is unavailable".into())
        }
    }
}

struct StartupRestore {
    startup: GatewayStartup,
    ready_gateway: Option<ReconciledGateway>,
}

#[derive(Clone)]
enum IntentAdmission {
    Vacant,
    Reserved(GatewayReconciliationIntent),
    Acknowledged(GatewayReconciliationIntent),
    Failed {
        intent: GatewayReconciliationIntent,
        error: GatewayError,
    },
}

#[derive(Clone)]
struct ProgressState {
    admission: IntentAdmission,
    history: Vec<ReconciliationHistoryFact>,
    effect_timing: GatewayReconciliationEffectTiming,
    observation_version: u64,
    latest_observation: Option<LifecycleObservation>,
    pending_observation: Option<(LifecycleObservationSource, LifecycleObservation)>,
    failed_phase: Option<LifecycleFailedPhase>,
    /// The step the adapter last reported, shown whenever this attempt's
    /// projection is starting.
    step: StartupStep,
}

impl GatewayReconciliationProgress for StartupProgress {
    fn step_started(&self, step: StartupStep) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        state.step = step;
        drop(state);
        let starting = self.lifecycle.lock().ok().and_then(|mut current| {
            let owns_current = current
                .running
                .as_ref()
                .is_some_and(|attempt| Arc::ptr_eq(attempt, &self.attempt));
            match current.startup.phase() {
                GatewayStartupPhase::Starting(shown) if owns_current && *shown != step => {
                    current.startup = current.startup.next(GatewayStartupPhase::Starting(step));
                    Some(current.startup.clone())
                }
                _ => None,
            }
        });
        if let Some(starting) = &starting {
            publish(&self.events, starting);
        }
    }

    fn readiness_invalidated(&self) {
        let step = self
            .state
            .lock()
            .map(|state| state.step)
            .unwrap_or(StartupStep::Preparing);
        let starting = self.lifecycle.lock().ok().and_then(|mut current| {
            let owns_current = current
                .running
                .as_ref()
                .is_some_and(|attempt| Arc::ptr_eq(attempt, &self.attempt));
            if !owns_current || !matches!(current.startup.phase(), GatewayStartupPhase::Ready) {
                return None;
            }
            current.startup = current.startup.next(GatewayStartupPhase::Starting(step));
            Some(current.startup.clone())
        });
        if let Some(starting) = &starting {
            publish(&self.events, starting);
        }
    }

    fn intent_admitted(&self, intent: GatewayReconciliationIntent) -> Result<(), GatewayError> {
        if intent.attempt() != &self.attempt.request {
            return Err(GatewayError::Registration(
                "gateway host admitted intent for a different attempt".into(),
            ));
        }
        {
            let mut state = self.state.lock().map_err(|_| state_unavailable())?;
            if !matches!(&state.admission, IntentAdmission::Vacant) {
                return Err(GatewayError::Registration(
                    "gateway host admitted more than one intent for an attempt".into(),
                ));
            }
            state.admission = IntentAdmission::Reserved(intent.clone());
        }
        let delivery = match catch_unwind(AssertUnwindSafe(|| {
            retry_delivery(|| self.journal.intent(&intent))
        })) {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(GatewayError::Audit {
                audit: error.to_string(),
                physical: None,
            }),
            Err(_) => Err(GatewayError::Audit {
                audit: "gateway reconciliation audit adapter panicked".into(),
                physical: None,
            }),
        };
        let mut state = self.state.lock().map_err(|_| state_unavailable())?;
        state.admission = match &delivery {
            Ok(()) => IntentAdmission::Acknowledged(intent),
            Err(error) => IntentAdmission::Failed {
                intent,
                error: error.clone(),
            },
        };
        delivery
    }

    fn history_observed(&self, fact: ReconciliationHistoryFact) {
        if let Ok(mut state) = self.state.lock() {
            if matches!(
                state.effect_timing,
                GatewayReconciliationEffectTiming::NoEffectsObserved
            ) {
                state.effect_timing = match &state.admission {
                    IntentAdmission::Vacant => {
                        GatewayReconciliationEffectTiming::BeforeIntentReservation
                    }
                    IntentAdmission::Reserved(_) | IntentAdmission::Failed { .. } => {
                        GatewayReconciliationEffectTiming::BeforeIntentAcknowledgement
                    }
                    IntentAdmission::Acknowledged(_) => {
                        GatewayReconciliationEffectTiming::AfterIntentAcknowledgement
                    }
                };
            }
            state.history.push(fact);
        }
    }

    fn effect_planned(
        &self,
        plan_id: &str,
        primary: &LifecyclePlanStep,
        cleanup: &[LifecyclePlanStep],
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        let (before, target) = {
            let state = self.state.lock().map_err(|_| state_unavailable())?;
            let intent = match &state.admission {
                IntentAdmission::Acknowledged(intent) => intent,
                _ => {
                    return Err(GatewayError::Registration(
                        "Gateway effect was planned before intent acknowledgement".into(),
                    ))
                }
            };
            let before = match &state.latest_observation {
                Some(observation) => observation.incarnation().cloned(),
                None => intent.before().cloned(),
            };
            (before, intent.target().clone())
        };
        let result = retry_delivery(|| {
            self.journal
                .effect_plan(plan_id, before.as_ref(), &target, primary, cleanup)
        });
        if result.is_err() {
            self.state
                .lock()
                .map_err(|_| state_unavailable())?
                .failed_phase = Some(LifecycleFailedPhase::Planning);
        }
        result
    }

    fn effect_completed(
        &self,
        plan_id: &str,
        step_id: &str,
        result: &LifecycleCommandResult,
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        let delivery = retry_delivery(|| self.journal.effect_completion(plan_id, step_id, result));
        if delivery.is_err() {
            self.state
                .lock()
                .map_err(|_| state_unavailable())?
                .failed_phase = Some(LifecycleFailedPhase::NativeCompletionDelivery);
        }
        delivery
    }

    fn native_attempt_recorded(
        &self,
        plan_id: &str,
        step_id: &str,
        attempt: &crate::gateway::domain::value_objects::SystemdJobAttempt,
    ) -> Result<AuditDeliveryReceipt, GatewayError> {
        let delivery = retry_delivery(|| self.journal.native_attempt(plan_id, step_id, attempt));
        if delivery.is_err() {
            self.state
                .lock()
                .map_err(|_| state_unavailable())?
                .failed_phase = Some(LifecycleFailedPhase::NativeCompletionDelivery);
        }
        delivery
    }

    fn physical_observed(
        &self,
        source: &LifecycleObservationSource,
        incarnation: Option<ReconciliationIncarnation>,
        target_artifact_present: bool,
    ) -> Result<LifecycleObservation, GatewayError> {
        let observation = {
            let mut state = self.state.lock().map_err(|_| state_unavailable())?;
            if state.pending_observation.is_some() {
                return Err(GatewayError::Registration(
                    "A gateway lifecycle observation still awaits exact acknowledgement".into(),
                ));
            }
            state.observation_version = state.observation_version.saturating_add(1);
            let observation = LifecycleObservation::new(
                state.observation_version,
                incarnation,
                target_artifact_present,
            );
            state.pending_observation = Some((source.clone(), observation.clone()));
            observation
        };
        if let Err(error) = retry_delivery(|| self.journal.observation(source, &observation)) {
            self.state
                .lock()
                .map_err(|_| state_unavailable())?
                .failed_phase = Some(LifecycleFailedPhase::Observation);
            return Err(error);
        }
        let mut state = self.state.lock().map_err(|_| state_unavailable())?;
        state.pending_observation = None;
        state.latest_observation = Some(observation.clone());
        Ok(observation)
    }

    fn systemd_observed(
        &self,
        source: &LifecycleObservationSource,
        incarnation: ReconciliationIncarnation,
        target_artifact_present: bool,
        native: crate::gateway::domain::value_objects::SystemdRuntimeObservation,
    ) -> Result<LifecycleObservation, GatewayError> {
        let observation = {
            let mut state = self.state.lock().map_err(|_| state_unavailable())?;
            if state.pending_observation.is_some() {
                return Err(GatewayError::Registration(
                    "A gateway lifecycle observation still awaits exact acknowledgement".into(),
                ));
            }
            state.observation_version = state.observation_version.saturating_add(1);
            let observation = LifecycleObservation::with_systemd(
                state.observation_version,
                incarnation,
                target_artifact_present,
                native,
            )
            .map_err(|error| GatewayError::Registration(error.to_string()))?;
            state.pending_observation = Some((source.clone(), observation.clone()));
            observation
        };
        if let Err(error) = retry_delivery(|| self.journal.observation(source, &observation)) {
            self.state
                .lock()
                .map_err(|_| state_unavailable())?
                .failed_phase = Some(LifecycleFailedPhase::Observation);
            return Err(error);
        }
        let mut state = self.state.lock().map_err(|_| state_unavailable())?;
        state.pending_observation = None;
        state.latest_observation = Some(observation.clone());
        Ok(observation)
    }

    fn systemd_state_observed(
        &self,
        source: &LifecycleObservationSource,
        target_artifact_present: bool,
        systemd_state: crate::gateway::domain::value_objects::SystemdUnitState,
    ) -> Result<LifecycleObservation, GatewayError> {
        let observation = {
            let mut state = self.state.lock().map_err(|_| state_unavailable())?;
            if state.pending_observation.is_some() {
                return Err(GatewayError::Registration(
                    "A gateway lifecycle observation still awaits exact acknowledgement".into(),
                ));
            }
            state.observation_version = state.observation_version.saturating_add(1);
            let observation = LifecycleObservation::with_systemd_state(
                state.observation_version,
                target_artifact_present,
                systemd_state,
            )
            .map_err(|error| GatewayError::Registration(error.to_string()))?;
            state.pending_observation = Some((source.clone(), observation.clone()));
            observation
        };
        if let Err(error) = retry_delivery(|| self.journal.observation(source, &observation)) {
            self.state
                .lock()
                .map_err(|_| state_unavailable())?
                .failed_phase = Some(LifecycleFailedPhase::Observation);
            return Err(error);
        }
        let mut state = self.state.lock().map_err(|_| state_unavailable())?;
        state.pending_observation = None;
        state.latest_observation = Some(observation.clone());
        Ok(observation)
    }

    #[cfg(any(target_os = "macos", test))]
    fn begin_deferred_stage(
        &self,
        fingerprint: &str,
        launch: DeferredStageLaunch,
    ) -> Result<(), GatewayError> {
        // The plan is written later, after this attempt's other effects. A
        // plan recorded here would stay pending and block every later effect.
        // `launch` stays uncalled until that plan is accepted.
        *self
            .deferred_stage
            .lock()
            .map_err(|_| state_unavailable())? = Some(DeferredStageWait {
            plan_id: "stage-runtime".into(),
            step_id: "primary".into(),
            fingerprint: fingerprint.to_owned(),
            launch,
        });
        Ok(())
    }
}

impl StartupProgress {
    fn take_deferred_stage(&self) -> Option<DeferredStageWait> {
        self.deferred_stage.lock().ok()?.take()
    }
}

fn publish_ready_while_stage_finishes(
    executor: &ReconciliationExecutor,
    receipt: &Arc<AttemptReceipt>,
    gateway: &ReconciledGateway,
) -> Option<StartupRestore> {
    let Ok(mut current) = executor.lifecycle.lock() else {
        return None;
    };
    let owns = current
        .running
        .as_ref()
        .is_some_and(|running| Arc::ptr_eq(running, receipt));
    if !owns {
        return None;
    }
    let previous = StartupRestore {
        startup: current.startup.clone(),
        ready_gateway: current.ready_gateway.clone(),
    };
    current.ready_gateway = Some(gateway.clone());
    current.startup = current.startup.next(GatewayStartupPhase::Ready);
    let startup = current.startup.clone();
    // Same critical section as Ready, so quit cannot observe the phase
    // without the surface flag that lets it skip this receipt.
    let _ = receipt.release_surface();
    drop(current);
    publish(&executor.startup_events, &startup);
    Some(previous)
}

fn restore_startup(executor: &ReconciliationExecutor, previous: StartupRestore) {
    if let Ok(mut current) = executor.lifecycle.lock() {
        // Ready may already have been published at `current`'s revision. The
        // restored phase keeps that revision so the Failed publish that follows
        // is strictly newer. This snapshot is not published.
        let revision = current.startup.revision().max(previous.startup.revision());
        current.startup = previous.startup.at_revision(revision);
        current.ready_gateway = previous.ready_gateway;
    }
}

fn plan_deferred_stage(
    progress: &StartupProgress,
    deferred: &DeferredStageWait,
    physical: &Result<ReconciledGateway, GatewayError>,
) -> Result<(), GatewayError> {
    let step = LifecyclePlanStep::new(
        deferred.step_id.clone(),
        LifecycleEffect::StageRuntime {
            fingerprint: deferred.fingerprint.clone(),
        },
        LifecycleEffectPredicate::Always,
    )
    .map_err(|error| audit_around(GatewayError::Registration(error.to_string()), physical))?;
    // No cleanup. An interrupted plan is settled without replay; a prune
    // owed here could remove the directory the staging thread still holds.
    progress
        .effect_planned(&deferred.plan_id, &step, &[])
        .map_err(|error| audit_around(error, physical))?;
    Ok(())
}

fn complete_deferred_stage(
    progress: &StartupProgress,
    host: &dyn GatewayHost,
    deferred: &DeferredStageWait,
    physical: &Result<ReconciledGateway, GatewayError>,
    stage_result: Result<(), String>,
) -> Result<(), GatewayError> {
    let completion = match &stage_result {
        Ok(()) => LifecycleCommandResult::Accepted,
        Err(error) => LifecycleCommandResult::Failed(error.clone()),
    };
    if let Err(error) = progress.effect_completed(&deferred.plan_id, &deferred.step_id, &completion)
    {
        return Err(audit_around(error, physical));
    }
    let incarnation = match physical {
        Ok(gateway) => Some(
            gateway
                .audit_identity()
                .map_err(|error| audit_around(error, physical))?,
        ),
        Err(_) => None,
    };
    let present = host
        .published_runtime_is_present(&deferred.fingerprint)
        .map_err(|error| audit_around(error, physical))?;
    progress
        .physical_observed(
            &LifecycleObservationSource::Effect {
                plan_id: deferred.plan_id.clone(),
                step_id: deferred.step_id.clone(),
            },
            incarnation,
            present,
        )
        .map_err(|error| audit_around(error, physical))?;
    Ok(())
}

fn audit_around(
    error: GatewayError,
    physical: &Result<ReconciledGateway, GatewayError>,
) -> GatewayError {
    let physical = match physical {
        Ok(_) => GatewayPhysicalResult::Succeeded,
        Err(error) => GatewayPhysicalResult::Failed(Box::new(error.clone())),
    };
    GatewayError::Audit {
        audit: error.to_string(),
        physical: Some(physical),
    }
}

fn retry_delivery<T, E>(mut deliver: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    match deliver() {
        Ok(receipt) => Ok(receipt),
        Err(_) => deliver(),
    }
}

fn retry_outcome_delivery(
    mut deliver: impl FnMut() -> Result<(), GatewayReconciliationOutcomeError>,
) -> Result<(), GatewayReconciliationOutcomeError> {
    match deliver() {
        Err(error @ GatewayReconciliationOutcomeError::Rejected(_)) => Err(error),
        Ok(()) => Ok(()),
        Err(GatewayReconciliationOutcomeError::Delivery(_)) => deliver(),
    }
}

fn deliver_before_stop_effect<T>(
    deliver: impl FnMut() -> Result<T, GatewayError>,
) -> Result<T, GatewayError> {
    match catch_unwind(AssertUnwindSafe(|| retry_delivery(deliver))) {
        Ok(Ok(receipt)) => Ok(receipt),
        Ok(Err(error)) => Err(GatewayError::Audit {
            audit: error.to_string(),
            physical: None,
        }),
        Err(_) => Err(GatewayError::Audit {
            audit: "gateway stop audit adapter panicked".into(),
            physical: None,
        }),
    }
}

enum StopOutcomeAttemptFailure {
    Returned(GatewayError),
    Panicked,
}

impl StopOutcomeAttemptFailure {
    fn description(&self) -> String {
        match self {
            Self::Returned(error) => error.to_string(),
            Self::Panicked => "gateway stop outcome audit adapter panicked".into(),
        }
    }
}

enum StopOutcomeRetryFailure {
    Denied(GatewayError),
    Attempt(StopOutcomeAttemptFailure),
}

struct StopOutcomeDeliveryFailure {
    first: StopOutcomeAttemptFailure,
    retry: StopOutcomeRetryFailure,
    physical: GatewayPhysicalResult,
}

impl StopOutcomeDeliveryFailure {
    fn into_gateway_error(self) -> GatewayError {
        let retry = match self.retry {
            StopOutcomeRetryFailure::Denied(error) => {
                format!("exact retry was denied: {error}")
            }
            StopOutcomeRetryFailure::Attempt(error) => {
                format!("exact retry failed: {}", error.description())
            }
        };
        GatewayError::Audit {
            audit: format!(
                "gateway stop outcome delivery failed: first attempt failed: {}; {retry}",
                self.first.description()
            ),
            physical: Some(self.physical),
        }
    }
}

fn invoke_stop_outcome(
    deliver: &mut impl FnMut() -> Result<AuditDeliveryReceipt, GatewayError>,
) -> Result<AuditDeliveryReceipt, StopOutcomeAttemptFailure> {
    match catch_unwind(AssertUnwindSafe(deliver)) {
        Ok(Ok(receipt)) => Ok(receipt),
        Ok(Err(error)) => Err(StopOutcomeAttemptFailure::Returned(error)),
        Err(_) => Err(StopOutcomeAttemptFailure::Panicked),
    }
}

fn deliver_stop_outcome(
    session: &GatewayStopSession,
    physical: GatewayPhysicalResult,
    mut deliver: impl FnMut() -> Result<AuditDeliveryReceipt, GatewayError>,
) -> Result<AuditDeliveryReceipt, GatewayError> {
    if let Err(authority) = session.begin_outcome_delivery() {
        return Err(match physical {
            GatewayPhysicalResult::Succeeded => authority,
            GatewayPhysicalResult::Failed(error) => *error,
        });
    }
    match invoke_stop_outcome(&mut deliver) {
        Ok(receipt) => Ok(receipt),
        Err(first) => {
            let retry = match session.begin_outcome_delivery() {
                Ok(()) => match invoke_stop_outcome(&mut deliver) {
                    Ok(receipt) => return Ok(receipt),
                    Err(error) => StopOutcomeRetryFailure::Attempt(error),
                },
                Err(error) => StopOutcomeRetryFailure::Denied(error),
            };
            Err(StopOutcomeDeliveryFailure {
                first,
                retry,
                physical,
            }
            .into_gateway_error())
        }
    }
}

pub struct Gateway {
    host_ownership: Arc<DesktopHostOwnership>,
    host: Arc<dyn GatewayHost>,
    login_shell: Arc<dyn LoginShellPath>,
    startup_events: Arc<dyn GatewayStartupEvents>,
    reconciliation_ids: Arc<dyn GatewayReconciliationIds>,
    reconciliation_audit: Arc<dyn GatewayReconciliationAudit>,
    clock: Arc<dyn MonotonicClock>,
    /// The agent's search path, resolved at most once for the life of this
    /// host process — the outcome, so a shell that could not be read is
    /// remembered as such rather than asked again.
    ///
    /// `wait_ready` runs on every webview load, not once per launch, and both
    /// consequences of resolving there matter. A login shell would be spawned,
    /// with its whole deadline available to it, in front of every panel. Worse,
    /// a profile edited while Nessa is open would resolve differently on the
    /// next load, and a service definition that differs is one that retires the
    /// running gateway and stops its agents — mid-session, with nobody having
    /// asked. The path is fixed when it is first needed; a change to it takes
    /// effect on the next launch of the app, which is when the re-registration
    /// it causes is something the user is expecting.
    agent_path: Arc<OnceLock<Option<SearchPath>>>,
    runtime: PathBuf,
    stage: String,
    lifecycle: Arc<Mutex<Lifecycle>>,
    #[cfg(test)]
    owner_launch_gate: Arc<OwnerLaunchGate>,
}

pub struct GatewayRuntimeDependencies {
    host: Arc<dyn GatewayHost>,
    login_shell: Arc<dyn LoginShellPath>,
    startup_events: Arc<dyn GatewayStartupEvents>,
    reconciliation_ids: Arc<dyn GatewayReconciliationIds>,
    reconciliation_audit: Arc<dyn GatewayReconciliationAudit>,
    clock: Arc<dyn MonotonicClock>,
}

impl GatewayRuntimeDependencies {
    pub fn new(
        host: Arc<dyn GatewayHost>,
        login_shell: Arc<dyn LoginShellPath>,
        startup_events: Arc<dyn GatewayStartupEvents>,
        reconciliation_ids: Arc<dyn GatewayReconciliationIds>,
        reconciliation_audit: Arc<dyn GatewayReconciliationAudit>,
        clock: Arc<dyn MonotonicClock>,
    ) -> Self {
        Self {
            host,
            login_shell,
            startup_events,
            reconciliation_ids,
            reconciliation_audit,
            clock,
        }
    }
}

#[derive(Clone)]
struct ReconciliationExecutor {
    host_ownership: Arc<DesktopHostOwnership>,
    clock: Arc<dyn MonotonicClock>,
    host: Arc<dyn GatewayHost>,
    login_shell: Arc<dyn LoginShellPath>,
    startup_events: Arc<dyn GatewayStartupEvents>,
    reconciliation_audit: Arc<dyn GatewayReconciliationAudit>,
    agent_path: Arc<OnceLock<Option<SearchPath>>>,
    runtime: PathBuf,
    stage: String,
    lifecycle: Arc<Mutex<Lifecycle>>,
    #[cfg(test)]
    owner_launch_gate: Arc<OwnerLaunchGate>,
}

struct AdmittedReceipt {
    receipt: Arc<AttemptReceipt>,
    start_owner: bool,
    starting: Option<GatewayStartup>,
    joined: Option<GatewayReconciliationRequest>,
}
impl Gateway {
    #[cfg(test)]
    pub fn bootstrap(
        host: Arc<dyn GatewayHost>,
        login_shell: Arc<dyn LoginShellPath>,
        startup_events: Arc<dyn GatewayStartupEvents>,
        reconciliation_ids: Arc<dyn GatewayReconciliationIds>,
        reconciliation_audit: Arc<dyn GatewayReconciliationAudit>,
        runtime: PathBuf,
        stage: String,
    ) -> Self {
        Self::bootstrap_with_dependencies(
            GatewayRuntimeDependencies::new(
                host,
                login_shell,
                startup_events,
                reconciliation_ids,
                reconciliation_audit,
                Arc::new(SystemMonotonicClock),
            ),
            runtime,
            stage,
        )
    }

    pub fn bootstrap_with_dependencies(
        dependencies: GatewayRuntimeDependencies,
        runtime: PathBuf,
        stage: String,
    ) -> Self {
        let GatewayRuntimeDependencies {
            host,
            login_shell,
            startup_events,
            reconciliation_ids,
            reconciliation_audit,
            clock,
        } = dependencies;
        Self {
            host_ownership: Arc::new(DesktopHostOwnership::default()),
            host,
            login_shell,
            startup_events,
            reconciliation_ids,
            reconciliation_audit,
            clock,
            agent_path: Arc::new(OnceLock::new()),
            runtime,
            stage,
            lifecycle: Arc::new(Mutex::new(Lifecycle {
                startup: GatewayStartup::starting(),
                retained_gateway: None,
                ready_gateway: None,
                running: None,
            })),
            #[cfg(test)]
            owner_launch_gate: Arc::new(OwnerLaunchGate::default()),
        }
    }

    /// The latest host-owned startup projection.
    pub fn startup(&self) -> Result<GatewayStartup, GatewayError> {
        self.lifecycle
            .lock()
            .map(|lifecycle| lifecycle.startup.clone())
            .map_err(|_| GatewayError::Registration("gateway startup state is unavailable".into()))
    }

    /// The startup once it is no longer running, or as it stands when `wait`
    /// has passed on this gateway's clock while it still runs. Only reads:
    /// it starts, joins and reconciles nothing (the desktop window's read,
    /// `GatewayReader`).
    pub async fn settled_startup(&self, wait: Duration) -> Result<GatewayStartup, GatewayError> {
        let deadline = self.clock.now() + wait;
        loop {
            let startup = self.startup()?;
            if !matches!(startup.phase(), GatewayStartupPhase::Starting(_)) {
                return Ok(startup);
            }
            let remaining = deadline.saturating_duration_since(self.clock.now());
            if remaining.is_zero() {
                return Ok(startup);
            }
            self.clock.pause(remaining.min(STARTUP_POLL)).await;
        }
    }

    /// The latest private-runtime copy report, if the event adapter kept one.
    ///
    /// This is not startup. A window that subscribes after the report was
    /// emitted reads this. `None` means the host has not reported.
    #[cfg(any(target_os = "macos", test))]
    pub fn runtime_copy(&self) -> Option<RuntimeCopyProgress> {
        self.startup_events.latest_runtime_copy()
    }

    pub async fn start(&self) -> Result<(), GatewayError> {
        self.reconcile(evidence(
            ReconciliationCause::Startup,
            ReconciliationInitiator::DesktopHost,
        )?)
        .await
    }

    pub async fn wait_ready(&self, surface: BundledSurface) -> Result<(), GatewayError> {
        self.reconcile(evidence(
            ReconciliationCause::CredentialLoad,
            ReconciliationInitiator::BundledSurface(surface),
        )?)
        .await
    }

    /// Explicitly retries a failed startup. A retry that arrives while another
    /// reconciliation is running joins that work and never starts a second one.
    pub async fn retry(&self, surface: BundledSurface) -> Result<(), GatewayError> {
        self.reconcile(evidence(
            ReconciliationCause::ExplicitRetry,
            ReconciliationInitiator::BundledSurface(surface),
        )?)
        .await
    }

    async fn reconcile(&self, evidence: ReconciliationEvidence) -> Result<(), GatewayError> {
        let request_correlation = match allocate_id(self.reconciliation_ids.as_ref()) {
            Ok(correlation) => correlation,
            Err(error) => {
                admission_failed(&self.lifecycle, &self.startup_events, &error);
                return Err(error);
            }
        };
        let request = GatewayReconciliationRequest::new(request_correlation, evidence);
        let attempt_correlation = match allocate_id(self.reconciliation_ids.as_ref()) {
            Ok(correlation) => correlation,
            Err(error) => {
                admission_failed(&self.lifecycle, &self.startup_events, &error);
                return Err(error);
            }
        };
        let attempt = match GatewayReconciliationAttempt::new(attempt_correlation, request) {
            Ok(attempt) => attempt,
            Err(error) => {
                admission_failed(&self.lifecycle, &self.startup_events, &error);
                return Err(error);
            }
        };
        let receipt = Arc::new(AttemptReceipt::pending(attempt));
        let lifecycle = self.lifecycle.clone();
        let startup_events = self.startup_events.clone();
        let executor = ReconciliationExecutor {
            host_ownership: self.host_ownership.clone(),
            clock: self.clock.clone(),
            host: self.host.clone(),
            login_shell: self.login_shell.clone(),
            startup_events: self.startup_events.clone(),
            reconciliation_audit: self.reconciliation_audit.clone(),
            agent_path: self.agent_path.clone(),
            runtime: self.runtime.clone(),
            stage: self.stage.clone(),
            lifecycle: self.lifecycle.clone(),
            #[cfg(test)]
            owner_launch_gate: self.owner_launch_gate.clone(),
        };
        let admitted = tauri::async_runtime::spawn_blocking(move || {
            let admitted = admit_request(&lifecycle, receipt)?;
            if admitted.start_owner {
                #[cfg(test)]
                executor.owner_launch_gate.pause_if_armed();
                let owner = admitted.receipt.clone();
                let _owner =
                    tauri::async_runtime::spawn_blocking(move || execute_chain(&executor, owner));
            }
            if let Some(starting) = &admitted.starting {
                publish(&startup_events, starting);
            }
            if let Some(joined) = &admitted.joined {
                audit_attached(&admitted.receipt, joined)?;
            }
            Ok::<_, GatewayError>(admitted)
        })
        .await
        .map_err(|error| GatewayError::Registration(error.to_string()))??;

        let receipt = admitted.receipt;
        tauri::async_runtime::spawn_blocking(move || receipt.wait())
            .await
            .map_err(|error| GatewayError::Registration(error.to_string()))?
    }
    pub fn stop_agents(&self, deadline: Instant) -> Result<(), GatewayError> {
        let gateway = loop {
            let lifecycle = self
                .lifecycle
                .lock()
                .map_err(|_| GatewayError::NotReconciled)?;
            let running = lifecycle.running.clone();
            // Deferred publication leaves this receipt running after Ready.
            // The copy is not the stop. A later attempt that has not released
            // the surface still waits, even if an older ready identity remains.
            if matches!(lifecycle.startup.phase(), GatewayStartupPhase::Ready)
                && running
                    .as_ref()
                    .is_some_and(|attempt| attempt.surface_released())
            {
                if let Some(ready) = lifecycle.ready_gateway.clone() {
                    break ready;
                }
            }
            let Some(attempt) = running else {
                break lifecycle
                    .retained_gateway
                    .clone()
                    .ok_or(GatewayError::NotReconciled)?;
            };
            drop(lifecycle);
            attempt.wait_physical_until(deadline, self.clock.as_ref())?;
        };
        let lease = self
            .host_ownership
            .retained()
            .ok_or(GatewayError::NotReconciled)?;
        let origin = GatewayReconciliationRequest::new(
            allocate_id(self.reconciliation_ids.as_ref())?,
            evidence(
                ReconciliationCause::DesktopQuitPolicy,
                ReconciliationInitiator::DesktopHost,
            )?,
        );
        let attempt = GatewayReconciliationAttempt::new(
            allocate_id(self.reconciliation_ids.as_ref())?,
            origin,
        )?;
        let intended = gateway.audit_identity()?;
        let request = GatewayStopRequest::new(attempt.clone(), gateway, deadline);
        let session = Arc::new(GatewayStopSession::new(request, self.clock.clone()));
        let (receiver, _worker) = spawn_stop_request(
            self.host.clone(),
            lease,
            self.reconciliation_audit.clone(),
            session.clone(),
            attempt,
            intended,
        );
        let Some(remaining) = deadline.checked_duration_since(self.clock.now()) else {
            session.expire_at_deadline();
            return Err(GatewayError::Stop(
                "Gateway stop deadline passed before dispatch".into(),
            ));
        };
        match receiver.recv_timeout(remaining) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                session.expire_at_deadline();
                Err(GatewayError::Stop(
                    "Gateway stop did not settle before the desktop quit deadline".into(),
                ))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(GatewayError::Stop(
                "Gateway stop worker ended without settlement".into(),
            )),
        }
    }
}

fn spawn_stop_request(
    host: Arc<dyn GatewayHost>,
    lease: DesktopHostLease,
    audit: Arc<dyn GatewayReconciliationAudit>,
    session: Arc<GatewayStopSession>,
    attempt: GatewayReconciliationAttempt,
    intended: ReconciliationIncarnation,
) -> (
    mpsc::Receiver<Result<(), GatewayError>>,
    thread::JoinHandle<()>,
) {
    let (answer, receiver) = mpsc::sync_channel(1);
    let worker = thread::spawn(move || {
        let _lease = lease;
        let result = execute_stop_request(host, audit, session, attempt, intended);
        let _ = answer.send(result);
    });
    (receiver, worker)
}

fn execute_stop_request(
    host: Arc<dyn GatewayHost>,
    audit: Arc<dyn GatewayReconciliationAudit>,
    session: Arc<GatewayStopSession>,
    attempt: GatewayReconciliationAttempt,
    intended: ReconciliationIncarnation,
) -> Result<(), GatewayError> {
    let target = intended.target().clone();
    let journal = audit
        .clone()
        .open(&attempt, Some(session.request().deadline()))?;
    let intent = GatewayReconciliationIntent::new(attempt, target.clone(), Some(intended.clone()))?;
    deliver_before_stop_effect(|| journal.intent(&intent))?;
    let primary = LifecyclePlanStep::new(
        "signal-agents".into(),
        LifecycleEffect::StopAgents {
            incarnation: intended.clone(),
        },
        LifecycleEffectPredicate::Always,
    )
    .map_err(|error| GatewayError::Stop(error.to_string()))?;
    let plan = deliver_before_stop_effect(|| {
        journal.effect_plan(
            "stop-agents-on-desktop-quit",
            Some(&intended),
            &target,
            &primary,
            &[],
        )
    })?;
    let result = host.stop_agents(&session, journal.as_ref(), &plan);
    match result {
        Ok(observation) => {
            let (command, observed) = session.settlement()?;
            debug_assert_eq!(observation, observed);
            let physical = LifecyclePhysicalOutcome::StopAgentsSettled {
                intended,
                command,
                observed: observation,
            };
            deliver_stop_outcome(session.as_ref(), GatewayPhysicalResult::Succeeded, || {
                journal.physical_outcome(
                    &physical,
                    Some(&observed),
                    ReconciliationCleanupDecision::RetainPrior,
                )
            })?;
            Ok(())
        }
        Err(error) => {
            session.expire_at_deadline();
            let Ok((_, last_confirmed)) = session.settlement() else {
                return Err(error);
            };
            let physical = LifecyclePhysicalOutcome::Failed {
                phase: LifecycleFailedPhase::NativeDispatch,
                message: error.to_string(),
            };
            let outcome = deliver_stop_outcome(
                session.as_ref(),
                GatewayPhysicalResult::Failed(Box::new(error.clone())),
                || {
                    journal.physical_outcome(
                        &physical,
                        Some(&last_confirmed),
                        ReconciliationCleanupDecision::RetainPrior,
                    )
                },
            );
            outcome.and(Err(error))
        }
    }
}

fn admit_request(
    lifecycle: &Arc<Mutex<Lifecycle>>,
    receipt: Arc<AttemptReceipt>,
) -> Result<AdmittedReceipt, GatewayError> {
    let mut current = lifecycle.lock().map_err(|_| state_unavailable())?;
    let (selected, start_owner, starting) = if let Some(running) = current.running.clone() {
        (running, false, None)
    } else {
        current.running = Some(receipt.clone());
        let starting =
            matches!(current.startup.phase(), GatewayStartupPhase::Failed(_)).then(|| {
                current.startup = current
                    .startup
                    .next(GatewayStartupPhase::Starting(StartupStep::Preparing));
                current.startup.clone()
            });
        (receipt.clone(), true, starting)
    };
    let joined = !Arc::ptr_eq(&selected, &receipt);
    let joined_request = joined.then(|| receipt.request.origin().clone());
    Ok(AdmittedReceipt {
        receipt: selected,
        start_owner,
        starting,
        joined: joined_request,
    })
}

fn allocate_id(
    ids: &dyn GatewayReconciliationIds,
) -> Result<ReconciliationCorrelation, GatewayError> {
    catch_unwind(AssertUnwindSafe(|| ids.next())).unwrap_or_else(|_| {
        Err(GatewayError::Registration(
            "gateway reconciliation id adapter panicked".into(),
        ))
    })
}

fn publish(events: &Arc<dyn GatewayStartupEvents>, startup: &GatewayStartup) {
    if catch_unwind(AssertUnwindSafe(|| events.publish(startup))).is_err() {
        tracing::error!(
            target: "nessa.launch",
            "gateway startup event adapter panicked"
        );
    }
}

fn admission_failed(
    lifecycle: &Arc<Mutex<Lifecycle>>,
    events: &Arc<dyn GatewayStartupEvents>,
    error: &GatewayError,
) {
    let failed = lifecycle.lock().ok().and_then(|mut current| {
        if current.running.is_some() {
            return None;
        }
        current.startup = current
            .startup
            .next(GatewayStartupPhase::Failed(error.clone()));
        Some(current.startup.clone())
    });
    if let Some(failed) = &failed {
        publish(events, failed);
    }
}

fn evidence(
    cause: ReconciliationCause,
    initiator: ReconciliationInitiator,
) -> Result<ReconciliationEvidence, GatewayError> {
    ReconciliationEvidence::new(cause, initiator)
        .map_err(|error| GatewayError::Registration(error.to_string()))
}

fn audit_attached(
    receipt: &Arc<AttemptReceipt>,
    joined: &GatewayReconciliationRequest,
) -> Result<(), GatewayError> {
    let journal = receipt.wait_journal()?;
    match catch_unwind(AssertUnwindSafe(|| journal.joined(joined))) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(GatewayError::Audit {
            audit: error.to_string(),
            physical: None,
        }),
        Err(_) => Err(GatewayError::Audit {
            audit: "gateway reconciliation audit adapter panicked".into(),
            physical: None,
        }),
    }
}

fn intent_delivery_report(
    delivery: &GatewayReconciliationIntentDelivery,
    physical: Result<(), GatewayError>,
) -> Result<(), GatewayError> {
    let GatewayReconciliationIntentDelivery::Failed(delivery_error) = delivery else {
        return physical;
    };
    let physical_error = physical.err();
    if physical_error.as_ref() == Some(delivery_error) {
        return Err(delivery_error.clone());
    }
    let audit = match delivery_error {
        GatewayError::Audit { audit, .. } => audit.clone(),
        error => error.to_string(),
    };
    Err(GatewayError::Audit {
        audit,
        physical: physical_error.map(|error| GatewayPhysicalResult::Failed(Box::new(error))),
    })
}

/// The application owns the bounded restart-overlap wait and the retained lease.
/// A physical busy observation does not authorize journal recovery or effects.
fn claim_host_ownership(
    ownership: &DesktopHostOwnership,
    host: &dyn GatewayHost,
    clock: &dyn MonotonicClock,
) -> Result<DesktopHostLease, GatewayError> {
    let claim = catch_unwind(AssertUnwindSafe(|| {
        let deadline = clock.now() + Duration::from_secs(5);
        ownership.claim(
            || host.claim_desktop_ownership(),
            || {
                let Some(remaining) = deadline.checked_duration_since(clock.now()) else {
                    return false;
                };
                if remaining.is_zero() {
                    return false;
                }
                clock.wait(remaining.min(Duration::from_millis(50)));
                // Observe a release during this wait before checking the deadline
                // again. A still-busy final attempt does not wait past the bound.
                true
            },
        )
    }))
    .unwrap_or_else(|_| {
        Err(GatewayError::Registration(
            "Desktop host ownership acquisition panicked".into(),
        ))
    })?;
    match claim {
        DesktopHostClaim::Acquired(lease) => Ok(lease),
        DesktopHostClaim::Busy => Err(GatewayError::DesktopHostBusy),
    }
}

fn state_unavailable() -> GatewayError {
    GatewayError::Registration("gateway startup state is unavailable".into())
}

enum CleanupUpdate {
    Keep,
    Replace(ReconciledGateway),
    Clear,
}

struct AttemptExecution {
    physical: Result<ReconciledGateway, GatewayError>,
    reported: Result<(), GatewayError>,
    cleanup: CleanupUpdate,
    ready_gateway: Option<ReconciledGateway>,
}

fn execute_chain(executor: &ReconciliationExecutor, receipt: Arc<AttemptReceipt>) {
    let execution = catch_unwind(AssertUnwindSafe(|| execute_attempt(executor, &receipt)))
        .unwrap_or_else(|_| AttemptExecution {
            physical: Err(GatewayError::Registration(
                "gateway reconciliation owner panicked".into(),
            )),
            reported: Err(GatewayError::Registration(
                "gateway reconciliation owner panicked".into(),
            )),
            cleanup: CleanupUpdate::Keep,
            ready_gateway: None,
        });
    settle(executor, &receipt, execution);
}

fn execute_attempt(
    executor: &ReconciliationExecutor,
    receipt: &Arc<AttemptReceipt>,
) -> AttemptExecution {
    if let Err(error) = claim_host_ownership(
        &executor.host_ownership,
        executor.host.as_ref(),
        executor.clock.as_ref(),
    ) {
        let _ = receipt.publish_journal(Err(error.clone()));
        return AttemptExecution {
            physical: Err(error.clone()),
            reported: Err(error),
            cleanup: CleanupUpdate::Keep,
            ready_gateway: None,
        };
    }
    let open_journal = || match catch_unwind(AssertUnwindSafe(|| {
        executor
            .reconciliation_audit
            .clone()
            .open(&receipt.request, None)
    })) {
        Ok(result) => result.map_err(|error| GatewayError::Audit {
            audit: error.to_string(),
            physical: None,
        }),
        Err(_) => Err(GatewayError::Audit {
            audit: "gateway reconciliation journal adapter panicked".into(),
            physical: None,
        }),
    };
    let mut journal = open_journal();
    // A crash during quit can leave the publication attempt and the quit
    // attempt both unresolved. Settle each one. The same attempt coming back
    // means recovery did not close it.
    for _ in 0..2 {
        let Some(session) = journal.as_ref().ok().cloned() else {
            break;
        };
        let Some(recovery) = session.recovery() else {
            break;
        };
        let recovered_attempt = recovery.attempt().clone();
        let recovery_result = catch_unwind(AssertUnwindSafe(|| {
            executor.host.recover(&recovery, session.as_ref())
        }))
        .unwrap_or_else(|_| {
            Err(GatewayError::Registration(
                "gateway host panicked during lifecycle recovery".into(),
            ))
        });
        drop(session);
        drop(journal);
        journal = match recovery_result {
            Ok(()) => open_journal(),
            Err(error) => Err(error),
        };
        let still_open = journal
            .as_ref()
            .ok()
            .and_then(|next| next.recovery())
            .is_some_and(|again| again.attempt() == &recovered_attempt);
        if still_open {
            journal = Err(GatewayError::Registration(
                "Gateway lifecycle recovery returned without terminal settlement".into(),
            ));
            break;
        }
    }
    if journal
        .as_ref()
        .ok()
        .and_then(|session| session.recovery())
        .is_some()
    {
        journal = Err(GatewayError::Registration(
            "Gateway lifecycle recovery returned without terminal settlement".into(),
        ));
    }
    if let Err(error) = receipt.publish_journal(journal.clone()) {
        return AttemptExecution {
            physical: Err(error.clone()),
            reported: Err(error),
            cleanup: CleanupUpdate::Keep,
            ready_gateway: None,
        };
    }
    let journal = match journal {
        Ok(journal) => journal,
        Err(error) => {
            return AttemptExecution {
                physical: Err(error.clone()),
                reported: Err(error),
                cleanup: CleanupUpdate::Keep,
                ready_gateway: None,
            }
        }
    };
    let progress = StartupProgress {
        lifecycle: executor.lifecycle.clone(),
        attempt: receipt.clone(),
        events: executor.startup_events.clone(),
        journal: journal.clone(),
        state: Arc::new(Mutex::new(ProgressState {
            admission: IntentAdmission::Vacant,
            history: Vec::new(),
            effect_timing: GatewayReconciliationEffectTiming::NoEffectsObserved,
            observation_version: 0,
            latest_observation: None,
            pending_observation: None,
            failed_phase: None,
            step: StartupStep::Preparing,
        })),
        deferred_stage: Mutex::new(None),
    };
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let agent_path = executor
            .agent_path
            .get_or_init(|| {
                let started = executor.clock.now();
                let path = resolve_agent_path(executor.login_shell.as_ref());
                tracing::info!(
                    target: "nessa.launch",
                    step = "login_shell",
                    step_ms = executor.clock.now().saturating_duration_since(started).as_millis() as u64,
                    "gateway registration step"
                );
                path
            });
        executor.host.register(
            &executor.runtime,
            &executor.stage,
            agent_path.as_ref(),
            &receipt.request,
            &progress,
        )
    }));
    let mut physical = outcome.unwrap_or_else(|_| {
        Err(GatewayError::Registration(
            "gateway host panicked during reconciliation".into(),
        ))
    });
    if let Some(mut deferred) = progress.take_deferred_stage() {
        // The plan is durable before Ready is published and before the copy
        // starts. A rejected plan drops `deferred` with its launch, so nothing
        // is copied and Ready is not published. Recovery of a crash after
        // acceptance settles the plan without pruning.
        let planned = plan_deferred_stage(&progress, &deferred, &physical);
        let recorded = match planned {
            Err(error) => Err(error),
            Ok(()) => {
                let early = physical.as_ref().ok().and_then(|gateway| {
                    publish_ready_while_stage_finishes(executor, receipt, gateway)
                });
                // Surface readers already returned from `publish_ready`. This
                // thread still waits for the copy, but it drops the in-process
                // writer gate first so quit can record a stop against the
                // ready gateway. The stage file lock stays held.
                let stage_result = if early.is_some() {
                    progress.journal.while_lock_yielded(&mut || {
                        deferred.publication_result(progress.events.as_ref())
                    })
                } else {
                    deferred.publication_result(progress.events.as_ref())
                };
                match complete_deferred_stage(
                    &progress,
                    executor.host.as_ref(),
                    &deferred,
                    &physical,
                    stage_result,
                ) {
                    Ok(()) => Ok(()),
                    Err(error) => {
                        if let Some(early) = early {
                            restore_startup(executor, early);
                        }
                        Err(error)
                    }
                }
            }
        };
        if let Err(error) = recorded {
            physical = Err(error);
        }
    }
    let state = progress.state.lock().ok().map(|state| state.clone());
    let admission = state.as_ref().map(|state| state.admission.clone());
    let facts = state
        .as_ref()
        .map(|state| state.history.clone())
        .unwrap_or_default();
    let effect_timing = state
        .as_ref()
        .map(|state| state.effect_timing)
        .unwrap_or(GatewayReconciliationEffectTiming::NoEffectsObserved);
    let mut failed_phase = state
        .as_ref()
        .and_then(|state| state.failed_phase)
        .unwrap_or(LifecycleFailedPhase::NativeDispatch);
    if physical.is_ok() && matches!(&admission, None | Some(IntentAdmission::Vacant)) {
        physical = Err(GatewayError::Registration(
            "gateway host completed without an admitted audit intent".into(),
        ));
    }
    let Some(admission) = admission else {
        let error = physical.clone().err().unwrap_or_else(|| {
            GatewayError::Registration("gateway audit intent is missing".into())
        });
        return AttemptExecution {
            physical,
            reported: Err(error),
            cleanup: CleanupUpdate::Keep,
            ready_gateway: None,
        };
    };
    let (intent, delivery) = match admission {
        IntentAdmission::Vacant => {
            let error = physical.clone().err().unwrap_or_else(|| {
                GatewayError::Registration("gateway audit intent is missing".into())
            });
            return AttemptExecution {
                physical,
                reported: Err(error),
                cleanup: CleanupUpdate::Keep,
                ready_gateway: None,
            };
        }
        IntentAdmission::Reserved(intent) => {
            (intent, GatewayReconciliationIntentDelivery::Reserved)
        }
        IntentAdmission::Acknowledged(intent) => {
            (intent, GatewayReconciliationIntentDelivery::Acknowledged)
        }
        IntentAdmission::Failed { intent, error } => {
            failed_phase = LifecycleFailedPhase::IntentDelivery;
            (intent, GatewayReconciliationIntentDelivery::Failed(error))
        }
    };
    if matches!(
        failed_phase,
        LifecycleFailedPhase::Planning
            | LifecycleFailedPhase::NativeCompletionDelivery
            | LifecycleFailedPhase::Observation
    ) {
        let error = physical
            .clone()
            .err()
            .unwrap_or_else(|| GatewayError::Audit {
                audit: "gateway lifecycle delivery failed with an unresolved effect".into(),
                physical: Some(GatewayPhysicalResult::Succeeded),
            });
        return AttemptExecution {
            physical,
            reported: Err(error),
            cleanup: CleanupUpdate::Keep,
            ready_gateway: None,
        };
    }
    let identity = physical
        .as_ref()
        .map_err(Clone::clone)
        .and_then(ReconciledGateway::audit_identity);
    let audit_outcome = GatewayReconciliationOutcome::assess(
        intent,
        delivery.clone(),
        effect_timing,
        facts,
        failed_phase,
        identity,
    );
    let mut cleanup = match audit_outcome.cleanup() {
        ReconciliationCleanupDecision::RetainPrior => CleanupUpdate::Keep,
        ReconciliationCleanupDecision::ClearPrior => CleanupUpdate::Clear,
        ReconciliationCleanupDecision::AdoptClaimed => physical
            .clone()
            .map(CleanupUpdate::Replace)
            .unwrap_or(CleanupUpdate::Keep),
    };
    let (base_report, ready) = match audit_outcome.effect() {
        GatewayReconciliationEffect::Confirmed { .. } => (Ok(()), true),
        GatewayReconciliationEffect::Failed { error, .. } => (Err(error.clone()), false),
        GatewayReconciliationEffect::RejectedReport { error, .. } => (Err(error.clone()), false),
    };
    let base_report = intent_delivery_report(&delivery, base_report);
    let audit_result = catch_unwind(AssertUnwindSafe(|| {
        retry_outcome_delivery(|| journal.outcome(&audit_outcome))
    }));
    let reported = match audit_result {
        Ok(Ok(())) => base_report,
        Ok(Err(error)) => {
            if matches!(&error, GatewayReconciliationOutcomeError::Rejected(_)) {
                cleanup = CleanupUpdate::Keep;
            }
            Err(GatewayError::Audit {
                audit: error.error().to_string(),
                physical: Some(match base_report {
                    Ok(()) => GatewayPhysicalResult::Succeeded,
                    Err(error) => GatewayPhysicalResult::Failed(Box::new(error)),
                }),
            })
        }
        Err(_) => Err(GatewayError::Audit {
            audit: "gateway reconciliation audit adapter panicked".into(),
            physical: Some(match base_report {
                Ok(()) => GatewayPhysicalResult::Succeeded,
                Err(error) => GatewayPhysicalResult::Failed(Box::new(error)),
            }),
        }),
    };
    let ready_gateway = if ready && reported.is_ok() {
        physical.clone().ok()
    } else {
        None
    };
    AttemptExecution {
        physical,
        reported,
        cleanup,
        ready_gateway,
    }
}

fn settle(
    executor: &ReconciliationExecutor,
    receipt: &Arc<AttemptReceipt>,
    execution: AttemptExecution,
) {
    let AttemptExecution {
        physical,
        reported: answer,
        cleanup,
        ready_gateway,
    } = execution;
    let settlement = AttemptSettlement {
        physical,
        reported: answer.clone(),
    };
    let Ok(mut current) = executor.lifecycle.lock() else {
        let _ = receipt.settle(settlement);
        return;
    };
    let owns_running = current
        .running
        .as_ref()
        .is_some_and(|running| Arc::ptr_eq(running, receipt));
    if !owns_running {
        let _ = receipt.settle(settlement);
        return;
    }
    match cleanup {
        CleanupUpdate::Keep => {}
        CleanupUpdate::Replace(gateway) => current.retained_gateway = Some(gateway),
        CleanupUpdate::Clear => current.retained_gateway = None,
    }
    let phase = if ready_gateway.is_some() {
        GatewayStartupPhase::Ready
    } else {
        GatewayStartupPhase::Failed(answer.clone().err().unwrap_or_else(|| {
            GatewayError::Registration("gateway reconciliation was rejected".into())
        }))
    };
    let unchanged_ready = ready_gateway.as_ref().is_some_and(|gateway| {
        matches!(current.startup.phase(), GatewayStartupPhase::Ready)
            && current.ready_gateway.as_ref() == Some(gateway)
    });
    if let Some(gateway) = ready_gateway {
        current.ready_gateway = Some(gateway);
    }
    let startup = (!unchanged_ready).then(|| {
        current.startup = current.startup.next(phase);
        current.startup.clone()
    });
    current.running = None;
    drop(current);
    let _ = receipt.settle(settlement);
    if let Some(startup) = &startup {
        publish(&executor.startup_events, startup);
    }
}

fn resolve_agent_path(login_shell: &dyn LoginShellPath) -> Option<SearchPath> {
    match login_shell.resolve() {
        Ok(path) => Some(path),
        Err(error) => {
            eprintln!(
                "[nessa] Could not read the login shell's PATH ({error}); the agent keeps the path already registered for its service, or the system path if there is none, until Nessa is launched again"
            );
            None
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/gateway/application.rs"]
mod tests;

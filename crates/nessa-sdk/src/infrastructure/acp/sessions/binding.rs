use crate::domain::model_metadata::value_objects::EffortLevel;

use super::super::{
    executions::{
        event_queue::{EventQueueBudget, EventReceiver},
        prompt_content::{
            encoded_image_bytes, fits_one_frame, read_images, ImageBlocks, IMAGE_READ_TIMEOUT,
        },
        steering::RESPONSE_TIMEOUT,
        worker,
    },
    profile::AcpProfile,
};
use super::{cleanup::ProcessCleanup, AcpConfig, StandInGrant};
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::executions::{
    ExecutionAudit, ExecutionEvent, ExecutionRequest, NativeHooksLaunchCause,
    PermissionAuthoritySource,
};
use crate::application::agent_execution::traces::LocalTraceStore;
use crate::domain::agent_execution::permissions::{
    PermissionAuthority, PermissionAuthorityError, PermissionId,
};

use crate::application::agent_execution::permissions::{
    PermissionAnswer, PermissionCancellation, PermissionCancellationRequest, PermissionResolution,
    PermissionSelectionState, QuestionAnswer,
};
use crate::application::agent_execution::providers::{
    ApprovalMode, CleanupFuture, CleanupReport, ExecutionEventStream, ExecutionReport,
    ExecutionReportSource, FailedOpenCauseSource, FailedOpenCleanup, ImageInputRefusal,
    ModelChange, ModelChangeCause, ModelChangeEffect, NativeExecutionHandoff, ObservationFailure,
    ObservationFailureCause, OpenedProviderSession, ProviderCleanup, ProviderExecutionFuture,
    ProviderExecutionReply, ProviderInputFuture, ProviderObservationFuture, ProviderOpenControl,
    ProviderOpenError, ProviderOpenRequest, ProviderOperationCapabilities,
    ProviderOperationFailure, ProviderOperationFuture, ProviderOperationResult, ProviderSession,
    ProviderSessionBackend, ProviderSessionState, ResourceCleanup, SessionCloseRequest,
    SteeringOutcome,
};
use crate::domain::agent_execution::executions::ExecutionId;
use crate::domain::agent_execution::prompts::UserMessage;
use crate::domain::agent_execution::sessions::ExecutionSessionId;
use crate::domain::effective_capabilities::value_objects::EffectiveCapabilities;
use crate::infrastructure::clock::{within, ClockInstant};
use crate::infrastructure::process::{ProcessScope, ProcessStartFailure};
use crate::infrastructure::session_storage::RuntimeMessageCommitClock;
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex as ControlMutex,
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, watch, Mutex, MutexGuard, OwnedSemaphorePermit, Semaphore};

use tracing::Instrument;

/// How many commands one session admits before the caller is told the worker
/// is busy. A due permission takes at most this many already-queued commands
/// before it settles, so a refill cannot postpone the deadline.
pub(crate) const COMMAND_QUEUE_CAPACITY: usize = 16;

// Diagnostic correlation only; never used for admission or lifecycle decisions.
static NEXT_LAUNCH_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) type ProcessFactory =
    Arc<dyn Fn() -> Result<ProcessScope, ProcessStartFailure> + Send + Sync>;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn open<P: AcpProfile + Clone + Sync>(
    process: ProcessFactory,
    config: AcpConfig,
    capabilities: EffectiveCapabilities,
    profile: P,
    audit: Arc<dyn ExecutionAudit>,
    request: ProviderOpenRequest,
    traces: Arc<LocalTraceStore>,
) -> Result<OpenedProviderSession, ProviderOpenError> {
    let session_key = request.session_key().map(str::to_owned);
    // The session manager's clock when it opened this attachment. A direct
    // open names none and keeps the process timeline.
    let arrival_clock = request
        .arrival_clock()
        .unwrap_or_else(|| Arc::new(RuntimeMessageCommitClock::new()));
    let (session, restore, mut open_control) = request.into_parts();
    // This open's MCP servers, read once and kept for as long as the provider
    // session lives — through every restart of its process — so a harness
    // keeps the servers it was given while a later open gets the host's
    // current ones.
    let config = AcpConfig {
        mcp_servers: config.mcp_servers.opened_for(session.as_ref()).await,
        ..config
    };
    config.validate().map_err(|cause| {
        // Validation runs before allocation and returns only Configuration/Unsupported.
        ProviderOpenError::no_resources(cause)
    })?;
    // This open's grant, held by the factory for as long as the provider
    // session lives — through every restart of its process — so each of its
    // MCP server processes gets the same environment, revoked once it ends.
    let (stand_ins, stand_in_grant) = config.stand_ins.opened(session.as_ref());
    let config = AcpConfig {
        stand_ins,
        ..config
    };
    let profile = profile.for_open(&config);
    let (operation_capabilities, _) = watch::channel(ProviderOperationCapabilities::default());
    let factory = WorkerFactory {
        event_budget: EventQueueBudget::with_clock(arrival_clock),
        operation_capabilities,
        permission_authority: PermissionAuthoritySource::default(),
        preview_group: ControlMutex::new(None),
        process,
        config,
        capabilities: ControlMutex::new(capabilities.clone()),
        profile: ControlMutex::new(profile),
        audit,
        session_key,
        permission_sequence: Arc::new(AtomicU64::new(0)),
        question_sequence: Arc::new(AtomicU64::new(0)),
        hold_remembered_allows: Arc::new(AtomicBool::new(false)),
        traces,
        _stand_in_grant: stand_in_grant,
    };
    // Only an open for a named session belongs to an attachment.
    let cause = if factory.session_key.is_some() {
        NativeHooksLaunchCause::Open
    } else {
        NativeHooksLaunchCause::DirectOpen
    };
    let (mut generation, initial_events) = factory.start(restore, cause)?;
    let (ready, stop_selected) = generation.ready_during_open(&mut open_control).await;
    let session_id = match ready {
        Ok(id) => id,
        Err(cause) => {
            let completed = completion(generation.completion.clone()).await;
            let (cause, cleanup_report) = match completed {
                Ok(completed) => {
                    let cleanup = completed.cleanup.clone();
                    let cause = if stop_selected {
                        AgentError::Closed
                    } else {
                        cause
                    };
                    (cause, Some(cleanup))
                }
                Err(error) => (
                    AgentError::MultipleOperationFailures {
                        first_error: Box::new(cause),
                        subsequent_error: Box::new(error),
                    },
                    None,
                ),
            };
            return Err(match cleanup_report {
                Some(report) if report.is_confirmed() => {
                    ProviderOpenError::with_cleanup_report(cause, report, None)
                }
                Some(report) => ProviderOpenError::with_cleanup_report(
                    cause,
                    report,
                    Some(generation.recovery.clone()),
                ),
                None => ProviderOpenError::with_cleanup(cause, generation.recovery.clone()),
            });
        }
    };
    let (event_generations, queued) = mpsc::channel(16);
    let control = ControlMutex::new(generation.control());
    let (close_activity, _) = watch::channel(());
    let image_budget = Arc::new(Semaphore::new(in_flight_image_bytes(&factory.config)));
    let session = Arc::new(AcpSession {
        id: session_id.clone(),
        factory,
        generation: Mutex::new(generation),
        control,
        close_activity,
        event_generations,
        image_budget,
        policy_closed: AtomicBool::new(false),
    });
    Ok(OpenedProviderSession {
        session: ProviderSession::new(session_id, session, capabilities),
        events: Box::new(Events {
            current: Some(initial_events),
            queued,
        }),
    })
}

struct WorkerFactory<P> {
    event_budget: EventQueueBudget,
    operation_capabilities: watch::Sender<ProviderOperationCapabilities>,
    permission_authority: PermissionAuthoritySource,
    preview_group: ControlMutex<Option<watch::Receiver<u32>>>,
    process: ProcessFactory,
    config: AcpConfig,
    capabilities: ControlMutex<EffectiveCapabilities>,
    profile: ControlMutex<P>,
    audit: Arc<dyn ExecutionAudit>,
    /// The conversation this factory was opened for, when the request named one.
    session_key: Option<String>,
    permission_sequence: Arc<AtomicU64>,
    /// While set, a remembered rule is not read until permission-review hooks allow.
    hold_remembered_allows: Arc<AtomicBool>,
    /// Question identities, minted here for the same reason review identities
    /// are: they outlive any one provider request, including across restarts
    /// of the worker that holds them.
    question_sequence: Arc<AtomicU64>,
    /// Spans for every generation this open starts.
    traces: Arc<LocalTraceStore>,
    /// The host's grant for this open, revoked when the factory — and so the
    /// provider session — is dropped.
    _stand_in_grant: Option<StandInGrant>,
}
impl<P: AcpProfile + Clone> WorkerFactory<P> {
    fn start(
        &self,
        restore: Option<ExecutionSessionId>,
        cause: NativeHooksLaunchCause,
    ) -> Result<(Generation, EventStream), ProviderOpenError> {
        let launch_id = NEXT_LAUNCH_ID.fetch_add(1, Ordering::Relaxed);
        let span = tracing::info_span!(target: "nessa_sdk::timing", "agent_launch",
            launch_id,
            restored = restore.is_some());
        let _entered = span.enter();
        let started = self.config.clock.now();
        tracing::info!(target: "nessa_sdk::timing", phase = "process_start", "agent startup started");
        // Negotiated facts reset until this process answers. This start reads
        // the switch once, onto the profile. The process factory reads the
        // same bool. The worker gets the profile cloned under the same lock,
        // so a start racing this one cannot hand it a different capture.
        // The hooks choice is published once the process exists and before
        // its worker runs: a reader during startup stamps tool rows from that
        // value, and those rows are not rewritten. A start that fails before
        // then keeps the choice the last process ran with.
        let (native_hooks_allowed, launched_profile) = {
            let mut profile = self
                .profile
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            profile.capture_native_hooks();
            (profile.native_hooks_allowed(), profile.clone())
        };
        self.operation_capabilities.send_modify(|published| {
            *published = ProviderOperationCapabilities {
                native_hooks_allowed: published.native_hooks_allowed,
                ..ProviderOperationCapabilities::default()
            }
        });
        let mut executable_use = match self.config.executable.admit() {
            Ok(guard) => guard,
            Err(failure) => {
                tracing::info!(target: "nessa_sdk::timing", phase = "executable_admission", outcome = "error",
                    elapsed_ms = self.config.clock.now().saturating_duration_since(started).as_secs_f64() * 1000.0,
                    "agent process startup failed");
                let (error, owner) = failure.into_parts();
                let cause = crate::infrastructure::acp::executions::worker::executable_refused(
                    "use admission",
                    &error,
                );
                return Err(match owner {
                    Some(owner) => ProviderOpenError::with_cleanup(
                        cause,
                        Arc::new(ProcessCleanup::retaining_failed_admission(
                            self.config.clone(),
                            owner,
                        )),
                    ),
                    None => ProviderOpenError::no_resources(cause),
                });
            }
        };
        let admitted_version = executable_use.reported_version();
        let spawned = (self.process)();
        executable_use.spawned();
        let mut scope = match spawned {
            Ok(scope) => scope,
            Err(failure) => {
                tracing::info!(target: "nessa_sdk::timing", phase = "process_start", outcome = "error",
                    elapsed_ms = self.config.clock.now().saturating_duration_since(started).as_secs_f64() * 1000.0,
                    "agent process startup failed");
                let (cause, recovery) = failure.into_parts();
                return Err(match recovery {
                    Some(directory) => ProviderOpenError::with_cleanup(
                        cause,
                        Arc::new(ProcessCleanup::retaining_directory(
                            self.config.clone(),
                            directory,
                            executable_use,
                        )),
                    ),
                    None => match executable_use.release() {
                        Ok(()) => ProviderOpenError::no_resources(cause),
                        Err(_) => ProviderOpenError::with_cleanup(
                            cause,
                            Arc::new(ProcessCleanup::retaining_use(
                                self.config.clone(),
                                executable_use,
                            )),
                        ),
                    },
                });
            }
        };
        tracing::info!(target: "nessa_sdk::timing", phase = "process_start",
            elapsed_ms = self.config.clock.now().saturating_duration_since(started).as_secs_f64() * 1000.0,
            "agent process started");
        *self
            .preview_group
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = scope.preview_group();
        self.operation_capabilities
            .send_modify(|published| published.native_hooks_allowed = native_hooks_allowed);
        let (commands, receiver) = mpsc::channel(COMMAND_QUEUE_CAPACITY);
        let (close_requested, close_receiver) = watch::channel(None);
        let (finished, completion) = watch::channel(None);
        let (events, event_receiver) = self.event_budget.channel(self.config.event_capacity);
        let (ready, startup) = oneshot::channel();
        let observations = Arc::new(ControlMutex::new(GenerationObservations::default()));
        let recovery = Arc::new(ProcessCleanup::new(self.config.clone(), executable_use));
        tokio::spawn(
            worker::run(
                scope,
                launched_profile,
                self.config.clone(),
                self.capabilities
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone(),
                receiver,
                close_receiver,
                finished,
                events,
                ready,
                self.audit.clone(),
                restore,
                self.permission_sequence.clone(),
                self.question_sequence.clone(),
                self.operation_capabilities.clone(),
                self.permission_authority.clone(),
                recovery.clone(),
                launch_id,
                cause,
                self.session_key.clone(),
                admitted_version,
                self.hold_remembered_allows.clone(),
                self.traces.clone(),
            )
            .in_current_span(),
        );
        Ok((
            Generation {
                recovery,
                restoration: None,
                commands,
                close_requested,
                completion: completion.clone(),
                startup: Some(startup),
                pending_events: None,
                observations: observations.clone(),
            },
            EventStream {
                receiver: event_receiver,
                completion,
                exhausted: false,
                observations,
            },
        ))
    }
}

#[derive(Default, PartialEq, Eq)]
enum FailureDelivery {
    #[default]
    Unreported,
    Reported,
    Retired,
}
#[derive(Default)]
struct GenerationObservations {
    // A retired reader still drains its observations; its failure must not be
    // attached to a new invocation after already reaching an operation or reader.
    delivery: FailureDelivery,
    // Execution acknowledgement can precede Completion on another thread.
    // Compare the returned error once completion becomes available.
    operation_failure: Option<AgentError>,
}

struct Generation {
    recovery: Arc<ProcessCleanup>,
    restoration: Option<Arc<RestorationRecovery>>,
    commands: mpsc::Sender<Command>,
    close_requested: watch::Sender<Option<SessionCloseRequest>>,
    completion: watch::Receiver<Option<Completion>>,
    startup: Option<oneshot::Receiver<Result<ExecutionSessionId, AgentError>>>,
    // A cancelled preparation keeps both the worker and its reserved reader slot.
    // Only a ready generation joins the public stream; failed startup has no
    // invocation observations, and its failure/cleanup travels in the operation report.
    pending_events: Option<(mpsc::OwnedPermit<EventStream>, EventStream)>,
    observations: Arc<ControlMutex<GenerationObservations>>,
}
enum Control {
    Generation {
        recovery: Arc<ProcessCleanup>,
        close_requested: watch::Sender<Option<SessionCloseRequest>>,
        completion: watch::Receiver<Option<Completion>>,
    },
    Restoration(Arc<RestorationRecovery>),
}
struct RestorationRecovery {
    cause: AgentError,
    cleanup: Arc<dyn ProviderCleanup>,
}
struct LiveGenerationFailure {
    cause: AgentError,
    state: Option<Box<ProviderSessionState>>,
}
fn restoration_failure_cause(
    fallback: AgentError,
    source: FailedOpenCauseSource,
    report: &CleanupReport,
) -> AgentError {
    match source {
        FailedOpenCauseSource::Independent => fallback,
        FailedOpenCauseSource::CleanupReport => report
            .clone()
            .into_result()
            .expect_err("cleanup-report provenance requires a reported failure"),
    }
}
impl Generation {
    fn control(&self) -> Control {
        Control::Generation {
            recovery: self.recovery.clone(),
            close_requested: self.close_requested.clone(),
            completion: self.completion.clone(),
        }
    }
    async fn ready(&mut self) -> Result<ExecutionSessionId, AgentError> {
        let result = self
            .startup
            .as_mut()
            .expect("generation startup pending")
            .await;
        self.startup = None;
        let result = result.unwrap_or(Err(AgentError::Closed));
        if result.is_err() {
            self.pending_events.take();
            self.observations
                .lock()
                .expect("generation observation lock")
                .delivery = FailureDelivery::Reported;
        }
        result
    }
    async fn ready_during_open(
        &mut self,
        control: &mut ProviderOpenControl,
    ) -> (Result<ExecutionSessionId, AgentError>, bool) {
        let close_requested = self.close_requested.clone();
        let startup = self.startup.as_mut().expect("generation startup pending");
        let (result, stop_selected) =
            await_startup_or_stop(startup, &close_requested, control).await;
        self.startup = None;
        if result.is_err() {
            self.pending_events.take();
            self.observations
                .lock()
                .expect("generation observation lock")
                .delivery = FailureDelivery::Reported;
        }
        (result, stop_selected)
    }
    fn publish_events(&mut self) {
        if let Some((permit, events)) = self.pending_events.take() {
            permit.send(events);
        }
    }
    fn request_close(&self, request: SessionCloseRequest) {
        self.close_requested.send_if_modified(|current| {
            if current.is_none() {
                *current = Some(request.clone());
                true
            } else {
                false
            }
        });
    }
    fn stopped(&self) -> bool {
        self.close_requested.borrow().is_some()
            || self.completion.borrow().is_some()
            || self.commands.is_closed()
    }
}
async fn await_startup_or_stop(
    startup: &mut oneshot::Receiver<Result<ExecutionSessionId, AgentError>>,
    close_requested: &watch::Sender<Option<SessionCloseRequest>>,
    control: &mut ProviderOpenControl,
) -> (Result<ExecutionSessionId, AgentError>, bool) {
    let mut control_available = true;
    let mut stop_selected = false;
    let result = loop {
        if let Some(request) = control.requested() {
            close_requested.send_if_modified(|current| {
                if current.is_none() {
                    *current = Some(request.clone());
                    true
                } else {
                    false
                }
            });
            stop_selected = true;
            break startup.await;
        }
        tokio::select! {
            biased;
            request = control.wait(), if control_available => {
                match request {
                    Some(request) => {
                        close_requested.send_if_modified(|current| {
                            if current.is_none() {
                                *current = Some(request.clone());
                                true
                            } else {
                                false
                            }
                        });
                        stop_selected = true;
                        break startup.await;
                    }
                    None => control_available = false,
                }
            }
            result = &mut *startup => break result,
        }
    };
    let result = result.unwrap_or(Err(AgentError::Closed));
    let result = if stop_selected && result.is_ok() {
        Err(AgentError::Closed)
    } else {
        result
    };
    (result, stop_selected)
}

impl RestorationRecovery {
    async fn retry(&self) -> CleanupReport {
        self.cleanup
            .retry_cleanup()
            .await
            .with_operation_failure(Some(self.cause.clone()))
    }

    fn failure(&self, state: ProviderSessionState) -> LiveGenerationFailure {
        LiveGenerationFailure {
            cause: self.cause.clone(),
            state: Some(Box::new(state)),
        }
    }

    fn operation_failure(&self, state: ProviderSessionState) -> ProviderOperationFailure {
        ProviderOperationFailure::new(self.cause.clone(), state)
    }
}
impl From<AgentError> for LiveGenerationFailure {
    fn from(cause: AgentError) -> Self {
        Self { cause, state: None }
    }
}
impl Drop for Generation {
    fn drop(&mut self) {
        self.request_close(SessionCloseRequest::SessionHandlesDropped);
    }
}
async fn completion(
    mut receiver: watch::Receiver<Option<Completion>>,
) -> Result<Completion, AgentError> {
    loop {
        if let Some(result) = receiver.borrow().clone() {
            return Ok(result);
        }
        receiver
            .changed()
            .await
            .map_err(|_| AgentError::CleanupUncertain)?;
    }
}
fn enqueue(sender: &mpsc::Sender<Command>, command: Command) -> Result<(), AgentError> {
    sender.try_send(command).map_err(|error| match error {
        mpsc::error::TrySendError::Full(_) => AgentError::Busy,
        mpsc::error::TrySendError::Closed(_) => AgentError::Closed,
    })
}

/// Encoded image bytes one session may hold outside the worker at once.
///
/// Every queued command retains its own images, so without this the sixteen
/// slots of the command queue would each be allowed a whole frame of them.
/// Two frames is what the worker can ever be asked for at once, one execution
/// and one native steering, and a message that passes admission always fits
/// one frame, so a single message can never be refused for want of budget.
fn in_flight_image_bytes(config: &AcpConfig) -> usize {
    config.max_frame_bytes.saturating_mul(2)
}

struct AcpSession<P> {
    id: ExecutionSessionId,
    factory: WorkerFactory<P>,
    generation: Mutex<Generation>,
    // Only synchronous signal/installation operations hold this lock. Close never
    // waits for the generation lock that serializes asynchronous restoration.
    control: ControlMutex<Control>,
    close_activity: watch::Sender<()>,
    event_generations: mpsc::Sender<EventStream>,
    // Retained by the blocks of every message read but not yet written.
    image_budget: Arc<Semaphore>,
    /// A refusal closed this binding. A later prompt must not restore it.
    policy_closed: AtomicBool,
}
impl<P: AcpProfile + Clone> AcpSession<P> {
    async fn live_generation(&self) -> Result<MutexGuard<'_, Generation>, LiveGenerationFailure> {
        if self.policy_closed.load(Ordering::Acquire) {
            return Err(AgentError::Closed.into());
        }
        let close_activity = self.close_activity.subscribe();
        let mut generation = self.generation.lock().await;
        if self.policy_closed.load(Ordering::Acquire)
            || close_activity.has_changed().unwrap_or(true)
        {
            return Err(AgentError::Closed.into());
        }
        if generation.startup.is_some() && !generation.stopped() {
            let restored = generation.ready().await?;
            if restored != self.id {
                generation.pending_events.take();
                return Err(AgentError::Protocol("restored a different session".into()).into());
            }
            generation.publish_events();
        }
        if generation.stopped() {
            generation.pending_events.take();
            let completed = completion(generation.completion.clone()).await?;
            let cleanup = match generation.recovery.confirmed().await {
                Some(outcome) => completed
                    .cleanup
                    .clone()
                    .with_resources(ResourceCleanup::Confirmed(outcome)),
                None => completed.cleanup.clone(),
            };
            cleanup.into_result()?;
            if let Some(error) = completed.failure {
                let mut observations = generation
                    .observations
                    .lock()
                    .expect("generation observation lock");
                let reported = observations.delivery != FailureDelivery::Unreported
                    || observations.operation_failure.as_ref() == Some(&error);
                observations.delivery = FailureDelivery::Reported;
                if !reported {
                    // Preparation must surface an idle failure before a restored
                    // worker can accept the caller's next prompt.
                    return Err(error.into());
                }
            }
            if let Some(recovery) = generation.restoration.clone() {
                let report = recovery.retry().await;
                if !report.is_confirmed() {
                    return Err(recovery.failure(ProviderSessionState::CleanupReported(report)));
                }
                generation.restoration = None;
            }
            if self.policy_closed.load(Ordering::Acquire) {
                return Err(AgentError::Closed.into());
            }
            // Reserve the reader before starting another process. A dropped consumer
            // or an undrained sequence of generations cannot create hidden workers.
            let permit =
                self.event_generations.clone().try_reserve_owned().map_err(
                    |error| match error {
                        mpsc::error::TrySendError::Full(_) => AgentError::Backpressure,
                        mpsc::error::TrySendError::Closed(_) => AgentError::Backpressure,
                    },
                )?;
            {
                let mut control = self.control.lock().expect("session control lock");
                if close_activity.has_changed().unwrap_or(true) {
                    return Err(AgentError::Closed.into());
                }
                let (next, events) = match self
                    .factory
                    .start(Some(self.id.clone()), NativeHooksLaunchCause::Restart)
                {
                    Ok(started) => started,
                    Err(failure) => {
                        let (cause, cleanup, source) = failure.into_parts();
                        match cleanup {
                            FailedOpenCleanup::Retained { report, owner } => {
                                let cause = restoration_failure_cause(cause, source, &report);
                                let recovery = Arc::new(RestorationRecovery {
                                    cause: cause.clone(),
                                    cleanup: owner,
                                });
                                let failure =
                                    recovery.failure(ProviderSessionState::CleanupReported(report));
                                generation.restoration = Some(recovery.clone());
                                *control = Control::Restoration(recovery);
                                return Err(failure);
                            }
                            FailedOpenCleanup::Completed(report) => {
                                let cause = restoration_failure_cause(cause, source, &report);
                                return Err(LiveGenerationFailure {
                                    cause,
                                    state: Some(Box::new(ProviderSessionState::CleanupReported(
                                        report,
                                    ))),
                                });
                            }
                            FailedOpenCleanup::NotStarted => {
                                debug_assert_eq!(source, FailedOpenCauseSource::Independent);
                                return Err(cause.into());
                            }
                        }
                    }
                };
                generation
                    .observations
                    .lock()
                    .expect("generation observation lock")
                    .delivery = FailureDelivery::Retired;
                *control = next.control();
                *generation = next;
                generation.pending_events = Some((permit, events));
            }
            // Store the generation before awaiting startup: cancelling execute leaves
            // its worker tracked, so the next attempt waits for that same startup.
            let restored = generation.ready().await?;
            if restored != self.id {
                generation.pending_events.take();
                return Err(AgentError::Protocol("restored a different session".into()).into());
            }
            generation.publish_events();
        }
        if close_activity.has_changed().unwrap_or(true) || generation.stopped() {
            return Err(AgentError::Closed.into());
        }
        Ok(generation)
    }
}
impl<P: AcpProfile + Clone + Sync> ProviderSessionBackend for AcpSession<P> {
    fn hold_remembered_allows_for_review_hooks(&self, hold: bool) {
        self.factory
            .hold_remembered_allows
            .store(hold, Ordering::Release);
    }

    fn consult_remembered_allow(
        &self,
        id: &PermissionId,
    ) -> ProviderOperationFuture<'_, Option<PermissionAnswer>> {
        let id = id.clone();
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            {
                let generation = self.generation.lock().await;
                if generation.stopped() {
                    return Err(ProviderOperationFailure::new(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                    ));
                }
                enqueue(&generation.commands, Command::ConsultRemembered(id, sender)).map_err(
                    |error| ProviderOperationFailure::new(error, ProviderSessionState::Usable),
                )?;
            }
            match receiver.await {
                Ok(answer) => Ok(answer),
                Err(_) => Err(ProviderOperationFailure::new(
                    AgentError::Closed,
                    ProviderSessionState::CleanupRequired,
                )),
            }
        })
    }

    fn release_remembered_review(&self, id: &PermissionId) -> ProviderOperationFuture<'_, ()> {
        let id = id.clone();
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            {
                let generation = self.generation.lock().await;
                if generation.stopped() {
                    return Err(ProviderOperationFailure::new(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                    ));
                }
                enqueue(&generation.commands, Command::ReleaseConsult(id, sender)).map_err(
                    |error| ProviderOperationFailure::new(error, ProviderSessionState::Usable),
                )?;
            }
            receiver.await.unwrap_or_else(|_| {
                Err(ProviderOperationFailure::new(
                    AgentError::Closed,
                    ProviderSessionState::CleanupRequired,
                ))
            })
        })
    }

    fn set_model(
        &self,
        change: ModelChange,
        capabilities: EffectiveCapabilities,
    ) -> ProviderOperationFuture<'_, ModelChangeEffect> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            let commands = self
                .live_generation()
                .await
                .map_err(|error| {
                    ProviderOperationFailure::new(
                        error.cause,
                        ProviderSessionState::CleanupRequired,
                    )
                    .with_model_change_cause(ModelChangeCause::Interrupted)
                })?
                .commands
                .clone();
            enqueue(
                &commands,
                Command::SetModel(Box::new((change, capabilities.clone())), sender),
            )
            .map_err(|error| {
                ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired)
                    .with_model_change_cause(ModelChangeCause::Interrupted)
            })?;
            let effect = match receiver.await {
                Ok(result) => result?,
                Err(_) => {
                    return Err(ProviderOperationFailure::new(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                    )
                    .with_model_change_cause(ModelChangeCause::Interrupted));
                }
            };
            let mode = effect.approval_mode().ok_or_else(|| {
                ProviderOperationFailure::new(
                    AgentError::Protocol("model reply omitted mode".into()),
                    ProviderSessionState::CleanupRequired,
                )
                .with_model_change_cause(ModelChangeCause::ProviderAnswer)
            })?;
            self.factory
                .profile
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .retain_model_configuration(&capabilities, mode, effect.effort_level().cloned())
                .map_err(|error| {
                    ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired)
                        .with_model_change_cause(ModelChangeCause::ProviderAnswer)
                })?;
            *self
                .factory
                .capabilities
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = capabilities;
            Ok(effect)
        })
    }
    fn set_approval_mode(&self, mode: ApprovalMode) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            let commands = {
                let generation = self.live_generation().await.map_err(|error| {
                    ProviderOperationFailure::new(
                        error.cause,
                        ProviderSessionState::CleanupRequired,
                    )
                })?;
                generation.commands.clone()
            };
            enqueue(&commands, Command::SetApprovalMode(mode, sender)).map_err(|error| {
                ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired)
            })?;
            let outcome = receiver
                .await
                .unwrap_or(Err(AgentError::Closed))
                .map_err(|error| {
                    ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired)
                });
            if outcome.is_ok() {
                self.factory
                    .profile
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .change_approval_mode(self.id.as_str(), mode)
                    .map_err(|error| {
                        ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired)
                    })?;
            }
            outcome
        })
    }
    fn set_effort_level(&self, level: EffortLevel) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            let commands = {
                let generation = self.live_generation().await.map_err(|error| {
                    ProviderOperationFailure::new(
                        error.cause,
                        ProviderSessionState::CleanupRequired,
                    )
                })?;
                generation.commands.clone()
            };
            enqueue(&commands, Command::SetEffortLevel(level.clone(), sender)).map_err(
                |error| ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired),
            )?;
            let outcome = receiver
                .await
                .unwrap_or(Err(AgentError::Closed))
                .map_err(|error| {
                    // Refused while a turn or a permission is open: nothing
                    // was sent, and the session is as it was.
                    let state = if matches!(error, AgentError::Busy) {
                        ProviderSessionState::Usable
                    } else {
                        ProviderSessionState::CleanupRequired
                    };
                    ProviderOperationFailure::new(error, state)
                });
            // Verified: a restored connection selects the same level again.
            if outcome.is_ok() {
                self.factory
                    .profile
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .change_effort_level(self.id.as_str(), level)
                    .map_err(|error| {
                        ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired)
                    })?;
            }
            outcome
        })
    }
    fn supports_turn_cancel(&self) -> bool {
        true
    }
    fn cancel_turn(&self, turn: ExecutionId) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            let commands = {
                // A stopped generation has no active turn. Starting another
                // provider here would cancel nothing and admit a new process.
                let generation = self.generation.lock().await;
                if generation.stopped() {
                    return Err(ProviderOperationFailure::new(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                    ));
                }
                generation.commands.clone()
            };
            enqueue(&commands, Command::CancelTurn(turn, sender)).map_err(|error| {
                ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired)
            })?;
            receiver.await.unwrap_or(Err(ProviderOperationFailure::new(
                AgentError::Closed,
                ProviderSessionState::CleanupRequired,
            )))
        })
    }
    fn preview_group(&self) -> Option<watch::Receiver<u32>> {
        self.factory.preview_group.lock().ok()?.clone()
    }
    fn permission_authority(
        &self,
    ) -> Result<Option<PermissionAuthority>, PermissionAuthorityError> {
        self.factory.permission_authority.read()
    }
    fn operation_capabilities(&self) -> ProviderOperationCapabilities {
        *self.factory.operation_capabilities.borrow()
    }
    fn validate_input(
        &self,
        input: &ExecutionRequest,
        capabilities: &EffectiveCapabilities,
    ) -> Result<(), AgentError> {
        self.factory
            .profile
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .validate_execution(input, capabilities)?;
        fits_one_frame(&input.user_message, self.factory.config.max_frame_bytes)
    }
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            match self.live_generation().await {
                Ok(generation) => {
                    drop(generation);
                    Ok(())
                }
                Err(error) => Err(self.operation_failure(error).await),
            }
        })
    }
    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            // Subscribed before the context is made live, so a close at any
            // later moment is seen by the image read below.
            let closing = self.close_activity.subscribe();
            let (commands, observations) = {
                let generation = match self.live_generation().await {
                    Ok(generation) => generation,
                    Err(error) => {
                        let failure = self.operation_failure(error).await;
                        let (error, attachment) = failure.into_parts();
                        return ProviderExecutionReply::Finished(ExecutionReport::new(
                            None,
                            Some(error),
                            attachment,
                        ));
                    }
                };
                (generation.commands.clone(), generation.observations.clone())
            };
            // The generation lock is released: a stalled source must not hold
            // up steering, permission answers, or the next restoration. The
            // execution's deadline starts before file preparation; placement,
            // image reads and dispatch all spend the same budget.
            let execution_timeout = self.factory.config.execution_timeout;
            let clock = &*self.factory.config.clock;
            let deadline = execution_timeout.map(|limit| clock.now() + limit);
            let input = match self
                .prepared_input(input, &commands, closing.clone(), deadline)
                .await
            {
                Ok(input) => input,
                Err(failure) => return ProviderExecutionReply::Rejected(failure.into_error()),
            };
            let limit = deadline.map_or(IMAGE_READ_TIMEOUT, |deadline| {
                deadline
                    .saturating_duration_since(clock.now())
                    .min(IMAGE_READ_TIMEOUT)
            });
            let images = match self
                .images(&input.user_message, &commands, closing, limit)
                .await
            {
                Ok(images) => images,
                Err(error) => return ProviderExecutionReply::Rejected(error),
            };
            let prompt = DispatchedPrompt {
                input,
                images,
                deadline,
            };
            // A generation that stopped meanwhile has closed this queue, so the
            // request is refused rather than handed to a different process.
            if let Err(error) = enqueue(
                &commands,
                Command::ExecutionRequest(prompt, handoff, sender),
            ) {
                return ProviderExecutionReply::Rejected(error);
            }
            let result = receiver.await.unwrap_or_else(|_| {
                ProviderExecutionReply::Finished(ExecutionReport::new(
                    None,
                    Some(AgentError::Closed),
                    ProviderSessionState::CleanupRequired,
                ))
            });
            // The turn is already finished. Remember that a policy close must
            // not be restored. The agent owns the close, and names the refusal.
            if matches!(
                &result,
                ProviderExecutionReply::Finished(report)
                    if report.source() == ExecutionReportSource::PolicyStop
                        && matches!(
                            report.session_state(),
                            ProviderSessionState::CleanupRequired
                        )
            ) {
                self.policy_closed.store(true, Ordering::Release);
            }
            if let Err(error) = result.clone().into_result() {
                observations
                    .lock()
                    .expect("generation observation lock")
                    .operation_failure = Some(error);
            }
            result
        })
    }
    fn steer<'a>(
        &'a self,
        target: ExecutionId,
        input: ProviderInputFuture,
        capabilities: &'a EffectiveCapabilities,
        started: &'a (dyn Fn() + Send + Sync),
    ) -> ProviderOperationFuture<'a, SteeringOutcome> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            let closing = self.close_activity.subscribe();
            let commands = {
                let generation = self.generation.lock().await;
                if generation.stopped() {
                    started();
                    return Err(ProviderOperationFailure::new(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                    ));
                }
                generation.commands.clone()
            };
            // Read with the lock released and off the worker's task: the
            // active execution keeps being driven, and can finish, meanwhile.
            // The steering deadline starts here, before the read, so the whole
            // call is answered within it rather than within it twice over.
            let deadline = self.factory.config.clock.now() + RESPONSE_TIMEOUT;
            let input = self
                .prepared_input(input, &commands, closing.clone(), Some(deadline))
                .await
                .inspect_err(|_| started())?;
            let limit = deadline
                .saturating_duration_since(self.factory.config.clock.now())
                .min(IMAGE_READ_TIMEOUT);
            let images = self
                .images(&input.user_message, &commands, closing, limit)
                .await
                .map_err(|error| {
                    started();
                    let state = if error == AgentError::Closed {
                        ProviderSessionState::CleanupRequired
                    } else {
                        ProviderSessionState::Usable
                    };
                    ProviderOperationFailure::new(error, state)
                })?;
            let prompt = DispatchedPrompt {
                input,
                images,
                deadline: Some(deadline),
            };
            enqueue(
                &commands,
                Command::Steer(target, prompt, Box::new(capabilities.clone()), sender),
            )
            .map_err(|error| {
                started();
                ProviderOperationFailure::new(error, ProviderSessionState::Usable)
            })?;
            // The harness has the steer. The host may release what it held
            // until this handoff, before the response wait below.
            started();
            receiver.await.unwrap_or_else(|_| {
                Err(ProviderOperationFailure::new(
                    AgentError::SteeringUnconfirmed,
                    ProviderSessionState::CleanupRequired,
                ))
            })
        })
    }
    fn answer_question(&self, answer: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            {
                let generation = self.generation.lock().await;
                if generation.stopped() {
                    return Err(ProviderOperationFailure::new(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                    ));
                }
                enqueue(
                    &generation.commands,
                    Command::AnswerQuestion(answer, sender),
                )
                .map_err(|error| {
                    ProviderOperationFailure::new(error, ProviderSessionState::CleanupRequired)
                })?;
            }
            receiver.await.unwrap_or_else(|_| {
                Err(ProviderOperationFailure::new(
                    AgentError::Closed,
                    ProviderSessionState::CleanupRequired,
                ))
            })
        })
    }
    fn answer_permission(
        &self,
        answer: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            {
                let generation = self.generation.lock().await;
                if generation.stopped() {
                    return Err(ProviderOperationFailure::permission_answer(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                        PermissionSelectionState::Pending,
                    ));
                }
                enqueue(&generation.commands, Command::Answer(answer, sender)).map_err(
                    |error| {
                        ProviderOperationFailure::permission_answer(
                            error,
                            ProviderSessionState::Usable,
                            PermissionSelectionState::Pending,
                        )
                    },
                )?;
            }
            receiver.await.unwrap_or_else(|_| {
                Err(ProviderOperationFailure::permission_answer(
                    AgentError::Closed,
                    ProviderSessionState::CleanupRequired,
                    PermissionSelectionState::Unknown,
                ))
            })
        })
    }
    fn cancel_permission(
        &self,
        input: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async move {
            let (sender, receiver) = oneshot::channel();
            {
                let generation = self.generation.lock().await;
                if generation.stopped() {
                    return Err(ProviderOperationFailure::new(
                        AgentError::Closed,
                        ProviderSessionState::CleanupRequired,
                    ));
                }
                enqueue(
                    &generation.commands,
                    Command::CancelPermission(input, sender),
                )
                .map_err(|error| {
                    ProviderOperationFailure::new(error, ProviderSessionState::Usable)
                })?;
            }
            receiver.await.unwrap_or_else(|_| {
                Err(ProviderOperationFailure::new(
                    AgentError::Closed,
                    ProviderSessionState::CleanupRequired,
                ))
            })
        })
    }
    fn close(&self, request: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async move {
            enum CloseTarget {
                Generation(watch::Receiver<Option<Completion>>, Arc<ProcessCleanup>),
                Restoration(Arc<RestorationRecovery>),
            }
            let target = {
                let control = self.control.lock().expect("session control lock");
                self.close_activity.send_replace(());
                match &*control {
                    Control::Generation {
                        recovery,
                        close_requested,
                        completion,
                    } => {
                        close_requested.send_if_modified(|current| {
                            if current.is_none() {
                                *current = Some(request.clone());
                                true
                            } else {
                                false
                            }
                        });
                        CloseTarget::Generation(completion.clone(), recovery.clone())
                    }
                    Control::Restoration(recovery) => CloseTarget::Restoration(recovery.clone()),
                }
            };
            let (receiver, recovery) = match target {
                CloseTarget::Generation(receiver, recovery) => (receiver, recovery),
                CloseTarget::Restoration(recovery) => return recovery.retry().await,
            };
            let completed = match completion(receiver).await {
                Ok(completed) => completed,
                Err(error) => return CleanupReport::unconfirmed(error),
            };
            if completed.cleanup.is_confirmed() {
                return completed.cleanup;
            }
            let retry = recovery.retry_cleanup().await;
            completed.cleanup.with_resources(retry.resources().clone())
        })
    }
}
impl<P: AcpProfile + Clone> AcpSession<P> {
    /// Resolve delivery input without extending the owning operation's deadline.
    /// Physical placement and evidence remain the resolver's responsibility when
    /// this consumer is dropped on close or expiry.
    async fn prepared_input(
        &self,
        input: ProviderInputFuture,
        commands: &mpsc::Sender<Command>,
        mut closing: watch::Receiver<()>,
        deadline: Option<ClockInstant>,
    ) -> Result<ExecutionRequest, ProviderOperationFailure> {
        let clock = &*self.factory.config.clock;
        let refused = |error| ProviderOperationFailure::new(error, ProviderSessionState::Usable);
        // A resolver's diagnostic says nothing about the native connection.
        // Only this backend's close or channel observation can retire it.
        let context_closed = || {
            ProviderOperationFailure::new(AgentError::Closed, ProviderSessionState::CleanupRequired)
        };
        if closing.has_changed().unwrap_or(true) || commands.is_closed() {
            return Err(context_closed());
        }
        if deadline.is_some_and(|deadline| clock.now() >= deadline) {
            return Err(refused(AgentError::Deadline));
        }
        let preparation = async {
            tokio::select! { biased;
                result = input => result.map_err(refused),
                _ = tokio::task::unconstrained(closing.changed()) => Err(context_closed()),
                () = tokio::task::unconstrained(commands.closed()) => Err(context_closed()),
            }
        };
        let answer = match deadline {
            Some(deadline) => within(clock, deadline, preparation)
                .await
                .unwrap_or_else(|| Err(refused(AgentError::Deadline))),
            None => preparation.await,
        };
        let context_lost = closing.has_changed().unwrap_or(true) || commands.is_closed();
        match answer {
            // Keep a known source failure as the cause, even when independent
            // close evidence now requires cleanup. Diagnostics never retire it.
            Err(failure) if context_lost => Err(ProviderOperationFailure::new(
                failure.into_error(),
                ProviderSessionState::CleanupRequired,
            )),
            Err(failure) => Err(failure),
            Ok(_) if context_lost => Err(context_closed()),
            // A ready success cannot authorize dispatch after its budget.
            Ok(_) if deadline.is_some_and(|deadline| clock.now() >= deadline) => {
                Err(refused(AgentError::Deadline))
            }
            Ok(input) => Ok(input),
        }
    }
    /// The image blocks for `message`, read before its command is queued so
    /// the worker never waits on the injected source.
    ///
    /// The caller holds no lock. The read is abandoned, with
    /// [`AgentError::Closed`], when this context is closed or the generation
    /// behind `commands` stops for any reason (consumer loss and a failed
    /// process included), and it fails after `limit`. What could refuse the
    /// images outright is answered first, so nothing is read for a message
    /// that was never going to be sent; the worker repeats those checks when
    /// it dispatches.
    ///
    /// The session's share of in-flight encoded bytes is taken before the first
    /// read and travels with the blocks. A message that cannot have it is
    /// [`AgentError::Busy`], again with nothing read.
    async fn images(
        &self,
        message: &UserMessage,
        commands: &mpsc::Sender<Command>,
        mut closing: watch::Receiver<()>,
        limit: Duration,
    ) -> Result<ImageBlocks, AgentError> {
        if !message.images().is_empty() {
            if self.factory.config.images.is_none() {
                return Err(AgentError::ImageInputRefused(ImageInputRefusal::NotOffered));
            }
            let agent = self.operation_capabilities();
            if agent.negotiated && !agent.image_input {
                return Err(AgentError::ImageInputRefused(
                    ImageInputRefusal::AgentDoesNotAccept,
                ));
            }
        }
        let charge = self.charge_images(message)?;
        let stopped = async {
            tokio::select! {
                _ = closing.changed() => {}
                () = commands.closed() => {}
            }
        };
        let clock = &*self.factory.config.clock;
        let blocks = read_images(
            self.factory.config.images.as_deref(),
            message,
            clock.sleep_until(clock.now() + limit),
            stopped,
        )
        .await?;
        Ok(blocks.charged(charge))
    }
    /// This message's share of the bytes one session may hold outside the
    /// worker, taken before anything is read so a refusal costs no read.
    fn charge_images(
        &self,
        message: &UserMessage,
    ) -> Result<Option<OwnedSemaphorePermit>, AgentError> {
        let bytes = encoded_image_bytes(message);
        if bytes == 0 {
            return Ok(None);
        }
        self.image_budget
            .clone()
            .try_acquire_many_owned(bytes)
            .map(Some)
            .map_err(|_| AgentError::Busy)
    }
    async fn operation_failure(&self, failure: LiveGenerationFailure) -> ProviderOperationFailure {
        if let Some(state) = failure.state {
            return ProviderOperationFailure::new(failure.cause, *state);
        }
        let error = failure.cause;
        let generation = self.generation.lock().await;
        if let Some(recovery) = generation.restoration.as_ref() {
            return recovery.operation_failure(ProviderSessionState::CleanupRequired);
        }
        let completed = generation.completion.borrow().clone();
        let disposition = match completed {
            Some(completed) => {
                ProviderSessionState::CleanupReported(match generation.recovery.confirmed().await {
                    Some(outcome) => completed
                        .cleanup
                        .with_resources(ResourceCleanup::Confirmed(outcome)),
                    None => completed.cleanup,
                })
            }
            None if generation.stopped() => ProviderSessionState::CleanupRequired,
            None => ProviderSessionState::Usable,
        };
        ProviderOperationFailure::new(error, disposition)
    }
}

/// One user message on its way to the worker: already admitted, with its
/// images read and encoded, and with what is left of the deadline of the phase
/// that began before that read.
pub(crate) struct DispatchedPrompt {
    pub input: ExecutionRequest,
    pub images: ImageBlocks,
    /// When this phase must be finished. `None` only for an execution the host
    /// left unbounded in time; the frame's own write allowance may extend it.
    pub deadline: Option<ClockInstant>,
}

pub(crate) enum Command {
    SetModel(
        Box<(ModelChange, EffectiveCapabilities)>,
        oneshot::Sender<ProviderOperationResult<ModelChangeEffect>>,
    ),
    SetApprovalMode(ApprovalMode, oneshot::Sender<Result<(), AgentError>>),
    /// A reasoning effort level the application has already checked is offered.
    SetEffortLevel(EffortLevel, oneshot::Sender<Result<(), AgentError>>),
    /// Native steering for the identified execution with its admission binding.
    Steer(
        ExecutionId,
        DispatchedPrompt,
        Box<EffectiveCapabilities>,
        oneshot::Sender<ProviderOperationResult<SteeringOutcome>>,
    ),
    /// One prompt.
    ExecutionRequest(
        DispatchedPrompt,
        NativeExecutionHandoff,
        oneshot::Sender<ProviderExecutionReply>,
    ),
    CancelPermission(
        PermissionCancellationRequest,
        oneshot::Sender<ProviderOperationResult<PermissionCancellation>>,
    ),
    /// Cancel one active turn without closing the session.
    CancelTurn(ExecutionId, oneshot::Sender<ProviderOperationResult<()>>),
    /// An answer to one question the agent asked.
    AnswerQuestion(QuestionAnswer, oneshot::Sender<ProviderOperationResult<()>>),
    Answer(
        PermissionAnswer,
        oneshot::Sender<ProviderOperationResult<PermissionResolution>>,
    ),
    /// Read a remembered rule after permission-review hooks have allowed the
    /// tool. The worker does not send the answer; the caller does, and only
    /// when this returns one.
    ConsultRemembered(PermissionId, oneshot::Sender<Option<PermissionAnswer>>),
    /// The hooks allowed the tool and no rule answered it. The deadline may
    /// run, and the waiting notice is published.
    ReleaseConsult(PermissionId, oneshot::Sender<ProviderOperationResult<()>>),
}
#[derive(Clone)]
pub(crate) struct Completion {
    pub cleanup: CleanupReport,
    pub failure: Option<AgentError>,
    pub failure_cause: ObservationFailureCause,
}

struct EventStream {
    receiver: EventReceiver,
    completion: watch::Receiver<Option<Completion>>,
    exhausted: bool,
    observations: Arc<ControlMutex<GenerationObservations>>,
}
impl EventStream {
    async fn next(&mut self) -> Result<Option<ExecutionEvent>, ObservationFailure> {
        if self.exhausted {
            return Ok(None);
        }
        if let Some(event) = self.receiver.recv().await {
            return Ok(Some(event));
        }
        self.exhausted = true;
        match self.completion.borrow().as_ref() {
            Some(Completion {
                failure: Some(error),
                failure_cause,
                ..
            }) => {
                let mut observations = self
                    .observations
                    .lock()
                    .expect("generation observation lock");
                if observations.delivery == FailureDelivery::Retired {
                    Ok(None)
                } else {
                    observations.delivery = FailureDelivery::Reported;
                    Err(ObservationFailure::new(error.clone(), *failure_cause))
                }
            }
            Some(_) => Ok(None),
            None => Err(ObservationFailure::new(
                AgentError::CleanupUncertain,
                ObservationFailureCause::ExecutionFailed,
            )),
        }
    }
}
/// One public reader drains each process generation in order. A previously
/// exhausted reader becomes usable again after execute restores the session.
struct Events {
    current: Option<EventStream>,
    queued: mpsc::Receiver<EventStream>,
}
impl ExecutionEventStream for Events {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async move {
            loop {
                if let Some(current) = &mut self.current {
                    if let Some(event) = current.next().await? {
                        return Ok(Some(event));
                    }
                }
                match self.queued.try_recv() {
                    Ok(next) => self.current = Some(next),
                    Err(_) => return Ok(None),
                }
            }
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/acp/sessions/launch_capabilities.rs"]
mod launch_capabilities_tests;
#[cfg(test)]
#[path = "../../../../tests/infrastructure/acp/sessions/restoration_recovery.rs"]
mod restoration_recovery_tests;
#[cfg(test)]
#[path = "../../../../tests/infrastructure/acp/sessions/startup_control.rs"]
mod startup_control_tests;

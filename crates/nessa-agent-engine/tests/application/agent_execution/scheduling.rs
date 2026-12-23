//! Deterministic invocation admission, dispatch, steering, and cleanup interleavings.
//! Retry tests share these gated providers through the retries module.
use nessa_agent_engine::agent_execution::providers::HarnessHostIdentity;
use nessa_agent_engine::agent_execution::providers::NativeExecutionHandoff;
use nessa_agent_engine::agent_execution::providers::{ProviderOpenFuture, ProviderOpenRequest};
mod host_context;
mod retries;
use super::{agents::MemoryStorage, support::*};
use nessa_agent_engine::agent_execution::hooks::{HookError, InvocationContext, InvocationHook};
use std::{future::Future, sync::atomic::AtomicBool, time::Duration};
use tokio::sync::{mpsc, oneshot, watch, Notify};

struct Started {
    id: ExecutionId,
    release: oneshot::Sender<Result<ExecutionOutcome, AgentError>>,
    /// The session's observation stream, for a test to report what the
    /// running turn does before it is released. Weak, so close still ends
    /// the stream by dropping the backend's sender.
    events: Option<mpsc::WeakUnboundedSender<ExecutionEvent>>,
    caller: Option<&'static str>,
}
struct GatedProvider {
    started: mpsc::UnboundedSender<Started>,
    steering: Result<SteeringOutcome, AgentError>,
    steered: Mutex<Vec<(ExecutionId, ExecutionRequest)>>,
    saved_before_steering: Mutex<Vec<InvocationRecord>>,
    storage: MemoryStorage,
    closed: AtomicUsize,
    closed_for: Mutex<Vec<Option<&'static str>>>,
    steering_wait: Mutex<Option<oneshot::Receiver<()>>>,
    steering_started: Notify,
    /// Parked before the steer is recorded, so a test can see the save
    /// check still holding whatever it kept.
    hold_before_handoff: Mutex<Option<oneshot::Receiver<()>>>,
    entered_before_handoff: Notify,
    /// Panic in `steer` before `started`, so cleanup is the only wait left.
    panic_before_started: AtomicBool,
    /// Park `close` after it has begun, so a test can see cleanup still waiting.
    close_hold: Mutex<Option<oneshot::Receiver<()>>>,
    close_entered: Notify,
}
struct GatedBackend {
    provider: Arc<GatedProvider>,
    events: Mutex<Option<mpsc::UnboundedSender<ExecutionEvent>>>,
    closing: watch::Sender<bool>,
}
struct Events(mpsc::UnboundedReceiver<ExecutionEvent>);
impl ExecutionEventStream for Events {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async { Ok(self.0.recv().await) })
    }
}
struct GatedFactory(Arc<GatedProvider>);
impl AgentProvider for GatedFactory {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    /// Ask, so a grant's checked turn may be sent here.
    fn approval_mode(
        &self,
    ) -> Option<nessa_agent_engine::agent_execution::providers::ApprovalMode> {
        Some(nessa_agent_engine::agent_execution::providers::ApprovalMode::Ask)
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("gated", "fixture", "tests").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async move {
            let (sender, receiver) = mpsc::unbounded_channel();
            let (closing, _) = watch::channel(false);
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    ExecutionSessionId::new("provider").unwrap(),
                    Arc::new(GatedBackend {
                        provider: self.0.clone(),
                        events: Mutex::new(Some(sender)),
                        closing,
                    }),
                    capabilities(),
                ),
                events: Box::new(Events(receiver)),
            })
        })
    }
}
impl ProviderSessionBackend for GatedBackend {
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async move {
            let input = match input.await {
                Ok(input) => input,
                Err(error) => return ProviderExecutionReply::Rejected(error),
            };
            if let Err(error) = handoff() {
                return ProviderExecutionReply::Rejected(error);
            }

            let result: Result<ExecutionOutcome, AgentError> = {
                async move {
                    let (release, wait) = oneshot::channel();
                    self.provider
                        .started
                        .send(Started {
                            id: input.execution_id.clone(),
                            release,
                            events: self
                                .events
                                .lock()
                                .unwrap()
                                .as_ref()
                                .map(mpsc::UnboundedSender::downgrade),
                            caller: host_context::caller(),
                        })
                        .unwrap();
                    let mut closing = self.closing.subscribe();
                    let result = if *closing.borrow() {
                        Ok(ExecutionOutcome::Cancelled)
                    } else {
                        tokio::select! {
                            result = wait => result.unwrap_or(Err(AgentError::Closed)),
                            _ = closing.changed() => Ok(ExecutionOutcome::Cancelled),
                        }
                    };
                    if let Ok(outcome) = &result {
                        if let Some(sender) = self.events.lock().unwrap().as_ref() {
                            sender
                                .send(ExecutionEvent::new(
                                    input.execution_id,
                                    ExecutionUpdate::Finished(*outcome),
                                ))
                                .unwrap();
                        }
                    } else {
                        self.events.lock().unwrap().take();
                    }
                    result
                }
            }
            .await;
            ProviderExecutionReply::Finished(ExecutionReport::new(
                Some(result),
                None,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn steer<'a>(
        &'a self,
        target: ExecutionId,
        input: ProviderInputFuture,
        _capabilities: &'a EffectiveCapabilities,
        started: &'a (dyn Fn() + Send + Sync),
    ) -> ProviderOperationFuture<'a, SteeringOutcome> {
        Box::pin(async move {
            let input = input.await.map_err(|error| {
                started();
                ProviderOperationFailure::new(error, ProviderSessionState::Usable)
            })?;
            let result: Result<SteeringOutcome, AgentError> = {
                async move {
                    if self.provider.panic_before_started.load(Ordering::SeqCst) {
                        panic!("native steer panicked before the provider took it");
                    }
                    let hold = self.provider.hold_before_handoff.lock().unwrap().take();
                    if let Some(hold) = hold {
                        self.provider.entered_before_handoff.notify_one();
                        let _ = hold.await;
                    }
                    let saved = self.provider.storage.snapshot();
                    let record = saved
                        .invocations
                        .iter()
                        .find(|record| record.request.execution_id == input.execution_id)
                        .expect("input persisted before provider steering");
                    self.provider
                        .saved_before_steering
                        .lock()
                        .unwrap()
                        .push(record.clone());
                    self.provider.steered.lock().unwrap().push((target, input));
                    // The fixture has the steer. Release what the host held
                    // until this handoff, then wait for the response.
                    started();
                    let wait = self.provider.steering_wait.lock().unwrap().take();
                    self.provider.steering_started.notify_one();
                    if let Some(wait) = wait {
                        let _ = wait.await;
                    }
                    self.provider.steering.clone()
                }
            }
            .await;
            result
                .map_err(|error| ProviderOperationFailure::new(error, ProviderSessionState::Usable))
        })
    }
    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::Unsupported("this fixture asks nothing".into()),
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_permission(
        &self,
        _: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn cancel_permission(
        &self,
        _: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::StalePermission,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn close(&self, _: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async move {
            let hold = self.provider.close_hold.lock().unwrap().take();
            if let Some(hold) = hold {
                self.provider.close_entered.notify_one();
                let _ = hold.await;
            }
            let result: Result<CloseOutcome, AgentError> = {
                async move {
                    self.provider
                        .closed_for
                        .lock()
                        .unwrap()
                        .push(host_context::caller());
                    self.provider.closed.fetch_add(1, Ordering::SeqCst);
                    self.closing.send_replace(true);
                    // Closing the stream lets execution settle even before its Finished observation.
                    self.events.lock().unwrap().take();
                    Ok(CloseOutcome { forced: false })
                }
            }
            .await;
            match result {
                Ok(outcome) => CleanupReport::confirmed(outcome),
                Err(error) => CleanupReport::unconfirmed(error),
            }
        })
    }
}
async fn within<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), future)
        .await
        .expect("deterministic gate completed")
}
fn gated(
    steering: Result<SteeringOutcome, AgentError>,
) -> (Arc<GatedProvider>, mpsc::UnboundedReceiver<Started>) {
    let (started, receiver) = mpsc::unbounded_channel();
    let provider = Arc::new(GatedProvider {
        started,
        steering,
        steered: Mutex::new(Vec::new()),
        saved_before_steering: Mutex::new(Vec::new()),
        storage: MemoryStorage::default(),
        closed: AtomicUsize::new(0),
        closed_for: Mutex::default(),
        steering_wait: Mutex::new(None),
        steering_started: Notify::new(),
        hold_before_handoff: Mutex::new(None),
        entered_before_handoff: Notify::new(),
        panic_before_started: AtomicBool::new(false),
        close_hold: Mutex::new(None),
        close_entered: Notify::new(),
    });
    (provider, receiver)
}
async fn fixture(
    steering: Result<SteeringOutcome, AgentError>,
) -> (
    Agent,
    MemoryStorage,
    Arc<GatedProvider>,
    mpsc::UnboundedReceiver<Started>,
) {
    let (provider, receiver) = gated(steering);
    let storage = provider.storage.clone();
    let agent = attached_agent(
        Arc::new(GatedFactory(provider.clone())),
        storage.manager().await,
    )
    .await
    .unwrap();
    (agent, storage, provider, receiver)
}
fn request(id: &str) -> ExecutionRequest {
    ExecutionRequest {
        execution_id: ExecutionId::new(id).unwrap(),
        user_message: UserMessage::text_only(PromptText::new(format!("input {id}")).unwrap()),
        estimated_input_tokens: 1,
        reserved_output_tokens: 10,
    }
}
fn actor() -> ActionContext {
    ActionContext::new("user", "surface", "submission").unwrap()
}
async fn started(receiver: &mut mpsc::UnboundedReceiver<Started>, id: &str) -> Started {
    let started = within(receiver.recv()).await.unwrap();
    assert_eq!(started.id.as_str(), id);
    started
}
fn complete(started: Started) {
    started
        .release
        .send(Ok(ExecutionOutcome::Completed))
        .unwrap();
}
fn record(storage: &MemoryStorage, id: &str) -> InvocationRecord {
    storage
        .snapshot()
        .invocations
        .into_iter()
        .find(|record| record.request.execution_id.as_str() == id)
        .unwrap()
}
fn assert_lifecycle(record: &InvocationRecord, kind: InvocationKind) {
    assert_eq!(record.result, Some(Ok(ExecutionOutcome::Completed)));
    assert_eq!(
        record
            .scheduling
            .iter()
            .map(|event| (event.before, event.stage, event.cause))
            .collect::<Vec<_>>(),
        vec![
            (None, InvocationStage::Queued, SchedulingCause::Submitted),
            (
                Some(InvocationStage::Queued),
                InvocationStage::Running,
                SchedulingCause::Dispatched
            ),
            (
                Some(InvocationStage::Running),
                InvocationStage::Settled,
                SchedulingCause::ExecutionSettled
            ),
        ]
    );
    assert!(record.scheduling.iter().all(|event| event.kind == kind));
    assert_eq!(record.scheduling[0].actor, Some(actor()));
    assert!(record.scheduling[1..]
        .iter()
        .all(|event| event.actor.is_none()));
}

#[tokio::test]
async fn scheduling_fifo_across_clones_and_steering_priority_keep_saved_admission_order() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let first = agent
        .enqueue(request("first"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "first").await;
    assert_eq!(
        agent
            .invoke(request("busy"), Submitter::owner(actor()))
            .await,
        Err(AgentError::Busy)
    );
    let clone = agent.clone();
    let ordinary_one = clone
        .enqueue(request("ordinary-1"), Submitter::owner(actor()))
        .await
        .unwrap();
    let steering_one = agent
        .enqueue_steering(request("steering-1"), Submitter::owner(actor()))
        .await
        .unwrap();
    let ordinary_two = agent
        .enqueue(request("ordinary-2"), Submitter::owner(actor()))
        .await
        .unwrap();
    let steering_two = clone
        .enqueue_steering(request("steering-2"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(ordinary_one.id().as_str(), "ordinary-1");
    assert_eq!(record(&storage, "ordinary-1").scheduling.len(), 1);
    assert_eq!(
        storage
            .snapshot()
            .invocations
            .iter()
            .map(|record| record.request.execution_id.as_str())
            .collect::<Vec<_>>(),
        [
            "first",
            "ordinary-1",
            "steering-1",
            "ordinary-2",
            "steering-2"
        ]
    );
    complete(running);
    assert_eq!(within(first.wait()).await, Ok(ExecutionOutcome::Completed));
    for (id, receipt, kind) in [
        ("steering-1", steering_one, InvocationKind::Steering),
        ("steering-2", steering_two, InvocationKind::Steering),
        ("ordinary-1", ordinary_one, InvocationKind::Queued),
        ("ordinary-2", ordinary_two, InvocationKind::Queued),
    ] {
        complete(started(&mut calls, id).await);
        assert_eq!(
            within(receipt.wait()).await,
            Ok(ExecutionOutcome::Completed)
        );
        assert_lifecycle(&record(&storage, id), kind);
    }
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_native_injection_saves_input_and_correlates_with_active_execution() {
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let first = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let injected = agent
        .steer(request("correction"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert!(
        matches!(injected, SteeringDelivery::Injected { target, .. } if target.as_str() == "active")
    );
    assert_eq!(provider.steered.lock().unwrap()[0].0.as_str(), "active");
    let before = provider.saved_before_steering.lock().unwrap()[0].clone();
    assert_eq!(before.actor, actor());
    assert_eq!(
        before.request.user_message,
        request("correction").user_message
    );
    assert_eq!(before.scheduling.len(), 1);
    assert_eq!(before.target_event_offset, Some(0));
    let correction = record(&storage, "correction");
    assert_eq!(correction.target_event_offset, Some(0));
    assert_eq!(correction.result, None);
    assert!(correction.events.is_empty());
    let mut snapshot = storage.snapshot();
    let id = &correction.request.execution_id;
    let index = snapshot
        .invocations
        .iter()
        .position(|record| &record.request.execution_id == id)
        .unwrap();
    for acknowledgement in [
        SubmissionAcknowledgement::Pending,
        SubmissionAcknowledgement::Failed {
            audit: Some(AgentError::AuditFailure),
            storage: None,
        },
    ] {
        snapshot.invocations[index].acknowledgement = acknowledgement;
        snapshot.invocations[index].scheduling[0].at_ms = Some(10);
        snapshot.invocations[index].scheduling[1].at_ms = Some(20);
        assert_eq!(
            snapshot.submission_effect(id).unwrap().unwrap().1,
            SubmissionEffect::Injected {
                target: &request("active").execution_id,
                at_ms: Some(20),
            }
        );
    }
    snapshot.invocations[index].scheduling[1].at_ms = None;
    assert!(matches!(
        snapshot.submission_effect(id).unwrap().unwrap().1,
        SubmissionEffect::Injected { at_ms: None, .. }
    ));
    let transition = &correction.scheduling[1];
    assert_eq!(transition.target.as_ref().unwrap().as_str(), "active");
    assert_eq!(transition.before, Some(InvocationStage::Queued));
    assert_eq!(transition.stage, InvocationStage::Injected);
    assert_eq!(transition.cause, SchedulingCause::SteeringInjected);
    assert_eq!(transition.actor, None);
    complete(running);
    within(first.wait()).await.unwrap();
    assert!(calls.try_recv().is_err());
    assert_eq!(
        record(&storage, "active").events[0].execution_id().as_str(),
        "active"
    );
    agent.close(close_action()).await.unwrap();
}

/// The host's check runs after the input is saved and before the provider is
/// asked. A refusal leaves the provider uncalled.
struct RefuseSaved {
    saved_before_injection: Mutex<bool>,
    provider: Arc<GatedProvider>,
}

impl AfterSaveCheck for RefuseSaved {
    fn after_save<'a>(
        &'a self,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + 'a>> {
        Box::pin(async move {
            let snapshot = self.provider.storage.snapshot();
            let saved = snapshot
                .invocations
                .iter()
                .any(|record| record.request.execution_id.as_str() == "correction");
            *self.saved_before_injection.lock().unwrap() = saved;
            assert!(
                self.provider.steered.lock().unwrap().is_empty(),
                "the provider was asked before the saved turn was re-checked"
            );
            Err(AfterSaveRefusal::Refused)
        })
    }
}

#[tokio::test]
async fn scheduling_a_refused_save_check_is_not_injected() {
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let first = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let check = Arc::new(RefuseSaved {
        saved_before_injection: Mutex::new(false),
        provider: Arc::clone(&provider),
    });
    let refused = agent
        .steer(
            request("correction"),
            Submitter::owner(actor()).with_after_save(check.clone()),
        )
        .await;
    match refused {
        Err(AgentError::RefusedAfterSave) => {}
        Err(error) => panic!("steer refused as {error:?}"),
        Ok(_) => panic!("steer injected a turn the save check refused"),
    }
    assert!(*check.saved_before_injection.lock().unwrap());
    assert!(provider.steered.lock().unwrap().is_empty());
    assert_eq!(
        record(&storage, "correction").result,
        Some(Err(AgentError::RefusedAfterSave))
    );
    assert_eq!(
        storage
            .snapshot()
            .submission_effect(&request("correction").execution_id)
            .unwrap()
            .unwrap()
            .1,
        SubmissionEffect::NotDelivered
    );
    complete(running);
    within(first.wait()).await.unwrap();
    agent.close(close_action()).await.unwrap();
}

/// The check keeps what it held through the save until the provider has the
/// steer, and releases it while the provider is still waiting to answer.
struct ReleaseOnHandoff {
    released: AtomicBool,
}

impl AfterSaveCheck for ReleaseOnHandoff {
    fn after_save<'a>(
        &'a self,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + 'a>> {
        Box::pin(async { Ok(()) })
    }

    fn provider_operation_started(&self) {
        self.released.store(true, Ordering::SeqCst);
    }
}

#[tokio::test]
async fn scheduling_a_saved_check_releases_when_the_provider_takes_the_steer() {
    let (agent, _storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let (hold_sender, hold) = oneshot::channel();
    *provider.hold_before_handoff.lock().unwrap() = Some(hold);
    let (wait_sender, wait) = oneshot::channel();
    *provider.steering_wait.lock().unwrap() = Some(wait);
    let first = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let check = Arc::new(ReleaseOnHandoff {
        released: AtomicBool::new(false),
    });
    let mut steer = Box::pin(agent.steer(
        request("correction"),
        Submitter::owner(actor()).with_after_save(check.clone()),
    ));
    tokio::select! {
        _ = provider.entered_before_handoff.notified() => {}
        _ = &mut steer => panic!("steer finished before the provider took it"),
    }
    assert!(
        !check.released.load(Ordering::SeqCst),
        "the save check released before the provider took the steer"
    );
    hold_sender.send(()).unwrap();
    tokio::select! {
        _ = provider.steering_started.notified() => {}
        _ = &mut steer => panic!("steer finished as the provider took it"),
    }
    assert!(check.released.load(Ordering::SeqCst));
    assert_eq!(provider.steered.lock().unwrap().len(), 1);
    tokio::select! {
        _ = &mut steer => panic!("steer finished during the response wait"),
        () = tokio::time::sleep(Duration::from_millis(30)) => {}
    }
    wait_sender.send(()).unwrap();
    match within(&mut steer).await {
        Ok(SteeringDelivery::Injected { .. }) => {}
        Ok(SteeringDelivery::Queued(_)) => panic!("steer queued instead of injecting"),
        Err(error) => panic!("steer failed: {error}"),
    }
    complete(running);
    within(first.wait()).await.unwrap();
    agent.close(close_action()).await.unwrap();
}

/// The save check stands in for the grant permit an unshare has to take.
/// It keeps that permit until the provider operation starts.
struct HoldForUnshare {
    gate: Arc<tokio::sync::Mutex<()>>,
    permit: Mutex<Option<tokio::sync::OwnedMutexGuard<()>>>,
    released: AtomicBool,
}

impl AfterSaveCheck for HoldForUnshare {
    fn after_save<'a>(
        &'a self,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + 'a>> {
        Box::pin(async move {
            let permit = Arc::clone(&self.gate).lock_owned().await;
            *self.permit.lock().unwrap() = Some(permit);
            Ok(())
        })
    }

    fn provider_operation_started(&self) {
        drop(self.permit.lock().unwrap().take());
        self.released.store(true, Ordering::SeqCst);
    }
}

/// A native steer that panics before the provider calls `started` releases
/// the save check before cleanup waits. An unshare of that grant, which
/// needs the same permit, proceeds while cleanup is still blocked.
#[tokio::test]
async fn scheduling_a_panicked_native_steer_does_not_block_unshare() {
    let (agent, _storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    provider.panic_before_started.store(true, Ordering::SeqCst);
    let (close_release, close_hold) = oneshot::channel();
    *provider.close_hold.lock().unwrap() = Some(close_hold);
    let first = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let gate = Arc::new(tokio::sync::Mutex::new(()));
    let check = Arc::new(HoldForUnshare {
        gate: Arc::clone(&gate),
        permit: Mutex::new(None),
        released: AtomicBool::new(false),
    });
    let mut steer = Box::pin(agent.steer(
        request("correction"),
        Submitter::owner(actor()).with_after_save(check.clone()),
    ));
    within(async {
        tokio::select! {
            _ = provider.close_entered.notified() => {}
            _ = &mut steer => panic!("steer finished before cleanup began"),
        }
    })
    .await;
    assert!(
        check.released.load(Ordering::SeqCst),
        "the save check still held its permit when cleanup began"
    );
    assert_eq!(provider.closed.load(Ordering::SeqCst), 0);
    let unshare = tokio::time::timeout(Duration::from_millis(200), gate.lock()).await;
    assert!(
        unshare.is_ok(),
        "unshare blocked while the panicked steer's cleanup waited"
    );
    drop(unshare);
    close_release.send(()).unwrap();
    match within(&mut steer).await {
        Err(AgentError::Protocol(message)) if message == "steering delivery panicked" => {}
        Ok(_) => panic!("a panicked steer was delivered"),
        Err(error) => panic!("steer failed as {error}"),
    }
    assert_eq!(provider.closed.load(Ordering::SeqCst), 1);
    assert!(provider.steered.lock().unwrap().is_empty());
    // Cleanup already closed the provider, which cancels the running turn.
    let _ = running.release.send(Ok(ExecutionOutcome::Completed));
    within(first.wait()).await.unwrap();
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_unsupported_and_ambiguous_steering_are_never_replayed() {
    for error in [
        AgentError::Unsupported("native steering".into()),
        AgentError::Deadline,
        AgentError::Transport("uncertain reply".into()),
    ] {
        let (agent, storage, provider, mut calls) = fixture(Err(error.clone())).await;
        let first = agent
            .enqueue(request("active"), Submitter::owner(actor()))
            .await
            .unwrap();
        let running = started(&mut calls, "active").await;
        let pending = agent
            .enqueue(request("pending"), Submitter::owner(actor()))
            .await
            .unwrap();
        assert!(
            matches!(agent.steer(request("correction"), Submitter::owner(actor())).await, Err(actual) if actual == error)
        );
        assert_eq!(provider.steered.lock().unwrap().len(), 1);
        assert_eq!(
            record(&storage, "correction").result,
            Some(Err(error.clone()))
        );
        complete(running);
        within(first.wait()).await.unwrap();
        assert_eq!(
            storage
                .snapshot()
                .submission_effect(&request("correction").execution_id)
                .unwrap()
                .unwrap()
                .1,
            SubmissionEffect::Unconfirmed
        );
        // Every rejection in this fixture explicitly reports a usable provider.
        // Diagnostic wording cannot cancel unrelated waiting input.
        complete(started(&mut calls, "pending").await);
        within(pending.wait()).await.unwrap();
        // A later explicit receipt proves no ambiguous input was replayed.
        let next = agent
            .enqueue(request("explicit"), Submitter::owner(actor()))
            .await
            .unwrap();
        complete(started(&mut calls, "explicit").await);
        within(next.wait()).await.unwrap();
        assert!(calls.try_recv().is_err());
        agent.close(close_action()).await.unwrap();
    }
}

#[tokio::test]
async fn scheduling_idle_and_prompt_required_steering_run_at_next_boundary() {
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::PromptRequired)).await;
    let SteeringDelivery::Queued(first) = agent
        .steer(request("idle"), Submitter::owner(actor()))
        .await
        .unwrap()
    else {
        panic!("idle input must queue")
    };
    let running = started(&mut calls, "idle").await;
    assert!(provider.steered.lock().unwrap().is_empty());
    let ordinary = agent
        .enqueue(request("ordinary"), Submitter::owner(actor()))
        .await
        .unwrap();
    let SteeringDelivery::Queued(correction) = agent
        .steer(request("correction"), Submitter::owner(actor()))
        .await
        .unwrap()
    else {
        panic!("unconsumed input must queue")
    };
    complete(running);
    within(first.wait()).await.unwrap();
    complete(started(&mut calls, "correction").await);
    within(correction.wait()).await.unwrap();
    assert_lifecycle(&record(&storage, "correction"), InvocationKind::Steering);
    let mut snapshot = storage.snapshot();
    let id = &request("correction").execution_id;
    let index = snapshot
        .invocations
        .iter()
        .position(|record| &record.request.execution_id == id)
        .unwrap();
    let submitted = snapshot.invocations[index].scheduling[0].at_ms.unwrap();
    for acknowledgement in [
        SubmissionAcknowledgement::Pending,
        SubmissionAcknowledgement::Failed {
            audit: Some(AgentError::AuditFailure),
            storage: None,
        },
    ] {
        snapshot.invocations[index].acknowledgement = acknowledgement;
        assert_eq!(
            snapshot.submission_effect(id).unwrap().unwrap().1,
            SubmissionEffect::QueueAdmitted {
                at_ms: Some(submitted)
            }
        );
    }
    snapshot.invocations[index].scheduling[0].at_ms = None;
    assert_eq!(
        snapshot.submission_effect(id).unwrap().unwrap().1,
        SubmissionEffect::QueueAdmitted { at_ms: None }
    );
    snapshot
        .queue_history
        .retain(|entry| entry.mutation.id() != Some(id));
    assert_eq!(
        snapshot.submission_effect(id).unwrap().unwrap().1,
        SubmissionEffect::Unconfirmed
    );
    assert!(record(&storage, "correction")
        .scheduling
        .iter()
        .all(|event| event.target.as_ref().unwrap().as_str() == "idle"));
    complete(started(&mut calls, "ordinary").await);
    within(ordinary.wait()).await.unwrap();
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_close_cancels_pending_with_attribution_without_dispatching_it() {
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let _running = started(&mut calls, "active").await;
    let ordinary = agent
        .enqueue(request("ordinary"), Submitter::owner(actor()))
        .await
        .unwrap();
    let steering = agent
        .enqueue_steering(request("steering"), Submitter::owner(actor()))
        .await
        .unwrap();
    within(agent.clone().close(close_action())).await.unwrap();
    assert_eq!(within(active.wait()).await, Ok(ExecutionOutcome::Cancelled));
    for (id, ticket) in [("ordinary", ordinary), ("steering", steering)] {
        assert_eq!(within(ticket.wait()).await, Err(AgentError::Closed));
        let saved = record(&storage, id);
        assert_eq!(saved.result, None);
        assert_eq!(saved.scheduling.len(), 2);
        let event = &saved.scheduling[1];
        assert_eq!(event.before, Some(InvocationStage::Queued));
        assert_eq!(event.stage, InvocationStage::Cancelled);
        assert_eq!(event.cause, SchedulingCause::SessionClosed);
        assert_eq!(event.actor, Some(close_action()));
    }
    assert_eq!(provider.closed.load(Ordering::SeqCst), 1);
    assert!(calls.try_recv().is_err());
}

#[tokio::test]
async fn scheduling_dropped_receipt_and_agent_clone_do_not_abandon_execution_or_evidence() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let clone = agent.clone();
    let dropped = clone
        .enqueue(request("dropped"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "dropped").await;
    drop(dropped);
    drop(clone);
    let barrier = agent
        .enqueue(request("barrier"), Submitter::owner(actor()))
        .await
        .unwrap();
    complete(running);
    complete(started(&mut calls, "barrier").await);
    within(barrier.wait()).await.unwrap();
    assert_lifecycle(&record(&storage, "dropped"), InvocationKind::Queued);
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_failed_admission_save_allows_retry_without_losing_identity() {
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    storage.fail_next();
    assert!(matches!(
        agent
            .enqueue(request("retry"), Submitter::owner(actor()))
            .await,
        Err(AgentError::Storage(StorageError::Io(_)))
    ));
    assert!(storage.snapshot().invocations.is_empty());
    assert!(calls.try_recv().is_err());
    let retry = agent
        .enqueue(request("retry"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "retry").await;
    storage.fail_next();
    assert!(matches!(
        agent
            .steer(request("unsaved-steering"), Submitter::owner(actor()))
            .await,
        Err(AgentError::Storage(StorageError::Io(_)))
    ));
    assert!(provider.steered.lock().unwrap().is_empty());
    complete(running);
    within(retry.wait()).await.unwrap();
    assert_eq!(storage.snapshot().invocations.len(), 1);
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_provider_failure_cancels_remainder_with_automatic_cause() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let pending = agent
        .enqueue(request("pending"), Submitter::owner(actor()))
        .await
        .unwrap();
    running
        .release
        .send(Err(AgentError::Transport("broken".into())))
        .unwrap();
    assert_eq!(
        within(active.wait()).await,
        Err(AgentError::Transport("broken".into()))
    );
    assert_eq!(within(pending.wait()).await, Err(AgentError::Closed));
    let pending = record(&storage, "pending");
    let transition = pending.scheduling.last().unwrap();
    assert_eq!(transition.stage, InvocationStage::Cancelled);
    assert_eq!(transition.cause, SchedulingCause::RunnerStopped);
    assert_eq!(transition.actor, None);
    assert!(calls.try_recv().is_err());
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_capacity_counts_only_pending_and_retry_preserves_evidence() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let _running = started(&mut calls, "active").await;
    let mut pending = Vec::new();
    for index in 0..64 {
        pending.push(
            agent
                .enqueue(
                    request(&format!("pending-{index}")),
                    Submitter::owner(actor()),
                )
                .await
                .unwrap(),
        );
    }
    assert!(matches!(
        agent
            .enqueue(request("overflow"), Submitter::owner(actor()))
            .await,
        Err(AgentError::Scheduling(SchedulingError::Full))
    ));
    let retried = agent
        .enqueue(request("pending-0"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(retried.id().as_str(), "pending-0");
    assert_eq!(storage.snapshot().invocations.len(), 65);
    within(agent.close(close_action())).await.unwrap();
    assert_eq!(within(active.wait()).await, Ok(ExecutionOutcome::Cancelled));
    for receipt in pending {
        assert_eq!(within(receipt.wait()).await, Err(AgentError::Closed));
    }
    assert!(calls.try_recv().is_err());
}

#[tokio::test]
async fn scheduling_failed_dispatch_save_retains_attempt_and_stops_remaining_work() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let failed = agent
        .enqueue(request("failed"), Submitter::owner(actor()))
        .await
        .unwrap();
    let pending = agent
        .enqueue(request("pending"), Submitter::owner(actor()))
        .await
        .unwrap();
    storage.fail_scheduling("failed", InvocationStage::Running);
    complete(running);
    within(active.wait()).await.unwrap();
    assert!(matches!(
        within(failed.wait()).await,
        Err(AgentError::Storage(StorageError::Io(_)))
    ));
    assert_eq!(within(pending.wait()).await, Err(AgentError::Closed));
    let saved = record(&storage, "failed");
    assert!(matches!(
        saved.result,
        Some(Err(AgentError::Storage(StorageError::Io(_))))
    ));
    assert_eq!(saved.scheduling[1].stage, InvocationStage::Running);
    assert_eq!(saved.scheduling[2].before, Some(InvocationStage::Running));
    assert_eq!(saved.scheduling[2].stage, InvocationStage::Settled);
    assert_eq!(
        record(&storage, "pending").scheduling.last().unwrap().cause,
        SchedulingCause::RunnerStopped
    );
    assert!(calls.try_recv().is_err());
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_failed_close_audit_reports_failure_and_still_cleans_every_pending_item() {
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let _running = started(&mut calls, "active").await;
    let first = agent
        .enqueue(request("first"), Submitter::owner(actor()))
        .await
        .unwrap();
    let second = agent
        .enqueue(request("second"), Submitter::owner(actor()))
        .await
        .unwrap();
    storage.fail_scheduling("first", InvocationStage::Cancelled);
    assert!(
        matches!(within(agent.close(close_action())).await, Err(AgentError::StorageDuringClose { error: StorageError::Io(_), cleanup_result }) if cleanup_result.is_ok())
    );
    assert!(matches!(
        within(first.wait()).await,
        Err(AgentError::StorageAfterExecution {
            error: StorageError::Io(_),
            execution_result,
        }) if *execution_result == Err(AgentError::Closed)
    ));
    assert_eq!(within(second.wait()).await, Err(AgentError::Closed));
    assert_eq!(within(active.wait()).await, Ok(ExecutionOutcome::Cancelled));
    assert_eq!(provider.closed.load(Ordering::SeqCst), 1);
    for id in ["first", "second"] {
        let saved = record(&storage, id);
        assert_eq!(
            saved.scheduling.last().unwrap().cause,
            SchedulingCause::SessionClosed
        );
        assert_eq!(saved.scheduling.last().unwrap().actor, Some(close_action()));
    }
    assert!(calls.try_recv().is_err());
}

#[tokio::test]
async fn scheduling_runner_cleanup_audit_failure_is_visible_without_losing_other_cancellations() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let first = agent
        .enqueue(request("first"), Submitter::owner(actor()))
        .await
        .unwrap();
    let second = agent
        .enqueue(request("second"), Submitter::owner(actor()))
        .await
        .unwrap();
    storage.fail_scheduling("first", InvocationStage::Cancelled);
    running
        .release
        .send(Err(AgentError::Transport("failed".into())))
        .unwrap();
    assert!(
        matches!(within(active.wait()).await, Err(AgentError::StorageAfterExecution { error: StorageError::Io(_), execution_result }) if *execution_result == Err(AgentError::Transport("failed".into())))
    );
    assert!(matches!(
        within(first.wait()).await,
        Err(AgentError::StorageAfterExecution {
            error: StorageError::Io(_),
            execution_result,
        }) if *execution_result == Err(AgentError::Closed)
    ));
    assert_eq!(within(second.wait()).await, Err(AgentError::Closed));
    for id in ["first", "second"] {
        let saved = record(&storage, id);
        assert_eq!(
            saved.scheduling.last().unwrap().cause,
            SchedulingCause::RunnerStopped
        );
        assert_eq!(saved.scheduling.last().unwrap().actor, None);
    }
    assert!(calls.try_recv().is_err());
    agent.close(close_action()).await.unwrap();
}

struct ObservedAfter(Mutex<Vec<Result<ExecutionOutcome, AgentError>>>);
impl InvocationHook for ObservedAfter {
    fn after_invocation(
        &self,
        _: &InvocationContext<'_>,
        result: &Result<ExecutionOutcome, AgentError>,
    ) -> Result<(), HookError> {
        self.0.lock().unwrap().push(result.clone());
        Ok(())
    }
}

#[tokio::test]
async fn scheduling_close_retains_provider_settlement_and_calls_after_hook_once() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let hook = Arc::new(ObservedAfter(Mutex::new(Vec::new())));
    agent.add_invocation_hook(hook.clone());
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let _running = started(&mut calls, "active").await;
    within(agent.close(close_action())).await.unwrap();
    assert_eq!(within(active.wait()).await, Ok(ExecutionOutcome::Cancelled));
    assert_eq!(*hook.0.lock().unwrap(), [Ok(ExecutionOutcome::Cancelled)]);
    assert_eq!(
        record(&storage, "active").result,
        Some(Ok(ExecutionOutcome::Cancelled))
    );
}

#[tokio::test]
async fn scheduling_close_interrupts_stalled_native_steering_and_retains_caller_cause() {
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let _running = started(&mut calls, "active").await;
    let (held, wait) = oneshot::channel();
    *provider.steering_wait.lock().unwrap() = Some(wait);
    let steering_agent = agent.clone();
    let steering = tokio::spawn(async move {
        steering_agent
            .steer(request("stalled"), Submitter::owner(actor()))
            .await
    });
    within(provider.steering_started.notified()).await;
    let pending = record(&storage, "stalled");
    assert_eq!(pending.scheduling.len(), 1);
    assert_eq!(
        storage
            .snapshot()
            .submission_effect(&pending.request.execution_id)
            .unwrap()
            .unwrap()
            .1,
        SubmissionEffect::Unconfirmed
    );
    within(agent.close(close_action())).await.unwrap();
    assert!(matches!(
        within(steering).await.unwrap(),
        Err(AgentError::SteeringUnconfirmed)
    ));
    assert_eq!(within(active.wait()).await, Ok(ExecutionOutcome::Cancelled));
    let saved = record(&storage, "stalled");
    assert_eq!(saved.result, Some(Err(AgentError::SteeringUnconfirmed)));
    let event = saved.scheduling.last().unwrap();
    assert_eq!(event.steering_failure, Some(SteeringFailure::Unconfirmed));
    drop(agent);
    let restored = attached_agent(
        Arc::new(GatedFactory(provider.clone())),
        storage.manager().await,
    )
    .await
    .unwrap();
    let snapshot = restored.session_manager().snapshot().await.unwrap();
    assert_eq!(
        snapshot
            .submission_effect(&pending.request.execution_id)
            .unwrap()
            .unwrap()
            .1,
        SubmissionEffect::Unconfirmed
    );
    let mut contradictory = snapshot.clone();
    let failed = contradictory
        .invocations
        .iter_mut()
        .find(|record| record.request.execution_id == pending.request.execution_id)
        .unwrap();
    failed.scheduling.last_mut().unwrap().steering_failure = Some(SteeringFailure::NotDelivered);
    assert!(matches!(
        CommittedSession::new(
            contradictory.id.clone(),
            "incarnation".into(),
            1,
            1,
            1,
            Some(contradictory),
            CommittedStatus::new(CommittedCompleteness::Complete, CommittedFreshness::Current)
        ),
        Err(StorageError::Corrupt(_))
    ));
    restored.close(close_action()).await.unwrap();
    assert_eq!(event.before, Some(InvocationStage::Queued));
    assert_eq!(event.stage, InvocationStage::Cancelled);
    assert_eq!(event.cause, SchedulingCause::SessionClosed);
    assert_eq!(event.actor, Some(close_action()));
    assert_eq!(event.target.as_ref().unwrap().as_str(), "active");
    assert!(calls.try_recv().is_err());
    drop(held);
}

#[tokio::test]
async fn scheduling_close_wins_when_stalled_native_steering_returns_prompt_required() {
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::PromptRequired)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let _running = started(&mut calls, "active").await;
    let (release, wait) = oneshot::channel();
    *provider.steering_wait.lock().unwrap() = Some(wait);
    let steering_agent = agent.clone();
    let steering = tokio::spawn(async move {
        steering_agent
            .steer(request("stalled"), Submitter::owner(actor()))
            .await
    });
    within(provider.steering_started.notified()).await;
    let closing_agent = agent.clone();
    let closing = tokio::spawn(async move { closing_agent.close(close_action()).await });
    while agent.attachment_status().phase() != AttachmentPhase::Absent {
        tokio::task::yield_now().await;
    }
    assert!(
        release.send(()).is_err(),
        "close drops the provider wait after owning its cancellation"
    );
    assert!(matches!(
        within(steering).await.unwrap(),
        Err(AgentError::SteeringUnconfirmed)
    ));
    within(closing).await.unwrap().unwrap();
    assert_eq!(within(active.wait()).await, Ok(ExecutionOutcome::Cancelled));
    let saved = record(&storage, "stalled");
    assert_eq!(saved.result, Some(Err(AgentError::SteeringUnconfirmed)));
    let event = saved.scheduling.last().unwrap();
    assert_eq!(event.stage, InvocationStage::Cancelled);
    assert_eq!(event.cause, SchedulingCause::SessionClosed);
    assert_eq!(event.actor, Some(close_action()));
    assert!(calls.try_recv().is_err());
}

#[tokio::test]
async fn scheduling_withdraws_ordinary_and_priority_work_once_with_verified_attribution() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let ordinary = agent
        .enqueue(request("ordinary"), Submitter::owner(actor()))
        .await
        .unwrap();
    let steering = agent
        .enqueue_steering(request("steering"), Submitter::owner(actor()))
        .await
        .unwrap();
    let retained = agent
        .enqueue(request("retained"), Submitter::owner(actor()))
        .await
        .unwrap();
    let withdraw = ActionContext::new("owner", "surface", "withdraw-command").unwrap();
    assert_eq!(
        agent
            .remove_queued(request("active").execution_id, withdraw.clone())
            .await
            .unwrap(),
        QueueRemoval::NotPending
    );
    for (id, ticket, kind) in [
        ("ordinary", ordinary, InvocationKind::Queued),
        ("steering", steering, InvocationKind::Steering),
    ] {
        assert_eq!(
            agent
                .clone()
                .remove_queued(request(id).execution_id, withdraw.clone())
                .await
                .unwrap(),
            QueueRemoval::Removed
        );
        assert_eq!(within(ticket.wait()).await, Err(AgentError::Closed));
        assert_eq!(
            agent
                .remove_queued(request(id).execution_id, actor())
                .await
                .unwrap(),
            QueueRemoval::NotPending
        );
        let saved = record(&storage, id);
        assert_eq!(saved.scheduling.len(), 2);
        let removed = &saved.scheduling[1];
        assert_eq!(removed.kind, kind);
        assert_eq!(removed.before, Some(InvocationStage::Queued));
        assert_eq!(removed.stage, InvocationStage::Cancelled);
        assert_eq!(removed.cause, SchedulingCause::Withdrawn);
        assert_eq!(removed.actor, Some(withdraw.clone()));
        let retry = match kind {
            InvocationKind::Queued => agent.enqueue(request(id), Submitter::owner(actor())).await,
            InvocationKind::Steering => {
                agent
                    .enqueue_steering(request(id), Submitter::owner(actor()))
                    .await
            }
        }
        .unwrap();
        assert_eq!(within(retry.wait()).await, Err(AgentError::Closed));
    }
    complete(running);
    within(active.wait()).await.unwrap();
    complete(started(&mut calls, "retained").await);
    within(retained.wait()).await.unwrap();
    assert!(calls.try_recv().is_err());
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_injected_and_unknown_inputs_cannot_be_unsent() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    assert!(matches!(
        agent
            .steer(request("injected"), Submitter::owner(actor()))
            .await
            .unwrap(),
        SteeringDelivery::Injected { .. }
    ));
    for id in ["injected", "unknown"] {
        assert_eq!(
            agent
                .remove_queued(request(id).execution_id, actor())
                .await
                .unwrap(),
            QueueRemoval::NotPending
        );
    }
    assert_eq!(record(&storage, "injected").scheduling.len(), 2);
    assert_eq!(
        record(&storage, "injected")
            .scheduling
            .last()
            .unwrap()
            .stage,
        InvocationStage::Injected
    );
    complete(running);
    within(active.wait()).await.unwrap();
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn scheduling_withdrawal_audit_failure_is_visible_but_removed_work_stays_removed() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let removed = agent
        .enqueue(request("removed"), Submitter::owner(actor()))
        .await
        .unwrap();
    storage.fail_scheduling("removed", InvocationStage::Cancelled);
    assert!(matches!(
        agent
            .remove_queued(request("removed").execution_id, actor())
            .await,
        Err(AgentError::Storage(StorageError::Io(_)))
    ));
    assert!(matches!(
        within(removed.wait()).await,
        Err(AgentError::Storage(StorageError::Io(_)))
    ));
    assert_eq!(
        agent
            .remove_queued(request("removed").execution_id, close_action())
            .await
            .unwrap(),
        QueueRemoval::NotPending
    );
    let retry = agent
        .enqueue(request("removed"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert!(matches!(
        within(retry.wait()).await,
        Err(AgentError::Storage(StorageError::Io(_)))
    ));
    complete(running);
    within(active.wait()).await.unwrap();
    let saved = record(&storage, "removed");
    assert_eq!(saved.scheduling.len(), 2);
    assert_eq!(saved.scheduling[1].cause, SchedulingCause::Withdrawn);
    assert_eq!(saved.scheduling[1].actor, Some(actor()));
    assert!(calls.try_recv().is_err());
    agent.close(close_action()).await.unwrap();
}

struct FailingAfter(AtomicUsize);
impl InvocationHook for FailingAfter {
    fn after_invocation(
        &self,
        _: &InvocationContext<'_>,
        _: &Result<ExecutionOutcome, AgentError>,
    ) -> Result<(), HookError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(HookError::Failed("after-close".into()))
    }
}

#[tokio::test]
async fn scheduling_close_cause_survives_after_hook_failure_without_relabelling_cancellation() {
    let (agent, storage, _, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let hook = Arc::new(FailingAfter(AtomicUsize::new(0)));
    agent.add_invocation_hook(hook.clone());
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let _running = started(&mut calls, "active").await;
    within(agent.close(close_action())).await.unwrap();
    assert!(
        matches!(within(active.wait()).await, Err(AgentError::AfterInvocationHooks { failures, execution_result }) if failures.len() == 1 && *execution_result == Ok(ExecutionOutcome::Cancelled))
    );
    assert_eq!(hook.0.load(Ordering::SeqCst), 1);
    let saved = record(&storage, "active");
    let transition = saved.scheduling.last().unwrap();
    assert_eq!(transition.stage, InvocationStage::Cancelled);
    assert_eq!(transition.cause, SchedulingCause::SessionClosed);
    assert_eq!(transition.actor, Some(close_action()));
}

/// An app no earlier MCP tool call drew ("The app a message names", A2, A6)
/// is refused while a turn runs, at native steering into that turn and at
/// the queued and steered entries: nothing is saved, steered, queued or
/// started. Here the app names the running turn's own tool call, which no
/// saved observation shows. A person's correction steered after it is
/// injected, so the refusal is the app's, not the steering path's.
#[tokio::test]
async fn a_forged_app_is_refused_while_a_turn_runs_at_every_steering_entry() {
    use nessa_agent_domain::agent_execution::{
        prompts::{McpAppSource, MessageSender},
        tools::{McpTool, ToolCallId},
    };
    use nessa_agent_engine::agent_execution::sessions::UnknownApp;
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let saved = storage.snapshot();
    let forged = ExecutionRequest {
        user_message: request("forged").user_message.sent_by(MessageSender::App(
            McpAppSource::new(
                ExecutionId::new("active").unwrap(),
                ToolCallId::new("call-1").unwrap(),
                McpTool::new("charts", "show").unwrap(),
            )
            .unwrap(),
        )),
        ..request("forged")
    };
    let refused = Err(AgentError::UnknownApp(UnknownApp::NoMcpToolCall));
    assert_eq!(
        agent
            .steer(forged.clone(), Submitter::owner(actor()))
            .await
            .map(drop),
        refused
    );
    assert_eq!(
        agent
            .enqueue_steering(forged.clone(), Submitter::owner(actor()))
            .await
            .map(drop),
        refused
    );
    assert_eq!(
        agent
            .enqueue(forged, Submitter::owner(actor()))
            .await
            .map(drop),
        refused
    );
    assert!(provider.steered.lock().unwrap().is_empty());
    assert_eq!(storage.snapshot(), saved);

    assert!(matches!(
        agent.steer(request("correction"), Submitter::owner(actor())).await,
        Ok(SteeringDelivery::Injected { target, .. }) if target.as_str() == "active"
    ));
    assert_eq!(
        provider
            .steered
            .lock()
            .unwrap()
            .iter()
            .map(|(_, input)| input.execution_id.as_str().to_owned())
            .collect::<Vec<_>>(),
        ["correction"]
    );
    complete(running);
    assert_eq!(within(active.wait()).await, Ok(ExecutionOutcome::Completed));
    assert!(calls.try_recv().is_err());
    assert_eq!(
        storage
            .snapshot()
            .invocations
            .iter()
            .map(|record| record.request.execution_id.as_str().to_owned())
            .collect::<Vec<_>>(),
        ["active", "correction"]
    );
    agent.close(close_action()).await.unwrap();
}

/// An app the running turn drew reaches that turn by native steering ("The
/// app a message names", A1b): with the turn's tool call `call-1` observed
/// as MCP `charts/show`, a message from that app is injected, and one naming
/// `charts/hide` for that call is `DifferentMcpTool`, with nothing saved or
/// steered. What was saved restores (A8): the call was observed before the
/// injected message's offset.
#[tokio::test]
async fn an_app_a_running_turn_drew_is_injected_into_that_turn() {
    use nessa_agent_domain::agent_execution::{
        prompts::{McpAppSource, MessageSender},
        tools::{McpTool, ToolCallId, ToolCallUpdate},
    };
    use nessa_agent_engine::agent_execution::sessions::UnknownApp;
    let (agent, storage, provider, mut calls) = fixture(Ok(SteeringOutcome::Injected)).await;
    let active = agent
        .enqueue(request("active"), Submitter::owner(actor()))
        .await
        .unwrap();
    let running = started(&mut calls, "active").await;
    let call = ToolCallId::new("call-1").unwrap();
    running
        .events
        .as_ref()
        .and_then(mpsc::WeakUnboundedSender::upgrade)
        .unwrap()
        .send(ExecutionEvent::new(
            ExecutionId::new("active").unwrap(),
            ExecutionUpdate::Tool(
                ToolCallUpdate::new(call.clone(), None, None, None, None, None)
                    .with_mcp_tool(McpTool::new("charts", "show").unwrap()),
            ),
        ))
        .unwrap();
    within(async {
        while record(&storage, "active").events.is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await;
    let from = |id: &str, tool: &str| ExecutionRequest {
        user_message: request(id).user_message.sent_by(MessageSender::App(
            McpAppSource::new(
                ExecutionId::new("active").unwrap(),
                call.clone(),
                McpTool::new("charts", tool).unwrap(),
            )
            .unwrap(),
        )),
        ..request(id)
    };

    let saved = storage.snapshot();
    assert_eq!(
        agent
            .steer(from("hidden", "hide"), Submitter::owner(actor()))
            .await
            .map(drop),
        Err(AgentError::UnknownApp(UnknownApp::DifferentMcpTool))
    );
    assert!(provider.steered.lock().unwrap().is_empty());
    assert_eq!(storage.snapshot(), saved);

    let shown = from("shown", "show");
    assert!(matches!(
        agent.steer(shown.clone(), Submitter::owner(actor())).await,
        Ok(SteeringDelivery::Injected { target, .. }) if target.as_str() == "active"
    ));
    assert_eq!(
        provider
            .steered
            .lock()
            .unwrap()
            .iter()
            .map(|(target, input)| (target.as_str().to_owned(), input.clone()))
            .collect::<Vec<_>>(),
        [("active".to_owned(), shown.clone())]
    );
    let injected = record(&storage, "shown");
    assert_eq!(injected.request.user_message, shown.user_message);
    assert_eq!(injected.target_event_offset, Some(1));
    complete(running);
    assert_eq!(within(active.wait()).await, Ok(ExecutionOutcome::Completed));
    agent.close(close_action()).await.unwrap();
    drop(agent);

    let restored = attached_agent(
        Arc::new(GatedFactory(provider.clone())),
        storage.manager().await,
    )
    .await
    .unwrap();
    // The re-attached agent restored the steered message as saved.
    let restored_shown = restored
        .session_manager()
        .snapshot()
        .await
        .unwrap()
        .invocations
        .into_iter()
        .find(|record| record.request.execution_id.as_str() == "shown")
        .unwrap();
    assert_eq!(restored_shown.request.user_message, shown.user_message);
    assert_eq!(restored_shown.target_event_offset, Some(1));
    restored.close(close_action()).await.unwrap();
}

//! Shared public-workflow assertions against a conforming, checkpoint-driven provider.
//! Default cleanup releases owned execution; explicit fault reports vary resource
//! status independently of diagnostic text. Native input keeps its target's outcome.
use super::*;
use nessa_agent_engine::agent_execution::providers::HarnessHostIdentity;
use nessa_agent_engine::agent_execution::providers::NativeExecutionHandoff;
use std::{
    future::{poll_fn, Future},
    sync::{
        atomic::AtomicBool,
        mpsc::{Receiver, Sender},
    },
    task::Poll,
};
use tokio::{sync::Notify, task::JoinHandle, time::timeout};

#[derive(Clone, Copy, Debug)]
enum Mode {
    Direct,
    Queued,
    Boundary,
}
impl Mode {
    const ALL: [Self; 3] = [Self::Direct, Self::Queued, Self::Boundary];

    fn start(
        self,
        agent: Agent,
        input: ExecutionRequest,
    ) -> JoinHandle<Result<ExecutionOutcome, AgentError>> {
        tokio::spawn(async move {
            match self {
                Self::Direct => agent.invoke(input, Submitter::owner(actor())).await,
                Self::Queued => {
                    agent
                        .enqueue(input, Submitter::owner(actor()))
                        .await?
                        .wait()
                        .await
                }
                Self::Boundary => {
                    agent
                        .enqueue_steering(input, Submitter::owner(actor()))
                        .await?
                        .wait()
                        .await
                }
            }
        })
    }
}

struct WorkflowProvider(Arc<WorkflowBackend>);
#[derive(Default)]
struct WorkflowAudit {
    records: Mutex<Vec<ExecutionAuditRecord>>,
    reject: AtomicBool,
    reject_decline: AtomicBool,
    panic: AtomicBool,
    pause: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
}
impl ExecutionAudit for WorkflowAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            let declined = matches!(&record, ExecutionAuditRecord::TurnResumed(record) if record.resumption() == &nessa_agent_engine::agent_execution::executions::TurnResumption::Declined);
            self.records.lock().unwrap().push(record);
            if self.panic.load(Ordering::SeqCst) {
                panic!("audit acknowledgement panicked");
            }
            let pause = self.pause.lock().unwrap().take();
            if let Some((entered, release)) = pause {
                let _ = entered.send(());
                let _ = release.await;
            }
            if self.reject.load(Ordering::SeqCst)
                || (declined && self.reject_decline.load(Ordering::SeqCst))
            {
                Err(AgentError::AuditFailure)
            } else {
                Ok(())
            }
        })
    }
}
struct WorkflowEvents(mpsc::UnboundedReceiver<Option<ExecutionEvent>>);
struct WorkflowBackend {
    permission_authority: Mutex<Option<PermissionAuthoritySource>>,
    authority_gate: Mutex<Option<(Sender<()>, Receiver<()>)>>,
    audit: Arc<WorkflowAudit>,
    output: Mutex<mpsc::UnboundedSender<Option<ExecutionEvent>>>,
    receiver: Mutex<Option<mpsc::UnboundedReceiver<Option<ExecutionEvent>>>>,
    dispatched: Notify,
    execution_gate: Mutex<Option<oneshot::Receiver<()>>>,
    prepare_gate: Mutex<Option<oneshot::Receiver<()>>>,
    preparing: Notify,
    target: Mutex<Option<ExecutionId>>,
    executions: Mutex<Vec<ExecutionId>>,
    steering: Mutex<Vec<(ExecutionId, ExecutionId)>>,
    steering_admitted: Notify,
    steering_gate: Mutex<Option<oneshot::Receiver<()>>>,
    closed: watch::Sender<bool>,
    cleanup: Mutex<CleanupReport>,
    cleanup_gate: Mutex<Option<oneshot::Receiver<()>>>,
    cleanup_entered: Notify,
    execution_fault: Mutex<Option<ProviderOperationFailure>>,
    execution_report: Mutex<Option<ExecutionReport>>,
    report_polled: watch::Sender<bool>,
    question_calls: AtomicUsize,
    yield_after_close: AtomicBool,
    exhaust_prepare_budget: AtomicUsize,
    shutdowns: Mutex<Vec<SessionCloseRequest>>,
}
impl AgentProvider for WorkflowProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("workflow-conformance", "fixture", "local").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async {
            let receiver = self.0.receiver.lock().unwrap().take().unwrap_or_else(|| {
                let (output, receiver) = mpsc::unbounded_channel();
                *self.0.output.lock().unwrap() = output;
                receiver
            });
            self.0.closed.send_replace(false);
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    ExecutionSessionId::new("workflow-context").unwrap(),
                    self.0.clone(),
                    capabilities(),
                ),
                events: Box::new(WorkflowEvents(receiver)),
            })
        })
    }
}
impl ExecutionEventStream for WorkflowEvents {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async { Ok(self.0.recv().await.flatten()) })
    }
}
impl ProviderSessionBackend for WorkflowBackend {
    fn permission_authority(
        &self,
    ) -> Result<Option<PermissionAuthority>, PermissionAuthorityError> {
        let gate = self.authority_gate.lock().unwrap().take();
        if let Some((entered, release)) = gate {
            entered.send(()).unwrap();
            release.recv().unwrap();
        }
        self.permission_authority
            .lock()
            .unwrap()
            .as_ref()
            .map_or(Ok(None), PermissionAuthoritySource::read)
    }
    fn operation_capabilities(&self) -> ProviderOperationCapabilities {
        ProviderOperationCapabilities {
            negotiated: true,
            native_steering: true,
            session_resume: true,
            image_input: false,
            ..ProviderOperationCapabilities::default()
        }
    }
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            self.closed.send_replace(false);
            let gate = self.prepare_gate.lock().unwrap().take();
            if let Some(gate) = gate {
                self.preparing.notify_one();
                let _ = gate.await;
            }
            if self.exhaust_prepare_budget.load(Ordering::SeqCst) != 0 {
                poll_fn(|cx| {
                    for _ in 0..256 {
                        let mut budget = Box::pin(tokio::task::consume_budget());
                        if budget.as_mut().poll(cx).is_pending() {
                            return Poll::Ready(());
                        }
                    }
                    panic!("test must exhaust the Tokio task budget");
                })
                .await;
            }
            Ok(())
        })
    }
    fn execute(
        &self,
        input: ProviderInputFuture,
        handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        let output = self.output.lock().unwrap().clone();
        Box::pin(async move {
            let input = match input.await {
                Ok(input) => input,
                Err(error) => return ProviderExecutionReply::Rejected(error),
            };
            if let Err(error) = handoff() {
                return ProviderExecutionReply::Rejected(error);
            }

            assert!(self
                .target
                .lock()
                .unwrap()
                .replace(input.execution_id.clone())
                .is_none());
            self.executions
                .lock()
                .unwrap()
                .push(input.execution_id.clone());
            let gate = self.execution_gate.lock().unwrap().take();
            let mut closed = self.closed.subscribe();
            self.dispatched.notify_one();
            if let Some(gate) = gate {
                tokio::select! { _ = gate => {}, _ = closed.changed() => {} }
            }
            if self.yield_after_close.load(Ordering::SeqCst) {
                tokio::task::yield_now().await;
            }
            self.target.lock().unwrap().take();
            if let Some(report) = self.execution_report.lock().unwrap().clone() {
                output.send(None).unwrap();
                self.report_polled.send_replace(true);
                return ProviderExecutionReply::Finished(report);
            }
            let fault = self.execution_fault.lock().unwrap().clone();
            match fault {
                Some(fault) => {
                    let (error, attachment) = fault.into_parts();
                    output.send(None).unwrap();
                    ProviderExecutionReply::Finished(ExecutionReport::new(
                        Some(Err(error)),
                        None,
                        attachment,
                    ))
                }
                None => {
                    // This fixture's provider really reports Completed even when
                    // its completion races local close; cleanup cannot rewrite it.
                    output
                        .send(Some(ExecutionEvent::new(
                            input.execution_id,
                            ExecutionUpdate::Finished(ExecutionOutcome::Completed),
                        )))
                        .unwrap();
                    ProviderExecutionReply::Finished(ExecutionReport::new(
                        Some(Ok(ExecutionOutcome::Completed)),
                        None,
                        ProviderSessionState::Usable,
                    ))
                }
            }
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
            if self.target.lock().unwrap().as_ref() != Some(&target) {
                started();
                return Ok(SteeringOutcome::PromptRequired);
            }
            // WorkStatus is recorded independently of the response future's life.
            self.steering
                .lock()
                .unwrap()
                .push((target, input.execution_id));
            let gate = self.steering_gate.lock().unwrap().take();
            let mut closed = self.closed.subscribe();
            self.steering_admitted.notify_one();
            // The fixture has the steer. Release before the response wait.
            started();
            if let Some(gate) = gate {
                tokio::select! { _ = gate => {}, _ = closed.changed() => {} }
            }
            Ok(SteeringOutcome::Injected)
        })
    }
    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            self.question_calls.fetch_add(1, Ordering::SeqCst);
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
    fn close(&self, request: SessionCloseRequest) -> CleanupFuture<'_> {
        Box::pin(async move {
            self.shutdowns.lock().unwrap().push(request);
            let gate = self.cleanup_gate.lock().unwrap().take();
            if let Some(held) = gate {
                self.cleanup_entered.notify_one();
                held.await
                    .expect("the cleanup owner receives its actual receipt");
            }
            let report = self.cleanup.lock().unwrap().clone();
            if report.is_confirmed() {
                self.closed.send_replace(true);
            }
            report
        })
    }
}
async fn workflow() -> (Agent, Arc<WorkflowBackend>, MemoryStorage) {
    workflow_from_storage(MemoryStorage::default()).await
}
async fn workflow_from_storage(
    storage: MemoryStorage,
) -> (Agent, Arc<WorkflowBackend>, MemoryStorage) {
    let backend = workflow_backend();
    let agent = Agent::prepare(
        Arc::new(WorkflowProvider(backend.clone())),
        storage.manager().await,
        backend.audit.clone(),
    )
    .await
    .unwrap();
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(close_action()))
        .unwrap();
    agent
        .start_attachment(authorization)
        .unwrap()
        .wait()
        .await
        .unwrap();
    (agent, backend, storage)
}
async fn reattach_after_explicit_close(agent: &Agent) {
    assert_eq!(agent.attachment_status().phase(), AttachmentPhase::Absent);
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    agent
        .start_attachment(authorization)
        .unwrap()
        .wait()
        .await
        .unwrap();
    assert_eq!(agent.attachment_status().phase(), AttachmentPhase::Attached);
}
async fn recover_after_automatic_stop(agent: &Agent) {
    assert_eq!(agent.attachment_status().phase(), AttachmentPhase::Absent);
    let authorization = agent
        .authorize_attachment(AttachmentRequest::AutomaticRecovery)
        .unwrap();
    agent
        .start_attachment(authorization)
        .unwrap()
        .wait()
        .await
        .unwrap();
    assert_eq!(agent.attachment_status().phase(), AttachmentPhase::Attached);
}
fn workflow_backend() -> Arc<WorkflowBackend> {
    let (output, receiver) = mpsc::unbounded_channel();
    Arc::new(WorkflowBackend {
        permission_authority: Mutex::new(None),
        authority_gate: Mutex::new(None),
        audit: Arc::new(WorkflowAudit::default()),
        output: Mutex::new(output),
        receiver: Mutex::new(Some(receiver)),
        dispatched: Notify::new(),
        execution_gate: Mutex::new(None),
        prepare_gate: Mutex::new(None),
        preparing: Notify::new(),
        target: Mutex::new(None),
        executions: Mutex::new(Vec::new()),
        steering: Mutex::new(Vec::new()),
        steering_admitted: Notify::new(),
        steering_gate: Mutex::new(None),
        closed: watch::channel(false).0,
        cleanup: Mutex::new(CleanupReport::confirmed(CloseOutcome { forced: false })),
        cleanup_gate: Mutex::new(None),
        cleanup_entered: Notify::new(),
        execution_fault: Mutex::new(None),
        execution_report: Mutex::new(None),
        report_polled: watch::channel(false).0,
        question_calls: AtomicUsize::new(0),
        yield_after_close: AtomicBool::new(false),
        exhaust_prepare_budget: AtomicUsize::new(0),
        shutdowns: Mutex::new(Vec::new()),
    })
}
async fn bounded<T>(future: impl Future<Output = T>) -> T {
    timeout(Duration::from_secs(2), future)
        .await
        .expect("workflow checkpoint must progress")
}

#[tokio::test]
async fn invocation_modes_keep_owned_work_and_real_settlement_after_waiter_loss_and_close() {
    for mode in Mode::ALL {
        let (agent, backend, storage) = workflow().await;
        let (_release, gate) = oneshot::channel();
        *backend.execution_gate.lock().unwrap() = Some(gate);
        let caller = mode.start(agent.clone(), request("owned"));
        bounded(backend.dispatched.notified()).await;
        caller.abort();
        assert!(caller.await.unwrap_err().is_cancelled());
        assert_eq!(
            agent
                .invoke(request("overlap"), Submitter::owner(actor()))
                .await,
            Err(AgentError::Busy)
        );
        bounded(agent.close(actor())).await.unwrap();
        let saved = storage.snapshot();
        assert_eq!(saved.invocations.len(), 1, "{mode:?}");
        assert_eq!(
            saved.invocations[0].result,
            Some(Ok(ExecutionOutcome::Completed)),
            "{mode:?}"
        );
        let settlement = saved.invocations[0].provider_report.as_ref().unwrap();
        assert_eq!(
            settlement.provider_result(),
            Some(&Ok(ExecutionOutcome::Completed))
        );
        assert_eq!(settlement.failure(), None);
        assert_eq!(settlement.session_state(), &ProviderSessionState::Usable);
        assert_eq!(backend.executions.lock().unwrap().len(), 1);
        if !matches!(mode, Mode::Direct) {
            assert_eq!(
                bounded(mode.start(agent.clone(), request("owned")))
                    .await
                    .unwrap(),
                Ok(ExecutionOutcome::Completed)
            );
            assert_eq!(
                backend.executions.lock().unwrap().len(),
                1,
                "retry cannot redispatch"
            );
        }
        reattach_after_explicit_close(&agent).await;
        assert_eq!(
            bounded(agent.invoke(request("resumed"), Submitter::owner(actor()))).await,
            Ok(ExecutionOutcome::Completed)
        );
        bounded(agent.close(actor())).await.unwrap();
    }
}

#[tokio::test]
async fn invocation_modes_follow_explicit_resource_status_independently_of_error_text() {
    for mode in Mode::ALL {
        for unconfirmed in [false, true] {
            let (agent, backend, storage) = workflow().await;
            let error = AgentError::Provider {
                code: -32077,
                diagnostic: None,
            };
            let attachment = if unconfirmed {
                ProviderSessionState::CleanupRequired
            } else {
                ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                    forced: false,
                }))
            };
            *backend.execution_fault.lock().unwrap() = Some(ProviderOperationFailure::new(
                error.clone(),
                attachment.clone(),
            ));
            assert_eq!(
                bounded(mode.start(agent.clone(), request("fault")))
                    .await
                    .unwrap(),
                Err(error.clone())
            );
            let saved = storage.snapshot();
            assert_eq!(saved.invocations[0].result, Some(Err(error.clone())));
            let settlement = saved.invocations[0].provider_report.as_ref().unwrap();
            assert_eq!(settlement.provider_result(), Some(&Err(error)));
            assert_eq!(settlement.session_state(), &attachment);
            *backend.execution_fault.lock().unwrap() = None;
            // CleanupRequired initially fences dispatch, but this conforming
            // backend confirms owned cleanup and audit before recovery is authorized.
            recover_after_automatic_stop(&agent).await;
            assert_eq!(
                bounded(agent.invoke(request("recovered"), Submitter::owner(actor()))).await,
                Ok(ExecutionOutcome::Completed)
            );
            bounded(agent.close(actor())).await.unwrap();
        }
    }
}

#[tokio::test]
async fn native_stop_keeps_target_settlement_and_never_replays_interrupted_delivery() {
    let (agent, backend, storage) = workflow().await;
    let (_release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let target = Mode::Direct.start(agent.clone(), request("target"));
    bounded(backend.dispatched.notified()).await;
    let (_steering_release, gate) = oneshot::channel();
    *backend.steering_gate.lock().unwrap() = Some(gate);
    let steering = tokio::spawn({
        let agent = agent.clone();
        async move {
            agent
                .steer(request("correction"), Submitter::owner(actor()))
                .await
        }
    });
    bounded(backend.steering_admitted.notified()).await;
    bounded(agent.close(actor())).await.unwrap();
    assert!(matches!(
        bounded(steering).await.unwrap(),
        Err(AgentError::SteeringUnconfirmed)
    ));
    assert_eq!(
        bounded(target).await.unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    assert_eq!(
        *backend.executions.lock().unwrap(),
        vec![ExecutionId::new("target").unwrap()]
    );
    assert_eq!(
        *backend.steering.lock().unwrap(),
        vec![(
            ExecutionId::new("target").unwrap(),
            ExecutionId::new("correction").unwrap()
        )]
    );
    let saved = storage.snapshot();
    assert_eq!(
        saved.invocations[0].result,
        Some(Ok(ExecutionOutcome::Completed))
    );
    assert_eq!(
        saved.invocations[0]
            .provider_report
            .as_ref()
            .unwrap()
            .provider_result(),
        Some(&Ok(ExecutionOutcome::Completed))
    );
    assert!(saved.invocations[1].provider_report.is_none());
    assert!(saved.invocations[1].events.is_empty());
    assert_eq!(
        saved.invocations[1].result,
        Some(Err(AgentError::SteeringUnconfirmed))
    );
    let stop = saved.invocations[1].scheduling.last().unwrap();
    assert_eq!(stop.before, Some(InvocationStage::Queued));
    assert_eq!(stop.stage, InvocationStage::Cancelled);
    assert_eq!(stop.cause, SchedulingCause::SessionClosed);
    assert_eq!(stop.actor, Some(actor()));
    assert_eq!(stop.target, Some(ExecutionId::new("target").unwrap()));
    assert!(matches!(
        agent
            .steer(request("correction"), Submitter::owner(actor()))
            .await,
        Err(AgentError::SteeringUnconfirmed)
    ));
    assert_eq!(backend.steering.lock().unwrap().len(), 1);
    assert_eq!(backend.executions.lock().unwrap().len(), 1);
}

/// A steer the provider had when the host suspended is not owed: the agent
/// may hold it, so the next process never sends it again (MIDTURN-007).
#[tokio::test]
async fn a_steer_the_provider_had_at_suspend_is_not_sent_again_after_a_restart() {
    let (agent, backend, storage) = workflow().await;
    let (_release, gate) = oneshot::channel();
    *backend.execution_gate.lock().unwrap() = Some(gate);
    let _target = Mode::Direct.start(agent.clone(), request("target"));
    bounded(backend.dispatched.notified()).await;
    let (_steering_release, gate) = oneshot::channel();
    *backend.steering_gate.lock().unwrap() = Some(gate);
    let steering = tokio::spawn({
        let agent = agent.clone();
        async move {
            agent
                .steer(request("correction"), Submitter::owner(actor()))
                .await
        }
    });
    bounded(backend.steering_admitted.notified()).await;
    bounded(agent.suspend(actor())).await.unwrap();
    assert!(bounded(steering).await.unwrap().is_err());
    let restored = MemoryStorage::default();
    restored.0.lock().unwrap().snapshot = Some(storage.snapshot());
    let (agent, _backend, _storage) = workflow_from_storage(restored).await;
    let owed = agent.owed_turns().await;
    assert!(
        owed.iter()
            .all(|turn| turn.execution_id().as_str() != "correction"),
        "a steer the agent may hold is owed again"
    );
    bounded(agent.close(actor())).await.unwrap();
}

#[tokio::test]
async fn invocation_modes_retain_provider_settlement_when_its_save_panics() {
    for mode in Mode::ALL {
        for commit_first in [false, true] {
            let (agent, backend, storage) = workflow().await;
            storage.0.lock().unwrap().panic_provider_settlement = Some(commit_first);
            let result = bounded(mode.start(agent.clone(), request("save-panic")))
                .await
                .unwrap();
            assert!(
                matches!(
                    &result,
                    Err(AgentError::ExecutionObservation { execution_result: Some(outcome), .. })
                        if **outcome == Ok(ExecutionOutcome::Completed)
                ),
                "mode={mode:?}, committed={commit_first}, result={result:?}"
            );
            let saved = storage.snapshot();
            assert_eq!(saved.invocations[0].result, Some(result.clone()));
            let settlement = saved.invocations[0].provider_report.as_ref().unwrap();
            assert_eq!(
                settlement.provider_result(),
                Some(&Ok(ExecutionOutcome::Completed))
            );
            assert_eq!(settlement.session_state(), &ProviderSessionState::Usable);
            assert!(storage
                .0
                .lock()
                .unwrap()
                .panic_provider_settlement
                .is_none());
            assert!(matches!(
                saved.invocations[0].events.last().unwrap().update(),
                ExecutionUpdate::Finished(ExecutionOutcome::Completed)
            ));
            if !matches!(mode, Mode::Direct) {
                assert_eq!(
                    bounded(mode.start(agent.clone(), request("save-panic")))
                        .await
                        .unwrap(),
                    result
                );
            }
            assert_eq!(backend.executions.lock().unwrap().len(), 1);
            bounded(agent.close(actor())).await.unwrap();
            reattach_after_explicit_close(&agent).await;
            assert_eq!(
                bounded(agent.invoke(request("recovered"), Submitter::owner(actor()))).await,
                Ok(ExecutionOutcome::Completed)
            );
            bounded(agent.close(actor())).await.unwrap();
        }
    }
}

#[path = "conformance/automatic_cleanup.rs"]
mod automatic_cleanup;

mod control_state_at_reply;

mod unconfirmed_drain;

mod local_cancellation;

mod observation_boundary;

mod queue_order;

mod permission_authority;

mod resumption;

#[path = "conformance/close_reports.rs"]
mod close_reports;
#[path = "conformance/close_when_idle.rs"]
mod close_when_idle;

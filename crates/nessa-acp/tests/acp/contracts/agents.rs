use super::support::*;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_engine::agent_execution::{
    agents::inside::SteeringDelivery,
    hooks::{BeforeInvocation, InvocationContext},
    sessions::{
        SessionChange, SessionLoad, SessionManager, SessionSaveGeneration, SessionSaveReceipt,
        SessionSaveUnit, SessionStorage, SessionStorageLease, StorageError, StorageFuture,
        SubmissionAcknowledgement,
    },
};
use nessa_session_store::InMemoryStorage;
use nessa_session_store::RecordStorage;
use std::{
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    task::{Context, Waker},
};
use tokio::sync::oneshot;

#[tokio::test]
async fn agent_persists_and_resumes_acp_without_a_ui_reader_or_prompt_replay() {
    let _process_slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("echo", 16);
    let storage_root = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(storage_root.path().join("sessions")).unwrap());
    let local_id = SessionId::new("conversation").unwrap();
    let provider = Arc::new(provider);
    let agent = attached_agent(
        provider.clone(),
        SessionManager::open(
            Some(local_id.clone()),
            storage.clone(),
            std::sync::Arc::new(
                nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    assert!(agent.operation_capabilities().session_resume());
    assert!(!agent.operation_capabilities().native_steering());
    let hook_calls = Arc::new(AtomicUsize::new(0));
    let count = hook_calls.clone();
    agent.add_hook(BeforeInvocation, move |_: &InvocationContext<'_>| {
        count.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    for id in ["first", "second"] {
        assert_eq!(
            agent
                .enqueue(prompt(id), Submitter::owner(close_action()))
                .await
                .unwrap()
                .wait()
                .await,
            Ok(ExecutionOutcome::Completed)
        );
    }
    let before = agent.session_manager().snapshot().await.unwrap();
    assert_eq!(
        agent
            .session_manager()
            .read_snapshot(|read| (read.invocations.len(), read.provider_context.clone()))
            .await,
        Some((before.invocations.len(), before.provider_context.clone()))
    );
    let provider_id = before.provider_context;
    agent.close(close_action()).await.unwrap();
    attach_agent(&agent, AttachmentRequest::CallerRequested(close_action()))
        .await
        .unwrap();
    assert_eq!(
        agent
            .invoke(prompt("third"), Submitter::owner(close_action()))
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    assert_eq!(hook_calls.load(Ordering::SeqCst), 3);
    agent.close(close_action()).await.unwrap();
    drop(agent);
    let restored = attached_agent(
        provider,
        SessionManager::open(
            Some(local_id),
            storage,
            std::sync::Arc::new(
                nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        restored
            .session_manager()
            .snapshot()
            .await
            .unwrap()
            .provider_context,
        provider_id
    );
    let recovered = restored
        .enqueue(prompt("first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    assert_eq!(recovered.wait().await, Ok(ExecutionOutcome::Completed));
    assert_eq!(
        restored
            .session_manager()
            .snapshot()
            .await
            .unwrap()
            .invocations
            .len(),
        3
    );
    assert_eq!(
        restored
            .invoke(prompt("fourth"), Submitter::owner(close_action()))
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    let saved = restored.session_manager().snapshot().await.unwrap();
    assert_eq!(saved.invocations.len(), 4);
    for (record, id) in saved
        .invocations
        .iter()
        .zip(["first", "second", "third", "fourth"])
    {
        assert_eq!(record.request.execution_id.as_str(), id);
        assert_eq!(record.result, Some(Ok(ExecutionOutcome::Completed)));
        assert_eq!(record.events.len(), 2);
        assert_eq!(
            record.events[0].update(),
            &ExecutionUpdate::Message(MessageChunk::text(id))
        );
        assert_eq!(
            record.events[1].update(),
            &ExecutionUpdate::Finished(ExecutionOutcome::Completed)
        );
    }
    restored.close(close_action()).await.unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn agent_queue_and_native_steering_share_one_acp_execution_at_a_time() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("steering-injected", 32);
    let manager = SessionManager::open(
        Some(SessionId::new("scheduled").unwrap()),
        Arc::new(InMemoryStorage::new()),
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
    let mut events = agent.subscribe();
    let first = agent
        .enqueue(prompt("first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    assert_eq!(
        events
            .next()
            .await
            .unwrap()
            .unwrap()
            .execution_id()
            .as_str(),
        "first"
    );
    let second = agent
        .enqueue(prompt("second"), Submitter::owner(close_action()))
        .await
        .unwrap();
    assert!(
        matches!(agent.steer(prompt("adjust-first"), Submitter::owner(close_action())).await.unwrap(),
        SteeringDelivery::Injected { target, .. } if target.as_str() == "first")
    );
    assert_eq!(first.wait().await.unwrap(), ExecutionOutcome::Completed);
    loop {
        let event = events.next().await.unwrap().unwrap();
        if event.execution_id().as_str() == "second" {
            break;
        }
    }
    assert!(
        matches!(agent.steer(prompt("adjust-second"), Submitter::owner(close_action())).await.unwrap(),
        SteeringDelivery::Injected { target, .. } if target.as_str() == "second")
    );
    assert_eq!(second.wait().await.unwrap(), ExecutionOutcome::Completed);
    let saved = agent.session_manager().snapshot().await.unwrap();
    assert_eq!(saved.invocations.len(), 4);
    for id in ["first", "second"] {
        let record = saved
            .invocations
            .iter()
            .find(|r| r.request.execution_id.as_str() == id)
            .unwrap();
        assert_eq!(record.result, Some(Ok(ExecutionOutcome::Completed)));
        assert!(record
            .events
            .iter()
            .all(|e| e.execution_id().as_str() == id));
    }
    agent.close(close_action()).await.unwrap();
    assert_gone(&root, "pid");
}

/// A turn is steered only by who started it: a grant's input sent while the
/// owner's turn runs is not injected into it, and runs as a turn of its own
/// saved with the grant, which the grant can then steer.
#[tokio::test]
async fn native_steering_from_another_initiator_waits_for_its_own_turn() {
    use nessa_agent_domain::agent_execution::executions::{GrantInitiator, Initiation};
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("steering-injected", 32);
    let manager = SessionManager::open(
        Some(SessionId::new("steered-by-another").unwrap()),
        Arc::new(InMemoryStorage::new()),
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
    let mut events = agent.subscribe();
    let first = agent
        .enqueue(prompt("first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    assert_eq!(
        events
            .next()
            .await
            .unwrap()
            .unwrap()
            .execution_id()
            .as_str(),
        "first"
    );
    let grant = Initiation::checked_grant(GrantInitiator::new("receiver", 3).unwrap());
    let driver = || Submitter::new(close_action(), grant.clone());
    let SteeringDelivery::Queued(steered) = agent.steer(prompt("driver"), driver()).await.unwrap()
    else {
        panic!("another initiator's input is queued, never injected");
    };
    assert!(matches!(
        agent.steer(prompt("owner-ends-first"), Submitter::owner(close_action())).await.unwrap(),
        SteeringDelivery::Injected { target, .. } if target.as_str() == "first"
    ));
    assert_eq!(first.wait().await.unwrap(), ExecutionOutcome::Completed);
    loop {
        let event = events.next().await.unwrap().unwrap();
        if event.execution_id().as_str() == "driver" {
            break;
        }
    }
    assert!(matches!(
        agent.steer(prompt("grant-ends-its-own"), driver()).await.unwrap(),
        SteeringDelivery::Injected { target, .. } if target.as_str() == "driver"
    ));
    assert_eq!(steered.wait().await.unwrap(), ExecutionOutcome::Completed);
    let saved = agent.session_manager().snapshot().await.unwrap();
    let record = |id: &str| {
        saved
            .invocations
            .iter()
            .find(|record| record.request.execution_id.as_str() == id)
            .unwrap()
    };
    assert_eq!(record("first").initiation, Initiation::owner());
    assert_eq!(record("driver").initiation, grant);
    assert!(record("first")
        .events
        .iter()
        .all(|event| event.execution_id().as_str() == "first"
            && !matches!(event.update(), ExecutionUpdate::Message(chunk) if chunk.as_str().contains("driver") || chunk.as_str().contains("grant"))));
    agent.close(close_action()).await.unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn idle_generation_failure_is_reported_before_restoration_can_send_a_prompt() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("idle-config-change-once", 16);
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
    wait_until_gone(&root, "pid").await;
    let result = agent
        .invoke(prompt("must-not-send"), Submitter::owner(close_action()))
        .await;
    assert!(matches!(result, Err(AgentError::Protocol(_))));
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(
        launches.len(),
        1,
        "preparation must not start another worker before surfacing failure"
    );
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.path().join("saved-session")).unwrap()).unwrap();
    assert_eq!(saved["history"], serde_json::json!([]));
    assert_eq!(
        agent
            .session_manager()
            .snapshot()
            .await
            .unwrap()
            .invocations[0]
            .events
            .len(),
        0
    );
    attach_agent(&agent, AttachmentRequest::AutomaticRecovery)
        .await
        .unwrap();
    assert_eq!(
        agent
            .invoke(
                prompt("safe-after-observed-failure"),
                Submitter::owner(close_action())
            )
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    let snapshot = agent.session_manager().snapshot().await.unwrap();
    assert_eq!(snapshot.invocations[1].events.len(), 2);
    assert_eq!(
        snapshot.invocations[1].result,
        Some(Ok(ExecutionOutcome::Completed))
    );
    agent.close(close_action()).await.unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.path().join("saved-session")).unwrap()).unwrap();
    assert_eq!(
        saved["history"],
        serde_json::json!(["safe-after-observed-failure"])
    );
    assert_gone(&root, "pid");
}

struct PauseCancelledFinish {
    audit: RecordingAudit,
    gate: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
}
impl ExecutionAudit for PauseCancelledFinish {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            let cancelled = matches!(&record, ExecutionAuditRecord::Finished(finish) if finish.result() == &Ok(ExecutionOutcome::Cancelled));
            self.audit.record(record).await?;
            if cancelled {
                let gate = self.gate.lock().unwrap().take();
                if let Some((entered, released)) = gate {
                    entered.send(()).unwrap();
                    released.await.unwrap();
                }
            }
            Ok(())
        })
    }
}
fn pause_cancelled_provider() -> (
    TempDir,
    AcpBinding<Claude>,
    oneshot::Receiver<()>,
    oneshot::Sender<()>,
) {
    let (root, mut config, model) = test_acp_configuration("cancelled-once", 16);
    config.shutdown_grace = Duration::from_secs(3);
    let (entered, waiting) = oneshot::channel();
    let (release, released) = oneshot::channel();
    let audit = Arc::new(PauseCancelledFinish {
        audit: RecordingAudit::default(),
        gate: Mutex::new(Some((entered, released))),
    });
    let provider =
        AcpBinding::<Claude>::new(config, &model, TokenLimits::new(900, 100).unwrap(), audit)
            .unwrap();
    (root, provider, waiting, release)
}

#[tokio::test]
async fn explicit_turn_cancel_finishes_that_turn_and_keeps_the_provider_process() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("turn-cancel", 32);
    let agent = attached_agent(
        Arc::new(provider),
        SessionManager::open(
            None,
            Arc::new(InMemoryStorage::new()),
            std::sync::Arc::new(
                nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    assert!(agent.supports_turn_cancel());
    let mut events = agent.subscribe();
    let first = agent
        .enqueue(prompt("first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    timeout(Duration::from_secs(5), async {
        loop {
            let event = events.next().await.unwrap().unwrap();
            if event.update() == &ExecutionUpdate::Message(MessageChunk::text("running")) {
                break;
            }
        }
    })
    .await
    .unwrap();
    agent
        .cancel_turn(ExecutionId::new("first").unwrap())
        .await
        .unwrap();
    assert_eq!(first.wait().await, Ok(ExecutionOutcome::Cancelled));
    assert_eq!(
        agent
            .enqueue(prompt("second"), Submitter::owner(close_action()))
            .await
            .unwrap()
            .wait()
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(launches.len(), 1);
    assert!(root.path().join("cancel-observed").exists());
    agent.close(close_action()).await.unwrap();
    assert_gone(&root, "pid");
}

/// The person's view of MIDTURN-005..007 through the Agent: Stop after a
/// Claude steer ends the turn cancelled and closes the agent, the next
/// message runs on a fresh process, and nothing is owed to be sent again.
#[tokio::test]
async fn stop_after_a_steer_restarts_the_agent_and_owes_nothing() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("steering-hold", 32);
    let agent = attached_agent(
        Arc::new(provider),
        SessionManager::open(
            None,
            Arc::new(InMemoryStorage::new()),
            std::sync::Arc::new(
                nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    let mut events = agent.subscribe();
    let first = agent
        .enqueue(prompt("first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    timeout(Duration::from_secs(5), async {
        loop {
            let event = events.next().await.unwrap().unwrap();
            if event.update() == &ExecutionUpdate::Message(MessageChunk::text("running:first")) {
                break;
            }
        }
    })
    .await
    .unwrap();
    assert!(matches!(
        agent
            .steer(prompt("joined"), Submitter::owner(close_action()))
            .await
            .unwrap(),
        SteeringDelivery::Injected { target, .. } if target.as_str() == "first"
    ));
    agent
        .cancel_turn(ExecutionId::new("first").unwrap())
        .await
        .unwrap();
    assert_eq!(first.wait().await, Ok(ExecutionOutcome::Cancelled));
    assert!(agent.owed_turns().await.is_empty());
    let second = agent
        .enqueue(prompt("second"), Submitter::owner(close_action()))
        .await
        .unwrap();
    timeout(Duration::from_secs(10), async {
        loop {
            let event = events.next().await.unwrap().unwrap();
            if event.execution_id().as_str() != "second" {
                continue;
            }
            let update = event.update();
            assert_ne!(
                update,
                &ExecutionUpdate::Message(MessageChunk::text("leaked:after-cancel"))
            );
            if update == &ExecutionUpdate::Message(MessageChunk::text("running:second")) {
                break;
            }
        }
    })
    .await
    .unwrap();
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(launches.len(), 2);
    agent
        .cancel_turn(ExecutionId::new("second").unwrap())
        .await
        .unwrap();
    assert_eq!(second.wait().await, Ok(ExecutionOutcome::Cancelled));
    agent.close(close_action()).await.unwrap();
    assert_gone(&root, "pid");
}

/// A steer the agent took after its turn ended is unconfirmed: never sent
/// again, the agent restarts, and the next message runs once
/// (MIDTURN-006, MIDTURN-007).
#[tokio::test]
async fn an_unconfirmed_steer_is_not_owed_and_the_next_message_runs_on_a_fresh_agent() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("steering-late", 32);
    let agent = attached_agent(
        Arc::new(provider),
        SessionManager::open(
            None,
            Arc::new(InMemoryStorage::new()),
            std::sync::Arc::new(
                nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    let mut events = agent.subscribe();
    let first = agent
        .enqueue(prompt("first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    timeout(Duration::from_secs(5), async {
        loop {
            let event = events.next().await.unwrap().unwrap();
            if event.update() == &ExecutionUpdate::Message(MessageChunk::text("running:first")) {
                break;
            }
        }
    })
    .await
    .unwrap();
    let steered = timeout(
        Duration::from_secs(10),
        agent.steer(prompt("late"), Submitter::owner(close_action())),
    )
    .await
    .expect("the steer settles");
    match &steered {
        Err(error) => assert!(
            error_is(error, &AgentError::SteeringUnconfirmed),
            "{error:?}"
        ),
        Ok(_) => panic!("a steer answered after its turn ended was confirmed"),
    }
    assert_eq!(
        timeout(Duration::from_secs(10), first.wait())
            .await
            .expect("first settles"),
        Ok(ExecutionOutcome::Completed)
    );
    assert!(agent.owed_turns().await.is_empty());
    let second = agent
        .enqueue(prompt("second"), Submitter::owner(close_action()))
        .await
        .unwrap();
    timeout(Duration::from_secs(10), async {
        loop {
            let event = events.next().await.unwrap().unwrap();
            if event.update() == &ExecutionUpdate::Message(MessageChunk::text("running:second")) {
                break;
            }
        }
    })
    .await
    .expect("the next message runs");
    agent
        .cancel_turn(ExecutionId::new("second").unwrap())
        .await
        .unwrap();
    assert_eq!(second.wait().await, Ok(ExecutionOutcome::Cancelled));
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(launches.len(), 2);
    assert_eq!(
        std::fs::read_to_string(root.path().join("steering-count")).unwrap(),
        "1"
    );
    agent.close(close_action()).await.unwrap();
    assert_gone(&root, "pid");
}

/// Whether `error`, or any failure it wraps, is `expected`.
fn error_is(error: &AgentError, expected: &AgentError) -> bool {
    error == expected || format!("{error:?}").contains(&format!("{expected:?}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelled_generation_is_sealed_while_terminal_audit_is_pending() {
    let _slot = process_test_slot().await;
    let (root, provider, waiting, release) = pause_cancelled_provider();
    let opened = provider
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let first = start(&opened, "cancelled-first").await;
    waiting.await.unwrap();
    let mut second = opened
        .session
        .execute(prompt("next-after-cancellation"), Arc::new(|| Ok(())));
    assert!(second
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_pending());
    release.send(()).unwrap();
    assert_eq!(first.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    assert_eq!(
        timeout(Duration::from_secs(5), second)
            .await
            .unwrap()
            .into_result(),
        Ok(ExecutionOutcome::Completed)
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(launches.len(), 2);
    assert_gone(&root, "pid");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queued_followup_resumes_after_provider_cancellation_without_losing_admission() {
    let _slot = process_test_slot().await;
    let (root, provider, waiting, release) = pause_cancelled_provider();
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
    let first = agent
        .enqueue(prompt("cancelled-first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    waiting.await.unwrap();
    let second = agent
        .enqueue(prompt("queued-followup"), Submitter::owner(close_action()))
        .await
        .unwrap();
    release.send(()).unwrap();
    assert_eq!(first.wait().await, Ok(ExecutionOutcome::Cancelled));
    assert_eq!(
        timeout(Duration::from_secs(5), second.wait())
            .await
            .unwrap(),
        Ok(ExecutionOutcome::Completed)
    );
    let snapshot = agent.session_manager().snapshot().await.unwrap();
    assert_eq!(snapshot.invocations.len(), 2);
    assert_eq!(
        snapshot.invocations[1].result,
        Some(Ok(ExecutionOutcome::Completed))
    );
    agent.close(close_action()).await.unwrap();
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(launches.len(), 2);
    assert_gone(&root, "pid");
}

struct FailReviewStorage {
    inner: InMemoryStorage,
    failed: Arc<AtomicBool>,
}

struct FailReviewLease {
    inner: Box<dyn SessionStorageLease>,
    failed: Arc<AtomicBool>,
}
impl SessionStorage for FailReviewStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(FailReviewLease {
                inner: self.inner.open(id).await?,
                failed: self.failed.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
/// The provider observations in a save, in order: the units are the only
/// account of what changed.
fn observations(units: &[SessionSaveUnit]) -> impl Iterator<Item = &ExecutionEvent> {
    units
        .iter()
        .flat_map(SessionSaveUnit::changes)
        .filter_map(|change| match change {
            SessionChange::ProviderObservation(event) => Some(event),
            _ => None,
        })
}
impl SessionStorageLease for FailReviewLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async move {
            let has_review = observations(&units)
                .any(|event| matches!(event.update(), ExecutionUpdate::PermissionRequested { .. }));
            if has_review && !self.failed.swap(true, Ordering::SeqCst) {
                return Err(StorageError::Io("review persistence rejected".into()));
            }
            self.inner.save_changes(binding, units).await
        })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}

#[tokio::test]
async fn observation_storage_failure_audits_execution_failure_without_fabricated_handle_loss() {
    let _slot = process_test_slot().await;
    let audit = Arc::new(RecordingAudit::default());
    let (root, provider) = test_acp_binding_with_audit("permission-stop", 16, audit.clone());
    let storage = Arc::new(FailReviewStorage {
        inner: InMemoryStorage::new(),
        failed: Arc::new(AtomicBool::new(false)),
    });
    let manager = SessionManager::open(
        None,
        storage,
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
    assert!(matches!(
        agent
            .invoke(
                prompt("fails-to-save-review"),
                Submitter::owner(close_action())
            )
            .await,
        Err(AgentError::StorageAfterExecution { .. })
    ));
    assert_gone(&root, "pid");
    let closures = audit.closures.lock().unwrap();
    assert_eq!(closures.len(), 1);
    assert_eq!(
        closures[0].closure().reason(),
        &PermissionCancellationReason::execution_failed()
    );
    assert_eq!(closures[0].origin(), &CancellationOrigin::Runtime);
    let cancellations = audit.records.lock().unwrap();
    assert_eq!(cancellations.len(), 1);
    assert_eq!(
        cancellations[0].request().execution_id().as_str(),
        "fails-to-save-review"
    );
    assert_eq!(
        cancellations[0].request().state(),
        PermissionStateView::Cancelled {
            reason: &PermissionCancellationReason::execution_failed()
        }
    );
    assert_eq!(cancellations[0].origin(), &CancellationOrigin::Runtime);
}

type DeclineSaveGate = Arc<Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>>;

struct FailSelectedDeclineStorage {
    inner: InMemoryStorage,
    gate: DeclineSaveGate,
}
struct FailSelectedDeclineLease {
    inner: Box<dyn SessionStorageLease>,
    gate: DeclineSaveGate,
}
impl SessionStorage for FailSelectedDeclineStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(FailSelectedDeclineLease {
                inner: self.inner.open(id).await?,
                gate: self.gate.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for FailSelectedDeclineLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async move {
            let selected = observations(&units).any(|event| {
                matches!(
                    event.update(),
                    ExecutionUpdate::ReviewDeclined(observation)
                        if observation.stage() == ReviewDeclineStage::Selected
                )
            });
            let gate = if selected {
                self.gate.lock().unwrap().take()
            } else {
                None
            };
            if let Some((entered, release)) = gate {
                entered.send(()).unwrap();
                release.await.unwrap();
                return Err(StorageError::Io(
                    "selected decline persistence rejected".into(),
                ));
            }
            self.inner.save_changes(binding, units).await
        })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}

struct DeclineBarrierAudit {
    declines: Mutex<Vec<ReviewDeclineRecord>>,
    cancellations: Mutex<Vec<PermissionCancellation>>,
    written: Mutex<Option<oneshot::Sender<()>>>,
}
impl ExecutionAudit for DeclineBarrierAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            match record {
                ExecutionAuditRecord::ReviewDeclined(record) => {
                    let written = record.delivery() == &PermissionAnswerDelivery::Written;
                    self.declines.lock().unwrap().push(record);
                    if written {
                        self.written
                            .lock()
                            .unwrap()
                            .take()
                            .unwrap()
                            .send(())
                            .unwrap();
                    }
                }
                ExecutionAuditRecord::Cancelled(record) => {
                    self.cancellations.lock().unwrap().push(record)
                }
                _ => {}
            }
            Ok(())
        })
    }
}

#[tokio::test]
async fn declined_review_survives_selected_save_failure_and_caller_loss() {
    let _slot = process_test_slot().await;
    let (save_entered, saving) = oneshot::channel();
    let (save_release, release) = oneshot::channel();
    let storage = InMemoryStorage::new();
    let manager = SessionManager::open(
        None,
        Arc::new(FailSelectedDeclineStorage {
            inner: storage.clone(),
            gate: Arc::new(Mutex::new(Some((save_entered, release)))),
        }),
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let (written, write_completed) = oneshot::channel();
    let audit = Arc::new(DeclineBarrierAudit {
        declines: Mutex::new(Vec::new()),
        cancellations: Mutex::new(Vec::new()),
        written: Mutex::new(Some(written)),
    });
    let (_root, config, model) = test_acp_configuration("declined-tool", 16);
    let provider = AcpBinding::<Claude>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        audit.clone(),
    )
    .unwrap();
    let agent = Agent::prepare(Arc::new(provider), manager, audit.clone())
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
    let mut events = agent.subscribe();
    let caller = tokio::spawn({
        let agent = agent.clone();
        async move {
            agent
                .invoke(
                    prompt("decline-storage-caller-loss"),
                    Submitter::owner(close_action()),
                )
                .await
        }
    });

    saving.await.unwrap();
    write_completed.await.unwrap();
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    save_release.send(()).unwrap();

    let final_observation = loop {
        let event = timeout(Duration::from_secs(3), events.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let ExecutionUpdate::ReviewDeclined(observation) = event.into_update() {
            break observation;
        }
    };
    assert_eq!(
        final_observation.stage(),
        ReviewDeclineStage::WriteConfirmed
    );
    agent.close(close_action()).await.unwrap();

    let snapshot = agent.session_manager().snapshot().await.unwrap();
    let record = &snapshot.invocations[0];
    let declines = record
        .events
        .iter()
        .filter_map(|event| match event.update() {
            ExecutionUpdate::ReviewDeclined(observation) => Some(observation),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(declines.len(), 2);
    assert_eq!(declines[0].stage(), ReviewDeclineStage::Selected);
    assert_eq!(declines[1].stage(), ReviewDeclineStage::WriteConfirmed);
    assert_eq!(declines[0].id(), declines[1].id());
    assert_eq!(declines[0].decline(), declines[1].decline());
    assert_eq!(declines[1].id(), final_observation.id());
    assert!(!record.events.iter().any(|event| matches!(
        event.update(),
        ExecutionUpdate::PermissionRequested { .. } | ExecutionUpdate::PermissionCancelled(_)
    )));
    let Err(AgentError::StorageAfterExecution {
        error: StorageError::Io(storage_error),
        execution_result,
    }) = record.result.as_ref().unwrap()
    else {
        panic!("storage failure and provider result must remain distinct: {record:?}");
    };
    assert_eq!(storage_error, "selected decline persistence rejected");
    let Err(AgentError::ExecutionObservation {
        error: observation_error,
        execution_result: Some(observed_provider_result),
    }) = execution_result.as_ref()
    else {
        panic!("local observation failure and provider result must remain distinct: {record:?}");
    };
    assert_eq!(observation_error.as_ref(), &AgentError::Closed);
    assert_eq!(
        observed_provider_result.as_ref(),
        &record
            .provider_report
            .as_ref()
            .expect("provider settlement remains independently retained")
            .clone()
            .into_result()
    );

    let audited = audit.declines.lock().unwrap();
    assert_eq!(audited.len(), 2);
    assert_eq!(audited[0].delivery(), &PermissionAnswerDelivery::Selected);
    assert_eq!(audited[1].delivery(), &PermissionAnswerDelivery::Written);
    assert_eq!(audited[0].id(), audited[1].id());
    assert_eq!(audited[1].id(), declines[1].id());
    assert_eq!(audited[0].decline(), audited[1].decline());
    assert!(audit.cancellations.lock().unwrap().is_empty());
}

#[tokio::test]
async fn dropping_agent_retains_reader_and_lease_until_handles_dropped_cleanup() {
    let _slot = process_test_slot().await;
    for resume_first in [false, true] {
        let audit = Arc::new(RecordingAudit::default());
        let (root, provider) = test_acp_binding_with_audit("echo", 16, audit.clone());
        let storage = Arc::new(InMemoryStorage::new());
        let id = SessionId::new("drop-protection").unwrap();
        let manager = SessionManager::open(
            Some(id.clone()),
            storage.clone(),
            std::sync::Arc::new(
                nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap();
        let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
        if resume_first {
            agent.close(close_action()).await.unwrap();
            attach_agent(&agent, AttachmentRequest::CallerRequested(close_action()))
                .await
                .unwrap();
            assert_eq!(
                agent
                    .invoke(
                        prompt("resumed-before-drop"),
                        Submitter::owner(close_action())
                    )
                    .await,
                Ok(ExecutionOutcome::Completed)
            );
        }
        drop(agent);
        let _released = timeout(Duration::from_secs(5), async {
            loop {
                match SessionManager::open(
                    Some(id.clone()),
                    storage.clone(),
                    std::sync::Arc::new(
                        nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(
                        ),
                    ),
                )
                .await
                {
                    Ok(manager) => break manager,
                    Err(StorageError::Busy) => tokio::task::yield_now().await,
                    Err(error) => panic!("unexpected lease result: {error:?}"),
                }
            }
        })
        .await
        .expect("drop cleanup releases the writer lease");
        assert_gone(&root, "pid");
        let closures = audit.closures.lock().unwrap();
        assert_eq!(closures.len(), if resume_first { 2 } else { 1 });
        let closure = closures.last().unwrap();
        assert_eq!(
            closure.closure().reason(),
            &PermissionCancellationReason::session_handles_dropped()
        );
        assert_eq!(closure.origin(), &CancellationOrigin::Runtime);
    }
}

#[tokio::test]
async fn repeated_oversized_prompts_leave_the_same_context_ready_for_valid_input() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("echo", 16);
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
    for index in 0..24 {
        let request = ExecutionRequest {
            user_message: UserMessage::text_only(PromptText::new("\u{0}".repeat(2048)).unwrap()),
            ..prompt(&format!("oversized-{index}"))
        };
        assert!(
            matches!(
                agent.invoke(request, Submitter::owner(close_action())).await,
                Err(AgentError::MessageTooLarge { max_bytes, .. }) if max_bytes == TEST_FRAME_BYTES
            ),
            "rejection {index}"
        );
    }
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.path().join("saved-session")).unwrap()).unwrap();
    assert_eq!(
        saved["history"],
        serde_json::json!([]),
        "no rejected prompt reached the provider"
    );
    assert!(!root.path().join("cancel-observed").exists());
    assert_eq!(
        agent
            .invoke(
                prompt("valid-after-rejections"),
                Submitter::owner(close_action())
            )
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    let snapshot = agent.session_manager().snapshot().await.unwrap();
    assert_eq!(snapshot.invocations.len(), 25);
    for (index, invocation) in snapshot.invocations[..24].iter().enumerate() {
        assert_eq!(
            invocation.request.execution_id.as_str(),
            format!("oversized-{index}")
        );
        assert!(matches!(
            &invocation.result,
            Some(Err(AgentError::MessageTooLarge {
                max_bytes: TEST_FRAME_BYTES,
                ..
            }))
        ));
        assert_eq!(
            &invocation.acknowledgement,
            &SubmissionAcknowledgement::Acknowledged
        );
    }
    assert_eq!(
        snapshot.invocations[24].request.execution_id.as_str(),
        "valid-after-rejections"
    );
    assert_eq!(
        snapshot.invocations[24].result,
        Some(Ok(ExecutionOutcome::Completed))
    );
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(launches.len(), 1);
    agent.close(close_action()).await.unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn repeated_failed_restoration_recovers_on_the_same_agent() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("resume-retry", 16);
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let agent = attached_agent(Arc::new(provider), manager).await.unwrap();
    assert_eq!(
        agent
            .invoke(
                prompt("initial-context-work"),
                Submitter::owner(close_action())
            )
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    agent.close(close_action()).await.unwrap();
    std::fs::write(root.path().join("new-session-refused"), "").unwrap();
    for index in 0..24 {
        assert_eq!(
            attach_agent(&agent, AttachmentRequest::CallerRequested(close_action()),).await,
            Err(AgentError::ContextNotRestored {
                diagnostic: Some(ProviderDiagnostic::new("restore failed")),
            }),
            "restoration {index} must reach the provider rather than exhaust the reader queue"
        );
    }
    std::fs::remove_file(root.path().join("new-session-refused")).unwrap();
    std::fs::write(root.path().join("resume-healthy"), "ready").unwrap();
    attach_agent(&agent, AttachmentRequest::CallerRequested(close_action()))
        .await
        .unwrap();
    assert_eq!(
        agent
            .invoke(prompt("after-recovery"), Submitter::owner(close_action()))
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    agent.close(close_action()).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(root.path().join("new-session-count")).unwrap(),
        "1"
    );
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.path().join("saved-session")).unwrap()).unwrap();
    assert_eq!(saved["history"].as_array().unwrap().len(), 2);
    let launches: Vec<i32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(
        launches.len(),
        50,
        "each refused resume opens one new session"
    );
    for pid in launches {
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    }
}

#[tokio::test]
async fn authentication_and_generic_provider_failures_keep_their_meaning_after_storage_reopen() {
    let _slot = process_test_slot().await;
    for (mode, expected) in [
        (
            "provider-auth-error",
            AgentError::AuthenticationRequired {
                diagnostic: Some(ProviderDiagnostic::new("Authentication required")),
            },
        ),
        (
            "provider-error",
            AgentError::Provider {
                code: -32001,
                diagnostic: Some(ProviderDiagnostic::new(
                    "provider plan does not allow this request",
                )),
            },
        ),
    ] {
        let (root, provider) = test_acp_binding(mode, 16);
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(RecordStorage::new(directory.path().join("sessions")).unwrap());
        let id = SessionId::new(mode).unwrap();
        let clock = Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        );
        let manager = SessionManager::open(Some(id.clone()), storage.clone(), clock.clone())
            .await
            .unwrap();
        let provider: Arc<dyn AgentProvider> = Arc::new(provider);
        let agent = attached_agent(provider.clone(), manager).await.unwrap();
        let final_result = agent
            .invoke(prompt("first"), Submitter::owner(close_action()))
            .await;
        let expected_final = if expected.authentication_required() {
            Err(expected.clone())
        } else {
            Err(AgentError::ExecutionObservation {
                error: Box::new(expected.clone()),
                execution_result: Some(Box::new(Err(expected.clone()))),
            })
        };
        assert_eq!(final_result, expected_final);
        agent.close(close_action()).await.unwrap();
        drop(agent);
        let restored = SessionManager::open(Some(id), storage, clock)
            .await
            .unwrap();
        let restored = Agent::prepare(provider, restored, Arc::new(RecordingAudit::default()))
            .await
            .unwrap();
        let snapshot = restored.session_manager().snapshot().await.unwrap();
        assert_eq!(snapshot.invocations[0].result, Some(final_result));
        if expected.authentication_required() {
            assert_eq!(
                snapshot.invocations[0]
                    .provider_report
                    .as_ref()
                    .expect("authentication refusal retains authoritative settlement")
                    .provider_result(),
                Some(&Err(expected))
            );
        }
        wait_until_gone(&root, "pid").await;
    }
}

#[tokio::test]
async fn unsigned_codex_startup_settles_queued_input_without_provider_report_and_restores_it() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_codex_binding("not-signed-in", 16);
    let provider = Arc::new(provider);
    let storage_root = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(storage_root.path().join("sessions")).unwrap());
    let id = SessionId::new("unsigned-codex").unwrap();
    let manager = SessionManager::open(
        Some(id.clone()),
        storage.clone(),
        Arc::new(nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let agent = Agent::prepare(
        provider.clone(),
        manager,
        Arc::new(RecordingAudit::default()),
    )
    .await
    .unwrap();
    let queued = agent
        .enqueue(prompt("unsigned-input"), Submitter::owner(close_action()))
        .await
        .unwrap();
    let result = attach_agent(&agent, AttachmentRequest::CallerRequested(close_action())).await;
    let auth = AgentError::AuthenticationRequired {
        diagnostic: Some(ProviderDiagnostic::new("Authentication required")),
    };
    assert_eq!(result, Err(auth.clone()));
    assert_eq!(queued.wait().await, Err(auth.clone()));
    let saved = agent.session_manager().snapshot().await.unwrap();
    assert_eq!(saved.invocations[0].provider_report, None);
    assert_eq!(saved.invocations[0].result, Some(Err(auth.clone())));
    wait_until_gone(&root, "pid").await;
    drop(agent);
    let manager = SessionManager::open(
        Some(id),
        storage,
        Arc::new(nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let restored = Agent::prepare(provider, manager, Arc::new(RecordingAudit::default()))
        .await
        .unwrap();
    assert_eq!(
        restored
            .session_manager()
            .snapshot()
            .await
            .unwrap()
            .invocations[0]
            .result,
        Some(Err(auth.clone()))
    );
    assert_eq!(
        restored
            .enqueue(prompt("unsigned-input"), Submitter::owner(close_action()))
            .await
            .unwrap()
            .wait()
            .await,
        Err(auth)
    );
}

#[tokio::test]
async fn claude_replaces_only_uninvoked_context_and_requires_resume_after_work() {
    let _process_slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("uninvoked-context", 16);
    let provider = Arc::new(provider);
    let storage_root = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(storage_root.path().join("sessions")).unwrap());
    let id = SessionId::new("uninvoked-native-context").unwrap();
    let open = || {
        let storage = storage.clone();
        let provider = provider.clone();
        let id = id.clone();
        async move {
            let manager = SessionManager::open(
                Some(id),
                storage,
                Arc::new(
                    nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
                ),
            )
            .await
            .unwrap();
            attached_agent(provider, manager).await
        }
    };
    let first = open().await.unwrap();
    let first_context = first
        .session_manager()
        .snapshot()
        .await
        .unwrap()
        .provider_context;
    first.close(close_action()).await.unwrap();
    drop(first);
    assert!(!root.path().join("saved-session").exists());
    let second = open().await.unwrap();
    let before_work = second.session_manager().snapshot().await.unwrap();
    assert_ne!(before_work.provider_context, first_context);
    assert!(before_work.invocations.is_empty());
    assert_eq!(
        second
            .invoke(prompt("first-work"), Submitter::owner(close_action()))
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    let used_context = second
        .session_manager()
        .snapshot()
        .await
        .unwrap()
        .provider_context;
    second.close(close_action()).await.unwrap();
    drop(second);
    let third = open().await.unwrap();
    let restored = third.session_manager().snapshot().await.unwrap();
    assert_eq!(restored.provider_context, used_context);
    assert_eq!(restored.invocations.len(), 1);
    assert!(root.path().join("resume-observed").exists());
    third.close(close_action()).await.unwrap();
    drop(third);
    std::fs::remove_file(root.path().join("saved-session")).unwrap();
    std::fs::write(root.path().join("new-session-refused"), "").unwrap();
    let error = open()
        .await
        .err()
        .expect("a refused resume whose new session fails too fails");
    assert!(matches!(error, AgentError::ContextNotRestored { .. }));
    let committed = storage.read_committed(id.clone()).await.unwrap().unwrap();
    let saved = committed.snapshot().unwrap();
    assert_eq!(saved.provider_context, used_context);
    assert_eq!(saved.invocations.len(), 1);
    assert!(saved.handoffs.is_empty());
    assert_eq!(
        std::fs::read_to_string(root.path().join("new-session-count")).unwrap(),
        "2"
    );
    std::fs::remove_file(root.path().join("new-session-refused")).unwrap();
    let fourth = open()
        .await
        .expect("a refused resume opens one new session by itself");
    let fresh = fourth.session_manager().snapshot().await.unwrap();
    assert_ne!(fresh.provider_context, used_context);
    assert_eq!(fresh.invocations.len(), 1);
    assert_eq!(fresh.handoffs.len(), 1);
    assert!(matches!(
        fresh.handoffs[0].kind,
        nessa_agent_engine::agent_execution::sessions::HandoffKind::Restart { .. }
    ));
    assert_eq!(fresh.handoffs[0].actor.principal_id(), "nessa");
    assert_eq!(
        std::fs::read_to_string(root.path().join("new-session-count")).unwrap(),
        "3"
    );
    fourth.close(close_action()).await.unwrap();
}

/// A message queued behind a turn that owes a restart runs once that turn
/// ends, on a fresh process: the restart ends the old process, not the
/// queue (MIDTURN-003, MIDTURN-006).
#[tokio::test]
async fn a_message_queued_behind_a_turn_that_owes_a_restart_runs_on_a_fresh_agent() {
    let _slot = process_test_slot().await;
    let (root, provider) = test_acp_binding("steering-detached", 32);
    let agent = attached_agent(
        Arc::new(provider),
        SessionManager::open(
            None,
            Arc::new(InMemoryStorage::new()),
            std::sync::Arc::new(
                nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    let mut events = agent.subscribe();
    let running = |text: &'static str| ExecutionUpdate::Message(MessageChunk::text(text));
    let first = agent
        .enqueue(prompt("first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    timeout(Duration::from_secs(5), async {
        while events.next().await.unwrap().unwrap().update() != &running("running:first") {}
    })
    .await
    .unwrap();
    let steered = timeout(
        Duration::from_secs(10),
        agent.steer(prompt("detached"), Submitter::owner(close_action())),
    )
    .await
    .expect("the steer settles");
    match &steered {
        Err(error) => assert!(
            error_is(error, &AgentError::SteeringUnconfirmed),
            "{error:?}"
        ),
        Ok(_) => panic!("a steer the agent took outside its turn was confirmed"),
    }
    let second = agent
        .enqueue(prompt("second"), Submitter::owner(close_action()))
        .await
        .unwrap();
    agent
        .cancel_turn(ExecutionId::new("first").unwrap())
        .await
        .unwrap();
    assert_eq!(
        timeout(Duration::from_secs(10), first.wait())
            .await
            .expect("first settles"),
        Ok(ExecutionOutcome::Cancelled)
    );
    timeout(Duration::from_secs(10), async {
        while events.next().await.unwrap().unwrap().update() != &running("running:second") {}
    })
    .await
    .expect("the queued message runs");
    agent
        .cancel_turn(ExecutionId::new("second").unwrap())
        .await
        .unwrap();
    assert_eq!(second.wait().await, Ok(ExecutionOutcome::Cancelled));
    assert!(agent.owed_turns().await.is_empty());
    let launches: Vec<u32> =
        serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap();
    assert_eq!(launches.len(), 2);
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn midturn_010_a_stop_the_agent_never_answers_closes_it_and_the_next_message_runs() {
    let _slot = process_test_slot().await;
    let (root, provider, clock) =
        test_acp_binding_on_clock("ignore-stop", Arc::new(RecordingAudit::default()), None);
    let agent = attached_agent(
        Arc::new(provider),
        SessionManager::open(
            None,
            Arc::new(InMemoryStorage::new()),
            Arc::new(
                nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    let mut events = agent.subscribe();
    let first = agent
        .enqueue(prompt("first"), Submitter::owner(close_action()))
        .await
        .unwrap();
    timeout(Duration::from_secs(10), events.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let hung: u32 = std::fs::read_to_string(root.path().join("pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let second = agent
        .enqueue(prompt("second"), Submitter::owner(close_action()))
        .await
        .unwrap();
    let stop = || agent.cancel_turn(ExecutionId::new("first").unwrap());
    stop().await.unwrap();
    clock.advance(SHUTDOWN_GRACE - Duration::from_millis(1));
    stop().await.unwrap();
    wait_for_file(&root, "cancel-observed").await;
    assert_eq!(launches(&root), [hung]);

    clock.advance(Duration::from_millis(1));
    assert_eq!(
        promptly(clock.passing(a_grace, first.wait())).await,
        Ok(ExecutionOutcome::Cancelled)
    );
    timeout(Duration::from_secs(10), async {
        while events
            .next()
            .await
            .unwrap()
            .unwrap()
            .execution_id()
            .as_str()
            != "second"
        {}
    })
    .await
    .expect("the queued message runs on a fresh agent");
    assert_eq!(launches(&root).len(), 2);
    clock
        .passing(a_grace, agent.close(close_action()))
        .await
        .unwrap();
    assert_eq!(second.wait().await, Ok(ExecutionOutcome::Cancelled));
    assert!(agent.owed_turns().await.is_empty());
    assert_gone(&root, "pid");
}

fn launches(root: &tempfile::TempDir) -> Vec<u32> {
    serde_json::from_slice(&std::fs::read(root.path().join("launches")).unwrap()).unwrap()
}

async fn stopped_turn(
    mode: &str,
) -> (
    SessionHarness,
    Arc<ManualClock>,
    tokio::task::JoinHandle<Result<ExecutionOutcome, AgentError>>,
) {
    let mut harness =
        SessionHarness::open_claude_on_clock(mode, Arc::new(RecordingAudit::default()), None).await;
    let clock = harness.clock.clone().unwrap();
    let active = start(&harness.opened, "first").await;
    next(&mut harness.opened).await;
    harness
        .session()
        .cancel_turn(ExecutionId::new("first").unwrap())
        .await
        .unwrap();
    (harness, clock, active)
}

#[tokio::test]
async fn midturn_010_a_setting_changed_after_stop_does_not_move_the_end_of_the_turn() {
    let _slot = process_test_slot().await;
    let (harness, clock, active) = stopped_turn("stop-then-setting").await;
    let change = harness.session().set_approval_mode(ApprovalMode::Auto);
    let grace = async {
        wait_for_file(&harness.root, "setting-asked").await;
        clock.advance(SHUTDOWN_GRACE);
    };
    let (changed, ()) = promptly(async { tokio::join!(change, grace) }).await;
    assert!(changed.is_err());
    assert_eq!(
        promptly(clock.passing(a_grace, active)).await.unwrap(),
        Ok(ExecutionOutcome::Cancelled)
    );
    assert_gone(&harness.root, "pid");
}

#[tokio::test]
async fn midturn_010_a_close_after_stop_keeps_its_own_grace() {
    let _slot = process_test_slot().await;
    let (harness, clock, active) = stopped_turn("stop-answered-late").await;
    let root = harness.root.path().to_owned();
    clock.advance(SHUTDOWN_GRACE - Duration::from_millis(1));
    let close_ends = nessa_agent_ports::clock::Clock::now(&*clock) + SHUTDOWN_GRACE;
    let close = harness
        .session()
        .shutdown(SessionCloseRequest::Explicit(close_action()));
    let late = async {
        while !clock.waits().iter().any(|wait| wait.deadline == close_ends) {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        clock.advance(Duration::from_millis(1));
        std::fs::write(root.join("release-answer"), "").unwrap();
        active.await.unwrap()
    };
    let (_, outcome) = promptly(async { tokio::join!(close, late) }).await;
    assert_eq!(outcome, Ok(ExecutionOutcome::Completed));
}

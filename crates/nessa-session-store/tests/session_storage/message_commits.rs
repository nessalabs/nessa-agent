//! The engine's message commits over the real record store: a save whose
//! acknowledgement is lost is retried once, and output past the record limit is
//! written in several saves. Two ignored tests measure what a save costs.
//!
//! ```text
//! SessionManagerProbe ──▶ PauseAfterSave ──▶ RecordStorage (SQLite)
//! ```
//!
//! Arrows show who calls whom.
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, ExecutionOutcome, Initiation, MessageChunk},
    prompts::{PromptText, UserMessage},
    sessions::{ExecutionSessionId, SessionId},
};
use nessa_agent_engine::agent_execution::{
    executions::{ExecutionEvent, ExecutionRequest, ExecutionUpdate, SubmissionMode},
    permissions::ActionContext,
    providers::ProviderIdentity,
    sessions::{
        records::fold_changes, InvocationRecord, ProviderContext, SessionChange, SessionLoad,
        SessionManagerProbe, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit,
        SessionSnapshot, SessionStorage, SessionStorageLease, StorageError, StorageFuture,
        SubmissionAcknowledgement,
    },
};
use nessa_agent_ports::agent_execution::sessions::queued_turn;
use nessa_session_store::RecordStorage;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::sync::{Barrier, Semaphore};

/// A lease that stops after its save is stored and before it is acknowledged.
struct PauseAfterSave {
    inner: Arc<dyn SessionStorageLease>,
    pause_after: AtomicBool,
    started: Barrier,
    release: Semaphore,
}

impl SessionStorageLease for PauseAfterSave {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }

    fn save_changes(
        &self,
        generation: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async move {
            let receipt = self.inner.save_changes(generation, units).await?;
            if self.pause_after.swap(false, Ordering::SeqCst) {
                self.started.wait().await;
                self.release
                    .acquire()
                    .await
                    .expect("test releases save")
                    .forget();
            }
            Ok(receipt)
        })
    }

    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}

fn invocation(id: &str, complete: bool) -> InvocationRecord {
    let id = ExecutionId::new(id).unwrap();
    queued_turn::dispatched(InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: id.clone(),
            user_message: UserMessage::text_only(PromptText::new("input").unwrap()),
            estimated_input_tokens: 1,
            reserved_output_tokens: 1,
        },
        actor: ActionContext::new("user", "test", "invoke").unwrap(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Pending,
        events: if complete {
            vec![ExecutionEvent::new(
                id,
                ExecutionUpdate::Finished(ExecutionOutcome::Completed),
            )]
        } else {
            Vec::new()
        },
        scheduling: Vec::new(),
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: complete.then_some(ExecutionOutcome::Completed),
        result: complete.then_some(Ok(ExecutionOutcome::Completed)),
    })
}

fn text(id: &ExecutionId) -> ExecutionEvent {
    ExecutionEvent::new(
        id.clone(),
        ExecutionUpdate::Message(MessageChunk::text("chunk")),
    )
}

#[tokio::test]
async fn source_visible_commit_before_lost_ack_retries_same_generation_once() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("sessions")).unwrap());
    let id = SessionId::new("cancelled-save").unwrap();
    let inner = storage.open(id.clone()).await.unwrap();
    let opened = SessionChange::Opened {
        id: id.clone(),
        provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
        context: ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0),
    };
    let initial = fold_changes(None, std::slice::from_ref(&opened)).unwrap();
    inner
        .save_changes(
            inner.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![opened]).unwrap()],
        )
        .await
        .unwrap();
    let active = invocation("active", false);
    let active_id = active.request.execution_id.clone();
    let active = queued_turn::waiting(active);
    let mut input = vec![SessionChange::InputAccepted(Box::new(active.clone()))];
    input.extend(queued_turn::dispatch(&active));
    let initial = fold_changes(Some(&initial), &input).unwrap();
    inner
        .save_changes(
            inner.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(input).unwrap()],
        )
        .await
        .unwrap();
    let first = SessionChange::ProviderObservation(text(&active_id));
    let observed = fold_changes(Some(&initial), std::slice::from_ref(&first)).unwrap();
    let lease = Arc::new(PauseAfterSave {
        inner: Arc::from(inner),
        pause_after: AtomicBool::new(true),
        started: Barrier::new(2),
        release: Semaphore::new(0),
    });
    let pending_generation = lease.load().await.unwrap().binding().clone();
    let manager = Arc::new(SessionManagerProbe::resume(
        id,
        lease.clone(),
        pending_generation.clone(),
        initial,
        vec![SessionSaveUnit::new(vec![first]).unwrap()],
    ));
    manager.begin_dispatch(&active_id);
    let waiting = manager.clone();
    let caller_generation = pending_generation.clone();
    let caller = tokio::spawn(async move { waiting.flush_due_messages(caller_generation).await });
    lease.started.wait().await;
    let committed_rows: i64 =
        rusqlite::Connection::open(directory.path().join("sessions/records.sqlite3"))
            .unwrap()
            .query_row("SELECT COUNT(*) FROM event_records", [], |row| row.get(0))
            .unwrap();
    assert_eq!(
        committed_rows, 6,
        "record is visible before save acknowledgement"
    );
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    let evidence = tokio::time::timeout(std::time::Duration::from_secs(3), manager.evidence())
        .await
        .expect("cancellation releases manager evidence");
    assert_eq!(evidence.pending, 1);
    assert_eq!(evidence.observed.as_ref(), Some(&observed));
    assert_ne!(evidence.committed, Some(observed.clone()));
    assert_eq!(evidence.message_commit, Some(pending_generation.clone()));
    manager
        .flush_due_messages(pending_generation)
        .await
        .unwrap();
    assert_eq!(lease.load().await.unwrap().snapshot(), Some(&observed));
    manager.event(text(&active_id)).await.unwrap();
    manager.flush_observed().await.unwrap();
    let latest = lease.load().await.unwrap().snapshot().cloned().unwrap();
    assert_eq!(latest.invocations[0].events.len(), 2);
    assert_eq!(
        latest.invocations[0].events[0],
        latest.invocations[0].events[1]
    );
    let rows: i64 = rusqlite::Connection::open(directory.path().join("sessions/records.sqlite3"))
        .unwrap()
        .query_row("SELECT COUNT(*) FROM event_records", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        rows, 8,
        "the retry acknowledged one decision and the new generation stored equal content"
    );
    drop(manager);
    drop(lease);
    storage.shutdown().await.unwrap();
}

#[tokio::test]
#[ignore = "run explicitly to measure the local SQLite streaming commit cadence"]
async fn measure_growing_history_message_commit_latency() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("sessions")).unwrap());
    let id = SessionId::new("cadence-measurement").unwrap();
    let inner = storage.open(id.clone()).await.unwrap();
    let opened = SessionChange::Opened {
        id: id.clone(),
        provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
        context: ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0),
    };
    let initial = fold_changes(None, std::slice::from_ref(&opened)).unwrap();
    inner
        .save_changes(
            inner.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![opened]).unwrap()],
        )
        .await
        .unwrap();
    let active = invocation("active", false);
    let active_id = active.request.execution_id.clone();
    let active = queued_turn::waiting(active);
    let mut input = vec![SessionChange::InputAccepted(Box::new(active.clone()))];
    input.extend(queued_turn::dispatch(&active));
    let initial = fold_changes(Some(&initial), &input).unwrap();
    inner
        .save_changes(
            inner.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(input).unwrap()],
        )
        .await
        .unwrap();
    let current_binding = inner.load().await.unwrap().binding().clone();
    let manager =
        SessionManagerProbe::resume(id, Arc::from(inner), current_binding, initial, Vec::new());
    manager.begin_dispatch(&active_id);
    let mut latencies = Vec::new();
    let mut write_durations = Vec::new();
    let measurement_start = std::time::Instant::now();
    for index in 0..64 {
        let observed_at = std::time::Instant::now();
        manager.event(text(&active_id)).await.unwrap();
        let generation = manager.message_commit_due().await.unwrap();
        let writing_at = std::time::Instant::now();
        manager.flush_due_messages(generation).await.unwrap();
        write_durations.push(writing_at.elapsed());
        latencies.push(observed_at.elapsed());
        assert_eq!(
            manager.snapshot().await.unwrap().invocations[0]
                .events
                .len(),
            index + 1
        );
    }
    let elapsed = measurement_start.elapsed().as_secs_f64();
    latencies.sort_unstable();
    let percentile = |value: f64| {
        latencies[((latencies.len() - 1) as f64 * value).ceil() as usize].as_secs_f64() * 1000.0
    };
    let writing_seconds: f64 = write_durations
        .iter()
        .map(std::time::Duration::as_secs_f64)
        .sum();
    eprintln!(
        "sqlite_streaming_commit samples={} p50_ms={:.2} p95_ms={:.2} p99_ms={:.2} cadence_records_per_second={:.2} write_records_per_second={:.2} elapsed_seconds={:.2}",
        latencies.len(),
        percentile(0.50),
        percentile(0.95),
        percentile(0.99),
        latencies.len() as f64 / elapsed,
        write_durations.len() as f64 / writing_seconds,
        elapsed
    );
    drop(manager);
    storage.shutdown().await.unwrap();
}

/// A prior turn as a real one leaves it: `chunks` streamed text chunks of
/// about 120 bytes, then its end.
fn streamed_turn(id: &str, chunks: usize) -> InvocationRecord {
    let mut record = invocation(id, true);
    let execution_id = record.request.execution_id.clone();
    let finished = record.events.pop().expect("a complete turn ends");
    record.events = (0..chunks)
        .map(|index| {
            ExecutionEvent::new(
                execution_id.clone(),
                ExecutionUpdate::Message(MessageChunk::text(format!(
                    "{index:>4} {}",
                    "a reply streams in pieces like this one. ".repeat(3)
                ))),
            )
        })
        .collect();
    record.events.push(finished);
    record
}

#[tokio::test]
#[ignore = "run explicitly to measure what one save costs as a conversation's history grows"]
async fn measure_save_cost_as_history_grows() {
    const CHUNKS: usize = 40;
    const SAVES: usize = 32;
    for prior in [0usize, 100, 300, 1000] {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(RecordStorage::new(directory.path().join("sessions")).unwrap());
        let id = SessionId::new("save-cost").unwrap();
        let lease = storage.open(id.clone()).await.unwrap();
        let active = invocation("active", false);
        let active_id = active.request.execution_id.clone();
        let mut invocations: Vec<_> = (0..prior)
            .map(|index| streamed_turn(&format!("prior-{index}"), CHUNKS))
            .collect();
        invocations.push(active);
        let snapshot = SessionSnapshot {
            model_change: None,
            current_configuration: None,
            queue_history: queued_turn::queue_history(&invocations),
            lease: None,
            handoffs: Vec::new(),
            plan: None,
            earlier_plans: Vec::new(),
            views: Vec::new(),
            turn_outcomes: Vec::new(),
            posts: None,
            notes: Vec::new(),
            id: id.clone(),
            provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
            provider_context: ProviderContext::recorded_after(
                ExecutionSessionId::new("provider-session").unwrap(),
                0,
            ),
            invocations,
        };
        let mut binding = lease.load().await.unwrap().binding().clone();
        let mut folded: Option<SessionSnapshot> = None;
        let mut setup = vec![SessionChange::Opened {
            id: id.clone(),
            provider: snapshot.provider.clone(),
            context: snapshot.provider_context.clone(),
        }];
        for record in &snapshot.invocations {
            let mut input = record.clone();
            input.events.clear();
            input.result = None;
            input.local_outcome = None;
            let input = queued_turn::waiting(input);
            let dispatch = queued_turn::dispatch(&input);
            setup.push(SessionChange::InputAccepted(Box::new(input)));
            setup.extend(dispatch);
            setup.extend(
                record
                    .events
                    .iter()
                    .cloned()
                    .map(SessionChange::ProviderObservation),
            );
            if let Some(result) = &record.result {
                setup.push(SessionChange::LocalSettlement {
                    execution_id: record.request.execution_id.clone(),
                    before: None,
                    after: result.clone(),
                    local_outcome: record.local_outcome,
                });
            }
            let next = fold_changes(folded.as_ref(), &setup).unwrap();
            let receipt = lease
                .save_changes(
                    binding.clone(),
                    vec![SessionSaveUnit::new(std::mem::take(&mut setup)).unwrap()],
                )
                .await
                .unwrap();
            binding = receipt.next().clone();
            folded = Some(next);
        }
        assert_eq!(folded.as_ref(), Some(&snapshot));
        let text_bytes = prior * CHUNKS * 130;
        let clone_started = std::time::Instant::now();
        for _ in 0..SAVES {
            std::hint::black_box(snapshot.clone());
        }
        let clone_ms = clone_started.elapsed().as_secs_f64() * 1000.0 / SAVES as f64;
        let manager =
            SessionManagerProbe::resume(id, Arc::from(lease), binding, snapshot, Vec::new());
        manager.begin_dispatch(&active_id);
        let mut saves = Vec::new();
        for _ in 0..SAVES {
            manager.event(text(&active_id)).await.unwrap();
            let generation = manager.message_commit_due().await.unwrap();
            let started = std::time::Instant::now();
            manager.flush_due_messages(generation).await.unwrap();
            saves.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        saves.sort_by(f64::total_cmp);
        eprintln!(
            "save_cost prior_turns={prior} events={} history_kib={} save_p50_ms={:.2} save_max_ms={:.2} one_clone_ms={:.2}",
            prior * (CHUNKS + 1),
            text_bytes / 1024,
            saves[SAVES / 2],
            saves[SAVES - 1],
            clone_ms,
        );
        drop(manager);
        storage.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn dense_control_output_flushes_before_the_record_body_limit_and_reopens() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("sessions")).unwrap());
    let id = SessionId::new("large-output").unwrap();
    let inner = storage.open(id.clone()).await.unwrap();
    let opened = SessionChange::Opened {
        id: id.clone(),
        provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
        context: ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0),
    };
    let initial = fold_changes(None, std::slice::from_ref(&opened)).unwrap();
    inner
        .save_changes(
            inner.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![opened]).unwrap()],
        )
        .await
        .unwrap();
    let active = invocation("large-active", false);
    let active_id = active.request.execution_id.clone();
    let active = queued_turn::waiting(active);
    let mut input = vec![SessionChange::InputAccepted(Box::new(active.clone()))];
    input.extend(queued_turn::dispatch(&active));
    let initial = fold_changes(Some(&initial), &input).unwrap();
    inner
        .save_changes(
            inner.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(input).unwrap()],
        )
        .await
        .unwrap();
    let chunk = "\0".repeat(ExecutionEvent::MAX_MESSAGE_CHUNK_BYTES);
    let oversized: Vec<_> = (0..7)
        .map(|_| {
            SessionChange::ProviderObservation(ExecutionEvent::new(
                active_id.clone(),
                ExecutionUpdate::Message(MessageChunk::text(chunk.clone())),
            ))
        })
        .collect();
    assert_eq!(
        inner
            .save_changes(
                inner.load().await.unwrap().binding().clone(),
                vec![SessionSaveUnit::new(oversized).unwrap()],
            )
            .await,
        Err(StorageError::TooLarge)
    );
    assert_eq!(inner.load().await.unwrap().snapshot(), Some(&initial));
    let current_binding = inner.load().await.unwrap().binding().clone();
    let lease: Arc<dyn SessionStorageLease> = Arc::from(inner);
    let manager = SessionManagerProbe::resume(
        id.clone(),
        lease.clone(),
        current_binding,
        initial,
        Vec::new(),
    );
    manager.begin_dispatch(&active_id);
    for _ in 0..7 {
        manager
            .event(ExecutionEvent::new(
                active_id.clone(),
                ExecutionUpdate::Message(MessageChunk::text(chunk.clone())),
            ))
            .await
            .unwrap();
    }
    manager.flush_observed().await.unwrap();
    let saved = lease.load().await.unwrap().snapshot().cloned().unwrap();
    assert_eq!(saved.invocations[0].events.len(), 7);
    drop(manager);
    drop(lease);
    storage.shutdown().await.unwrap();
    drop(storage);

    let reopened = Arc::new(RecordStorage::new(directory.path().join("sessions")).unwrap());
    let lease = reopened.open_existing(id).await.unwrap().unwrap();
    let saved = lease.load().await.unwrap().snapshot().cloned().unwrap();
    assert_eq!(saved.invocations[0].events.len(), 7);
    let ExecutionUpdate::Message(last) = saved.invocations[0].events[6].update() else {
        panic!("last output is a message");
    };
    assert_eq!(last.as_str().len(), ExecutionEvent::MAX_MESSAGE_CHUNK_BYTES);
    drop(lease);
    reopened.shutdown().await.unwrap();
}

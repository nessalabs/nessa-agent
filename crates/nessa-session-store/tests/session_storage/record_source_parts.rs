use super::Command as SourceCommand;
use super::*;
use crate::{record_writer::RecordWriter, stream_fact::abort_partial_fact};
use event_stream::{
    EventId, EventReader, EventRuntime, EventSink, IncarnationId, LifecycleAction,
    LifecycleOperationId, LifecycleRequest, NewEvent, SchemaId, SchemaRef,
};
use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, Initiation},
    prompts::{PromptText, UserMessage},
    sessions::ExecutionSessionId,
};
use nessa_agent_ports::agent_execution::sessions::queued_turn;
use nessa_agent_ports::agent_execution::{
    executions::{ExecutionRequest, SubmissionMode},
    permissions::ActionContext,
    providers::ProviderIdentity,
    sessions::{
        records::{self, FactKey, FactKind},
        ChangeWatchError, ChangeWatchState, CommittedCompleteness, CommittedFreshness,
        CommittedViewState, InvocationRecord, ProviderContext, SessionChange,
        SessionSaveGeneration, SessionSaveUnit, SessionSnapshot, SessionStorage,
        SubmissionAcknowledgement,
    },
};
use nessa_session_records::{
    save_group::{Header, SaveIdentity, EMPTY_CHAIN},
    stream_fact::{self, FramedFact},
    TranscriptCheckpoint, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
};
use nessa_sync::replication::{
    application::{
        begin_pass, step, RecordSource, ReplicaStore, SourceError, StoreError, SyncError,
    },
    domain::{validate_page, Checkpoint, CommitPlan, Limits, Page, Record, ValidationError},
    infrastructure::{LoopbackClient, LoopbackReadConfig, LoopbackRecordServer, MemoryAuthorizer},
};
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    future::Future,
    io::{BufRead, BufReader, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpStream},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{mpsc::TryRecvError, Arc},
    task::{Context, Poll, Waker},
    thread,
    time::{Duration, Instant},
};

fn opening(session: &SessionId) -> SessionChange {
    SessionChange::Opened {
        id: session.clone(),
        provider: ProviderIdentity::new("provider", "model", "workspace").unwrap(),
        context: ProviderContext::Absent,
    }
}
fn test_save_frames(
    stream: &StreamKey,
    base: u64,
    generation: u64,
    changes: &[SessionChange],
    padding: usize,
) -> Vec<NewEvent> {
    let binding = SessionSaveGeneration::record(
        SessionId::new(stream.id.as_str()).unwrap(),
        stream.incarnation.0,
        base,
        generation,
    );
    let identity = SaveIdentity::binding(&binding).unwrap();
    let mut frames = Vec::new();
    let mut chain = EMPTY_CHAIN;
    for (ordinal, change) in changes.iter().enumerate() {
        let mut payload =
            nessa_session_records::snapshot::encode_semantic_batch(std::slice::from_ref(change))
                .unwrap();
        payload.resize(payload.len().max(padding), b' ');
        let header = Header::unit(identity.clone(), ordinal as u64, chain, &payload);
        chain = header.chain(payload.len() as u64);
        let unit = FramedFact {
            key: FactKey::new(FactKind::SaveUnit, None, ordinal as u64).unwrap(),
            body: header.encode(&payload),
        };
        frames.extend(stream_fact::frame_fact(&unit, base + frames.len() as u64 + 1).unwrap());
    }
    let complete = FramedFact {
        key: FactKey::new(FactKind::SaveComplete, None, changes.len() as u64).unwrap(),
        body: Header::unit(identity, changes.len() as u64, chain, &[]).encode(&[]),
    };
    frames.extend(stream_fact::frame_fact(&complete, base + frames.len() as u64 + 1).unwrap());
    frames
}

fn cached_receiver(
    cache: &Mutex<CommittedCache>,
    scope: Scope,
) -> Result<Arc<CachedCommittedRead>, StorageError> {
    let incarnation =
        uuid::Uuid::parse_str(scope.incarnation().as_str()).map_or([0; 16], |id| *id.as_bytes());
    let stream = StreamKey {
        id: StreamId::new(scope.stream().as_str()).unwrap(),
        incarnation: IncarnationId(incarnation),
    };
    super::cached_receiver(cache, scope, stream)
}

async fn append_opening(runtime: &RecordRuntime, stream: &StreamKey, session: &SessionId) -> u64 {
    let change = SessionChange::Opened {
        id: session.clone(),
        provider: ProviderIdentity::new("provider", "model", "workspace").unwrap(),
        context: ProviderContext::Absent,
    };
    let mut writer = RecordWriter::replay(runtime, session.clone(), stream.clone(), None)
        .await
        .unwrap();
    let original = writer.readable_snapshot().unwrap().binding().clone();
    let receipt = writer
        .save(
            runtime,
            None,
            original,
            &[SessionSaveUnit::new(vec![change]).unwrap()],
        )
        .await
        .unwrap();
    receipt.next().base()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn public_warm_reads_materialize_once_after_join_and_failed_bounds_do_not() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let session = SessionId::new("conversation").unwrap();
    let lease = storage.open(session.clone()).await.unwrap();
    let provider = ProviderIdentity::new("provider", "model", "workspace").unwrap();
    let mut snapshot = SessionSnapshot {
        model_change: None,
        current_configuration: None,
        id: session.clone(),
        provider: provider.clone(),
        provider_context: ProviderContext::Absent,
        invocations: Vec::new(),
        queue_history: Vec::new(),
        lease: None,
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        views: Vec::new(),
        turn_outcomes: Vec::new(),
        posts: None,
        notes: Vec::new(),
    };
    let mut changes = vec![SessionChange::Opened {
        id: session.clone(),
        provider,
        context: ProviderContext::Absent,
    }];
    for index in 0..8 {
        let record = queued_turn::waiting(InvocationRecord {
            decline: None,
            cancellation_delivery: None,
            resumed_from: None,
            target_event_offset: None,
            submission: SubmissionMode::Queued,
            request: ExecutionRequest {
                execution_id: ExecutionId::new(format!("e{index}")).unwrap(),
                user_message: UserMessage::text_only(PromptText::new("x".repeat(32761)).unwrap()),
                estimated_input_tokens: 1,
                reserved_output_tokens: 1,
            },
            actor: ActionContext::new("user", "surface", "request").unwrap(),
            initiation: Initiation::owner(),
            host_facts: None,
            notes: Vec::new(),
            handoff: None,
            acknowledgement: SubmissionAcknowledgement::Pending,
            events: Vec::new(),
            scheduling: Vec::new(),
            provider_report: None,
            local_cancellation: None,
            stop_asked: None,
            local_outcome: None,
            result: None,
        });
        snapshot.invocations.push(record.clone());
        changes.push(SessionChange::InputAccepted(Box::new(record)));
    }
    lease
        .save_changes(
            lease.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(changes).unwrap()],
        )
        .await
        .unwrap();
    let prior = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    let entry = storage
        .committed_views
        .lock()
        .unwrap()
        .values()
        .next()
        .unwrap()
        .clone();
    assert_eq!(
        entry
            .receiver
            .lock()
            .unwrap()
            .fold
            .snapshot_materializations(),
        1
    );
    for _ in 0..3 {
        let view = storage
            .read_committed(session.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(view.snapshot(), prior.snapshot());
        assert!(
            std::ptr::eq(view.snapshot().unwrap(), prior.snapshot().unwrap()),
            "warm reads share the immutable final-completion publication"
        );
        assert_eq!(
            entry
                .receiver
                .lock()
                .unwrap()
                .fold
                .snapshot_materializations(),
            1
        );
    }
    drop(lease);
    let (entered, waiting) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    *storage.committed_read_gate.lock().unwrap() = Some(CommittedReadGate {
        point: CommittedReadPoint::Joined,
        entered,
        release: gate,
    });
    let reading = tokio::spawn({
        let storage = storage.clone();
        let session = session.clone();
        async move { storage.read_committed(session).await }
    });
    tokio::time::timeout(
        Duration::from_secs(3),
        tokio::task::spawn_blocking(move || waiting.recv()),
    )
    .await
    .unwrap()
    .unwrap()
    .unwrap();
    let runtime = storage.runtime().await.unwrap();
    runtime
        .change_lifecycle(LifecycleRequest {
            expected: entry.stream.clone(),
            operation_id: LifecycleOperationId::new("delete-after-join").unwrap(),
            action: LifecycleAction::Delete,
        })
        .await
        .unwrap();
    release.send(()).unwrap();
    assert!(reading.await.unwrap().is_err());
    {
        let receiver = entry.receiver.lock().unwrap();
        assert_eq!(receiver.fold.snapshot_materializations(), 1);
        assert_eq!(receiver.fold.snapshot(), prior.snapshot());
        assert_eq!(receiver.fold.downloaded(), prior.downloaded());
        assert_eq!(receiver.fold.applied(), prior.position());
        assert_eq!(
            receiver.fold.status().freshness(),
            CommittedFreshness::Unknown
        );
        assert!(!entry.lifetime.is_pinned());
    }
    assert_eq!(prior.snapshot().unwrap().invocations.len(), 8);
    storage.shutdown().await.unwrap();
}

#[test]
fn a_committed_fold_keeps_a_decision_and_retries_a_race() {
    assert_eq!(
        committed_fold_error(TranscriptError::Decision(StorageError::AnotherVersion {
            found: None,
        })),
        StorageError::AnotherVersion { found: None }
    );
    assert_eq!(
        committed_fold_error(TranscriptError::Decision(StorageError::Corrupt(
            "schemaVersion is not an unsigned integer".into(),
        ))),
        StorageError::Corrupt("schemaVersion is not an unsigned integer".into())
    );
    assert_eq!(
        committed_fold_error(TranscriptError::Frame),
        StorageError::Corrupt("committed transcript: Frame".into())
    );
    assert_eq!(
        committed_fold_error(TranscriptError::Scope),
        StorageError::Corrupt("committed transcript: Scope".into())
    );
    for error in [
        TranscriptError::Position,
        TranscriptError::Checkpoint,
        TranscriptError::CheckpointTooLarge,
    ] {
        let label = format!("{error:?}");
        assert!(
            matches!(committed_fold_error(error), StorageError::Io(_)),
            "{label}"
        );
    }
}

/// A stored frame whose tag this build does not know is one gap. The chat
/// opens with no snapshot. Those bytes do not become a turn, and a retry
/// sees the same gap rather than an outage.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_frame_tag_is_a_gap_from_read_committed() {
    use event_stream::Payload;
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let session = SessionId::new("conversation").unwrap();
    let stream = runtime
        .create_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap();
    runtime
        .append(
            &stream,
            NewEvent {
                id: EventId::new("unknown-frame-tag").unwrap(),
                schema: SchemaRef {
                    id: SchemaId::new("nessa.fact-start").unwrap(),
                    version: 1,
                },
                payload: Payload::copy_from_slice(&[99]),
            },
        )
        .await
        .unwrap();
    let committed = storage.read_committed(session).await.unwrap().unwrap();
    assert!(committed.snapshot().is_none());
    assert_eq!(committed.downloaded(), 1);
    assert_eq!(committed.unreadable().len(), 1);
    assert_eq!(committed.unreadable()[0].id(), "1");
    assert!(committed.unreadable()[0].after_execution_id().is_none());
    assert!(!committed.unreadable_truncated());
    storage.shutdown().await.unwrap();
}

/// A save group written for one stream, copied as the same raw frames
/// into another, is a gap on the chat that received the copy. The header
/// names the other stream, so it is not adopted. The chat opens with no
/// snapshot, and each copied fact is its own line.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_group_from_another_stream_is_a_gap_from_read_committed() {
    use event_stream::{Cursor, PageLimits};
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let source = SessionId::new("conversation-a").unwrap();
    let source_stream = runtime
        .create_stream(&StreamId::new(source.as_str()).unwrap())
        .await
        .unwrap();
    append_opening(&runtime, &source_stream, &source).await;
    let bounds = runtime.bounds(&source_stream).await.unwrap();
    let page = runtime
        .read_after(
            &Cursor::new(source_stream, 0),
            PageLimits {
                max_records: 64,
                max_bytes: 1024 * 1024,
            },
            Some(&bounds.tail),
        )
        .await
        .unwrap();
    assert!(!page.records.is_empty());
    let foreign = SessionId::new("conversation-b").unwrap();
    let foreign_stream = runtime
        .create_stream(&StreamId::new(foreign.as_str()).unwrap())
        .await
        .unwrap();
    for record in page.records {
        runtime
            .append(&foreign_stream, record.event.clone())
            .await
            .unwrap();
    }
    let committed = storage.read_committed(foreign).await.unwrap().unwrap();
    assert!(committed.snapshot().is_none());
    assert_eq!(committed.downloaded(), 2);
    assert_eq!(
        committed
            .unreadable()
            .iter()
            .map(|part| part.id())
            .collect::<Vec<_>>(),
        ["1", "2"]
    );
    assert!(!committed.unreadable_truncated());
    storage.shutdown().await.unwrap();
}

#[test]
fn cache_accounts_actual_stream_key_copy_and_all_scope_copies() {
    let retained = |stream: &str| {
        let cache = Mutex::new(HashMap::new());
        let scope = Scope::new(
            id("receiver"),
            id("origin"),
            id(stream),
            id("incarnation"),
            physical_record_schema(),
            id("epoch"),
        );
        let entry = cached_receiver(&cache, scope).unwrap();
        assert_eq!(entry.stream.id.as_str(), stream);
        drop(entry);
        let bytes = cache_retained_bytes(&cache.lock().unwrap());
        bytes
    };
    let stream = "é".repeat(64);
    assert_eq!(retained(&stream) - retained("s"), 4 * (stream.len() - 1));
}
#[tokio::test]
async fn transient_metadata_failure_cannot_retire_exact_receiver() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("records")).unwrap();
    let session = SessionId::new("conversation").unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let stream = runtime
        .create_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap();
    append_opening(&runtime, &stream, &session).await;
    storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    let entry = storage
        .committed_views
        .lock()
        .unwrap()
        .values()
        .next()
        .unwrap()
        .clone();
    entry.lifetime.pin(true).unwrap();
    runtime.shutdown(Duration::from_secs(1)).await.unwrap();
    assert!(matches!(
        runtime.bounds(&stream).await,
        Err(StreamError::Closed)
    ));
    let cache = storage.committed_views.clone();
    let handle = Handle::current();
    tokio::task::spawn_blocking(move || retire_invalid_receivers(&cache, &runtime, &handle))
        .await
        .unwrap()
        .unwrap();
    assert!(!entry.lifetime.is_obsolete());
    assert!(entry.lifetime.is_pinned());
    for error in [
        StreamError::Closed,
        StreamError::AdmissionTimeout,
        StreamError::RuntimeFaulted("temporary".into()),
        StreamError::StoreCorrupt("unavailable proof".into()),
    ] {
        assert!(!invalid_stream(&error));
    }
    entry.lifetime.pin(false).unwrap();
    storage.shutdown().await.unwrap();
}
#[tokio::test]
async fn joined_source_observes_new_physical_tail_without_retargeting() {
    for partial in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
        let session = SessionId::new("conversation").unwrap();
        let runtime = storage.runtime().await.unwrap().clone();
        let stream = runtime
            .create_stream(&StreamId::new(session.as_str()).unwrap())
            .await
            .unwrap();
        append_opening(&runtime, &stream, &session).await;
        let initial = storage
            .read_committed(session.clone())
            .await
            .unwrap()
            .unwrap();
        let entry = storage
            .committed_views
            .lock()
            .unwrap()
            .values()
            .next()
            .unwrap()
            .clone();
        assert_eq!(
            entry
                .receiver
                .lock()
                .unwrap()
                .fold
                .snapshot_materializations(),
            1
        );
        let (entered, waiting) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        *storage.committed_read_gate.lock().unwrap() = Some(CommittedReadGate {
            point: CommittedReadPoint::Joined,
            entered,
            release: gate,
        });
        let reading = tokio::spawn({
            let storage = storage.clone();
            let session = session.clone();
            async move { storage.read_committed(session).await }
        });
        tokio::time::timeout(
            Duration::from_secs(3),
            tokio::task::spawn_blocking(move || waiting.recv()),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        let change = SessionChange::ProviderContext {
            before: ProviderContext::Absent,
            after: ProviderContext::recorded_after(ExecutionSessionId::new("context").unwrap(), 0),
        };
        let frames = test_save_frames(&stream, 2, 1, &[change], if partial { 100_000 } else { 0 });
        let appended = if partial { 2 } else { frames.len() };
        for event in &frames[..appended] {
            runtime.append(&stream, event.clone()).await.unwrap();
        }
        release.send(()).unwrap();
        let stale = tokio::time::timeout(Duration::from_secs(3), reading)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(
            entry
                .receiver
                .lock()
                .unwrap()
                .fold
                .snapshot_materializations(),
            1
        );
        assert_eq!(
            initial.snapshot().unwrap().provider_context,
            ProviderContext::Absent
        );
        assert_eq!(stale.position(), 2);
        assert_eq!(stale.downloaded(), 2);
        assert_eq!(stale.observed_head(), 2 + appended as u64);
        assert_eq!(stale.status().freshness(), CommittedFreshness::Stale);
        assert_eq!(
            stale.status().completeness(),
            CommittedCompleteness::Complete
        );
        let caught = storage
            .read_committed(session.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(caught.downloaded(), 2 + appended as u64);
        assert_eq!(caught.status().freshness(), CommittedFreshness::Current);
        if partial {
            assert_eq!(caught.position(), 2);
            assert_eq!(
                caught.status().completeness(),
                CommittedCompleteness::Partial
            );
            for event in &frames[appended..] {
                runtime.append(&stream, event.clone()).await.unwrap();
            }
            let sealed = storage
                .read_committed(session.clone())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(sealed.position(), 2 + frames.len() as u64);
            assert_eq!(sealed.status().freshness(), CommittedFreshness::Current);
            assert_eq!(
                sealed.status().completeness(),
                CommittedCompleteness::Complete
            );
        } else {
            assert_eq!(caught.position(), 4);
            assert_eq!(
                caught.status().completeness(),
                CommittedCompleteness::Complete
            );
        }
        storage.shutdown().await.unwrap();
    }
}
#[tokio::test]
async fn late_discovery_cannot_retire_current_receiver() {
    for order in [
        "late-old",
        "late-missing",
        "old-completion",
        "old-first",
        "missing-first",
    ] {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
        let session = SessionId::new("conversation").unwrap();
        let stream_id = StreamId::new(session.as_str()).unwrap();
        let runtime = storage.runtime().await.unwrap().clone();
        let missing = order.contains("missing");
        let old = if missing {
            None
        } else {
            let old = runtime.create_stream(&stream_id).await.unwrap();
            append_opening(&runtime, &old, &session).await;
            Some(old)
        };
        let delayed = if order.starts_with("late") || order == "old-completion" {
            let (entered, waiting) = mpsc::channel();
            let (release, gate) = mpsc::channel();
            *storage.committed_read_gate.lock().unwrap() = Some(CommittedReadGate {
                point: if order == "old-completion" {
                    CommittedReadPoint::Joined
                } else {
                    CommittedReadPoint::Lookup
                },
                entered,
                release: gate,
            });
            let reading = tokio::spawn({
                let storage = storage.clone();
                let session = session.clone();
                async move { storage.read_committed(session).await }
            });
            tokio::time::timeout(
                Duration::from_secs(3),
                tokio::task::spawn_blocking(move || waiting.recv()),
            )
            .await
            .unwrap()
            .unwrap()
            .unwrap();
            Some((reading, release))
        } else {
            let before = storage.read_committed(session.clone()).await.unwrap();
            assert_eq!(before.is_none(), missing);
            if let Some(view) = before {
                assert_eq!(view.position(), 2);
            }
            None
        };
        if let Some(old) = &old {
            runtime
                .change_lifecycle(LifecycleRequest {
                    operation_id: LifecycleOperationId::new("replace").unwrap(),
                    expected: old.clone(),
                    action: LifecycleAction::Reset,
                })
                .await
                .unwrap();
        } else {
            runtime.create_stream(&stream_id).await.unwrap();
        }
        let current = runtime.find_stream(&stream_id).await.unwrap().unwrap();
        if let Some(old) = &old {
            assert_ne!(old, &current);
        }
        append_opening(&runtime, &current, &session).await;
        let view = storage
            .read_committed(session.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(view.position(), 2);
        assert_eq!(view.incarnation(), incarnation_id(&current).as_str());
        let current_entry = storage
            .committed_views
            .lock()
            .unwrap()
            .values()
            .find(|entry| entry.stream == current)
            .unwrap()
            .clone();
        let before_release = cache_retained_bytes(&storage.committed_views.lock().unwrap());
        assert!(before_release >= current_entry.retained_bytes.load(Ordering::Acquire));
        if order == "old-completion" {
            let cache = storage.committed_views.lock().unwrap();
            assert_eq!(cache.len(), 2);
            assert!(cache
                .values()
                .any(|entry| entry.stream != current && Arc::strong_count(entry) > 1));
        }
        if let Some((reading, release)) = delayed {
            release.send(()).unwrap();
            let result = tokio::time::timeout(Duration::from_secs(3), reading)
                .await
                .unwrap()
                .unwrap();
            if missing {
                assert!(result.unwrap().is_none());
            } else {
                assert!(result.is_err(), "{order} must refuse old publication");
            }
        }
        assert!(
            !current_entry.lifetime.is_obsolete(),
            "{order} retired current receiver"
        );
        let repeated = storage
            .read_committed(session.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(view.snapshot(), repeated.snapshot());
        let change = SessionChange::ProviderContext {
            before: ProviderContext::Absent,
            after: ProviderContext::recorded_after(
                ExecutionSessionId::new("new-context").unwrap(),
                0,
            ),
        };
        for frame in test_save_frames(&current, 2, 1, &[change], 0) {
            runtime.append(&current, frame).await.unwrap();
        }
        let progressed = storage.read_committed(session).await.unwrap().unwrap();
        assert_eq!(progressed.position(), 4);
        assert_eq!(progressed.incarnation(), view.incarnation());
        assert!(!current_entry.lifetime.is_obsolete());
        assert_eq!(
            view.snapshot().unwrap().provider_context,
            ProviderContext::Absent
        );
        assert_eq!(repeated.snapshot(), view.snapshot());
        storage.shutdown().await.unwrap();
    }
}

#[test]
fn failed_source_join_releases_the_partial_pass() {
    let cache = Mutex::new(HashMap::new());
    let scope = Scope::new(
        id("receiver"),
        id("origin"),
        id("conversation"),
        id("incarnation"),
        physical_record_schema(),
        id("epoch"),
    );
    let entry = cached_receiver(&cache, scope.clone()).unwrap();
    let mut receiver = entry.receiver.lock().unwrap();
    receiver.through = Some(10);
    entry.lifetime.pin(true).unwrap();
    let stream = StreamKey {
        id: StreamId::new("conversation").unwrap(),
        incarnation: IncarnationId([0; 16]),
    };
    let frame = test_save_frames(
        &stream,
        0,
        0,
        &[opening(&SessionId::new("conversation").unwrap())],
        100_000,
    )
    .remove(0);
    let mut payload = vec![stream_fact::frame_tag(&frame).unwrap()];
    payload.extend_from_slice(frame.payload.as_bytes());
    receiver
        .fold
        .apply(&[Record {
            position: 1,
            id: id(frame.id.as_str()),
            scope: scope.clone(),
            payload,
        }])
        .unwrap();
    let (sender, _commands) = mpsc::sync_channel(1);
    let source = NessaRecordSource {
        worker: Arc::new(SourceWorker {
            sender: Some(sender),
            thread: Mutex::new(Some(thread::spawn(|| panic!("source failure")))),
        }),
        identity: RecordStreamIdentity::observed(
            StreamKey {
                id: StreamId::new("stream").unwrap(),
                incarnation: IncarnationId([0; 16]),
            },
            id("origin"),
        ),
    };
    receiver.fold.mark_stale();
    assert!(matches!(
        finish_owned_read(&mut receiver, &entry, Ok(()), source.finish()),
        Err(StorageError::ReadWorkerPanicked)
    ));
    assert_eq!(receiver.fold.snapshot_materializations(), 0);
    assert_eq!(receiver.fold.downloaded(), 1);
    assert_eq!(receiver.fold.applied(), 0);
    assert_eq!(
        receiver.fold.status().completeness(),
        CommittedCompleteness::Partial
    );
    assert_eq!(
        receiver.fold.status().freshness(),
        CommittedFreshness::Unknown
    );
    assert!(receiver.through.is_none());
    assert!(!entry.lifetime.is_pinned());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn replaced_and_missing_stream_keep_owned_entries_accounted() {
    for deleted in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
        let session = SessionId::new("conversation").unwrap();
        let runtime = storage.runtime().await.unwrap().clone();
        let stream = runtime
            .create_stream(&StreamId::new(session.as_str()).unwrap())
            .await
            .unwrap();
        storage
            .read_committed(session.clone())
            .await
            .unwrap()
            .unwrap();
        let scope = storage
            .committed_views
            .lock()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone();
        let entry = cached_receiver(&storage.committed_views, scope.clone()).unwrap();
        entry
            .retained_bytes
            .store(COMMITTED_VIEW_CACHE_BYTES, Ordering::Release);
        entry.lifetime.pin(true).unwrap();
        let retained = cache_retained_bytes(&storage.committed_views.lock().unwrap());
        let (release, gate) = mpsc::channel();
        let (entered, started) = mpsc::channel();
        let cache = storage.committed_views.clone();
        let owned = entry.clone();
        let old = thread::spawn(move || {
            let (sender, commands) = mpsc::sync_channel(1);
            let source = NessaRecordSource {
                worker: Arc::new(SourceWorker {
                    sender: Some(sender),
                    thread: Mutex::new(Some(thread::spawn(move || {
                        gate.recv().unwrap();
                        assert!(matches!(commands.recv().unwrap(), SourceCommand::Shutdown));
                    }))),
                }),
                identity: RecordStreamIdentity::observed(
                    StreamKey {
                        id: StreamId::new("stream").unwrap(),
                        incarnation: IncarnationId([0; 16]),
                    },
                    id("origin"),
                ),
            };
            let mut receiver = owned.receiver.lock().unwrap();
            entered.send(()).unwrap();
            let result = finish_owned_read(&mut receiver, &owned, Ok(()), source.finish())
                .and_then(|()| receiver.fold.committed_session(0).map(Some));
            publish_owned_read(&cache, &mut receiver, &owned, result)
        });
        started.recv().unwrap();
        runtime
            .change_lifecycle(LifecycleRequest {
                operation_id: LifecycleOperationId::new(if deleted {
                    "delete-owned"
                } else {
                    "reset-owned"
                })
                .unwrap(),
                expected: stream,
                action: if deleted {
                    LifecycleAction::Delete
                } else {
                    LifecycleAction::Reset
                },
            })
            .await
            .unwrap();
        let current = storage.read_committed(session.clone()).await;
        if deleted {
            assert!(current.unwrap().is_none());
        } else {
            assert!(matches!(current, Err(StorageError::ReadCapacity)));
        }
        assert!(entry.lifetime.is_obsolete());
        assert_eq!(
            entry.lifetime.pin(true),
            Err(StorageError::IdentityMismatch)
        );
        assert!(storage.committed_views.lock().unwrap().contains_key(&scope));
        assert_eq!(
            cache_retained_bytes(&storage.committed_views.lock().unwrap()),
            retained
        );
        release.send(()).unwrap();
        assert!(matches!(
            old.join().unwrap(),
            Err(StorageError::IdentityMismatch)
        ));
        assert!(!entry.lifetime.is_pinned());
        drop(entry);
        if !deleted {
            assert!(storage.read_committed(session).await.unwrap().is_some());
        }
        storage.shutdown().await.unwrap();
    }
}

#[test]
fn oversized_pinned_receiver_finishes_its_captured_pass() {
    let cache = Mutex::new(HashMap::new());
    let scope = Scope::new(
        id("receiver"),
        id("origin"),
        id("conversation"),
        id("incarnation"),
        physical_record_schema(),
        id("epoch"),
    );
    let entry = cached_receiver(&cache, scope.clone()).unwrap();
    {
        let mut receiver = entry.receiver.lock().unwrap();
        receiver.fold = TranscriptFold::from_test_snapshot(
            scope.clone(),
            nessa_session_records::snapshot::checkpoint::history_fixture(65),
            66,
        );
        receiver.through = Some(100);
        entry.retained_bytes.store(
            receiver_retained_bytes(&receiver.fold, &entry.scope),
            Ordering::Release,
        );
        entry.lifetime.pin(true).unwrap();
    }
    assert!(entry.retained_bytes.load(Ordering::Acquire) > COMMITTED_VIEW_CACHE_BYTES);
    let same = cached_receiver(&cache, scope.clone()).unwrap();
    assert!(Arc::ptr_eq(&entry, &same));
    assert_eq!(same.receiver.lock().unwrap().through, Some(100));
    let other = Scope::new(
        id("receiver"),
        id("origin"),
        id("other"),
        id("incarnation"),
        physical_record_schema(),
        id("epoch"),
    );
    assert!(matches!(
        cached_receiver(&cache, other.clone()),
        Err(StorageError::ReadCapacity)
    ));
    drop(same);
    entry.receiver.lock().unwrap().through = None;
    let _ = entry.lifetime.pin(false);
    drop(entry);
    let admitted = cached_receiver(&cache, other.clone()).unwrap();
    assert_eq!(admitted.scope, other);
    assert!(!cache.lock().unwrap().contains_key(&scope));
}
#[test]
fn pending_fact_crosses_cache_target_and_resumes_without_replay() {
    let cache = Mutex::new(HashMap::new());
    let scope = Scope::new(
        id("receiver"),
        id("origin"),
        id("conversation"),
        id("incarnation"),
        physical_record_schema(),
        id("epoch"),
    );
    let entry = cached_receiver(&cache, scope.clone()).unwrap();
    let frames = stream_fact::frame_fact(
        &FramedFact {
            key: FactKey::new(FactKind::SaveUnit, None, 0).unwrap(),
            body: vec![b'x'; 16 * 1024 * 1024],
        },
        65,
    )
    .unwrap();
    let physical = |position, event: &NewEvent| {
        let mut payload = vec![stream_fact::frame_tag(event).unwrap()];
        payload.extend_from_slice(event.payload.as_bytes());
        Record {
            position,
            id: id(event.id.as_str()),
            scope: scope.clone(),
            payload,
        }
    };
    {
        let mut receiver = entry.receiver.lock().unwrap();
        receiver.fold = TranscriptFold::from_test_snapshot(
            scope.clone(),
            nessa_session_records::snapshot::checkpoint::history_fixture(31),
            64,
        );
        assert!(receiver_retained_bytes(&receiver.fold, &scope) < COMMITTED_VIEW_CACHE_BYTES);
        receiver.through = Some(193);
        entry.lifetime.pin(true).unwrap();
        let prefix = frames[..128]
            .iter()
            .enumerate()
            .map(|(index, frame)| physical(65 + index as u64, frame))
            .collect::<Vec<_>>();
        receiver.fold.apply(&prefix).unwrap();
        entry.retained_bytes.store(
            receiver_retained_bytes(&receiver.fold, &scope),
            Ordering::Release,
        );
        assert_eq!(receiver.fold.downloaded(), 192);
        assert_eq!(receiver.fold.applied(), 64);
    }
    assert!(entry.retained_bytes.load(Ordering::Acquire) > COMMITTED_VIEW_CACHE_BYTES);
    drop(entry);
    let other = Scope::new(
        id("receiver"),
        id("origin"),
        id("other"),
        id("incarnation"),
        physical_record_schema(),
        id("epoch"),
    );
    assert!(matches!(
        cached_receiver(&cache, other),
        Err(StorageError::ReadCapacity)
    ));
    let resumed = cached_receiver(&cache, scope.clone()).unwrap();
    {
        let mut receiver = resumed.receiver.lock().unwrap();
        assert_eq!(receiver.through, Some(193));
        assert_eq!(receiver.fold.downloaded(), 192);
        let before = receiver.fold.snapshot().unwrap() as *const SessionSnapshot;
        let abort = stream_fact::test_abort_event(&frames[0], 192);
        receiver.fold.apply(&[physical(193, &abort)]).unwrap();
        assert_eq!(receiver.fold.downloaded(), 193);
        assert_eq!(receiver.fold.applied(), 64);
        assert_eq!(
            receiver.fold.snapshot().unwrap() as *const SessionSnapshot,
            before
        );
        receiver.fold.observe_source_head(&scope, 193).unwrap();
        receiver.through = None;
        resumed.lifetime.pin(false).unwrap();
        resumed.retained_bytes.store(
            receiver_retained_bytes(&receiver.fold, &scope),
            Ordering::Release,
        );
    }
    assert!(resumed.retained_bytes.load(Ordering::Acquire) < COMMITTED_VIEW_CACHE_BYTES);
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn storage_shutdown_waits_for_source_join_after_caller_cancellation() {
    let root = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(root.path().join("sessions")).unwrap());
    storage.initialize().await.unwrap();
    let session = SessionId::new("stream").unwrap();
    let mut watch = storage.watch_committed(&session).unwrap();
    let (finished, joined_worker) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let (entered, started) = mpsc::channel();
    let receipt = storage
        .owner
        .read(move || {
            assert!(Handle::try_current().is_err());
            let (sender, receiver) = mpsc::sync_channel(1);
            let source = NessaRecordSource {
                worker: Arc::new(SourceWorker {
                    sender: Some(sender),
                    thread: Mutex::new(Some(thread::spawn(move || {
                        gate.recv().unwrap();
                        assert!(matches!(receiver.recv().unwrap(), SourceCommand::Shutdown));
                        finished.send(()).unwrap();
                    }))),
                }),
                identity: RecordStreamIdentity::observed(
                    StreamKey {
                        id: StreamId::new("stream").unwrap(),
                        incarnation: IncarnationId([0; 16]),
                    },
                    id("origin"),
                ),
            };
            entered.send(()).unwrap();
            source.finish()
        })
        .await
        .unwrap();
    started.recv().unwrap();
    drop(receipt);
    let mut original_waiter = storage.shutdown();
    let mut context = Context::from_waker(Waker::noop());
    assert!(matches!(
        original_waiter.as_mut().poll(&mut context),
        Poll::Pending
    ));
    assert_eq!(storage.owner.initialize(), Err(StorageError::Closed));
    assert!(
        matches!(
            std::pin::pin!(watch.changed()).poll(&mut context),
            Poll::Ready(ChangeWatchState::Closed)
        ),
        "watch closes before held source joins"
    );
    assert!(
        matches!(
            storage.watch_committed(&session),
            Err(ChangeWatchError::Closed)
        ),
        "watch admission closes before held source joins"
    );
    let (original_completion, work) = storage.owner.close().unwrap();
    assert!(
        work.is_none(),
        "first shutdown already owns physical cleanup"
    );
    assert!(matches!(
        std::pin::pin!(original_completion.wait()).poll(&mut context),
        Poll::Pending
    ));
    assert!(matches!(joined_worker.try_recv(), Err(TryRecvError::Empty)));
    drop(original_waiter);
    let (retained_completion, work) = storage.owner.close().unwrap();
    assert!(work.is_none());
    assert!(
        Arc::ptr_eq(&original_completion, &retained_completion),
        "cancelled caller cannot replace the original completion owner"
    );
    assert!(matches!(
        std::pin::pin!(retained_completion.wait()).poll(&mut context),
        Poll::Pending
    ));
    assert!(
        matches!(joined_worker.try_recv(), Err(TryRecvError::Empty)),
        "cancelled caller cannot complete the held physical worker"
    );
    assert!(matches!(
        storage.open(SessionId::new("closed-writer").unwrap()).await,
        Err(StorageError::Closed)
    ));
    assert!(matches!(
        storage
            .read_committed(SessionId::new("closed-reader").unwrap())
            .await,
        Err(StorageError::Closed)
    ));
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), original_completion.wait())
        .await
        .expect("released physical source joins within fixture deadline")
        .unwrap();
    joined_worker.recv().unwrap();
    storage.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

fn id(value: &str) -> Id {
    Id::new(value).unwrap()
}

fn request(scope: Scope, after: u64, target: u64, max_records: usize) -> PageRequest {
    PageRequest {
        scope,
        after,
        target,
        max_records,
        max_payload_bytes: 128 * 1024,
        max_record_bytes: 128 * 1024,
    }
}

#[tokio::test]
async fn independent_committed_read_uses_physical_facts_while_a_writer_exists() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let session = SessionId::new("conversation").unwrap();
    assert!(storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .is_none());
    let runtime = storage.runtime().await.unwrap().clone();
    let stream = runtime
        .create_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap();
    let change = SessionChange::Opened {
        id: session.clone(),
        provider: ProviderIdentity::new("provider", "model", "workspace").unwrap(),
        context: ProviderContext::Absent,
    };
    let mut writer = RecordWriter::replay(&runtime, session.clone(), stream.clone(), None)
        .await
        .unwrap();
    let binding = writer.readable_snapshot().unwrap().binding().clone();
    writer
        .save(
            &runtime,
            None,
            binding,
            &[SessionSaveUnit::new(vec![change]).unwrap()],
        )
        .await
        .unwrap();
    let (first, second, third, fourth) = tokio::join!(
        storage.read_committed(session.clone()),
        storage.read_committed(session.clone()),
        storage.read_committed(session.clone()),
        storage.read_committed(session.clone()),
    );
    let view = first.unwrap().unwrap();
    for result in [second, third, fourth] {
        let concurrent = result.unwrap().unwrap();
        assert_eq!(concurrent.position(), 2);
        assert_eq!(view.snapshot(), concurrent.snapshot());
    }
    assert_eq!(view.position(), 2);
    assert_eq!(view.snapshot().unwrap().id, session);
    let unchanged = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(unchanged.position(), view.position());
    assert_eq!(unchanged.snapshot(), view.snapshot());
    let context = SessionChange::ProviderContext {
        before: ProviderContext::Absent,
        after: ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0),
    };
    let binding = writer.readable_snapshot().unwrap().binding().clone();
    writer
        .save(
            &runtime,
            None,
            binding,
            &[SessionSaveUnit::new(vec![context]).unwrap()],
        )
        .await
        .unwrap();
    let newer = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(newer.position(), 4);
    assert_eq!(
        newer.snapshot().unwrap().provider_context,
        ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0)
    );
    assert_eq!(
        view.snapshot().unwrap().provider_context,
        ProviderContext::Absent
    );
    assert_eq!(unchanged.snapshot(), view.snapshot());
    let mut snapshot = newer.snapshot().unwrap().clone();
    for index in 0..256 {
        let before = snapshot.provider_context.clone();
        let after = if index % 2 == 0 {
            ProviderContext::Absent
        } else {
            ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0)
        };
        let change = SessionChange::ProviderContext { before, after };
        snapshot = records::fold_changes(Some(&snapshot), std::slice::from_ref(&change)).unwrap();
        let binding = writer.readable_snapshot().unwrap().binding().clone();
        writer
            .save(
                &runtime,
                None,
                binding,
                &[SessionSaveUnit::new(vec![change]).unwrap()],
            )
            .await
            .unwrap();
    }
    let partial = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(partial.position(), 260);
    assert_eq!(partial.state(), CommittedViewState::Stale);
    let later = SessionChange::ProviderContext {
        before: snapshot.provider_context.clone(),
        after: ProviderContext::Absent,
    };
    let binding = writer.readable_snapshot().unwrap().binding().clone();
    writer
        .save(
            &runtime,
            None,
            binding,
            &[SessionSaveUnit::new(vec![later.clone()]).unwrap()],
        )
        .await
        .unwrap();
    let caught_up = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(caught_up.position(), 516);
    assert_eq!(caught_up.state(), CommittedViewState::Stale);
    assert_eq!(caught_up.snapshot(), Some(&snapshot));
    let hot = storage.read_committed(session).await.unwrap().unwrap();
    assert_eq!(hot.position(), 518);
    assert_eq!(
        hot.snapshot(),
        Some(&records::fold_changes(Some(&snapshot), &[later]).unwrap())
    );
    storage.shutdown().await.unwrap();
}

#[test]
fn transport_envelope_bound_fits_one_megabyte_frame() {
    let scope = 6 * (1 + 128);
    let echoed_request = 1 + scope + 5 * 8 + 1;
    let record_envelope = 8 + (1 + 128) + scope + 4;
    let maximum = echoed_request + MAX_PAGE_RECORDS * record_envelope + MAX_PAGE_PAYLOAD;
    assert!(maximum < nessa_sync::replication::infrastructure::MAX_FRAME_BYTES);
}

#[test]
fn busy_source_refuses_excess_reads_and_full_queue_does_not_hold_shutdown() {
    let (sender, receiver) = mpsc::sync_channel(SOURCE_QUEUE_CAPACITY);
    let worker = SourceWorker {
        sender: Some(sender),
        thread: Mutex::new(None),
    };
    let scope = Scope::new(
        id("receiver"),
        id("origin"),
        id("conversation"),
        id("incarnation"),
        physical_record_schema(),
        id("epoch"),
    );
    for _ in 0..64 {
        let (reply, _waiting_client) = mpsc::channel();
        assert_eq!(
            worker.enqueue(super::Command::Head(scope.clone(), reply)),
            Ok(())
        );
    }
    let (reply, _excess_client) = mpsc::channel();
    assert_eq!(
        worker.enqueue(super::Command::Head(scope, reply)),
        Err(SourceError::Unavailable)
    );
    drop(worker);
    for _ in 0..64 {
        assert!(matches!(
            receiver.try_recv(),
            Ok(super::Command::Head(_, _))
        ));
    }
    assert!(matches!(
        receiver.try_recv(),
        Err(TryRecvError::Disconnected)
    ));
}

#[tokio::test]
async fn head_hides_partial_attempt_until_seal_and_pages_remain_bounded() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let session = SessionId::new("conversation").unwrap();
    let stream = runtime
        .create_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap();
    let first = append_opening(&runtime, &stream, &session).await;
    assert_eq!(first, 2);
    let chunked = test_save_frames(
        &stream,
        first,
        1,
        &[SessionChange::ProviderContext {
            before: ProviderContext::Absent,
            after: ProviderContext::Absent,
        }],
        100_000,
    );
    runtime.append(&stream, chunked[0].clone()).await.unwrap();
    runtime.append(&stream, chunked[1].clone()).await.unwrap();
    let source = storage
        .record_source(&session, id("origin"))
        .await
        .unwrap()
        .unwrap();
    let scope = source.scope(id("receiver"), id("epoch"));
    let (source, before, wrong) = tokio::task::spawn_blocking(move || {
        let mut source = source;
        let before = source.head(&scope).unwrap();
        let wrong = source.page(&request(scope, 0, 3, 2));
        (source, before, wrong)
    })
    .await
    .unwrap();
    assert_eq!(before, first);
    assert_eq!(wrong, Err(SourceError::InvalidRequest));
    let scope = source.scope(id("receiver"), id("epoch"));
    let (source, oversized, unbounded) = tokio::task::spawn_blocking(move || {
        let mut source = source;
        let mut small = request(scope.clone(), 0, first, 2);
        small.max_payload_bytes = 1;
        let oversized = source.page(&small);
        let mut large = request(scope, 0, first, 2);
        large.max_payload_bytes = MAX_PAGE_PAYLOAD + 1;
        let unbounded = source.page(&large);
        (source, oversized, unbounded)
    })
    .await
    .unwrap();
    assert_eq!(oversized, Err(SourceError::OversizedRecord));
    assert_eq!(unbounded, Err(SourceError::InvalidRequest));
    for event in chunked.iter().skip(2) {
        runtime.append(&stream, event.clone()).await.unwrap();
    }
    let scope = source.scope(id("receiver"), id("epoch"));
    let (source, after, page) = tokio::task::spawn_blocking(move || {
        let mut source = source;
        let after = source.head(&scope).unwrap();
        let mut clone = source.clone();
        assert_eq!(clone.head(&scope), Ok(after));
        drop(clone);
        let page = source.page(&request(scope, 0, after, 2)).unwrap();
        (source, after, page)
    })
    .await
    .unwrap();
    assert_eq!(after, chunked.len() as u64 + first);
    assert_eq!(page.records.len(), 2);
    assert_eq!(page.records[0].position, 1);
    assert_eq!(page.records[1].position, 2);
    assert_eq!(page.records[1].payload[0], 1);
    let scope = source.scope(id("receiver"), id("epoch"));
    let maximum_piece = tokio::task::spawn_blocking(move || {
        let mut source = source;
        let mut request = request(scope, first + 1, after, 1);
        request.max_payload_bytes = MAX_PHYSICAL_RECORD_PAYLOAD_BYTES;
        request.max_record_bytes = MAX_PHYSICAL_RECORD_PAYLOAD_BYTES;
        source
            .page(&request)
            .unwrap()
            .records
            .remove(0)
            .payload
            .len()
    })
    .await
    .unwrap();
    assert_eq!(maximum_piece, MAX_PHYSICAL_RECORD_PAYLOAD_BYTES);
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn captured_head_and_historical_page_do_not_follow_a_later_suffix() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let session = SessionId::new("conversation").unwrap();
    let stream = runtime
        .create_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap();
    let first = append_opening(&runtime, &stream, &session).await;
    let mut reader = ReaderState {
        runtime: runtime.clone(),
        stream: stream.clone(),
        origin: id("origin"),
        head: 0,
        terminal_cache: storage.terminal_cache.clone(),
    };
    let captured = reader.check_stream().await.unwrap();

    let mut later = test_save_frames(
        &stream,
        first,
        1,
        &[SessionChange::ProviderContext {
            before: ProviderContext::Absent,
            after: ProviderContext::Absent,
        }],
        0,
    )
    .remove(0);
    later.schema = SchemaRef {
        id: SchemaId::new("foreign.schema").unwrap(),
        version: 1,
    };
    runtime.append(&stream, later).await.unwrap();
    assert_eq!(reader.advance_through(&captured).await, Ok(first));

    let source = storage
        .record_source(&session, id("origin"))
        .await
        .unwrap()
        .unwrap();
    let scope = source.scope(id("receiver"), id("epoch"));
    let (page, current_head) = tokio::task::spawn_blocking(move || {
        let mut source = source;
        let page = source.page(&request(scope.clone(), 0, first, 1));
        let current_head = source.head(&scope);
        (page, current_head)
    })
    .await
    .unwrap();
    assert_eq!(page.unwrap().records.len(), 1);
    assert_eq!(current_head, Err(SourceError::Unavailable));
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn captured_head_does_not_follow_a_later_seal() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let stream = runtime
        .create_stream(&StreamId::new("conversation").unwrap())
        .await
        .unwrap();
    let session = SessionId::new("conversation").unwrap();
    let first = append_opening(&runtime, &stream, &session).await;
    let frames = test_save_frames(
        &stream,
        first,
        1,
        &[SessionChange::ProviderContext {
            before: ProviderContext::Absent,
            after: ProviderContext::Absent,
        }],
        100_000,
    );
    runtime.append(&stream, frames[0].clone()).await.unwrap();
    runtime.append(&stream, frames[1].clone()).await.unwrap();
    let mut reader = ReaderState {
        runtime: runtime.clone(),
        stream: stream.clone(),
        origin: id("origin"),
        head: 0,
        terminal_cache: storage.terminal_cache.clone(),
    };
    let captured = reader.check_stream().await.unwrap();
    for frame in frames.iter().skip(2) {
        runtime.append(&stream, frame.clone()).await.unwrap();
    }
    assert_eq!(reader.advance_through(&captured).await, Ok(first));
    let current = reader.check_stream().await.unwrap();
    assert_eq!(
        reader.advance_through(&current).await,
        Ok(frames.len() as u64 + first)
    );
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn invalid_page_request_refuses_before_replaced_stream_metadata() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let session = SessionId::new("request-before-metadata").unwrap();
    let stream = runtime
        .create_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap();
    let source = storage
        .record_source(&session, id("origin"))
        .await
        .unwrap()
        .unwrap();
    let scope = source.scope(id("receiver"), id("epoch"));
    runtime
        .change_lifecycle(LifecycleRequest {
            operation_id: LifecycleOperationId::new("request-order-reset").unwrap(),
            expected: stream,
            action: LifecycleAction::Reset,
        })
        .await
        .unwrap();
    tokio::task::spawn_blocking(move || {
        let mut source = source;
        let valid = request(scope, 0, 1, 1);
        let mut invalid = Vec::new();
        let mut range = valid.clone();
        range.after = range.target;
        invalid.push(range);
        let mut count = valid.clone();
        count.max_records = 0;
        invalid.push(count);
        let mut count = valid.clone();
        count.max_records = MAX_PAGE_RECORDS + 1;
        invalid.push(count);
        let mut payload = valid.clone();
        payload.max_payload_bytes = 0;
        invalid.push(payload);
        let mut payload = valid.clone();
        payload.max_payload_bytes = MAX_PAGE_PAYLOAD + 1;
        invalid.push(payload);
        let mut record = valid.clone();
        record.max_record_bytes = 0;
        invalid.push(record);
        let mut record = valid.clone();
        record.max_record_bytes = MAX_PAGE_PAYLOAD + 1;
        invalid.push(record);
        for request in invalid {
            assert_eq!(source.page(&request), Err(SourceError::InvalidRequest));
            assert_eq!(
                source.bounded_page(&request),
                Err(SourceError::InvalidRequest)
            );
        }
        assert_eq!(source.page(&valid), Err(SourceError::IdentityChanged));
        assert_eq!(
            source.bounded_page(&valid),
            Err(SourceError::IdentityChanged)
        );
    })
    .await
    .unwrap();
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn abort_keeps_public_head_and_reset_or_delete_refuses_old_source() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let session = SessionId::new("conversation").unwrap();
    let stream = runtime
        .create_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap();
    let frames = test_save_frames(&stream, 0, 0, &[opening(&session)], 100_000);
    runtime.append(&stream, frames[0].clone()).await.unwrap();
    runtime.append(&stream, frames[1].clone()).await.unwrap();
    let observed = storage
        .record_identity(&session, id("origin"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        observed
            .scope(id("receiver"), id("epoch"))
            .stream()
            .as_str(),
        session.as_str()
    );
    let source = storage
        .record_source_expected(&session, &observed)
        .await
        .unwrap();
    let scope = source.scope(id("receiver"), id("epoch"));
    let (source, initial) = tokio::task::spawn_blocking(move || {
        let mut source = source;
        let head = source.head(&scope);
        (source, head)
    })
    .await
    .unwrap();
    assert_eq!(initial, Ok(0));
    abort_partial_fact(&runtime, &stream, &Cursor::new(stream.clone(), 0))
        .await
        .unwrap();
    let scope = source.scope(id("receiver"), id("epoch"));
    let (source, aborted) = tokio::task::spawn_blocking(move || {
        let mut source = source;
        let head = source.head(&scope);
        (source, head)
    })
    .await
    .unwrap();
    assert_eq!(aborted, Ok(0));
    let mut clone = source.clone();
    runtime
        .change_lifecycle(LifecycleRequest {
            operation_id: LifecycleOperationId::new("reset-test").unwrap(),
            expected: stream,
            action: LifecycleAction::Reset,
        })
        .await
        .unwrap();
    assert!(matches!(
        storage.record_source_expected(&session, &observed).await,
        Err(StorageError::IdentityMismatch)
    ));
    let scope = source.scope(id("receiver"), id("epoch"));
    let result = tokio::task::spawn_blocking(move || {
        let mut source = source;
        (source.head(&scope), clone.head(&scope))
    })
    .await
    .unwrap();
    assert_eq!(
        result,
        (
            Err(SourceError::IdentityChanged),
            Err(SourceError::IdentityChanged)
        )
    );
    let replacement = runtime
        .find_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap()
        .unwrap();
    let source = storage
        .record_source(&session, id("origin"))
        .await
        .unwrap()
        .unwrap();
    let scope = source.scope(id("receiver"), id("epoch"));
    runtime
        .change_lifecycle(LifecycleRequest {
            operation_id: LifecycleOperationId::new("delete-test").unwrap(),
            expected: replacement,
            action: LifecycleAction::Delete,
        })
        .await
        .unwrap();
    assert_eq!(
        tokio::task::spawn_blocking(move || {
            let mut source = source;
            source.head(&scope)
        })
        .await
        .unwrap(),
        Err(SourceError::IdentityChanged)
    );
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn foreign_scope_and_physical_schema_are_refused() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("sessions")).unwrap();
    let runtime = storage.runtime().await.unwrap().clone();
    let session = SessionId::new("conversation").unwrap();
    let stream = runtime
        .create_stream(&StreamId::new(session.as_str()).unwrap())
        .await
        .unwrap();
    let mut frame = test_save_frames(&stream, 0, 0, &[opening(&session)], 0).remove(0);
    frame.schema = SchemaRef {
        id: SchemaId::new("foreign.schema").unwrap(),
        version: 1,
    };
    runtime.append(&stream, frame).await.unwrap();
    let source = storage
        .record_source(&session, id("origin"))
        .await
        .unwrap()
        .unwrap();
    let scope = source.scope(id("receiver"), id("epoch"));
    let foreign = Scope::new(
        id("receiver"),
        id("other-origin"),
        id("conversation"),
        scope.incarnation().clone(),
        physical_record_schema(),
        id("epoch"),
    );
    let results = tokio::task::spawn_blocking(move || {
        let mut source = source;
        (source.head(&foreign), source.head(&scope))
    })
    .await
    .unwrap();
    assert_eq!(results.0, Err(SourceError::IdentityChanged));
    assert_eq!(results.1, Err(SourceError::Unavailable));
    storage.shutdown().await.unwrap();
}

fn project_saved_records(db: &Connection, scope: &Scope) -> Result<TranscriptFold, StoreError> {
    let mut fold = TranscriptFold::new(scope.clone()).map_err(|_| StoreError::Failed)?;
    drain_saved_records(db, scope, &mut fold)?;
    Ok(fold)
}

fn drain_saved_records(
    db: &Connection,
    scope: &Scope,
    fold: &mut TranscriptFold,
) -> Result<(), StoreError> {
    let mut statement = db
        .prepare(
            "SELECT position, event_id, payload FROM records WHERE position > ?1 ORDER BY position",
        )
        .map_err(|_| StoreError::Failed)?;
    let rows = statement
        .query_map([fold.downloaded() as i64], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Vec<u8>>(2)?,
            ))
        })
        .map_err(|_| StoreError::Failed)?;
    for row in rows {
        let (position, event_id, payload) = row.map_err(|_| StoreError::Failed)?;
        let position = u64::try_from(position).map_err(|_| StoreError::Failed)?;
        let record = Record {
            position,
            id: Id::new(event_id).map_err(|_| StoreError::Failed)?,
            scope: scope.clone(),
            payload,
        };
        fold.apply(std::slice::from_ref(&record))
            .map_err(|_| StoreError::Failed)?;
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct DurableProgress {
    scope: Scope,
    downloaded: u64,
    applied: u64,
    facts: u64,
    checkpoint: Vec<Vec<u8>>,
}

struct DurableReceiver {
    db: Connection,
    scope: Scope,
    lose_reply: bool,
}

impl DurableReceiver {
    fn open(path: &Path, scope: Scope, lose_reply: bool) -> Self {
        let db = Connection::open(path).unwrap();
        db.execute_batch(
                "CREATE TABLE IF NOT EXISTS progress (
                    receiver TEXT NOT NULL, origin TEXT NOT NULL, stream TEXT NOT NULL,
                    incarnation TEXT NOT NULL, schema_id TEXT NOT NULL, epoch TEXT NOT NULL,
                    downloaded INTEGER NOT NULL, applied INTEGER NOT NULL, facts INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS checkpoint_chunks (position INTEGER PRIMARY KEY, payload BLOB NOT NULL);
                CREATE TABLE IF NOT EXISTS records (
                    position INTEGER PRIMARY KEY, event_id TEXT NOT NULL UNIQUE,
                    payload BLOB NOT NULL
                );",
            )
            .unwrap();
        Self {
            db,
            scope,
            lose_reply,
        }
    }

    fn progress(&self) -> Result<Option<DurableProgress>, StoreError> {
        self.db
            .query_row(
                "SELECT receiver, origin, stream, incarnation, schema_id, epoch,
                            downloaded, applied, facts FROM progress",
                [],
                |row| {
                    let value = |index| -> rusqlite::Result<Id> {
                        let text: String = row.get(index)?;
                        Id::new(text).map_err(|_| rusqlite::Error::InvalidQuery)
                    };
                    Ok((
                        Scope::new(
                            value(0)?,
                            value(1)?,
                            value(2)?,
                            value(3)?,
                            value(4)?,
                            value(5)?,
                        ),
                        row.get::<_, i64>(6)?,
                        row.get::<_, i64>(7)?,
                        row.get::<_, i64>(8)?,
                    ))
                },
            )
            .optional()
            .map_err(|_| StoreError::Failed)?
            .map(|(scope, downloaded, applied, facts)| {
                let mut query = self
                    .db
                    .prepare("SELECT position,payload FROM checkpoint_chunks ORDER BY position")
                    .map_err(|_| StoreError::Failed)?;
                let rows = query
                    .query_map([], |row| {
                        Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
                    })
                    .map_err(|_| StoreError::Failed)?;
                let mut checkpoint = Vec::new();
                for row in rows {
                    let (position, bytes) = row.map_err(|_| StoreError::Failed)?;
                    if usize::try_from(position).map_err(|_| StoreError::Failed)?
                        != checkpoint.len()
                    {
                        return Err(StoreError::Failed);
                    }
                    checkpoint.push(bytes);
                }
                Ok(DurableProgress {
                    scope,
                    downloaded: u64::try_from(downloaded).map_err(|_| StoreError::Failed)?,
                    applied: u64::try_from(applied).map_err(|_| StoreError::Failed)?,
                    facts: u64::try_from(facts).map_err(|_| StoreError::Failed)?,
                    checkpoint,
                })
            })
            .transpose()
    }
}

impl ReplicaStore for DurableReceiver {
    fn load(&mut self, scope: &Scope) -> Result<Option<Checkpoint>, StoreError> {
        let Some(DurableProgress {
            scope: saved,
            downloaded,
            applied,
            facts,
            checkpoint,
        }) = self.progress()?
        else {
            return Ok(None);
        };
        if &saved != scope || saved != self.scope {
            return Err(StoreError::ScopeMismatch {
                saved: Box::new(saved),
                requested: Box::new(scope.clone()),
            });
        }
        let mut restored = TranscriptFold::restore(
            scope.clone(),
            applied,
            &TranscriptCheckpoint::from_chunks(checkpoint).map_err(|_| StoreError::Failed)?,
        )
        .map_err(|_| StoreError::Failed)?;
        drain_saved_records(&self.db, scope, &mut restored)?;
        let replayed = project_saved_records(&self.db, scope)?;
        if restored.downloaded() != downloaded
            || restored.applied() != applied
            || restored.fact_count() != facts
            || restored.snapshot() != replayed.snapshot()
            || replayed.applied() != applied
            || replayed.downloaded() != downloaded
        {
            return Err(StoreError::Failed);
        }
        Ok(Some(Checkpoint::new(saved, downloaded)))
    }

    fn apply(&mut self, plan: CommitPlan) -> Result<(), StoreError> {
        let (expected, next, records) = plan.into_parts();
        if expected.scope() != &self.scope || next.scope() != &self.scope {
            return Err(StoreError::ScopeMismatch {
                saved: Box::new(self.scope.clone()),
                requested: Box::new(next.scope().clone()),
            });
        }
        let saved = self.progress()?;
        if saved.as_ref().map_or(0, |saved| saved.downloaded) != expected.position() {
            return Err(StoreError::Stale);
        }
        let mut fold = match saved {
            Some(DurableProgress {
                applied,
                checkpoint,
                ..
            }) => TranscriptFold::restore(
                self.scope.clone(),
                applied,
                &TranscriptCheckpoint::from_chunks(checkpoint).map_err(|_| StoreError::Failed)?,
            )
            .map_err(|_| StoreError::Failed)?,
            None => TranscriptFold::new(self.scope.clone()).map_err(|_| StoreError::Failed)?,
        };
        let transaction = self.db.transaction().map_err(|_| StoreError::Failed)?;
        for record in records {
            transaction
                .execute(
                    "INSERT INTO records(position, event_id, payload) VALUES(?1, ?2, ?3)",
                    params![record.position as i64, record.id.as_str(), record.payload],
                )
                .map_err(|_| StoreError::ConflictingRecord)?;
        }
        drain_saved_records(&transaction, &self.scope, &mut fold)?;
        let applied = fold.applied();
        let facts = fold.fact_count();
        let checkpoint = fold.checkpoint().map_err(|_| StoreError::Failed)?;
        transaction
            .execute("DELETE FROM checkpoint_chunks", [])
            .map_err(|_| StoreError::Failed)?;
        for (position, chunk) in checkpoint.chunks().enumerate() {
            transaction
                .execute(
                    "INSERT INTO checkpoint_chunks VALUES (?1, ?2)",
                    params![position as i64, chunk],
                )
                .map_err(|_| StoreError::Failed)?;
        }
        transaction
            .execute("DELETE FROM progress", [])
            .map_err(|_| StoreError::Failed)?;
        transaction
            .execute(
                "INSERT INTO progress VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    self.scope.receiver().as_str(),
                    self.scope.origin().as_str(),
                    self.scope.stream().as_str(),
                    self.scope.incarnation().as_str(),
                    self.scope.schema().as_str(),
                    self.scope.access_epoch().as_str(),
                    next.position() as i64,
                    applied as i64,
                    facts as i64,
                ],
            )
            .map_err(|_| StoreError::Failed)?;
        transaction.commit().map_err(|_| StoreError::Failed)?;
        if self.lose_reply {
            self.lose_reply = false;
            Err(StoreError::Uncertain)
        } else {
            Ok(())
        }
    }
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct AuthorityChild {
    _child: ChildGuard,
    address: SocketAddrV4,
    scope: Scope,
}

impl AuthorityChild {
    fn start(root: &Path) -> Self {
        let mut child = ChildGuard(
            Command::new(std::env::current_exe().unwrap())
                .arg("--exact")
                .arg("record_source::tests::child_durable_authority_probe")
                .arg("--nocapture")
                .env("NESSA_DURABLE_AUTHORITY_ROOT", root)
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap(),
        );
        let mut output = BufReader::new(child.0.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            assert_ne!(
                output.read_line(&mut line).unwrap(),
                0,
                "authority did not start"
            );
            if let Some(value) = line.trim().strip_prefix("NESSA_DURABLE_READY ") {
                let (port, incarnation) = value.split_once(' ').unwrap();
                let scope = Scope::new(
                    id("receiver"),
                    id("origin"),
                    id("conversation"),
                    id(incarnation),
                    physical_record_schema(),
                    id("epoch"),
                );
                std::thread::spawn(move || std::io::copy(&mut output, &mut std::io::sink()));
                return Self {
                    _child: child,
                    address: SocketAddrV4::new(Ipv4Addr::LOCALHOST, port.parse().unwrap()),
                    scope,
                };
            }
        }
    }
}

fn run_receiver_child(address: SocketAddrV4, scope: &Scope, db: &Path, mode: &str) -> String {
    let output = Command::new(std::env::current_exe().unwrap())
        .arg("--exact")
        .arg("record_source::tests::child_durable_receiver_probe")
        .arg("--nocapture")
        .env("NESSA_DURABLE_RECEIVER_PORT", address.port().to_string())
        .env(
            "NESSA_DURABLE_RECEIVER_INCARNATION",
            scope.incarnation().as_str(),
        )
        .env("NESSA_DURABLE_RECEIVER_DB", db)
        .env("NESSA_DURABLE_RECEIVER_MODE", mode)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "receiver failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn durable_receiver_restarts_mid_fact_and_after_lost_apply_reply() {
    let directory = tempfile::tempdir().unwrap();
    let authority = AuthorityChild::start(&directory.path().join("authority"));
    let db_path = directory.path().join("receiver.sqlite3");
    let first = run_receiver_child(authority.address, &authority.scope, &db_path, "first");
    assert!(first.contains("NESSA_DURABLE_TRAFFIC"));
    let mut receiver = DurableReceiver::open(&db_path, authority.scope.clone(), false);
    let initial = receiver.progress().unwrap().unwrap();
    assert_eq!(
        (initial.downloaded, initial.applied, initial.facts),
        (2, 2, 1)
    );
    assert_eq!(
        receiver.load(&authority.scope).unwrap().unwrap().position(),
        2
    );
    let request = PageRequest {
        scope: authority.scope.clone(),
        after: 2,
        target: 3,
        max_records: 1,
        max_payload_bytes: 128,
        max_record_bytes: 128,
    };
    let expected = Checkpoint::new(authority.scope.clone(), 2);
    let limits = Limits::new(1, 128, 128).unwrap();
    let mut wrong = authority.scope.clone();
    wrong = Scope::new(
        wrong.receiver().clone(),
        id("foreign-origin"),
        wrong.stream().clone(),
        wrong.incarnation().clone(),
        wrong.schema().clone(),
        wrong.access_epoch().clone(),
    );
    let row = |scope: Scope, position, payload: Vec<u8>| Record {
        position,
        id: id("injected-record"),
        scope,
        payload,
    };
    assert_eq!(
        validate_page(
            &expected,
            &request,
            Page {
                request: request.clone(),
                records: vec![row(wrong, 3, vec![1])],
            },
            limits,
        ),
        Err(ValidationError::WrongRecord)
    );
    assert_eq!(
        validate_page(
            &expected,
            &request,
            Page {
                request: request.clone(),
                records: vec![row(authority.scope.clone(), 4, vec![1])],
            },
            limits,
        ),
        Err(ValidationError::Noncontiguous)
    );
    let invalid_schema = validate_page(
        &expected,
        &request,
        Page {
            request: request.clone(),
            records: vec![row(authority.scope.clone(), 3, vec![99, 1])],
        },
        limits,
    )
    .unwrap();
    let poison_path = directory.path().join("receiver-poison.sqlite3");
    std::fs::copy(&db_path, &poison_path).unwrap();
    let mut poison = DurableReceiver::open(&poison_path, authority.scope.clone(), false);
    assert_eq!(poison.apply(invalid_schema), Ok(()));
    let poisoned = poison.progress().unwrap().unwrap();
    assert_eq!(
        (poisoned.downloaded, poisoned.applied, poisoned.facts),
        (3, 2, 1)
    );
    let mut restored = TranscriptFold::restore(
        authority.scope.clone(),
        poisoned.applied,
        &TranscriptCheckpoint::from_chunks(poisoned.checkpoint).unwrap(),
    )
    .unwrap();
    assert!(restored.unreadable().is_empty());
    assert!(restored.snapshot().is_some());
    drain_saved_records(&poison.db, &authority.scope, &mut restored).unwrap();
    assert_eq!(restored.unreadable().len(), 1);
    assert_eq!(restored.unreadable()[0].id(), "3");
    assert_eq!(
        poison.load(&authority.scope).unwrap().unwrap().position(),
        poisoned.downloaded
    );
    drop(poison);
    assert_eq!(receiver.progress().unwrap().unwrap(), initial);
    drop(receiver);

    let second = run_receiver_child(authority.address, &authority.scope, &db_path, "resume");
    assert!(second.contains("NESSA_DURABLE_TRAFFIC"));
    let mut receiver = DurableReceiver::open(&db_path, authority.scope.clone(), false);
    let completed = receiver.progress().unwrap().unwrap();
    assert!(completed.downloaded > 2);
    assert_eq!(completed.applied, completed.downloaded);
    assert_eq!(completed.facts, 1 + 2 * 800);
    assert_eq!(
        receiver.load(&authority.scope).unwrap().unwrap().position(),
        completed.downloaded
    );
    drop(receiver);

    let third = run_receiver_child(authority.address, &authority.scope, &db_path, "verify");
    assert!(third.contains("NESSA_DURABLE_TRAFFIC"));
    let mut receiver = DurableReceiver::open(&db_path, authority.scope.clone(), false);
    assert_eq!(receiver.progress().unwrap().unwrap(), completed);
    assert_eq!(
        receiver.load(&authority.scope).unwrap().unwrap().position(),
        completed.downloaded
    );
    receiver
        .db
        .execute_batch("BEGIN; UPDATE checkpoint_chunks SET position = position + 1000;")
        .unwrap();
    assert_eq!(receiver.load(&authority.scope), Err(StoreError::Failed));
    receiver.db.execute_batch("ROLLBACK;").unwrap();
    assert_eq!(
        receiver.load(&authority.scope).unwrap().unwrap().position(),
        completed.downloaded
    );
    receiver
        .db
        .execute_batch("BEGIN; DELETE FROM checkpoint_chunks;")
        .unwrap();
    assert_eq!(receiver.load(&authority.scope), Err(StoreError::Failed));
    receiver.db.execute_batch("ROLLBACK;").unwrap();
    assert_eq!(receiver.progress().unwrap().unwrap(), completed);
    println!("{first}{second}{third}");
}

#[test]
fn child_durable_authority_probe() {
    let Ok(root) = std::env::var("NESSA_DURABLE_AUTHORITY_ROOT") else {
        return;
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let storage = Arc::new(RecordStorage::new(root).unwrap());
    let session = SessionId::new("conversation").unwrap();
    let lease = runtime.block_on(storage.open(session.clone())).unwrap();
    let provider = ProviderIdentity::new("fixture", "model", "workspace").unwrap();
    let opened = SessionChange::Opened {
        id: session.clone(),
        provider,
        context: ProviderContext::Absent,
    };
    runtime
        .block_on(lease.save_changes(
            runtime.block_on(lease.load()).unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![opened]).unwrap()],
        ))
        .unwrap();
    let mut changes = Vec::new();
    for index in 0..800 {
        let context = ProviderContext::recorded_after(
            ExecutionSessionId::new(format!("remote-{index:04}-{}", "x".repeat(120))).unwrap(),
            0,
        );
        changes.push(SessionChange::ProviderContext {
            before: ProviderContext::Absent,
            after: context.clone(),
        });
        changes.push(SessionChange::ProviderContext {
            before: context,
            after: ProviderContext::Absent,
        });
    }
    runtime
        .block_on(
            lease.save_changes(
                runtime.block_on(lease.load()).unwrap().binding().clone(),
                changes
                    .into_iter()
                    .map(|change| SessionSaveUnit::new(vec![change]).unwrap())
                    .collect(),
            ),
        )
        .unwrap();
    drop(lease);
    let mut source = runtime
        .block_on(storage.record_source(&session, id("origin")))
        .unwrap()
        .unwrap();
    let scope = source.scope(id("receiver"), id("epoch"));
    source
        .head(&scope)
        .expect("authority head is readable before a client connects");
    let config = LoopbackReadConfig {
        origin: scope.origin().clone(),
        stream: scope.stream().clone(),
        incarnation: scope.incarnation().clone(),
        schema: scope.schema().clone(),
        access_epoch: scope.access_epoch().clone(),
        read_token: id("read-token"),
        allowed_receivers: vec![scope.receiver().clone()],
    };
    let server = LoopbackRecordServer::bind(0, config, move || Ok(source.clone())).unwrap();
    let bound = server.local_addr().unwrap();
    let serving = thread::Builder::new()
        .name("durable-authority".into())
        .spawn(move || {
            server.serve().expect("durable authority serve");
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect_timeout(&bound, Duration::from_millis(200)).is_err() {
        if Instant::now() >= deadline {
            panic!("authority never accepted a loopback connection on {bound}");
        }
        thread::sleep(Duration::from_millis(20));
    }
    println!(
        "\nNESSA_DURABLE_READY {} {}",
        bound.port(),
        scope.incarnation().as_str()
    );
    std::io::stdout().flush().unwrap();
    while !serving.is_finished() {
        thread::park_timeout(Duration::from_secs(60));
    }
}

/// Calls `attempt` again when the source reports `Unavailable`. Any other
/// error is returned as it is. A lost apply reply (`Uncertain`) is not
/// retried: that is the probe's point (#472).
fn retry_unavailable<T>(mut attempt: impl FnMut() -> Result<T, SyncError>) -> Result<T, SyncError> {
    let mut delay = Duration::from_millis(20);
    for _ in 0..6 {
        match attempt() {
            Err(SyncError::Source(SourceError::Unavailable)) => {
                thread::sleep(delay);
                delay = (delay * 2).min(Duration::from_millis(500));
            }
            other => return other,
        }
    }
    Err(SyncError::Source(SourceError::Unavailable))
}

#[test]
fn child_durable_receiver_probe() {
    let Ok(port) = std::env::var("NESSA_DURABLE_RECEIVER_PORT") else {
        return;
    };
    let scope = Scope::new(
        id("receiver"),
        id("origin"),
        id("conversation"),
        id(&std::env::var("NESSA_DURABLE_RECEIVER_INCARNATION").unwrap()),
        physical_record_schema(),
        id("epoch"),
    );
    let path = std::env::var("NESSA_DURABLE_RECEIVER_DB").unwrap();
    let mode = std::env::var("NESSA_DURABLE_RECEIVER_MODE").unwrap();
    let mut client = LoopbackClient::new(
        SocketAddrV4::new(Ipv4Addr::LOCALHOST, port.parse().unwrap()),
        id("read-token"),
    )
    .unwrap();
    let mut access = MemoryAuthorizer::allowed(scope.clone());
    let mut receiver = DurableReceiver::open(Path::new(&path), scope.clone(), mode == "first");
    let mut pass =
        retry_unavailable(|| begin_pass(&scope, &mut access, &mut client, &mut receiver))
            .expect("begin_pass");
    let limits = Limits::new(2, 128 * 1024, 128 * 1024).unwrap();
    match mode.as_str() {
        "first" => assert_eq!(
            retry_unavailable(|| step(&mut pass, limits, &mut access, &mut client, &mut receiver)),
            Err(SyncError::Store(StoreError::Uncertain))
        ),
        "resume" => {
            while !retry_unavailable(|| {
                step(&mut pass, limits, &mut access, &mut client, &mut receiver)
            })
            .expect("resume step")
            {}
        }
        "verify" => assert!(pass.is_complete()),
        _ => panic!("invalid receiver probe mode"),
    }
    let counters = client.counters();
    println!(
        "NESSA_DURABLE_TRAFFIC {mode} payload={} protocol={} duplicate={}",
        counters.payload_bytes, counters.protocol_bytes, counters.duplicate_bytes
    );
}
#[tokio::test]
async fn committed_cache_charge_tracks_refused_and_accepted_page_allocations() {
    for reject in [true, false] {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
        let session = SessionId::new("conversation").unwrap();
        let runtime = storage.runtime().await.unwrap().clone();
        let stream = runtime
            .create_stream(&StreamId::new(session.as_str()).unwrap())
            .await
            .unwrap();
        append_opening(&runtime, &stream, &session).await;
        storage
            .read_committed(session.clone())
            .await
            .unwrap()
            .unwrap();
        let entry = storage
            .committed_views
            .lock()
            .unwrap()
            .values()
            .next()
            .unwrap()
            .clone();
        let initial_charge = entry.retained_bytes.load(Ordering::Acquire);
        let input =
            SessionChange::InputAccepted(Box::new(queued_turn::waiting(InvocationRecord {
                decline: None,
                cancellation_delivery: None,
                resumed_from: None,
                target_event_offset: None,
                submission: SubmissionMode::Queued,
                request: ExecutionRequest {
                    execution_id: ExecutionId::new("new").unwrap(),
                    user_message: UserMessage::text_only(PromptText::new("message").unwrap()),
                    estimated_input_tokens: 1,
                    reserved_output_tokens: 1,
                },
                actor: ActionContext::new("user", "surface", "request").unwrap(),
                initiation: Initiation::owner(),
                host_facts: None,
                notes: Vec::new(),
                handoff: None,
                acknowledgement: SubmissionAcknowledgement::Pending,
                events: Vec::new(),
                scheduling: Vec::new(),
                provider_report: None,
                local_cancellation: None,
                stop_asked: None,
                local_outcome: None,
                result: None,
            })));
        let mut changes = vec![input];
        if reject {
            changes.push(opening(&session));
        }
        for frame in test_save_frames(&stream, 2, 1, &changes, 0) {
            runtime.append(&stream, frame).await.unwrap();
        }
        let (entered, waiting) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        *storage.committed_read_gate.lock().unwrap() = Some(CommittedReadGate {
            point: CommittedReadPoint::Joined,
            entered,
            release: gate,
        });
        let reading = tokio::spawn({
            let storage = storage.clone();
            let session = session.clone();
            async move { storage.read_committed(session).await }
        });
        tokio::time::timeout(
            Duration::from_secs(3),
            tokio::task::spawn_blocking(move || waiting.recv()),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        let page_charge = entry.retained_bytes.load(Ordering::Acquire);
        release.send(()).unwrap();
        let result = reading.await.unwrap();
        assert!(page_charge > initial_charge);
        if reject {
            let committed = result.unwrap().unwrap();
            assert_eq!(committed.snapshot().unwrap().invocations.len(), 1);
            assert_eq!(committed.unreadable().len(), 1);
            assert!(!committed.unreadable_truncated());
        } else {
            assert_eq!(
                result
                    .unwrap()
                    .unwrap()
                    .snapshot()
                    .unwrap()
                    .invocations
                    .len(),
                1
            );
        }
        {
            let receiver = entry.receiver.lock().unwrap();
            assert_eq!(receiver.fold.applied(), if reject { 5 } else { 4 });
            assert_eq!(receiver.fold.downloaded(), if reject { 5 } else { 4 });
            receiver.fold.assert_retained_accounting();
            let expected = receiver.fold.retained_bytes()
                + std::mem::size_of::<CachedCommittedRead>()
                + 2 * std::mem::size_of::<usize>()
                + [
                    entry.scope.receiver(),
                    entry.scope.origin(),
                    entry.scope.stream(),
                    entry.scope.incarnation(),
                    entry.scope.schema(),
                    entry.scope.access_epoch(),
                ]
                .iter()
                .map(|id| id.as_str().len())
                .sum::<usize>()
                + entry.stream.id.as_str().len();
            assert_eq!(entry.retained_bytes.load(Ordering::Acquire), expected);
            assert!(expected > initial_charge);
            if reject {
                assert_eq!(receiver.fold.snapshot().unwrap().invocations.len(), 1);
                assert_eq!(receiver.fold.unreadable().len(), 1);
                assert!(!entry.lifetime.is_pinned());
            }
        }
        let retry = storage.read_committed(session).await;
        if reject {
            let committed = retry.unwrap().unwrap();
            assert_eq!(committed.snapshot().unwrap().invocations.len(), 1);
            assert_eq!(committed.unreadable().len(), 1);
        } else {
            assert_eq!(
                retry
                    .unwrap()
                    .unwrap()
                    .snapshot()
                    .unwrap()
                    .invocations
                    .len(),
                1
            );
        }
        {
            let receiver = entry.receiver.lock().unwrap();
            receiver.fold.assert_retained_accounting();
            assert_eq!(
                entry.retained_bytes.load(Ordering::Acquire),
                receiver_retained_bytes(&receiver.fold, &entry.scope)
            );
        }
        storage.shutdown().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn committed_read_paging_runs_directly_on_admitted_read_worker() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("records")).unwrap();
    let session = SessionId::new("single-worker-committed-read").unwrap();
    let lease = storage.open(session.clone()).await.unwrap();
    let first = lease
        .save_changes(
            lease.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![opening(&session)]).unwrap()],
        )
        .await
        .unwrap();
    let (observed_tx, observed_rx) = mpsc::channel();
    *storage.committed_page_probe.lock().unwrap() = Some(CommittedPageProbe::Observe(observed_tx));

    let cold = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cold.position(), 2);
    assert_eq!(cold.status().freshness(), CommittedFreshness::Current);

    let warm = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(warm.position(), 2);
    assert_eq!(warm.status().freshness(), CommittedFreshness::Current);

    let updated_context =
        ProviderContext::recorded_after(ExecutionSessionId::new("tail-context").unwrap(), 0);
    lease
        .save_changes(
            first.next().clone(),
            vec![SessionSaveUnit::new(vec![SessionChange::ProviderContext {
                before: ProviderContext::Absent,
                after: updated_context.clone(),
            }])
            .unwrap()],
        )
        .await
        .unwrap();

    let changed = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(changed.position(), 4);
    assert_eq!(changed.status().freshness(), CommittedFreshness::Current);
    assert_eq!(
        changed.snapshot().unwrap().provider_context,
        updated_context
    );

    *storage.committed_page_probe.lock().unwrap() = None;
    let observations: Vec<_> = observed_rx.try_iter().collect();
    assert!(observations.len() >= 3);
    for (worker_tid, page_tid, thread_name) in observations {
        assert_eq!(page_tid, worker_tid);
        assert_eq!(thread_name.as_deref(), Some("nessa-committed-read"));
    }

    drop(lease);
    storage.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn committed_reads_warm_and_changed_tail_at_concurrency_1_and_32() {
    for concurrency in [1usize, 32usize] {
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
        let session = SessionId::new(format!("concurrency-{concurrency}")).unwrap();
        let lease = storage.open(session.clone()).await.unwrap();
        let first = lease
            .save_changes(
                lease.load().await.unwrap().binding().clone(),
                vec![SessionSaveUnit::new(vec![opening(&session)]).unwrap()],
            )
            .await
            .unwrap();
        let (observed_tx, observed_rx) = mpsc::channel();
        *storage.committed_page_probe.lock().unwrap() =
            Some(CommittedPageProbe::Observe(observed_tx));

        let initial = storage
            .read_committed(session.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(initial.position(), 2);
        assert_eq!(initial.status().freshness(), CommittedFreshness::Current);
        assert_eq!(
            initial.status().completeness(),
            CommittedCompleteness::Complete
        );

        let mut warm_tasks = Vec::with_capacity(concurrency);
        for _ in 0..concurrency {
            let storage = storage.clone();
            let session = session.clone();
            warm_tasks.push(tokio::spawn(async move {
                storage.read_committed(session).await
            }));
        }
        for task in warm_tasks {
            let view = task.await.unwrap().unwrap().unwrap();
            assert_eq!(view.position(), 2);
            assert_eq!(view.status().freshness(), CommittedFreshness::Current);
            assert_eq!(
                view.status().completeness(),
                CommittedCompleteness::Complete
            );
            assert_eq!(view.snapshot(), initial.snapshot());
        }

        let updated_context = ProviderContext::recorded_after(
            ExecutionSessionId::new(format!("updated-{concurrency}")).unwrap(),
            0,
        );
        lease
            .save_changes(
                first.next().clone(),
                vec![SessionSaveUnit::new(vec![SessionChange::ProviderContext {
                    before: ProviderContext::Absent,
                    after: updated_context.clone(),
                }])
                .unwrap()],
            )
            .await
            .unwrap();

        let mut changed_tasks = Vec::with_capacity(concurrency);
        for _ in 0..concurrency {
            let storage = storage.clone();
            let session = session.clone();
            changed_tasks.push(tokio::spawn(async move {
                storage.read_committed(session).await
            }));
        }
        for task in changed_tasks {
            let view = task.await.unwrap().unwrap().unwrap();
            assert_eq!(view.position(), 4);
            assert_eq!(view.status().freshness(), CommittedFreshness::Current);
            assert_eq!(
                view.status().completeness(),
                CommittedCompleteness::Complete
            );
            assert_eq!(view.snapshot().unwrap().provider_context, updated_context);
        }

        *storage.committed_page_probe.lock().unwrap() = None;
        let observations: Vec<_> = observed_rx.try_iter().collect();
        assert!(observations.len() > 2 * concurrency);
        for (worker_tid, page_tid, thread_name) in observations {
            assert_eq!(page_tid, worker_tid);
            assert_eq!(thread_name.as_deref(), Some("nessa-committed-read"));
        }

        drop(lease);
        storage.shutdown().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn committed_read_page_panic_reports_and_preserves_receiver_and_shutdown_failure() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("records")).unwrap();
    let session = SessionId::new("page-panic-session").unwrap();
    let lease = storage.open(session.clone()).await.unwrap();
    lease
        .save_changes(
            lease.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![opening(&session)]).unwrap()],
        )
        .await
        .unwrap();
    let primed = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(primed.position(), 2);

    let entry = storage
        .committed_views
        .lock()
        .unwrap()
        .values()
        .next()
        .unwrap()
        .clone();
    *storage.committed_page_probe.lock().unwrap() = Some(CommittedPageProbe::PanicOnce);

    let panicked = storage.read_committed(session.clone()).await;
    assert!(matches!(panicked, Err(StorageError::ReadWorkerPanicked)));

    {
        let receiver = entry.receiver.lock().unwrap();
        assert!(receiver.through.is_none());
        assert!(!entry.lifetime.is_pinned());
        assert_eq!(
            receiver.fold.status().freshness(),
            CommittedFreshness::Unknown
        );
    }

    let recovered = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(recovered.position(), 2);
    assert_eq!(recovered.status().freshness(), CommittedFreshness::Current);

    drop(lease);
    assert_eq!(
        storage.shutdown().await,
        Err(StorageError::ReadWorkerPanicked)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelled_committed_read_drains_cleanly_before_shutdown() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let session = SessionId::new("cancel-drain-session").unwrap();
    let lease = storage.open(session.clone()).await.unwrap();
    lease
        .save_changes(
            lease.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![opening(&session)]).unwrap()],
        )
        .await
        .unwrap();

    let (entered, waiting) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    *storage.committed_read_gate.lock().unwrap() = Some(CommittedReadGate {
        point: CommittedReadPoint::Joined,
        entered,
        release: gate,
    });

    let reading = tokio::spawn({
        let storage = storage.clone();
        let session = session.clone();
        async move { storage.read_committed(session).await }
    });
    tokio::time::timeout(
        Duration::from_secs(3),
        tokio::task::spawn_blocking(move || waiting.recv()),
    )
    .await
    .unwrap()
    .unwrap()
    .unwrap();

    reading.abort();
    assert!(reading.await.unwrap_err().is_cancelled());

    let shutdown = tokio::spawn({
        let storage = storage.clone();
        async move { storage.shutdown().await }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!shutdown.is_finished());

    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(3), shutdown)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    drop(lease);
}

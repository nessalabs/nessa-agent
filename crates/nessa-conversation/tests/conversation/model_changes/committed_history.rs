use super::*;
use crate::application::session_key::conversation_session;
use crate::application::SubmittedMessage;
use crate::application::{ScheduleActor, ScheduledMessageStore, SelectionChange, SelectionRequest};
use crate::conversation_test_support::ColdHistory;
use crate::infrastructure::LocalScheduledMessages;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::CommittedCompleteness;
use nessa_agent_ports::agent_execution::sessions::CommittedFreshness;
use nessa_agent_ports::agent_execution::sessions::CommittedSession;
use nessa_agent_ports::agent_execution::sessions::SessionStorageLease;
use nessa_agent_ports::agent_execution::sessions::{CommittedStatus, StorageFuture};
use nessa_data::local::rusqlite::Connection;
use nessa_session_view::domain::ConversationModelId;
use nessa_session_view::view::ConversationDisposition;
use std::collections::VecDeque;
use std::sync::Mutex as StdMutex;
use uuid::Uuid;

#[tokio::test]
async fn cold_history_recovers_the_saved_selection() {
    for handoff in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("gateway");
        nessa_local_storage::create_directory(&root).unwrap();
        let path = root.join("metadata.sqlite3");
        let metadata = Arc::new(
            LocalConversationStore::open(&path)
                .unwrap()
                .with_access_policy(access_policy()),
        );
        let sessions = Arc::new(ColdHistory::new(root.join("sessions")));
        let compose = || {
            let (mut service, provider, _, _, _) = mode_fixture();
            let inner = Arc::get_mut(&mut service.inner).unwrap();
            inner.metadata = metadata.clone();
            inner.storage = sessions.clone();
            (service, provider)
        };
        let (service, provider) = compose();
        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(id.clone(), caller(), RequestedConversation::default())
            .await
            .unwrap();
        service.close(id.clone(), caller()).await.unwrap();
        sessions.extend(&id).await;
        let db = Connection::open(&path).unwrap();
        db.execute_batch(if handoff {
            "CREATE TRIGGER block_save BEFORE UPDATE ON agent_switches WHEN NEW.state='applied' BEGIN SELECT RAISE(ABORT,'fail'); END;"
        } else {
            "CREATE TRIGGER block_save BEFORE UPDATE OF application ON model_requests BEGIN SELECT RAISE(ABORT,'fail'); END;"
        }).unwrap();
        provider.no_live_model.store(handoff, Ordering::SeqCst);
        let actor = caller();
        let model = ConversationModelId::new("second-model").unwrap();
        assert!(service
            .set_model(id.clone(), actor.clone(), None, model.clone())
            .await
            .is_err());
        if handoff {
            assert!(metadata.pending_agent_switch(&id).await.unwrap().is_some());
        } else {
            assert!(metadata
                .pending_model_change(&id)
                .await
                .unwrap()
                .unwrap()
                .application
                .is_none());
        }
        service.retire("restart", "cold").await.unwrap();
        drop(service);
        sessions.restart().await;
        db.execute_batch("DROP TRIGGER block_save").unwrap();
        let (recovered, provider) = compose();
        let selected = recovered
            .set_model(id.clone(), actor.clone(), None, model.clone())
            .await
            .unwrap();
        assert_eq!(selected.model, model);
        assert!(
            sessions
                .first_prefix()
                .snapshot()
                .is_none_or(
                    |snapshot| snapshot.model_change.is_none() && snapshot.handoffs.is_empty()
                )
        );
        assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
        assert!(provider.model_updates.lock().unwrap().is_empty());
        assert_eq!(
            load_conversation(metadata.as_ref(), &id)
                .await
                .unwrap()
                .unwrap()
                .model(),
            &model
        );
        recovered.shutdown().await.unwrap();
    }
}

#[derive(Default)]
struct Reads {
    storage: InMemoryStorage,
    pages: StdMutex<VecDeque<Option<CommittedSession>>>,
}

impl SessionStorage for Reads {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.storage.open(id)
    }

    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        match self.pages.lock().unwrap().pop_front() {
            Some(page) => Box::pin(async move { Ok(page) }),
            None => self.storage.read_committed(id),
        }
    }
}

fn page(
    id: &ConversationId,
    incarnation: &str,
    position: u64,
    downloaded: u64,
    head: u64,
    freshness: CommittedFreshness,
    snapshot: Option<SessionSnapshot>,
) -> CommittedSession {
    let completeness = if position < downloaded {
        CommittedCompleteness::Partial
    } else if snapshot.is_some() {
        CommittedCompleteness::Complete
    } else {
        CommittedCompleteness::CompleteEmpty
    };
    CommittedSession::new(
        conversation_session(id),
        incarnation.into(),
        position,
        downloaded,
        head,
        snapshot,
        CommittedStatus::new(completeness, freshness),
    )
    .unwrap()
}

#[tokio::test]
async fn incomplete_history_cannot_prove_absence() {
    let reads = Arc::new(Reads::default());
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    let schedule = Arc::new(LocalScheduledMessages::open(&root.join("scheduled.sqlite3")).unwrap());
    let (mut service, _, _, _, _) =
        mode_fixture_with_wiring(crate::application::ConversationWiring {
            scheduled_messages: Some(schedule.clone()),
            ..Default::default()
        });
    Arc::get_mut(&mut service.inner).unwrap().storage = reads.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    let selection = SelectionRequest {
        change: SelectionChange::Agent,
        id: "incomplete",
    };
    let stale = |n| {
        Some(page(
            &id,
            "same",
            n,
            n,
            100,
            CommittedFreshness::Stale,
            None,
        ))
    };
    for script in [
        vec![stale(1), stale(1)],
        vec![stale(1), None],
        vec![
            stale(1),
            Some(page(
                &id,
                "different",
                100,
                100,
                100,
                CommittedFreshness::Current,
                None,
            )),
        ],
        vec![Some(page(
            &id,
            "same",
            1,
            1,
            1,
            CommittedFreshness::Unknown,
            None,
        ))],
        vec![
            Some(page(
                &id,
                "same",
                0,
                1,
                1,
                CommittedFreshness::Current,
                None,
            )),
            None,
        ],
        (1..=COMMITTED_HISTORY_READS as u64).map(stale).collect(),
    ] {
        *reads.pages.lock().unwrap() = script.clone().into();
        assert!(matches!(
            service
                .current_submission(id.clone(), caller(), "missing".into())
                .await,
            Err(ConversationError::Unavailable)
        ));
        *reads.pages.lock().unwrap() = script.clone().into();
        assert!(matches!(
            service
                .has_submission(&id, &ExecutionId::new("missing").unwrap())
                .await,
            Err(ConversationError::Unavailable)
        ));
        *reads.pages.lock().unwrap() = script.clone().into();
        assert!(matches!(
            service.execution_saved(&id, "missing").await,
            Err(ConversationError::Unavailable)
        ));
        *reads.pages.lock().unwrap() = script.into();
        assert!(matches!(
            service
                .invalidate_selection_usage_limit(
                    selection.change,
                    &id,
                    selection.id,
                    ScheduleActor::system()
                )
                .await,
            Err(ConversationError::Unavailable)
        ));
        assert_eq!(
            schedule
                .selection_invalidation_causal(selection, &id.to_string())
                .await
                .unwrap(),
            None
        );
    }
    assert!(matches!(
        service
            .current_submission(id.clone(), caller(), "missing".into())
            .await,
        Err(ConversationError::NotFound)
    ));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn submission_replay_waits_for_settlement_through_the_first_head() {
    let reads = Arc::new(Reads::default());
    let (mut service, provider, _, _, _) = mode_fixture();
    Arc::get_mut(&mut service.inner).unwrap().storage = reads.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    let (release, gate) = tokio::sync::oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            id.clone(),
            caller(),
            "message".into(),
            SubmittedMessage {
                text: "message".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let early = service.committed_history(&id).await.unwrap().unwrap();
    assert!(early.snapshot().unwrap().invocations[0].result.is_none());
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while service.holds_work(&id).await.unwrap() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let settled = service.committed_history(&id).await.unwrap().unwrap();
    assert!(settled.snapshot().unwrap().invocations[0].result.is_some());
    *reads.pages.lock().unwrap() = [
        Some(page(
            &id,
            "same",
            1,
            1,
            2,
            CommittedFreshness::Stale,
            early.snapshot().cloned(),
        )),
        Some(page(
            &id,
            "same",
            2,
            2,
            3,
            CommittedFreshness::Stale,
            settled.snapshot().cloned(),
        )),
        None,
    ]
    .into();
    let replay = service
        .current_submission(id.clone(), caller(), "message".into())
        .await
        .unwrap();
    assert_eq!(replay.disposition, ConversationDisposition::Settled);
    assert_eq!(reads.pages.lock().unwrap().len(), 1);
    reads.pages.lock().unwrap().clear();
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn cold_history_keeps_the_acknowledged_approval_mode() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    let path = root.join("metadata.sqlite3");
    let metadata = Arc::new(
        LocalConversationStore::open(&path)
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let sessions = Arc::new(ColdHistory::new(root.join("sessions")));
    let (mut service, provider, _, _, _) = mode_fixture();
    let inner = Arc::get_mut(&mut service.inner).unwrap();
    inner.metadata = metadata.clone();
    inner.storage = sessions.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.close(id.clone(), caller()).await.unwrap();
    sessions.extend(&id).await;
    service.read(id.clone(), caller()).await.unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TRIGGER block_save BEFORE UPDATE OF application ON mode_requests BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    let actor = caller();
    assert!(service
        .set_approval_mode(id.clone(), actor.clone(), ConversationApprovalMode::Full)
        .await
        .is_err());
    assert!(metadata.pending_mode_change(&id).await.unwrap().is_some());
    db.execute_batch("DROP TRIGGER block_save").unwrap();
    sessions.restart().await;
    let opens = provider.open_calls.load(Ordering::SeqCst);
    service.recover_mode_change(&id, &caller()).await.unwrap();
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
    assert_eq!(
        service
            .set_approval_mode(id.clone(), actor, ConversationApprovalMode::Full)
            .await
            .unwrap(),
        ConversationApprovalMode::Full
    );
    assert!(sessions
        .first_prefix()
        .snapshot()
        .is_none_or(|s| s.current_configuration.is_none()));
    sessions.restart().await;
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Ask)
        .await
        .unwrap();
    assert!(sessions
        .first_prefix()
        .snapshot()
        .is_none_or(|s| s.current_configuration.is_none()));
    assert_eq!(
        *provider.mode_updates.lock().unwrap(),
        [ProviderApprovalMode::Full, ProviderApprovalMode::Ask]
    );
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_saved_invalidation_precedes_an_unreadable_history() {
    let reads = Arc::new(Reads::default());
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    let schedule = Arc::new(LocalScheduledMessages::open(&root.join("scheduled.sqlite3")).unwrap());
    let (mut service, _, _, _, _) =
        mode_fixture_with_wiring(crate::application::ConversationWiring {
            scheduled_messages: Some(schedule.clone()),
            ..Default::default()
        });
    Arc::get_mut(&mut service.inner).unwrap().storage = reads.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    let invalidate = || {
        service.invalidate_selection_usage_limit(
            SelectionChange::Agent,
            &id,
            "saved",
            ScheduleActor::system(),
        )
    };
    invalidate().await.unwrap();
    assert_eq!(
        schedule
            .selection_invalidation_causal(
                SelectionRequest {
                    change: SelectionChange::Agent,
                    id: "saved"
                },
                &id.to_string()
            )
            .await
            .unwrap()
            .as_deref(),
        Some("")
    );
    *reads.pages.lock().unwrap() = [
        Some(page(&id, "same", 1, 1, 2, CommittedFreshness::Stale, None)),
        None,
    ]
    .into();
    invalidate().await.unwrap();
    assert_eq!(reads.pages.lock().unwrap().len(), 2);
    reads.pages.lock().unwrap().clear();
    service.shutdown().await.unwrap();
}

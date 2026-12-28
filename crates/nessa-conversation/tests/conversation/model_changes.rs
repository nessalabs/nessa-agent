use super::*;
use crate::application::SubmittedMessage;
use crate::application::{ConversationModelRequestState, SelectionRecord};
use crate::conversation_test_support::{access_policy, mode_fixture};
use crate::infrastructure::LocalConversationStore;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_agent_ports::agent_execution::providers::{
    ExecutionReport, ObservationFailure, ObservationFailureCause, ProviderExecutionReply,
    ProviderOperationFailure, ProviderSessionState,
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_session_store::InMemoryStorage;
use nessa_session_view::domain::ConversationModelId;
use nessa_session_view::view::{ConversationModelChangeEffect, ConversationModelChangeStatus};
use std::time::Duration;
use uuid::Uuid;

fn caller() -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "desktop".into(),
        action_id: Uuid::new_v4().to_string(),
        person: None,
    }
}

async fn listed_model_review(
    service: &ConversationService,
    id: &ConversationId,
) -> serde_json::Value {
    let key = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let view = service.read(id.clone(), caller()).await.unwrap();
            if let Some(entry) = view.permissions.first() {
                break entry.review.clone();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the native review is listed");
    let (bytes, total) = service
        .permission_review(id.clone(), caller(), key.clone(), 0, 32_768)
        .await
        .unwrap();
    assert_eq!(
        bytes.len() as u64,
        total,
        "the fixture review fits one content range"
    );
    let review: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(review["reviewId"].as_str(), Some(key.as_str()));
    review
}

#[tokio::test]
async fn spec_model_030_s4_native_applied() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&private.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let storage = Arc::new(InMemoryStorage::new());
    let (mut service, provider, _, _, _) = mode_fixture();
    let inner = Arc::get_mut(&mut service.inner).expect("composition precedes any live work");
    inner.metadata = metadata.clone();
    inner.storage = storage.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    let before = service.read(id.clone(), caller()).await.unwrap();
    let (finish, gate) = tokio::sync::oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            id.clone(),
            caller(),
            "ongoing".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "keep running".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        provider.execution_started.notified(),
    )
    .await
    .expect("turn began");
    let live = service.live_now(&id, &caller()).await.unwrap().unwrap();
    let native = live
        .agent
        .session()
        .snapshot()
        .await
        .unwrap()
        .provider_context
        .clone();
    let actor = caller();
    let requested = ConversationModelId::new("second-model").unwrap();
    let selected = tokio::time::timeout(
        Duration::from_secs(5),
        service.set_model(id.clone(), actor.clone(), None, requested.clone()),
    )
    .await
    .expect("model control cannot wait for the turn to finish")
    .unwrap();
    assert_eq!(selected.model, requested);
    assert_eq!(selected.effect, ConversationModelChangeEffect::NextTurn);
    assert_eq!(
        live.agent.state().running().cloned().unwrap().as_str(),
        "ongoing"
    );
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    let snapshot = live.agent.session().snapshot().await.unwrap();
    assert_eq!(snapshot.provider_context, native);
    let record = snapshot.model_change.as_ref().unwrap();
    assert_eq!(record.actor(), &actor.actor().unwrap());
    assert_eq!(record.change().before().model_id(), "test");
    assert_eq!(record.change().after().model_id(), "second-model");
    let current = service.read(id.clone(), caller()).await.unwrap();
    assert_eq!(current.selection.as_ref().unwrap().model, "second-model");
    assert_ne!(current.revision, before.revision);
    assert!(current.model_change.is_none());
    assert_eq!(
        current.model_change_effect,
        Some(ConversationModelChangeEffect::NextTurn)
    );
    assert_eq!(
        service
            .set_model(id.clone(), actor, None, requested)
            .await
            .unwrap(),
        selected
    );
    assert_eq!(
        provider.model_updates.lock().unwrap().len(),
        1,
        "retry must not send a second control"
    );
    finish.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if live.agent.state().running().is_none() {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("original turn finishes");
    service
        .submit(
            id.clone(),
            caller(),
            "after-model".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "uses the acknowledged model".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if provider.output_reservations.lock().unwrap().len() == 2 {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("next turn reaches the same native owner");
    assert_eq!(
        *provider.output_reservations.lock().unwrap(),
        vec![4096, 2048]
    );
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_pending_model_control_keeps_the_original_review_answerable_after_caller_loss() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&private.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let (mut service, provider, _, _, _) = mode_fixture();
    Arc::get_mut(&mut service.inner).unwrap().metadata = metadata.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    provider.request_permission.store(1, Ordering::SeqCst);
    provider.answer_succeeds.store(true, Ordering::SeqCst);
    let (finish_turn, turn_gate) = tokio::sync::oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(turn_gate);
    service
        .submit(
            id.clone(),
            caller(),
            "review-turn".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "needs approval".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let review = listed_model_review(&service, &id).await;
    let (ack, model_gate) = tokio::sync::oneshot::channel();
    *provider.model_gate.lock().unwrap() = Some(model_gate);
    let actor = caller();
    let changing = {
        let service = service.clone();
        let id = id.clone();
        let actor = actor.clone();
        tokio::spawn(async move {
            service
                .set_model(
                    id,
                    actor,
                    None,
                    ConversationModelId::new("second-model").unwrap(),
                )
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(5), provider.model_started.notified())
        .await
        .expect("model RPC entered");
    let during = tokio::time::timeout(Duration::from_secs(5), service.read(id.clone(), caller()))
        .await
        .expect("read must not wait behind the native control")
        .unwrap();
    assert_eq!(during.selection.as_ref().unwrap().model, "test");
    assert_eq!(
        during.model_change.as_ref().unwrap().request_id,
        actor.action_id
    );
    assert_eq!(during.permissions.len(), 1);
    assert_eq!(
        during.permissions[0].review,
        review["reviewId"].as_str().unwrap()
    );
    changing.abort();
    assert!(changing.await.unwrap_err().is_cancelled());
    tokio::time::timeout(
        Duration::from_secs(5),
        service.answer(
            id.clone(),
            caller(),
            review["turnId"].as_str().unwrap().to_owned(),
            review["permissionId"].as_str().unwrap().to_owned(),
            review["reviewId"].as_str().unwrap().to_owned(),
            "allow".into(),
            PermissionCaller::Owner,
        ),
    )
    .await
    .expect("the original review remains answerable while setting RPC waits")
    .unwrap();
    ack.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if metadata
                .selection(&id, &actor.action_id)
                .await
                .unwrap()
                .and_then(SelectionRecord::native)
                .is_some_and(|request| request.state == ConversationModelRequestState::Applied)
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("owned setting task settles despite caller loss");
    assert_eq!(provider.permission_answers.lock().unwrap().len(), 1);
    assert_eq!(provider.model_updates.lock().unwrap().len(), 1);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    finish_turn.send(()).unwrap();
    let live = service.live_now(&id, &caller()).await.unwrap().unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while live.agent.state().running().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("reviewed turn finishes");
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_failed_metadata_commit_recovers_from_exact_sdk_evidence_without_replaying_or_cancelling()
{
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("metadata.sqlite3");
    let metadata = Arc::new(
        LocalConversationStore::open(&path)
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let (mut service, provider, _, _, _) = mode_fixture();
    Arc::get_mut(&mut service.inner).unwrap().metadata = metadata.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    let (finish, gate) = tokio::sync::oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            id.clone(),
            caller(),
            "held-across-storage-failure".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "ongoing".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        provider.execution_started.notified(),
    )
    .await
    .unwrap();
    let raw = nessa_data::local::rusqlite::Connection::open(&path).unwrap();
    raw.execute_batch("CREATE TRIGGER refuse_model_terminal BEFORE UPDATE OF state ON model_requests BEGIN SELECT RAISE(ABORT,'controlled terminal failure'); END;").unwrap();
    let actor = caller();
    let target = ConversationModelId::new("second-model").unwrap();
    assert!(matches!(
        tokio::time::timeout(
            Duration::from_secs(5),
            service.set_model(id.clone(), actor.clone(), None, target.clone())
        )
        .await
        .unwrap(),
        Err(ConversationError::ModelChangeUncertain)
    ));
    assert_eq!(
        provider.close_calls.load(Ordering::SeqCst),
        0,
        "a proven pending metadata commit need not cancel active native work"
    );
    assert_eq!(
        ConversationRepository::load(metadata.as_ref(), &id)
            .await
            .unwrap()
            .unwrap()
            .model()
            .as_str(),
        "test"
    );
    let pending = metadata.pending_model_change(&id).await.unwrap().unwrap();
    assert_eq!(pending.request_id, actor.action_id);
    assert_eq!(pending.initiator_principal_id, actor.principal_id);
    assert_eq!(pending.initiator_surface_id, actor.surface_id);
    let during = service
        .read_at(id.clone(), caller(), ReadOpening::LiveOnly)
        .await
        .unwrap()
        .0;
    assert!(matches!(
        during.model_change.unwrap().status,
        ConversationModelChangeStatus::RecoveryRequired
    ));
    assert_eq!(during.selection.unwrap().model, "test");
    raw.execute_batch("DROP TRIGGER refuse_model_terminal;")
        .unwrap();
    let recovered = service.read(id.clone(), caller()).await.unwrap();
    assert!(recovered.model_change.is_none());
    assert_eq!(recovered.selection.as_ref().unwrap().model, "second-model");
    assert_eq!(provider.model_updates.lock().unwrap().len(), 1);
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        service
            .set_model(id.clone(), actor, None, target)
            .await
            .unwrap()
            .model
            .as_str(),
        "second-model"
    );
    let live = service.live_now(&id, &caller()).await.unwrap().unwrap();
    assert_eq!(
        live.agent.state().running().cloned().unwrap().as_str(),
        "held-across-storage-failure"
    );
    finish.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while live.agent.state().running().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_active_permission_preset_keeps_the_original_review_and_native_turn() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&private.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let (mut service, provider, _, _, _) = mode_fixture();
    Arc::get_mut(&mut service.inner).unwrap().metadata = metadata.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    provider.request_permission.store(1, Ordering::SeqCst);
    provider.answer_succeeds.store(true, Ordering::SeqCst);
    let (finish, gate) = tokio::sync::oneshot::channel();
    *provider.permission_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            id.clone(),
            caller(),
            "permission-preset-turn".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "wait for review".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let review = listed_model_review(&service, &id).await;
    let before_noop = service
        .read_at(id.clone(), caller(), ReadOpening::LiveOnly)
        .await
        .unwrap();
    let noop_actor = caller();
    service
        .set_approval_mode(
            id.clone(),
            noop_actor.clone(),
            ConversationApprovalMode::Ask,
        )
        .await
        .unwrap();
    let after_noop = service
        .read_at(id.clone(), caller(), ReadOpening::LiveOnly)
        .await
        .unwrap();
    assert_eq!(before_noop.0.revision, after_noop.0.revision);
    assert_eq!(before_noop.1, after_noop.1);
    assert!(provider.mode_updates.lock().unwrap().is_empty());
    assert_eq!(
        after_noop.0.permissions[0].review,
        review["reviewId"].as_str().unwrap()
    );
    assert_eq!(
        metadata
            .mode_change(&id, &noop_actor.action_id)
            .await
            .unwrap()
            .unwrap()
            .state,
        ConversationModeRequestState::Applied
    );
    let (ack, mode_gate) = tokio::sync::oneshot::channel();
    *provider.mode_gate.lock().unwrap() = Some(mode_gate);
    let actor = caller();
    let changing = {
        let service = service.clone();
        let id = id.clone();
        let actor = actor.clone();
        tokio::spawn(async move {
            service
                .set_approval_mode(id, actor, ConversationApprovalMode::Full)
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(5), provider.mode_started.notified())
        .await
        .expect("the live native preset RPC starts before the turn finishes");
    let during = tokio::time::timeout(Duration::from_secs(5), service.read(id.clone(), caller()))
        .await
        .expect("pending control does not hide a review behind its wait")
        .unwrap();
    assert_eq!(
        during.selection.unwrap().approval_mode,
        ConversationApprovalMode::Ask
    );
    assert_eq!(
        during.approval_mode_change.unwrap().request_id,
        actor.action_id
    );
    assert_eq!(during.permissions.len(), 1);
    assert_eq!(
        during.permissions[0].review,
        review["reviewId"].as_str().unwrap()
    );
    assert!(
        provider.permission_answers.lock().unwrap().is_empty(),
        "changing a preset is not an answer to the existing review"
    );
    service
        .answer(
            id.clone(),
            caller(),
            review["turnId"].as_str().unwrap().to_owned(),
            review["permissionId"].as_str().unwrap().to_owned(),
            review["reviewId"].as_str().unwrap().to_owned(),
            "allow".into(),
            PermissionCaller::Owner,
        )
        .await
        .unwrap();
    ack.send(()).unwrap();
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), changing)
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
        ConversationApprovalMode::Full
    );
    let live = service.live_now(&id, &caller()).await.unwrap().unwrap();
    assert_eq!(
        live.agent.state().running().cloned().unwrap().as_str(),
        "permission-preset-turn"
    );
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    let snapshot = live.agent.session().snapshot().await.unwrap();
    assert_eq!(
        snapshot.current_configuration.unwrap().actor(),
        &actor.actor().unwrap()
    );
    assert_eq!(
        ConversationRepository::load(metadata.as_ref(), &id)
            .await
            .unwrap()
            .unwrap()
            .approval_mode(),
        ConversationApprovalMode::Full
    );
    finish.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while live.agent.state().running().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_model_that_reconciles_an_unsupported_old_preset_commits_the_native_acknowledgement() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&private.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let (mut service, provider, _, _, _) = mode_fixture();
    Arc::get_mut(&mut service.inner).unwrap().metadata = metadata.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    service
        .set_approval_mode(id.clone(), caller(), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    let updates = provider.mode_updates.lock().unwrap().len();
    let selected = service
        .set_model(
            id.clone(),
            caller(),
            None,
            ConversationModelId::new("second-model").unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(selected.approval_mode, ConversationApprovalMode::Ask);
    let record = ConversationRepository::load(metadata.as_ref(), &id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.model().as_str(), "second-model");
    assert_eq!(record.approval_mode(), ConversationApprovalMode::Ask);
    assert_eq!(
        provider.mode_updates.lock().unwrap().len(),
        updates,
        "provisional Ask factory construction must not send a separate native preset control"
    );
    assert_eq!(provider.model_updates.lock().unwrap().len(), 1);
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_foreign_pending_initiator_cannot_authorize_retirement_or_publication() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("metadata.sqlite3");
    let metadata = Arc::new(
        LocalConversationStore::open(&path)
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let (mut service, provider, _, _, _) = mode_fixture();
    Arc::get_mut(&mut service.inner).unwrap().metadata = metadata.clone();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.read(id.clone(), caller()).await.unwrap();
    let (finish, gate) = tokio::sync::oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            id.clone(),
            caller(),
            "owned-turn".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "keep running".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        provider.execution_started.notified(),
    )
    .await
    .unwrap();
    let raw = nessa_data::local::rusqlite::Connection::open(&path).unwrap();
    raw.execute("INSERT INTO model_requests(agent,conversation_id,request_id,initiator,surface,prior_model,prior_mode,requested_model,state,requested_at_ms,prior_provider,prior_context,requested_provider,requested_context) VALUES('claude',?1,'foreign-request','other-person','other-window','test','ask','second-model','pending',1,'gateway-test','test','gateway-test','test')",[id.to_string()]).unwrap();
    assert!(matches!(
        service.read(id.clone(), caller()).await,
        Err(ConversationError::ModelChangeUncertain)
    ));
    assert!(matches!(
        service
            .set_model(
                id.clone(),
                caller(),
                None,
                ConversationModelId::new("second-model").unwrap()
            )
            .await,
        Err(ConversationError::ModelChangeUncertain)
    ));
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert!(provider.model_updates.lock().unwrap().is_empty());
    raw.execute(
        "DELETE FROM model_requests WHERE conversation_id=?1",
        [id.to_string()],
    )
    .unwrap();
    finish.send(()).unwrap();
    let live = service.live_now(&id, &caller()).await.unwrap().unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while live.agent.state().running().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    service.shutdown().await.unwrap();
}

#[path = "model_changes/adapted_environment.rs"]
mod adapted_environment;

#[path = "model_changes/stopped_recovery.rs"]
mod stopped_recovery;

#[path = "model_changes/retained_identity.rs"]
mod retained_identity;

#[tokio::test]
async fn a_model_control_failed_during_a_turn_settles_and_the_chat_takes_messages() {
    failed_model_control_during_a_turn(false).await;
}

#[tokio::test]
async fn a_change_left_pending_is_settled_by_the_retry_of_the_turn_it_left_owed() {
    failed_model_control_during_a_turn(true).await;
}

fn mode_fixture_with_wiring(
    wiring: crate::application::ConversationWiring,
) -> (
    ConversationService,
    Arc<crate::conversation_test_support::ProviderFactory>,
    Arc<crate::conversation_test_support::MemoryRepository>,
    Arc<crate::conversation_test_support::RecordingModeExecutionAudit>,
    Arc<crate::conversation_test_support::RecordingModeAudit>,
) {
    let provider = Arc::new(crate::conversation_test_support::ProviderFactory::default());
    let repository = Arc::new(crate::conversation_test_support::MemoryRepository::default());
    let execution_audit =
        Arc::new(crate::conversation_test_support::RecordingModeExecutionAudit::default());
    let mode_audit = Arc::new(crate::conversation_test_support::RecordingModeAudit::default());
    let service = ConversationService::with_wiring(
        crate::application::ConversationDependencies {
            input_files: None,
            access_policy: access_policy(),
            agents: crate::conversation_test_support::mode_agents(
                provider.clone(),
                execution_audit.clone(),
            ),
            storage: Arc::new(InMemoryStorage::new()),
            metadata: repository.clone(),
            mode_audit: mode_audit.clone(),
            creation_audit: Arc::new(crate::conversation_test_support::AcceptingCreationAudit),
            file_link_audit: Arc::new(
                crate::conversation_test_support::RecordingFileLinkAudit::default(),
            ),
            turn_origin_audit: Arc::new(
                crate::conversation_test_support::RecordingTurnOriginAudit::default(),
            ),
            deletion_audit: Arc::new(crate::conversation_test_support::AcceptingDeletionAudit),
            attachments: None,
            summaries: Arc::new(crate::conversation_test_support::MemorySummaries::default()),
            listing: Arc::new(crate::conversation_test_support::Unlisted),
            provider_sessions: crate::conversation_test_support::claude_erasers(),
            deletion_budgets: crate::conversation_test_support::DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(crate::conversation_test_support::TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        crate::application::ConversationLimits::default(),
        None,
        wiring,
    )
    .unwrap();
    (service, provider, repository, execution_audit, mode_audit)
}

async fn failed_model_control_during_a_turn(reopen_fails_once: bool) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&private.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let storage = Arc::new(InMemoryStorage::new());
    let marks = Arc::new(OwedTurns::default());
    let (mut service, provider, _, _, _) =
        mode_fixture_with_wiring(crate::application::ConversationWiring {
            unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                marks: marks.clone(),
                backoff: crate::application::FailureBackoff {
                    first: Duration::ZERO,
                    most: Duration::ZERO,
                    attempts: 8,
                },
            }),
            ..Default::default()
        });
    let inner = Arc::get_mut(&mut service.inner).expect("composition precedes any live work");
    inner.metadata = metadata.clone();
    inner.storage = storage.clone();
    let retries = {
        let service = service.clone();
        tokio::spawn(async move { service.run_failure_retries().await })
    };
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    let (finish, gate) = tokio::sync::oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    service
        .submit(
            id.clone(),
            caller(),
            "failing-ongoing".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "keep running".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        provider.execution_started.notified(),
    )
    .await
    .expect("turn began");
    *provider.model_failure.lock().unwrap() = Some(ProviderOperationFailure::new(
        AgentError::Provider {
            code: -32603,
            diagnostic: None,
        },
        ProviderSessionState::CleanupRequired,
    ));
    let failure = AgentError::Provider {
        code: -32603,
        diagnostic: None,
    };
    *provider.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Err(failure.clone())),
            None,
            ProviderSessionState::CleanupRequired,
        )));
    *provider.execution_observation_failure.lock().unwrap() = Some(ObservationFailure::new(
        failure,
        ObservationFailureCause::ExecutionFailed,
    ));
    let asked = {
        let service = service.clone();
        let id = id.clone();
        tokio::spawn(async move {
            service
                .set_model(
                    id,
                    caller(),
                    None,
                    ConversationModelId::new("second-model").unwrap(),
                )
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(5), provider.model_started.notified())
        .await
        .expect("the model control reached the provider");
    if reopen_fails_once {
        *provider.open_failure.lock().unwrap() = Some(AgentError::Closed);
    }
    drop(finish);
    let refused = tokio::time::timeout(Duration::from_secs(10), asked)
        .await
        .expect("the model control answers")
        .unwrap();
    assert!(refused.is_err(), "{refused:?}");
    let settled = tokio::time::timeout(Duration::from_secs(10), async {
        while marks.holds(&id) || metadata.pending_model_change(&id).await.unwrap().is_some() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(
        settled.is_ok(),
        "the failed change is settled and the owed turn resumed without anyone asking (owed: {}, pending: {})",
        marks.holds(&id),
        metadata.pending_model_change(&id).await.unwrap().is_some()
    );
    let view = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match service.read(id.clone(), caller()).await {
                Ok(view) if view.model_change.is_none() => break view,
                _ => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        }
    })
    .await
    .expect("an opening read settles the failed change");
    assert_eq!(view.selection.as_ref().unwrap().model, "test");
    assert!(metadata.pending_model_change(&id).await.unwrap().is_none());
    tokio::time::timeout(
        Duration::from_secs(10),
        service.submit(
            id.clone(),
            caller(),
            "after".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "still here".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        ),
    )
    .await
    .expect("the next message is answered")
    .unwrap();
    service.shutdown().await.unwrap();
    retries.abort();
}

#[derive(Default)]
struct OwedTurns(std::sync::Mutex<HashMap<ConversationId, (u32, Option<u64>)>>);
impl crate::application::UnfinishedTurns for OwedTurns {
    fn mark(&self, id: &ConversationId) -> crate::application::ConversationFuture<'_, ()> {
        self.0.lock().unwrap().entry(id.clone()).or_default();
        Box::pin(async { Ok(()) })
    }
    fn clear(&self, id: &ConversationId) -> crate::application::ConversationFuture<'_, ()> {
        self.0.lock().unwrap().remove(id);
        Box::pin(async { Ok(()) })
    }
    fn defer(
        &self,
        id: &ConversationId,
        failures: u32,
        retry_at_ms: u64,
    ) -> crate::application::ConversationFuture<'_, ()> {
        self.0
            .lock()
            .unwrap()
            .insert(id.clone(), (failures, Some(retry_at_ms)));
        Box::pin(async { Ok(()) })
    }
    fn marked(
        &self,
    ) -> crate::application::ConversationFuture<'_, Vec<crate::application::UnfinishedMark>> {
        let marked = self
            .0
            .lock()
            .unwrap()
            .iter()
            .map(
                |(id, (failures, retry_at_ms))| crate::application::UnfinishedMark {
                    conversation_id: id.clone(),
                    failures: *failures,
                    retry_at_ms: *retry_at_ms,
                },
            )
            .collect();
        Box::pin(async move { Ok(marked) })
    }
}
impl OwedTurns {
    fn holds(&self, id: &ConversationId) -> bool {
        self.0.lock().unwrap().contains_key(id)
    }
}

#[path = "model_changes/committed_history.rs"]
mod committed_history;
#[path = "model_changes/selection.rs"]
mod selection;

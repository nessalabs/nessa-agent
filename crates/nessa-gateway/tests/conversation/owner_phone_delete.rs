use super::{fixture, ActualHolding};
use crate::conversation::application::ConversationLimits;
use crate::conversation_test_support::{self, EveryConversationGranted};
use crate::product::chat_access::tests::dispatch;
use crate::product::chat_access::tests::{close_chat, delete_chat, set_model};
use crate::product::{ProductDependencies, ProductRouteState};
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{AudienceId, OrganizationId, ResourceId};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_contract_sessions::methods::{SessionsCloseError, SessionsSetModelError};
use nessa_gateway_frame::Refused;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::{Reason, WithDetails};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame};
use serde_json::{json, Value};
use std::sync::{atomic::Ordering, Arc};

struct FixedClock;
impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        110_001
    }
}
impl nessa_protocol::clock::Clock for FixedClock {
    fn elapsed_ms(&self) -> u64 {
        1
    }
}

fn command_store() -> Arc<nessa_session_store::RecordStorage> {
    let directory = tempfile::tempdir().expect("command store");
    let storage = Arc::new(
        nessa_session_store::RecordStorage::new(directory.path().join("records"))
            .expect("command store"),
    );
    std::mem::forget(directory);
    storage
}

fn response(message: OutgoingMessage) -> ResponseFrame {
    match message {
        OutgoingMessage::Response(frame) => frame,
        OutgoingMessage::Event(frame) => panic!("unexpected event {}", frame.event),
    }
}

async fn call(
    state: &ProductRouteState,
    session: &nessa_auth::application::session::AuthenticatedSession,
    id: &str,
    method: &str,
    params: Value,
) -> ResponseFrame {
    response(
        dispatch(
            state,
            session,
            RequestFrame::new(id, method, &params).unwrap(),
            Initiation::owner(),
        )
        .await,
    )
}

async fn someone_elses_chat(
    service: &crate::conversation::application::ConversationService,
    phone: &nessa_conversation_stores::owner_phone_test_support::Fixture,
) -> &'static str {
    let id = "00000000-0000-4000-8000-0000000000d9";
    let context = phone.session.context();
    service
        .create_command(
            service.commands().unwrap(),
            nessa_session_view::domain::ConversationId::new(id).unwrap(),
            crate::conversation::application::ConversationCaller {
                organization_id: context.organization_id().clone(),
                principal_id: nessa_auth::domain::PrincipalId::new("someone-else").unwrap(),
                surface_id: "desktop".into(),
                action_id: "theirs".into(),
                person: None,
            },
            crate::conversation::application::RequestedConversation {
                agent: None,
                model: None,
                approval_mode: None,
                environment: None,
                channel: None,
                begun_by: None,
                base: None,
                fork: false,
                side_of: None,
                effort: None,
                about: None,
                is_placed: false,
                starts_with: None,
            },
        )
        .await
        .unwrap();
    id
}

#[tokio::test]
async fn owner_phone_delete_retry_returns_the_idempotent_receipt() {
    let phone = fixture().await;
    let (service, _, repository, _) = conversation_test_support::fixture_with_wiring(
        ConversationLimits::default(),
        crate::conversation::application::ConversationWiring {
            commands: Some(command_store()),
            chat_parts: Some(crate::conversation::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    );
    let clock = Arc::new(FixedClock);
    let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
    let state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: phone.registry.clone(),
            access: phone.registry.clone(),
            clock: clock.clone(),
            policy,
            owner_phone_purpose: phone.devices.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_conversations(Arc::new(service.clone()))
    .with_passive_read(
        phone.paired_devices(),
        repository.clone(),
        Arc::new(EveryConversationGranted),
        conversation_test_support::access_policy(),
    );
    let id = "00000000-0000-4000-8000-0000000000d1";
    let target = |request: &str| json!({"sessionId": id, "requestId": request});
    let created = call(
        &state,
        &phone.session,
        "create",
        "sessions.create",
        target("create"),
    )
    .await;
    assert!(created.ok, "{created:?}");
    let theirs = someone_elses_chat(&service, &phone).await;
    let peek = call(
        &state,
        &phone.session,
        "peek-refused",
        "sessions.getActiveTurn",
        json!({"sessionId": theirs}),
    )
    .await;
    assert_eq!(peek.error.unwrap().code, "session_not_found");
    let shut = delete_chat(&state, &phone.session, theirs, "refused").await;
    assert_eq!(
        shut.err().unwrap(),
        Refused::Because(SessionErrorCode::SessionNotFound)
    );
    for (request, applied, why) in [
        ("delete-1", true, "the first delete"),
        (
            "delete-1",
            true,
            "a committed tombstone must reach the idempotent receipt, not an ownership refusal",
        ),
        ("delete-2", false, "a later request"),
    ] {
        let deleted = delete_chat(&state, &phone.session, id, request).await;
        assert_eq!(
            deleted.ok().map(|done| done.applied),
            Some(applied),
            "{why}"
        );
    }
    assert_eq!(
        close_chat(&state, &phone.session, id, "close").await.err(),
        Some(Refused::Because(SessionsCloseError::SessionDeleted))
    );
}

#[tokio::test]
async fn owner_phone_model_target_refusal_precedes_intent_and_native_control() {
    let phone = fixture().await;
    let provider = Arc::new(conversation_test_support::ProviderFactory::default());
    let repository = Arc::new(conversation_test_support::MemoryRepository::default());
    let execution_audit =
        Arc::new(conversation_test_support::RecordingModeExecutionAudit::default());
    let mode_audit = Arc::new(conversation_test_support::RecordingModeAudit::default());
    let service = crate::conversation::application::ConversationService::with_wiring(
        crate::conversation::application::ConversationDependencies {
            input_files: None,
            access_policy: conversation_test_support::access_policy(),
            agents: conversation_test_support::mode_agents(provider.clone(), execution_audit),
            storage: Arc::new(conversation_test_support::InMemoryStorage::new()),
            metadata: repository.clone(),
            mode_audit,
            creation_audit: Arc::new(conversation_test_support::AcceptingCreationAudit),
            file_link_audit: Arc::new(conversation_test_support::RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(
                conversation_test_support::RecordingTurnOriginAudit::default(),
            ),
            deletion_audit: Arc::new(conversation_test_support::AcceptingDeletionAudit),
            attachments: None,
            summaries: Arc::new(conversation_test_support::MemorySummaries::default()),
            listing: Arc::new(conversation_test_support::Unlisted),
            provider_sessions: conversation_test_support::claude_erasers(),
            deletion_budgets: conversation_test_support::DELETION_BUDGETS,
            message_commit_clock: conversation_test_support::runtime_message_commit_clock(),
            clock: Arc::new(conversation_test_support::TestClock),
            environment: conversation_test_support::in_process_environment(),
        },
        ConversationLimits::default(),
        None,
        crate::conversation::application::ConversationWiring {
            commands: Some(command_store()),
            ..Default::default()
        },
    )
    .unwrap();
    let clock = Arc::new(FixedClock);
    let state = ProductRouteState::new(
        ResourceId::new("gateway").unwrap(),
        OrganizationId::new("org").unwrap(),
        AudienceId::new("gateway").unwrap(),
        ProductDependencies {
            verifier: phone.registry.clone(),
            access: phone.registry.clone(),
            clock: clock.clone(),
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            owner_phone_purpose: phone.devices.clone(),
            owner_phone_policy: Arc::new(
                nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new()
                    .unwrap(),
            ),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_conversations(Arc::new(service.clone()))
    .with_passive_read(
        phone.paired_devices(),
        repository.clone(),
        Arc::new(EveryConversationGranted),
        conversation_test_support::access_policy(),
    );
    let id = "00000000-0000-4000-8000-0000000000d2";
    let created = call(
        &state,
        &phone.session,
        "create-model-target",
        "sessions.create",
        json!({"sessionId": id, "requestId": "create-model-target"}),
    )
    .await;
    assert!(created.ok, "{created:?}");
    let theirs = someone_elses_chat(&service, &phone).await;
    let opened_before = provider.open_calls.load(Ordering::SeqCst);
    let choose = "model-target-choice";
    let denied = set_model(&state, &phone.session, theirs, choose).await;
    assert!(
        matches!(
            denied,
            Err(Refused::Because(WithDetails {
                reason: Reason::Own(SessionsSetModelError::SessionNotFound),
                beside: None,
            }))
        ),
        "another person's chat is refused before the model changes"
    );
    assert!(repository.model_requests.lock().unwrap().is_empty());
    assert!(provider.model_updates.lock().unwrap().is_empty());
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opened_before);
    let accepted = set_model(&state, &phone.session, id, choose).await;
    let Ok(accepted) = accepted else {
        panic!("an admitted target still reaches the model owner")
    };
    assert_eq!(accepted.model, "second-model");
    assert_eq!(repository.model_requests.lock().unwrap().len(), 1);
    assert_eq!(provider.model_updates.lock().unwrap().len(), 1);
    service.shutdown().await.unwrap();
}

use super::{fixture, ActualHolding};
use crate::conversation::application::ConversationLimits;
use crate::conversation_test_support::{self, EveryConversationGranted};
use crate::product::chat_access::tests::dispatch;
use crate::product::{ProductDependencies, ProductRouteState};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiation};
use nessa_agent_ports::agent_execution::permissions::PermissionRules;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{AudienceId, OrganizationId, ResourceId};
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_conversation_stores::infrastructure::{CedarOwnerPhonePolicyEvaluator, PermissionMemory};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame};
use serde_json::{json, Value};
use std::sync::Arc;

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

#[tokio::test]
async fn spec_ophone_002_a_phone_is_offered_to_have_its_answer_remembered() {
    let phone = fixture().await;
    let directory = tempfile::tempdir().expect("permission rules");
    let private = directory.path().join("rules");
    nessa_local_storage::create_directory(&private).unwrap();
    let clock = Arc::new(FixedClock);
    let rules = Arc::new(
        PermissionMemory::open(&private.join("permission-rules.sqlite3"), clock.clone()).unwrap(),
    );
    let (service, _, repository, _) = conversation_test_support::fixture_with_wiring(
        ConversationLimits::default(),
        crate::conversation::application::ConversationWiring {
            commands: Some(command_store()),
            permission_rules: Some(rules.clone()),
            ..Default::default()
        },
    );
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
            owner_phone_policy: Arc::new(CedarOwnerPhonePolicyEvaluator::new().unwrap()),
            owner_phone_receivers: Some(Arc::new(ActualHolding(phone.receivers.clone()))),
            uptime_clock: clock,
            agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
        },
    )
    .with_conversations(Arc::new(service))
    .with_permission_rules(rules.clone())
    .with_passive_read(
        phone.receivers.clone(),
        repository.clone(),
        Arc::new(EveryConversationGranted),
        conversation_test_support::access_policy(),
    );
    let id = "00000000-0000-4000-8000-0000000000e1";
    let created = call(
        &state,
        &phone.session,
        "create",
        "sessions.create",
        json!({"sessionId": id, "requestId": "create"}),
    )
    .await;
    assert!(created.ok, "{created:?}");
    let sent = call(
        &state,
        &phone.session,
        "send",
        "sessions.send",
        json!({
            "sessionId": id,
            "requestId": "send-1",
            "turnId": "exec-send",
            "text": "hello",
            "attachments": [],
            "files": []
        }),
    )
    .await;
    assert!(
        rules.offers_remember(id, &ExecutionId::new("exec-send").unwrap()),
        "{sent:?}"
    );
    for option in ["nessa.remember.allow", "nessa.remember.deny", "allow"] {
        let answered = call(
            &state,
            &phone.session,
            option,
            "reviews.answer",
            json!({
                "sessionId": id,
                "requestId": option,
                "turnId": "exec-1",
                "reviewId": "0123456789abcdef0123456789abcdef",
                "permissionId": "perm-1",
                "optionId": option,
            }),
        )
        .await;
        assert_ne!(
            answered.error.as_ref().map(|error| error.code.as_str()),
            Some("not_allowed"),
            "{option}: {answered:?}"
        );
    }
}

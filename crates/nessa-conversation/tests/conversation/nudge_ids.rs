use super::*;
use crate::application::SubmittedMessage;
use crate::conversation_test_support::mode_fixture;
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_session_view::nudge;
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

#[tokio::test]
async fn a_person_cannot_send_an_input_under_a_nudge_id() {
    let (service, _, _, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    let refused = service
        .submit(
            id.clone(),
            caller(),
            nudge::nudge_execution("turn-1"),
            SubmittedMessage {
                text: "[Unshown files] Your turn wrote or named `report.md` but did not show them."
                    .into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await;
    assert!(
        matches!(refused, Err(ConversationError::InvalidInput)),
        "{refused:?}"
    );
    let view = service.read(id, caller()).await.unwrap();
    assert!(view.messages.is_empty() && view.pending.is_empty());
}

#[test]
#[should_panic(expected = "wired once")]
fn binding_a_service_slot_twice_panics() {
    let (service, _, _, _, _) = mode_fixture();
    service.bind_telemetry(nessa_telemetry::Telemetry::default());
    service.bind_telemetry(nessa_telemetry::Telemetry::default());
}

use super::*;
use crate::application::SubmittedMessage;
use crate::conversation_test_support::mode_fixture;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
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

#[tokio::test]
async fn wired_service_drops_without_reference_cycles() {
    use crate::application::{
        AgentPages, AgentPublish, AgentPublished, ChatPartsBuilt, ChatPartsWiring,
        ConversationFuture, ConversationWiring, HomeBoxHold, HomeBoxes, NotPublished,
        OwnershipWiring, ReadyToPublish,
    };
    use crate::conversation_test_support::fixture_with_wiring;
    use crate::domain::PlaceBox;
    use async_trait::async_trait;
    use nessa_agent_domain::agent_execution::subagents::OwnershipEvidence;
    use nessa_agent_engine::agent_execution::subagents::{
        LiveCapacity, MemoryOwnershipStore, OwnershipCoordinator, OwnershipDependencies,
    };
    use nessa_agent_ports::agent_execution::subagents::{OwnershipAudit, PortFailure};
    use nessa_chat_ports::{ChatFacts, ChatPortError, DisabledChatParts};
    use std::sync::{Arc, Mutex};
    use tokio::sync::watch;

    struct StubHomeBoxes;

    impl HomeBoxes for StubHomeBoxes {
        fn hold<'a>(&'a self, _: &'a PlaceBox) -> ConversationFuture<'a, Option<HomeBoxHold>> {
            Box::pin(async { Ok(None) })
        }
    }

    struct StubOwnershipAudit;

    #[async_trait]
    impl OwnershipAudit for StubOwnershipAudit {
        async fn record(&self, _: &OwnershipEvidence) -> Result<(), PortFailure> {
            Ok(())
        }
    }

    struct StubAgentPages;

    #[async_trait]
    impl AgentPages for StubAgentPages {
        async fn prepare(
            &self,
            _: &ConversationCaller,
            _: AgentPublish,
            _: u32,
        ) -> Result<ReadyToPublish, String> {
            Err("stub".into())
        }

        async fn asked(
            &self,
            _: &ConversationCaller,
            _: &str,
            _: &ReadyToPublish,
        ) -> Result<(), String> {
            Ok(())
        }

        async fn publish(
            &self,
            _: &ConversationCaller,
            _: &str,
            _: &ReadyToPublish,
            _: &crate::application::ReviewAnswerer,
            _: watch::Receiver<bool>,
        ) -> Result<AgentPublished, String> {
            Err("stub".into())
        }

        async fn not_published(
            &self,
            _: &ConversationCaller,
            _: &str,
            _: &ReadyToPublish,
            _: &NotPublished,
        ) {
        }
    }

    let captured_facts: Arc<Mutex<Option<Arc<dyn ChatFacts>>>> = Arc::new(Mutex::new(None));
    let facts_sink = captured_facts.clone();
    let (service, _, _, _) = fixture_with_wiring(
        ConversationLimits::default(),
        ConversationWiring {
            home_boxes: Some(Arc::new(StubHomeBoxes)),
            ownership: Some(OwnershipWiring::new(
                move |factory| {
                    OwnershipCoordinator::new(OwnershipDependencies {
                        store: Arc::new(MemoryOwnershipStore::new()),
                        audit: Arc::new(StubOwnershipAudit),
                        factory,
                        room: Arc::new(LiveCapacity::new(4)),
                    })
                },
                true,
                None,
            )),
            chat_parts: Some(ChatPartsWiring::with_agent_pages(move |facts| {
                *facts_sink.lock().unwrap() = Some(facts);
                ChatPartsBuilt {
                    parts: Arc::new(DisabledChatParts),
                    agent_pages: Some(Arc::new(StubAgentPages)),
                }
            })),
            ..ConversationWiring::default()
        },
    );
    service.resume_owned_threads().await.unwrap();
    let weak = service.downgrade();
    assert!(weak.is_alive());
    assert!(weak.upgrade().is_some());
    drop(service);
    assert!(!weak.is_alive());
    assert!(weak.upgrade().is_none());
    let facts = captured_facts.lock().unwrap().take().unwrap();
    assert!(facts.is_retiring());
    assert!(matches!(
        facts.admit().await,
        Err(ChatPortError::Unavailable)
    ));
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    assert!(matches!(
        facts.conversation_owner(&id).await,
        Err(ChatPortError::Unavailable)
    ));
}

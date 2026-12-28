use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationService, RequestedConversation, SubmissionMode,
    SubmittedMessage,
};
use nessa_conversation_stores::conversation_test_support::ProviderFactory;
use nessa_gateway_sessions::contract_tests::{
    running_contract, Chosen, RunningHarness, FIRST_MODEL,
};
use nessa_gateway_sessions::stand_ins::{offered_agent, KeptRunning, RunningChat};
use nessa_gateway_sessions::{HowItRuns, ServiceRunning, WaitingTurns};
use nessa_session_view::domain::{ConversationId, ConversationModelId};
use tokio::sync::oneshot;

fn person(principal: &str, request_id: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "panel".to_owned(),
        action_id: request_id.to_owned(),
        person: None,
    }
}

struct Real {
    service: ConversationService,
    running: ServiceRunning,
    provider: Arc<ProviderFactory>,
}

impl Real {
    fn new() -> Self {
        let (service, provider, ..) =
            nessa_conversation_stores::conversation_test_support::mode_fixture_with_wiring(
                nessa_conversation::application::ConversationWiring {
                    chat_parts: Some(nessa_conversation::application::ChatPartsWiring::disabled()),
                    ..Default::default()
                },
            );
        Self {
            running: ServiceRunning(service.clone()),
            service,
            provider,
        }
    }
}

impl Real {
    async fn submit(&self, owner: &ConversationCaller, chat: &ConversationId, turn: &str) {
        let message = SubmittedMessage {
            text: turn.to_owned(),
            ..SubmittedMessage::default()
        };
        let by = person(owner.principal_id.as_str(), turn);
        self.service
            .submit(
                chat.clone(),
                by,
                turn.to_owned(),
                message,
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
    }
}

#[async_trait]
impl RunningHarness for Real {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn runs(&self) -> &dyn HowItRuns {
        &self.running
    }

    fn turns(&self) -> &dyn WaitingTurns {
        &self.running
    }

    async fn chat(&self, owner: &ConversationCaller) -> ConversationId {
        let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
        self.service
            .create(id.clone(), owner.clone(), RequestedConversation::default())
            .await
            .unwrap();
        self.submit(owner, &id, "before").await;
        tokio::time::timeout(Duration::from_secs(5), async {
            let running = || self.service.active_execution(id.clone(), owner.clone());
            while running().await.unwrap().is_some() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        id
    }

    async fn ask(&self, owner: &ConversationCaller, chat: &ConversationId, turns: &[&str]) {
        let (release, gate) = oneshot::channel();
        *self.provider.execution_gate.lock().unwrap() = Some(gate);
        std::mem::forget(release);
        for turn in turns {
            self.submit(owner, chat, turn).await;
        }
    }

    async fn chosen(&self, owner: &ConversationCaller, chat: &ConversationId) -> Chosen {
        let view = self.service.read(chat.clone(), owner.clone()).await;
        let chosen = view.unwrap().selection.unwrap();
        (chosen.agent, chosen.model, chosen.approval_mode)
    }

    async fn delete(&self, owner: &ConversationCaller, chat: &ConversationId) {
        self.service
            .delete(chat.clone(), owner.clone())
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn spec_sessarea_031_contract_on_the_service() {
    running_contract(&Real::new()).await;
}

#[derive(Default)]
struct Fake(KeptRunning);

#[async_trait]
impl RunningHarness for Fake {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn runs(&self) -> &dyn HowItRuns {
        &self.0
    }

    fn turns(&self) -> &dyn WaitingTurns {
        &self.0
    }

    async fn chat(&self, owner: &ConversationCaller) -> ConversationId {
        let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
        let model = ConversationModelId::new(FIRST_MODEL).unwrap();
        self.0
            .put(id.clone(), RunningChat::of(owner, offered_agent(), model));
        id
    }

    async fn ask(&self, _: &ConversationCaller, chat: &ConversationId, turns: &[&str]) {
        let mut kept = self.0.chat(chat).unwrap();
        kept.waiting = turns[1..].iter().map(|turn| (*turn).to_owned()).collect();
        self.0.put(chat.clone(), kept);
    }

    async fn chosen(&self, _: &ConversationCaller, chat: &ConversationId) -> Chosen {
        let kept = self.0.chat(chat).unwrap();
        (kept.agent, kept.model.as_str().to_owned(), kept.mode)
    }

    async fn delete(&self, _: &ConversationCaller, chat: &ConversationId) {
        let mut kept = self.0.chat(chat).unwrap();
        kept.deleted = true;
        self.0.put(chat.clone(), kept);
    }
}

#[tokio::test]
async fn spec_sessarea_031_contract_on_the_stand_in() {
    running_contract(&Fake::default()).await;
}

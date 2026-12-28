use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationLimits, ConversationService, DecisionForCall,
    RequestedConversation,
};
use nessa_conversation_stores::conversation_test_support::{
    fixture_with_summaries, MemorySummaries,
};
use nessa_gateway_sessions::contract_tests::{decisions_contract, DecisionsHarness};
use nessa_gateway_sessions::stand_ins::KeptDecisions;
use nessa_gateway_sessions::voice::application::AutoPickPause;
use nessa_gateway_sessions::{ServiceDecisions, WaitingDecisions};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::{OwnerAsk, OwnerDecision};

fn person(principal: &str, request_id: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "panel".to_owned(),
        action_id: request_id.to_owned(),
        person: None,
    }
}

fn new_id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}

struct Real {
    service: ConversationService,
    decisions: ServiceDecisions,
    summaries: Arc<MemorySummaries>,
}

#[async_trait]
impl DecisionsHarness for Real {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn decisions(&self) -> &dyn WaitingDecisions {
        &self.decisions
    }

    fn pause(&self) -> &dyn AutoPickPause {
        &self.decisions
    }

    async fn put(&self, owner: &ConversationCaller, ask: OwnerAsk) -> ConversationId {
        let id = new_id();
        let asked = RequestedConversation::default();
        let made = self.service.create(id.clone(), owner.clone(), asked);
        made.await.unwrap();
        let waiting = OwnerDecision {
            ask,
            outcome: None,
            auto_pick_paused: false,
            auto_pick_due_at_ms: None,
            can_show_anyway: false,
        };
        let mut decisions = self.summaries.decisions.lock().unwrap();
        decisions.insert(id.clone(), vec![waiting]);
        id
    }

    fn pause_ended_at(&self, chat: &ConversationId) -> Option<u64> {
        let decisions = self.summaries.decisions.lock().unwrap();
        decisions[chat][0].ask.call_pause_ended_at_ms
    }
}

#[derive(Default)]
struct StandIn(KeptDecisions);

#[async_trait]
impl DecisionsHarness for StandIn {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn decisions(&self) -> &dyn WaitingDecisions {
        &self.0
    }

    fn pause(&self) -> &dyn AutoPickPause {
        &self.0
    }

    async fn put(&self, owner: &ConversationCaller, ask: OwnerAsk) -> ConversationId {
        let conversation_id = new_id();
        self.0.put(
            owner,
            DecisionForCall {
                conversation_id: conversation_id.clone(),
                title: String::new(),
                blocking: true,
                ask,
                chat: String::new(),
                folder: false,
            },
        );
        conversation_id
    }

    fn pause_ended_at(&self, chat: &ConversationId) -> Option<u64> {
        self.0.pause_ended_at(chat)
    }
}

#[tokio::test]
async fn spec_sessarea_022_contract_on_the_stand_in() {
    decisions_contract(&StandIn::default()).await;
}

#[tokio::test]
async fn spec_sessarea_022_contract_on_the_service() {
    let (service, _, summaries) = fixture_with_summaries(ConversationLimits::default());
    let real = Real {
        decisions: ServiceDecisions(service.clone()),
        service,
        summaries,
    };
    decisions_contract(&real).await;
}

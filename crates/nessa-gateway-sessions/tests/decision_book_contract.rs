use async_trait::async_trait;
use nessa_conversation::application::{ConversationCaller, ConversationSummaries, HelperNoteWrite};
use nessa_gateway_sessions::contract_tests::{
    decision_book_contract, helper_settings_contract, DecisionBookHarness,
};
use nessa_gateway_sessions::stand_ins::{Came, KeptDecisionBook, SENT_BACK};
use nessa_gateway_sessions::{ChatDecisions, DecisionHelper, DecisionHistory, ServiceDecisions};
use nessa_session_view::domain::{ConversationId, ConversationSummary};
use nessa_session_view::view::{DecisionActor, OwnerAsk, Settlement};

mod support;

use support::{new_id, person, OnDisk, NOW_MS};

struct Real {
    kept: OnDisk,
    decisions: ServiceDecisions,
}

impl Real {
    fn new() -> Self {
        let kept = OnDisk::with_wiring(Default::default());
        Self {
            decisions: ServiceDecisions(kept.service.clone()),
            kept,
        }
    }
}

#[async_trait]
impl DecisionBookHarness for Real {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn chats(&self) -> &dyn ChatDecisions {
        &self.decisions
    }

    fn history(&self) -> &dyn DecisionHistory {
        &self.decisions
    }

    fn helper(&self) -> &dyn DecisionHelper {
        &self.decisions
    }

    async fn put(&self, owner: &ConversationCaller, ask: OwnerAsk, came: Came) -> ConversationId {
        let chat = self.kept.chat(owner).await;
        let id = ask.ask_id.clone();
        let asked = ConversationSummary::after_asking(None, ask);
        let (text, settlement) = match came {
            Came::Waiting => ("", None),
            Came::Answered => ("Keep", Some(Settlement::decided(DecisionActor::Pill))),
            Came::SentBackByHelper => ("Ask again.", Some(SENT_BACK)),
        };
        let store: &dyn ConversationSummaries = self.kept.store.as_ref();
        let by = Some(owner.principal_id.as_str());
        let kept = store.record(&chat, asked.clone(), "default", None).await;
        kept.unwrap();
        if let Some(settlement) = settlement {
            let settled = asked.answering(Some(&id), text, settlement, NOW_MS);
            store.record(&chat, settled, "default", by).await.unwrap();
        }
        chat
    }

    async fn ask_again(&self, _: &ConversationCaller, chat: &ConversationId, ask: OwnerAsk) {
        let store: &dyn ConversationSummaries = self.kept.store.as_ref();
        let before = store.load(chat).await.unwrap();
        let asked = ConversationSummary::after_asking(before.as_ref(), ask);
        store.record(chat, asked, "default", None).await.unwrap();
    }

    async fn put_note(&self, owner: &ConversationCaller, note: &str) {
        let write = HelperNoteWrite {
            organization_id: owner.organization_id.clone(),
            project_id: "default".to_owned(),
            owner_id: owner.principal_id.clone(),
            note_id: None,
            new_note_id: note.to_owned(),
            text: "Prefers small steps.".to_owned(),
            source: "A decision".to_owned(),
            topic_key: None,
            source_ask_id: None,
            at_ms: NOW_MS,
        };
        self.kept.store.upsert_helper_note(write).await.unwrap();
    }
}

#[derive(Default)]
struct StandIn(KeptDecisionBook);

#[async_trait]
impl DecisionBookHarness for StandIn {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn chats(&self) -> &dyn ChatDecisions {
        &self.0
    }

    fn history(&self) -> &dyn DecisionHistory {
        &self.0
    }

    fn helper(&self) -> &dyn DecisionHelper {
        &self.0
    }

    async fn put(&self, owner: &ConversationCaller, ask: OwnerAsk, came: Came) -> ConversationId {
        let chat = new_id();
        self.0.put(owner, &chat, ask, came);
        chat
    }

    async fn ask_again(&self, owner: &ConversationCaller, chat: &ConversationId, ask: OwnerAsk) {
        self.0.put(owner, chat, ask, Came::Waiting);
    }

    async fn put_note(&self, owner: &ConversationCaller, note: &str) {
        self.0.put_note(owner, note);
    }
}

#[tokio::test]
async fn spec_sessarea_025_contract_on_the_stand_in() {
    decision_book_contract(&StandIn::default()).await;
}

#[tokio::test]
async fn spec_sessarea_025_contract_on_the_service() {
    decision_book_contract(&Real::new()).await;
}

#[tokio::test]
async fn spec_sessarea_027_contract_on_the_stand_in() {
    helper_settings_contract(&StandIn::default()).await;
}

#[tokio::test]
async fn spec_sessarea_027_contract_on_the_service() {
    helper_settings_contract(&Real::new()).await;
}

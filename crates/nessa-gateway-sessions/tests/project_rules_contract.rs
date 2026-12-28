use async_trait::async_trait;
use nessa_conversation::application::{ConversationCaller, ConversationSummaries};
use nessa_gateway_sessions::contract_tests::{project_rules_contract, ProjectRulesHarness};
use nessa_gateway_sessions::stand_ins::KeptProjectRules;
use nessa_gateway_sessions::{RulesOfProjects, ServiceProjectRules};
use nessa_session_view::domain::ConversationSummary;
use nessa_session_view::view::{DecisionActor, OwnerAsk, Settlement};

mod support;

use support::{person, OnDisk, NOW_MS};

struct Real {
    rules: ServiceProjectRules,
    kept: OnDisk,
}

#[async_trait]
impl ProjectRulesHarness for Real {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn rules(&self) -> &dyn RulesOfProjects {
        &self.rules
    }

    async fn put_settled(&self, owner: &ConversationCaller, ask: OwnerAsk) {
        let chat = self.kept.chat(owner).await;
        let id = ask.ask_id.clone();
        let settled = ConversationSummary::after_asking(None, ask).answering(
            Some(&id),
            "Keep",
            Settlement::decided(DecisionActor::Pill),
            NOW_MS,
        );
        let store: &dyn ConversationSummaries = self.kept.store.as_ref();
        let by = Some(owner.principal_id.as_str());
        store.record(&chat, settled, "default", by).await.unwrap();
    }
}

#[derive(Default)]
struct StandIn(KeptProjectRules);

#[async_trait]
impl ProjectRulesHarness for StandIn {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn rules(&self) -> &dyn RulesOfProjects {
        &self.0
    }

    async fn put_settled(&self, owner: &ConversationCaller, ask: OwnerAsk) {
        self.0.put_guess(owner, &ask.ask_id);
    }
}

#[tokio::test]
async fn spec_sessarea_028_contract_on_the_stand_in() {
    project_rules_contract(&StandIn::default()).await;
}

#[tokio::test]
async fn spec_sessarea_028_contract_on_the_service() {
    let kept = OnDisk::with_wiring(Default::default());
    let real = Real {
        rules: ServiceProjectRules(kept.service.clone()),
        kept,
    };
    project_rules_contract(&real).await;
}

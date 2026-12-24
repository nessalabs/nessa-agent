use std::sync::atomic::Ordering;
use std::sync::Arc;

use nessa_agent_ports::agent_execution::commands::{CreationStorage, MutationOutcome};
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_agent_ports::agent_execution::sessions::SessionStorage;
use nessa_auth::domain::MembershipRole;
use nessa_contract_sessions::methods::{
    ConversationSend, ConversationSetApprovalMode, ConversationSetModel, ConversationSteer,
};
use nessa_conversation::application::{
    ConversationCaller, ConversationService, RequestedConversation,
};
use nessa_conversation_stores::conversation_test_support::mode_fixture;
use nessa_gateway_frame::testing::{ask, owner, person, Said, SignedIn};
use nessa_gateway_sessions::stand_ins::{StandInDoor, StandInPhone, StandInTimes};
use nessa_gateway_sessions::{RunningArea, SendingArea, ServiceRunning, ServiceSending, Standings};
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const CHAT: &str = "11111111-1111-4111-8111-111111111111";

async fn made(service: &ConversationService) {
    let caller = ConversationCaller::signed_in(&person("person", "org"), "create".to_owned());
    let chat = ConversationId::new(CHAT).unwrap();
    let wanted = RequestedConversation::default();
    service.create(chat, caller, wanted).await.unwrap();
}

fn sending(service: &ConversationService) -> SendingArea {
    let sending = Arc::new(ServiceSending(service.clone()));
    let person = || Arc::new(SignedIn::now("person", "org", MembershipRole::Admin));
    SendingArea {
        door: Arc::new(StandInDoor::default()),
        phone: Arc::new(StandInPhone::default()),
        standings: Standings {
            access: person(),
            clock: person(),
        },
        teams: None,
        times: Arc::new(StandInTimes::default()),
        chats: sending.clone(),
        turns: sending.clone(),
        notes: sending,
    }
}

fn running(service: &ConversationService) -> RunningArea {
    let running = Arc::new(ServiceRunning(service.clone()));
    RunningArea {
        door: Arc::new(StandInDoor::default()),
        runs: running.clone(),
        turns: running,
    }
}

async fn choose(area: &RunningArea, agent: &str) -> Result<Value, Said> {
    let params = json!({
        "conversationId": CHAT,
        "requestId": "model",
        "agent": agent,
        "model": "second-model",
    });
    let me = owner(person("person", "org"));
    ask::<ConversationSetModel>(area, &me, params).await
}

#[tokio::test]
async fn spec_model_070_selection_changed_send_steer_set_model() {
    let (service, provider, ..) = mode_fixture();
    made(&service).await;
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    service.bind_commands(storage.clone());
    let (area, me) = (sending(&service), owner(person("person", "org")));

    for (method, agent, outcome) in [
        ("send", "claude", MutationOutcome::ModelChangedBeforeAttempt),
        ("steer", "codex", MutationOutcome::AgentChangedBeforeAttempt),
    ] {
        let params = json!({
            "conversationId": CHAT,
            "requestId": method,
            "executionId": method,
            "text": "stale",
            "attachments": [],
            "files": [],
            "expectedSelection": { "agent": agent, "model": "second-model" },
        });
        for _ in 0..2 {
            let sent = match method {
                "send" => ask::<ConversationSend>(&area, &me, params.clone()).await,
                _ => ask::<ConversationSteer>(&area, &me, params.clone()).await,
            };
            let (_, code, _) = sent.expect_err("a stale choice is refused");
            assert_eq!(code, "selection_changed", "{method}");
        }
        let kept = storage.open_creation("person".into(), method.into(), false);
        let kept = kept.await.unwrap().unwrap();
        let kept = kept.load_mutation(method).await.unwrap().unwrap();
        assert_eq!(kept.outcome(), Some(outcome));
    }
    storage.shutdown().await.unwrap();

    let (_, code, _) = choose(&running(&service), "codex").await.unwrap_err();
    assert_eq!(code, "selection_changed");
    assert!(provider.messages.lock().unwrap().is_empty());
    assert!(provider.model_updates.lock().unwrap().is_empty());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_070_settled_mode_mismatch_is_distinct_from_an_unsettled_change() {
    let (settled, provider, ..) = mode_fixture();
    made(&settled).await;
    provider.no_live_model.store(true, Ordering::SeqCst);
    *provider.target_mode_override.lock().unwrap() = Some(ApprovalMode::Auto);

    let (changing, _, repository, ..) = mode_fixture();
    made(&changing).await;
    let lost = &repository.lose_mode_intent_ack;
    lost.store(true, Ordering::SeqCst);

    let me = owner(person("person", "org"));
    for _ in ["first", "retry"] {
        let (_, code, details) = choose(&running(&settled), "claude").await.unwrap_err();
        assert_eq!(code, "approval_mode_uncertain");
        assert_eq!(details, Some(json!({ "selectionOutcome": "notApplied" })));

        let auto = json!({ "conversationId": CHAT, "requestId": "mode", "mode": "auto" });
        let area = running(&changing);
        let asked = ask::<ConversationSetApprovalMode>(&area, &me, auto).await;
        let (_, code, details) = asked.unwrap_err();
        assert_eq!((code, details), ("approval_mode_uncertain", None));
    }
    changing.shutdown().await.unwrap();
    settled.shutdown().await.unwrap();
}

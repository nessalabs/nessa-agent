use std::sync::atomic::Ordering;
use std::sync::Arc;

use nessa_agent_ports::agent_execution::commands::{CreationStorage, MutationOutcome};
use nessa_agent_ports::agent_execution::providers::ApprovalMode;
use nessa_agent_ports::agent_execution::sessions::SessionStorage;
use nessa_auth_ports::domain::MembershipRole;
use nessa_contract_sessions::methods::{
    SessionsSend, SessionsSetApprovalMode, SessionsSetModel, SessionsSteer,
};
use nessa_conversation::application::{
    ConversationCaller, ConversationDependencies, ConversationLimits, ConversationService,
    ConversationWiring, RequestedConversation,
};
use nessa_conversation_stores::conversation_test_support::{
    access_policy, claude_erasers, in_process_environment, mode_agents, mode_fixture,
    runtime_message_commit_clock, AcceptingCreationAudit, AcceptingDeletionAudit, InMemoryStorage,
    MemoryRepository, MemorySummaries, ProviderFactory, RecordingFileLinkAudit, RecordingModeAudit,
    RecordingModeExecutionAudit, RecordingTurnOriginAudit, TestClock, Unlisted, DELETION_BUDGETS,
};
use nessa_gateway_frame::testing::{ask, owner, person, Said, SignedIn};
use nessa_gateway_sessions::stand_ins::{StandInDoor, StandInTimes};
use nessa_gateway_sessions::{
    NothingSetAside, RunningArea, SendingArea, ServiceRunning, ServiceSending, Standings,
};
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

fn standings() -> Standings {
    let person = || Arc::new(SignedIn::now("person", "org", MembershipRole::Admin));
    Standings {
        access: person(),
        clock: person(),
    }
}

fn sending(service: &ConversationService) -> SendingArea {
    let sending = Arc::new(ServiceSending(service.clone()));
    SendingArea {
        set_aside: Arc::new(NothingSetAside),
        door: Arc::new(StandInDoor::default()),
        standings: standings(),
        teams: None,
        times: Arc::new(StandInTimes::default()),
        chats: sending.clone(),
        turns: sending.clone(),
        notes: sending,
        saved: None,
    }
}

fn running(service: &ConversationService) -> RunningArea {
    let running = Arc::new(ServiceRunning(service.clone()));
    RunningArea {
        door: Arc::new(StandInDoor::default()),
        runs: running.clone(),
        turns: running,
        standings: standings(),
    }
}

async fn choose(area: &RunningArea, agent: &str) -> Result<Value, Said> {
    let params = json!({
        "sessionId": CHAT,
        "requestId": "model",
        "agent": agent,
        "model": "second-model",
    });
    let me = owner(person("person", "org"));
    ask::<SessionsSetModel>(area, &me, params).await
}

#[tokio::test]
async fn spec_model_070_selection_changed_send_steer_set_model() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let provider = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let execution_audit = Arc::new(RecordingModeExecutionAudit::default());
    let mode_audit = Arc::new(RecordingModeAudit::default());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: access_policy(),
            agents: mode_agents(provider.clone(), execution_audit),
            storage: Arc::new(InMemoryStorage::new()),
            metadata: repository,
            mode_audit,
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            provider_sessions: claude_erasers(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: runtime_message_commit_clock(),
            clock: Arc::new(TestClock),
            environment: in_process_environment(),
        },
        ConversationLimits::default(),
        None,
        ConversationWiring {
            commands: Some(storage.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    made(&service).await;
    let (area, me) = (sending(&service), owner(person("person", "org")));

    for (method, agent, outcome) in [
        ("send", "claude", MutationOutcome::ModelChangedBeforeAttempt),
        ("steer", "codex", MutationOutcome::AgentChangedBeforeAttempt),
    ] {
        let params = json!({
            "sessionId": CHAT,
            "requestId": method,
            "turnId": method,
            "text": "stale",
            "attachments": [],
            "files": [],
            "ifSelection": { "agent": agent, "model": "second-model" },
        });
        for _ in 0..2 {
            let sent = match method {
                "send" => ask::<SessionsSend>(&area, &me, params.clone()).await,
                _ => ask::<SessionsSteer>(&area, &me, params.clone()).await,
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

        let auto = json!({ "sessionId": CHAT, "requestId": "mode", "mode": "auto" });
        let area = running(&changing);
        let asked = ask::<SessionsSetApprovalMode>(&area, &me, auto).await;
        let (_, code, details) = asked.unwrap_err();
        assert_eq!((code, details), ("approval_mode_uncertain", None));
    }
    changing.shutdown().await.unwrap();
    settled.shutdown().await.unwrap();
}

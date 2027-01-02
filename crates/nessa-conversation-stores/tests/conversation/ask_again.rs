use crate::application::{
    ConversationCaller, ConversationError, ConversationService, RequestedConversation,
    SubmissionMode, SubmittedMessage,
};
use crate::conversation_test_support::{
    mode_fixture, mode_fixture_with_storage, ColdHistory, MemorySummaries, ProviderFactory,
};
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_agent_domain::agent_execution::permissions::{
    DeadlineReason, PermissionDecision, PermissionEffect, PermissionId, PermissionOfferPolicy,
    PermissionOption, PermissionOptionId, PermissionOptions, PermissionReviewDeadline,
    PermissionScope, PermissionToolClass,
};
use nessa_agent_domain::agent_execution::prompts::MessageSender;
use nessa_agent_domain::agent_execution::tools::{
    ToolCallId, ToolCallUpdate, ToolObservation, ToolStatus,
};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_session_view::view::{ConversationMessageStatus, ConversationView};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

fn caller_of(principal: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "desktop".into(),
        action_id: Uuid::new_v4().to_string(),
        person: None,
    }
}

fn caller() -> ConversationCaller {
    caller_of("person")
}

fn missed(tool: &str, command: &str) -> Vec<ExecutionUpdate> {
    let why = "nobody answered";
    vec![
        ExecutionUpdate::Tool(ToolCallUpdate::new(
            ToolCallId::new(tool).unwrap(),
            Some("Shell".into()),
            None,
            Some(ToolStatus::Running),
            None,
            None,
        )),
        ExecutionUpdate::PermissionRequested {
            id: PermissionId::new("7").unwrap(),
            tool_id: ToolCallId::new(tool).unwrap(),
            observation: ToolObservation::default(),
            input: ToolReviewInput {
                name: "Bash".into(),
                arguments_json: format!("{{\"command\":\"{command}\"}}"),
            },
            options: PermissionOptions::new(
                vec![PermissionOption::new(
                    PermissionOptionId::new("allow").unwrap(),
                    "Allow once",
                    PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request()),
                )
                .unwrap()],
                &PermissionOfferPolicy::once_only(),
            )
            .unwrap(),
            deadline: Some(
                PermissionReviewDeadline::new(
                    PermissionToolClass::Other,
                    Duration::from_secs(30),
                    PermissionEffect::Deny,
                    why,
                )
                .unwrap()
                .promise(1_700_000_030_000)
                .unwrap(),
            ),
        },
        ExecutionUpdate::DeadlineAnswered {
            id: PermissionId::new("7").unwrap(),
            effect: PermissionEffect::Deny,
            reason: DeadlineReason::new(why).unwrap(),
        },
    ]
}

async fn settled(service: &ConversationService, id: &ConversationId) -> ConversationView {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let view = service.read(id.clone(), caller()).await.unwrap();
            if view
                .messages
                .iter()
                .all(|message| message.status == ConversationMessageStatus::Completed)
            {
                return view;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}

async fn a_chat(
    updates: Vec<ExecutionUpdate>,
) -> (ConversationService, Arc<ProviderFactory>, ConversationId) {
    let (service, provider, _, _, _) = mode_fixture();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    run_the_tests(&service, &provider, &id, updates).await;
    (service, provider, id)
}

async fn run_the_tests(
    service: &ConversationService,
    provider: &ProviderFactory,
    id: &ConversationId,
    updates: Vec<ExecutionUpdate>,
) {
    *provider.execution_updates.lock().unwrap() = updates;
    service
        .submit(
            id.clone(),
            caller(),
            "first".into(),
            SubmittedMessage {
                text: "run the tests".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    settled(service, id).await;
    provider.execution_updates.lock().unwrap().clear();
}

#[tokio::test]
async fn spec_panelask_020_the_agent_is_asked_and_the_chat_shows_no_message() {
    let (service, provider, id) = a_chat(missed("call", "npm test")).await;
    service
        .ask_again(
            id.clone(),
            caller(),
            Initiation::owner(),
            true,
            "first".into(),
        )
        .await
        .unwrap();
    let view = settled(&service, &id).await;
    let told = provider.messages.lock().unwrap().last().unwrap().clone();
    assert_eq!(told.sender(), &MessageSender::Internal);
    assert!(
        told.text_str()
            .contains("- Bash: {\"command\":\"npm test\"}"),
        "{}",
        told.text_str()
    );
    assert_eq!(view.messages.len(), 2);
    assert_eq!(view.messages[0].user_text, "run the tests");
    assert_eq!(view.messages[1].user_text, "");
}

#[tokio::test]
async fn spec_panelask_020_pressing_twice_asks_once() {
    let (service, provider, id) = a_chat(missed("call", "npm test")).await;
    let press = || {
        service.ask_again(
            id.clone(),
            caller(),
            Initiation::owner(),
            true,
            "first".into(),
        )
    };
    let (one, two) = tokio::join!(press(), press());
    assert!(one.is_ok() && two.is_ok(), "{one:?} {two:?}");
    settled(&service, &id).await;
    press().await.unwrap();
    assert_eq!(settled(&service, &id).await.messages.len(), 2);
    assert_eq!(provider.messages.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn spec_panelask_020_only_a_missed_question_of_ones_own_chat_is_asked_again() {
    let (service, provider, id) = a_chat(Vec::new()).await;
    for turn in ["first", "never", ""] {
        let refused = service
            .ask_again(id.clone(), caller(), Initiation::owner(), true, turn.into())
            .await;
        assert!(
            matches!(refused, Err(ConversationError::InvalidInput)),
            "{turn}: {refused:?}"
        );
    }
    let (other, _, missed) = a_chat(missed("call", "npm test")).await;
    let refused = other
        .ask_again(
            missed,
            caller_of("another"),
            Initiation::owner(),
            true,
            "first".into(),
        )
        .await;
    assert!(
        matches!(refused, Err(ConversationError::NotFound)),
        "{refused:?}"
    );
    assert_eq!(provider.messages.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn spec_panelask_020_a_long_chat_read_from_disk_is_asked_from_its_whole_history() {
    let directory = tempfile::tempdir().unwrap();
    let sessions = Arc::new(ColdHistory::new(directory.path().join("sessions")));
    let (service, provider, _, _, _) =
        mode_fixture_with_storage(Arc::new(MemorySummaries::default()), sessions.clone());
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(id.clone(), caller(), RequestedConversation::default())
        .await
        .unwrap();
    service.close(id.clone(), caller()).await.unwrap();
    sessions.extend(&id).await;
    run_the_tests(&service, &provider, &id, missed("call", "npm test")).await;
    service.close(id.clone(), caller()).await.unwrap();
    sessions.restart().await;
    service
        .ask_again(
            id.clone(),
            caller(),
            Initiation::owner(),
            true,
            "first".into(),
        )
        .await
        .unwrap();
    assert!(sessions
        .first_prefix()
        .snapshot()
        .is_none_or(|snapshot| snapshot.invocations.is_empty()));
    settled(&service, &id).await;
    assert_eq!(provider.messages.lock().unwrap().len(), 2);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_panelask_020_a_turn_far_back_in_the_chat_is_still_asked_again() {
    let (service, provider, id) = a_chat(missed("call", "npm test")).await;
    for turn in 0..30 {
        service
            .submit(
                id.clone(),
                caller(),
                format!("later-{turn}"),
                SubmittedMessage {
                    text: "go on".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        settled(&service, &id).await;
    }
    service
        .ask_again(
            id.clone(),
            caller(),
            Initiation::owner(),
            true,
            "first".into(),
        )
        .await
        .unwrap();
    settled(&service, &id).await;
    let messages = provider.messages.lock().unwrap();
    assert_eq!(messages.len(), 32);
    assert!(messages[31].text_str().contains("npm test"));
}

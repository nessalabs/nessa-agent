use super::*;
use crate::app_call_test_support::{
    caller, Fixture, Hold, INSTANCE, OTHER_INSTANCE, SERVER, UI_TOOL,
};
use crate::application::app_reviews::{
    ALLOW, ALLOW_APP, APP_REVIEW_DEADLINE, DENY, MAX_HELD_CONTEXTS, MAX_OPEN_APP_REVIEWS,
};
use crate::application::{
    ContextDrop, ConversationModeRequest, ConversationModeRequestState, ConversationRepository,
    McpAppAsk,
};
use crate::application::{
    ConversationDeletionBudgets, ConversationLimits, SubmissionMode, SubmittedImage,
    SubmittedMessage, MAX_APP_CALLS,
};
use crate::conversation_test_support::DELETION_BUDGETS;
use crate::domain::ConversationDeletion;
use nessa_agent_domain::agent_execution::prompts::{AppModelContext, MessageSender, UserMessage};
use nessa_agent_engine::handles::SendError;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_auth_ports::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_session_view::view::{
    ConversationMessageApp, ConversationMessageStatus, ConversationPermissionOrigin,
    SubmissionReceipt,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{oneshot, Notify};

fn refused(result: Result<impl std::fmt::Debug, ConversationError>) -> McpAppError {
    match result {
        Err(ConversationError::McpApp(error)) => error,
        other => panic!("expected an app refusal, got {other:?}"),
    }
}

fn person_by(action: &str) -> McpAppInitiator {
    McpAppInitiator::Person {
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".into(),
        request_id: action.into(),
    }
}

fn the_app() -> McpAppInitiator {
    McpAppInitiator::App {
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".into(),
    }
}

fn written_by(fixture: &Fixture) -> ConversationMessageApp {
    ConversationMessageApp {
        execution_id: fixture.execution_id.clone(),
        tool_id: fixture.tool_id.clone(),
        server: SERVER.into(),
        tool: UI_TOOL.into(),
    }
}

impl Fixture {
    async fn idle(&self) {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let view = self
                    .service
                    .read(self.id.clone(), caller("read"))
                    .await
                    .unwrap();
                if view.pending.is_empty()
                    && view
                        .messages
                        .iter()
                        .all(|message| message.status == ConversationMessageStatus::Completed)
                {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }

    async fn sent(&self, instance: &str, text: &str) -> Result<String, ConversationError> {
        let (task, review) = self.held_message(instance, text).await;
        self.answer(&review, ALLOW).await;
        task.await.unwrap()
    }

    async fn sent_as(
        &self,
        instance: &str,
        request: &str,
        text: &str,
    ) -> Result<String, ConversationError> {
        let (task, review) = self.asked(instance, request, text).await;
        self.answer(&review, ALLOW).await;
        task.await.unwrap()
    }

    async fn contexts_given(&self, execution: &str) -> Vec<Option<String>> {
        self.given(execution)
            .await
            .app_model_context()
            .iter()
            .map(|context| context.text().map(str::to_owned))
            .collect()
    }

    async fn person_turn(&self, execution: &str) {
        self.person_sends(execution, "and now?").await;
        self.idle().await;
    }

    fn held_now(&self) -> Vec<String> {
        self.service
            .apps_of(&self.id)
            .held()
            .iter()
            .map(|context| context.text().unwrap_or_default().to_owned())
            .collect()
    }

    fn hold_admission(&self) -> (Arc<Notify>, oneshot::Sender<()>) {
        let began = Arc::new(Notify::new());
        let (go, gate) = oneshot::channel();
        *self.execution_audit.hold.lock().unwrap() = Some((began.clone(), gate));
        (began, go)
    }
}

async fn fixture_with_wiring(
    configure: impl FnOnce(&mut crate::application::ConversationWiring),
) -> Fixture {
    Fixture::with_wiring(configure).await
}

async fn on_record(fixture: &Fixture, from: usize, phase: &McpAppAuditPhase) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !fixture.audit.phases()[from..].contains(phase) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

async fn approved_on_record(fixture: &Fixture, from: usize) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while !fixture.audit.phases()[from..]
            .iter()
            .any(|phase| matches!(phase, McpAppAuditPhase::Approved { .. }))
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

async fn drops(fixture: &Fixture) -> Vec<(ContextDrop, McpAppInitiator)> {
    fixture.drops.settled().await;
    let records = fixture.audit.records.lock().unwrap().clone();
    records
        .iter()
        .enumerate()
        .filter_map(|(at, record)| match record.phase {
            McpAppAuditPhase::ContextDropped { cause } => {
                assert!(
                    records[..at].iter().any(|held| {
                        matches!(held.phase, McpAppAuditPhase::ContextHeld { .. })
                            && held.call_id == record.call_id
                            && held.request_id == record.request_id
                            && held.app == record.app
                            && held.ask == record.ask
                    }),
                    "a drop of no update on record: {record:?}"
                );
                Some((cause, record.initiator.clone()))
            }
            _ => None,
        })
        .collect()
}

fn sending(
    fixture: &Fixture,
    instance: &str,
    request: &str,
    text: &str,
) -> tokio::task::JoinHandle<Result<String, ConversationError>> {
    let service = fixture.service.clone();
    let id = fixture.id.clone();
    let caller = fixture.caller(request);
    let message = McpAppMessage {
        app: fixture.app(instance),
        server: SERVER.into(),
        text: text.into(),
    };
    tokio::spawn(async move { service.send_app_message(id, caller, message).await })
}

fn updating(
    fixture: &Fixture,
    instance: &str,
    text: Option<&str>,
) -> tokio::task::JoinHandle<Result<(), ConversationError>> {
    let service = fixture.service.clone();
    let id = fixture.id.clone();
    let update = McpAppContextUpdate {
        app: fixture.app(instance),
        server: SERVER.into(),
        text: text.map(str::to_owned),
        structured_content_json: None,
    };
    tokio::spawn(async move {
        service
            .update_app_model_context(id, caller("app-context"), update)
            .await
    })
}

fn person_sending(
    fixture: &Fixture,
    execution: &str,
) -> tokio::task::JoinHandle<Result<SubmissionReceipt, ConversationError>> {
    let service = fixture.service.clone();
    let id = fixture.id.clone();
    let caller = fixture.caller(execution);
    let execution = execution.to_owned();
    tokio::spawn(async move {
        service
            .submit(
                id,
                caller,
                execution,
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: "and now?".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await
    })
}

async fn settled(fixture: &Fixture, execution: &str) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let view = fixture
                .service
                .read(fixture.id.clone(), caller("read"))
                .await;
            if view.is_ok_and(|view| {
                view.messages.iter().any(|message| {
                    message.execution_id == execution
                        && !matches!(
                            message.status,
                            ConversationMessageStatus::Queued | ConversationMessageStatus::Running
                        )
                })
            }) {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

async fn running(fixture: &Fixture, execution: &str) -> oneshot::Sender<()> {
    let (finish, gate) = oneshot::channel();
    *fixture.provider.execution_gate.lock().unwrap() = Some(gate);
    fixture.person_sends(execution, "think about it").await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while !fixture
            .provider
            .executions
            .lock()
            .unwrap()
            .contains(&execution.to_owned())
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    finish
}

#[tokio::test]
async fn m1_c1_messages_and_contexts_take_one_of_the_gateways_app_call_slots() {
    let fixture = Fixture::new().await;
    let all = u32::try_from(MAX_APP_CALLS).unwrap();
    let taken = fixture
        .service
        .inner
        .tools
        .app_calls
        .clone()
        .acquire_many_owned(all)
        .await
        .unwrap();
    assert!(matches!(
        fixture.send_message(INSTANCE, "hello").await,
        Err(ConversationError::Unavailable)
    ));
    assert!(matches!(
        fixture.update_context(INSTANCE, Some("x"), None).await,
        Err(ConversationError::Unavailable)
    ));
    assert!(fixture.audit.phases().is_empty());
    assert!(fixture.app_reviews().await.is_empty());
    assert!(fixture.held_now().is_empty());
    drop(taken);
    fixture
        .update_context(INSTANCE, Some("x"), None)
        .await
        .unwrap();
    assert_eq!(fixture.held_now(), ["x"]);
}

#[tokio::test]
async fn m2_a_message_from_no_app_or_for_another_server_is_refused_on_record() {
    let fixture = Fixture::new().await;
    let mut unknown = fixture.app(INSTANCE);
    unknown.tool_id = "not-a-tool-call".into();
    let result = fixture
        .service
        .send_app_message(
            fixture.id.clone(),
            caller("app-message"),
            McpAppMessage {
                app: unknown,
                server: SERVER.into(),
                text: "hello".into(),
            },
        )
        .await;
    assert_eq!(refused(result), McpAppError::AppUnknown);
    let result = fixture
        .service
        .send_app_message(
            fixture.id.clone(),
            caller("app-message"),
            McpAppMessage {
                app: fixture.app(INSTANCE),
                server: "files".into(),
                text: "hello".into(),
            },
        )
        .await;
    assert_eq!(refused(result), McpAppError::ServerMismatch);
    assert_eq!(
        fixture.audit.phases(),
        [
            McpAppAuditPhase::Refused(SessionErrorCode::McpAppUnknown),
            McpAppAuditPhase::Refused(SessionErrorCode::McpServerMismatch),
        ]
    );
    assert!(fixture.app_reviews().await.is_empty());
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn m3_m4_a_blank_message_or_one_past_the_input_bound_is_refused() {
    let fixture = Fixture::new().await;
    assert!(matches!(
        fixture.send_message(INSTANCE, " \n\t").await,
        Err(ConversationError::InvalidInput)
    ));
    let bound = ConversationLimits::default().max_input_bytes;
    let over = format!("{}é", "x".repeat(bound - 1));
    assert_eq!(
        refused(fixture.send_message(INSTANCE, &over).await),
        McpAppError::RequestTooLarge
    );
    assert_eq!(
        fixture.audit.phases(),
        [
            McpAppAuditPhase::Refused(SessionErrorCode::InvalidRequest),
            McpAppAuditPhase::Refused(SessionErrorCode::McpRequestTooLarge),
        ]
    );
    assert!(fixture.app_reviews().await.is_empty());
    assert_eq!(
        refused(fixture.send_message(INSTANCE, &"x".repeat(bound)).await),
        McpAppError::RequestTooLarge,
        "no review holds it"
    );
    assert!(fixture.app_reviews().await.is_empty());
    let execution = fixture.sent(INSTANCE, &"x".repeat(15_000)).await.unwrap();
    assert_eq!(fixture.given(&execution).await.text_str().len(), 15_000);
}

#[tokio::test]
async fn m5_a_released_mount_sends_nothing_and_asks_nobody() {
    let fixture = Fixture::new().await;
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    assert_eq!(
        refused(fixture.send_message(INSTANCE, "hello").await),
        McpAppError::Cancelled
    );
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].phase,
        McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled)
    );
    assert_eq!(records[0].initiator, McpAppInitiator::System);
    assert!(fixture.app_reviews().await.is_empty());
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn m6_m17_the_same_request_again_is_the_same_turn_and_nobody_is_asked_again() {
    let fixture = Fixture::new().await;
    let first = fixture
        .sent_as(INSTANCE, "request-1", "hello")
        .await
        .unwrap();
    fixture.idle().await;
    let from = fixture.audit.phases().len();
    let again = tokio::time::timeout(
        Duration::from_secs(5),
        sending(&fixture, INSTANCE, "request-1", "hello"),
    )
    .await
    .expect("a retry of a turn the agent has asked the person again")
    .unwrap()
    .unwrap();
    assert_eq!(again, first);
    assert_eq!(
        fixture.audit.phases()[from..],
        [
            McpAppAuditPhase::Admitted,
            McpAppAuditPhase::MessageSent {
                execution_id: first.clone(),
                code: None,
            },
        ]
    );
    assert!(fixture.app_reviews().await.is_empty());
    let turns = fixture
        .provider
        .executions
        .lock()
        .unwrap()
        .iter()
        .filter(|id| **id == first)
        .count();
    assert_eq!(turns, 1);
    let from = fixture.audit.phases().len();
    let conflicting = sending(&fixture, INSTANCE, "request-1", "goodbye")
        .await
        .unwrap();
    assert!(
        matches!(conflicting, Err(ConversationError::IdTaken)),
        "{conflicting:?}"
    );
    assert_eq!(
        fixture.audit.phases()[from..],
        [
            McpAppAuditPhase::Admitted,
            McpAppAuditPhase::MessageNotSent {
                execution_id: first.clone(),
                code: SessionErrorCode::RequestReused,
            },
        ]
    );
    let other = fixture
        .sent_as(OTHER_INSTANCE, "request-1", "hello")
        .await
        .unwrap();
    assert_ne!(other, first);
}

#[tokio::test]
async fn m17_a_retry_of_a_sent_message_after_a_reopening_is_not_asked_again() {
    let fixture = Fixture::new().await;
    let first = fixture
        .sent_as(INSTANCE, "request-1", "hello")
        .await
        .unwrap();
    fixture.idle().await;
    fixture
        .service
        .close(fixture.id.clone(), caller("close"))
        .await
        .unwrap();
    let again = tokio::time::timeout(
        Duration::from_secs(5),
        sending(&fixture, INSTANCE, "request-1", "hello"),
    )
    .await
    .expect("a retry after a reopening asked the person again")
    .unwrap()
    .unwrap();
    assert_eq!(again, first);
    assert!(fixture.app_reviews().await.is_empty());
}

#[tokio::test]
async fn m6b_the_same_request_while_it_is_in_flight_is_refused() {
    let fixture = Fixture::new().await;
    let (first, review) = fixture.asked(INSTANCE, "request-1", "hello").await;
    let from = fixture.audit.phases().len();
    let second = sending(&fixture, INSTANCE, "request-1", "hello")
        .await
        .unwrap();
    assert!(
        matches!(second, Err(ConversationError::Unavailable)),
        "{second:?}"
    );
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), from + 1);
    assert_eq!(
        records[from].phase,
        McpAppAuditPhase::Refused(SessionErrorCode::Busy)
    );
    assert_eq!(records[from].initiator, McpAppInitiator::System);
    assert_eq!(fixture.app_reviews().await.len(), 1);
    fixture.answer(&review, ALLOW).await;
    let sent = first.await.unwrap().unwrap();
    fixture.idle().await;
    let again = tokio::time::timeout(
        Duration::from_secs(5),
        sending(&fixture, INSTANCE, "request-1", "hello"),
    )
    .await
    .expect("a retry once the first settled asked the person again")
    .unwrap()
    .unwrap();
    assert_eq!(again, sent);
}

#[tokio::test]
async fn m6b_a_request_whose_caller_went_is_free_to_be_sent_again() {
    let fixture = Fixture::new().await;
    let (first, review) = fixture.asked(INSTANCE, "request-1", "hello").await;
    first.abort();
    let _ = first.await;
    on_record(
        &fixture,
        0,
        &McpAppAuditPhase::Withdrawn {
            permission_id: review.permission_id.clone(),
            cause: McpAppWithdrawal::RequestCancelled,
        },
    )
    .await;
    assert!(
        fixture
            .service
            .app_calls_finished(Duration::from_secs(5))
            .await
    );
    let (again, review) = tokio::time::timeout(
        Duration::from_secs(5),
        fixture.asked(INSTANCE, "request-1", "hello"),
    )
    .await
    .expect("the request was still in flight after its caller went");
    fixture.answer(&review, ALLOW).await;
    again.await.unwrap().unwrap();
}

#[tokio::test]
async fn m7_m8_m12_a_message_asks_and_allowed_lands_as_the_persons_turn_written_by_the_app() {
    let fixture = Fixture::new().await;
    let (task, review) = fixture
        .held_message(INSTANCE, "Plot May next to April")
        .await;
    assert_eq!(
        review.origin,
        ConversationPermissionOrigin::App {
            server: SERVER.into(),
            tool: UI_TOOL.into(),
        }
    );
    assert_eq!(
        review.title,
        format!("The {UI_TOOL} app on {SERVER} asks to send a message as you")
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&review.arguments_json).unwrap(),
        serde_json::json!({"text": "Plot May next to April"})
    );
    assert_eq!(review.execution_id, fixture.execution_id);
    assert_eq!(review.tool_id, fixture.tool_id);
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);

    fixture.answer(&review, ALLOW).await;
    let execution = task.await.unwrap().unwrap();

    let given = fixture.given(&execution).await;
    assert_eq!(given.text_str(), "Plot May next to April");
    let MessageSender::App(app) = given.sender() else {
        panic!("written by the app: {given:?}");
    };
    assert_eq!(app.execution_id().as_str(), fixture.execution_id);
    assert_eq!(app.tool_id().as_str(), fixture.tool_id);
    assert_eq!((app.tool().server(), app.tool().tool()), (SERVER, UI_TOOL));

    fixture.idle().await;
    let view = fixture
        .service
        .read(fixture.id.clone(), caller("read"))
        .await
        .unwrap();
    let message = view
        .messages
        .iter()
        .find(|message| message.execution_id == execution)
        .unwrap();
    assert_eq!(message.user_text, "Plot May next to April");
    assert_eq!(message.app, Some(written_by(&fixture)));
    assert_eq!(view.messages[0].app, None);

    let records = fixture.audit.records.lock().unwrap().clone();
    let steps: Vec<_> = records
        .iter()
        .map(|record| (record.phase.clone(), record.initiator.clone()))
        .collect();
    assert_eq!(
        steps,
        [
            (
                McpAppAuditPhase::ApprovalRequested {
                    permission_id: review.permission_id.clone()
                },
                the_app()
            ),
            (
                McpAppAuditPhase::Approved {
                    permission_id: review.permission_id.clone(),
                },
                person_by("answer")
            ),
            (
                McpAppAuditPhase::MessageSent {
                    execution_id: execution.clone(),
                    code: None,
                },
                the_app()
            ),
        ]
    );
    assert!(records.iter().all(|record| record.ask
        == McpAppAsk::SendMessage {
            server: SERVER.into()
        }
        && record.call_id == records[0].call_id));
}

#[tokio::test]
async fn m7_every_message_asks_and_allowing_one_allows_no_other() {
    let fixture = Fixture::new().await;
    fixture.sent(INSTANCE, "first").await.unwrap();
    fixture.idle().await;
    let (task, review) = fixture.held_message(INSTANCE, "second").await;
    assert_eq!(fixture.app_reviews().await.len(), 1);
    fixture.answer(&review, ALLOW).await;
    task.await.unwrap().unwrap();
    fixture.idle().await;
    let (one, first) = fixture.held_message(INSTANCE, "one").await;
    let (two, second) = fixture.held_message(INSTANCE, "two").await;
    fixture.answer(&first, ALLOW).await;
    one.await.unwrap().unwrap();
    let open = fixture.app_reviews().await;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].permission_id, second.permission_id);
    assert!(!two.is_finished());
    fixture.answer(&second, DENY).await;
    assert_eq!(refused(two.await.unwrap()), McpAppError::ApprovalDenied);
}

#[tokio::test]
async fn m7_always_allowing_an_app_sends_its_later_messages_unasked() {
    use crate::application::TrustedApps;
    let fixture = Fixture::new().await;
    let (task, review) = fixture.held_message(INSTANCE, "first").await;
    assert_eq!(
        review
            .options
            .iter()
            .map(|option| (option.id.as_str(), option.remembers))
            .collect::<Vec<_>>(),
        [(ALLOW, false), (ALLOW_APP, true), (DENY, false)]
    );
    fixture.answer(&review, ALLOW_APP).await;
    task.await.unwrap().unwrap();
    assert!(fixture.trusted.trusts(SERVER));
    let phases = fixture.audit.phases();
    let approved = phases
        .iter()
        .position(|phase| matches!(phase, McpAppAuditPhase::Approved { .. }))
        .unwrap();
    assert!(matches!(
        &phases[approved + 1],
        McpAppAuditPhase::AppTrusted { permission_id, kept: true }
            if *permission_id == review.permission_id
    ));
    fixture.idle().await;
    fixture
        .send_message(OTHER_INSTANCE, "second")
        .await
        .unwrap();
    assert!(fixture.app_reviews().await.is_empty());
    fixture.idle().await;
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn m7c_an_app_untrusted_from_settings_is_asked_about_again() {
    let settings = Arc::new(crate::conversation_test_support::RecordingSettingsAudit::default());
    let fixture = fixture_with_wiring(|wiring| {
        wiring.settings_audit = Some(settings.clone());
    })
    .await;
    let (task, review) = fixture.held_message(INSTANCE, "first").await;
    fixture.answer(&review, ALLOW_APP).await;
    task.await.unwrap().unwrap();
    fixture.idle().await;
    assert_eq!(
        fixture.service.trusted_apps(),
        Some(vec![SERVER.to_owned()])
    );
    let person = fixture.caller("revoke");
    settings
        .failing
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        fixture.service.untrust_app(&person, SERVER).await,
        Err(ConversationError::Audit)
    ));
    assert_eq!(
        fixture.service.trusted_apps(),
        Some(vec![SERVER.to_owned()])
    );
    settings
        .failing
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        fixture.service.untrust_app(&person, SERVER).await,
        Ok(true)
    ));
    assert!(matches!(
        fixture.service.untrust_app(&person, SERVER).await,
        Ok(false)
    ));
    assert_eq!(fixture.service.trusted_apps(), Some(Vec::new()));
    {
        use crate::application::SettingsOutcome;
        let applied = |changed| SettingsOutcome::Applied {
            changed,
            coordinator: None,
        };
        assert_eq!(
            settings.outcomes(),
            [
                SettingsOutcome::Requested,
                applied(true),
                SettingsOutcome::Requested,
                applied(false),
            ]
        );
        let records = settings.records.lock().unwrap();
        assert!(records.iter().all(|record| record.caller == person
            && record.change
                == crate::application::SettingsChange::AppUntrust {
                    server: SERVER.to_owned()
                }));
    }
    let (task, again) = fixture.held_message(OTHER_INSTANCE, "second").await;
    assert!(again.options.iter().any(|option| option.id == ALLOW_APP));
    fixture.answer(&again, DENY).await;
    assert_eq!(refused(task.await.unwrap()), McpAppError::ApprovalDenied);
}

#[tokio::test]
async fn m7b_a_message_whose_review_does_not_fit_is_refused_and_no_review_is_opened() {
    let fixture = Fixture::new().await;
    let quotes = "\"".repeat(4100);
    for _ in 0..2 {
        assert_eq!(
            refused(fixture.send_message(INSTANCE, &quotes).await),
            McpAppError::RequestTooLarge
        );
    }
    assert!(fixture.app_reviews().await.is_empty());
    assert_eq!(
        fixture.audit.phases(),
        [
            McpAppAuditPhase::Refused(SessionErrorCode::McpRequestTooLarge),
            McpAppAuditPhase::Refused(SessionErrorCode::McpRequestTooLarge),
        ]
    );
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn m7c_with_the_reviews_full_a_message_is_withdrawn_and_unavailable() {
    let fixture = Fixture::new().await;
    let mut waiting = Vec::new();
    for n in 0..MAX_OPEN_APP_REVIEWS {
        waiting.push(fixture.held_message(INSTANCE, &format!("m{n}")).await.0);
    }
    let from = fixture.audit.phases().len();
    assert!(matches!(
        fixture.send_message(INSTANCE, "one too many").await,
        Err(ConversationError::Unavailable)
    ));
    let records = fixture.audit.records.lock().unwrap()[from..].to_vec();
    assert_eq!(records.len(), 2);
    let McpAppAuditPhase::ApprovalRequested { permission_id } = &records[0].phase else {
        panic!("{records:?}");
    };
    assert_eq!(
        records[1].phase,
        McpAppAuditPhase::Withdrawn {
            permission_id: permission_id.clone(),
            cause: McpAppWithdrawal::RequestCancelled,
        }
    );
    assert_eq!(records[1].initiator, McpAppInitiator::System);
    assert_eq!(fixture.app_reviews().await.len(), MAX_OPEN_APP_REVIEWS);
    for task in waiting {
        task.abort();
    }
}

#[tokio::test]
async fn m9_a_denied_message_is_not_sent_and_the_next_asks_again() {
    let fixture = Fixture::new().await;
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    fixture.answer(&review, DENY).await;
    assert_eq!(refused(task.await.unwrap()), McpAppError::ApprovalDenied);
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Denied {
            permission_id: review.permission_id.clone()
        }
    );
    assert_eq!(last.initiator, person_by("answer"));
    let (task, again) = fixture.held_message(INSTANCE, "hello?").await;
    assert_ne!(again.permission_id, review.permission_id);
    task.abort();
}

#[tokio::test]
async fn m9_a_message_nobody_answers_expires_and_is_not_sent() {
    let fixture = Fixture::new().await;
    let (task, _review) = fixture.held_message(INSTANCE, "hello").await;
    tokio::time::pause();
    tokio::time::advance(APP_REVIEW_DEADLINE + Duration::from_secs(1)).await;
    tokio::time::resume();
    assert_eq!(refused(task.await.unwrap()), McpAppError::ApprovalExpired);
    let records = fixture.audit.records.lock().unwrap().clone();
    assert!(matches!(
        records.last().unwrap().phase,
        McpAppAuditPhase::Expired { .. }
    ));
    assert_eq!(records.last().unwrap().initiator, McpAppInitiator::System);
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn m9_a_message_whose_caller_went_is_withdrawn_on_record() {
    let fixture = Fixture::new().await;
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    task.abort();
    let _ = task.await;
    on_record(
        &fixture,
        0,
        &McpAppAuditPhase::Withdrawn {
            permission_id: review.permission_id.clone(),
            cause: McpAppWithdrawal::RequestCancelled,
        },
    )
    .await;
    assert!(fixture.app_reviews().await.is_empty());
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn m9_a_message_waiting_on_its_review_is_withdrawn_by_the_mounts_release() {
    let fixture = Fixture::new().await;
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    assert_eq!(refused(task.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Withdrawn {
            permission_id: review.permission_id,
            cause: McpAppWithdrawal::AppTornDown,
        }
    );
    assert_eq!(last.initiator, person_by("release"));
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn m9_a_message_waiting_on_its_review_is_withdrawn_by_a_close() {
    let fixture = Fixture::new().await;
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    fixture
        .service
        .close(fixture.id.clone(), caller("close"))
        .await
        .unwrap();
    assert_eq!(refused(task.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Withdrawn {
            permission_id: review.permission_id,
            cause: McpAppWithdrawal::ConversationEnded,
        }
    );
    assert_eq!(last.initiator, person_by("close"));
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn m10_a_release_after_the_person_allowed_it_and_before_it_is_sent_stops_it() {
    let fixture = Fixture::new().await;
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    *fixture.audit.slow.lock().unwrap() = Some(Duration::from_millis(300));
    fixture.answer(&review, ALLOW).await;
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    assert_eq!(refused(task.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled)
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
    assert_eq!(fixture.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn m10_a_close_that_took_the_lock_first_refuses_an_allowed_message_and_opens_nothing() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (message, review) = fixture.held_message(INSTANCE, "across a close").await;
    let held = fixture
        .service
        .inner
        .records
        .mode_changes()
        .lock(&fixture.id)
        .await;
    let closing = {
        let service = fixture.service.clone();
        let id = fixture.id.clone();
        tokio::spawn(async move { service.close(id, caller("close")).await })
    };
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let from = fixture.audit.phases().len();
    fixture.answer(&review, ALLOW).await;
    approved_on_record(&fixture, from).await;
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let opened = fixture.provider.open_calls.load(Ordering::SeqCst);
    drop(held);
    closing.await.unwrap().unwrap();
    assert_eq!(refused(message.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled)
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
    assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), opened);
}

#[tokio::test]
async fn m10_a_release_while_the_message_waits_for_the_lock_stops_it() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(OTHER_INSTANCE, Some("theirs"), None)
        .await
        .unwrap();
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (message, review) = fixture.held_message(INSTANCE, "after its release").await;
    let held = fixture
        .service
        .inner
        .records
        .mode_changes()
        .lock(&fixture.id)
        .await;
    let from = fixture.audit.phases().len();
    fixture.answer(&review, ALLOW).await;
    approved_on_record(&fixture, from).await;
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    drop(held);
    assert_eq!(refused(message.await.unwrap()), McpAppError::Cancelled);
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
    assert_eq!(fixture.held_now(), ["theirs"]);
    assert!(drops(&fixture).await.is_empty());
}

#[tokio::test]
async fn m10_a_release_before_the_submission_lock_refuses_the_message() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (message, review) = fixture.held_message(INSTANCE, "after its release").await;
    let began = Arc::new(Notify::new());
    let (open, gate) = oneshot::channel();
    *fixture.repository.verification_gate.lock().unwrap() = Some((began.clone(), gate));
    fixture.answer(&review, ALLOW).await;
    began.notified().await;
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    let _ = open.send(());
    assert_eq!(refused(message.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled)
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
}

async fn lock_reaches(fixture: &Fixture, count: usize) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while fixture
            .service
            .inner
            .records
            .mode_changes()
            .holders_and_waiters(&fixture.id)
            < count
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the submission lock reaches its holders and waiters");
}

async fn queued_holder(fixture: &Fixture, waiting: usize) -> oneshot::Sender<()> {
    let (release, gate) = oneshot::channel::<()>();
    let service = fixture.service.clone();
    let id = fixture.id.clone();
    tokio::spawn(async move {
        let _held = service.inner.records.mode_changes().lock(&id).await;
        let _ = gate.await;
    });
    lock_reaches(fixture, waiting + 1).await;
    release
}

#[tokio::test]
async fn m13b_a_desktop_stop_past_the_messages_check_waits_for_it_and_the_message_settles() {
    let fixture = Fixture::new().await;
    let (message, review) = fixture.held_message(INSTANCE, "before the stop").await;
    let held = fixture
        .service
        .inner
        .records
        .mode_changes()
        .lock(&fixture.id)
        .await;
    let from = fixture.audit.phases().len();
    fixture.answer(&review, ALLOW).await;
    approved_on_record(&fixture, from).await;
    let began = Arc::new(Notify::new());
    let (open, gate) = oneshot::channel();
    *fixture.repository.pending_gate.lock().unwrap() = Some((began.clone(), gate));
    drop(held);
    began.notified().await;
    let stopping = {
        let service = fixture.service.clone();
        tokio::spawn(async move { service.stop_active_agents().await })
    };
    lock_reaches(&fixture, 2).await;
    let opened = fixture.provider.open_calls.load(Ordering::SeqCst);
    let _ = open.send(());
    let execution = message.await.unwrap().expect("the message is sent");
    stopping.await.unwrap().unwrap();
    assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), opened);
    settled(&fixture, &execution).await;
}

#[tokio::test]
async fn m10_a_message_after_a_desktop_stops_mark_is_refused_and_opens_nothing() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (message, review) = fixture.held_message(INSTANCE, "after the mark").await;
    let held = fixture
        .service
        .inner
        .records
        .mode_changes()
        .lock(&fixture.id)
        .await;
    let (release_close, close_gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(close_gate);
    let stopping = {
        let service = fixture.service.clone();
        tokio::spawn(async move { service.stop_active_agents().await })
    };
    lock_reaches(&fixture, 2).await;
    let from = fixture.audit.phases().len();
    fixture.answer(&review, ALLOW).await;
    approved_on_record(&fixture, from).await;
    lock_reaches(&fixture, 3).await;
    let opened = fixture.provider.open_calls.load(Ordering::SeqCst);
    drop(held);
    assert_eq!(refused(message.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled)
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
    assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), opened);
    let _ = release_close.send(());
    stopping.await.unwrap().unwrap();
}

#[tokio::test]
async fn m10_a_message_admitted_in_one_opening_is_not_sent_into_another() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (message, review) = fixture.held_message(INSTANCE, "into the old opening").await;
    let held = fixture
        .service
        .inner
        .records
        .mode_changes()
        .lock(&fixture.id)
        .await;
    let stopping = {
        let service = fixture.service.clone();
        tokio::spawn(async move { service.stop_active_agents().await })
    };
    lock_reaches(&fixture, 2).await;
    let between = queued_holder(&fixture, 2).await;
    let from = fixture.audit.phases().len();
    fixture.answer(&review, ALLOW).await;
    approved_on_record(&fixture, from).await;
    lock_reaches(&fixture, 4).await;
    drop(held);
    stopping.await.unwrap().unwrap();
    fixture
        .update_context(OTHER_INSTANCE, Some("opens it again"), None)
        .await
        .unwrap();
    drop(between);
    assert_eq!(refused(message.await.unwrap()), McpAppError::Cancelled);
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
}

#[tokio::test]
async fn m10_a_gateway_stop_after_the_person_allowed_it_sends_nothing_and_is_not_unresolved() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (message, review) = fixture.held_message(INSTANCE, "hello").await;
    let hold = Hold::default();
    *fixture.audit.hold.lock().unwrap() = Some(hold.clone());
    fixture.answer(&review, ALLOW).await;
    hold.waiting.notified().await;
    let stopping = {
        let service = fixture.service.clone();
        tokio::spawn(async move { service.shutdown().await })
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        while fixture.service.inner.retirement.get().is_none() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    hold.go.add_permits(1);
    assert_eq!(refused(message.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled)
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
    assert!(!records
        .iter()
        .any(|record| matches!(record.phase, McpAppAuditPhase::MessageUnresolved { .. })));
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
    let _ = stopping.await.unwrap();
}

#[tokio::test]
async fn m10_a_delete_that_took_the_lock_first_refuses_an_allowed_message() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (message, review) = fixture.held_message(INSTANCE, "across a delete").await;
    let held = fixture
        .service
        .inner
        .records
        .mode_changes()
        .lock(&fixture.id)
        .await;
    let deleting = {
        let service = fixture.service.clone();
        let id = fixture.id.clone();
        tokio::spawn(async move { service.delete(id, caller("delete")).await })
    };
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let from = fixture.audit.phases().len();
    fixture.answer(&review, ALLOW).await;
    approved_on_record(&fixture, from).await;
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    drop(held);
    let deleted = deleting.await.unwrap();
    assert!(
        matches!(
            deleted,
            Ok(_) | Err(ConversationError::DeletionIncomplete(_))
        ),
        "{deleted:?}"
    );
    assert_eq!(refused(message.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records
        .iter()
        .rev()
        .find(|record| {
            record.ask
                == McpAppAsk::SendMessage {
                    server: SERVER.into(),
                }
        })
        .unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled)
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
}

#[tokio::test]
async fn m11_an_apps_message_is_refused_while_the_persons_admitted_input_has_not_reached_the_agent()
{
    let fixture = Fixture::new().await;
    let began = Arc::new(Notify::new());
    let (go, gate) = oneshot::channel();
    *fixture.provider.prepare_gate.lock().unwrap() = Some((began.clone(), gate));
    fixture.person_sends("waiting", "after you").await;
    began.notified().await;
    let view = fixture
        .service
        .read(fixture.id.clone(), caller("read"))
        .await
        .unwrap();
    assert!(
        view.messages
            .iter()
            .any(|message| message.execution_id == "waiting"
                && message.user_text == "after you"
                && message.app.is_none()
                && message.status == ConversationMessageStatus::Running),
        "{:?}",
        view.messages
    );
    assert!(!fixture
        .provider
        .executions
        .lock()
        .unwrap()
        .contains(&"waiting".to_owned()));
    let from = fixture.audit.phases().len();
    let result = fixture.sent(INSTANCE, "me too").await;
    assert!(
        matches!(result, Err(ConversationError::TurnRunning)),
        "{result:?}"
    );
    assert_eq!(
        fixture.audit.phases().last(),
        Some(&McpAppAuditPhase::Refused(SessionErrorCode::TurnRunning))
    );
    assert!(fixture.audit.phases().len() > from);
    let _ = go.send(());
    fixture.idle().await;
    let execution = fixture.sent(INSTANCE, "me too").await.unwrap();
    assert_eq!(fixture.given(&execution).await.text_str(), "me too");
}

#[tokio::test]
async fn m11_an_apps_message_waits_for_nobody_it_is_refused_while_a_turn_runs() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("kept"), None)
        .await
        .unwrap();
    let finish = running(&fixture, "running").await;
    assert_eq!(
        fixture.contexts_given("running").await,
        [Some("kept".to_owned())]
    );
    fixture
        .update_context(INSTANCE, Some("newer"), None)
        .await
        .unwrap();
    let from = fixture.audit.phases().len();
    let result = fixture.sent(INSTANCE, "me too").await;
    assert!(
        matches!(result, Err(ConversationError::TurnRunning)),
        "{result:?}"
    );
    let phases = fixture.audit.phases()[from..].to_vec();
    assert!(matches!(
        phases[..],
        [
            McpAppAuditPhase::ApprovalRequested { .. },
            McpAppAuditPhase::Approved { .. },
            McpAppAuditPhase::Refused(SessionErrorCode::TurnRunning),
        ]
    ));
    let view = fixture
        .service
        .read(fixture.id.clone(), caller("read"))
        .await
        .unwrap();
    assert!(view.pending.is_empty());
    assert_eq!(fixture.held_now(), ["newer"]);

    let _ = finish.send(());
    fixture.idle().await;
    let execution = fixture.sent(INSTANCE, "me too").await.unwrap();
    assert_eq!(fixture.given(&execution).await.text_str(), "me too");
    assert_eq!(
        fixture.contexts_given(&execution).await,
        [Some("newer".to_owned())]
    );
}

#[tokio::test]
async fn m13_a_message_the_conversation_refuses_is_on_record_as_not_sent() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    fixture
        .repository
        .verification_unreadable
        .store(true, Ordering::SeqCst);
    fixture.answer(&review, ALLOW).await;
    let result = task.await.unwrap();
    assert!(
        matches!(result, Err(ConversationError::Metadata)),
        "{result:?}"
    );
    let phases = fixture.audit.phases();
    assert!(
        matches!(
            phases.last().unwrap(),
            McpAppAuditPhase::MessageNotSent { .. }
        ),
        "{phases:?}"
    );
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
}

#[tokio::test]
async fn m14_c13_a_message_taken_without_its_evidence_is_sent_and_what_it_carried_is_lost() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("taken"), None)
        .await
        .unwrap();
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    fixture
        .execution_audit
        .failing
        .store(true, Ordering::SeqCst);
    fixture.answer(&review, ALLOW).await;
    let result = task.await.unwrap();
    assert!(
        matches!(result, Err(ConversationError::AdmissionEvidence { .. })),
        "{result:?}"
    );
    let phases = fixture.audit.phases();
    let Some(McpAppAuditPhase::MessageSent {
        execution_id,
        code: Some(SessionErrorCode::AuditUnavailable),
    }) = phases.last()
    else {
        panic!("{phases:?}");
    };
    let app_turn = execution_id.clone();
    assert!(fixture.held_now().is_empty());
    assert!(drops(&fixture).await.is_empty());
    fixture
        .execution_audit
        .failing
        .store(false, Ordering::SeqCst);
    fixture.person_sends("next", "and now?").await;
    assert!(fixture.contexts_given("next").await.is_empty());
    assert!(!fixture
        .provider
        .executions
        .lock()
        .unwrap()
        .contains(&app_turn));
}

#[tokio::test]
async fn m13_a_message_whose_submission_task_failed_before_the_agent_was_asked_is_not_sent() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("kept"), None)
        .await
        .unwrap();
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    fixture
        .repository
        .verification_panics
        .store(true, Ordering::SeqCst);
    fixture.answer(&review, ALLOW).await;
    let result = task.await.unwrap();
    fixture
        .repository
        .verification_panics
        .store(false, Ordering::SeqCst);
    assert!(
        matches!(result, Err(ConversationError::Unavailable)),
        "{result:?}"
    );
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert!(
        matches!(
            last.phase,
            McpAppAuditPhase::MessageNotSent {
                code: SessionErrorCode::Busy,
                ..
            }
        ),
        "{last:?}"
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
    assert_eq!(fixture.held_now(), ["kept"]);
    assert!(drops(&fixture).await.is_empty());
}

#[tokio::test]
async fn m10_a_stop_that_ended_the_messages_opening_before_the_enqueue_is_m10_by_the_system() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (message, review) = fixture
        .held_message(INSTANCE, "into a failed opening")
        .await;
    let held = fixture
        .service
        .inner
        .records
        .mode_changes()
        .lock(&fixture.id)
        .await;
    let stopping = {
        let service = fixture.service.clone();
        tokio::spawn(async move { service.stop_active_agents().await })
    };
    lock_reaches(&fixture, 2).await;
    let between = queued_holder(&fixture, 2).await;
    let from = fixture.audit.phases().len();
    fixture.answer(&review, ALLOW).await;
    approved_on_record(&fixture, from).await;
    lock_reaches(&fixture, 4).await;
    drop(held);
    stopping.await.unwrap().unwrap();
    fixture.storage_open_panics.store(true, Ordering::SeqCst);
    assert!(matches!(
        fixture
            .update_context(OTHER_INSTANCE, Some("opens it again"), None)
            .await,
        Err(ConversationError::Unavailable)
    ));
    fixture.storage_open_panics.store(false, Ordering::SeqCst);
    drop(between);
    assert_eq!(refused(message.await.unwrap()), McpAppError::Cancelled);
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert_eq!(
        last.phase,
        McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled)
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
    assert!(!records
        .iter()
        .any(|record| matches!(record.phase, McpAppAuditPhase::MessageNotSent { .. })));
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
}

struct Gated<F> {
    inner: std::pin::Pin<Box<F>>,
    gate: Arc<Gate>,
}
#[derive(Default)]
struct Gate {
    shut: std::sync::atomic::AtomicBool,
    woken_shut: Notify,
    waker: std::sync::Mutex<Option<std::task::Waker>>,
}
impl Gate {
    fn open(&self) {
        self.shut.store(false, Ordering::SeqCst);
        if let Some(waker) = self.waker.lock().unwrap().take() {
            waker.wake();
        }
    }
}
impl<F: std::future::Future> std::future::Future for Gated<F> {
    type Output = F::Output;
    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<F::Output> {
        if self.gate.shut.load(Ordering::SeqCst) {
            *self.gate.waker.lock().unwrap() = Some(cx.waker().clone());
            self.gate.woken_shut.notify_one();
            return std::task::Poll::Pending;
        }
        self.inner.as_mut().poll(cx)
    }
}

#[tokio::test]
async fn m10_a_release_after_a_turn_running_refusal_keeps_turn_running() {
    use super::super::super::{SubmitFailure, Writer};
    use nessa_agent_domain::agent_execution::{
        executions::ExecutionId, prompts::McpAppSource, tools::McpTool,
    };
    let fixture = Fixture::new().await;
    let finish = running(&fixture, "running").await;
    let epoch = {
        let slot = fixture
            .service
            .inner
            .conversations
            .lock()
            .await
            .get(&fixture.id)
            .cloned()
            .unwrap();
        slot.value.get().unwrap().as_ref().ok().unwrap().app_epoch
    };
    let writer = Writer::App {
        sender: McpAppSource::new(
            ExecutionId::new(&fixture.execution_id).unwrap(),
            ToolCallId::new(&fixture.tool_id).unwrap(),
            McpTool::new(SERVER, UI_TOOL).unwrap(),
        )
        .unwrap(),
        apps: fixture.service.apps_of(&fixture.id),
        epoch,
        mount: fixture.app(INSTANCE),
    };
    let held = fixture
        .service
        .inner
        .records
        .mode_changes()
        .lock(&fixture.id)
        .await;
    let gate = Arc::new(Gate::default());
    let message = tokio::spawn(Gated {
        inner: Box::pin({
            let service = fixture.service.clone();
            let id = fixture.id.clone();
            let caller = fixture.caller("refused-while-running");
            async move {
                service
                    .submit_as(
                        id,
                        caller,
                        "app-refused-while-running".into(),
                        SubmittedMessage {
                            uploads: Vec::new(),
                            text: "me too".into(),
                            ..SubmittedMessage::default()
                        },
                        SubmissionMode::Queue,
                        writer,
                    )
                    .await
            }
        }),
        gate: gate.clone(),
    });
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert!(!message.is_finished());
    gate.shut.store(true, Ordering::SeqCst);
    drop(held);
    tokio::time::timeout(Duration::from_secs(5), gate.woken_shut.notified())
        .await
        .expect("the submission answered");
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    gate.open();
    let result = message.await.unwrap();
    assert!(
        matches!(
            result,
            Err(SubmitFailure::NotAsked(ConversationError::TurnRunning))
        ),
        "{result:?}"
    );
    let _ = finish.send(());
}

#[tokio::test]
async fn m15_c11b_a_message_whose_enqueue_failed_once_the_agent_was_asked_is_unresolved() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("kept"), None)
        .await
        .unwrap();
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    fixture.storage_panics.store(true, Ordering::SeqCst);
    fixture.answer(&review, ALLOW).await;
    let result = task.await.unwrap();
    fixture.storage_panics.store(false, Ordering::SeqCst);
    assert!(
        matches!(result, Err(ConversationError::Unresolved)),
        "{result:?}"
    );
    let phases = fixture.audit.phases();
    assert!(
        matches!(
            phases.last().unwrap(),
            McpAppAuditPhase::MessageUnresolved {
                code: SessionErrorCode::SubmissionUnresolved,
                ..
            }
        ),
        "{phases:?}"
    );
    let last = fixture
        .audit
        .records
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last.initiator, the_app());
    assert!(fixture.held_now().is_empty());
    assert!(drops(&fixture).await.is_empty());
}

#[tokio::test]
async fn m15_a_message_whose_submission_task_failed_once_the_agent_was_asked_is_unresolved() {
    let fixture = Fixture::new().await;
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    fixture
        .summaries
        .record_panics
        .store(true, Ordering::SeqCst);
    fixture.answer(&review, ALLOW).await;
    let result = task.await.unwrap();
    fixture
        .summaries
        .record_panics
        .store(false, Ordering::SeqCst);
    assert!(
        matches!(result, Err(ConversationError::Unavailable)),
        "{result:?}"
    );
    let records = fixture.audit.records.lock().unwrap().clone();
    let last = records.last().unwrap();
    assert!(
        matches!(
            last.phase,
            McpAppAuditPhase::MessageUnresolved {
                code: SessionErrorCode::Busy,
                ..
            }
        ),
        "{last:?}"
    );
    assert_eq!(last.initiator, McpAppInitiator::System);
}

#[tokio::test]
async fn m16_a_message_whose_step_cannot_be_recorded_is_not_sent_or_shown() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    fixture.audit.failing.store(true, Ordering::SeqCst);
    assert!(matches!(
        fixture.send_message(INSTANCE, "hello").await,
        Err(ConversationError::Audit)
    ));
    assert!(fixture.app_reviews().await.is_empty());
    fixture.audit.failing.store(false, Ordering::SeqCst);
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    let taken = fixture.audit.records.lock().unwrap().len();
    *fixture.audit.failing_after.lock().unwrap() = Some(taken);
    fixture.answer(&review, ALLOW).await;
    assert!(matches!(task.await.unwrap(), Err(ConversationError::Audit)));
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        executions
    );
}

#[tokio::test]
async fn m16b_a_message_whose_sending_cannot_be_recorded_is_the_agents_and_its_turn_withheld() {
    let fixture = Fixture::new().await;
    let executions = fixture.provider.executions.lock().unwrap().len();
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    let taken = fixture.audit.records.lock().unwrap().len();
    *fixture.audit.failing_after.lock().unwrap() = Some(taken + 1);
    fixture.answer(&review, ALLOW).await;
    assert!(matches!(task.await.unwrap(), Err(ConversationError::Audit)));
    assert!(matches!(
        fixture.audit.phases().last(),
        Some(McpAppAuditPhase::Approved { .. })
    ));
    tokio::time::timeout(Duration::from_secs(5), async {
        while fixture.provider.executions.lock().unwrap().len() == executions {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn m18_a_release_past_the_locks_check_finds_the_message_sent() {
    let fixture = Fixture::new().await;
    let (task, review) = fixture.held_message(INSTANCE, "hello").await;
    let (began, go) = fixture.hold_admission();
    fixture.answer(&review, ALLOW).await;
    began.notified().await;
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    let _ = go.send(());
    let execution = task.await.unwrap().unwrap();
    assert_eq!(fixture.given(&execution).await.text_str(), "hello");
    assert_eq!(
        fixture.audit.phases().last(),
        Some(&McpAppAuditPhase::MessageSent {
            execution_id: execution,
            code: None,
        })
    );
}

#[tokio::test]
async fn an_apps_message_keeps_its_author_across_a_close_and_a_reopening() {
    let fixture = Fixture::new().await;
    let execution = fixture.sent(INSTANCE, "first").await.unwrap();
    fixture.idle().await;
    fixture
        .service
        .close(fixture.id.clone(), caller("close"))
        .await
        .unwrap();
    let view = fixture
        .service
        .read(fixture.id.clone(), caller("read"))
        .await
        .unwrap();
    let message = view
        .messages
        .iter()
        .find(|message| message.execution_id == execution)
        .unwrap();
    assert_eq!(message.app, Some(written_by(&fixture)));
}

#[tokio::test]
async fn a_person_resending_an_apps_turn_as_theirs_is_a_conflict() {
    let fixture = Fixture::new().await;
    let execution = fixture.sent(INSTANCE, "first").await.unwrap();
    fixture.idle().await;
    let resent = fixture
        .service
        .submit(
            fixture.id.clone(),
            fixture.caller(&execution),
            execution.clone(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "first".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await;
    assert!(
        matches!(resent, Err(ConversationError::IdTaken)),
        "{resent:?}"
    );
}

#[tokio::test]
async fn c2_a_context_from_no_app_another_server_or_a_released_mount_is_refused() {
    let fixture = Fixture::new().await;
    let mut unknown = fixture.app(INSTANCE);
    unknown.tool_id = "not-a-tool-call".into();
    for (app, server) in [(unknown, SERVER), (fixture.app(INSTANCE), "files")] {
        let _ = fixture
            .service
            .update_app_model_context(
                fixture.id.clone(),
                caller("app-context"),
                McpAppContextUpdate {
                    app,
                    server: server.into(),
                    text: Some("x".into()),
                    structured_content_json: None,
                },
            )
            .await;
    }
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    assert_eq!(
        refused(fixture.update_context(INSTANCE, Some("x"), None).await),
        McpAppError::Cancelled
    );
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(
        records
            .iter()
            .map(|record| record.phase.clone())
            .collect::<Vec<_>>(),
        [
            McpAppAuditPhase::Refused(SessionErrorCode::McpAppUnknown),
            McpAppAuditPhase::Refused(SessionErrorCode::McpServerMismatch),
            McpAppAuditPhase::Refused(SessionErrorCode::McpCancelled),
        ]
    );
    assert_eq!(records[2].initiator, McpAppInitiator::System);
    assert!(fixture.held_now().is_empty());
}

#[tokio::test]
async fn c3_c4_a_context_past_its_bound_or_with_structure_that_is_no_object_is_refused() {
    let fixture = Fixture::new().await;
    let structured = r#"{"a":1}"#;
    let text = "é".repeat((AppModelContext::MAX_BYTES - structured.len()) / 2);
    let at_bound = format!(
        "{text}{}",
        "x".repeat(AppModelContext::MAX_BYTES - structured.len() - text.len())
    );
    assert_eq!(
        at_bound.len() + structured.len(),
        AppModelContext::MAX_BYTES
    );
    fixture
        .update_context(INSTANCE, Some(&at_bound), Some(structured))
        .await
        .unwrap();
    assert_eq!(
        refused(
            fixture
                .update_context(INSTANCE, Some(&format!("{at_bound}x")), Some(structured))
                .await
        ),
        McpAppError::RequestTooLarge
    );
    for not_an_object in ["[1]", "\"x\"", "{", "null"] {
        assert!(
            matches!(
                fixture
                    .update_context(INSTANCE, None, Some(not_an_object))
                    .await,
                Err(ConversationError::InvalidInput)
            ),
            "{not_an_object}"
        );
    }
    let phases = fixture.audit.phases();
    assert_eq!(
        phases[0],
        McpAppAuditPhase::ContextHeld {
            bytes: AppModelContext::MAX_BYTES,
        }
    );
    assert_eq!(
        phases[1],
        McpAppAuditPhase::Refused(SessionErrorCode::McpRequestTooLarge)
    );
    assert!(phases[2..]
        .iter()
        .all(|phase| phase == &McpAppAuditPhase::Refused(SessionErrorCode::InvalidRequest)));
    assert_eq!(phases.len(), 6);
    fixture.person_turn("next").await;
    assert_eq!(fixture.contexts_given("next").await, [Some(at_bound)]);
}

#[tokio::test]
async fn c5_c9_the_latest_context_goes_with_the_next_idle_message_once_and_names_its_update() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("April"), None)
        .await
        .unwrap();
    fixture
        .update_context(INSTANCE, Some("May"), Some(r#"{"month": 5, "month": 6}"#))
        .await
        .unwrap();
    let latest = fixture.audit.records.lock().unwrap()[1].call_id.clone();
    fixture.person_turn("next").await;
    let given = fixture.given("next").await;
    let contexts = given.app_model_context();
    assert_eq!(contexts.len(), 1);
    assert_eq!(contexts[0].text(), Some("May"));
    assert_eq!(
        contexts[0].structured_content(),
        Some(r#"{"month": 5, "month": 6}"#)
    );
    assert_eq!(contexts[0].update_id(), latest);
    assert_eq!(contexts[0].app().tool_id().as_str(), fixture.tool_id);
    assert_eq!(
        (
            contexts[0].app().tool().server(),
            contexts[0].app().tool().tool()
        ),
        (SERVER, UI_TOOL)
    );
    assert_eq!(given.text_str(), "and now?");
    assert_eq!(given.sender(), &MessageSender::Person);
    assert!(fixture.held_now().is_empty());
    fixture.person_turn("after").await;
    assert!(fixture.given("after").await.app_model_context().is_empty());
    assert_eq!(
        fixture.audit.phases(),
        [
            McpAppAuditPhase::ContextHeld { bytes: 5 },
            McpAppAuditPhase::ContextHeld {
                bytes: 3 + r#"{"month": 5, "month": 6}"#.len(),
            },
        ]
    );
}

#[tokio::test]
async fn c9_an_apps_own_message_carries_the_context_too() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("selected: row 3"), None)
        .await
        .unwrap();
    let execution = fixture.sent(INSTANCE, "explain this row").await.unwrap();
    assert_eq!(
        fixture.contexts_given(&execution).await,
        [Some("selected: row 3".to_owned())]
    );
    assert!(fixture.held_now().is_empty());
}

#[tokio::test]
async fn c9_a_newer_update_given_during_the_admission_is_held_afterwards() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("old"), None)
        .await
        .unwrap();
    fixture
        .update_context(OTHER_INSTANCE, Some("other"), None)
        .await
        .unwrap();
    let (began, go) = fixture.hold_admission();
    let sending = {
        let service = fixture.service.clone();
        let id = fixture.id.clone();
        let caller = fixture.caller("next");
        tokio::spawn(async move {
            service
                .submit(
                    id,
                    caller,
                    "next".into(),
                    SubmittedMessage {
                        uploads: Vec::new(),
                        text: "and now?".into(),
                        ..SubmittedMessage::default()
                    },
                    SubmissionMode::Queue,
                )
                .await
        })
    };
    began.notified().await;
    fixture
        .update_context(INSTANCE, Some("newer"), None)
        .await
        .unwrap();
    assert_eq!(fixture.held_now(), ["newer"]);
    let _ = go.send(());
    sending.await.unwrap().unwrap();
    assert_eq!(
        fixture.contexts_given("next").await,
        [Some("old".to_owned()), Some("other".to_owned())]
    );
    assert_eq!(fixture.held_now(), ["newer"]);
    fixture.idle().await;
    fixture.person_turn("after").await;
    assert_eq!(
        fixture.contexts_given("after").await,
        [Some("newer".to_owned())]
    );
}

#[tokio::test]
async fn c9_a_message_takes_the_contexts_and_a_release_meanwhile_drops_none() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("mine"), None)
        .await
        .unwrap();
    let (began, go) = fixture.hold_admission();
    let sending = person_sending(&fixture, "next");
    began.notified().await;
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    let _ = go.send(());
    sending.await.unwrap().unwrap();
    assert_eq!(
        fixture.contexts_given("next").await,
        [Some("mine".to_owned())]
    );
    assert!(drops(&fixture).await.is_empty());
    assert!(fixture.held_now().is_empty());
}

#[tokio::test]
async fn c6_the_room_is_free_once_a_message_takes_the_contexts() {
    let fixture = Fixture::new().await;
    let mounts = [
        "00000000-0000-4000-8000-000000000001",
        "00000000-0000-4000-8000-000000000002",
        "00000000-0000-4000-8000-000000000003",
        "00000000-0000-4000-8000-000000000004",
    ];
    for mount in mounts {
        fixture
            .update_context(mount, Some(mount), None)
            .await
            .unwrap();
    }
    let (began, go) = fixture.hold_admission();
    let sending = person_sending(&fixture, "next");
    began.notified().await;
    fixture
        .update_context(INSTANCE, Some("fifth"), None)
        .await
        .unwrap();
    let _ = go.send(());
    sending.await.unwrap().unwrap();
    assert_eq!(
        fixture.contexts_given("next").await,
        mounts.map(|mount| Some(mount.to_owned()))
    );
    assert_eq!(fixture.held_now(), ["fifth"]);
}

#[tokio::test]
async fn c6_at_most_four_mounts_hold_a_context_and_a_message_frees_their_places() {
    let fixture = Fixture::new().await;
    let mounts = [
        "00000000-0000-4000-8000-000000000001",
        "00000000-0000-4000-8000-000000000002",
        "00000000-0000-4000-8000-000000000003",
        "00000000-0000-4000-8000-000000000004",
    ];
    assert_eq!(mounts.len(), MAX_HELD_CONTEXTS);
    for mount in mounts {
        fixture
            .update_context(mount, Some(mount), None)
            .await
            .unwrap();
    }
    fixture
        .update_context(mounts[0], Some("replaced"), None)
        .await
        .unwrap();
    assert!(matches!(
        fixture.update_context(INSTANCE, Some("fifth"), None).await,
        Err(ConversationError::Unavailable)
    ));
    assert_eq!(
        fixture.audit.phases().last(),
        Some(&McpAppAuditPhase::Refused(SessionErrorCode::Busy))
    );
    assert_eq!(fixture.held_now().len(), MAX_HELD_CONTEXTS);
    fixture.person_turn("next").await;
    assert_eq!(
        fixture.contexts_given("next").await,
        [
            Some(mounts[1].to_owned()),
            Some(mounts[2].to_owned()),
            Some(mounts[3].to_owned()),
            Some("replaced".to_owned()),
        ]
    );
    fixture
        .update_context(INSTANCE, Some("fifth"), None)
        .await
        .unwrap();
}

#[tokio::test]
async fn c7_an_update_with_neither_part_or_an_empty_text_clears_what_the_mount_held() {
    let fixture = Fixture::new().await;
    for clear in [Some(""), None] {
        fixture
            .update_context(INSTANCE, Some("x"), None)
            .await
            .unwrap();
        fixture.update_context(INSTANCE, clear, None).await.unwrap();
        assert!(fixture.held_now().is_empty());
    }
    fixture.person_turn("next").await;
    assert!(fixture.given("next").await.app_model_context().is_empty());
    assert_eq!(
        fixture.audit.phases(),
        [
            McpAppAuditPhase::ContextHeld { bytes: 1 },
            McpAppAuditPhase::ContextCleared,
            McpAppAuditPhase::ContextHeld { bytes: 1 },
            McpAppAuditPhase::ContextCleared,
        ]
    );
}

#[tokio::test]
async fn c8_two_updates_at_once_are_recorded_in_the_order_they_are_held() {
    let fixture = Fixture::new().await;
    let hold = Hold::default();
    *fixture.audit.hold.lock().unwrap() = Some(hold.clone());
    let earlier = updating(&fixture, INSTANCE, Some("A"));
    hold.waiting.notified().await;
    let later = updating(&fixture, OTHER_INSTANCE, Some("B"));
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert!(
        fixture.audit.phases().is_empty(),
        "an update was recorded while another's was being recorded"
    );
    hold.go.add_permits(1);
    earlier.await.unwrap().unwrap();
    later.await.unwrap().unwrap();
    assert_eq!(fixture.held_now(), ["A", "B"]);

    for (first, second, carried) in [
        (Some("A"), None, Vec::new()),
        (None, Some("B"), vec![Some("B".to_owned())]),
    ] {
        let fixture = Fixture::new().await;
        let hold = Hold::default();
        *fixture.audit.hold.lock().unwrap() = Some(hold.clone());
        let earlier = updating(&fixture, INSTANCE, first);
        hold.waiting.notified().await;
        let later = updating(&fixture, INSTANCE, second);
        for _ in 0..100 {
            tokio::task::yield_now().await;
        }
        assert!(fixture.audit.phases().is_empty());
        hold.go.add_permits(1);
        earlier.await.unwrap().unwrap();
        later.await.unwrap().unwrap();
        let phases = fixture.audit.phases();
        assert_eq!(
            matches!(phases[0], McpAppAuditPhase::ContextHeld { .. }),
            first.is_some()
        );
        assert_eq!(
            matches!(phases[1], McpAppAuditPhase::ContextHeld { .. }),
            second.is_some()
        );
        fixture.person_turn("next").await;
        assert_eq!(fixture.contexts_given("next").await, carried);
    }
}

#[tokio::test]
async fn c10_a_message_queued_behind_a_turn_carries_no_context_and_leaves_it_held() {
    let fixture = Fixture::new().await;
    let finish = running(&fixture, "running").await;
    fixture
        .update_context(INSTANCE, Some("kept"), None)
        .await
        .unwrap();
    fixture.person_sends("queued", "and then").await;
    assert_eq!(fixture.held_now(), ["kept"]);
    let _ = finish.send(());
    fixture.idle().await;
    assert!(fixture.given("queued").await.app_model_context().is_empty());
    fixture.person_turn("next").await;
    assert_eq!(
        fixture.contexts_given("next").await,
        [Some("kept".to_owned())]
    );
}

#[tokio::test]
async fn c10_a_message_steered_into_a_turn_carries_no_context() {
    let fixture = Fixture::new().await;
    let finish = running(&fixture, "running").await;
    fixture
        .update_context(INSTANCE, Some("kept"), None)
        .await
        .unwrap();
    fixture
        .service
        .submit(
            fixture.id.clone(),
            fixture.caller("steered"),
            "steered".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "and also".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Steer,
        )
        .await
        .unwrap();
    assert_eq!(fixture.held_now(), ["kept"]);
    let _ = finish.send(());
    fixture.idle().await;
    assert!(fixture
        .given("steered")
        .await
        .app_model_context()
        .is_empty());
    fixture.person_turn("next").await;
    assert_eq!(
        fixture.contexts_given("next").await,
        [Some("kept".to_owned())]
    );
}

#[tokio::test]
async fn c11_a_refused_submission_drops_what_it_took_on_record() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("ctx"), None)
        .await
        .unwrap();
    fixture.storage_refuses.store(true, Ordering::SeqCst);
    let refused = fixture
        .service
        .submit(
            fixture.id.clone(),
            fixture.caller("refused"),
            "refused".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await;
    fixture.storage_refuses.store(false, Ordering::SeqCst);
    assert!(
        matches!(
            refused,
            Err(ConversationError::Send(ref error)) if matches!(**error, SendError::NotSaved { .. })
        ),
        "{refused:?}"
    );
    assert!(fixture.held_now().is_empty());
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::NotSent, McpAppInitiator::System)]
    );
    fixture
        .update_context(INSTANCE, Some("ctx"), None)
        .await
        .unwrap();
    let refused = fixture
        .service
        .submit(
            fixture.id.clone(),
            fixture.caller("with-image"),
            "with-image".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "look".into(),
                images: vec![SubmittedImage {
                    digest: format!("sha256:{}", "0".repeat(64)),
                    media_type: "image/png".into(),
                    size: 3,
                }],
                files: Vec::new(),
                artifact: None,
                press: None,
                screen: None,
            },
            SubmissionMode::Queue,
        )
        .await;
    assert!(
        matches!(refused, Err(ConversationError::ImagesUnsupported)),
        "{refused:?}"
    );
    assert_eq!(fixture.held_now(), ["ctx"]);
    assert_eq!(drops(&fixture).await.len(), 1);
    fixture.person_sends("next", "again").await;
    assert_eq!(
        fixture.contexts_given("next").await,
        [Some("ctx".to_owned())]
    );
}

use super::super::super::{Carried, Writer};

async fn offered_again(fixture: &Fixture, execution: &str, carried: Carried) {
    let (_asked, submission) = fixture.service.submission_future(
        fixture.id.clone(),
        fixture.caller(execution),
        execution.into(),
        SubmittedMessage {
            uploads: Vec::new(),
            text: "And now?".into(),
            ..SubmittedMessage::default()
        },
        SubmissionMode::Queue,
        Writer::Person(
            nessa_agent_domain::agent_execution::executions::Initiation::owner(),
            true,
        ),
        false,
        carried,
    );
    tokio::spawn(submission).await.unwrap().unwrap();
    settled(fixture, execution).await;
}

#[tokio::test]
async fn a_message_offered_again_carries_the_contexts_it_took() {
    let fixture = Fixture::new().await;
    fixture.idle().await;
    fixture
        .update_context(INSTANCE, Some("ctx"), None)
        .await
        .unwrap();
    let live = fixture
        .service
        .live_now(&fixture.id, &fixture.caller("live"))
        .await
        .unwrap()
        .expect("the conversation is open");
    let mut took = live.app_reviews.take_held();
    took.handed_back();
    let carried = Carried::default();
    *carried.lock().unwrap() = Some((Arc::downgrade(&live), took));
    fixture
        .update_context(INSTANCE, Some("newer"), None)
        .await
        .unwrap();
    offered_again(&fixture, "offered", carried).await;
    assert_eq!(
        fixture.contexts_given("offered").await,
        [Some("ctx".to_owned())]
    );
    assert_eq!(fixture.held_now(), ["newer"]);
    assert!(drops(&fixture).await.is_empty());
}

#[tokio::test]
async fn contexts_an_offer_took_from_a_replaced_agent_are_dropped_unsent() {
    let fixture = Fixture::new().await;
    fixture.idle().await;
    fixture
        .update_context(INSTANCE, Some("ctx"), None)
        .await
        .unwrap();
    let live = fixture
        .service
        .live_now(&fixture.id, &fixture.caller("live"))
        .await
        .unwrap()
        .expect("the conversation is open");
    let mut took = live.app_reviews.take_held();
    took.handed_back();
    let carried = Carried::default();
    *carried.lock().unwrap() = Some((Arc::downgrade(&live), took));
    drop(live);
    fixture
        .service
        .close(fixture.id.clone(), fixture.caller("close"))
        .await
        .unwrap();
    offered_again(&fixture, "offered", carried).await;
    assert!(fixture.contexts_given("offered").await.is_empty());
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::NotSent, McpAppInitiator::System)]
    );
}

#[tokio::test]
async fn c12_a_retry_of_a_message_the_agent_has_carries_what_its_record_holds() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("first"), None)
        .await
        .unwrap();
    fixture.person_turn("once").await;
    fixture
        .update_context(INSTANCE, Some("second"), None)
        .await
        .unwrap();
    fixture.person_sends("once", "and now?").await;
    assert_eq!(
        fixture.contexts_given("once").await,
        [Some("first".to_owned())]
    );
    assert_eq!(fixture.held_now(), ["second"]);
    fixture.person_turn("next").await;
    assert_eq!(
        fixture.contexts_given("next").await,
        [Some("second".to_owned())]
    );
}

#[tokio::test]
async fn c13_a_context_carried_by_a_turn_that_then_fails_is_lost() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("ctx"), None)
        .await
        .unwrap();
    *fixture.provider.prepare_failure.lock().unwrap() = Some(AgentError::Protocol("no".into()));
    fixture.person_sends("p1", "first").await;
    settled(&fixture, "p1").await;
    assert!(!fixture
        .provider
        .executions
        .lock()
        .unwrap()
        .contains(&"p1".to_owned()));
    assert!(fixture.held_now().is_empty());
    fixture.person_sends("p2", "second").await;
    assert!(fixture.contexts_given("p2").await.is_empty());
}

struct SecondHoldRevokes {
    holds: std::sync::atomic::AtomicUsize,
    after_save: ConversationError,
}

impl crate::application::ShareGrants for SecondHoldRevokes {
    fn held_grant<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
    ) -> crate::application::ConversationFuture<'a, Option<crate::application::HeldGrant>> {
        Box::pin(async { Ok(None) })
    }
    fn change(
        &self,
        _: crate::application::ShareGrantChange,
    ) -> crate::application::ConversationFuture<'_, crate::application::ShareGrantReceipt> {
        Box::pin(async { Err(ConversationError::Unavailable) })
    }
    fn grants<'a>(
        &'a self,
        _: &'a ConversationId,
    ) -> crate::application::ConversationFuture<'a, crate::application::ShareGrantList> {
        Box::pin(async {
            Ok(crate::application::ShareGrantList {
                grants: Vec::new(),
                change_revision: 0,
            })
        })
    }
    fn policy_at<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> crate::application::ConversationFuture<'a, Option<crate::domain::ToolPolicy>> {
        use crate::domain::{ToolPolicy, ToolPreset};
        let policy = ToolPolicy::preset(ToolPreset::All);
        Box::pin(async move { Ok(Some(policy)) })
    }
    fn hold_revision<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> crate::application::ConversationFuture<'a, crate::application::RevisionHold> {
        use std::sync::atomic::Ordering;
        let holds = self.holds.fetch_add(1, Ordering::SeqCst);
        let after_save = self.after_save.clone();
        Box::pin(async move {
            if holds == 0 {
                Ok(crate::application::RevisionHold::vacant())
            } else {
                Err(after_save)
            }
        })
    }
}

struct SilentDriveAudit;

impl crate::application::DriveToolAudit for SilentDriveAudit {
    fn record(
        &self,
        _: crate::application::DriveToolAuditRecord,
    ) -> crate::application::ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn c13_a_saved_steer_refused_after_save_does_not_drop_the_contexts_it_carried() {
    use nessa_agent_domain::agent_execution::executions::{GrantInitiator, Initiation};
    use std::sync::atomic::Ordering;
    let grants = Arc::new(SecondHoldRevokes {
        holds: std::sync::atomic::AtomicUsize::new(0),
        after_save: ConversationError::Revoked,
    });
    let fixture = fixture_with_wiring(|wiring| {
        wiring.drive_tools = Some(crate::application::DriveTools {
            grants: Arc::clone(&grants) as Arc<dyn crate::application::ShareGrants>,
            evaluator: Arc::new(crate::infrastructure::CedarToolPolicyEvaluator::new().unwrap()),
            audit: Arc::new(SilentDriveAudit),
        });
    })
    .await;
    fixture.idle().await;
    fixture
        .update_context(INSTANCE, Some("ctx"), None)
        .await
        .unwrap();
    assert_eq!(fixture.held_now(), ["ctx"]);
    fixture
        .provider
        .native_steering
        .store(true, Ordering::SeqCst);
    let sent = fixture
        .service
        .submit_as(
            fixture.id.clone(),
            fixture.caller("driven"),
            "driven".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Steer,
            super::super::super::Writer::Person(
                Initiation::grant(GrantInitiator::new("phone", 1).unwrap()),
                false,
            ),
        )
        .await;
    match sent {
        Err(super::super::super::SubmitFailure::Asked(ConversationError::RevokedAfterSave)) => {}
        other => panic!("the saved steer was not revoked after save, got {other:?}"),
    }
    assert_eq!(grants.holds.load(Ordering::SeqCst), 2);
    assert!(fixture.held_now().is_empty());
    assert!(
        drops(&fixture).await.is_empty(),
        "saved contexts were reported dropped unsent"
    );
}

#[tokio::test]
async fn c13_a_saved_steer_unavailable_after_save_does_not_drop_the_contexts_it_carried() {
    use nessa_agent_domain::agent_execution::executions::{GrantInitiator, Initiation};
    use std::sync::atomic::Ordering;
    let grants = Arc::new(SecondHoldRevokes {
        holds: std::sync::atomic::AtomicUsize::new(0),
        after_save: ConversationError::Metadata,
    });
    let fixture = fixture_with_wiring(|wiring| {
        wiring.drive_tools = Some(crate::application::DriveTools {
            grants: Arc::clone(&grants) as Arc<dyn crate::application::ShareGrants>,
            evaluator: Arc::new(crate::infrastructure::CedarToolPolicyEvaluator::new().unwrap()),
            audit: Arc::new(SilentDriveAudit),
        });
    })
    .await;
    fixture.idle().await;
    fixture
        .update_context(INSTANCE, Some("ctx"), None)
        .await
        .unwrap();
    assert_eq!(fixture.held_now(), ["ctx"]);
    fixture
        .provider
        .native_steering
        .store(true, Ordering::SeqCst);
    let sent = fixture
        .service
        .submit_as(
            fixture.id.clone(),
            fixture.caller("driven"),
            "driven".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Steer,
            super::super::super::Writer::Person(
                Initiation::grant(GrantInitiator::new("phone", 1).unwrap()),
                false,
            ),
        )
        .await;
    match sent {
        Err(super::super::super::SubmitFailure::Asked(ConversationError::UnavailableAfterSave)) => {
        }
        other => panic!("the saved steer was not unavailable after save, got {other:?}"),
    }
    assert_eq!(grants.holds.load(Ordering::SeqCst), 2);
    assert!(fixture.held_now().is_empty());
    assert!(
        drops(&fixture).await.is_empty(),
        "saved contexts were reported dropped unsent"
    );
}

#[tokio::test]
async fn c14_a_mounts_release_drops_its_context_unsent() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("mine"), None)
        .await
        .unwrap();
    fixture
        .update_context(OTHER_INSTANCE, Some("other"), None)
        .await
        .unwrap();
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    assert_eq!(fixture.held_now(), ["other"]);
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::Released, person_by("release"))]
    );
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    assert_eq!(drops(&fixture).await.len(), 1);
    fixture.person_turn("next").await;
    assert_eq!(
        fixture.contexts_given("next").await,
        [Some("other".to_owned())]
    );
}

#[tokio::test]
async fn c14_a_release_whose_drop_cannot_be_recorded_completes() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("mine"), None)
        .await
        .unwrap();
    let (waiting, _review) = fixture.held_message(INSTANCE, "hello").await;
    fixture.audit.failing.store(true, Ordering::SeqCst);
    let released = fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await;
    assert!(matches!(released, Ok(())), "{released:?}");
    assert_eq!(fixture.drops.reported(), 1);
    assert!(drops(&fixture).await.is_empty());
    assert!(fixture.held_now().is_empty());
    assert!(fixture.app_reviews().await.is_empty());
    assert!(waiting.await.unwrap().is_err());
    fixture.audit.failing.store(false, Ordering::SeqCst);
    assert_eq!(
        refused(fixture.update_context(INSTANCE, Some("again"), None).await),
        McpAppError::Cancelled
    );
}

#[tokio::test]
async fn c15_the_openings_end_drops_every_context_unsent() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(OTHER_INSTANCE, Some("again"), None)
        .await
        .unwrap();
    fixture
        .service
        .close(fixture.id.clone(), caller("close"))
        .await
        .unwrap();
    assert!(fixture.held_now().is_empty());
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("close"))]
    );
    fixture.person_turn("reopened").await;
    assert!(fixture
        .given("reopened")
        .await
        .app_model_context()
        .is_empty());

    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("x"), None)
        .await
        .unwrap();
    fixture.service.stop_active_agents().await.unwrap();
    assert!(fixture.held_now().is_empty());
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, McpAppInitiator::System)]
    );
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("x"), None)
        .await
        .unwrap();
    fixture.service.shutdown().await.unwrap();
    assert!(fixture.held_now().is_empty());
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, McpAppInitiator::System)]
    );

    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("x"), None)
        .await
        .unwrap();
    let deleted = fixture
        .service
        .delete(fixture.id.clone(), caller("delete"))
        .await;
    assert!(
        matches!(
            deleted,
            Ok(_) | Err(ConversationError::DeletionIncomplete(_))
        ),
        "{deleted:?}"
    );
    assert!(fixture.held_now().is_empty());
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("delete"))]
    );
}

#[tokio::test]
async fn c15_a_stop_during_an_admission_drops_nothing_the_message_took() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("taken"), None)
        .await
        .unwrap();
    let (began, go) = fixture.hold_admission();
    let sending = person_sending(&fixture, "next");
    began.notified().await;
    let stopping = {
        let service = fixture.service.clone();
        tokio::spawn(async move { service.stop_active_agents().await })
    };
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let _ = go.send(());
    let sent = sending.await.unwrap();
    let _ = stopping.await.unwrap();
    assert!(drops(&fixture).await.is_empty(), "{sent:?}");
    assert!(fixture.held_now().is_empty());
}

#[tokio::test]
async fn c15b_a_close_or_delete_whose_drops_cannot_be_recorded_answers_its_own_result() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("x"), None)
        .await
        .unwrap();
    let closes = fixture.provider.close_calls.load(Ordering::SeqCst);
    fixture.audit.failing.store(true, Ordering::SeqCst);
    let closed = fixture
        .service
        .close(fixture.id.clone(), caller("close"))
        .await;
    assert!(matches!(closed, Ok(())), "{closed:?}");
    assert!(fixture.held_now().is_empty());
    assert_eq!(fixture.drops.reported(), 1);
    assert!(drops(&fixture).await.is_empty());
    assert!(fixture.provider.close_calls.load(Ordering::SeqCst) > closes);
    fixture.audit.failing.store(false, Ordering::SeqCst);

    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("x"), None)
        .await
        .unwrap();
    fixture.audit.failing.store(true, Ordering::SeqCst);
    let deleted = fixture
        .service
        .delete(fixture.id.clone(), caller("delete"))
        .await;
    fixture.audit.failing.store(false, Ordering::SeqCst);
    match &deleted {
        Ok(applied) => assert!(applied),
        Err(error @ ConversationError::DeletionIncomplete(failures)) => {
            assert!(failures.audit.is_none(), "{failures:?}");
            assert_ne!(error_code(error), SessionErrorCode::AuditUnavailable);
        }
        Err(other) => panic!("{other:?}"),
    }
    assert!(fixture.held_now().is_empty());
    assert_eq!(fixture.drops.reported(), 1);
    assert!(drops(&fixture).await.is_empty());
    assert!(matches!(
        fixture
            .service
            .read(fixture.id.clone(), caller("read"))
            .await,
        Err(ConversationError::Deleted)
    ));
}

#[tokio::test]
async fn c15_a_delete_drops_what_is_still_held_as_the_deleters() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("x"), None)
        .await
        .unwrap();
    let gone = fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .remove(&fixture.id);
    assert!(gone.is_some());
    let deleted = fixture
        .service
        .delete(fixture.id.clone(), caller("delete"))
        .await;
    assert!(
        matches!(
            deleted,
            Ok(_) | Err(ConversationError::DeletionIncomplete(_))
        ),
        "{deleted:?}"
    );
    assert!(fixture.held_now().is_empty());
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("delete"))]
    );
}

async fn holding(fixture: &Fixture) {
    fixture
        .update_context(INSTANCE, Some("x"), None)
        .await
        .unwrap();
}

async fn closing(fixture: &Fixture, before: usize) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) <= before {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the agent is being closed");
}

#[tokio::test]
async fn c15_a_delete_cut_short_by_retirement_records_each_drop_once() {
    let fixture = Fixture::new().await;
    holding(&fixture).await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let closes = fixture.provider.close_calls.load(Ordering::SeqCst);
    let deleting = {
        let service = fixture.service.clone();
        let id = fixture.id.clone();
        tokio::spawn(async move { service.delete(id, caller("delete")).await })
    };
    closing(&fixture, closes).await;
    let stopping = {
        let service = fixture.service.clone();
        tokio::spawn(async move { service.shutdown().await })
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        while fixture.service.inner.retirement.get().is_none() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let _ = release.send(());
    let deleted = deleting.await.unwrap();
    assert!(
        matches!(
            deleted,
            Ok(_) | Err(ConversationError::DeletionIncomplete(_))
        ),
        "{deleted:?}"
    );
    let _ = stopping.await.unwrap();
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("delete"))]
    );
    assert_eq!(fixture.drops.reported(), 1);
    assert!(fixture.held_now().is_empty());
}

#[tokio::test]
async fn c15c_a_delete_giving_way_before_its_stop_reached_the_apps_drops_once_as_the_deleters() {
    let fixture = Fixture::new().await;
    holding(&fixture).await;
    let opening = Arc::new(super::super::super::Slot {
        acquisition: Arc::new(crate::application::service::OpeningResources::default()),
        value: tokio::sync::OnceCell::new(),
        ready: Notify::new(),
        started: std::sync::atomic::AtomicBool::new(true),
        stopping: std::sync::atomic::AtomicBool::new(false),
        touched: std::sync::atomic::AtomicU64::new(0),
        closing: std::sync::atomic::AtomicBool::new(false),
        closing_changes: tokio::sync::Mutex::new(()),
        asking_again: std::sync::atomic::AtomicBool::new(false),
        offered: std::sync::Mutex::new(None),
    });
    let live = fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .insert(fixture.id.clone(), opening);
    assert!(live.is_some());
    let deleting = {
        let service = fixture.service.clone();
        let id = fixture.id.clone();
        tokio::spawn(async move { service.delete(id, caller("delete")).await })
    };
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    let stopping = {
        let service = fixture.service.clone();
        tokio::spawn(async move { service.shutdown().await })
    };
    let deleted = deleting.await.unwrap();
    let Err(ConversationError::DeletionIncomplete(failures)) = &deleted else {
        panic!("{deleted:?}");
    };
    assert!(failures.stop.is_some(), "{failures:?}");
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("delete"))]
    );
    assert!(fixture.held_now().is_empty());
    let tombstone = fixture.repository.load(&fixture.id).await.unwrap().unwrap();
    assert_eq!(tombstone.deletion().unwrap().request(), "delete");
    stopping.abort();
}

#[tokio::test]
async fn c15_a_close_whose_stop_runs_past_its_budget_drops_once_as_the_closers() {
    let fixture = Fixture::with_deletion_budgets(ConversationDeletionBudgets {
        stop: Duration::from_millis(100),
        ..DELETION_BUDGETS
    })
    .await;
    holding(&fixture).await;
    fixture
        .repository
        .begin_mode_change(ConversationModeRequest {
            conversation_id: fixture.id.clone(),
            organization_id: fixture.owner.organization_id.clone(),
            request_id: "mode".into(),
            initiator_principal_id: fixture.owner.principal_id.clone(),
            initiator_surface_id: fixture.owner.surface_id.clone(),
            prior: ConversationApprovalMode::Ask,
            requested: ConversationApprovalMode::Auto,
            state: ConversationModeRequestState::Pending,
            application: None,
            requested_at_ms: 1,
        })
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let closed = fixture
        .service
        .close(fixture.id.clone(), caller("close"))
        .await;
    assert!(
        matches!(closed, Err(ConversationError::ApprovalModeUncertain)),
        "{closed:?}"
    );
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("close"))]
    );
    let _ = release.send(());
    let _ = fixture.service.shutdown().await;
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("close"))]
    );
    assert_eq!(fixture.drops.reported(), 1);
    assert!(fixture.held_now().is_empty());
}

async fn fenced_by(fixture: &Fixture, request: &str) {
    let record = fixture.repository.load(&fixture.id).await.unwrap().unwrap();
    let deletion = ConversationDeletion::new(
        fixture.owner.organization_id.clone(),
        fixture.owner.principal_id.clone(),
        fixture.owner.surface_id.clone(),
        request.to_owned(),
        record.creation().requested_at_ms(),
    )
    .unwrap();
    fixture
        .repository
        .record_deletion(&fixture.id, deletion)
        .await
        .unwrap();
}

#[tokio::test]
async fn c15_a_delete_finished_by_a_repeat_drops_as_the_first_deleter() {
    let fixture = Fixture::new().await;
    holding(&fixture).await;
    fenced_by(&fixture, "delete-1").await;
    let deleted = fixture
        .service
        .delete(fixture.id.clone(), caller("delete-2"))
        .await;
    assert!(
        matches!(
            deleted,
            Ok(false) | Err(ConversationError::DeletionIncomplete(_))
        ),
        "{deleted:?}"
    );
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("delete-1"))]
    );
    assert!(fixture.held_now().is_empty());
}

#[tokio::test]
async fn c15_a_delete_finished_at_a_gateway_start_drops_as_its_deleter() {
    let fixture = Fixture::new().await;
    holding(&fixture).await;
    fenced_by(&fixture, "delete-1").await;
    let _left = fixture.service.finish_deletions().await.unwrap();
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::ConversationEnded, person_by("delete-1"))]
    );
    assert!(fixture.held_now().is_empty());
}

#[tokio::test]
async fn c16_an_update_that_cannot_be_recorded_changes_nothing() {
    let fixture = Fixture::new().await;
    fixture
        .update_context(INSTANCE, Some("on record"), None)
        .await
        .unwrap();
    fixture.audit.failing.store(true, Ordering::SeqCst);
    assert!(matches!(
        fixture
            .update_context(INSTANCE, Some("unrecorded"), None)
            .await,
        Err(ConversationError::Audit)
    ));
    assert!(matches!(
        fixture.update_context(INSTANCE, None, None).await,
        Err(ConversationError::Audit)
    ));
    assert!(matches!(
        fixture
            .update_context(OTHER_INSTANCE, Some("unrecorded"), None)
            .await,
        Err(ConversationError::Audit)
    ));
    fixture.audit.failing.store(false, Ordering::SeqCst);
    assert_eq!(fixture.held_now(), ["on record"]);
    fixture.person_turn("next").await;
    assert_eq!(
        fixture.contexts_given("next").await,
        [Some("on record".to_owned())]
    );
}

#[tokio::test]
async fn c17_a_release_between_the_record_and_the_hold_holds_nothing() {
    let fixture = Fixture::new().await;
    let hold = Hold::default();
    *fixture.audit.hold.lock().unwrap() = Some(hold.clone());
    let update = updating(&fixture, INSTANCE, Some("late"));
    hold.waiting.notified().await;
    fixture
        .service
        .release_app(fixture.id.clone(), caller("release"), fixture.app(INSTANCE))
        .await
        .unwrap();
    hold.go.add_permits(1);
    update.await.unwrap().unwrap();
    assert_eq!(
        drops(&fixture).await,
        [(ContextDrop::NotHeld, McpAppInitiator::System)]
    );
    assert!(fixture.held_now().is_empty());
    fixture.person_turn("next").await;
    assert!(fixture.given("next").await.app_model_context().is_empty());
}

#[test]
fn a_message_carries_as_many_contexts_as_a_conversation_holds() {
    assert_eq!(MAX_HELD_CONTEXTS, UserMessage::MAX_APP_MODEL_CONTEXTS);
}

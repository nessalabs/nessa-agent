use std::sync::Arc;

use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_auth::application::ports::AccessError;
use nessa_auth::domain::{MembershipRole, PrincipalId};
use nessa_contract_sessions::methods::{
    ConversationCreate, ConversationFork, ConversationMessage, ConversationMessageStatus,
    ConversationReceipt, ConversationSend, ConversationSetProfile, ConversationSteer,
    ConversationStop,
};
use nessa_conversation::application::{
    error_code, AccessAction, ConversationError, SentFrom, SubmittedArtifact, SubmittedMessage,
};
use nessa_gateway_frame::testing::{
    admitted, ask, owner, owner_using, person, Happened, Said, SignedIn,
};
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_gateway_sessions::stand_ins::{
    Asked, KeptSending, PhoneAsked, StandInDoor, StandInPhone, StandInTimes,
};
use nessa_gateway_sessions::{
    Beside, NoConversations, NotRun, ReplyTimes, SendingArea, Shut, Standings,
};
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};
use nessa_session_view::view::ConversationAgentExit;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const COPY: &str = "6ba7b811-9dad-41d1-80b4-00c04fd430c8";

const METHODS: [&str; 9] = [
    "conversation.create",
    "conversation.fork",
    "conversation.setProfile",
    "conversation.send",
    "conversation.steer",
    "conversation.stop",
    "conversation.receipt",
    "conversation.message",
    "conversation.messageStatus",
];

struct Setup {
    area: SendingArea,
    door: Arc<StandInDoor>,
    phone: Arc<StandInPhone>,
    times: StandInTimes,
    kept: Arc<KeptSending>,
}

fn standings(role: Result<MembershipRole, AccessError>) -> Standings {
    Standings {
        access: Arc::new(match role {
            Ok(role) => SignedIn::now("person", "org", role),
            Err(error) => SignedIn::unreadable(error),
        }),
        clock: Arc::new(SignedIn::now("person", "org", MembershipRole::Admin)),
    }
}

fn setup(door: StandInDoor, phone: StandInPhone, standings: Standings) -> Setup {
    let (door, phone) = (Arc::new(door), Arc::new(phone));
    let (kept, times) = (Arc::new(KeptSending::default()), StandInTimes::default());
    Setup {
        area: SendingArea {
            door: door.clone(),
            phone: phone.clone(),
            standings,
            teams: None,
            times: Arc::new(times.clone()) as Arc<dyn ReplyTimes>,
            chats: kept.clone(),
            turns: kept.clone(),
            notes: kept.clone(),
        },
        door,
        phone,
        times,
        kept,
    }
}

fn an_owner() -> Setup {
    let admin = standings(Ok(MembershipRole::Admin));
    setup(StandInDoor::default(), StandInPhone::default(), admin)
}

fn behind(door: StandInDoor) -> Setup {
    let admin = standings(Ok(MembershipRole::Admin));
    setup(door, StandInPhone::default(), admin)
}

fn me() -> Caller {
    owner(person("person", "org"))
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

fn with(chat: &str, more: Value) -> Value {
    let mut params = json!({ "conversationId": chat, "requestId": "request" });
    let given = params.as_object_mut().unwrap();
    given.extend(more.as_object().unwrap().clone());
    params
}

fn says(text: &str) -> Value {
    json!({ "executionId": "turn", "text": text, "attachments": [], "files": [] })
}

async fn call_as(
    area: &SendingArea,
    caller: &Caller,
    method: &str,
    chat: &str,
) -> Result<Value, Said> {
    let turn = || with(chat, json!({ "executionId": "turn" }));
    match method {
        "conversation.create" => {
            ask::<ConversationCreate>(area, caller, with(chat, json!({}))).await
        }
        "conversation.fork" => {
            let source = json!({ "sourceConversationId": CHAT });
            ask::<ConversationFork>(area, caller, with(chat, source)).await
        }
        "conversation.setProfile" => {
            let profile = json!({ "profileId": "pf_abcdefghij" });
            ask::<ConversationSetProfile>(area, caller, with(chat, profile)).await
        }
        "conversation.send" => {
            ask::<ConversationSend>(area, caller, with(chat, says("hello"))).await
        }
        "conversation.steer" => {
            ask::<ConversationSteer>(area, caller, with(chat, says("hello"))).await
        }
        "conversation.stop" => ask::<ConversationStop>(area, caller, turn()).await,
        "conversation.receipt" => {
            let stop = json!({ "operation": "stop", "executionId": "turn" });
            ask::<ConversationReceipt>(area, caller, with(chat, stop)).await
        }
        "conversation.message" => {
            let note = json!({ "text": "look", "delivery": "next_turn" });
            ask::<ConversationMessage>(area, caller, with(chat, note)).await
        }
        _ => ask::<ConversationMessageStatus>(area, caller, with(chat, json!({}))).await,
    }
}

async fn call(area: &SendingArea, method: &str, chat: &str) -> Result<Value, Said> {
    call_as(area, &me(), method, chat).await
}

async fn receipt(area: &SendingArea, asked: Value) -> Result<Value, Said> {
    ask::<ConversationReceipt>(area, &me(), with(CHAT, asked)).await
}

fn nothing(code: &'static str) -> Said {
    (Happened::Nothing, code, None)
}

#[tokio::test]
async fn spec_sessarea_081_a_chat_is_made_and_its_receipt_is_found() {
    let setup = an_owner();
    let made = json!({ "conversationId": CHAT });
    let ready = json!({ "found": true, "requestId": "request", "stage": "ready" });

    assert_eq!(
        call(&setup.area, "conversation.create", CHAT).await,
        Ok(made)
    );
    assert_eq!(
        receipt(&setup.area, json!({ "operation": "create" })).await,
        Ok(ready)
    );
    assert_eq!(
        setup.phone.asked(),
        [PhoneAsked::Start(None, ConversationApprovalMode::Auto)]
    );
    let copied = call(&setup.area, "conversation.fork", COPY).await;
    assert_eq!(copied, Ok(json!({ "conversationId": COPY })));
    assert_eq!(setup.door.read(), [chat()]);
    let copy = setup
        .kept
        .chat(&ConversationId::new(COPY).unwrap())
        .unwrap();
    assert_eq!(copy.from.unwrap().source, chat());

    let profile = call(&setup.area, "conversation.setProfile", CHAT).await;
    assert_eq!(
        profile,
        Ok(json!({ "requestId": "request", "applied": true }))
    );
}

#[tokio::test]
async fn spec_sessarea_081_a_phone_may_not_start_every_chat() {
    let admin = standings(Ok(MembershipRole::Admin));
    let phone = StandInPhone::forbidding(Shut::NotAllowed);
    let setup = setup(StandInDoor::default(), phone, admin);
    let full = with(CHAT, json!({ "approvalMode": "full" }));

    assert_eq!(
        ask::<ConversationCreate>(&setup.area, &me(), full).await,
        Err(nothing("forbidden"))
    );
    assert_eq!(
        setup.phone.asked(),
        [PhoneAsked::Start(
            Some(ConversationApprovalMode::Full),
            ConversationApprovalMode::Auto
        )]
    );
    assert!(setup.kept.chat(&chat()).is_none());
}

#[tokio::test]
async fn spec_sessarea_081_a_chat_that_may_not_be_read_is_not_copied() {
    let setup = behind(StandInDoor::hiding(Shut::Because("conversation_not_found")));
    assert_eq!(
        call(&setup.area, "conversation.fork", COPY).await,
        Err(nothing("conversation_not_found"))
    );
    assert!(setup
        .kept
        .chat(&ConversationId::new(COPY).unwrap())
        .is_none());
}

#[tokio::test]
async fn spec_sessarea_082_a_turn_is_sent_stopped_and_looked_up() {
    let setup = an_owner();
    call(&setup.area, "conversation.create", CHAT)
        .await
        .unwrap();

    assert_eq!(
        call(&setup.area, "conversation.send", CHAT).await,
        Ok(json!({ "executionId": "turn", "disposition": "queued" }))
    );
    assert_eq!(setup.times.queued(), [(chat(), "turn".to_owned())]);
    let sent = setup.kept.chat(&chat()).unwrap();
    let [turn] = &sent.turns.values().collect::<Vec<_>>()[..] else {
        panic!("one turn")
    };
    assert!(turn.offers_remember && !turn.steers);
    assert_eq!(turn.message.text, "hello");
    assert_eq!(turn.message.sent_from.as_ref().unwrap().client, "stand-in");

    let settled = |outcome: &str| json!({ "found": true, "requestId": "request", "stage": "settled", "outcome": outcome });
    let missing = json!({ "operation": "steer", "executionId": "other", "text": "hello" });
    assert_eq!(
        receipt(&setup.area, missing).await,
        Err(nothing("submission_conflict"))
    );
    assert_eq!(
        call(&setup.area, "conversation.stop", CHAT).await,
        Ok(json!({ "requestId": "request", "stage": "settled", "outcome": "already_final" }))
    );
    assert_eq!(
        call(&setup.area, "conversation.receipt", CHAT).await,
        Ok(settled("already_final"))
    );
    let none = with(
        CHAT,
        json!({ "operation": "stop", "executionId": "turn", "requestId": "no" }),
    );
    assert_eq!(
        ask::<ConversationReceipt>(&setup.area, &me(), none).await,
        Ok(json!({ "found": false, "requestId": "no" }))
    );
}

async fn said_in(area: &SendingArea, caller: &Caller, more: Value) {
    let mut params = says("hello");
    let given = params.as_object_mut().unwrap();
    given.extend(more.as_object().unwrap().clone());
    let sent = ask::<ConversationSend>(area, caller, with(CHAT, params)).await;
    sent.unwrap();
}

fn message(setup: &Setup) -> SubmittedMessage {
    let kept = setup.kept.chat(&chat()).unwrap();
    let turn = kept.turns.into_values().next().unwrap();
    turn.message
}

#[tokio::test]
async fn spec_sessarea_082_a_turn_keeps_the_artifact_it_names() {
    let setup = an_owner();
    call(&setup.area, "conversation.create", CHAT)
        .await
        .unwrap();
    let artifact = "0123456789abcdef0123456789abcdef";
    let named = json!({ "artifactId": artifact, "version": 2, "quote": "One." });
    said_in(&setup.area, &me(), json!({ "artifact": named })).await;
    assert_eq!(
        message(&setup).artifact,
        Some(SubmittedArtifact {
            artifact: artifact.to_owned(),
            version: 2,
            quote: Some("One.".to_owned()),
            comment: None,
        })
    );
}

#[tokio::test]
async fn spec_sessarea_082_a_turn_keeps_its_client_and_whether_it_was_spoken() {
    let by = |client: &str, spoken| {
        Some(SentFrom {
            client: client.to_owned(),
            spoken,
        })
    };
    for (client, spoken, kept) in [
        (
            Some("nessa-browser"),
            json!({ "spoken": true }),
            by("nessa-browser", true),
        ),
        (Some("nessa-cli"), json!({}), by("nessa-cli", false)),
        (None, json!({ "spoken": true }), None),
    ] {
        let setup = an_owner();
        call(&setup.area, "conversation.create", CHAT)
            .await
            .unwrap();
        let from = owner_using(client, person("person", "org"));
        said_in(&setup.area, &from, spoken).await;
        assert_eq!(message(&setup).sent_from, kept);
    }
}

#[tokio::test]
async fn spec_sessarea_082_a_steered_turn_is_not_timed() {
    let setup = an_owner();
    call(&setup.area, "conversation.create", CHAT)
        .await
        .unwrap();
    call(&setup.area, "conversation.steer", CHAT).await.unwrap();
    assert_eq!(setup.times.queued(), []);
    let kept = setup.kept.chat(&chat()).unwrap();
    assert!(kept.turns.values().all(|turn| turn.steers));
}

#[tokio::test]
async fn spec_sessarea_082_a_phone_that_may_not_link_files_sends_nothing() {
    let admin = standings(Ok(MembershipRole::Admin));
    let phone = StandInPhone::forbidding(Shut::NotAllowed);
    let setup = setup(StandInDoor::default(), phone, admin);
    let mut linked = says("hello");
    linked["files"] = json!([{ "path": "/tmp/a" }, { "path": "/tmp/b" }]);
    assert_eq!(
        ask::<ConversationSend>(&setup.area, &me(), with(CHAT, linked)).await,
        Err(nothing("forbidden"))
    );
    assert_eq!(setup.phone.asked(), [PhoneAsked::Files(2)]);
    assert_eq!(setup.kept.commands(), []);
}

#[tokio::test]
async fn spec_sessarea_083_only_an_owner_is_offered_to_be_remembered() {
    for (role, offered) in [
        (Ok(MembershipRole::Admin), true),
        (Ok(MembershipRole::Member), false),
        (Err(AccessError::Unavailable), false),
    ] {
        let door = StandInDoor::default();
        let setup = setup(door, StandInPhone::default(), standings(role));
        call(&setup.area, "conversation.create", CHAT)
            .await
            .unwrap();
        call(&setup.area, "conversation.send", CHAT).await.unwrap();
        let kept = setup.kept.chat(&chat()).unwrap();
        assert!(kept
            .turns
            .values()
            .all(|turn| turn.offers_remember == offered));
    }
}

#[tokio::test]
async fn spec_sessarea_084_a_note_is_left_and_found() {
    let setup = an_owner();
    call(&setup.area, "conversation.create", CHAT)
        .await
        .unwrap();
    let left = json!({
        "requestId": "request",
        "messageId": "note-1",
        "acceptedAtMs": 7,
        "deliveryState": "pending",
    });
    let mut found = left.clone();
    found["found"] = json!(true);

    assert_eq!(
        call(&setup.area, "conversation.message", CHAT).await,
        Ok(left)
    );
    assert_eq!(
        call(&setup.area, "conversation.messageStatus", CHAT).await,
        Ok(found)
    );
    let none = json!({ "conversationId": CHAT, "requestId": "never" });
    assert_eq!(
        ask::<ConversationMessageStatus>(&setup.area, &me(), none).await,
        Ok(json!({ "found": false, "requestId": "never" }))
    );
}

#[tokio::test]
async fn spec_sessarea_086_a_command_keeps_who_sent_it_apart_from_whose_chat_it_is() {
    let starts = |caller: AdmittedAs| {
        let door = StandInDoor::opening_as(PrincipalId::new("another").unwrap());
        (behind(door), admitted(person("person", "org"), caller))
    };
    let share = AdmittedAs::Share {
        person: "guest".to_owned(),
    };
    let grant = AdmittedAs::Grant {
        receiver: "phone".to_owned(),
        policy_revision: 3,
    };
    for method in [
        "conversation.send",
        "conversation.stop",
        "conversation.message",
    ] {
        for admitted_as in [AdmittedAs::Owner, share.clone(), grant.clone()] {
            let (setup, caller) = starts(admitted_as.clone());
            let refused = call_as(&setup.area, &caller, method, CHAT).await;
            assert_eq!(refused, Err(nothing("conversation_not_found")));
            let [command] = &setup.kept.commands()[..] else {
                panic!("{method} is tried once")
            };
            assert_eq!(command.chat.acting.principal_id.as_str(), "another");
            assert_eq!(command.by.principal_id.as_str(), "person");
            assert_eq!(command.by.action_id, "request");
            let started = format!("{:?}", command.started);
            let named = match admitted_as {
                AdmittedAs::Share { .. } => "guest",
                AdmittedAs::Grant { .. } => "phone",
                _ => "Owner",
            };
            assert!(started.contains(named), "{method}: {started}");
        }
    }
}

#[tokio::test]
async fn spec_sessarea_086_a_visitor_the_share_did_not_admit_commands_nothing() {
    let visitor = AdmittedAs::Visitor {
        person: PrincipalId::new("guest").unwrap(),
    };
    let caller = admitted(person("guest", "org"), visitor);
    for method in METHODS {
        let setup = an_owner();
        let refused = call_as(&setup.area, &caller, method, CHAT).await;
        assert_eq!(refused, Err(nothing("forbidden")), "{method}");
        assert_eq!(setup.kept.commands(), []);
    }
}

#[tokio::test]
async fn spec_sessarea_086_the_door_is_asked_once_and_names_the_method() {
    for method in METHODS {
        for (why, code) in [
            (Shut::NotAllowed, "forbidden"),
            (
                Shut::Because("conversation_deleted"),
                "conversation_deleted",
            ),
            (
                Shut::Because("capabilities_refused"),
                "capabilities_refused",
            ),
        ] {
            let setup = behind(StandInDoor::shut(why));
            assert_eq!(
                call(&setup.area, method, CHAT).await,
                Err(nothing(code)),
                "{method}"
            );
            assert_eq!(
                setup.door.asked(),
                [Asked {
                    method,
                    principal: "person".to_owned(),
                    chat: chat(),
                    request_id: "request".to_owned(),
                    when_deleted: AccessAction::Act,
                }]
            );
            assert_eq!(setup.kept.commands(), []);
        }
    }
}

#[tokio::test]
async fn spec_sessarea_087_a_malformed_request_reaches_nothing() {
    let setup = an_owner();
    let invalid = || Err(nothing("invalid_request"));
    for method in METHODS {
        assert_eq!(call(&setup.area, method, "no id").await, invalid());
    }
    assert_eq!(setup.door.asked(), []);

    let area = &setup.area;
    let stop = |more: Value| {
        let mut asked = json!({ "operation": "stop", "executionId": "turn" });
        let given = asked.as_object_mut().unwrap();
        given.extend(more.as_object().unwrap().clone());
        asked
    };
    for asked in [
        json!({ "operation": "create", "executionId": "turn" }),
        json!({ "operation": "create", "text": "hello" }),
        json!({ "operation": "submit", "executionId": "turn" }),
        json!({ "operation": "submit", "text": "hello" }),
        json!({ "operation": "submit", "executionId": "turn", "text": "hello", "model": "m" }),
        json!({ "operation": "stop" }),
        stop(json!({ "text": "hello" })),
        stop(json!({ "agent": "claude" })),
        stop(json!({ "returnsAsk": true })),
    ] {
        assert_eq!(receipt(area, asked.clone()).await, invalid(), "{asked}");
    }
    let nowhere = with(CHAT, json!({ "channelId": "no project" }));
    assert_eq!(
        ask::<ConversationCreate>(area, &me(), nowhere).await,
        invalid()
    );
    let source = with(COPY, json!({ "sourceConversationId": "no id" }));
    assert_eq!(
        ask::<ConversationFork>(area, &me(), source).await,
        invalid()
    );
    let untitled = json!({ "sourceConversationId": CHAT, "title": " " });
    let untitled = ask::<ConversationFork>(area, &me(), with(COPY, untitled)).await;
    assert_eq!(untitled, invalid());
    let mut unknown = says("hello");
    unknown["expectedSelection"] = json!({ "agent": "No agent", "model": "m" });
    let unknown = ask::<ConversationSend>(area, &me(), with(CHAT, unknown)).await;
    assert_eq!(unknown, invalid());
    assert!(setup.kept.chat(&chat()).is_none());
}

fn faults() -> Vec<ConversationError> {
    use ConversationError as E;
    vec![
        E::NotFound,
        E::Deleted,
        E::Metadata,
        E::PlacementUnreadable,
        E::DeferredSourceUnavailable,
        E::DeferredSourceChanged,
        E::RevisionChanged,
        E::CapabilitiesRefused {
            policies: Vec::new(),
        },
    ]
}

fn may_meet(method: &str) -> Vec<ConversationError> {
    use ConversationError as E;
    let opening = || {
        vec![
            E::Capacity,
            E::RequestConflict,
            E::AgentNotConfigured,
            E::AgentUnsupported,
            E::LeaseRefused(LeaseRefusal::SandboxUnavailable),
            E::LeaseRefused(LeaseRefusal::EnvironmentBusy),
            E::EnvironmentNotConfigured,
            E::ModelUnavailable,
            E::ModelNotOfferedByProvider,
            E::ModelChangeUncertain,
            E::ApprovalModeUnavailable,
            E::ApprovalModeUncertain,
            E::Audit,
            E::Agent(AgentError::Closed),
            E::Agent(AgentError::AgentUnavailable),
        ]
    };
    let binding = || {
        vec![
            E::ProfileRequired,
            E::ProfileNotUsable,
            E::ModelAccountMissing,
            E::OwnerRequired,
            E::DrivePolicyUnenforceable,
            E::PrincipalLimitReached,
            E::Revoked,
            E::TurnRunning,
            E::Agent(AgentError::SubmissionConflict),
            E::Agent(AgentError::SubmissionUnresolved),
        ]
    };
    let own = match method {
        "conversation.create" | "conversation.fork" => {
            [opening(), binding(), vec![E::ChannelNotFound]].concat()
        }
        "conversation.setProfile" => vec![E::ProfileNotUsable, E::IdempotencyConflict, E::Revoked],
        "conversation.send" | "conversation.steer" => [
            opening(),
            binding(),
            vec![
                E::Agent(AgentError::SteeringUnconfirmed),
                E::RevokedAfterSave,
                E::UnavailableAfterSave,
                E::AskChanged,
                E::AskNotSettled,
                E::SelectionChanged,
                E::ImagesUnsupported,
                E::AttachmentNotFound,
                E::CommentTargetGone,
                E::MessageQuotaExceeded,
                E::OutputsFull,
            ],
        ]
        .concat(),
        "conversation.stop" => [
            opening(),
            vec![
                E::Agent(AgentError::SubmissionConflict),
                E::Agent(AgentError::SubmissionUnresolved),
                E::RevokedAfterSave,
                E::UnavailableAfterSave,
            ],
        ]
        .concat(),
        "conversation.receipt" => vec![
            E::Agent(AgentError::SubmissionConflict),
            E::Agent(AgentError::SubmissionUnresolved),
        ],
        "conversation.message" => [
            opening(),
            vec![E::IdempotencyConflict, E::MessageQuotaExceeded, E::Revoked],
        ]
        .concat(),
        _ => vec![E::Revoked],
    };
    [faults(), own].concat()
}

#[tokio::test]
async fn spec_sessarea_088_what_the_service_may_meet_is_listed() {
    for method in METHODS {
        for error in may_meet(method) {
            let code = error_code(&error);
            for (applied, happened) in [
                (Applied::No, Happened::Nothing),
                (Applied::Unknown, Happened::Unknown),
            ] {
                let setup = an_owner();
                setup.kept.next(NotRun {
                    code,
                    applied,
                    beside: None,
                });
                let refused = call(&setup.area, method, CHAT).await;
                let said = (happened, code.as_str(), None);
                assert_eq!(refused, Err(said), "{method}: {error:?}");
            }
        }
    }
}

#[tokio::test]
async fn spec_sessarea_088_an_agent_that_exited_says_how() {
    for method in [
        "conversation.create",
        "conversation.send",
        "conversation.stop",
    ] {
        let setup = an_owner();
        setup.kept.next(NotRun {
            code: Code::AgentExited,
            applied: Applied::Unknown,
            beside: Some(Beside::AgentExit(ConversationAgentExit {
                code: Some(3),
                signal: None,
            })),
        });
        let exit = Some(json!({ "code": 3 }));
        assert_eq!(
            call(&setup.area, method, CHAT).await,
            Err((Happened::Unknown, "agent_exited", exit)),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_sending() {
    let none = Arc::new(NoConversations);
    let area = SendingArea {
        door: Arc::new(StandInDoor::default()),
        phone: Arc::new(StandInPhone::default()),
        standings: standings(Ok(MembershipRole::Admin)),
        teams: None,
        times: Arc::new(StandInTimes::default()),
        chats: none.clone(),
        turns: none.clone(),
        notes: none,
    };
    for method in METHODS {
        assert_eq!(
            call(&area, method, CHAT).await,
            Err(nothing("conversations_not_configured")),
            "{method}"
        );
    }
}

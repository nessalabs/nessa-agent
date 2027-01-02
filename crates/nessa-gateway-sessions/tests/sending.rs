use nessa_conversation::application::SendError;
use std::sync::Arc;

use nessa_agent_domain::agent_execution::leases::LeaseRefusal;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_auth_ports::application::ports::AccessError;
use nessa_auth_ports::domain::{MembershipRole, PrincipalId};
use nessa_contract_sessions::methods::{
    SessionsAddNote, SessionsCreate, SessionsFork, SessionsGetNote, SessionsGetReceipt,
    SessionsSend, SessionsSetProfile, SessionsSteer, TurnsStop,
};
use nessa_conversation::application::{
    error_code, ConversationError, SentFrom, SubmittedArtifact, SubmittedMessage,
};
use nessa_conversation::domain::BranchWords;
use nessa_gateway_frame::testing::{
    admitted, ask, owner, owner_using, person, Happened, Said, SignedIn,
};
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_gateway_sessions::stand_ins::{Asked, KeptSending, StandInDoor, StandInTimes};
use nessa_gateway_sessions::{
    Beside, NoConversations, NotRun, NothingSetAside, ReplyTimes, SavedStartDoor, SendingArea,
    Shut, Standings,
};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::{Applied, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::ConversationAgentExit;
use nessa_types::app_identity::ExtensionAppId;
use nessa_workspace_windows::{CardBody, Mark, MarkKind, ScreenShown, ScreenSpot};
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const COPY: &str = "6ba7b811-9dad-41d1-80b4-00c04fd430c8";

const METHODS: [&str; 9] = [
    "sessions.create",
    "sessions.fork",
    "sessions.setProfile",
    "sessions.send",
    "sessions.steer",
    "turns.stop",
    "sessions.getReceipt",
    "sessions.addNote",
    "sessions.getNote",
];

struct Setup {
    area: SendingArea,
    door: Arc<StandInDoor>,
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

fn setup(door: StandInDoor, standings: Standings) -> Setup {
    let door = Arc::new(door);
    let (kept, times) = (Arc::new(KeptSending::default()), StandInTimes::default());
    Setup {
        area: SendingArea {
            set_aside: Arc::new(NothingSetAside),
            door: door.clone(),
            standings,
            teams: None,
            times: Arc::new(times.clone()) as Arc<dyn ReplyTimes>,
            chats: kept.clone(),
            turns: kept.clone(),
            notes: kept.clone(),
            saved: None,
        },
        door,
        times,
        kept,
    }
}

fn an_owner() -> Setup {
    let admin = standings(Ok(MembershipRole::Admin));
    setup(StandInDoor::default(), admin)
}

fn behind(door: StandInDoor) -> Setup {
    let admin = standings(Ok(MembershipRole::Admin));
    setup(door, admin)
}

fn me() -> Caller {
    owner(person("person", "org"))
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

fn with(chat: &str, more: Value) -> Value {
    let mut params = json!({ "sessionId": chat, "requestId": "request" });
    let given = params.as_object_mut().unwrap();
    given.extend(more.as_object().unwrap().clone());
    params
}

fn about(chat: &str, more: Value) -> Value {
    let mut params = json!({ "sessionId": chat, "ofRequestId": "request" });
    let given = params.as_object_mut().unwrap();
    given.extend(more.as_object().unwrap().clone());
    params
}

fn says(text: &str) -> Value {
    json!({ "turnId": "turn", "text": text, "attachments": [], "files": [] })
}

async fn call_as(
    area: &SendingArea,
    caller: &Caller,
    method: &str,
    chat: &str,
) -> Result<Value, Said> {
    let turn = || with(chat, json!({ "turnId": "turn" }));
    match method {
        "sessions.create" => ask::<SessionsCreate>(area, caller, with(chat, json!({}))).await,
        "sessions.fork" => {
            let source = json!({ "sourceSessionId": CHAT });
            ask::<SessionsFork>(area, caller, with(chat, source)).await
        }
        "sessions.setProfile" => {
            let profile = json!({ "profileId": "pf_abcdefghij" });
            ask::<SessionsSetProfile>(area, caller, with(chat, profile)).await
        }
        "sessions.send" => ask::<SessionsSend>(area, caller, with(chat, says("hello"))).await,
        "sessions.steer" => ask::<SessionsSteer>(area, caller, with(chat, says("hello"))).await,
        "turns.stop" => ask::<TurnsStop>(area, caller, turn()).await,
        "sessions.getReceipt" => {
            let stop = json!({ "operation": "stop", "turnId": "turn" });
            ask::<SessionsGetReceipt>(area, caller, about(chat, stop)).await
        }
        "sessions.addNote" => {
            let note = json!({ "text": "look", "delivery": "next_turn" });
            ask::<SessionsAddNote>(area, caller, with(chat, note)).await
        }
        _ => ask::<SessionsGetNote>(area, caller, about(chat, json!({}))).await,
    }
}

async fn call(area: &SendingArea, method: &str, chat: &str) -> Result<Value, Said> {
    call_as(area, &me(), method, chat).await
}

async fn receipt(area: &SendingArea, asked: Value) -> Result<Value, Said> {
    ask::<SessionsGetReceipt>(area, &me(), about(CHAT, asked)).await
}

fn nothing(code: &'static str) -> Said {
    (Happened::Nothing, code, None)
}

#[tokio::test]
async fn spec_sessarea_081_a_chat_is_made_and_its_receipt_is_found() {
    let setup = an_owner();
    let made = json!({ "sessionId": CHAT });
    let ready = json!({ "found": true, "ofRequestId": "request", "stage": "ready" });

    assert_eq!(call(&setup.area, "sessions.create", CHAT).await, Ok(made));
    assert_eq!(
        receipt(&setup.area, json!({ "operation": "create" })).await,
        Ok(ready)
    );
    let copied = call(&setup.area, "sessions.fork", COPY).await;
    assert_eq!(copied, Ok(json!({ "sessionId": COPY })));
    assert_eq!(setup.door.read(), [chat()]);
    let copy = setup
        .kept
        .chat(&ConversationId::new(COPY).unwrap())
        .unwrap();
    assert_eq!(copy.from.unwrap().source, chat());

    let profile = call(&setup.area, "sessions.setProfile", CHAT).await;
    assert_eq!(
        profile,
        Ok(json!({ "requestId": "request", "applied": true }))
    );
}

#[tokio::test]
async fn spec_sessarea_081_a_chat_that_may_not_be_read_is_not_copied() {
    let setup = behind(StandInDoor::hiding(Shut::Because("session_not_found")));
    assert_eq!(
        call(&setup.area, "sessions.fork", COPY).await,
        Err(nothing("session_not_found"))
    );
    assert!(setup
        .kept
        .chat(&ConversationId::new(COPY).unwrap())
        .is_none());
}

#[tokio::test]
async fn spec_sessarea_082_a_turn_is_sent_stopped_and_looked_up() {
    let setup = an_owner();
    call(&setup.area, "sessions.create", CHAT).await.unwrap();

    assert_eq!(
        call(&setup.area, "sessions.send", CHAT).await,
        Ok(json!({ "turnId": "turn", "disposition": "queued" }))
    );
    assert_eq!(setup.times.queued(), [(chat(), "turn".to_owned())]);
    let sent = setup.kept.chat(&chat()).unwrap();
    let [turn] = &sent.turns.values().collect::<Vec<_>>()[..] else {
        panic!("one turn")
    };
    assert!(turn.offers_remember && !turn.steers);
    assert_eq!(turn.message.text, "hello");
    assert_eq!(turn.message.sent_from.as_ref().unwrap().client, "stand-in");

    let settled = |outcome: &str| json!({ "found": true, "ofRequestId": "request", "stage": "settled", "outcome": outcome });
    let missing = json!({ "operation": "steer", "turnId": "other", "text": "hello" });
    assert_eq!(
        receipt(&setup.area, missing).await,
        Err(nothing("request_reused"))
    );
    assert_eq!(
        call(&setup.area, "turns.stop", CHAT).await,
        Ok(json!({ "requestId": "request", "stage": "settled", "outcome": "already_final" }))
    );
    assert_eq!(
        call(&setup.area, "sessions.getReceipt", CHAT).await,
        Ok(settled("already_final"))
    );
    let none = about(
        CHAT,
        json!({ "operation": "stop", "turnId": "turn", "ofRequestId": "no" }),
    );
    assert_eq!(
        ask::<SessionsGetReceipt>(&setup.area, &me(), none).await,
        Ok(json!({ "found": false, "ofRequestId": "no" }))
    );
}

async fn said_in(area: &SendingArea, caller: &Caller, more: Value) {
    let mut params = says("hello");
    let given = params.as_object_mut().unwrap();
    given.extend(more.as_object().unwrap().clone());
    let sent = ask::<SessionsSend>(area, caller, with(CHAT, params)).await;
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
    call(&setup.area, "sessions.create", CHAT).await.unwrap();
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
async fn spec_sessarea_082_a_turn_keeps_the_button_it_pressed() {
    let setup = an_owner();
    call(&setup.area, "sessions.create", CHAT).await.unwrap();
    let view = "0123456789abcdef0123456789abcdef";
    for (wrong, value) in [
        ("viewId", "0123"),
        ("version", "0.0"),
        ("version", "01.0"),
        ("action", ""),
    ] {
        let mut press = json!({ "viewId": view, "version": "2.1", "action": "send" });
        press[wrong] = json!(value);
        let mut params = says("Send it.");
        params["press"] = press;
        let sent = ask::<SessionsSend>(&setup.area, &me(), with(CHAT, params)).await;
        assert!(sent.is_err(), "{wrong} {value}");
    }
    let pressed = json!({ "viewId": view, "version": "2.1", "action": "send" });
    said_in(&setup.area, &me(), json!({ "press": pressed })).await;
    let press = message(&setup).press.unwrap();
    assert_eq!(press.view().to_string(), view);
    assert_eq!(press.version().to_string(), "2.1");
    assert_eq!(press.action(), "send");
}

#[tokio::test]
async fn spec_onscreen_039_a_turn_keeps_what_is_on_the_screen() {
    let setup = an_owner();
    call(&setup.area, "sessions.create", CHAT).await.unwrap();
    let on_screen = |shown: Value| json!({ "app": "Notes", "reach": "point", "shown": shown });
    let mark = json!({
        "kind": "arrow",
        "from": { "x": 0, "y": 20 },
        "to": { "x": 1000, "y": 40 },
        "label": "Here",
    });
    let all = json!({
        "text": "This one.",
        "body": "question",
        "at": { "x": 8, "y": 9 },
        "marks": [mark],
        "step": 2,
        "guess": 3,
    });
    for (wrong, value) in [
        ("at", json!({ "x": 1001, "y": 9 })),
        ("step", json!(u64::MAX)),
        ("step", json!(0)),
        ("step", json!(9)),
        ("guess", json!(1601)),
    ] {
        let mut shown = all.clone();
        shown[wrong] = value;
        let mut params = says("And now?");
        params["screen"] = on_screen(shown);
        let sent = ask::<SessionsSend>(&setup.area, &me(), with(CHAT, params)).await;
        assert!(sent.is_err(), "{wrong}");
    }
    let mut screen = on_screen(all);
    screen["missed"] = json!(["dance"]);
    said_in(&setup.area, &me(), json!({ "screen": screen })).await;
    assert_eq!(message(&setup).screen.unwrap().missed, ["dance"]);
    let spot = |x, y| ScreenSpot { x, y };
    assert_eq!(
        message(&setup).screen.unwrap().shown,
        Some(ScreenShown {
            text: "This one.".to_owned(),
            body: Some(CardBody::Question),
            at: Some(spot(8, 9)),
            marks: vec![Mark {
                kind: MarkKind::Arrow,
                from: spot(0, 20),
                to: spot(1000, 40),
                label: Some("Here".to_owned()),
            }],
            step: Some(2),
            guess: Some(3),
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
        call(&setup.area, "sessions.create", CHAT).await.unwrap();
        let from = owner_using(client, person("person", "org"));
        said_in(&setup.area, &from, spoken).await;
        assert_eq!(message(&setup).sent_from, kept);
    }
}

#[tokio::test]
async fn spec_sessarea_082_a_steered_turn_is_not_timed() {
    let setup = an_owner();
    call(&setup.area, "sessions.create", CHAT).await.unwrap();
    call(&setup.area, "sessions.steer", CHAT).await.unwrap();
    assert_eq!(setup.times.queued(), []);
    let kept = setup.kept.chat(&chat()).unwrap();
    assert!(kept.turns.values().all(|turn| turn.steers));
}

#[tokio::test]
async fn spec_sessarea_083_only_an_owner_is_offered_to_be_remembered() {
    for (role, offered) in [
        (Ok(MembershipRole::Admin), true),
        (Ok(MembershipRole::Member), false),
        (Err(AccessError::Unavailable), false),
    ] {
        let door = StandInDoor::default();
        let setup = setup(door, standings(role));
        call(&setup.area, "sessions.create", CHAT).await.unwrap();
        call(&setup.area, "sessions.send", CHAT).await.unwrap();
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
    call(&setup.area, "sessions.create", CHAT).await.unwrap();
    let left = json!({
        "requestId": "request",
        "messageId": "note-1",
        "acceptedAtMs": 7,
        "deliveryState": "pending",
    });
    let found = json!({
        "found": true,
        "ofRequestId": "request",
        "messageId": "note-1",
        "acceptedAtMs": 7,
        "deliveryState": "pending",
    });

    assert_eq!(call(&setup.area, "sessions.addNote", CHAT).await, Ok(left));
    assert_eq!(call(&setup.area, "sessions.getNote", CHAT).await, Ok(found));
    let none = json!({ "sessionId": CHAT, "ofRequestId": "never" });
    assert_eq!(
        ask::<SessionsGetNote>(&setup.area, &me(), none).await,
        Ok(json!({ "found": false, "ofRequestId": "never" }))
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
    for method in ["sessions.send", "turns.stop", "sessions.addNote"] {
        for admitted_as in [AdmittedAs::Owner, share.clone(), grant.clone()] {
            let (setup, caller) = starts(admitted_as.clone());
            let refused = call_as(&setup.area, &caller, method, CHAT).await;
            assert_eq!(refused, Err(nothing("session_not_found")));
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
        assert_eq!(refused, Err(nothing("not_allowed")), "{method}");
        assert_eq!(setup.kept.commands(), []);
    }
}

#[tokio::test]
async fn spec_sessarea_086_the_door_is_asked_once_and_names_the_method() {
    for method in METHODS {
        for (why, code) in [
            (Shut::NotAllowed, "not_allowed"),
            (Shut::Because("session_deleted"), "session_deleted"),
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
        let mut asked = json!({ "operation": "stop", "turnId": "turn" });
        let given = asked.as_object_mut().unwrap();
        given.extend(more.as_object().unwrap().clone());
        asked
    };
    for asked in [
        json!({ "operation": "create", "turnId": "turn" }),
        json!({ "operation": "create", "text": "hello" }),
        json!({ "operation": "submit", "turnId": "turn" }),
        json!({ "operation": "submit", "text": "hello" }),
        json!({ "operation": "submit", "turnId": "turn", "text": "hello", "model": "m" }),
        json!({ "operation": "stop" }),
        stop(json!({ "text": "hello" })),
        stop(json!({ "agent": "claude" })),
        stop(json!({ "returnsAsk": true })),
    ] {
        assert_eq!(receipt(area, asked.clone()).await, invalid(), "{asked}");
    }
    let nowhere = with(CHAT, json!({ "projectId": "no project" }));
    assert_eq!(ask::<SessionsCreate>(area, &me(), nowhere).await, invalid());
    let from_nothing = with(CHAT, json!({ "base": { "ownCopy": false } }));
    let from_nothing = ask::<SessionsCreate>(area, &me(), from_nothing).await;
    assert_eq!(from_nothing, invalid());
    let source = with(COPY, json!({ "sourceSessionId": "no id" }));
    assert_eq!(ask::<SessionsFork>(area, &me(), source).await, invalid());
    let untitled = json!({ "sourceSessionId": CHAT, "title": " " });
    let untitled = ask::<SessionsFork>(area, &me(), with(COPY, untitled)).await;
    assert_eq!(untitled, invalid());
    let mut unknown = says("hello");
    unknown["ifSelection"] = json!({ "agent": "No agent", "model": "m" });
    let unknown = ask::<SessionsSend>(area, &me(), with(CHAT, unknown)).await;
    assert_eq!(unknown, invalid());
    assert!(setup.kept.chat(&chat()).is_none());
}

#[tokio::test]
async fn spec_threadbranch_005_the_first_words_of_a_new_chat() {
    let setup = an_owner();
    let base = json!({ "ownCopy": true, "about": "Fix the login: v42" });
    let asked = with(CHAT, json!({ "base": base }));
    ask::<SessionsCreate>(&setup.area, &me(), asked)
        .await
        .expect("made");
    let about = setup.kept.chat(&chat()).expect("a chat").about;
    assert_eq!(about, BranchWords::of("fix the login"));
    assert!(about.is_some());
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
            E::Closed,
            E::not_started(&AgentError::AgentUnavailable),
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
            E::IdTaken,
            E::Unresolved,
        ]
    };
    let own = match method {
        "sessions.create" | "sessions.fork" => {
            [opening(), binding(), vec![E::ChannelNotFound]].concat()
        }
        "sessions.setProfile" => vec![E::ProfileNotUsable, E::IdempotencyConflict, E::Revoked],
        "sessions.send" | "sessions.steer" => [
            opening(),
            binding(),
            vec![
                E::Send(Arc::new(SendError::Unanswered)),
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
        "turns.stop" => [
            opening(),
            vec![
                E::IdTaken,
                E::Unresolved,
                E::RevokedAfterSave,
                E::UnavailableAfterSave,
            ],
        ]
        .concat(),
        "sessions.getReceipt" => vec![E::IdTaken, E::Unresolved],
        "sessions.addNote" => [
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
    for method in ["sessions.create", "sessions.send", "turns.stop"] {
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
        set_aside: Arc::new(NothingSetAside),
        door: Arc::new(StandInDoor::default()),
        standings: standings(Ok(MembershipRole::Admin)),
        teams: None,
        times: Arc::new(StandInTimes::default()),
        chats: none.clone(),
        turns: none.clone(),
        notes: none,
        saved: None,
    };
    for method in METHODS {
        assert_eq!(
            call(&area, method, CHAT).await,
            Err(nothing("not_supported")),
            "{method}"
        );
    }
}

struct OnlyThePerson;

#[async_trait::async_trait]
impl SavedStartDoor for OnlyThePerson {
    async fn may_start(&self, caller: &Caller, _: &'static str) -> Result<(), SharedRefusal> {
        match caller.admitted_as() {
            AdmittedAs::Owner => Ok(()),
            _ => Err(SharedRefusal::NotAllowed),
        }
    }
}

#[tokio::test]
async fn spec_defs_013_only_the_person_starts_with_their_own() {
    let mut setup = an_owner();
    let asked = |skills: Value| with(CHAT, json!({ "startsWith": { "skills": skills } }));
    let review = || asked(json!([{ "name": "review", "version": 2 }]));
    let create = async |area: &SendingArea, caller: &Caller, asked| {
        ask::<SessionsCreate>(area, caller, asked).await
    };
    let without = create(&setup.area, &me(), review()).await;
    assert_eq!(without, Err(nothing("not_supported")));

    setup.area.saved = Some(Arc::new(OnlyThePerson));
    let app = admitted(
        person("person", "org"),
        AdmittedAs::App {
            app: ExtensionAppId::new("notes").unwrap(),
            person: PrincipalId::new("person").unwrap(),
            project: None,
        },
    );
    let refused = create(&setup.area, &app, review()).await;
    assert_eq!(refused, Err(nothing("not_allowed")));
    let receipt = json!({
        "operation": "create",
        "startsWith": { "skills": [{ "name": "review" }] },
    });
    let refused = ask::<SessionsGetReceipt>(&setup.area, &app, about(CHAT, receipt)).await;
    assert_eq!(refused, Err(nothing("not_allowed")));

    let twice = json!([{ "name": "review" }, { "name": "review", "version": 1 }]);
    for wrong in [
        json!([]),
        twice,
        json!([{ "name": "review", "version": 0 }]),
    ] {
        let refused = create(&setup.area, &me(), asked(wrong.clone())).await;
        assert_eq!(refused, Err(nothing("invalid_request")), "{wrong}");
    }
    assert!(create(&setup.area, &me(), review()).await.is_ok());
}

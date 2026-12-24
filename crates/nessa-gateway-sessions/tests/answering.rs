use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::permissions::{
    PermissionCaller, PermissionSelectionState, REMEMBER_ALLOW,
};
use nessa_auth::application::ports::AccessError;
use nessa_auth::domain::{MembershipRole, PrincipalId};
use nessa_contract_sessions::methods::{
    ConversationAnswer, ConversationAnswerQuestion, ConversationCancel,
    ConversationPermissionReview, ConversationQuestionReview,
};
use nessa_conversation::application::{
    error_code, AccessAction, ConversationCaller, ConversationError, ListedPermissionRule,
    RulePrincipal,
};
use nessa_gateway_frame::testing::{admitted, ask, owner, person, Happened, Said, SignedIn};
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_gateway_sessions::stand_ins::{
    AnswerCame, Asked as DoorAsked, KeptAnswers, PhoneAsked, StandInDoor, StandInPhone,
};
use nessa_gateway_sessions::{
    AnsweringArea, Asked, Beside, KeptRules, NoConversations, NotRun, RulesFailed, Shut, Standings,
};
use nessa_product_values::shapes::ConversationErrorCode as Code;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const TEXT: &[u8] = b"may it run?";

const METHODS: [&str; 5] = [
    "conversation.answer",
    "conversation.answerQuestion",
    "conversation.cancel",
    "conversation.permissionReview",
    "conversation.questionReview",
];

const COMMANDS: usize = 3;

struct Setup {
    area: AnsweringArea,
    door: Arc<StandInDoor>,
    phone: Arc<StandInPhone>,
    kept: Arc<KeptAnswers>,
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

fn key() -> String {
    "a".repeat(32)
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
    let kept = Arc::new(KeptAnswers::default());
    kept.ask("person", chat(), asked(), TEXT);
    Setup {
        area: AnsweringArea {
            door: door.clone(),
            phone: phone.clone(),
            standings,
            rules: None,
            reviews: kept.clone(),
            questions: kept.clone(),
        },
        door,
        phone,
        kept,
    }
}

fn asked() -> Asked {
    Asked {
        turn: "turn".to_owned(),
        id: "asks".to_owned(),
        key: key(),
    }
}

fn an_owner() -> Setup {
    behind(StandInDoor::default())
}

fn behind(door: StandInDoor) -> Setup {
    let admin = standings(Ok(MembershipRole::Admin));
    setup(door, StandInPhone::default(), admin)
}

fn me() -> Caller {
    owner(person("person", "org"))
}

fn nothing(code: &'static str) -> Said {
    (Happened::Nothing, code, None)
}

fn about(chat: &str, key: &str, more: Value) -> Value {
    let mut params = json!({
        "conversationId": chat,
        "requestId": "request",
        "executionId": "turn",
        "permissionId": "asks",
        "questionId": "asks",
        "review": key,
        "question": key,
    });
    let given = params.as_object_mut().unwrap();
    given.extend(more.as_object().unwrap().clone());
    params
}

async fn call_with(
    area: &AnsweringArea,
    caller: &Caller,
    method: &str,
    params: Value,
) -> Result<Value, Said> {
    let mut params = params;
    let given = params.as_object_mut().unwrap();
    let (unknown, more): (&[&str], _) = match method {
        "conversation.answer" => (&["questionId", "question"], json!({ "optionId": "allow" })),
        "conversation.answerQuestion" => (&["permissionId", "review"], json!({})),
        "conversation.cancel" => (&["questionId", "question"], json!({ "reason": "not now" })),
        "conversation.permissionReview" => (
            &[
                "requestId",
                "executionId",
                "permissionId",
                "questionId",
                "question",
            ],
            json!({ "offset": 0, "maxBytes": 32_768 }),
        ),
        _ => (
            &[
                "requestId",
                "executionId",
                "permissionId",
                "questionId",
                "review",
            ],
            json!({ "offset": 0, "maxBytes": 32_768 }),
        ),
    };
    for unknown in unknown {
        given.remove(*unknown);
    }
    for (name, value) in more.as_object().unwrap() {
        given.entry(name.clone()).or_insert_with(|| value.clone());
    }
    match method {
        "conversation.answer" => ask::<ConversationAnswer>(area, caller, params).await,
        "conversation.answerQuestion" => {
            ask::<ConversationAnswerQuestion>(area, caller, params).await
        }
        "conversation.cancel" => ask::<ConversationCancel>(area, caller, params).await,
        "conversation.permissionReview" => {
            ask::<ConversationPermissionReview>(area, caller, params).await
        }
        _ => ask::<ConversationQuestionReview>(area, caller, params).await,
    }
}

async fn call(area: &AnsweringArea, method: &str) -> Result<Value, Said> {
    call_with(area, &me(), method, about(CHAT, &key(), json!({}))).await
}

async fn choose(area: &AnsweringArea, option: &str) -> Result<Value, Said> {
    let option = json!({ "optionId": option });
    let params = about(CHAT, &key(), option);
    call_with(area, &me(), "conversation.answer", params).await
}

#[tokio::test]
async fn spec_sessarea_090_an_answer_reaches_what_was_asked() {
    for (method, came) in [
        (
            "conversation.answer",
            AnswerCame::Chosen("allow".to_owned(), PermissionCaller::Grant),
        ),
        ("conversation.answerQuestion", AnswerCame::Said(None)),
        (
            "conversation.cancel",
            AnswerCame::Cancelled("not now".to_owned()),
        ),
    ] {
        let setup = an_owner();
        assert_eq!(
            call(&setup.area, method).await,
            Ok(json!({ "requestId": "request", "applied": true }))
        );
        let [(by, about, how)] = &setup.kept.came()[..] else {
            panic!("{method} comes once")
        };
        assert_eq!((about, how), (&asked(), &came));
        assert_eq!(by.by.action_id, "request");
        assert_eq!(setup.phone.asked(), []);
        assert_eq!(
            call(&setup.area, method).await,
            Err(nothing("stale_permission")),
            "{method} twice"
        );
    }
}

#[tokio::test]
async fn spec_sessarea_090_what_a_question_was_answered_is_kept() {
    let setup = an_owner();
    let choices = json!({ "choices": [
        { "key": "one", "values": ["a", "b"] },
        { "key": "two", "values": [], "ownWords": "mine" },
    ] });
    let params = about(CHAT, &key(), choices);
    call_with(&setup.area, &me(), "conversation.answerQuestion", params)
        .await
        .unwrap();
    let said = vec!["one=a+b".to_owned(), "two=mine".to_owned()];
    assert_eq!(setup.kept.came()[0].2, AnswerCame::Said(Some(said)));
}

#[tokio::test]
async fn spec_sessarea_090_what_was_asked_is_shown_in_parts() {
    let setup = an_owner();
    for method in &METHODS[COMMANDS..] {
        let whole = json!({ "offset": 0, "totalBytes": 11, "data": STANDARD.encode(TEXT) });
        assert_eq!(call(&setup.area, method).await, Ok(whole));
        let part = about(CHAT, &key(), json!({ "offset": 4, "maxBytes": 2 }));
        let shown = json!({ "offset": 4, "totalBytes": 11, "data": STANDARD.encode(b"it") });
        let part = call_with(&setup.area, &me(), method, part).await;
        assert_eq!(part, Ok(shown));
        for most in [0, 32_769] {
            let range = about(CHAT, &key(), json!({ "maxBytes": most }));
            let refused = call_with(&setup.area, &me(), method, range).await;
            assert_eq!(refused, Err(nothing("invalid_request")), "{most}");
        }
    }
}

struct Rules(Result<(), RulesFailed>);

impl KeptRules for Rules {
    fn may_remember(&self, _: RulePrincipal) -> Result<(), RulesFailed> {
        self.0
    }

    fn list(&self, _: RulePrincipal) -> Result<Vec<ListedPermissionRule>, RulesFailed> {
        unreachable!("an answer lists no rules")
    }

    fn revoke(
        &self,
        _: &str,
        _: RulePrincipal,
        _: &ConversationCaller,
    ) -> Result<bool, RulesFailed> {
        unreachable!("an answer revokes no rule")
    }
}

#[tokio::test]
async fn spec_sessarea_091_a_choice_to_be_remembered_names_who_made_it() {
    for (role, standing) in [
        (MembershipRole::Admin, PermissionCaller::Owner),
        (MembershipRole::Member, PermissionCaller::Grant),
    ] {
        let (door, phone) = (StandInDoor::default(), StandInPhone::default());
        let setup = setup(door, phone, standings(Ok(role)));
        choose(&setup.area, REMEMBER_ALLOW).await.unwrap();
        let came = AnswerCame::Chosen(REMEMBER_ALLOW.to_owned(), standing);
        assert_eq!(setup.kept.came()[0].2, came);
        assert_eq!(setup.phone.asked(), [PhoneAsked::Remember]);
    }
}

#[tokio::test]
async fn spec_sessarea_091_a_choice_that_may_not_be_remembered_answers_nothing() {
    let admin = || Ok(MembershipRole::Admin);
    let away = StandInPhone::forbidding(Shut::NotAllowed);
    let here = StandInPhone::default;
    for (phone, role, rules, code) in [
        (away, admin(), None, "forbidden"),
        (
            here(),
            Err(AccessError::Unavailable),
            None,
            "temporarily_unavailable",
        ),
        (
            here(),
            Err(AccessError::CredentialRevoked),
            None,
            "unauthorized",
        ),
        (here(), admin(), Some(RulesFailed::NotAllowed), "forbidden"),
        (
            here(),
            admin(),
            Some(RulesFailed::Unavailable),
            "temporarily_unavailable",
        ),
    ] {
        let mut setup = setup(StandInDoor::default(), phone, standings(role));
        setup.area.rules = rules.map(|failed| Arc::new(Rules(Err(failed))) as Arc<dyn KeptRules>);
        assert_eq!(
            choose(&setup.area, REMEMBER_ALLOW).await,
            Err(nothing(code))
        );
        assert_eq!(setup.kept.came(), []);
    }
}

#[tokio::test]
async fn spec_sessarea_091_an_answer_for_this_once_asks_nobody_who_they_are() {
    let unreadable = standings(Err(AccessError::Unavailable));
    let phone = StandInPhone::forbidding(Shut::NotAllowed);
    let mut setup = setup(StandInDoor::default(), phone, unreadable);
    setup.area.rules = Some(Arc::new(Rules(Err(RulesFailed::NotAllowed))));
    choose(&setup.area, "allow").await.unwrap();
    assert_eq!(setup.phone.asked(), []);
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
        ] {
            let setup = behind(StandInDoor::shut(why));
            assert_eq!(call(&setup.area, method).await, Err(nothing(code)));
            let request_id = if METHODS[..COMMANDS].contains(&method) {
                "request"
            } else {
                "frame"
            };
            assert_eq!(
                setup.door.asked(),
                [DoorAsked {
                    method,
                    principal: "person".to_owned(),
                    chat: chat(),
                    request_id: request_id.to_owned(),
                    when_deleted: AccessAction::Act,
                }]
            );
            assert_eq!(setup.kept.came(), []);
        }
    }
}

#[tokio::test]
async fn spec_sessarea_086_an_answer_keeps_who_gave_it_apart_from_whose_chat_it_is() {
    let door = StandInDoor::opening_as(PrincipalId::new("another").unwrap());
    let setup = behind(door);
    setup.kept.ask("another", chat(), asked(), TEXT);
    let share = AdmittedAs::Share {
        person: "guest".to_owned(),
    };
    let caller = admitted(person("person", "org"), share);
    let params = about(CHAT, &key(), json!({}));
    call_with(&setup.area, &caller, "conversation.answer", params)
        .await
        .unwrap();
    let came = setup.kept.came();
    assert_eq!(came[0].0.chat.acting.principal_id.as_str(), "another");
    assert_eq!(came[0].0.by.principal_id.as_str(), "person");
    assert!(format!("{:?}", came[0].0.started).contains("guest"));
}

#[tokio::test]
async fn spec_sessarea_087_a_malformed_request_reaches_nothing() {
    for method in METHODS {
        let setup = an_owner();
        for params in [
            about("no id", &key(), json!({})),
            about(CHAT, "short", json!({})),
            about(CHAT, &"A".repeat(32), json!({})),
        ] {
            let refused = call_with(&setup.area, &me(), method, params).await;
            assert_eq!(refused, Err(nothing("invalid_request")), "{method}");
        }
        assert_eq!(setup.kept.came(), []);
    }
}

fn may_meet(method: &str) -> Vec<ConversationError> {
    use ConversationError as E;
    let every = vec![
        E::NotFound,
        E::Deleted,
        E::Metadata,
        E::PlacementUnreadable,
        E::DeferredSourceUnavailable,
        E::DeferredSourceChanged,
        E::RevisionChanged,
        E::Agent(AgentError::StalePermission),
        E::Agent(AgentError::Closed),
    ];
    let own = if METHODS[..COMMANDS].contains(&method) {
        vec![E::Audit, E::Agent(AgentError::AgentUnavailable)]
    } else {
        Vec::new()
    };
    [every, own].concat()
}

#[tokio::test]
async fn spec_sessarea_088_what_the_service_may_meet_is_listed() {
    for method in METHODS {
        for error in may_meet(method) {
            let code = error_code(&error);
            let setup = an_owner();
            setup.kept.next(NotRun {
                code,
                applied: Applied::Unknown,
                beside: None,
            });
            let said = (Happened::Unknown, code.as_str(), None);
            let refused = call(&setup.area, method).await;
            assert_eq!(refused, Err(said), "{method}: {error:?}");
        }
    }
}

#[tokio::test]
async fn spec_sessarea_088_a_refused_answer_says_whether_the_choice_is_spent() {
    for (state, said) in [
        (PermissionSelectionState::Pending, "pending"),
        (PermissionSelectionState::Consumed, "consumed"),
        (PermissionSelectionState::Unknown, "unknown"),
    ] {
        let setup = an_owner();
        setup.kept.next(NotRun {
            code: Code::StalePermission,
            applied: Applied::No,
            beside: Some(Beside::Permission(state)),
        });
        let details = Some(json!({ "selectionState": said }));
        assert_eq!(
            call(&setup.area, "conversation.answer").await,
            Err((Happened::Nothing, "stale_permission", details))
        );
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_answering() {
    let mut setup = an_owner();
    setup.area.reviews = Arc::new(NoConversations);
    setup.area.questions = Arc::new(NoConversations);
    for method in METHODS {
        assert_eq!(
            call(&setup.area, method).await,
            Err(nothing("conversations_not_configured")),
            "{method}"
        );
    }
}

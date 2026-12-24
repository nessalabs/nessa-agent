use std::sync::Arc;

use nessa_contract_sessions::methods::{
    DecisionsDeleteHelperNote, DecisionsExplain, DecisionsGetHelper, DecisionsGetHelperQueue,
    DecisionsGetOverview, DecisionsListSettled, DecisionsSetAutoPick, DecisionsSetHelper,
    DecisionsShowAnyway, SessionsListDecisions,
};
use nessa_conversation::application::{AccessAction, ConversationCaller};
use nessa_gateway_frame::{Caller, Refused};
use nessa_gateway_sessions::contract_tests::an_ask;
use nessa_gateway_sessions::stand_ins::{Asked, BookFault, Came, KeptDecisionBook, StandInDoor};
use nessa_gateway_sessions::{DecisionsArea, NoConversations, Shut};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

#[path = "support/calling.rs"]
mod calling;

use calling::{because, call, caller, invalid, unknown, Told};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const QUIET: &str = "00000000-0000-4000-8000-0000000000aa";
const NOTE: &str = "note_1";

const READS: [&str; 5] = [
    "sessions.listDecisions",
    "decisions.listSettled",
    "decisions.getOverview",
    "decisions.getHelper",
    "decisions.getHelperQueue",
];
const CHANGES: [&str; 5] = [
    "decisions.setAutoPick",
    "decisions.explain",
    "decisions.setHelper",
    "decisions.showAnyway",
    "decisions.deleteHelperNote",
];

struct Setup {
    area: DecisionsArea,
    door: Arc<StandInDoor>,
    book: Arc<KeptDecisionBook>,
}

fn themselves(caller: &Caller) -> ConversationCaller {
    ConversationCaller {
        organization_id: caller.organization().clone(),
        principal_id: caller.principal().clone(),
        surface_id: caller.credential().as_str().to_owned(),
        action_id: caller.frame().to_owned(),
        person: None,
    }
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

fn quiet() -> ConversationId {
    ConversationId::new(QUIET).unwrap()
}

fn id(key: char) -> String {
    key.to_string().repeat(32)
}

fn setup(door: StandInDoor) -> Setup {
    let door = Arc::new(door);
    let book = Arc::new(KeptDecisionBook::default());
    let by = themselves(&caller("person"));
    for (key, came) in [
        ('1', Came::Waiting),
        ('2', Came::Answered),
        ('3', Came::SentBackByHelper),
    ] {
        let sent_back = came == Came::SentBackByHelper;
        let chat = if sent_back { quiet() } else { chat() };
        book.put(&by, &chat, an_ask(&by, key, true), came);
    }
    book.put_note(&by, NOTE);
    Setup {
        area: DecisionsArea {
            door: door.clone(),
            chats: book.clone(),
            history: book.clone(),
            helper: book.clone(),
        },
        door,
        book,
    }
}

async fn ask(area: &DecisionsArea, method: &str, caller: &Caller, params: Value) -> Told {
    match method {
        "sessions.listDecisions" => call::<SessionsListDecisions>(area, caller, params).await,
        "decisions.setAutoPick" => call::<DecisionsSetAutoPick>(area, caller, params).await,
        "decisions.listSettled" => call::<DecisionsListSettled>(area, caller, params).await,
        "decisions.getOverview" => call::<DecisionsGetOverview>(area, caller, params).await,
        "decisions.explain" => call::<DecisionsExplain>(area, caller, params).await,
        "decisions.getHelper" => call::<DecisionsGetHelper>(area, caller, params).await,
        "decisions.setHelper" => call::<DecisionsSetHelper>(area, caller, params).await,
        "decisions.getHelperQueue" => call::<DecisionsGetHelperQueue>(area, caller, params).await,
        "decisions.showAnyway" => call::<DecisionsShowAnyway>(area, caller, params).await,
        "decisions.deleteHelperNote" => {
            call::<DecisionsDeleteHelperNote>(area, caller, params).await
        }
        other => panic!("{other} is not this area's"),
    }
}

fn good(method: &str) -> Value {
    match method {
        "sessions.listDecisions" => json!({ "sessionId": CHAT }),
        "decisions.setAutoPick" => {
            json!({ "sessionId": CHAT, "askId": id('1'), "paused": true })
        }
        "decisions.explain" => json!({ "askId": id('2'), "reason": "Still called." }),
        "decisions.setHelper" => json!({
            "change": { "kind": "set", "key": "screen", "value": false },
            "ifRevision": 1,
        }),
        "decisions.showAnyway" => json!({ "sessionId": QUIET, "askId": id('3') }),
        "decisions.deleteHelperNote" => json!({ "noteId": NOTE }),
        _ => json!({}),
    }
}

async fn as_person(setup: &Setup, method: &str, params: Value) -> Told {
    ask(&setup.area, method, &caller("person"), params).await
}

fn ask_ids(rows: &Value) -> Vec<&str> {
    let rows = rows.as_array().unwrap().iter();
    rows.map(|row| row["askId"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn spec_sessarea_024_a_chat_tells_what_it_asked() {
    let setup = setup(StandInDoor::default());
    let by = themselves(&caller("person"));
    let ask = an_ask(&by, '5', true);
    setup.book.put(&by, &chat(), ask, Came::SentBackByHelper);
    let told = as_person(&setup, "sessions.listDecisions", good(READS[0])).await;
    let told = told.unwrap();
    assert_eq!(told["complete"], true);
    let decisions = told["items"].as_array().unwrap();
    let states: Vec<_> = decisions
        .iter()
        .map(|decision| {
            (
                decision["ask"]["askId"].as_str().unwrap().to_owned(),
                decision["outcome"]["state"].as_str(),
                decision["canShowAnyway"].as_bool(),
            )
        })
        .collect();
    assert_eq!(
        states,
        [
            (id('5'), Some("returned"), Some(true)),
            (id('2'), Some("decided"), None),
            (id('1'), None, None),
        ]
    );
}

#[tokio::test]
async fn spec_sessarea_024_a_pause_is_told_once() {
    let setup = setup(StandInDoor::default());
    for (paused, applied) in [(true, true), (true, false), (false, true)] {
        let params = json!({ "sessionId": CHAT, "askId": id('1'), "paused": paused });
        let told = as_person(&setup, "decisions.setAutoPick", params).await;
        assert_eq!(told, Ok(json!({ "applied": applied })));
    }
}

#[tokio::test]
async fn spec_sessarea_024_the_door_is_asked_about_the_chat() {
    let setup = setup(StandInDoor::default());
    for method in ["sessions.listDecisions", "decisions.setAutoPick"] {
        as_person(&setup, method, good(method)).await.unwrap();
        let asked = Asked {
            method,
            principal: "person".to_owned(),
            chat: chat(),
            request_id: caller("person").frame().to_owned(),
            when_deleted: AccessAction::Act,
        };
        assert_eq!(setup.door.asked().last(), Some(&asked));
    }
}

#[tokio::test]
async fn spec_sessarea_024_who_the_door_lets_in_acts() {
    let owner = themselves(&caller("person")).principal_id;
    let setup = setup(StandInDoor::opening_as(owner.clone()));
    let guest = caller("guest");
    let read = ask(&setup.area, READS[0], &guest, good(READS[0])).await;
    assert_eq!(read.unwrap()["items"].as_array().unwrap().len(), 2);
    let paused = ask(&setup.area, CHANGES[0], &guest, good(CHANGES[0])).await;
    assert_eq!(paused, Ok(json!({ "applied": true })));
    assert_eq!(setup.book.changed_by()[0].principal_id, owner);
}

#[tokio::test]
async fn spec_sessarea_024_a_shut_door() {
    for (why, refusal) in [
        (Shut::NotAllowed, Refused::Shared(SharedRefusal::NotAllowed)),
        (
            Shut::Because("session_not_found"),
            Refused::Because(Code::SessionNotFound),
        ),
    ] {
        let setup = setup(StandInDoor::shut(why));
        for method in ["sessions.listDecisions", "decisions.setAutoPick"] {
            let told = as_person(&setup, method, good(method)).await;
            assert_eq!(told, Err(refusal.clone()), "{method}");
        }
        assert!(setup.book.changed_by().is_empty());
    }
}

#[tokio::test]
async fn spec_sessarea_025_the_log_is_told_newest_first() {
    let setup = setup(StandInDoor::default());
    let whole = as_person(&setup, "decisions.listSettled", json!({}))
        .await
        .unwrap();
    assert_eq!(ask_ids(&whole["items"]), [id('3'), id('2'), id('1')]);
    assert!(whole.get("next").is_none());

    let params = json!({ "projectId": "default", "limit": 1 });
    let first = as_person(&setup, "decisions.listSettled", params)
        .await
        .unwrap();
    assert_eq!(ask_ids(&first["items"]), [id('3')]);
    let params = json!({ "after": first["next"], "limit": 5 });
    let rest = as_person(&setup, "decisions.listSettled", params)
        .await
        .unwrap();
    assert_eq!(ask_ids(&rest["items"]), [id('2'), id('1')]);

    let params = json!({ "projectId": "ch_bbbbbbbbbb" });
    let other = as_person(&setup, "decisions.listSettled", params)
        .await
        .unwrap();
    assert!(ask_ids(&other["items"]).is_empty());
}

#[tokio::test]
async fn spec_sessarea_025_a_reason_is_told_back_and_kept() {
    let setup = setup(StandInDoor::default());
    let params = json!({ "sessionId": CHAT, "askId": id('2'), "reason": "Still called." });
    let told = as_person(&setup, "decisions.explain", params)
        .await
        .unwrap();
    assert_eq!(told["askId"], id('2'));
    assert_eq!(told["reason"], "Still called.");
    assert!(told["explainedAtMs"].is_u64());
    let log = as_person(&setup, "decisions.listSettled", json!({}))
        .await
        .unwrap();
    assert_eq!(log["items"][1]["reason"], "Still called.");
}

#[tokio::test]
async fn spec_sessarea_025_the_overview_is_told() {
    let setup = setup(StandInDoor::default());
    let params = json!({ "projectId": "default" });
    let told = as_person(&setup, "decisions.getOverview", params).await;
    let told = told.unwrap();
    assert_eq!(told["projectId"], "default");
    assert_eq!(told["totals"]["decided"], 1);
    assert_eq!(told["truncated"], false);
}

#[tokio::test]
async fn spec_sessarea_027_each_helper_change_is_made() {
    let easy = json!({
        "kind": "setEasyChoices",
        "easyChoices": "wait",
        "easyAfterSeconds": 120,
    });
    for (change, field, value) in [
        (
            json!({ "kind": "set", "key": "screen", "value": false }),
            "screen",
            json!(false),
        ),
        (
            json!({ "kind": "set", "key": "sendBack", "value": true }),
            "sendBack",
            json!(true),
        ),
        (
            json!({ "kind": "set", "key": "askWhy", "value": false }),
            "askWhy",
            json!(false),
        ),
        (
            json!({ "kind": "set", "key": "ruleQuestions", "value": false }),
            "ruleQuestions",
            json!(false),
        ),
        (easy, "easyAfterSeconds", json!(120)),
        (
            json!({ "kind": "setModel", "agent": "claude", "model": "test-model" }),
            "model",
            json!("test-model"),
        ),
    ] {
        let setup = setup(StandInDoor::default());
        let before = as_person(&setup, "decisions.getHelper", json!({})).await;
        let before = before.unwrap();
        assert_ne!(before["defaults"][field], value, "{change}");
        let params = json!({ "change": change, "ifRevision": before["revision"] });
        let told = as_person(&setup, "decisions.setHelper", params).await;
        let told = told.unwrap()["helper"].take();
        assert_eq!(told["defaults"][field], value, "{change}");
        assert_eq!(told["revision"], 2);
        let after = as_person(&setup, "decisions.getHelper", json!({})).await;
        assert_eq!(after, Ok(told));
    }
}

#[tokio::test]
async fn spec_sessarea_027_a_project_can_have_its_own() {
    let setup = setup(StandInDoor::default());
    for (kind, base, own) in [("own", 1, true), ("inherit", 2, false), ("own", 3, true)] {
        let params = json!({
            "projectId": "default",
            "change": { "kind": kind },
            "ifRevision": base,
        });
        let told = as_person(&setup, "decisions.setHelper", params).await;
        assert_eq!(told.unwrap()["helper"]["own"].is_object(), own, "{kind}");
    }
    let params = json!({
        "projectId": "default",
        "change": { "kind": "clearModel" },
        "ifRevision": 4,
    });
    let told = as_person(&setup, "decisions.setHelper", params).await;
    assert!(told.unwrap()["helper"]["own"].get("model").is_none());
}

#[tokio::test]
async fn spec_sessarea_027_a_change_that_makes_no_sense_is_refused() {
    let setup = setup(StandInDoor::default());
    for change in [
        json!({ "kind": "" }),
        json!({ "kind": "forget" }),
        json!({ "kind": "set" }),
        json!({ "kind": "set", "key": "screen" }),
        json!({ "kind": "set", "key": "other", "value": true }),
        json!({ "kind": "set", "key": "screen", "value": true, "model": "test-model" }),
        json!({ "kind": "setEasyChoices", "easyChoices": "wait" }),
        json!({ "kind": "setEasyChoices", "easyChoices": "other", "easyAfterSeconds": 120 }),
        json!({ "kind": "setEasyChoices", "easyChoices": "wait", "easyAfterSeconds": 1_u64 << 32 }),
        json!({ "kind": "setModel", "agent": "claude" }),
        json!({ "kind": "own", "value": true }),
        json!({ "kind": "inherit", "agent": "claude" }),
        json!({ "kind": "clearModel", "easyAfterSeconds": 120 }),
    ] {
        let params = json!({ "projectId": "default", "change": change, "ifRevision": 1 });
        let told = as_person(&setup, "decisions.setHelper", params.clone()).await;
        assert_eq!(told, invalid(), "{params}");
    }
    assert!(setup.book.changed_by().is_empty());
}

#[tokio::test]
async fn spec_sessarea_027_the_queue_and_showing_anyway() {
    let setup = setup(StandInDoor::default());
    let queue = as_person(&setup, "decisions.getHelperQueue", json!({})).await;
    let queue = queue.unwrap();
    assert_eq!(ask_ids(&queue["returned"]), [id('3')]);
    assert_eq!(queue["answered"], json!([]));
    assert_eq!(
        (&queue["screening"], &queue["truncated"]),
        (&json!(0), &json!(false))
    );

    let show = "decisions.showAnyway";
    let shown = as_person(&setup, show, good(show)).await.unwrap();
    assert_ne!(shown["ask"]["askId"], id('3'));
    assert_eq!(shown["ask"]["question"], "Keep the old endpoint?");
    assert_eq!(
        as_person(&setup, show, good(show)).await,
        because(Code::AskNotReturned)
    );
    let by = themselves(&caller("person"));
    let ask = an_ask(&by, '4', true);
    setup.book.put(&by, &quiet(), ask, Came::SentBackByHelper);
    let busy = json!({ "sessionId": QUIET, "askId": id('4') });
    assert_eq!(
        as_person(&setup, show, busy).await,
        because(Code::StalePermission)
    );
}

#[tokio::test]
async fn spec_sessarea_027_a_note_is_forgotten_once() {
    let setup = setup(StandInDoor::default());
    for deleted in [true, false] {
        let told = as_person(
            &setup,
            "decisions.deleteHelperNote",
            json!({ "noteId": NOTE }),
        )
        .await;
        assert_eq!(told, Ok(json!({ "deleted": deleted })));
    }
}

#[tokio::test]
async fn spec_sessarea_026_what_cannot_be_is_refused_before_anything_changes() {
    let bad = "not-an-id";
    for (method, params, told) in [
        (
            "sessions.listDecisions",
            json!({ "sessionId": bad }),
            invalid(),
        ),
        (
            "decisions.setAutoPick",
            json!({ "sessionId": bad, "askId": id('1'), "paused": true }),
            invalid(),
        ),
        (
            "decisions.listSettled",
            json!({ "after": "x" }),
            because(Code::InvalidRequest),
        ),
        (
            "decisions.listSettled",
            json!({ "limit": 0 }),
            because(Code::InvalidRequest),
        ),
        (
            "decisions.explain",
            json!({ "sessionId": bad, "askId": id('2'), "reason": "Why" }),
            invalid(),
        ),
        (
            "decisions.explain",
            json!({ "askId": id('1'), "reason": "Why" }),
            because(Code::AskNotSettled),
        ),
        (
            "decisions.explain",
            json!({ "askId": id('9'), "reason": "Why" }),
            because(Code::SessionNotFound),
        ),
        (
            "decisions.getHelper",
            json!({ "projectId": "ch_bbbbbbbbbb" }),
            because(Code::ProjectNotFound),
        ),
        (
            "decisions.setHelper",
            json!({ "change": { "kind": "clearModel" }, "ifRevision": 7 }),
            because(Code::RevisionMoved),
        ),
        (
            "decisions.getHelperQueue",
            json!({ "projectId": "ch_bbbbbbbbbb" }),
            because(Code::ProjectNotFound),
        ),
        (
            "decisions.showAnyway",
            json!({ "sessionId": bad, "askId": id('3') }),
            invalid(),
        ),
        (
            "decisions.showAnyway",
            json!({ "sessionId": CHAT, "askId": id('2') }),
            because(Code::AskNotReturned),
        ),
        (
            "decisions.deleteHelperNote",
            json!({ "noteId": "" }),
            because(Code::InvalidRequest),
        ),
    ] {
        let setup = setup(StandInDoor::default());
        let refused = as_person(&setup, method, params.clone()).await;
        assert_eq!(refused, told, "{method} {params}");
        assert!(setup.book.changed_by().is_empty(), "{method} {params}");
    }
}

#[tokio::test]
async fn spec_sessarea_026_a_lost_answer_is_unknown() {
    for method in CHANGES {
        for (fault, happened) in [(BookFault::Breaks, 0), (BookFault::LosesTheAnswer, 1)] {
            let setup = setup(StandInDoor::default());
            setup.book.next(fault);
            let told = as_person(&setup, method, good(method)).await;
            assert_eq!(told, unknown(Code::Busy), "{method}");
            assert_eq!(setup.book.changed_by().len(), happened, "{method}");
        }
    }
    for method in READS {
        let setup = setup(StandInDoor::default());
        setup.book.next(BookFault::Breaks);
        let told = as_person(&setup, method, good(method)).await;
        assert_eq!(told, because(Code::Busy), "{method}");
    }
}

#[tokio::test]
async fn spec_sessarea_026_a_change_names_the_person_and_the_request() {
    for method in CHANGES {
        let setup = setup(StandInDoor::default());
        as_person(&setup, method, good(method)).await.unwrap();
        assert_eq!(setup.book.changed_by(), [themselves(&caller("person"))]);
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_decisions() {
    let mut setup = setup(StandInDoor::default());
    setup.area.chats = Arc::new(NoConversations);
    setup.area.history = Arc::new(NoConversations);
    setup.area.helper = Arc::new(NoConversations);
    for method in READS.into_iter().chain(CHANGES) {
        let told = as_person(&setup, method, good(method)).await;
        assert_eq!(told, because(Code::NotSupported), "{method}");
    }
}

#[test]
fn the_area_answers_its_ten_methods() {
    let routes = setup(StandInDoor::default()).area.routes();
    for method in READS.into_iter().chain(CHANGES) {
        assert!(routes.answers(method), "{method}");
    }
}

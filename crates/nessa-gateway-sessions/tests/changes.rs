use std::sync::Arc;

use nessa_changes::application::{ChangesError, SourceError};
use nessa_changes::domain::{ChangedStatus, PullChange, PullFile, PullName};
use nessa_contract_sessions::methods::{
    ChangesGetGuide, ChangesList, ChangesListTurns, ChangesReadFile, ChangesSetGuide, PullGuidesGet,
};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_sessions::contract_tests::a_guide;
use nessa_gateway_sessions::stand_ins::{BookFault, KeptChanges, REPOSITORY};
use nessa_gateway_sessions::{ChangesArea, NoConversations};
use nessa_product_values::{Applied, ErrorCode, Method};
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const METHODS: [&str; 5] = [
    "changes.list",
    "changes.listTurns",
    "changes.readFile",
    "changes.getGuide",
    "changes.setGuide",
];

type Told = Result<Value, (&'static str, Applied, Option<Value>)>;

async fn by<M: Method>(area: &ChangesArea, params: Value) -> Told
where
    ChangesArea: Handle<M>,
{
    let params = serde_json::from_value(params).expect("params");
    let caller = owner(person("person", "org"));
    let refused = match Handle::<M>::handle(area, &caller, params).await {
        Ok(answer) => return Ok(serde_json::to_value(answer).expect("JSON")),
        Err(refused) => refused,
    };
    let (applied, reason): (_, &dyn ErrorCode) = match &refused {
        Refused::Because(own) => (Applied::No, own),
        Refused::Unknown(own) => (Applied::Unknown, own),
        Refused::Shared(shared) => (Applied::No, shared),
        Refused::UnknownShared(shared) => (Applied::Unknown, shared),
    };
    Err((reason.code(), applied, reason.details()))
}

struct Setup {
    area: ChangesArea,
    kept: Arc<KeptChanges>,
    chat: String,
    version: String,
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

async fn setup() -> Setup {
    let kept = Arc::new(KeptChanges::default());
    let maker = ConversationCaller::signed_in(&person("person", "org"), "make".to_owned());
    kept.put(chat(), &maker, false);
    kept.repository.put("notes.txt", b"one\n");
    let area = ChangesArea {
        changes: kept.clone(),
    };
    let read = by::<ChangesList>(&area, json!({ "sessionId": CHAT })).await;
    let read = read.unwrap();
    assert_eq!(read["items"][0]["path"], "notes.txt");
    Setup {
        area,
        kept,
        chat: CHAT.to_owned(),
        version: read["version"].as_str().unwrap().to_owned(),
    }
}

async fn call(setup: &Setup, method: &str) -> Told {
    let area = &setup.area;
    let on = json!({ "sessionId": setup.chat });
    match method {
        "changes.list" => by::<ChangesList>(area, on).await,
        "changes.listTurns" => by::<ChangesListTurns>(area, on).await,
        "changes.readFile" => {
            let params = json!({ "sessionId": setup.chat, "version": setup.version,
                "path": "notes.txt", "side": "new", "oldBlob": null, "newBlob": null,
                "offset": 0, "maxBytes": 100 });
            by::<ChangesReadFile>(area, params).await
        }
        "changes.getGuide" => by::<ChangesGetGuide>(area, on).await,
        _ => {
            let params = json!({ "sessionId": setup.chat, "ifVersion": setup.version,
                "guide": a_guide("notes.txt") });
            by::<ChangesSetGuide>(area, params).await
        }
    }
}

#[tokio::test]
async fn spec_sessarea_067_a_guide_is_kept_and_told() {
    let setup = setup().await;
    let none = call(&setup, "changes.getGuide").await.unwrap();
    assert_eq!(none["root"], REPOSITORY);
    assert_eq!(none["guide"], json!(null));
    let set = call(&setup, "changes.setGuide").await.unwrap();
    assert_eq!(set, json!({ "root": REPOSITORY, "version": setup.version }));
    let kept = call(&setup, "changes.getGuide").await.unwrap();
    assert_eq!(kept["version"], setup.version);
    assert_eq!(kept["guide"]["overview"]["title"], "A note is added");
    let by = setup.kept.asked_by();
    assert!(by.iter().all(|by| by.principal_id.as_str() == "person"));
}

#[tokio::test]
async fn spec_turnkeep_005_a_turn_is_listed_and_read() {
    let setup = setup().await;
    setup.kept.turn_starts(&chat(), "first").await;
    setup.kept.repository.put("notes.txt", b"one\ntwo\n");
    setup.kept.turn_ends(&chat(), "first");
    let told = call(&setup, "changes.listTurns").await.unwrap();
    let changed = json!({ "files": 1, "additions": 2, "deletions": 1 });
    let first = json!({ "turnId": "first", "state": "kept", "changed": changed,
        "others": 0, "truncated": false });
    assert_eq!(
        told,
        json!({ "items": [first], "earlier": false, "keeping": false })
    );
    let on = |turn: &str| json!({ "sessionId": CHAT, "turnId": turn });
    let read = by::<ChangesList>(&setup.area, on("first")).await.unwrap();
    assert_eq!(read["state"], "ready");
    assert_eq!(read["totals"], changed);
    assert_eq!(read["items"][0]["path"], "notes.txt");
    assert_eq!(read.get("others"), None);
    let later = json!({ "sessionId": CHAT, "turnId": "first",
        "page": { "version": read["version"], "offset": 0 } });
    let later = by::<ChangesList>(&setup.area, later).await.unwrap();
    assert_eq!(later["items"], read["items"]);
    let other = by::<ChangesList>(&setup.area, on("second")).await;
    assert_eq!(other, Ok(json!({ "state": "turnNotKept" })));
}

#[tokio::test]
async fn spec_sessarea_066_a_chat_that_is_not_theirs_is_not_found() {
    let mut setup = setup().await;
    setup.chat = "7ba7b810-9dad-41d1-80b4-00c04fd430c8".to_owned();
    for method in METHODS {
        let told = call(&setup, method).await;
        let applied = match method {
            "changes.setGuide" => Applied::Unknown,
            _ => Applied::No,
        };
        let none = ("session_not_found", applied, None);
        assert_eq!(told, Err(none), "{method}");
    }
    setup.chat = "not a chat".to_owned();
    for method in METHODS {
        let told = call(&setup, method).await;
        assert_eq!(
            told,
            Err(("invalid_request", Applied::No, None)),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_sessarea_066_what_git_said_goes_beside_the_code() {
    for (why, code) in [
        (SourceError::GitUnavailable, "changes_git_unavailable"),
        (
            SourceError::GitFailed("no such ref".to_owned()),
            "changes_git_failed",
        ),
    ] {
        let setup = setup().await;
        setup.kept.repository.fail_git(why);
        for method in METHODS {
            let (told, applied, details) = call(&setup, method).await.unwrap_err();
            assert_eq!((told, applied), (code, Applied::No), "{method}");
            let said = details.unwrap()["message"].as_str().unwrap().to_owned();
            assert!(!said.is_empty());
        }
    }
}

#[tokio::test]
async fn spec_sessarea_067_only_a_guide_can_be_kept_without_an_answer() {
    for method in METHODS {
        for fault in [BookFault::Breaks, BookFault::LosesTheAnswer] {
            let setup = setup().await;
            setup.kept.next(fault);
            let (told, applied, _) = call(&setup, method).await.unwrap_err();
            assert_eq!(told, "unavailable");
            let expected = match method {
                "changes.setGuide" => Applied::Unknown,
                _ => Applied::No,
            };
            assert_eq!(applied, expected, "{method}");
        }
    }
}

#[tokio::test]
async fn spec_sessarea_012_no_changes_without_conversations() {
    let setup = Setup {
        area: ChangesArea {
            changes: Arc::new(NoConversations),
        },
        ..setup().await
    };
    for method in METHODS {
        let told = call(&setup, method).await;
        let none = ("unavailable", Applied::No, None);
        assert_eq!(told, Err(none), "{method}");
    }
}

#[tokio::test]
async fn the_area_answers_its_four_methods() {
    let routes = setup().await.area.routes();
    for method in METHODS {
        assert!(routes.answers(method), "{method}");
    }
}

#[tokio::test]
async fn spec_ghpage_009_a_pull_request_tells_its_guide_and_whether_it_is_for_those_changes() {
    let setup = setup().await;
    let asked = |head: &str, base: &str| json!({ "repository": "Nessalabs/Nessa", "number": 7, "head": head.repeat(40), "base": base });
    let told = by::<PullGuidesGet>(&setup.area, asked("a", "main")).await;
    assert_eq!(told, Ok(json!({ "current": false })));
    let name = PullName::new("nessalabs/nessa", 7);
    let head = "a".repeat(40);
    let version = name.version(&head, "main").to_string();
    let file = PullFile::new("notes.txt".to_owned(), ChangedStatus::Modified, None);
    let pull = PullChange::new(&name, &head, "main", vec![file]);
    let guide = serde_json::to_value(a_guide("notes.txt")).unwrap();
    setup
        .kept
        .repository
        .service()
        .set_pull_guide::<ChangesError>(&name, async { Ok(pull) }, CHAT, &version, guide)
        .await
        .unwrap();
    for (head, base, current) in [
        ("a", "main", true),
        ("b", "main", false),
        ("a", "next", false),
    ] {
        let told = by::<PullGuidesGet>(&setup.area, asked(head, base)).await;
        let told = told.unwrap();
        assert_eq!(told["current"], current);
        assert_eq!(told["guide"]["overview"]["title"], "A note is added");
    }
    setup.kept.next(BookFault::Breaks);
    let told = by::<PullGuidesGet>(&setup.area, asked("a", "main")).await;
    assert_eq!(told, Err(("unavailable", Applied::No, None)));
}

use std::sync::Arc;

use nessa_auth_ports::domain::PrincipalId;
use nessa_bookmarks::application::PeoplesBookmarks;
use nessa_bookmarks_store::{CedarBookmarkPolicy, SqlBookmarks};
use nessa_contract_desk::methods::names::BOOKMARKS_FOLLOW;
use nessa_contract_desk::methods::{BookmarksChange, BookmarksList};
use nessa_gateway_desk::{BookmarkFollows, BookmarksArea};
use nessa_gateway_frame::testing::{admitted_on, ask, owner_on, person, Said, StandInConnection};
use nessa_gateway_frame::{AdmittedAs, ConnectionIds, FollowAsk, OpensFollows};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};
use tempfile::TempDir;

struct Desk {
    _folder: TempDir,
    follows: BookmarkFollows,
    area: Arc<BookmarksArea>,
    ids: ConnectionIds,
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = SqlBookmarks::open(&private.join("bookmarks.sqlite3")).unwrap();
    let bookmarks = PeoplesBookmarks::new(
        Arc::new(store),
        Arc::new(CedarBookmarkPolicy::new().unwrap()),
    );
    Desk {
        follows: BookmarkFollows::new(Some(bookmarks.clone())),
        area: BookmarksArea::new(Some(bookmarks)),
        _folder: folder,
        ids: ConnectionIds::default(),
    }
}

impl Desk {
    async fn change(&self, of: &'static str, asked: Value) -> Result<Value, Said> {
        let window = StandInConnection::with_room_for(1, &self.ids);
        let caller = owner_on(&window, person(of, "acme"));
        ask::<BookmarksChange>(&*self.area, &caller, asked).await
    }

    async fn list(&self, of: &'static str, asked: Value) -> Result<Value, Said> {
        let window = StandInConnection::with_room_for(1, &self.ids);
        let caller = owner_on(&window, person(of, "acme"));
        ask::<BookmarksList>(&*self.area, &caller, asked).await
    }
}

fn page(n: usize) -> Value {
    let long = "a".repeat(1_900);
    json!({
        "kind": "add",
        "itemId": format!("p{n}"),
        "name": format!("Page {n}"),
        "url": format!("https://example.com/{n}/{long}"),
    })
}

#[tokio::test]
async fn spec_bookmarks_014_a_long_list_comes_in_pages_of_one_revision() {
    let desk = desk();
    for part in 0..4 {
        let steps: Vec<Value> = (part * 20..part * 20 + 20).map(page).collect();
        let asked = json!({"requestId": format!("r{part}"), "steps": steps});
        desk.change("dana", asked).await.unwrap();
    }
    let first = desk.list("dana", json!({})).await.unwrap();
    assert_eq!(first["revision"], 4);
    let mut read = first["items"].as_array().unwrap().clone();
    let mut next = first["next"].clone();
    assert!(read.len() < 80 && next.is_string());
    let asked_again = json!({ "after": next });
    while next.is_string() {
        let page = desk.list("dana", json!({ "after": next })).await.unwrap();
        read.extend(page["items"].as_array().unwrap().clone());
        next = page["next"].clone();
    }
    let ids: Vec<_> = read.iter().map(|item| item["itemId"].clone()).collect();
    let all: Vec<_> = (0..80).map(|n| json!(format!("p{n}"))).collect();
    assert_eq!(ids, all);
    let more = json!({"requestId": "more", "steps": [{"kind": "delete", "itemId": "p0"}]});
    desk.change("dana", more).await.unwrap();
    let moved = desk.list("dana", asked_again).await.unwrap_err();
    assert_eq!(moved.1, "revision_moved");
    let other = desk.list("alex", json!({})).await.unwrap();
    assert_eq!(other, json!({"revision": 0, "items": []}));
}

#[tokio::test]
async fn spec_bookmarks_014_what_a_step_does_not_take_is_refused() {
    let desk = desk();
    let steps = [
        json!([]),
        json!([{"kind": "add", "itemId": "a"}]),
        json!([{"kind": "add", "itemId": "a b", "name": "x"}]),
        json!([{"kind": "add", "itemId": "a", "name": "", "url": "about:blank"}]),
        json!([{"kind": "delete", "itemId": "a", "name": "x"}]),
        json!([{"kind": "move", "itemId": "a", "url": "https://a.example/"}]),
        json!([{"kind": "rename", "itemId": "a", "name": "x", "beforeId": "b"}]),
    ];
    for steps in steps {
        let asked = json!({"requestId": "r", "steps": steps});
        let why = desk.change("dana", asked).await.unwrap_err();
        assert_eq!(why.1, "invalid_request", "{steps}");
    }
    let gone = json!([{"kind": "move", "itemId": "a", "folderId": "b"}]);
    let asked = json!({"requestId": "r", "steps": gone});
    let why = desk.change("dana", asked).await.unwrap_err();
    assert_eq!(why.1, "bookmark_not_found");
}

#[test]
fn spec_bookmarks_011_only_its_own_follow_is_opened() {
    assert_eq!(BookmarkFollows::new(None).methods(), [BOOKMARKS_FOLLOW]);
}

#[tokio::test]
async fn spec_bookmarks_015_only_the_person_themselves_is_answered() {
    let desk = desk();
    let dana = PrincipalId::new("dana").unwrap();
    let app = ExtensionAppId::new("notes").unwrap();
    let others = [
        AdmittedAs::Grant {
            receiver: "alex".into(),
            policy_revision: 1,
        },
        AdmittedAs::Share {
            person: "alex".into(),
        },
        AdmittedAs::Visitor {
            person: dana.clone(),
        },
        AdmittedAs::App {
            app: app.clone(),
            person: dana.clone(),
            project: None,
        },
    ];
    for other in others {
        let window = StandInConnection::with_room_for(1, &desk.ids);
        let caller = admitted_on(&window, person("dana", "acme"), other);
        let listed = ask::<BookmarksList>(&*desk.area, &caller, json!({})).await;
        assert_eq!(listed.unwrap_err().1, "not_allowed");
        let change = json!({
            "requestId": "r",
            "steps": [{"kind": "add", "itemId": "a", "name": "A"}],
        });
        let changed = ask::<BookmarksChange>(&*desk.area, &caller, change).await;
        assert_eq!(changed.unwrap_err().1, "not_allowed");
    }
    let follow = |app| FollowAsk {
        connection: desk.ids.next(),
        session: person("dana", "acme"),
        person: dana.clone(),
        app,
        method: BOOKMARKS_FOLLOW,
        params: json!({"followId": "f"}),
    };
    assert!(desk.follows.open(follow(None)).is_ok());
    let refused = desk.follows.open(follow(Some(app))).err();
    assert_eq!(refused, Some("not_allowed"));
    let empty = desk.list("dana", json!({})).await.unwrap();
    assert_eq!(empty["items"], json!([]));
}

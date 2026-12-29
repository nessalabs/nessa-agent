use std::path::PathBuf;
use std::sync::Arc;

use nessa_bookmarks::application::{Answer, By, ByAgent, ChangeProblem, PeoplesBookmarks};
use nessa_bookmarks::domain::{Item, ItemId, Owner, Refusal, Refused, Step, Unfit, MAX_BOOKMARKS};
use nessa_bookmarks_store::{CedarBookmarkPolicy, SqlBookmarks};
use nessa_data::local::rusqlite::Connection;
use tempfile::TempDir;

struct Kept {
    folder: TempDir,
    bookmarks: Arc<PeoplesBookmarks>,
}

fn file(folder: &TempDir) -> PathBuf {
    folder.path().join("private/bookmarks.sqlite3")
}

fn opened(folder: TempDir) -> Kept {
    let store = SqlBookmarks::open(&file(&folder)).unwrap();
    Kept {
        bookmarks: PeoplesBookmarks::new(
            Arc::new(store),
            Arc::new(CedarBookmarkPolicy::new().unwrap()),
        ),
        folder,
    }
}

fn kept() -> Kept {
    let folder = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&folder.path().join("private")).unwrap();
    opened(folder)
}

fn owner(person: &str) -> Owner {
    Owner {
        organization: "acme".into(),
        person: person.into(),
    }
}

fn by(request: &str) -> By {
    By {
        who: "dana".into(),
        request: request.into(),
        agent: None,
    }
}

fn id(id: &str) -> ItemId {
    ItemId::new(id.into()).unwrap()
}

fn at(named: &str, item: Item, folder: Option<&str>, before: Option<&str>) -> Step {
    Step::Add {
        id: id(named),
        item,
        folder: folder.map(id),
        before: before.map(id),
    }
}

fn page(named: &str, folder: Option<&str>) -> Step {
    let address = format!("https://{named}.example/");
    at(named, Item::page(named, &address).unwrap(), folder, None)
}

fn folder(named: &str, inside: Option<&str>) -> Step {
    at(named, Item::folder(named).unwrap(), inside, None)
}

fn moved(named: &str, folder: Option<&str>, before: Option<&str>) -> Step {
    Step::Move {
        id: id(named),
        folder: folder.map(id),
        before: before.map(id),
    }
}

impl Kept {
    async fn asks(
        &self,
        by: By,
        over: Option<u64>,
        steps: Vec<Step>,
    ) -> Result<Answer, ChangeProblem> {
        self.bookmarks
            .change(&owner("dana"), &by, over, steps)
            .await
    }

    async fn change(&self, request: &str, steps: Vec<Step>) -> Result<u64, ChangeProblem> {
        let done = self.asks(by(request), None, steps).await;
        done.map(|done| done.revision)
    }

    async fn shown(&self, person: &str) -> String {
        let kept = self.bookmarks.read(&owner(person)).await.unwrap();
        let nodes = kept.bookmarks.nodes().iter().map(|node| {
            let folder = node.folder.as_ref().map_or("", ItemId::as_str);
            format!("{folder}/{}", node.id.as_str())
        });
        nodes.collect::<Vec<_>>().join(" ")
    }

    fn journal(&self) -> Vec<(String, Option<String>, String)> {
        let file = file(&self.folder);
        let connection = Connection::open(file).unwrap();
        let mut rows = connection
            .prepare("SELECT who, chat, steps FROM changes ORDER BY number")
            .unwrap();
        let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)));
        rows.unwrap().collect::<Result<_, _>>().unwrap()
    }
}

#[tokio::test]
async fn spec_bookmarks_001_each_person_has_their_own_and_they_outlive_a_restart() {
    let kept = kept();
    let steps = vec![
        folder("work", None),
        page("docs", Some("work")),
        page("news", None),
    ];
    assert_eq!(kept.change("one", steps).await, Ok(1));
    assert_eq!(kept.shown("dana").await, "/work work/docs /news");
    assert_eq!(kept.shown("alex").await, "");
    let Kept { folder, bookmarks } = kept;
    drop(bookmarks);
    let again = opened(folder);
    assert_eq!(again.shown("dana").await, "/work work/docs /news");
}

#[tokio::test]
async fn spec_bookmarks_005_a_change_is_made_whole_or_not_at_all() {
    let kept = kept();
    kept.change("one", vec![page("news", None)]).await.unwrap();
    let steps = vec![
        folder("work", None),
        moved("news", Some("work"), None),
        Step::Rename {
            id: id("gone"),
            name: "x".into(),
        },
    ];
    let why = Refusal::NotFound;
    let refused = ChangeProblem::Refused(Refused::Step { at: 2, why });
    assert_eq!(kept.change("two", steps).await, Err(refused));
    assert_eq!(kept.shown("dana").await, "/news");
    let blank = vec![Step::Rename {
        id: id("news"),
        name: " \n".into(),
    }];
    let refused = ChangeProblem::Refused(Refused::Name { at: 0 });
    assert_eq!(kept.change("three", blank).await, Err(refused));
    let steps = vec![folder("work", None), moved("news", Some("work"), None)];
    assert_eq!(kept.change("four", steps).await, Ok(2));
    assert_eq!(kept.shown("dana").await, "/work work/news");
}

#[tokio::test]
async fn spec_bookmarks_006_an_address_is_kept_once_and_later_steps_find_it() {
    let kept = kept();
    kept.change("one", vec![page("news", None)]).await.unwrap();
    let same = Item::page("Again", "HTTPS://news.example").unwrap();
    let steps = vec![
        folder("work", None),
        at("again", same, Some("work"), None),
        moved("again", Some("work"), None),
    ];
    let done = kept.asks(by("two"), None, steps).await.unwrap();
    assert_eq!(done.held, [(id("again"), id("news"))]);
    assert_eq!(kept.shown("dana").await, "/work work/news");
}

#[tokio::test]
async fn spec_bookmarks_007_a_repeat_is_answered_and_not_made_again() {
    let kept = kept();
    let steps = || vec![page("news", None)];
    assert_eq!(kept.change("one", steps()).await, Ok(1));
    assert_eq!(kept.change("two", vec![page("docs", None)]).await, Ok(2));
    assert_eq!(kept.change("one", steps()).await, Ok(1));
    assert_eq!(kept.shown("dana").await, "/news /docs");
    let other = kept.change("one", vec![page("else", None)]).await;
    assert_eq!(other, Err(ChangeProblem::RequestReused));
    let taken = ChangeProblem::Refused(Refused::Step {
        at: 0,
        why: Refusal::Taken,
    });
    assert_eq!(kept.change("three", steps()).await, Err(taken));
}

#[tokio::test]
async fn spec_bookmarks_008_a_change_over_an_older_list_is_refused() {
    let kept = kept();
    kept.change("one", vec![page("news", None)]).await.unwrap();
    let change = |request, over, steps| kept.asks(by(request), Some(over), steps);
    let late = change("two", 0, vec![page("docs", None)]).await;
    assert_eq!(late, Err(ChangeProblem::RevisionMoved { now: 1 }));
    let same = change("three", 1, vec![moved("news", None, None)]).await;
    assert_eq!(same.unwrap().revision, 1);
    let next = change("four", 1, vec![page("docs", None)]).await;
    assert_eq!(next.unwrap().revision, 2);
}

#[tokio::test]
async fn spec_bookmarks_009_the_record_says_who_and_what_was_there() {
    let kept = kept();
    let steps = vec![folder("work", None), page("docs", Some("work"))];
    kept.change("one", steps).await.unwrap();
    let agent = By {
        agent: Some(ByAgent {
            chat: "chat-1".into(),
            turn: "turn-1".into(),
        }),
        ..by("two")
    };
    let gone = vec![Step::Delete { id: id("work") }];
    let deleted = kept.asks(agent, None, gone).await;
    assert_eq!(deleted.unwrap().revision, 2);
    assert_eq!(kept.shown("dana").await, "");
    let journal = kept.journal();
    assert_eq!(journal.len(), 2);
    let (who, chat, steps) = &journal[1];
    assert_eq!((who.as_str(), chat.as_deref()), ("dana", Some("chat-1")));
    for was in ["https://docs.example/", "\"folder\":\"work\"", "\"delete\""] {
        assert!(steps.contains(was), "{steps}");
    }
}

#[tokio::test]
async fn spec_bookmarks_010_one_more_than_the_most_is_refused() {
    let kept = kept();
    let all: Vec<Step> = (0..MAX_BOOKMARKS)
        .map(|n| page(&format!("p{n}"), None))
        .collect();
    assert_eq!(kept.change("one", all).await, Ok(1));
    let full = ChangeProblem::Refused(Refused::Step {
        at: 0,
        why: Refusal::BookmarksFull,
    });
    assert_eq!(
        kept.change("two", vec![page("more", None)]).await,
        Err(full)
    );
}

#[tokio::test]
async fn spec_bookmarks_011_followers_are_woken_by_a_change() {
    let kept = kept();
    let mut changes = kept.bookmarks.changes();
    kept.change("one", vec![page("news", None)]).await.unwrap();
    assert!(changes.has_changed().unwrap());
    changes.mark_unchanged();
    let refused = kept.change("two", vec![page("news", None)]).await;
    assert!(refused.is_err());
    assert!(!changes.has_changed().unwrap());
}

#[test]
fn spec_bookmarks_006_only_web_pages_are_kept() {
    for address in [
        "",
        "news",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "https://me:secret@one.test/",
        "about:blank",
    ] {
        assert_eq!(Item::page("x", address), Err(Unfit::Address), "{address}");
    }
    let long = format!("https://a.example/{}", "a".repeat(2_048));
    assert_eq!(Item::page("x", &long), Err(Unfit::Address));
    assert_eq!(
        Item::page(&"x".repeat(201), "https://a.example"),
        Err(Unfit::Name)
    );
    let unnamed = Item::page(" ", "https://a.example/page").unwrap();
    assert_eq!(unnamed.name(), "a.example");
    assert_eq!(Item::folder(" "), Err(Unfit::Name));
    assert_eq!(Item::folder("a\nb").unwrap().name(), "a b");
}

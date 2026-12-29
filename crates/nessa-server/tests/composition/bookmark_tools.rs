use super::*;

struct Desk {
    _folder: tempfile::TempDir,
    bookmarks: Arc<PeoplesBookmarks>,
}

fn desk() -> Desk {
    let folder = tempfile::tempdir().unwrap();
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    Desk {
        bookmarks: compose(&private).unwrap(),
        _folder: folder,
    }
}

impl Desk {
    async fn ask(&self, call: &str, tool: &str, arguments: Value) -> Result<Value, Value> {
        let owner = Owner {
            organization: "acme".into(),
            person: "dana".into(),
        };
        let by = By {
            who: "dana".into(),
            request: call.into(),
            agent: Some(ByAgent {
                chat: "chat".into(),
                turn: "turn".into(),
            }),
        };
        act(&self.bookmarks, &owner, &by, parsed(tool, arguments, call)?).await
    }
}

#[tokio::test]
async fn spec_bookmarks_013_an_agent_files_bookmarks_into_folders_in_one_call() {
    let desk = desk();
    let added = desk.ask(
        "one",
        CHANGE,
        json!({"steps": [
            {"kind": "add", "name": "Docs", "url": "https://docs.example/"},
            {"kind": "add", "name": "News", "url": "https://news.example/"},
        ]}),
    );
    assert_eq!(added.await.unwrap(), json!({"revision": 1, "held": []}));
    let list = desk.ask("two", LIST, json!({})).await.unwrap();
    let docs = &list["items"][0]["itemId"];
    let filed = desk.ask(
        "three",
        CHANGE,
        json!({"ifRevision": list["revision"], "steps": [
            {"kind": "add", "itemId": "work", "name": "Work"},
            {"kind": "move", "itemId": docs, "folderId": "work"},
        ]}),
    );
    assert_eq!(filed.await.unwrap()["revision"], 2);
    let list = desk.ask("four", LIST, json!({})).await.unwrap();
    let shown: Vec<_> = list["items"].as_array().unwrap().iter().collect();
    let names: Vec<_> = shown
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["News", "Work", "Docs"]);
    assert_eq!(shown[2]["folderId"], "work");
}

#[tokio::test]
async fn spec_bookmarks_013_a_refusal_names_the_step() {
    let desk = desk();
    let gone = json!({"steps": [
        {"kind": "add", "itemId": "work", "name": "Work"},
        {"kind": "delete", "itemId": "gone"},
    ]});
    let why = desk.ask("one", CHANGE, gone).await.unwrap_err();
    assert_eq!(why, json!({"error": "bookmark_not_found", "step": 1}));
    let steps = [
        json!({"kind": "add", "name": "x", "url": "file:///etc/passwd"}),
        json!({"kind": "add"}),
        json!({"kind": "rename", "itemId": "a", "folderId": "b", "name": "x"}),
        json!({"kind": "sort", "itemId": "a"}),
        json!({"kind": "move"}),
        json!("move"),
    ];
    for step in steps {
        let why = desk.ask("two", CHANGE, json!({"steps": [step]})).await;
        let why = why.unwrap_err();
        assert_eq!(
            (&why["error"], &why["step"]),
            (&json!("invalid_request"), &json!(0))
        );
    }
    let none = desk.ask("three", CHANGE, json!({"steps": []})).await;
    assert_eq!(none.unwrap_err()["error"], "invalid_request");
    let late = json!({"ifRevision": 7, "steps": [{"kind": "add", "name": "Work"}]});
    let late = desk.ask("four", CHANGE, late).await.unwrap_err();
    assert_eq!(
        (&late["error"], &late["revision"]),
        (&json!("revision_moved"), &json!(0))
    );
    let list = desk.ask("five", LIST, json!({})).await.unwrap();
    assert_eq!(list, json!({"revision": 0, "items": []}));
}

#[test]
fn spec_bookmarks_012_only_a_refusal_reads_as_not_allowed() {
    assert_eq!(
        not_admitted(&ConversationError::NotFound)["error"],
        "not_allowed"
    );
    for why in [
        ConversationError::Unavailable,
        ConversationError::InvalidInput,
    ] {
        assert_eq!(not_admitted(&why), json!({"error": "unavailable"}));
    }
}

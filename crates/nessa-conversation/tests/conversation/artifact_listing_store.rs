use super::*;

fn head(artifact: &str, name: &str, version: u32, digest: &str) -> ListedArtifact {
    ListedArtifact {
        artifact: artifact.to_owned(),
        name: name.to_owned(),
        name_folded: name.to_lowercase(),
        media_type: "text/markdown".to_owned(),
        size: 3,
        version,
        digest: digest.to_owned(),
        recorded_at_ms: 7,
        actor: crate::application::ListedActor::Agent,
        app: None,
        turn: None,
    }
}

fn rows(store: &LocalArtifactListing) -> Vec<(String, String, i64, i64)> {
    let connection = store.connection.lock().unwrap();
    let mut statement = connection
        .prepare("SELECT conversation, artifact, version, seq FROM artifact_listing ORDER BY seq")
        .unwrap();
    statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn private(directory: &tempfile::TempDir) -> std::path::PathBuf {
    let path = directory.path().join("data");
    nessa_local_storage::create_directory(&path).unwrap();
    path
}

fn row(conversation: &str, artifact: &str, version: i64, seq: i64) -> (String, String, i64, i64) {
    (conversation.to_owned(), artifact.to_owned(), version, seq)
}

#[tokio::test]
async fn spec_library_001_a_drain_keeps_unchanged_heads_and_clears_only_its_own_token() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    let first = store.owe("c1").await.unwrap();
    let second = store.owe("c1").await.unwrap();
    assert!(second > first, "a later mark takes a newer token");
    assert_eq!(store.owed_token("c1").await.unwrap(), Some(second));

    let replaced = store
        .replace("c1", vec![head("a", "A.md", 1, "d1")], first)
        .await
        .unwrap();
    assert_eq!(replaced, Replaced::StillOwed);
    assert_eq!(store.owed().await.unwrap(), ["c1"]);
    assert_eq!(rows(&store), [row("c1", "a", 1, 1)]);

    let replaced = store
        .replace("c1", vec![head("a", "A.md", 1, "d1")], second)
        .await
        .unwrap();
    assert_eq!(replaced, Replaced::Cleared);
    assert!(store.owed().await.unwrap().is_empty());
    assert_eq!(rows(&store), [row("c1", "a", 1, 1)]);

    store
        .replace("c2", vec![head("x", "X.md", 1, "dx")], OwedToken(0))
        .await
        .unwrap();
    store
        .replace(
            "c1",
            vec![head("b", "B.md", 1, "db"), head("a", "A.md", 2, "d2")],
            OwedToken(0),
        )
        .await
        .unwrap();
    assert_eq!(
        rows(&store),
        [
            row("c2", "x", 1, 2),
            row("c1", "b", 1, 3),
            row("c1", "a", 2, 4)
        ]
    );
    store.replace("c1", vec![], OwedToken(0)).await.unwrap();
    assert_eq!(
        rows(&store),
        [row("c2", "x", 1, 2)],
        "a chat with no heads lists nothing"
    );
}

#[tokio::test]
async fn an_artifact_is_located_by_its_id_in_the_chat_that_lists_it() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    store
        .replace("c1", vec![head("a", "A.md", 1, "d1")], OwedToken(0))
        .await
        .unwrap();
    store
        .replace("c2", vec![head("b", "B.md", 1, "d2")], OwedToken(0))
        .await
        .unwrap();
    let located = store.locate("b").await.unwrap().unwrap();
    assert_eq!(
        (located.conversation.as_str(), located.name.as_str()),
        ("c2", "B.md")
    );
    assert_eq!(store.locate("c").await.unwrap(), None);
    store.replace("c2", vec![], OwedToken(0)).await.unwrap();
    assert_eq!(store.locate("b").await.unwrap(), None);
}

#[tokio::test]
async fn spec_library_003_a_new_or_other_version_file_is_made_again_and_seeded_once() {
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory).join("listing.sqlite3");
    let store = LocalArtifactListing::open(&path).unwrap();
    let incarnation = store.incarnation().await.unwrap();
    assert!(store.seed(vec!["c1".into(), "c2".into()]).await.unwrap());
    assert_eq!(store.owed().await.unwrap(), ["c1", "c2"]);
    assert!(
        !store.seed(vec!["c3".into()]).await.unwrap(),
        "a seeded file is seeded once"
    );
    store
        .replace("c1", vec![head("a", "A.md", 1, "d")], OwedToken(1))
        .await
        .unwrap();
    drop(store);

    let store = LocalArtifactListing::open(&path).unwrap();
    assert_eq!(store.incarnation().await.unwrap(), incarnation);
    assert_eq!(store.owed().await.unwrap(), ["c2"]);
    drop(store);

    {
        let connection = nessa_local_database::rusqlite::Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 99).unwrap();
    }
    let store = LocalArtifactListing::open(&path).unwrap();
    assert_ne!(store.incarnation().await.unwrap(), incarnation);
    assert!(rows(&store).is_empty());
    assert!(store.owed().await.unwrap().is_empty());
    assert!(
        store.seed(vec!["c1".into()]).await.unwrap(),
        "a remade file is seeded again"
    );
    drop(store);

    std::fs::write(
        &path,
        b"not a database, just bytes long enough to be read as a header",
    )
    .unwrap();
    let store = LocalArtifactListing::open(&path).unwrap();
    assert!(store.owed().await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_library_002_a_deleted_chat_still_listed_is_owed_at_start() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    store
        .replace("c1", vec![head("a", "A.md", 1, "d")], OwedToken(0))
        .await
        .unwrap();
    assert!(store.owed().await.unwrap().is_empty());

    let marked = store
        .owe_listed(vec!["c1".into(), "gone".into()])
        .await
        .unwrap();

    assert_eq!(marked, 1);
    assert_eq!(store.owed().await.unwrap(), ["c1"]);
    let token = store.owed_token("c1").await.unwrap().unwrap();
    store.replace("c1", vec![], token).await.unwrap();
    assert!(
        rows(&store).is_empty(),
        "drained with no history, it lists nothing"
    );
}

fn walk(below: Option<i64>, limit: usize) -> Walk {
    Walk {
        person: "kai".to_owned(),
        order: WalkOrder::Newest { below },
        limit,
    }
}

fn recent(person: &str, below: Option<(u64, i64)>, limit: usize) -> Walk {
    Walk {
        person: person.to_owned(),
        order: WalkOrder::Recent {
            below: below.map(|(at, seq)| crate::application::ListingPlace { at, seq }),
        },
        limit,
    }
}

fn recorded(artifact: &str, version: u32, at: u64) -> ListedArtifact {
    ListedArtifact {
        recorded_at_ms: at,
        ..head(
            artifact,
            artifact,
            version,
            &format!("d{artifact}{version}"),
        )
    }
}

fn opened(person: &str, conversation: &str, artifact: &str, at_ms: u64) -> OpenedMark {
    OpenedMark {
        person: person.to_owned(),
        conversation: conversation.to_owned(),
        artifact: artifact.to_owned(),
        at_ms,
        forward_ms: 60_000,
    }
}

fn placed(rows: &[WalkedRow]) -> Vec<(&str, u64, Option<u64>)> {
    rows.iter()
        .map(|row| (row.artifact.artifact.as_str(), row.at, row.opened_at_ms))
        .collect()
}

async fn publish(store: &LocalArtifactListing, conversation: &str, heads: Vec<ListedArtifact>) {
    let token = store.owe(conversation).await.unwrap();
    store.replace(conversation, heads, token).await.unwrap();
}

#[tokio::test]
async fn spec_library_008_an_open_moves_a_row_to_the_front_of_its_persons_recents_only() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    publish(
        &store,
        "c1",
        vec![
            recorded("a", 1, 100_000),
            recorded("b", 1, 200_000),
            recorded("c", 1, 300_000),
        ],
    )
    .await;
    assert_eq!(
        store
            .mark_opened(opened("kai", "c1", "a", 400_000))
            .await
            .unwrap(),
        Marked::Written
    );
    let rows = store.walk(recent("kai", None, 10)).await.unwrap();
    assert_eq!(
        placed(&rows),
        [
            ("a", 400_000, Some(400_000)),
            ("c", 300_000, None),
            ("b", 200_000, None)
        ]
    );
    let rows = store.walk(recent("ana", None, 10)).await.unwrap();
    assert_eq!(
        placed(&rows),
        [
            ("c", 300_000, None),
            ("b", 200_000, None),
            ("a", 100_000, None)
        ],
        "a mark orders only its own person's walk"
    );
    let newest = store.walk(walk(None, 10)).await.unwrap();
    assert_eq!(
        newest
            .iter()
            .map(|row| (row.artifact.artifact.as_str(), row.opened_at_ms))
            .collect::<Vec<_>>(),
        [("c", None), ("b", None), ("a", Some(400_000))],
        "the newest order is the seq, and still says the caller's mark"
    );
}

#[tokio::test]
async fn spec_library_008_a_mark_moves_only_forward_by_the_threshold_and_only_on_a_listed_row() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    publish(&store, "c1", vec![recorded("a", 1, 100_000)]).await;
    assert_eq!(
        store
            .mark_opened(opened("kai", "c1", "a", 200_000))
            .await
            .unwrap(),
        Marked::Written
    );
    assert_eq!(
        store
            .mark_opened(opened("kai", "c1", "a", 259_999))
            .await
            .unwrap(),
        Marked::Kept,
        "a sooner open writes nothing"
    );
    assert_eq!(
        store
            .mark_opened(opened("kai", "c1", "a", 150_000))
            .await
            .unwrap(),
        Marked::Kept,
        "a clock behind the mark never moves it back"
    );
    assert_eq!(
        store
            .mark_opened(opened("kai", "c1", "a", 260_000))
            .await
            .unwrap(),
        Marked::Written
    );
    let rows = store.walk(recent("kai", None, 10)).await.unwrap();
    assert_eq!(placed(&rows), [("a", 260_000, Some(260_000))]);
    assert_eq!(
        store
            .mark_opened(opened("kai", "c1", "missing", 900_000))
            .await
            .unwrap(),
        Marked::NotListed
    );
    assert_eq!(
        store
            .mark_opened(opened("kai", "c2", "a", 900_000))
            .await
            .unwrap(),
        Marked::NotListed
    );
}

#[tokio::test]
async fn spec_library_009_a_new_head_never_moves_its_row_back_in_recents() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    publish(
        &store,
        "c1",
        vec![recorded("a", 1, 500_000), recorded("b", 1, 400_000)],
    )
    .await;
    let first = store.walk(recent("kai", None, 1)).await.unwrap();
    assert_eq!(placed(&first), [("a", 500_000, None)]);
    let cursor = (first[0].at, first[0].seq);
    publish(
        &store,
        "c1",
        vec![recorded("a", 2, 300_000), recorded("b", 1, 400_000)],
    )
    .await;
    let rest = store.walk(recent("kai", Some(cursor), 10)).await.unwrap();
    assert_eq!(
        placed(&rest),
        [("b", 400_000, None)],
        "a new head recorded on a clock that stepped back keeps its place, so it is not given again"
    );
    let all = store.walk(recent("kai", None, 10)).await.unwrap();
    assert_eq!(placed(&all), [("a", 500_000, None), ("b", 400_000, None)]);
    assert_eq!(all[0].artifact.recorded_at_ms, 300_000);
    assert_eq!(all[0].artifact.version, 2);
}

#[tokio::test]
async fn spec_library_009_rows_tied_on_their_place_page_by_seq() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    publish(
        &store,
        "c1",
        vec![recorded("a", 1, 100_000), recorded("b", 1, 100_000)],
    )
    .await;
    publish(&store, "c2", vec![recorded("c", 1, 50_000)]).await;
    store
        .mark_opened(opened("kai", "c2", "c", 100_000))
        .await
        .unwrap();
    let mut given = Vec::new();
    let mut below = None;
    loop {
        let page = store.walk(recent("kai", below, 1)).await.unwrap();
        let Some(row) = page.first() else { break };
        given.push(row.artifact.artifact.clone());
        below = Some((row.at, row.seq));
    }
    assert_eq!(
        given,
        ["c", "b", "a"],
        "every tied row once, newest seq first"
    );
}

#[tokio::test]
async fn spec_library_008_a_rows_marks_go_with_it_when_the_drain_deletes_it() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    publish(
        &store,
        "c1",
        vec![recorded("a", 1, 100_000), recorded("b", 1, 100_000)],
    )
    .await;
    store
        .mark_opened(opened("kai", "c1", "a", 200_000))
        .await
        .unwrap();
    store
        .mark_opened(opened("kai", "c1", "b", 200_000))
        .await
        .unwrap();
    publish(&store, "c1", vec![recorded("b", 2, 150_000)]).await;
    let marks: Vec<String> = {
        let connection = store.connection.lock().unwrap();
        let mut statement = connection
            .prepare("SELECT artifact FROM artifact_opened ORDER BY artifact")
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert_eq!(
        marks,
        ["b"],
        "a removed row's mark is deleted; a new head keeps its mark"
    );
    let rows = store.walk(recent("kai", None, 10)).await.unwrap();
    assert_eq!(placed(&rows), [("b", 200_000, Some(200_000))]);
}

fn walked(rows: &[WalkedRow]) -> Vec<(&str, &str, i64)> {
    rows.iter()
        .map(|row| {
            (
                row.conversation.as_str(),
                row.artifact.artifact.as_str(),
                row.seq,
            )
        })
        .collect()
}

#[tokio::test]
async fn spec_library_005_the_walk_gives_rows_below_the_cursor_newest_first() {
    let directory = tempfile::tempdir().unwrap();
    let store = LocalArtifactListing::open(&private(&directory).join("listing.sqlite3")).unwrap();
    let token = store.owe("c1").await.unwrap();
    store
        .replace(
            "c1",
            vec![
                head("a", "Plan.md", 1, "d1"),
                head("b", "Notes.md", 1, "d2"),
            ],
            token,
        )
        .await
        .unwrap();
    let token = store.owe("c2").await.unwrap();
    store
        .replace("c2", vec![head("c", "Deck.md", 1, "d3")], token)
        .await
        .unwrap();

    let first = store.walk(walk(None, 2)).await.unwrap();
    assert_eq!(walked(&first), [("c2", "c", 3), ("c1", "b", 2)]);
    let second = store.walk(walk(Some(2), 2)).await.unwrap();
    assert_eq!(
        walked(&second),
        [("c1", "a", 1)],
        "strictly below the cursor"
    );
    assert_eq!(second[0].artifact, head("a", "Plan.md", 1, "d1"));
    assert!(store.walk(walk(Some(1), 2)).await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_library_005_a_row_whose_publisher_is_no_known_kind_fails_the_walk() {
    let directory = tempfile::tempdir().unwrap();
    let file = private(&directory).join("listing.sqlite3");
    let store = LocalArtifactListing::open(&file).unwrap();
    let token = store.owe("c1").await.unwrap();
    store
        .replace("c1", vec![head("a", "Plan.md", 1, "d1")], token)
        .await
        .unwrap();
    assert_eq!(store.walk(walk(None, 10)).await.unwrap().len(), 1);
    nessa_local_database::rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch(
            "PRAGMA ignore_check_constraints = ON; \
             UPDATE artifact_listing SET actor_kind = 'robot';",
        )
        .unwrap();
    assert!(store.walk(walk(None, 10)).await.is_err());
}

#[tokio::test]
async fn spec_plugin_010_an_apps_artifact_keeps_its_app_in_the_listing() {
    let directory = tempfile::tempdir().unwrap();
    let file = private(&directory).join("listing.sqlite3");
    let store = LocalArtifactListing::open(&file).unwrap();
    let app = nessa_types::app_identity::ExtensionAppId::new("student-workspace").unwrap();
    let saved = ListedArtifact {
        actor: crate::application::ListedActor::Person,
        app: Some(app.clone()),
        ..head("b", "Sheet.md", 1, "d1")
    };
    publish(&store, "c1", vec![head("a", "Plan.md", 1, "d0"), saved]).await;
    let walked = store.walk(walk(None, 10)).await.unwrap();
    assert_eq!(
        walked
            .iter()
            .map(|row| (row.artifact.artifact.as_str(), row.artifact.app.clone()))
            .collect::<Vec<_>>(),
        vec![("b", Some(app.clone())), ("a", None)]
    );
    let recents = store.walk(recent("kai", None, 10)).await.unwrap();
    assert_eq!(recents[0].artifact.app, Some(app.clone()));
    let facets = store
        .chat_facets(
            None,
            crate::application::KindsBound {
                chats: 10,
                artifacts: 10,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(facets.len(), 1);
    assert_eq!(
        facets[0]
            .facets
            .iter()
            .map(|facet| facet.app.clone())
            .collect::<Vec<_>>(),
        vec![None, Some(app)]
    );
    nessa_local_database::rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch(
            "PRAGMA ignore_check_constraints = ON; \
             UPDATE artifact_listing SET app = 'Not An App' WHERE artifact = 'b';",
        )
        .unwrap();
    assert!(store.walk(walk(None, 10)).await.is_err());
}

fn columns(store: &LocalArtifactListing) -> Vec<(String, String, bool)> {
    let connection = store.connection.lock().unwrap();
    let mut statement = connection
        .prepare("SELECT name, type, \"notnull\" FROM pragma_table_info('artifact_listing')")
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

const VERSION_3: &str = "CREATE TABLE listing_identity (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    incarnation TEXT NOT NULL,
    seeded INTEGER NOT NULL CHECK (seeded IN (0, 1)),
    last_seq INTEGER NOT NULL CHECK (last_seq >= 0),
    last_token INTEGER NOT NULL CHECK (last_token >= 0)
) STRICT;
INSERT INTO listing_identity (id, incarnation, seeded, last_seq, last_token)
VALUES (1, lower(hex(randomblob(16))), 0, 0, 0);
CREATE TABLE artifact_owed (
    conversation TEXT PRIMARY KEY NOT NULL,
    token INTEGER NOT NULL
) STRICT;
CREATE INDEX artifact_owed_token ON artifact_owed (token);
CREATE TABLE artifact_listing (
    conversation TEXT NOT NULL,
    artifact TEXT NOT NULL,
    name TEXT NOT NULL,
    name_folded TEXT NOT NULL,
    media_type TEXT NOT NULL,
    size INTEGER NOT NULL CHECK (size > 0),
    version INTEGER NOT NULL CHECK (version > 0),
    digest TEXT NOT NULL,
    recorded_at_ms INTEGER NOT NULL,
    actor_kind TEXT NOT NULL CHECK (actor_kind IN ('agent', 'person')),
    turn TEXT,
    seq INTEGER NOT NULL UNIQUE,
    recent_ms INTEGER NOT NULL,
    PRIMARY KEY (conversation, artifact)
) STRICT;
CREATE INDEX artifact_listing_recent ON artifact_listing (recent_ms, seq);
CREATE TABLE artifact_opened (
    person TEXT NOT NULL,
    conversation TEXT NOT NULL,
    artifact TEXT NOT NULL,
    opened_at_ms INTEGER NOT NULL,
    PRIMARY KEY (person, conversation, artifact)
) STRICT;
CREATE INDEX artifact_opened_recent ON artifact_opened (person, opened_at_ms);
CREATE INDEX artifact_opened_row ON artifact_opened (conversation, artifact);
PRAGMA user_version = 3;";

#[tokio::test]
async fn spec_plugin_010_a_version_3_listing_keeps_its_opened_marks_and_is_owed_again() {
    let directory = tempfile::tempdir().unwrap();
    let path = private(&directory).join("listing.sqlite3");
    drop(LocalArtifactListing::open(&path).unwrap());
    {
        let connection = nessa_local_database::rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "DROP TABLE listing_identity; DROP TABLE artifact_owed; \
                 DROP TABLE artifact_listing; DROP TABLE artifact_opened;",
            )
            .unwrap();
        connection.execute_batch(VERSION_3).unwrap();
        connection
            .execute_batch(
                "UPDATE listing_identity SET incarnation = 'kept', seeded = 1, last_seq = 3, \
                 last_token = 5; \
                 INSERT INTO artifact_listing (conversation, artifact, name, name_folded, \
                 media_type, size, version, digest, recorded_at_ms, actor_kind, turn, seq, \
                 recent_ms) VALUES \
                 ('c1', 'a', 'A.md', 'a.md', 'text/markdown', 3, 1, 'd0', 7, 'agent', NULL, 1, 7), \
                 ('c1', 'b', 'Sheet.md', 'sheet.md', 'text/markdown', 3, 1, 'd1', 7, 'person', \
                  NULL, 2, 7), \
                 ('c2', 'x', 'X.md', 'x.md', 'text/markdown', 3, 1, 'dx', 7, 'agent', NULL, 3, 7); \
                 INSERT INTO artifact_opened (person, conversation, artifact, opened_at_ms) \
                 VALUES ('kai', 'c1', 'b', 400000);",
            )
            .unwrap();
    }

    let store = LocalArtifactListing::open(&path).unwrap();
    let fresh = LocalArtifactListing::open(&private(&directory).join("fresh.sqlite3")).unwrap();
    assert_eq!(columns(&store), columns(&fresh));
    assert_eq!(store.incarnation().await.unwrap(), "kept");
    assert_eq!(store.owed().await.unwrap(), ["c1", "c2"]);
    let token = store.owed_token("c1").await.unwrap().unwrap();
    assert!(token > OwedToken(5));
    assert!(store.owe("c3").await.unwrap() > store.owed_token("c2").await.unwrap().unwrap());

    let app = nessa_types::app_identity::ExtensionAppId::new("student-workspace").unwrap();
    let saved = ListedArtifact {
        actor: crate::application::ListedActor::Person,
        app: Some(app.clone()),
        ..head("b", "Sheet.md", 1, "d1")
    };
    let replaced = store
        .replace("c1", vec![head("a", "A.md", 1, "d0"), saved], token)
        .await
        .unwrap();
    assert_eq!(replaced, Replaced::Cleared);
    let walked = store.walk(recent("kai", None, 10)).await.unwrap();
    assert_eq!(
        walked
            .iter()
            .map(|row| (
                row.artifact.artifact.as_str(),
                row.artifact.app.clone(),
                row.opened_at_ms
            ))
            .collect::<Vec<_>>(),
        vec![
            ("b", Some(app), Some(400_000)),
            ("x", None, None),
            ("a", None, None)
        ]
    );
    assert_eq!(
        rows(&store),
        [
            row("c1", "a", 1, 1),
            row("c2", "x", 1, 3),
            row("c1", "b", 1, 4)
        ]
    );
}

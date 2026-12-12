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
    Walk { below, limit }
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

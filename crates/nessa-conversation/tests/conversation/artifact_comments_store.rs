use super::*;
use nessa_sql::Epoch;

fn conversation(n: u8) -> ConversationId {
    ConversationId::new(&format!("00000000-0000-4000-8000-0000000000{n:02x}")).unwrap()
}

fn artifact(n: u8) -> ArtifactId {
    ArtifactId::from_bytes([n; 16])
}

fn id(n: u16) -> CommentId {
    let mut bytes = [7; 16];
    bytes[..2].copy_from_slice(&n.to_be_bytes());
    CommentId::from_bytes(bytes)
}

fn person(name: &str) -> CommentAuthor {
    CommentAuthor {
        kind: CommentAuthorKind::Person,
        person: name.to_owned(),
        surface: "desktop".to_owned(),
        execution: None,
    }
}

fn private_dir() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&dir.path().join("private")).unwrap();
    let path = dir.path().join("private/comments.sqlite3");
    (dir, path)
}

fn open(path: &std::path::Path) -> SqlArtifactComments {
    SqlArtifactComments::new(SqlStore::sqlite(path, SCHEMA, Epoch::new(1).unwrap()).unwrap())
}

fn store() -> (tempfile::TempDir, SqlArtifactComments) {
    let (dir, path) = private_dir();
    (dir, open(&path))
}

struct Writer {
    chat: ConversationId,
    artifact: ArtifactId,
    author: CommentAuthor,
    at_ms: u64,
}

impl Writer {
    fn new(author: &str) -> Self {
        Self {
            chat: conversation(1),
            artifact: artifact(1),
            author: person(author),
            at_ms: 1_000_000,
        }
    }

    fn ask(&self, request: &str, change: CommentChange) -> CommentWrite {
        CommentWrite {
            conversation: self.chat.clone(),
            artifact: self.artifact,
            principal: self.author.person.clone(),
            request: request.to_owned(),
            author: self.author.clone(),
            at_ms: self.at_ms,
            change,
        }
    }
}

fn thread_change(n: u16) -> CommentChange {
    CommentChange::Thread {
        id: id(n),
        version: 1,
        anchor: Some(CommentAnchor::new("quote", "before ", " after").unwrap()),
        text: CommentText::new(format!("thread {n}")).unwrap(),
    }
}

fn reply_change(thread: u16, n: u16) -> CommentChange {
    CommentChange::Reply {
        thread: id(thread),
        id: id(n),
        text: CommentText::new(format!("reply {n}")).unwrap(),
    }
}

#[tokio::test]
async fn writes_count_changes_and_read_back_in_order() {
    let (_dir, store) = store();
    let writer = Writer::new("ann");
    let first = store
        .write(writer.ask("r1", thread_change(1)))
        .await
        .unwrap();
    assert_eq!(first.changes, 1);
    store
        .write(writer.ask("r2", reply_change(1, 2)))
        .await
        .unwrap();
    let resolved = store
        .write(writer.ask(
            "r3",
            CommentChange::Resolve {
                thread: id(1),
                resolved: true,
            },
        ))
        .await
        .unwrap();
    assert_eq!(resolved.changes, 3);
    assert!(resolved.thread.resolved);
    assert_eq!(resolved.thread.replies.len(), 1);
    assert_eq!(resolved.thread.replies[0].id, id(2));
    let read = store.read(&writer.chat, &writer.artifact).await.unwrap();
    assert_eq!(read.changes, 3);
    assert_eq!(read.threads, vec![resolved.thread]);
}

#[tokio::test]
async fn a_retried_request_writes_nothing_more() {
    let (_dir, store) = store();
    let writer = Writer::new("ann");
    let first = store
        .write(writer.ask("r1", thread_change(1)))
        .await
        .unwrap();
    let again = store
        .write(writer.ask("r1", thread_change(1)))
        .await
        .unwrap();
    assert_eq!(first, again);
    let read = store.read(&writer.chat, &writer.artifact).await.unwrap();
    assert_eq!(read.threads.len(), 1);
    assert_eq!(read.changes, 1);
}

#[tokio::test]
async fn a_reply_to_a_missing_thread_is_refused() {
    let (_dir, store) = store();
    let writer = Writer::new("ann");
    assert_eq!(
        store.write(writer.ask("r1", reply_change(9, 2))).await,
        Err(CommentStoreError::Refused(CommentRefusal::ThreadGone))
    );
    assert_eq!(
        store
            .write(writer.ask(
                "r2",
                CommentChange::Resolve {
                    thread: id(9),
                    resolved: true,
                },
            ))
            .await,
        Err(CommentStoreError::Refused(CommentRefusal::ThreadGone))
    );
}

#[tokio::test]
async fn an_author_is_held_to_the_rate_window() {
    let (_dir, store) = store();
    let mut writer = Writer::new("ann");
    for n in 0..ArtifactCommentLimits::WRITES_PER_WINDOW as u16 {
        store
            .write(writer.ask(&format!("r{n}"), thread_change(n)))
            .await
            .unwrap();
    }
    assert_eq!(
        store.write(writer.ask("over", thread_change(900))).await,
        Err(CommentStoreError::Refused(CommentRefusal::RateLimited))
    );
    let other = Writer::new("bob");
    store
        .write(other.ask("b1", thread_change(901)))
        .await
        .unwrap();
    writer.at_ms += ArtifactCommentLimits::WINDOW_MS + 1;
    store
        .write(writer.ask("later", thread_change(902)))
        .await
        .unwrap();
}

#[tokio::test]
async fn threads_and_replies_stop_at_their_caps() {
    let (_dir, store) = store();
    let mut writer = Writer::new("ann");
    for n in 0..ArtifactCommentLimits::MAX_THREADS as u16 {
        writer.at_ms += ArtifactCommentLimits::WINDOW_MS;
        store
            .write(writer.ask(&format!("t{n}"), thread_change(n)))
            .await
            .unwrap();
    }
    writer.at_ms += ArtifactCommentLimits::WINDOW_MS;
    assert_eq!(
        store.write(writer.ask("full", thread_change(9000))).await,
        Err(CommentStoreError::Refused(CommentRefusal::ThreadsFull))
    );
    for n in 0..ArtifactCommentLimits::MAX_REPLIES as u16 {
        writer.at_ms += ArtifactCommentLimits::WINDOW_MS;
        store
            .write(writer.ask(&format!("p{n}"), reply_change(0, 10_000 + n)))
            .await
            .unwrap();
    }
    writer.at_ms += ArtifactCommentLimits::WINDOW_MS;
    assert_eq!(
        store
            .write(writer.ask("pfull", reply_change(0, 20_000)))
            .await,
        Err(CommentStoreError::Refused(CommentRefusal::RepliesFull))
    );
}

#[tokio::test]
async fn removing_an_artifact_keeps_its_change_count() {
    let (_dir, store) = store();
    let writer = Writer::new("ann");
    store
        .write(writer.ask("r1", thread_change(1)))
        .await
        .unwrap();
    store
        .write(writer.ask("r2", reply_change(1, 2)))
        .await
        .unwrap();
    store
        .remove_artifact(&writer.chat, &writer.artifact)
        .await
        .unwrap();
    store
        .remove_artifact(&writer.chat, &writer.artifact)
        .await
        .unwrap();
    let read = store.read(&writer.chat, &writer.artifact).await.unwrap();
    assert!(read.threads.is_empty());
    assert_eq!(read.changes, 2);
}

#[tokio::test]
async fn an_erased_chat_refuses_every_later_write() {
    let (_dir, store) = store();
    let writer = Writer::new("ann");
    store
        .write(writer.ask("r1", thread_change(1)))
        .await
        .unwrap();
    let mut other = Writer::new("ann");
    other.chat = conversation(2);
    store
        .write(other.ask("o1", thread_change(1)))
        .await
        .unwrap();
    store.erase_conversation(&writer.chat, 5).await.unwrap();
    store.erase_conversation(&writer.chat, 6).await.unwrap();
    assert_eq!(
        store.write(writer.ask("r1", thread_change(1))).await,
        Err(CommentStoreError::ChatGone)
    );
    assert_eq!(
        store.write(writer.ask("r2", thread_change(2))).await,
        Err(CommentStoreError::ChatGone)
    );
    let read = store.read(&writer.chat, &writer.artifact).await.unwrap();
    assert!(read.threads.is_empty());
    assert_eq!(read.changes, 0);
    let kept = store.read(&other.chat, &other.artifact).await.unwrap();
    assert_eq!(kept.threads.len(), 1);
}

#[tokio::test]
async fn a_stored_row_outside_the_caps_reads_as_corrupt() {
    let (_dir, path) = private_dir();
    let store = open(&path);
    let writer = Writer::new("ann");
    store
        .write(writer.ask("r1", thread_change(1)))
        .await
        .unwrap();
    drop(store);
    let raw = nessa_local_database::rusqlite::Connection::open(&path).unwrap();
    raw.execute(
        "UPDATE threads SET body = ?1",
        [String::from("x").repeat(ArtifactCommentLimits::MAX_TEXT_BYTES + 1)],
    )
    .unwrap();
    drop(raw);
    let store = open(&path);
    assert!(matches!(
        store.read(&writer.chat, &writer.artifact).await,
        Err(CommentStoreError::Corrupt(_))
    ));
}

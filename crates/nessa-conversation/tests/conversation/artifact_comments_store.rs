use super::*;
use nessa_sql::Epoch;
use std::collections::HashMap;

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

async fn writes_count_changes_and_read_back_in_order(store: &SqlArtifactComments) {
    let writer = Writer::new("ann");
    let first = store
        .write(writer.ask("r1", thread_change(1)))
        .await
        .unwrap();
    assert_eq!(first.changes, 1);
    let replied = store
        .write(writer.ask("r2", reply_change(1, 2)))
        .await
        .unwrap();
    assert_eq!(replied.thread.reply_count, 1);
    assert_eq!(replied.thread.replies.len(), 1);
    assert_eq!(replied.thread.replies[0].id, id(2));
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
    assert!(resolved.thread.replies.is_empty());
    assert_eq!(resolved.thread.reply_count, 1);
    assert_eq!(
        resolved.thread.earlier(),
        Some(ArtifactCommentLimits::PAST_NEWEST)
    );
    let read = store
        .read(&writer.chat, &writer.artifact, None)
        .await
        .unwrap();
    assert_eq!(read.changes, 3);
    assert!(!read.more);
    let mut whole = resolved.thread;
    whole.replies = replied.thread.replies;
    assert_eq!(read.threads, vec![whole]);
    let replies = store
        .replies(
            &writer.chat,
            &writer.artifact,
            id(1),
            ArtifactCommentLimits::PAST_NEWEST,
        )
        .await
        .unwrap();
    assert_eq!(replies.newest_first.len(), 1);
    assert!(!replies.more);
    assert_eq!(
        store
            .replies(
                &writer.chat,
                &writer.artifact,
                id(9),
                ArtifactCommentLimits::PAST_NEWEST
            )
            .await,
        Err(CommentStoreError::Refused(CommentRefusal::ThreadGone))
    );
}

async fn pages_follow_creation_order(store: &SqlArtifactComments) {
    let mut writer = Writer::new("ann");
    let threads = ArtifactCommentLimits::PAGE_THREADS as u16 + 3;
    for n in 0..threads {
        writer.at_ms += ArtifactCommentLimits::WINDOW_MS;
        store
            .write(writer.ask(&format!("t{n}"), thread_change(n)))
            .await
            .unwrap();
    }
    for n in 0..ArtifactCommentLimits::PAGE_REPLIES as u16 + 4 {
        writer.at_ms += ArtifactCommentLimits::WINDOW_MS;
        store
            .write(writer.ask(&format!("p{n}"), reply_change(0, 1000 + n)))
            .await
            .unwrap();
    }
    let first = store
        .read(&writer.chat, &writer.artifact, None)
        .await
        .unwrap();
    assert!(first.more);
    assert_eq!(first.threads.len(), ArtifactCommentLimits::PAGE_THREADS);
    let busy = &first.threads[0];
    assert_eq!(busy.reply_count, ArtifactCommentLimits::PAGE_REPLIES + 4);
    assert_eq!(busy.replies.len(), ArtifactCommentLimits::PAGE_REPLIES);
    assert_eq!(
        busy.replies.last().unwrap().id,
        id(1000 + ArtifactCommentLimits::PAGE_REPLIES as u16 + 3)
    );
    let older = store
        .replies(
            &writer.chat,
            &writer.artifact,
            id(0),
            busy.earlier().unwrap(),
        )
        .await
        .unwrap();
    let older: Vec<CommentId> = older
        .newest_first
        .iter()
        .rev()
        .map(|reply| reply.id)
        .collect();
    assert_eq!(older, (1000..1004).map(id).collect::<Vec<_>>());
    let rest = store
        .read(
            &writer.chat,
            &writer.artifact,
            first.threads.last().map(|thread| thread.position),
        )
        .await
        .unwrap();
    assert!(!rest.more);
    let ids: Vec<CommentId> = first
        .threads
        .iter()
        .chain(&rest.threads)
        .map(|thread| thread.id)
        .collect();
    assert_eq!(ids, (0..threads).map(id).collect::<Vec<_>>());
}

async fn a_retried_request_writes_nothing_more(store: &SqlArtifactComments) {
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
    let read = store
        .read(&writer.chat, &writer.artifact, None)
        .await
        .unwrap();
    assert_eq!(read.threads.len(), 1);
    assert_eq!(read.changes, 1);
    let mut other_text = writer.ask("r1", thread_change(1));
    other_text.change = CommentChange::Thread {
        id: id(1),
        version: 1,
        anchor: None,
        text: CommentText::new("something else").unwrap(),
    };
    assert_eq!(
        store.write(other_text).await,
        Err(CommentStoreError::Conflict)
    );
    let mut other_artifact = writer.ask("r1", thread_change(1));
    other_artifact.artifact = artifact(2);
    assert_eq!(
        store.write(other_artifact).await,
        Err(CommentStoreError::Conflict)
    );
    let mut another_person = Writer::new("bob");
    another_person.at_ms = writer.at_ms;
    let theirs = store
        .write(another_person.ask("r1", thread_change(2)))
        .await
        .unwrap();
    assert_eq!(theirs.thread.id, id(2));
}

async fn a_reply_to_a_missing_thread_is_refused(store: &SqlArtifactComments) {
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

async fn an_author_is_held_to_the_rate_window(store: &SqlArtifactComments) {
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

async fn an_apps_window_is_its_own(store: &SqlArtifactComments) {
    let of = |app: &str| Writer {
        author: CommentAuthor::for_app(
            "ann",
            &nessa_types::app_identity::ExtensionAppId::new(app).unwrap(),
        ),
        ..Writer::new("ann")
    };
    let notes = of("notes");
    for n in 0..ArtifactCommentLimits::WRITES_PER_WINDOW as u16 {
        store
            .write(notes.ask(&format!("r{n}"), thread_change(n)))
            .await
            .unwrap();
    }
    assert_eq!(
        store.write(notes.ask("over", thread_change(900))).await,
        Err(CommentStoreError::Refused(CommentRefusal::RateLimited))
    );
    for (n, writer) in [(901, Writer::new("ann")), (902, of("tasks"))] {
        store
            .write(writer.ask(&format!("own{n}"), thread_change(n)))
            .await
            .unwrap();
    }
}

async fn threads_and_replies_stop_at_their_caps(store: &SqlArtifactComments) {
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

async fn removing_an_artifact_keeps_its_change_count(store: &SqlArtifactComments) {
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
    let read = store
        .read(&writer.chat, &writer.artifact, None)
        .await
        .unwrap();
    assert!(read.threads.is_empty());
    assert_eq!(read.changes, 2);
    assert_eq!(
        store.change_counts(&writer.chat).await.unwrap(),
        HashMap::from([(writer.artifact, 2)])
    );
}

async fn an_erased_chat_refuses_every_later_write(store: &SqlArtifactComments) {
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
    let read = store
        .read(&writer.chat, &writer.artifact, None)
        .await
        .unwrap();
    assert!(read.threads.is_empty());
    assert_eq!(read.changes, 0);
    let kept = store
        .read(&other.chat, &other.artifact, None)
        .await
        .unwrap();
    assert_eq!(kept.threads.len(), 1);
}

async fn a_delete_racing_a_write_leaves_no_comment(store: &SqlArtifactComments) {
    for n in 10..40u8 {
        let mut writer = Writer::new(&format!("racer-{n}"));
        writer.chat = conversation(n);
        let (written, erased) = tokio::join!(
            store.write(writer.ask("w", thread_change(1))),
            store.erase_conversation(&writer.chat, 9),
        );
        erased.unwrap();
        assert!(matches!(written, Ok(_) | Err(CommentStoreError::ChatGone)));
        let read = store
            .read(&writer.chat, &writer.artifact, None)
            .await
            .unwrap();
        assert!(read.threads.is_empty(), "chat {n} kept a comment");
        assert_eq!(read.changes, 0);
    }
}

async fn one_author_racing_across_chats_stays_in_the_window(store: &SqlArtifactComments) {
    let writes = (0..ArtifactCommentLimits::WRITES_PER_WINDOW as u8 + 10).map(|n| {
        let mut writer = Writer::new("busy");
        writer.chat = conversation(100 + n);
        async move { store.write(writer.ask("w", thread_change(1))).await }
    });
    let written = futures_util::future::join_all(writes).await;
    let accepted = written.iter().filter(|answer| answer.is_ok()).count();
    assert_eq!(accepted, ArtifactCommentLimits::WRITES_PER_WINDOW);
    assert!(written.iter().all(|answer| matches!(
        answer,
        Ok(_) | Err(CommentStoreError::Refused(CommentRefusal::RateLimited))
    )));
}

macro_rules! suite {
    ($open:expr) => {
        writes_count_changes_and_read_back_in_order(&$open()).await;
        pages_follow_creation_order(&$open()).await;
        a_retried_request_writes_nothing_more(&$open()).await;
        a_reply_to_a_missing_thread_is_refused(&$open()).await;
        an_author_is_held_to_the_rate_window(&$open()).await;
        an_apps_window_is_its_own(&$open()).await;
        threads_and_replies_stop_at_their_caps(&$open()).await;
        removing_an_artifact_keeps_its_change_count(&$open()).await;
        an_erased_chat_refuses_every_later_write(&$open()).await;
        a_delete_racing_a_write_leaves_no_comment(&$open()).await;
        one_author_racing_across_chats_stays_in_the_window(&$open()).await;
    };
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_comment_store_holds_its_rules_on_sqlite() {
    let mut kept = Vec::new();
    let mut open = || {
        let (dir, store) = store();
        kept.push(dir);
        store
    };
    suite!(open);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_comment_store_holds_its_rules_on_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        return;
    };
    let database =
        nessa_sql::BlockingDatabase::open(&url, nessa_sql::PoolOptions::default()).unwrap();
    let mut made = 0;
    let mut open = || {
        made += 1;
        let target = nessa_sql::PostgresTarget {
            database: database.clone(),
            schema: format!("artifact_comments_{}_{made}", std::process::id()),
        };
        SqlArtifactComments::new(
            SqlStore::postgres(&target, SCHEMA, Epoch::new(1).unwrap()).unwrap(),
        )
    };
    suite!(open);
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
        store.read(&writer.chat, &writer.artifact, None).await,
        Err(CommentStoreError::Corrupt(_))
    ));
}

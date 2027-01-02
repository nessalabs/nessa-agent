use crate::support::*;
use nessa_agent_ports::agent_execution::{permissions::ActionContext, sessions::ArtifactId};
use nessa_artifacts::{
    application::{
        ArtifactStoreError, ArtifactWrite, AuditAction, CommentWrite, RecordsError, VersionAsk,
    },
    domain::{
        outdated, ArtifactCommentLimits, CommentAnchor, CommentAuthorKind, CommentChange,
        CommentId, CommentRefusal, CommentText, Refusal, VersionText,
    },
    infrastructure::RecordsFault,
};
use std::collections::HashMap;

fn id(n: u16) -> CommentId {
    let mut bytes = [7; 16];
    bytes[..2].copy_from_slice(&n.to_be_bytes());
    CommentId::from_bytes(bytes)
}

struct Writer {
    artifact: ArtifactId,
    person: String,
    at_ms: u64,
}

impl Writer {
    fn new(artifact: ArtifactId, person: &str) -> Self {
        Self {
            artifact,
            person: person.to_owned(),
            at_ms: 1_000_000,
        }
    }

    fn ask(&self, request: &str, change: CommentChange) -> CommentWrite {
        CommentWrite {
            artifact: self.artifact,
            by: ActionContext::new(self.person.clone(), "desktop", request).unwrap(),
            written_by: CommentAuthorKind::Person,
            execution: None,
            at_ms: self.at_ms,
            change,
        }
    }

    fn later(&mut self) {
        self.at_ms += ArtifactCommentLimits::WINDOW_MS;
    }
}

fn thread(n: u16) -> CommentChange {
    CommentChange::Thread {
        id: id(n),
        version: 1,
        anchor: Some(CommentAnchor::new("quote", "before ", " after").unwrap()),
        text: CommentText::new(format!("thread {n}")).unwrap(),
    }
}

fn reply(to: u16, n: u16) -> CommentChange {
    CommentChange::Reply {
        thread: id(to),
        id: id(n),
        text: CommentText::new(format!("reply {n}")).unwrap(),
    }
}

fn resolve(n: u16, resolved: bool) -> CommentChange {
    CommentChange::Resolve {
        thread: id(n),
        resolved,
    }
}

pub async fn thread_on(world: &World, artifact: ArtifactId) -> ArtifactId {
    let ann = Writer::new(artifact, "ann");
    let write = ann.ask("thread", thread(1));
    let written = world.store.comment(write).await.unwrap();
    ArtifactId::parse(&written.thread.id.to_string()).unwrap()
}

fn comment_refused(refusal: CommentRefusal) -> ArtifactStoreError {
    ArtifactStoreError::Records(RecordsError::CommentRefused(refusal))
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_016_comments_read_back_in_order_and_move_the_change_number() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let ann = Writer::new(made.id, "ann");
        let told = world.store.changes();
        let first = world.store.comment(ann.ask("r1", thread(1))).await.unwrap();
        assert!(told.has_changed().unwrap());
        assert_eq!((first.change, first.newest), (made.change + 1, 1));
        let replied = world
            .store
            .comment(ann.ask("r2", reply(1, 2)))
            .await
            .unwrap();
        assert_eq!(replied.thread.reply_count, 1);
        assert_eq!(replied.thread.replies[0].id, id(2));
        let resolved = world
            .store
            .comment(ann.ask("r3", resolve(1, true)))
            .await
            .unwrap();
        assert_eq!(resolved.change, made.change + 3);
        assert!(resolved.thread.resolved && resolved.thread.replies.is_empty());
        let read = world.store.comments(made.id, 0).await.unwrap();
        assert_eq!((read.change, read.newest), (resolved.change, 1));
        assert!(!read.more);
        let mut whole = resolved.thread;
        whole.replies = replied.thread.replies;
        assert_eq!(read.threads, vec![whole], "{}", world.kind);
        assert_eq!(
            world.store.artifact(made.id).await.unwrap().unwrap().change,
            resolved.change
        );
        let past = ArtifactCommentLimits::PAST_NEWEST;
        let replies = world.store.replies(made.id, id(1), past).await.unwrap();
        assert_eq!((replies.newest_first.len(), replies.more), (1, false));
        assert_eq!(
            world.store.replies(made.id, id(9), past).await,
            Err(comment_refused(CommentRefusal::ThreadGone))
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_016_pages_follow_creation_order() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let mut ann = Writer::new(made.id, "ann");
        let threads = ArtifactCommentLimits::PAGE_THREADS as u16 + 3;
        for n in 0..threads {
            ann.later();
            let write = ann.ask(&format!("t{n}"), thread(n));
            world.store.comment(write).await.unwrap();
        }
        for n in 0..ArtifactCommentLimits::PAGE_REPLIES as u16 + 4 {
            ann.later();
            let write = ann.ask(&format!("p{n}"), reply(0, 1000 + n));
            world.store.comment(write).await.unwrap();
        }
        let first = world.store.comments(made.id, 0).await.unwrap();
        assert!(first.more);
        assert_eq!(first.threads.len(), ArtifactCommentLimits::PAGE_THREADS);
        let busy = &first.threads[0];
        assert_eq!(busy.reply_count, ArtifactCommentLimits::PAGE_REPLIES + 4);
        assert_eq!(busy.replies.len(), ArtifactCommentLimits::PAGE_REPLIES);
        let older = world
            .store
            .replies(made.id, id(0), busy.earlier().unwrap())
            .await
            .unwrap();
        let older: Vec<CommentId> = older.newest_first.iter().rev().map(|r| r.id).collect();
        assert_eq!(older, (1000..1004).map(id).collect::<Vec<_>>());
        let rest = world
            .store
            .comments(made.id, first.threads.last().unwrap().position)
            .await
            .unwrap();
        assert!(!rest.more);
        let all = first.threads.iter().chain(&rest.threads);
        assert_eq!(
            all.map(|thread| thread.id).collect::<Vec<_>>(),
            (0..threads).map(id).collect::<Vec<_>>(),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_016_a_cursor_past_every_comment_ends_the_page() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let ann = Writer::new(made.id, "ann");
        world.store.comment(ann.ask("t", thread(1))).await.unwrap();
        world
            .store
            .comment(ann.ask("r", reply(1, 2)))
            .await
            .unwrap();
        let after = world.store.comments(made.id, u64::MAX).await.unwrap();
        assert!(after.threads.is_empty(), "{}", world.kind);
        let before = world.store.replies(made.id, id(1), u64::MAX).await.unwrap();
        assert_eq!(before.newest_first.len(), 1, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_017_a_retried_comment_writes_nothing_more() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let ann = Writer::new(made.id, "ann");
        world.records_faults.next(RecordsFault::OutcomeLost);
        assert!(world.store.comment(ann.ask("r1", thread(1))).await.is_err());
        let again = world.store.comment(ann.ask("r1", thread(1))).await.unwrap();
        assert!(!again.added, "{}", world.kind);
        assert_eq!(again.thread.id, id(1));
        let read = world.store.comments(made.id, 0).await.unwrap();
        assert_eq!((read.threads.len(), read.change), (1, made.change + 1));
        let mut other = ann.ask("r1", thread(1));
        other.change = CommentChange::Thread {
            id: id(1),
            version: 1,
            anchor: None,
            text: CommentText::new("something else").unwrap(),
        };
        assert_eq!(
            world.store.comment(other).await,
            Err(refused(Refusal::RequestConflict))
        );
        let bob = Writer::new(made.id, "bob");
        let theirs = world.store.comment(bob.ask("r1", thread(2))).await.unwrap();
        assert!(theirs.added);
        assert_eq!(theirs.thread.id, id(2));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_018_a_comment_needs_its_thread_version_and_artifact() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let ann = Writer::new(made.id, "ann");
        for (request, change) in [("r1", reply(9, 2)), ("r2", resolve(9, true))] {
            assert_eq!(
                world.store.comment(ann.ask(request, change)).await,
                Err(comment_refused(CommentRefusal::ThreadGone))
            );
        }
        let later = CommentChange::Thread {
            id: id(1),
            version: 2,
            anchor: None,
            text: CommentText::new("too early").unwrap(),
        };
        assert_eq!(
            world.store.comment(ann.ask("r3", later)).await,
            Err(refused(Refusal::NotFound))
        );
        let nowhere = Writer::new(fresh(), "ann");
        assert_eq!(
            world.store.comment(nowhere.ask("r4", thread(1))).await,
            Err(refused(Refusal::NotFound))
        );
        assert_eq!(
            world.store.artifact(made.id).await.unwrap().unwrap().change,
            made.change,
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_018_a_deleted_artifact_takes_its_comments_with_it() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let ann = Writer::new(made.id, "ann");
        world.store.comment(ann.ask("r1", thread(1))).await.unwrap();
        world.store.delete(made.id, by("delete"), 9).await.unwrap();
        for request in ["r1", "r2"] {
            assert_eq!(
                world.store.comment(ann.ask(request, thread(1))).await,
                Err(refused(Refusal::NotFound))
            );
        }
        assert_eq!(
            world.store.comments(made.id, 0).await,
            Err(refused(Refusal::NotFound))
        );
        if let Some(sql) = &world.sql {
            for table in ["comment_threads", "comment_replies", "comment_receipts"] {
                let left: u64 = sql
                    .read(move |tx| {
                        Ok::<_, RecordsError>(
                            tx.query_one(
                                &format!("SELECT CAST(COUNT(*) AS BIGINT) FROM {table}"),
                                &[],
                            )?
                            .get(0)?,
                        )
                    })
                    .unwrap();
                assert_eq!(left, 0, "{} {table}", world.kind);
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_018_a_deletion_racing_a_comment_leaves_no_comment() {
    for world in worlds() {
        for n in 10..30u8 {
            let made = world.publish(n, "plan.md", "one").await;
            let ann = Writer::new(made.id, &format!("racer-{n}"));
            let (written, deleted) = tokio::join!(
                world.store.comment(ann.ask("w", thread(1))),
                world.store.delete(made.id, by("delete"), 9),
            );
            deleted.unwrap();
            assert!(written.is_ok() || written == Err(refused(Refusal::NotFound)));
            assert!(!world.store.holds_thread(made.id, id(1)).await.unwrap());
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_018_a_deleted_chat_keeps_the_comments() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let ann = Writer::new(made.id, "ann");
        world.store.comment(ann.ask("r1", thread(1))).await.unwrap();
        world
            .store
            .release_chat(
                chat(1),
                crate::support::ann(),
                nessa_artifacts::application::ChatArtifacts::Keep,
                by("gone"),
                9,
            )
            .await
            .unwrap();
        let read = world.store.comments(made.id, 0).await.unwrap();
        assert_eq!(read.threads.len(), 1, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_019_an_author_is_held_to_the_rate_window() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let mut ann = Writer::new(made.id, "ann");
        for n in 0..ArtifactCommentLimits::WRITES_PER_WINDOW as u16 {
            let write = ann.ask(&format!("r{n}"), thread(n));
            world.store.comment(write).await.unwrap();
        }
        assert_eq!(
            world.store.comment(ann.ask("over", thread(900))).await,
            Err(comment_refused(CommentRefusal::RateLimited))
        );
        let bob = Writer::new(made.id, "bob");
        world
            .store
            .comment(bob.ask("b1", thread(901)))
            .await
            .unwrap();
        ann.at_ms += ArtifactCommentLimits::WINDOW_MS + 1;
        world
            .store
            .comment(ann.ask("later", thread(902)))
            .await
            .unwrap();
        ann.at_ms -= ArtifactCommentLimits::WINDOW_MS / 2;
        world
            .store
            .comment(ann.ask("clock went back", thread(903)))
            .await
            .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_019_a_plugin_is_counted_apart_from_its_person() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let write = |surface: &str, request: &str, n: u16| {
            let mut write = Writer::new(made.id, "ann").ask(request, thread(n));
            write.by = ActionContext::new("ann", surface, request).unwrap();
            write
        };
        for n in 0..ArtifactCommentLimits::WRITES_PER_WINDOW as u16 {
            let write = write("app:notes", &format!("r{n}"), n);
            world.store.comment(write).await.unwrap();
        }
        assert_eq!(
            world.store.comment(write("app:notes", "over", 900)).await,
            Err(comment_refused(CommentRefusal::RateLimited)),
            "{}",
            world.kind
        );
        for (surface, n) in [("desktop", 901), ("app:tasks", 902)] {
            let write = write(surface, &format!("own{n}"), n);
            world.store.comment(write).await.unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_019_one_author_racing_across_artifacts_stays_in_the_window() {
    for world in worlds() {
        let mut made = Vec::new();
        for n in 0..ArtifactCommentLimits::WRITES_PER_WINDOW as u8 + 10 {
            made.push(world.publish(n, "plan.md", "one").await.id);
        }
        let writes = made.iter().map(|artifact| {
            let busy = Writer::new(*artifact, "busy");
            let store = world.store.clone();
            tokio::spawn(async move { store.comment(busy.ask("w", thread(1))).await })
        });
        let mut accepted = 0;
        for write in writes.collect::<Vec<_>>() {
            match write.await.unwrap() {
                Ok(_) => accepted += 1,
                Err(error) => {
                    assert_eq!(error, comment_refused(CommentRefusal::RateLimited));
                }
            }
        }
        assert_eq!(
            accepted,
            ArtifactCommentLimits::WRITES_PER_WINDOW,
            "{}",
            world.kind
        );
    }
}

async fn stops_at_its_caps(world: World) {
    let made = world.publish(1, "plan.md", "one").await;
    let mut ann = Writer::new(made.id, "ann");
    for n in 0..ArtifactCommentLimits::MAX_THREADS as u16 {
        ann.later();
        let write = ann.ask(&format!("t{n}"), thread(n));
        world.store.comment(write).await.unwrap();
    }
    ann.later();
    assert_eq!(
        world.store.comment(ann.ask("full", thread(9000))).await,
        Err(comment_refused(CommentRefusal::ThreadsFull))
    );
    for n in 0..ArtifactCommentLimits::MAX_REPLIES as u16 {
        ann.later();
        let write = ann.ask(&format!("p{n}"), reply(0, 10_000 + n));
        world.store.comment(write).await.unwrap();
    }
    ann.later();
    assert_eq!(
        world
            .store
            .comment(ann.ask("rfull", reply(0, 20_000)))
            .await,
        Err(comment_refused(CommentRefusal::RepliesFull)),
        "{}",
        world.kind
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_019_threads_and_replies_stop_at_their_caps() {
    let tasks: Vec<_> = worlds()
        .into_iter()
        .map(|world| tokio::spawn(stops_at_its_caps(world)))
        .collect();
    for task in tasks {
        task.await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_016_open_threads_are_counted_for_a_chats_artifacts() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let quiet = world.publish(1, "quiet.md", "one").await;
        let elsewhere = world.publish(2, "other.md", "one").await;
        let ann = Writer::new(made.id, "ann");
        for n in 1..=3 {
            let write = ann.ask(&format!("t{n}"), thread(n));
            world.store.comment(write).await.unwrap();
        }
        world
            .store
            .comment(ann.ask("done", resolve(2, true)))
            .await
            .unwrap();
        let other = Writer::new(elsewhere.id, "ann");
        world
            .store
            .comment(other.ask("t", thread(1)))
            .await
            .unwrap();
        let open = world.store.open_threads(chat(1)).await.unwrap();
        assert_eq!(open, HashMap::from([(made.id, 2)]), "{}", world.kind);
        assert!(!open.contains_key(&quiet.id));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_010_a_version_answers_only_a_comment_its_artifact_holds() {
    for world in worlds() {
        let document = |name: &str| {
            let mut write = publish(1, name);
            write.version = draft("text/markdown");
            write
        };
        let made = |name: &'static str| world.store.write("one".into(), document(name));
        made("plan.md").await.unwrap();
        let other = made("other.md").await.unwrap();
        let comment = thread_on(&world, other.id).await;
        let answering = |name: &str| ArtifactWrite {
            ask: VersionAsk::Patch {
                from: 1,
                comment: Some(comment),
            },
            ..document(name)
        };
        assert_eq!(
            world.store.write("two".into(), answering("plan.md")).await,
            Err(refused(Refusal::CommentGone)),
            "{}",
            world.kind
        );
        assert_eq!(world.files().await, 2);
        let written = world
            .store
            .write("two".into(), answering("other.md"))
            .await
            .unwrap();
        assert_eq!(written.version, 2);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_010_resolving_a_thread_is_kept_with_who_when_and_what_it_was() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "one").await;
        let mut ann = Writer::new(made.id, "ann");
        world.store.comment(ann.ask("r1", thread(1))).await.unwrap();
        for (request, resolved) in [("r2", true), ("r3", false)] {
            ann.at_ms += 1;
            world
                .store
                .comment(ann.ask(request, resolve(1, resolved)))
                .await
                .unwrap();
        }
        let audit = world.store.audit(made.id).await.unwrap();
        let kept: Vec<_> = audit[audit.len() - 2..]
            .iter()
            .map(|entry| {
                (
                    entry.action,
                    entry.change,
                    entry.by.request_id(),
                    entry.at_ms,
                    entry.before.clone().unwrap(),
                    entry.after.clone().unwrap(),
                )
            })
            .collect();
        let (open, resolved) = (format!("{} open", id(1)), format!("{} resolved", id(1)));
        assert_eq!(
            kept,
            [
                (
                    AuditAction::ThreadResolved,
                    made.change + 2,
                    "r2",
                    1_000_001,
                    open.clone(),
                    resolved.clone()
                ),
                (
                    AuditAction::ThreadReopened,
                    made.change + 3,
                    "r3",
                    1_000_002,
                    resolved,
                    open
                ),
            ],
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stored_comment_outside_the_caps_reads_as_corrupt() {
    for world in worlds() {
        let Some(sql) = &world.sql else { continue };
        let made = world.publish(1, "plan.md", "one").await;
        let ann = Writer::new(made.id, "ann");
        world.store.comment(ann.ask("r1", thread(1))).await.unwrap();
        let long = "x".repeat(ArtifactCommentLimits::MAX_TEXT_BYTES + 1);
        sql.write(move |tx| {
            tx.execute("UPDATE comment_threads SET body = ?", &[&long])?;
            Ok::<_, RecordsError>(())
        })
        .unwrap();
        assert!(matches!(
            world.store.comments(made.id, 0).await,
            Err(ArtifactStoreError::Records(RecordsError::Corrupt(_)))
        ));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_037_relative_position_comment_anchors_roundtrip() {
    for world in worlds() {
        let made = world.publish(1, "plan.md", "hello world").await;
        let ann = Writer::new(made.id, "ann");
        let start = vec![1, 2, 3, 4];
        let end = vec![5, 6, 7, 8, 9];
        let anchor = CommentAnchor::new("hello", "", " world")
            .unwrap()
            .with_relative_positions(start.clone(), end.clone())
            .unwrap();
        let change = CommentChange::Thread {
            id: id(1),
            version: 1,
            anchor: Some(anchor.clone()),
            text: CommentText::new("CRDT anchored note").unwrap(),
        };
        let written = world.store.comment(ann.ask("r1", change)).await.unwrap();
        assert_eq!(
            written.thread.anchor.as_ref(),
            Some(&anchor),
            "{}",
            world.kind
        );
        assert_eq!(
            written
                .thread
                .anchor
                .as_ref()
                .and_then(CommentAnchor::relative_positions),
            Some((start.as_slice(), end.as_slice())),
            "{}",
            world.kind
        );
        let read = world.store.comments(made.id, 0).await.unwrap();
        assert_eq!(read.threads.len(), 1, "{}", world.kind);
        assert_eq!(
            read.threads[0].anchor.as_ref(),
            Some(&anchor),
            "{}",
            world.kind
        );
        let rewritten = VersionText::Text(b"goodbye".to_vec());
        assert!(!outdated(&read.threads[0], 2, &rewritten), "{}", world.kind);
        assert!(
            outdated(&read.threads[0], 2, &VersionText::Unanchorable),
            "{}",
            world.kind
        );
    }
}

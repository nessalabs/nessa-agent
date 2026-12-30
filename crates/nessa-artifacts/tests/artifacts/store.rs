use crate::{comments, support::*};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::{
    permissions::ActionContext,
    sessions::{ArtifactId, ArtifactReplacement, PublishedFile},
};
use nessa_artifacts::{
    application::{ArtifactBytes, ArtifactStoreError, BytesError, RecordsError, StoredFile},
    application::{
        ArtifactOwner, ArtifactWrite, AuditAction, Changed, ChatArtifacts, FencedChat,
        RequestScope, UnlinkBy, VersionAsk, WriteRequest, WriteTarget,
    },
    domain::{
        BlobName, Place, Refusal, RoomLeft, WholeWriter, MAX_CHAT_LINKS, MAX_RECEIPTS, MAX_VERSIONS,
    },
    infrastructure::{ArtifactFiles, BytesFault, Gate, RecordsFault, SqlArtifactRecords},
};
use nessa_auth_ports::{
    application::group_admin::GroupResources,
    domain::{AppNamespace, GroupRefusal, OrganizationId, Owner, PrincipalId},
};
use nessa_data::{params, Epoch, SqlError};
use nessa_timer::clock;
use std::time::Duration;

fn sized(size: u64) -> StoredFile {
    let blob = BlobName::fresh();
    let mut digest = [0; 32];
    digest.copy_from_slice(blob.to_string().as_bytes());
    StoredFile {
        blob,
        digest: Sha256Digest::from_bytes(digest),
        size,
        first_line: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_001_stop_between_bytes_and_record() {
    for world in worlds() {
        let first = world.publish(1, "plan.txt", "one").await;
        std::mem::forget(world.store.place(b"two".to_vec()).await.unwrap());
        assert_eq!(world.files().await, 2, "{}", world.kind);

        let restarted = world.restarted();
        assert_eq!(world.text(first.id, 1).await, "one");
        assert_eq!(restarted.versions(first.id).await.unwrap().len(), 1);
        assert_eq!(restarted.sweep().await.unwrap(), 0);
        assert_eq!(world.files().await, 1, "{}", world.kind);
        assert_eq!(world.text(first.id, 1).await, "one");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_001_bytes_that_cannot_be_written_record_nothing() {
    for world in worlds() {
        world.bytes_faults.next(BytesFault::Offline);
        let failed = world
            .store
            .write(b"one".to_vec(), publish(1, "plan.txt"))
            .await;
        assert!(matches!(
            failed,
            Err(ArtifactStoreError::Bytes(BytesError::Unavailable(_)))
        ));
        assert!(world.store.in_chat(chat(1)).await.unwrap().is_empty());
        assert_eq!(world.files().await, 0);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_001_a_refused_write_leaves_no_file() {
    for world in worlds() {
        let first = world.publish(1, "plan.txt", "one").await;
        world.publish(1, "plan.txt", "two").await;
        let stale = world
            .store
            .write(b"three".to_vec(), revise(first.id, 1))
            .await;
        assert_eq!(stale, Err(refused(Refusal::Stale)));
        world.records_faults.next(RecordsFault::Deposed);
        let deposed = world
            .store
            .write(b"three".to_vec(), revise(first.id, 2))
            .await;
        assert_eq!(
            deposed,
            Err(ArtifactStoreError::Records(RecordsError::Deposed))
        );
        assert_eq!(world.files().await, 2, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_001_an_unknown_outcome_keeps_the_file() {
    for world in worlds() {
        world.records_faults.next(RecordsFault::OutcomeLost);
        let unknown = world
            .store
            .write(b"one".to_vec(), asked(publish(1, "plan.txt"), "r1"))
            .await;
        assert!(matches!(
            unknown,
            Err(ArtifactStoreError::Records(RecordsError::Unavailable(_)))
        ));
        world.records_faults.next(RecordsFault::Offline);
        let _ = world
            .store
            .write(b"two".to_vec(), asked(publish(1, "other.txt"), "r2"))
            .await;
        assert_eq!(world.store.sweep().await.unwrap(), 0);
        assert_eq!(world.files().await, 2, "{}", world.kind);

        assert_eq!(world.restarted().sweep().await.unwrap(), 0);
        assert_eq!(world.files().await, 1);
        let again = world
            .store
            .write(b"one".to_vec(), asked(publish(1, "plan.txt"), "r1"))
            .await
            .unwrap();
        assert!(!again.added);
        assert_eq!(world.text(again.id, 1).await, "one");
        assert_eq!(world.files().await, 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_001_a_records_panic_after_its_commit_keeps_the_file() {
    for world in worlds() {
        world.records_faults.next(RecordsFault::PanicsAfter);
        let unknown = world
            .store
            .write(b"one".to_vec(), asked(publish(1, "plan.txt"), "r1"))
            .await;
        assert!(matches!(
            unknown,
            Err(ArtifactStoreError::Records(RecordsError::Unavailable(_)))
        ));
        clock::sleep(Duration::from_millis(50)).await;
        let linked = world.store.in_chat(chat(1)).await.unwrap();
        assert_eq!(
            world.text(linked[0].artifact.id, 1).await,
            "one",
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_002_a_sweep_removes_what_a_stop_left() {
    for world in worlds() {
        let kept = world.publish(1, "kept.txt", "kept").await;
        let gone = world.publish(1, "gone.txt", "gone").await;
        world.bytes_faults.next(BytesFault::Offline);
        let removal = world.store.delete(gone.id, by("d"), 2).await.unwrap();
        assert!(!removal.files_cleared);
        assert_eq!(world.files().await, 2);
        assert_eq!(world.restarted().sweep().await.unwrap(), 0);
        assert_eq!(world.files().await, 1, "{}", world.kind);
        assert_eq!(world.text(kept.id, 1).await, "kept");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_014_a_version_whose_file_is_missing_says_so() {
    for world in worlds() {
        let written = world.publish(1, "plan.txt", "one").await;
        world.bytes_faults.next(BytesFault::Absent);
        assert!(matches!(
            world.store.read(written.id, 1, 0, 16).await,
            Err(ArtifactStoreError::Bytes(BytesError::Missing))
        ));
        assert_eq!(world.store.in_chat(chat(1)).await.unwrap().len(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_002_a_sweep_spares_a_file_being_written() {
    for world in worlds() {
        let placed = world.store.place(b"one".to_vec()).await.unwrap();
        assert_eq!(world.store.sweep().await.unwrap(), 0);
        let written = placed.record(publish(1, "plan.txt")).await.unwrap();
        assert_eq!(world.text(written.id, 1).await, "one", "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_002_a_gateway_that_lost_the_store_sweeps_nothing() {
    for world in worlds() {
        let Some(sql) = &world.sql else { continue };
        std::mem::forget(world.store.place(b"new".to_vec()).await.unwrap());
        sql.raise(Epoch::new(2).unwrap()).unwrap();
        assert_eq!(
            world.restarted().sweep().await,
            Err(ArtifactStoreError::Records(RecordsError::Deposed)),
            "{}",
            world.kind
        );
        assert_eq!(world.files().await, 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_write_removes_its_file() {
    for world in worlds() {
        drop(world.store.place(b"one".to_vec()).await.unwrap());
        clock::timeout(Duration::from_secs(10), async {
            while world.files().await != 0 {
                clock::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(world.files().await, 0, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_caller_that_leaves_does_not_stop_its_write() {
    for world in worlds() {
        let gate = Gate::default();
        world.records_faults.next(RecordsFault::Slow(gate.clone()));
        let store = world.store.clone();
        let placed = store.place(b"one".to_vec()).await.unwrap();
        let mut caller = Box::pin(placed.record(asked(publish(1, "plan.txt"), "r1")));
        assert!(futures_poll(&mut caller).await.is_none());
        drop(caller);
        gate.open();
        let again = world
            .store
            .write(b"one".to_vec(), asked(publish(1, "plan.txt"), "r1"))
            .await
            .unwrap();
        assert_eq!(world.text(again.id, 1).await, "one", "{}", world.kind);
        assert_eq!(world.store.in_chat(chat(1)).await.unwrap().len(), 1);
    }
}

async fn reached(gate: &Gate) {
    clock::timeout(Duration::from_secs(10), gate.reached())
        .await
        .unwrap();
}

async fn futures_poll<F: std::future::Future + Unpin>(future: &mut F) -> Option<F::Output> {
    std::future::poll_fn(|context| {
        std::task::Poll::Ready(match std::pin::Pin::new(&mut *future).poll(context) {
            std::task::Poll::Ready(output) => Some(output),
            std::task::Poll::Pending => None,
        })
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_003_the_same_request_is_answered_once() {
    for world in worlds() {
        let write = || asked(publish(1, "plan.txt"), "r1");
        let first = world.store.write(b"one".to_vec(), write()).await.unwrap();
        world.publish(1, "plan.txt", "two").await;
        let again = world.store.write(b"one".to_vec(), write()).await.unwrap();
        assert_eq!((again.id, again.version, again.added), (first.id, 1, false));
        let kept = |request: &str, ask: &[u8]| {
            let request = WriteRequest::new(request, ask).unwrap();
            world
                .store
                .answered(RequestScope::Chat(chat(1)), by("another action"), request)
        };
        let ask = write().request.unwrap();
        let answer = world
            .store
            .answered(RequestScope::Chat(chat(1)), by("another action"), ask);
        assert_eq!(answer.await.unwrap(), Some(again));
        assert_eq!(kept("r9", b"").await.unwrap(), None);
        assert_eq!(
            kept("r1", b"another ask").await,
            Err(refused(Refusal::RequestConflict))
        );

        let live = || asked(revise(first.id, 2), "live-7");
        let third = world.store.write(b"three".to_vec(), live()).await.unwrap();
        let repeat = world.store.write(b"three".to_vec(), live()).await.unwrap();
        assert_eq!((third.version, repeat.version), (3, 3));
        assert_eq!(world.store.versions(first.id).await.unwrap().len(), 3);
        assert_eq!(world.files().await, 3, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_003_a_retried_publish_after_deletion_makes_no_new_artifact() {
    for world in worlds() {
        let write = || asked(publish(1, "plan.txt"), "r1");
        let first = world.store.write(b"one".to_vec(), write()).await.unwrap();
        world.store.delete(first.id, by("d"), 2).await.unwrap();
        let again = world.store.write(b"one".to_vec(), write()).await.unwrap();
        assert_eq!((again.id, again.added), (first.id, false));
        assert!(world.store.in_chat(chat(1)).await.unwrap().is_empty());
        assert_eq!(world.files().await, 0, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_003_a_deleted_artifact_answers_a_request_that_names_it_not_found() {
    for world in worlds() {
        let first = world.publish(1, "plan.txt", "one").await;
        let live = || asked(revise(first.id, 1), "live-7");
        world.store.write(b"two".to_vec(), live()).await.unwrap();
        world.store.delete(first.id, by("d"), 2).await.unwrap();
        assert_eq!(
            world.store.write(b"two".to_vec(), live()).await,
            Err(refused(Refusal::NotFound)),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_newest_requests_are_kept() {
    let world = memory();
    let first = world.publish(1, "plan.txt", "one").await;
    for number in 0..=MAX_RECEIPTS {
        let write = asked(revise(first.id, 1), &format!("live-{number}"));
        assert!(
            !world
                .store
                .write(b"one".to_vec(), write)
                .await
                .unwrap()
                .added
        );
    }
    world.publish(1, "plan.txt", "two").await;
    let oldest = asked(revise(first.id, 1), "live-0");
    let second = asked(revise(first.id, 1), "live-1");
    assert_eq!(
        world.store.write(b"one".to_vec(), oldest).await,
        Err(refused(Refusal::Stale))
    );
    assert_eq!(
        world
            .store
            .write(b"one".to_vec(), second)
            .await
            .unwrap()
            .version,
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_004_the_same_bytes_add_no_version() {
    for world in worlds() {
        let first = world.publish(1, "plan.txt", "one").await;
        let mut other = publish(1, "plan.txt");
        other.version.author = by("another turn");
        let same = world.store.write(b"one".to_vec(), other).await.unwrap();
        assert_eq!((same.id, same.version, same.added), (first.id, 1, false));
        assert_eq!(same.change, first.change);
        assert_eq!(world.files().await, 1, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_004_version_cap_changes_nothing() {
    for world in worlds() {
        let first = world.publish(1, "plan.txt", "0").await;
        for number in 1..MAX_VERSIONS {
            world.publish(1, "plan.txt", &number.to_string()).await;
        }
        let before = world.store.artifact(first.id).await.unwrap().unwrap();
        let full = world
            .store
            .write(b"one more".to_vec(), publish(1, "plan.txt"))
            .await;
        assert_eq!(full, Err(refused(Refusal::VersionCap)));
        assert_eq!(
            world.store.artifact(first.id).await.unwrap().unwrap(),
            before
        );
        assert_eq!(world.files().await, MAX_VERSIONS as usize, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_006_two_chats_on_one_artifact() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        let linked = world
            .store
            .link(made.id, chat(2), by("link"), 2)
            .await
            .unwrap()
            .changed;
        assert_eq!(linked.change, made.change + 1);
        world.publish(2, "plan.txt", "two").await;
        let first = world.store.in_chat(chat(1)).await.unwrap();
        let second = world.store.in_chat(chat(2)).await.unwrap();
        assert_eq!(first[0].artifact, second[0].artifact);
        assert_eq!(first[0].artifact.newest.number, 2, "{}", world.kind);
        assert_eq!(first[0].artifact.made_in, Some(chat(1)));
        assert_eq!(world.store.chats(made.id).await.unwrap().len(), 2);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_006_linking_twice_changes_nothing() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        let once = world
            .store
            .link(made.id, chat(2), by("a"), 2)
            .await
            .unwrap();
        let twice = world
            .store
            .link(made.id, chat(2), by("b"), 3)
            .await
            .unwrap();
        assert_eq!(once.changed, twice.changed, "{}", world.kind);
        assert_eq!((once.applied, twice.applied), (true, false));
        assert_eq!(world.store.chats(made.id).await.unwrap()[0].linked_at_ms, 2);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_025_a_request_sent_again_never_links_or_unlinks_twice() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        let link = |request, at| world.store.link(made.id, chat(2), by(request), at);
        let unlink = |request, at| {
            world
                .store
                .unlink(made.id, chat(2), by(request), UnlinkBy::ArtifactOwner, at)
        };
        let shown = || async {
            let chats = world.store.chats(made.id).await.unwrap();
            chats.iter().any(|link| link.conversation == chat(2))
        };
        assert!(link("link-1", 2).await.unwrap().applied);
        unlink("unlink-1", 3).await.unwrap();
        assert!(!shown().await, "{}", world.kind);

        assert!(link("link-1", 4).await.unwrap().applied, "{}", world.kind);
        assert!(!shown().await, "a late repeat must not link it again");

        assert!(link("link-2", 5).await.unwrap().applied);
        unlink("unlink-1", 6).await.unwrap();
        assert!(shown().await, "a late repeat must not end the new link");

        assert!(!link("link-3", 7).await.unwrap().applied);
        assert!(unlink("unlink-2", 8).await.unwrap().applied);
        assert!(!link("link-3", 9).await.unwrap().applied, "{}", world.kind);
        assert!(
            !shown().await,
            "one that changed nothing changes nothing later"
        );
        assert!(!unlink("unlink-3", 10).await.unwrap().applied);
        assert!(link("link-4", 11).await.unwrap().applied);
        assert!(!unlink("unlink-3", 12).await.unwrap().applied);
        assert!(shown().await, "{}", world.kind);
        assert_eq!(
            unlink("link-4", 13).await,
            Err(refused(Refusal::RequestConflict)),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_025_a_refused_unlink_leaves_nothing_behind() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        let unlink = |chat_of| {
            let by = by("unlink");
            let store = world.store.clone();
            async move {
                store
                    .unlink(made.id, chat(chat_of), by, UnlinkBy::ChatOwner, 2)
                    .await
            }
        };
        for chat_of in [2, 3, 2] {
            assert_eq!(
                unlink(chat_of).await,
                Err(refused(Refusal::NotFound)),
                "{}",
                world.kind
            );
        }
        world
            .store
            .link(made.id, chat(2), by("link"), 3)
            .await
            .unwrap();
        for _ in 0..2 {
            assert!(unlink(2).await.unwrap().applied, "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_006_a_taken_name_stays_with_its_artifact() {
    for world in worlds() {
        let mine = world.publish(1, "plan.txt", "mine").await;
        let theirs = world.publish(2, "plan.txt", "theirs").await;
        world
            .store
            .link(theirs.id, chat(1), by("link"), 2)
            .await
            .unwrap();
        let next = world.publish(1, "plan.txt", "mine again").await;
        assert_eq!((next.id, next.version), (mine.id, 2), "{}", world.kind);
        let unnamed = world
            .store
            .chats(theirs.id)
            .await
            .unwrap()
            .into_iter()
            .find(|link| link.conversation == chat(1))
            .unwrap();
        assert_eq!(unnamed.name, None);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_006_a_write_from_a_chat_with_no_link_is_not_found() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        let write = || from_chat(revise(made.id, 1), 2);
        assert_eq!(
            world.store.write(b"two".to_vec(), write()).await,
            Err(refused(Refusal::NotFound))
        );
        world
            .store
            .link(made.id, chat(2), by("link"), 2)
            .await
            .unwrap();
        assert_eq!(
            world
                .store
                .write(b"two".to_vec(), write())
                .await
                .unwrap()
                .version,
            2
        );
        world
            .store
            .unlink(made.id, chat(2), by("unlink"), UnlinkBy::ArtifactOwner, 3)
            .await
            .unwrap();
        assert_eq!(
            world
                .store
                .write(b"three".to_vec(), from_chat(revise(made.id, 2), 2))
                .await,
            Err(refused(Refusal::NotFound)),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_006_links_full() {
    for world in worlds() {
        for number in 0..MAX_CHAT_LINKS {
            world
                .records
                .write(publish(1, &format!("{number}.txt")), sized(1))
                .await
                .unwrap();
        }
        assert_eq!(
            world
                .records
                .write(publish(1, "more.txt"), sized(1))
                .await
                .unwrap_err(),
            RecordsError::Refused(Refusal::LinksFull)
        );
        let other = world.publish(2, "other.txt", "one").await;
        assert_eq!(
            world.store.link(other.id, chat(1), by("link"), 2).await,
            Err(refused(Refusal::LinksFull)),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_007_chat_deleted_keeps_artifacts() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        let released = world
            .store
            .release_chat(chat(1), ann(), ChatArtifacts::Keep, by("d"), 2)
            .await
            .unwrap();
        assert_eq!(released.outcome.unlinked.len(), 1);
        assert!(released.outcome.removed.is_empty());
        assert!(world.store.chats(made.id).await.unwrap().is_empty());
        assert_eq!(world.text(made.id, 1).await, "one", "{}", world.kind);
        let revised = world
            .store
            .write(b"two".to_vec(), revise(made.id, 1))
            .await
            .unwrap();
        assert_eq!(revised.version, 2);
        let linked = world.store.link(made.id, chat(2), by("link"), 3).await;
        assert!(linked.is_ok());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_007_chat_deleted_with_its_artifacts() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        world.publish(1, "plan.txt", "two").await;
        let released = world
            .store
            .release_chat(chat(1), ann(), ChatArtifacts::Delete, by("d"), 2)
            .await
            .unwrap();
        assert_eq!(released.outcome.removed[0].id, made.id);
        assert_eq!(released.outcome.removed[0].change, 3);
        assert_eq!(world.store.artifact(made.id).await.unwrap(), None);
        assert_eq!(world.files().await, 0, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_007_a_deletion_is_told_and_a_kept_artifact_is_not() {
    for world in worlds() {
        let mut told = world.store.removals();
        let deleted = world.publish(1, "deleted.txt", "one").await;
        let with_chat = world.publish(2, "with-chat.txt", "two").await;
        world.publish(3, "kept.txt", "three").await;
        world.store.delete(deleted.id, by("d"), 2).await.unwrap();
        for (number, artifacts) in [(3, ChatArtifacts::Keep), (2, ChatArtifacts::Delete)] {
            let released = world
                .store
                .release_chat(chat(number), ann(), artifacts, by("gone"), 3);
            released.await.unwrap();
        }
        assert_eq!(told.try_recv(), Ok(deleted.id), "{}", world.kind);
        assert_eq!(told.try_recv(), Ok(with_chat.id), "{}", world.kind);
        assert!(told.try_recv().is_err(), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_027_a_lost_answer_is_told() {
    for world in worlds() {
        let told = world.store.changes();
        world.records_faults.next(RecordsFault::OutcomeLost);
        let write = asked(publish(1, "plan.txt"), "r1");
        assert!(world.store.write(b"one".to_vec(), write).await.is_err());
        assert!(told.has_changed().unwrap(), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_027_a_change_whose_caller_left_is_told_when_it_lands() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        for change in ["link", "move", "unlink"] {
            let mut told = world.store.changes();
            let gate = Gate::default();
            world.records_faults.next(RecordsFault::Slow(gate.clone()));
            let store = world.store.clone();
            let caller = tokio::spawn(async move {
                let (chat, by) = (chat(2), by(change));
                match change {
                    "link" => store.link(made.id, chat, by, 2).await.is_ok(),
                    "move" => store.move_owner(chat, ann().owner, by, 3).await.is_ok(),
                    _ => store
                        .unlink(made.id, chat, by, UnlinkBy::ArtifactOwner, 4)
                        .await
                        .is_ok(),
                }
            });
            gate.reached().await;
            caller.abort();
            assert!(caller.await.unwrap_err().is_cancelled());
            assert!(!told.has_changed().unwrap(), "{} {change}", world.kind);
            gate.open();
            told.changed().await.unwrap();
            let is_linked = !world.store.chats(made.id).await.unwrap().is_empty();
            assert!(is_linked, "{} {change}", world.kind);
        }
        assert_eq!(world.store.chats(made.id).await.unwrap().len(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_027_every_change_is_told_and_a_read_is_not() {
    for world in worlds() {
        let mut told = world.store.changes();
        let mut was_told = move || {
            let is_told = told.has_changed().unwrap();
            told.borrow_and_update();
            is_told
        };
        let made = world.publish(1, "plan.txt", "one").await;
        assert!(was_told(), "{}", world.kind);
        world.publish(1, "plan.txt", "two").await;
        assert!(was_told(), "{}", world.kind);
        let store = &world.store;
        store.link(made.id, chat(2), by("link"), 2).await.unwrap();
        assert!(was_told(), "{}", world.kind);
        store
            .unlink(made.id, chat(2), by("unlink"), UnlinkBy::ArtifactOwner, 3)
            .await
            .unwrap();
        assert!(was_told(), "{}", world.kind);
        assert_eq!(world.text(made.id, 2).await, "two");
        store.versions(made.id).await.unwrap();
        assert!(!was_told(), "{}", world.kind);
        let released = store.release_chat(chat(1), ann(), ChatArtifacts::Keep, by("d"), 4);
        released.await.unwrap();
        assert!(was_told(), "{}", world.kind);
        store
            .move_owner(chat(3), ann().owner, by("move"), 5)
            .await
            .unwrap();
        assert!(was_told(), "{}", world.kind);
        store.delete(made.id, by("d"), 6).await.unwrap();
        assert!(was_told(), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_007_an_artifact_in_another_chat_stays() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        world
            .store
            .link(made.id, chat(2), by("link"), 2)
            .await
            .unwrap();
        let release = |number| {
            world.store.release_chat(
                chat(number),
                ann(),
                ChatArtifacts::Delete,
                by("d"),
                u64::from(number) + 2,
            )
        };
        assert_eq!(release(1).await.unwrap().outcome.unlinked.len(), 1);
        assert_eq!(world.text(made.id, 1).await, "one");
        assert_eq!(release(2).await.unwrap().outcome.removed.len(), 1);
        assert_eq!(world.files().await, 0, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_007_an_artifact_of_another_owner_stays() {
    for world in worlds() {
        let made = world
            .store
            .write(b"one".to_vec(), publish_as(2, "plan.txt", team()))
            .await
            .unwrap();
        world
            .store
            .link(made.id, chat(1), by("link"), 2)
            .await
            .unwrap();
        for (number, owner) in [(2, team()), (1, ann())] {
            let artifacts = if number == 1 {
                ChatArtifacts::Delete
            } else {
                ChatArtifacts::Keep
            };
            world
                .store
                .release_chat(chat(number), owner, artifacts, by("d"), 3)
                .await
                .unwrap();
        }
        assert_eq!(world.text(made.id, 1).await, "one", "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_007_chat_deletion_told_twice() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        world.records_faults.next(RecordsFault::OutcomeLost);
        let release = |artifacts| {
            world
                .store
                .release_chat(chat(1), ann(), artifacts, by("d"), 2)
        };
        assert!(release(ChatArtifacts::Keep).await.is_err());
        let again = release(ChatArtifacts::Keep).await.unwrap();
        assert_eq!(again.outcome.unlinked[0].change, made.change + 1);
        assert_eq!(
            release(ChatArtifacts::Delete).await.unwrap().outcome,
            again.outcome
        );
        assert_eq!(world.text(made.id, 1).await, "one", "{}", world.kind);
        let unlinked = world
            .store
            .audit(made.id)
            .await
            .unwrap()
            .into_iter()
            .filter(|entry| entry.action == AuditAction::Unlinked)
            .count();
        assert_eq!(unlinked, 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_009_a_write_from_a_deleted_chat_is_refused() {
    for world in worlds() {
        let elsewhere = world.publish(2, "other.txt", "one").await;
        world
            .store
            .write(b"one".to_vec(), asked(publish(1, "plan.txt"), "r1"))
            .await
            .unwrap();
        world
            .store
            .release_chat(chat(1), ann(), ChatArtifacts::Keep, by("d"), 2)
            .await
            .unwrap();
        for write in [
            publish(1, "new.txt"),
            asked(publish(1, "plan.txt"), "r1"),
            from_chat(revise(elsewhere.id, 1), 1),
        ] {
            assert_eq!(
                world.store.write(b"late".to_vec(), write).await,
                Err(refused(Refusal::ChatGone)),
                "{}",
                world.kind
            );
        }
        assert_eq!(
            world.store.link(elsewhere.id, chat(1), by("link"), 3).await,
            Err(refused(Refusal::ChatGone))
        );
        assert_eq!(world.files().await, 2);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_009_nothing_is_written_to_a_deleted_artifact() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        let removal = world.store.delete(made.id, by("d"), 2).await.unwrap();
        assert_eq!((removal.outcome.change, removal.files_cleared), (2, true));
        let gone = refused(Refusal::NotFound);
        assert_eq!(
            world.store.write(b"two".to_vec(), revise(made.id, 1)).await,
            Err(gone.clone())
        );
        assert_eq!(
            world.store.link(made.id, chat(2), by("link"), 3).await,
            Err(gone.clone())
        );
        assert_eq!(
            world.store.delete(made.id, by("another"), 4).await,
            Err(gone.clone())
        );
        assert_eq!(
            world
                .store
                .unlink(made.id, chat(1), by("u"), UnlinkBy::ArtifactOwner, 4)
                .await,
            Err(gone)
        );
        assert_eq!(
            world.store.read(made.id, 1, 0, 10).await,
            Err(ArtifactStoreError::NotFound)
        );
        assert!(world.store.versions(made.id).await.unwrap().is_empty());
        assert!(world.store.in_chat(chat(1)).await.unwrap().is_empty());
        assert_eq!(world.files().await, 0, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_010_each_change_is_kept_with_its_cause() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        world.publish(1, "plan.txt", "two").await;
        world
            .store
            .link(made.id, chat(2), by("link"), 3)
            .await
            .unwrap();
        world
            .store
            .unlink(made.id, chat(2), by("unlink"), UnlinkBy::ArtifactOwner, 4)
            .await
            .unwrap();
        world
            .store
            .move_owner(chat(1), team().owner, by("move"), 5)
            .await
            .unwrap();
        world
            .store
            .release_chat(chat(1), team(), ChatArtifacts::Delete, by("bye"), 6)
            .await
            .unwrap();
        let kept: Vec<_> = world
            .store
            .audit(made.id)
            .await
            .unwrap()
            .into_iter()
            .map(|entry| {
                (
                    entry.action,
                    entry.conversation,
                    entry.chat_deleted,
                    entry.by.request_id().to_owned(),
                    entry.at_ms,
                    entry.before,
                    entry.after,
                )
            })
            .collect();
        let text = |value: &str| Some(value.to_owned());
        let one = || Some(chat(1));
        let two = || Some(chat(2));
        assert_eq!(
            kept,
            [
                (
                    AuditAction::Created,
                    one(),
                    false,
                    "write".into(),
                    1_000,
                    None,
                    text("plan.txt")
                ),
                (
                    AuditAction::Linked,
                    one(),
                    false,
                    "write".into(),
                    1_000,
                    None,
                    text("plan.txt")
                ),
                (
                    AuditAction::Versioned,
                    one(),
                    false,
                    "write".into(),
                    1_000,
                    text("1"),
                    text("2")
                ),
                (
                    AuditAction::Linked,
                    two(),
                    false,
                    "link".into(),
                    3,
                    None,
                    text("plan.txt")
                ),
                (
                    AuditAction::Unlinked,
                    two(),
                    false,
                    "unlink".into(),
                    4,
                    text("plan.txt"),
                    None
                ),
                (
                    AuditAction::OwnerMoved,
                    one(),
                    false,
                    "move".into(),
                    5,
                    text("org/person:ann"),
                    text("org/group:team")
                ),
                (
                    AuditAction::Unlinked,
                    one(),
                    true,
                    "bye".into(),
                    6,
                    text("plan.txt"),
                    None
                ),
                (
                    AuditAction::Deleted,
                    one(),
                    true,
                    "bye".into(),
                    6,
                    text("plan.txt"),
                    None
                ),
            ],
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_012_a_moved_chat_takes_the_artifacts_made_in_it() {
    for world in worlds() {
        let made = world.publish(1, "made.txt", "one").await;
        let linked = world.publish(2, "linked.txt", "one").await;
        world
            .store
            .link(linked.id, chat(1), by("link"), 2)
            .await
            .unwrap();
        let moved = world
            .store
            .move_owner(chat(1), team().owner, by("move"), 3)
            .await
            .unwrap();
        assert_eq!(moved.len(), 1);
        let owner = |id: ArtifactId| {
            let store = world.store.clone();
            async move { store.artifact(id).await.unwrap().unwrap().owner }
        };
        assert_eq!(owner(made.id).await, team());
        assert_eq!(owner(linked.id).await, ann(), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_012_moving_twice_changes_nothing() {
    for world in worlds() {
        let made = world.publish(1, "made.txt", "one").await;
        let mv = || world.store.move_owner(chat(1), team().owner, by("move"), 3);
        assert_eq!(mv().await.unwrap()[0].change, made.change + 1);
        assert!(mv().await.unwrap().is_empty(), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_012_a_write_finishes_a_move_that_stopped() {
    for world in worlds() {
        let made = world.publish(1, "made.txt", "one").await;
        let other = world.publish(1, "other.txt", "one").await;
        let next = world
            .store
            .write(b"two".to_vec(), publish_as(1, "made.txt", team()))
            .await
            .unwrap();
        assert_eq!((next.id, next.version), (made.id, 2), "{}", world.kind);
        for id in [made.id, other.id] {
            let artifact = world.store.artifact(id).await.unwrap().unwrap();
            assert_eq!(artifact.owner, team(), "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_012_a_write_to_one_artifact_finishes_a_move_that_stopped() {
    for world in worlds() {
        let made = world.publish(1, "made.txt", "one").await;
        let other = world.publish(1, "other.txt", "one").await;
        world
            .store
            .write(
                b"two".to_vec(),
                from_chat_of(revise(made.id, 1), 1, team().owner),
            )
            .await
            .unwrap();
        for id in [made.id, other.id] {
            let artifact = world.store.artifact(id).await.unwrap().unwrap();
            assert_eq!(artifact.owner, team(), "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_012_a_deletion_finishes_a_move_that_stopped() {
    for world in worlds() {
        let made = world.publish(1, "made.txt", "one").await;
        let released = world
            .store
            .release_chat(chat(1), team(), ChatArtifacts::Delete, by("d"), 2)
            .await
            .unwrap();
        assert_eq!(released.outcome.removed.len(), 1, "{}", world.kind);
        assert_eq!(world.store.artifact(made.id).await.unwrap(), None);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_015_chat_bytes_full() {
    for world in worlds() {
        for number in 0..8 {
            world
                .records
                .write(
                    publish(1, &format!("{number}.txt")),
                    sized(PublishedFile::MAX_BYTES),
                )
                .await
                .unwrap();
        }
        let before = world.store.in_chat(chat(1)).await.unwrap();
        assert_eq!(
            world.records.write(publish(1, "0.txt"), sized(1)).await,
            Err(RecordsError::Refused(Refusal::Quota)),
            "{}",
            world.kind
        );
        assert_eq!(world.store.in_chat(chat(1)).await.unwrap(), before);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_015_room_left_is_what_the_next_write_may_hold() {
    for world in worlds() {
        let most = PublishedFile::MAX_BYTES;
        let write = |name: &str, size| world.records.write(publish(1, name), sized(size));
        let plan = write("plan.txt", most).await.unwrap().id;
        for other in 0..6 {
            write(&format!("{other}.txt"), most).await.unwrap();
        }
        write("last.txt", most - 10).await.unwrap();
        let left = |conversation| world.store.room_left(plan, conversation);
        let bytes = |left: Option<RoomLeft>| left.unwrap().bytes;
        assert_eq!(
            left(Some(chat(1))).await.unwrap(),
            Some(RoomLeft {
                versions: MAX_VERSIONS - 1,
                bytes: 10,
            }),
            "{}",
            world.kind
        );
        assert_eq!(bytes(left(None).await.unwrap()), 10);
        assert_eq!(left(Some(chat(2))).await.unwrap(), None);
        world
            .store
            .link(plan, chat(2), by("link"), 2)
            .await
            .unwrap();
        assert_eq!(bytes(left(Some(chat(2))).await.unwrap()), 10);
        assert_eq!(
            write("plan.txt", 11).await,
            Err(RecordsError::Refused(Refusal::Quota))
        );
        assert_eq!(write("plan.txt", 10).await.unwrap().version, 2);
        assert_eq!(bytes(left(Some(chat(1))).await.unwrap()), 0);
        assert_eq!(
            world.store.room_left(fresh(), None).await.unwrap(),
            None,
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_003_an_answer_is_found_where_it_was_asked() {
    for world in worlds() {
        let unlinked = ArtifactWrite {
            target: WriteTarget::Unlinked {
                owner: ann(),
                name: name("trip.html"),
                fresh: fresh(),
                place: Place::Top,
            },
            ..asked(publish(1, "unused"), "r1")
        };
        let request = unlinked.request.clone().unwrap();
        let maker = unlinked.version.author.principal_id().to_owned();
        let made = world.store.write(b"one".to_vec(), unlinked).await.unwrap();
        for (scope, found) in [
            (RequestScope::Maker(maker.clone()), true),
            (RequestScope::Maker("someone else".into()), false),
            (RequestScope::Artifact(made.id), false),
            (RequestScope::Chat(chat(1)), false),
        ] {
            let kept = world
                .store
                .answered(scope, by("another action"), request.clone());
            let kept = kept.await.unwrap().map(|written| written.id);
            assert_eq!(kept, found.then_some(made.id), "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_015_owner_bytes_full() {
    for world in worlds() {
        let unlinked = |owner| ArtifactWrite {
            target: WriteTarget::Unlinked {
                owner,
                name: name("big.txt"),
                fresh: fresh(),
                place: Place::Top,
            },
            ..publish(1, "unused")
        };
        for _ in 0..1_024 {
            world
                .records
                .write(unlinked(ann()), sized(PublishedFile::MAX_BYTES))
                .await
                .unwrap();
        }
        assert_eq!(
            world.records.write(unlinked(ann()), sized(1)).await,
            Err(RecordsError::Refused(Refusal::OwnerFull)),
            "{}",
            world.kind
        );
        assert!(world
            .records
            .write(unlinked(team()), sized(1))
            .await
            .is_ok());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_015_every_app_of_an_owner_counts() {
    for world in worlds() {
        let notes = ArtifactOwner {
            app: AppNamespace::extension("notes").unwrap(),
            ..ann()
        };
        let made = world.publish(1, "plan.txt", "ours").await.id;
        let write = |number: u32| {
            let target = WriteTarget::Unlinked {
                owner: notes.clone(),
                name: name(&format!("{number}.txt")),
                fresh: fresh(),
                place: Place::Top,
            };
            world.records.write(
                ArtifactWrite {
                    target,
                    ..publish(1, "unused")
                },
                sized(PublishedFile::MAX_BYTES),
            )
        };
        for number in 0..1_023 {
            write(number).await.unwrap();
        }
        assert_eq!(
            world.store.room_left(made, None).await.unwrap(),
            Some(RoomLeft {
                versions: MAX_VERSIONS - 1,
                bytes: PublishedFile::MAX_BYTES - 4,
            }),
            "{}",
            world.kind
        );
        assert_eq!(
            write(1_023).await,
            Err(RecordsError::Refused(Refusal::OwnerFull))
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_reads_back_as_it_was_written() {
    for world in worlds() {
        let mut write = publish(1, "plan.md");
        write.version = draft("text/markdown");
        write.version.contributors = vec![by("second"), by("third")];
        let expected = write.version.clone();
        let made = world.store.write(b"# Plan".to_vec(), write).await.unwrap();
        let (version, part) = world.store.read(made.id, 1, 2, 3).await.unwrap();
        assert_eq!(part, b"Pla");
        assert_eq!(version.contributors, expected.contributors);
        assert_eq!(version.author, expected.author);
        assert_eq!((version.comment, version.replaced.as_ref()), (None, None));
        assert_eq!(version.source, expected.source);
        assert_eq!(version.file.size(), 6);
        assert_eq!(
            world.store.versions(made.id).await.unwrap(),
            [version],
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_010_a_version_keeps_what_it_replaced_and_answered() {
    for world in worlds() {
        let document = |ask| ArtifactWrite {
            ask,
            version: draft("text/markdown"),
            ..publish(1, "plan.md")
        };
        let made = world
            .store
            .write(b"one".to_vec(), document(VersionAsk::Publish))
            .await
            .unwrap();
        let whole = |replaced| {
            document(VersionAsk::Whole {
                base: 1,
                by: WholeWriter::Agent,
                replaced,
            })
        };
        assert_eq!(
            world.store.write(b"two".to_vec(), whole(None)).await,
            Err(refused(Refusal::ReplaceRequired)),
            "{}",
            world.kind
        );
        let replaced = ArtifactReplacement::from_overridden(vec![0, 3]).unwrap();
        world
            .store
            .write(b"two".to_vec(), whole(Some(replaced.clone())))
            .await
            .unwrap();
        let comment = comments::thread_on(&world, made.id).await;
        let patch = document(VersionAsk::Patch {
            from: 2,
            comment: Some(comment),
        });
        world.store.write(b"three".to_vec(), patch).await.unwrap();
        let versions = world.store.versions(made.id).await.unwrap();
        assert_eq!(versions[1].replaced, Some(replaced));
        assert_eq!(versions[1].comment, None);
        assert_eq!(versions[2].replaced, None);
        assert_eq!(versions[2].comment, Some(comment));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_bytes_are_said_to_be_missing() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        for blob in world.bytes.list().await.unwrap() {
            world.bytes.remove(blob).await.unwrap();
        }
        assert_eq!(
            world.store.read(made.id, 1, 0, 10).await,
            Err(ArtifactStoreError::Bytes(BytesError::Missing)),
            "{}",
            world.kind
        );
        assert!(world.store.artifact(made.id).await.unwrap().is_some());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stored_row_that_makes_no_sense_reads_as_corrupt() {
    let world = sqlite();
    let made = world.publish(1, "plan.txt", "one").await;
    world
        .sql
        .as_ref()
        .unwrap()
        .write(|tx| {
            tx.execute(
                "UPDATE versions SET digest = 'nonsense'",
                nessa_data::params![],
            )
        })
        .unwrap();
    assert!(matches!(
        world.store.artifact(made.id).await,
        Err(ArtifactStoreError::Records(RecordsError::Corrupt(_)))
    ));
    assert_eq!(
        world.store.place(Vec::new()).await.err(),
        Some(ArtifactStoreError::Size)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_database_keeps_only_the_newest_requests() {
    for world in worlds() {
        let Some(sql) = &world.sql else { continue };
        let first = world.publish(1, "plan.txt", "one").await;
        for number in 1..=3 {
            let write = asked(revise(first.id, 1), &format!("live-{number}"));
            world.store.write(b"one".to_vec(), write).await.unwrap();
        }
        sql.write(|tx| {
            tx.execute(
                "UPDATE receipts SET position = ? WHERE request = 'live-3'",
                nessa_data::params![MAX_RECEIPTS + 1],
            )
        })
        .unwrap();
        let write = asked(revise(first.id, 1), "live-4");
        world.store.write(b"one".to_vec(), write).await.unwrap();
        world.publish(1, "plan.txt", "two").await;
        for (request, answered) in [
            ("live-1", false),
            ("live-2", false),
            ("live-3", true),
            ("live-4", true),
        ] {
            let write = asked(revise(first.id, 1), request);
            let answer = world.store.write(b"one".to_vec(), write).await;
            assert_eq!(answer.is_ok(), answered, "{}: {request}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_003_another_ask_under_a_kept_request_is_refused() {
    for world in worlds() {
        let first = asked_for(publish(1, "a.txt"), "r1", "a");
        world.store.write(b"A".to_vec(), first).await.unwrap();
        let other = asked_for(publish(1, "b.txt"), "r1", "b");
        assert_eq!(
            world.store.write(b"B".to_vec(), other).await,
            Err(refused(Refusal::RequestConflict)),
            "{}",
            world.kind
        );
        assert_eq!(world.files().await, 1);
    }
}

#[test]
fn a_request_id_is_bounded_text() {
    assert!(WriteRequest::new("r".repeat(WriteRequest::MAX_ID_BYTES), b"").is_some());
    for id in [
        String::new(),
        "r".repeat(WriteRequest::MAX_ID_BYTES + 1),
        "a\0b".into(),
    ] {
        assert_eq!(WriteRequest::new(id, b""), None);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_002_a_sweep_spares_what_is_recorded_while_it_lists() {
    for world in worlds() {
        let gate = Gate::default();
        world.bytes_faults.next(BytesFault::Slow(gate.clone()));
        let sweeping = {
            let store = world.store.clone();
            tokio::spawn(async move { store.sweep().await })
        };
        reached(&gate).await;
        let made = world.publish(1, "plan.txt", "one").await;
        gate.open();
        assert_eq!(sweeping.await.unwrap().unwrap(), 0);
        assert_eq!(world.text(made.id, 1).await, "one", "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_002_a_sweep_spares_what_is_recorded_while_it_reads_the_names() {
    for world in worlds() {
        let placed = world.store.place(b"one".to_vec()).await.unwrap();
        let (listed, names) = (Gate::default(), Gate::default());
        world.bytes_faults.next(BytesFault::Slow(listed.clone()));
        let sweeping = {
            let store = world.store.clone();
            tokio::spawn(async move { store.sweep().await })
        };
        reached(&listed).await;
        world
            .records_faults
            .next(RecordsFault::SlowAnswer(names.clone()));
        listed.open();
        reached(&names).await;
        let made = placed.record(publish(1, "plan.txt")).await.unwrap();
        names.open();
        assert_eq!(sweeping.await.unwrap().unwrap(), 0);
        assert_eq!(world.text(made.id, 1).await, "one", "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_009_a_deletion_whose_answer_was_lost_is_finished_by_its_retry() {
    for world in worlds() {
        let one = world.publish(1, "one.txt", "one").await;
        let two = world.publish(2, "two.txt", "two").await;
        world
            .store
            .link(two.id, chat(3), by("link"), 2)
            .await
            .unwrap();

        world.records_faults.next(RecordsFault::OutcomeLost);
        let release = || {
            world
                .store
                .release_chat(chat(1), ann(), ChatArtifacts::Delete, by("bye"), 3)
        };
        assert!(release().await.is_err());
        assert_eq!(world.files().await, 2);
        let again = release().await.unwrap();
        assert!(again.files_cleared);
        assert_eq!(again.outcome.removed[0].id, one.id);
        assert_eq!(again.outcome.removed[0].chats, [chat(1)]);
        assert!(again.outcome.unlinked.is_empty());
        assert_eq!(world.files().await, 1, "{}", world.kind);

        world.records_faults.next(RecordsFault::OutcomeLost);
        assert!(world.store.delete(two.id, by("d"), 4).await.is_err());
        let again = world.store.delete(two.id, by("d"), 4).await.unwrap();
        assert!(again.files_cleared);
        assert_eq!(again.outcome.change, 3);
        assert_eq!(again.outcome.chats, [chat(3), chat(2)]);
        assert_eq!(world.files().await, 0, "{}", world.kind);
        assert!(world.records.removed_blobs().await.unwrap().is_empty());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_010_a_deletion_names_every_chat_it_unlinked() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        world
            .store
            .link(made.id, chat(2), by("link"), 2)
            .await
            .unwrap();
        world.store.delete(made.id, by("d"), 3).await.unwrap();
        let unlinked: Vec<_> = world
            .store
            .audit(made.id)
            .await
            .unwrap()
            .into_iter()
            .filter(|entry| entry.action == AuditAction::Unlinked)
            .map(|entry| (entry.conversation, entry.change))
            .collect();
        assert_eq!(
            unlinked,
            [(Some(chat(2)), 3), (Some(chat(1)), 3)],
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_006_a_name_of_another_owners_artifact_makes_a_new_one() {
    for world in worlds() {
        let anns = world.publish(1, "plan.txt", "ann").await;
        world
            .store
            .link(anns.id, chat(2), by("link"), 2)
            .await
            .unwrap();
        let teams = world
            .store
            .write(b"team".to_vec(), publish_as(2, "plan.txt", team()))
            .await
            .unwrap();
        assert_ne!(teams.id, anns.id);
        assert_eq!(world.store.versions(anns.id).await.unwrap().len(), 1);
        let taken = world.store.audit(anns.id).await.unwrap().pop().unwrap();
        assert_eq!(
            (taken.action, taken.conversation, taken.change, taken.before),
            (
                AuditAction::NameTaken,
                Some(chat(2)),
                3,
                Some("plan.txt".into())
            )
        );
        assert_eq!(
            world.store.artifact(anns.id).await.unwrap().unwrap().change,
            3
        );
        let next = world
            .store
            .write(b"team 2".to_vec(), publish_as(2, "plan.txt", team()))
            .await
            .unwrap();
        assert_eq!((next.id, next.version), (teams.id, 2), "{}", world.kind);
        assert_eq!(world.store.in_chat(chat(2)).await.unwrap().len(), 2);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_015_a_chats_artifacts_count_whoever_writes_them() {
    for world in worlds() {
        let most = PublishedFile::MAX_BYTES;
        let write = |name: &str, size| world.records.write(publish(1, name), sized(size));
        let plan = write("plan.txt", 1).await.unwrap().id;
        for other in 0..7 {
            write(&format!("{other}.txt"), most).await.unwrap();
        }
        write("last.txt", most - 1).await.unwrap();
        world
            .store
            .link(plan, chat(2), by("link"), 2)
            .await
            .unwrap();
        let revised = |write| world.records.write(write, sized(1));
        let full = Err(RecordsError::Refused(Refusal::Quota));
        assert_eq!(revised(revise(plan, 1)).await, full, "{}", world.kind);
        assert_eq!(revised(from_chat(revise(plan, 1), 2)).await, full);
        world
            .store
            .release_chat(chat(1), ann(), ChatArtifacts::Keep, by("bye"), 3)
            .await
            .unwrap();
        assert_eq!(revised(revise(plan, 1)).await, full, "{}", world.kind);
        assert_eq!(world.store.versions(plan).await.unwrap().len(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_015_linked_artifacts_do_not_fill_a_chat() {
    for world in worlds() {
        for number in 0..8 {
            let write = publish(1, &format!("{number}.txt"));
            let made = world
                .records
                .write(write, sized(PublishedFile::MAX_BYTES))
                .await
                .unwrap();
            world
                .store
                .link(made.id, chat(2), by("link"), 2)
                .await
                .unwrap();
        }
        world.publish(2, "note.txt", "one").await;
        assert_eq!(
            world.records.write(publish(1, "more.txt"), sized(1)).await,
            Err(RecordsError::Refused(Refusal::Quota)),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_artifact_id_is_used_once() {
    for world in worlds() {
        let write = publish(1, "a.txt");
        let WriteTarget::Named { fresh, .. } = &write.target else {
            unreachable!()
        };
        let mut again = publish(1, "b.txt");
        if let WriteTarget::Named { fresh: other, .. } = &mut again.target {
            *other = *fresh;
        }
        world.store.write(b"a".to_vec(), write).await.unwrap();
        assert!(matches!(
            world.store.write(b"b".to_vec(), again).await,
            Err(ArtifactStoreError::Records(RecordsError::Corrupt(_)))
        ));
        assert_eq!(world.files().await, 1, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_past_the_end_reads_nothing() {
    for world in worlds() {
        let made = world.publish(1, "a.txt", "one").await;
        for offset in [3, 4, u64::MAX] {
            let (_, bytes) = world.store.read(made.id, 1, offset, 10).await.unwrap();
            assert!(bytes.is_empty(), "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_beside_a_deletion_is_not_found() {
    for world in worlds() {
        let made = world.publish(1, "a.txt", "one").await;
        let gate = Gate::default();
        world.bytes_faults.next(BytesFault::Slow(gate.clone()));
        let reading = {
            let store = world.store.clone();
            tokio::spawn(async move { store.read(made.id, 1, 0, 10).await })
        };
        reached(&gate).await;
        world.store.delete(made.id, by("d"), 2).await.unwrap();
        gate.open();
        assert_eq!(
            reading.await.unwrap(),
            Err(ArtifactStoreError::NotFound),
            "{}",
            world.kind
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn opening_the_files_again_leaves_a_write_alone() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("files");
    let files = ArtifactFiles::open(root.clone()).unwrap();
    let writing: Vec<_> = (0..20)
        .map(|_| {
            let files = files.clone();
            tokio::spawn(async move { files.put(BlobName::fresh(), vec![7; 1 << 20]).await })
        })
        .collect();
    for _ in 0..200 {
        ArtifactFiles::open(root.clone()).unwrap();
    }
    for written in writing {
        written.await.unwrap().unwrap();
    }
    assert_eq!(files.list().await.unwrap().len(), 20);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_001_a_file_is_recorded_only_by_the_store_that_wrote_it() {
    let (first, second) = (memory(), sqlite());
    let placed = first.store.place(b"one".to_vec()).await.unwrap();
    let made = placed.record(publish(1, "plan.txt")).await.unwrap();
    assert_eq!(first.text(made.id, 1).await, "one");
    assert_eq!(second.store.artifact(made.id).await.unwrap(), None);
    assert_eq!(second.files().await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_011_an_artifact_belongs_to_the_app_it_was_made_through() {
    for world in worlds() {
        let notes = ArtifactOwner {
            app: AppNamespace::extension("notes").unwrap(),
            ..ann()
        };
        let ours = world.publish(1, "plan.txt", "ours").await;
        world
            .store
            .link(ours.id, chat(2), by("link"), 2)
            .await
            .unwrap();
        let theirs = world
            .store
            .write(b"theirs".to_vec(), publish_as(2, "plan.txt", notes.clone()))
            .await
            .unwrap();
        assert_ne!(theirs.id, ours.id, "{}", world.kind);
        let read = |id| {
            let store = world.store.clone();
            async move { store.artifact(id).await.unwrap().map(|kept| kept.owner) }
        };
        assert_eq!(read(theirs.id).await, Some(notes.clone()));
        world
            .store
            .move_owner(chat(2), team().owner, by("move"), 3)
            .await
            .unwrap();
        let moved = ArtifactOwner {
            app: notes.app,
            ..team()
        };
        assert_eq!(read(theirs.id).await, Some(moved.clone()));
        world
            .store
            .unlink(ours.id, chat(1), by("unlink"), UnlinkBy::ArtifactOwner, 4)
            .await
            .unwrap();
        world
            .store
            .release_chat(chat(2), moved, ChatArtifacts::Delete, by("d"), 5)
            .await
            .unwrap();
        assert_eq!(read(theirs.id).await, None);
        assert_eq!(read(ours.id).await, Some(ann()), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_023_a_group_that_owns_an_artifact_without_a_chat_is_kept() {
    for world in worlds() {
        let Some(sql) = world.sql.clone() else {
            continue;
        };
        let owned = SqlArtifactRecords::new(sql);
        let made = world.publish(1, "plan.txt", "one").await;
        assert_eq!(owned.keeps(&team().owner), Ok(None), "{}", world.kind);
        world
            .store
            .move_owner(chat(1), team().owner, by("move"), 2)
            .await
            .unwrap();
        world
            .store
            .release_chat(chat(1), team(), ChatArtifacts::Keep, by("bye"), 3)
            .await
            .unwrap();
        assert!(world.store.chats(made.id).await.unwrap().is_empty());
        assert_eq!(
            owned.keeps(&team().owner),
            Ok(Some(GroupRefusal::OwnsResources)),
            "{}",
            world.kind
        );
        world.store.delete(made.id, by("delete"), 4).await.unwrap();
        assert_eq!(owned.keeps(&team().owner), Ok(None), "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_010_an_unlink_asked_again_is_given_its_first_answer() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        world
            .store
            .link(made.id, chat(2), by("link"), 2)
            .await
            .unwrap();
        let unlink = |chat_of: u8, request: &str| {
            let (store, by) = (world.store.clone(), by(request));
            async move {
                store
                    .unlink(made.id, chat(chat_of), by, UnlinkBy::ArtifactOwner, 3)
                    .await
            }
        };
        let first = unlink(2, "unlink").await.unwrap();
        let kept = world.store.audit(made.id).await.unwrap().len();
        assert_eq!(unlink(2, "unlink").await, Ok(first), "{}", world.kind);
        assert!(!unlink(2, "another").await.unwrap().applied);
        assert_eq!(
            unlink(3, "unlink").await,
            Err(refused(Refusal::RequestConflict)),
            "{}",
            world.kind
        );
        assert_eq!(world.store.audit(made.id).await.unwrap().len(), kept);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_012_a_refused_write_moves_no_owner() {
    for world in worlds() {
        let made = world.publish(1, "plan.txt", "one").await;
        let mut write = publish_as(1, "plan.txt", team());
        write.ask = VersionAsk::Whole {
            base: 9,
            by: WholeWriter::Agent,
            replaced: None,
        };
        assert!(world.store.write(b"two".to_vec(), write).await.is_err());
        let kept = world.store.artifact(made.id).await.unwrap().unwrap();
        assert_eq!(kept.owner, ann(), "{}", world.kind);
        assert_eq!(kept.newest.number, 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_014_a_restore_finishes_deletions_and_gives_the_rest_to_its_owner() {
    for world in worlds() {
        let Some(sql) = world.sql.clone() else {
            continue;
        };
        let records = SqlArtifactRecords::new(sql);
        let kept = world.publish(1, "kept.txt", "kept").await;
        let gone = world.publish(2, "gone.txt", "gone").await;
        let shared = world.publish(2, "shared.txt", "shared").await;
        world
            .store
            .link(shared.id, chat(1), by("link"), 2)
            .await
            .unwrap();
        let theirs = world
            .store
            .write(b"theirs".to_vec(), publish_as(3, "theirs.txt", team()))
            .await
            .unwrap();
        world
            .store
            .link(theirs.id, chat(2), by("link"), 2)
            .await
            .unwrap();
        let left = world.publish(4, "left.txt", "left").await;
        let fenced = [
            (2, ChatArtifacts::Delete),
            (3, ChatArtifacts::Keep),
            (4, ChatArtifacts::Keep),
            (5, ChatArtifacts::Delete),
        ]
        .map(|(n, artifacts)| FencedChat {
            conversation: chat(n),
            artifacts,
        });
        let to = Owner::person(
            OrganizationId::new("new-org").unwrap(),
            PrincipalId::new("new").unwrap(),
        );
        let accept = ActionContext::new("new", "restore", "backup.restore.accept").unwrap();
        let mut settled = Vec::new();
        for _ in 0..2 {
            records.restored(&fenced, Some(&to), &accept, 9).unwrap();
            assert_eq!(world.store.artifact(gone.id).await.unwrap(), None);
            for id in [kept.id, shared.id, theirs.id, left.id] {
                let artifact = world.store.artifact(id).await.unwrap().unwrap();
                assert_eq!(artifact.owner.owner, to, "{}", world.kind);
                settled.push(artifact.change);
            }
            for n in 2..=5 {
                assert!(world.store.in_chat(chat(n)).await.unwrap().is_empty());
            }
            assert_eq!(world.store.in_chat(chat(1)).await.unwrap().len(), 2);
        }
        assert_eq!(settled[..4], settled[4..]);
        let moved = world.store.audit(left.id).await.unwrap().pop().unwrap();
        assert_eq!(moved.action, AuditAction::OwnerMoved);
        assert_eq!(moved.by, accept);
        assert_eq!(
            world
                .store
                .write(b"back".to_vec(), publish(2, "gone.txt"))
                .await,
            Err(refused(Refusal::ChatGone))
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_014_deletions_are_repeated_in_the_order_they_are_given() {
    for keep_first in [true, false] {
        for world in worlds() {
            let Some(sql) = world.sql.clone() else {
                continue;
            };
            let made = world.publish(1, "plan.txt", "one").await;
            world
                .store
                .link(made.id, chat(2), by("link"), 2)
                .await
                .unwrap();
            let fence = |n, artifacts| FencedChat {
                conversation: chat(n),
                artifacts,
            };
            let mut fenced = [
                fence(2, ChatArtifacts::Keep),
                fence(1, ChatArtifacts::Delete),
            ];
            if !keep_first {
                fenced.reverse();
            }
            let accept = ActionContext::new("new", "restore", "backup.restore.accept").unwrap();
            SqlArtifactRecords::new(sql)
                .restored(&fenced, None, &accept, 9)
                .unwrap();
            let left = world.store.artifact(made.id).await.unwrap();
            assert_eq!(left.is_none(), keep_first, "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_copy_022_an_owners_artifacts_are_walked_once_each_through_every_app() {
    for world in worlds() {
        let notes = ArtifactOwner {
            app: AppNamespace::extension("notes").unwrap(),
            ..ann()
        };
        let mut mine = Vec::new();
        for n in 0..7 {
            let owner = if n % 2 == 0 { ann() } else { notes.clone() };
            let write = publish_as(1, &format!("{n}.txt"), owner);
            let written = world.store.write(b"mine".to_vec(), write).await.unwrap();
            mine.push((written.id.to_string(), written.id));
        }
        let theirs = publish_as(2, "team.txt", team());
        world.store.write(b"theirs".to_vec(), theirs).await.unwrap();
        mine.sort_by(|a, b| a.0.cmp(&b.0));
        let gone = mine.remove(3).1;
        world.store.delete(gone, by("delete"), 9).await.unwrap();
        let changed = mine[0].1;
        world
            .store
            .write(b"more".to_vec(), revise(changed, 1))
            .await
            .unwrap();
        let mut walked = Vec::new();
        loop {
            let after = walked.last().map(|one: &Changed| one.id);
            let page = world.store.owned(ann().owner, after, 2).await.unwrap();
            assert!(page.len() <= 2, "{}", world.kind);
            if page.is_empty() {
                break;
            }
            walked.extend(page);
        }
        let ids: Vec<_> = walked.iter().map(|one| one.id).collect();
        let expected: Vec<_> = mine.iter().map(|one| one.1).collect();
        assert_eq!(ids, expected, "{}", world.kind);
        for one in walked {
            let artifact = world.store.artifact(one.id).await.unwrap().unwrap();
            assert_eq!(one.change, artifact.change, "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_035_single_version_lookup_matches_history() {
    for world in worlds() {
        let first = world.publish(1, "notes.md", "v1 body").await;
        world.publish(1, "notes.md", "v2 body longer").await;
        let all = world.store.versions(first.id).await.unwrap();
        assert_eq!(all.len(), 2, "{}", world.kind);
        for expected in &all {
            let got = world
                .store
                .version(first.id, expected.number)
                .await
                .unwrap();
            assert_eq!(got.as_ref(), Some(expected), "{}", world.kind);
        }
        assert_eq!(world.store.version(first.id, 0).await.unwrap(), None);
        assert_eq!(world.store.version(first.id, 3).await.unwrap(), None);
        assert_eq!(world.store.version(fresh(), 1).await.unwrap(), None);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_artstore_036_materialized_quotas_track_writes_deletes_and_owner_moves() {
    for world in worlds() {
        let one = world.publish(1, "one.txt", "12345").await;
        let two = world.publish(1, "two.txt", "1234567890").await;
        world.publish(1, "one.txt", "1234567").await;
        // Total held in chat(1) & ann(): 5 + 10 + 7 = 22 bytes.
        let room_before = world
            .store
            .room_left(one.id, Some(chat(1)))
            .await
            .unwrap()
            .unwrap();

        // Transfer chat(1) artifacts from ann() to team(): chat quota stays, owner quota moves.
        world
            .store
            .move_owner(chat(1), team().owner, by("move"), 10)
            .await
            .unwrap();
        let room_after_move = world
            .store
            .room_left(one.id, Some(chat(1)))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(room_after_move.bytes, room_before.bytes, "{}", world.kind);

        // Delete one.txt (12 bytes): chat(1) and team() quotas must both decrease by 12 bytes.
        world.store.delete(one.id, by("del"), 11).await.unwrap();
        let room_after_delete = world
            .store
            .room_left(two.id, Some(chat(1)))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            room_after_delete.bytes, room_before.bytes,
            "capped by per-file max: {}",
            world.kind
        );

        // Verify SQLite materialized quota tables exactly match SUM(held) over artifacts.
        if let Some(sql) = &world.sql {
            let (owner_sum, owner_mat, chat_sum, chat_mat): (u64, u64, u64, u64) = sql
                .read(|tx| -> Result<_, SqlError> {
                    let owner_sum: u64 = tx
                        .query_one(
                            "SELECT CAST(COALESCE(SUM(held), 0) AS BIGINT) FROM artifacts
                             WHERE organization = ? AND owner_kind = ? AND owner = ?",
                            params![
                                team().owner.organization().as_str(),
                                team().owner.subject().kind(),
                                team().owner.subject().id()
                            ],
                        )?
                        .get(0)?;
                    let owner_mat: u64 = tx
                        .query_one(
                            "SELECT held FROM owner_quotas
                             WHERE organization = ? AND owner_kind = ? AND owner = ?",
                            params![
                                team().owner.organization().as_str(),
                                team().owner.subject().kind(),
                                team().owner.subject().id()
                            ],
                        )?
                        .get(0)?;
                    let chat_sum: u64 = tx
                        .query_one(
                            "SELECT CAST(COALESCE(SUM(held), 0) AS BIGINT) FROM artifacts
                             WHERE made_in = ?",
                            params![chat(1).to_string()],
                        )?
                        .get(0)?;
                    let chat_mat: u64 = tx
                        .query_one(
                            "SELECT held FROM chat_quotas WHERE conversation = ?",
                            params![chat(1).to_string()],
                        )?
                        .get(0)?;
                    // ann() should have its zeroed quota row pruned.
                    let ann_row = tx.query_opt(
                        "SELECT held FROM owner_quotas
                         WHERE organization = ? AND owner_kind = ? AND owner = ?",
                        params![
                            ann().owner.organization().as_str(),
                            ann().owner.subject().kind(),
                            ann().owner.subject().id()
                        ],
                    )?;
                    assert!(ann_row.is_none());
                    Ok((owner_sum, owner_mat, chat_sum, chat_mat))
                })
                .unwrap();
            assert_eq!((owner_sum, owner_mat), (10, 10));
            assert_eq!((chat_sum, chat_mat), (10, 10));
        }

        // Delete remaining artifact: both quota rows should be pruned.
        world.store.delete(two.id, by("del2"), 12).await.unwrap();
        if let Some(sql) = &world.sql {
            let (owners, chats): (u64, u64) = sql
                .read(|tx| -> Result<_, SqlError> {
                    let owners: u64 = tx
                        .query_one("SELECT COUNT(*) FROM owner_quotas", &[])?
                        .get(0)?;
                    let chats: u64 = tx
                        .query_one("SELECT COUNT(*) FROM chat_quotas", &[])?
                        .get(0)?;
                    Ok((owners, chats))
                })
                .unwrap();
            assert_eq!((owners, chats), (0, 0));
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn transient_unavailable_keeps_blob_pinned_until_restart() {
    for world in worlds() {
        world.records_faults.next(RecordsFault::Offline);
        let write = asked(publish(1, "transient.txt"), "req-transient");
        let err = world
            .store
            .write(b"hello".to_vec(), write)
            .await
            .unwrap_err();
        assert!(
            matches!(
                err,
                ArtifactStoreError::Records(RecordsError::Unavailable(_))
            ),
            "{}: {err:?}",
            world.kind
        );
        assert_eq!(world.files().await, 1, "{}", world.kind);
        assert_eq!(world.store.sweep().await.unwrap(), 0, "{}", world.kind);
        assert_eq!(world.files().await, 1, "{}", world.kind);
        assert_eq!(
            world.restarted().sweep().await.unwrap(),
            0,
            "{}",
            world.kind
        );
        assert_eq!(world.files().await, 0, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn sweep_skips_list_when_backend_disables_local_pin_sweep() {
    use async_trait::async_trait;
    use nessa_artifacts::{
        application::{ArtifactBytes, ArtifactStore, BytesError},
        domain::BlobName,
    };
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    };

    struct SharedBytesStub {
        blobs: Mutex<std::collections::HashSet<BlobName>>,
        list_called: AtomicBool,
    }

    #[async_trait]
    impl ArtifactBytes for SharedBytesStub {
        async fn put(&self, blob: BlobName, _bytes: Vec<u8>) -> Result<(), BytesError> {
            self.blobs.lock().unwrap().insert(blob);
            Ok(())
        }
        async fn read(&self, _: BlobName, _: u64, _: usize) -> Result<Vec<u8>, BytesError> {
            Ok(Vec::new())
        }
        async fn remove(&self, blob: BlobName) -> Result<(), BytesError> {
            self.blobs.lock().unwrap().remove(&blob);
            Ok(())
        }
        async fn list(&self) -> Result<Vec<BlobName>, BytesError> {
            self.list_called.store(true, Ordering::SeqCst);
            Err(BytesError::Unavailable(
                "list must not be called on shared backend".into(),
            ))
        }
        fn supports_local_pin_sweep(&self) -> bool {
            false
        }
    }

    let peer_blob = BlobName::fresh();
    let stub = Arc::new(SharedBytesStub {
        blobs: Mutex::new(std::collections::HashSet::from([peer_blob])),
        list_called: AtomicBool::new(false),
    });
    let world = worlds().into_iter().next().unwrap();
    let store = ArtifactStore::new(world.records.clone(), stub.clone());
    assert!(!store.supports_local_pin_sweep());
    assert_eq!(store.sweep().await.unwrap(), 0);
    assert!(!stub.list_called.load(Ordering::SeqCst));
    assert!(
        stub.blobs.lock().unwrap().contains(&peer_blob),
        "peer-pod in-flight blob must not be deleted by sweep()"
    );
}

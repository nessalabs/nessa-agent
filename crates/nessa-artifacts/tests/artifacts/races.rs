use crate::support::*;
use nessa_artifacts::application::ChatArtifacts;
use nessa_artifacts::domain::Refusal;
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

const ROUNDS: u8 = 40;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_artstore_004_two_writers_on_one_version() {
    for world in worlds() {
        let first = world.publish(1, "plan.txt", "0").await;
        world
            .store
            .link(first.id, chat(2), by("link"), 2)
            .await
            .unwrap();
        for round in 1..=u32::from(ROUNDS) {
            let write = |from: u8| {
                let store = world.store.clone();
                tokio::spawn(async move {
                    store
                        .write(
                            format!("{round} from {from}").into_bytes(),
                            from_chat(revise(first.id, round), from),
                        )
                        .await
                })
            };
            let (one, two) = (write(1), write(2));
            let outcomes = [one.await.unwrap(), two.await.unwrap()];
            let made = outcomes
                .iter()
                .filter(|outcome| {
                    outcome
                        .as_ref()
                        .is_ok_and(|written| written.version == round + 1)
                })
                .count();
            assert_eq!(made, 1, "{}: {outcomes:?}", world.kind);
            assert!(outcomes.contains(&Err(refused(Refusal::Stale))));
        }
        assert_eq!(world.files().await, usize::from(ROUNDS) + 1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_request_sent_twice_at_once_makes_one_version() {
    for world in worlds() {
        for round in 0..ROUNDS {
            let send = || {
                let store = world.store.clone();
                tokio::spawn(async move {
                    store
                        .write(
                            b"one".to_vec(),
                            asked(publish(1, &format!("{round}.txt")), &format!("r{round}")),
                        )
                        .await
                })
            };
            let (one, two) = (send(), send());
            let answers: BTreeSet<_> = [one.await.unwrap(), two.await.unwrap()]
                .into_iter()
                .map(|written| {
                    let written = written.unwrap();
                    (written.id.to_string(), written.version)
                })
                .collect();
            assert_eq!(answers.len(), 1, "{}", world.kind);
        }
        assert_eq!(world.files().await, usize::from(ROUNDS));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_artstore_007_a_link_racing_a_chat_deletion() {
    for world in worlds() {
        for round in 0..ROUNDS {
            let (from, to) = (100 + round, 200);
            let made = world.publish(from, "plan.txt", "one").await;
            let link = {
                let store = world.store.clone();
                tokio::spawn(async move { store.link(made.id, chat(to), by("link"), 2).await })
            };
            let release = {
                let store = world.store.clone();
                tokio::spawn(async move {
                    store
                        .release_chat(chat(from), ann(), ChatArtifacts::Delete, by("d"), 3)
                        .await
                })
            };
            let linked = link.await.unwrap();
            let released = release.await.unwrap().unwrap();
            let there = world.store.artifact(made.id).await.unwrap().is_some();
            match linked {
                Ok(_) => {
                    assert!(there, "{}: a linked artifact was deleted", world.kind);
                    assert_eq!(world.text(made.id, 1).await, "one");
                    assert_eq!(released.outcome.unlinked.len(), 1);
                }
                Err(error) => {
                    assert_eq!(error, refused(Refusal::NotFound));
                    assert!(!there);
                    assert_eq!(released.outcome.removed.len(), 1);
                }
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_publish_racing_its_chats_deletion_is_kept_or_refused() {
    for world in worlds() {
        for round in 0..ROUNDS {
            let write = {
                let store = world.store.clone();
                tokio::spawn(
                    async move { store.write(b"one".to_vec(), publish(round, "a.txt")).await },
                )
            };
            let release = {
                let store = world.store.clone();
                tokio::spawn(async move {
                    store
                        .release_chat(chat(round), ann(), ChatArtifacts::Delete, by("d"), 3)
                        .await
                })
            };
            let written = write.await.unwrap();
            release.await.unwrap().unwrap();
            if let Err(error) = written {
                assert_eq!(error, refused(Refusal::ChatGone));
            }
            assert!(world.store.in_chat(chat(round)).await.unwrap().is_empty());
        }
        assert_eq!(world.files().await, 0, "{}", world.kind);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reads_beside_writes_and_deletions_are_whole() {
    for world in worlds() {
        let done = Arc::new(AtomicBool::new(false));
        let seen = world.publish(1, "seen.txt", "0").await;
        let readers: Vec<_> = (0..3)
            .map(|_| {
                let (store, done) = (world.store.clone(), done.clone());
                tokio::spawn(async move {
                    while !done.load(Ordering::Relaxed) {
                        store.versions(seen.id).await.unwrap();
                        store.artifact(seen.id).await.unwrap();
                        store.in_chat(chat(1)).await.unwrap();
                    }
                })
            })
            .collect();
        for round in 1..=ROUNDS {
            world
                .publish(1, "seen.txt", &format!("version {round}"))
                .await;
            let short = world.publish(1, "short.txt", "one").await;
            world.store.delete(short.id, by("d"), 2).await.unwrap();
        }
        done.store(true, Ordering::Relaxed);
        for reader in readers {
            assert!(reader.await.is_ok(), "{}", world.kind);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_release_beside_a_move_over_the_same_artifacts_does_not_lock_up() {
    for world in worlds() {
        for round in 0..ROUNDS {
            let (made_in, linked_to) = (round, 100 + round);
            for number in 0..6 {
                let made = world
                    .publish(made_in, &format!("{number}.txt"), "one")
                    .await;
                world
                    .store
                    .link(made.id, chat(linked_to), by("link"), 2)
                    .await
                    .unwrap();
            }
            let release = {
                let store = world.store.clone();
                tokio::spawn(async move {
                    store
                        .release_chat(chat(linked_to), ann(), ChatArtifacts::Keep, by("d"), 3)
                        .await
                })
            };
            let moved = world
                .store
                .move_owner(chat(made_in), ann().owner, team().owner, by("move"), 3)
                .await;
            assert_eq!(moved.unwrap().len(), 6, "{}", world.kind);
            let released = release.await.unwrap().unwrap();
            assert_eq!(released.outcome.unlinked.len(), 6);
        }
    }
}

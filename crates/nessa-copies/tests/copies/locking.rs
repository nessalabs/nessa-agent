use crate::world::{content, settle, turn_on, World, DESK, LAPTOP, ME, PERSON};
use nessa_copies::application::{ArtifactCopyState, CopyKeys, LockProblem};
use nessa_copies::domain::Place;
use nessa_copies::stand_ins::Fault;

fn place(artifact: &str) -> Place {
    Place {
        owner: ME.into(),
        gateway: DESK.into(),
        artifact: artifact.into(),
    }
}

async fn desk() -> (World, nessa_copies::application::Copies) {
    let desk = World::new();
    desk.source.write(PERSON, "a", vec![7; 9 * 1024 * 1024]);
    desk.source.write(PERSON, "a", b"second".to_vec());
    let copies = turn_on(&desk).await;
    (desk, copies)
}

#[tokio::test]
async fn another_computer_seals_the_copies_again() {
    let (desk, copies) = desk().await;
    let laptop = World::beside(desk.cloud.clone(), desk.keys.clone(), LAPTOP);
    let other = laptop.copies();
    let locked = other.locked_copies().await.unwrap();
    assert_eq!(locked.len(), 1);
    assert_eq!((&locked[0].place, locked[0].key_version), (&place("a"), 1));
    let from = desk.keys.key_for(&locked[0].key).await.unwrap();
    let to = desk.keys.new_version(&locked[0].key);
    other.seal_again(&place("a"), &from, &to).await.unwrap();
    other.seal_again(&place("a"), &from, &to).await.unwrap();
    let locked = other.locked_copies().await.unwrap();
    assert_eq!(locked[0].key_version, 2);
    assert_eq!(desk.says(DESK, "a"), Some(2));
    assert_eq!(content(&laptop.reader(), DESK, "a", 2).await, b"second");
    assert_eq!(
        content(&laptop.reader(), DESK, "a", 1).await.len(),
        9 * 1024 * 1024
    );
    desk.clock.advance(7 * 60 * 60 * 1000);
    settle(&copies).await;
    assert_eq!(desk.says(DESK, "a"), Some(2));
    desk.source.write(PERSON, "a", b"third".to_vec());
    settle(&copies).await;
    assert_eq!(content(&laptop.reader(), DESK, "a", 3).await, b"third");
}

#[tokio::test]
async fn signing_again_uses_the_new_account_key() {
    let (desk, copies) = desk().await;
    let locked = copies.locked_copies().await.unwrap();
    let key = desk.keys.key_for(&locked[0].key).await.unwrap();
    desk.keys.replace_account_key();
    let sent = desk.cloud.parts_sent();
    copies.sign_again(&place("a"), &key).await.unwrap();
    let locked = copies.locked_copies().await.unwrap();
    assert_eq!(locked[0].account_key_version, 2);
    assert_eq!(desk.cloud.parts_sent(), sent);
}

#[tokio::test]
async fn a_new_version_sent_meanwhile_is_left_alone() {
    let (desk, copies) = desk().await;
    let locked = copies.locked_copies().await.unwrap();
    let from = desk.keys.key_for(&locked[0].key).await.unwrap();
    let to = desk.keys.new_version(&locked[0].key);
    desk.source.write(PERSON, "a", b"third".to_vec());
    settle(&copies).await;
    assert_eq!(desk.says(DESK, "a"), Some(2));
    copies.seal_again(&place("a"), &from, &to).await.unwrap();
    assert_eq!(desk.says(DESK, "a"), Some(2));
    assert_eq!(content(&desk.reader(), DESK, "a", 3).await, b"third");
}

#[tokio::test]
async fn locking_again_never_brings_a_removed_copy_back() {
    let (desk, copies) = desk().await;
    let locked = copies.locked_copies().await.unwrap();
    let from = desk.keys.key_for(&locked[0].key).await.unwrap();
    let to = desk.keys.new_version(&locked[0].key);
    desk.source.delete("a");
    settle(&copies).await;
    copies.seal_again(&place("a"), &from, &to).await.unwrap();
    assert_eq!(desk.cloud.copies_held(), 0);
    let somebody = Place {
        owner: "account_you".into(),
        ..place("a")
    };
    let refused = copies.seal_again(&somebody, &from, &to).await;
    assert_eq!(refused, Err(LockProblem::Refused));
}

#[tokio::test(start_paused = true)]
async fn locking_again_can_break_anywhere_and_be_repeated() {
    for fault in [
        Fault::Refuse,
        Fault::LoseAnswer,
        Fault::ArriveLate,
        Fault::HangAfter,
    ] {
        for nth in 0.. {
            let desk = World::new();
            desk.source.write(PERSON, "a", b"first".to_vec());
            let copies = turn_on(&desk).await;
            let locked = copies.locked_copies().await.unwrap();
            let from = desk.keys.key_for(&locked[0].key).await.unwrap();
            let to = desk.keys.new_version(&locked[0].key);
            let there = place("a");
            desk.cloud.faults.break_call(nth, fault);
            for _ in 0..3 {
                let again = copies.seal_again(&there, &from, &to);
                let again = tokio::time::timeout(std::time::Duration::from_secs(3600), again);
                if again.await == Ok(Ok(())) {
                    break;
                }
            }
            let reached = desk.cloud.faults.calls() > nth;
            desk.cloud.faults.heal();
            desk.cloud.late_requests_arrive();
            assert_eq!(copies.locked_copies().await.unwrap()[0].key_version, 2);
            assert_eq!(content(&desk.reader(), DESK, "a", 1).await, b"first");
            desk.source.write(PERSON, "a", b"second".to_vec());
            settle(&copies).await;
            let state = desk.state(&copies, "a").await;
            assert_eq!(state, Some(ArtifactCopyState::Copied));
            if !reached {
                assert!(nth > 4);
                break;
            }
        }
    }
}

#[tokio::test]
async fn an_older_copy_is_never_locked_again_as_the_newest() {
    let (desk, copies) = desk().await;
    let backup = desk.cloud.backup();
    desk.source.write(PERSON, "a", b"third".to_vec());
    settle(&copies).await;
    let laptop = World::beside(desk.cloud.clone(), desk.keys.clone(), LAPTOP);
    assert_eq!(content(&laptop.reader(), DESK, "a", 3).await, b"third");
    desk.cloud.restore(backup);
    let there = place("a");
    let locked = desk.cloud.copy_at(DESK, "a").unwrap().key;
    let key = desk.keys.key_for(&locked.key).await.unwrap();
    desk.keys.replace_account_key();
    let signed = laptop.copies().sign_again(&there, &key).await;
    assert_eq!(signed, Err(LockProblem::Refused));
    assert_eq!(desk.says(DESK, "a"), Some(1));
}

#[tokio::test]
async fn a_full_account_can_still_lock_again() {
    let desk = World::new();
    desk.source.write(PERSON, "a", vec![7; 3_000]);
    let copies = turn_on(&desk).await;
    desk.cloud.allow_bytes(0);
    let locked = copies.locked_copies().await.unwrap();
    let from = desk.keys.key_for(&locked[0].key).await.unwrap();
    let to = desk.keys.new_version(&locked[0].key);
    copies.seal_again(&place("a"), &from, &to).await.unwrap();
    assert_eq!(copies.locked_copies().await.unwrap()[0].key_version, 2);
}

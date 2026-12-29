use crate::world::{content, settle, signed_in, turn_on, World, DESK, LAPTOP, ME, PERSON};
use nessa_copies::application::{ArtifactCopyState, CopiesState, CopyKeys, LockProblem};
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

#[tokio::test]
async fn a_copy_whose_key_cannot_be_read_is_sent_again_where_the_artifact_is_kept() {
    let (desk, copies) = desk().await;
    let locked = copies.locked_copies().await.unwrap();
    let to = desk.keys.new_version(&locked[0].key);
    let laptop = World::beside(desk.cloud.clone(), desk.keys.clone(), LAPTOP);
    let other = laptop.copies();
    assert_eq!(other.send_again(&place("a"), &to).await, Ok(false));
    assert_eq!(other.locked_copies().await.unwrap()[0].key_version, 1);

    desk.source.write(PERSON, "a", b"third".to_vec());
    assert_eq!(copies.send_again(&place("a"), &to).await, Ok(true));
    let sent = desk.cloud.parts_sent();
    assert_eq!(copies.send_again(&place("a"), &to).await, Ok(true));
    assert_eq!(desk.cloud.parts_sent(), sent);
    let locked = copies.locked_with(&to.key.key).await.unwrap();
    assert_eq!(locked[0].key_version, 2);
    for (version, words) in [(2, &b"second"[..]), (3, b"third")] {
        assert_eq!(content(&laptop.reader(), DESK, "a", version).await, words);
    }
    settle(&copies).await;
    assert_eq!(desk.cloud.parts_sent(), sent);
    let state = desk.state(&copies, "a").await;
    assert_eq!(state, Some(ArtifactCopyState::Copied));

    let another = desk.keys.new_version("key_another");
    assert_eq!(copies.send_again(&place("a"), &another).await, Ok(false));
    let somebody = Place {
        owner: "account_you".into(),
        ..place("a")
    };
    let refused = copies.send_again(&somebody, &to).await;
    assert_eq!(refused, Err(LockProblem::Refused));
    desk.source.delete("a");
    assert_eq!(copies.send_again(&place("a"), &to).await, Ok(false));
    settle(&copies).await;
    assert_eq!(copies.send_again(&place("a"), &to).await, Ok(false));
    assert_eq!(desk.cloud.copies_held(), 0);
}

#[tokio::test]
async fn a_copy_that_does_not_fit_when_sent_again_holds_nothing_up() {
    let desk = World::new();
    desk.source.write(PERSON, "a", vec![7; 3_000]);
    let copies = turn_on(&desk).await;
    let locked = copies.locked_copies().await.unwrap();
    let to = desk.keys.new_version(&locked[0].key);
    desk.cloud.allow_bytes(0);
    desk.source.write(PERSON, "a", vec![8; 9_000]);
    assert_eq!(copies.send_again(&place("a"), &to).await, Ok(false));
    let status = copies.status().await.unwrap();
    assert_eq!((status.state, status.waiting), (CopiesState::Full, 1));
    assert_eq!(copies.locked_copies().await.unwrap()[0].key_version, 1);
    desk.source.write(PERSON, "a", vec![9; 2_000]);
    desk.cloud.allow_bytes(1_000_000);
    assert_eq!(copies.send_again(&place("a"), &to).await, Ok(true));
}

#[tokio::test(start_paused = true)]
async fn sending_again_can_break_anywhere_and_be_repeated() {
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
            let to = desk.keys.new_version(&locked[0].key);
            let there = place("a");
            desk.cloud.faults.break_call(nth, fault);
            for _ in 0..3 {
                let again = copies.send_again(&there, &to);
                let again = tokio::time::timeout(std::time::Duration::from_secs(3600), again);
                if again.await == Ok(Ok(true)) {
                    break;
                }
            }
            let reached = desk.cloud.faults.calls() > nth;
            desk.cloud.faults.heal();
            desk.cloud.late_requests_arrive();
            settle(&copies).await;
            assert_eq!(copies.locked_copies().await.unwrap()[0].key_version, 2);
            assert_eq!(content(&desk.reader(), DESK, "a", 1).await, b"first");
            if !reached {
                assert!(nth > 2);
                break;
            }
        }
    }
}

#[tokio::test]
async fn asking_for_each_keys_copies_reads_the_list_once_and_sees_what_changed() {
    let (desk, copies) = desk().await;
    for artifact in ["b", "c", "d"] {
        desk.source
            .write(PERSON, artifact, artifact.as_bytes().to_vec());
    }
    settle(&copies).await;
    let all = copies.locked_copies().await.unwrap();
    assert_eq!(all.len(), 4);
    let calls = || desk.cloud.faults.calls();
    let before = calls();
    for one in &all {
        assert_eq!(
            copies.locked_with(&one.key).await.unwrap(),
            std::slice::from_ref(one),
            "{:?}",
            one.place
        );
    }
    let once = calls() - before;
    assert!(once < all.len(), "{once} calls for one list");
    assert_eq!(copies.locked_with("key_none").await, Ok(Vec::new()));

    let first = &all[0];
    let from = desk.keys.key_for(&first.key).await.unwrap();
    let to = desk.keys.new_version(&first.key);
    copies.seal_again(&first.place, &from, &to).await.unwrap();
    let now = copies.locked_with(&first.key).await.unwrap();
    assert_eq!(now[0].key_version, 2);

    desk.source.delete(&first.place.artifact);
    settle(&copies).await;
    copies.seal_again(&first.place, &to, &to).await.unwrap();
    assert_eq!(copies.locked_with(&first.key).await, Ok(Vec::new()));

    let other = &all[1];
    desk.source.delete(&other.place.artifact);
    settle(&copies).await;
    desk.clock.advance(60 * 1000);
    assert_eq!(copies.locked_with(&other.key).await, Ok(Vec::new()));

    desk.sign_ins.set(Ok(None));
    let signed_out = copies.locked_with(&first.key).await;
    assert_eq!(signed_out, Err(LockProblem::NotSignedIn));
}

#[tokio::test]
async fn copies_of_another_account_are_never_taken_from_the_last_accounts_list() {
    let (desk, copies) = desk().await;
    let mine = copies.locked_copies().await.unwrap();
    copies.locked_with(&mine[0].key).await.unwrap();
    desk.sign_ins.set(Ok(Some(signed_in("account_you", DESK))));
    let theirs = copies.locked_with(&mine[0].key).await;
    assert!(theirs.is_err(), "{theirs:?}");
}

#[tokio::test]
async fn spec_acctkey_034_every_computer_stops_and_nothing_stays_on_the_shelves() {
    let (desk, copies) = desk().await;
    let laptop = World::beside(desk.cloud.clone(), desk.keys.clone(), LAPTOP);
    laptop.source.write(PERSON, "b", b"on the laptop".to_vec());
    turn_on(&laptop).await;
    assert!(desk.says(DESK, "a").is_some() && desk.says(LAPTOP, "b").is_some());

    let new = World::beside(desk.cloud.clone(), desk.keys.clone(), "device_new");
    let other = new.copies().open_shelves("somebody else").await;
    assert_eq!(other, Err(LockProblem::NotSignedIn));
    let shelves = new.copies().open_shelves(ME).await.unwrap();
    assert_eq!(shelves.len(), 2);
    for shelf in &shelves {
        let copies = new.copies();
        let stops = |account| copies.stop_shelf(account, &shelf.gateway, shelf.run);
        assert_eq!(stops("somebody else").await, Err(LockProblem::NotSignedIn));
        stops(ME).await.unwrap();
    }
    assert_eq!((desk.says(DESK, "a"), desk.says(LAPTOP, "b")), (None, None));
    assert_eq!(new.copies().open_shelves(ME).await, Ok(Vec::new()));

    desk.source.write(PERSON, "a", b"third".to_vec());
    settle(&copies).await;
    assert_eq!(desk.says(DESK, "a"), None);
}

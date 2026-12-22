use crate::world::{by, settle, signed_in, turn_on, World, DESK, ME, PERSON};
use nessa_copies::application::{ChangeProblem, CopiesState, CopyKeys, LockProblem};
use nessa_copies::stand_ins::Fault;
use std::sync::Arc;
use std::time::Duration;

fn runs(copies: &Arc<nessa_copies::application::Copies>) -> tokio::task::JoinHandle<()> {
    let copies = copies.clone();
    tokio::spawn(async move { copies.run().await })
}

async fn a_moment() {
    tokio::time::sleep(Duration::from_secs(1)).await;
}

#[tokio::test(start_paused = true)]
async fn requests_that_hang_do_not_keep_the_copies() {
    for hangs in [1, 2] {
        let world = World::new();
        world.source.write(PERSON, "a", vec![1]);
        let copies = Arc::new(turn_on(&world).await);
        let running = runs(&copies);
        a_moment().await;
        world.source.write(PERSON, "a", vec![2]);
        world.cloud.faults.break_next(1, Fault::HangBefore);
        copies.artifacts_changed();
        a_moment().await;
        world.cloud.faults.break_next(hangs, Fault::HangBefore);
        world.signs_out(&copies).await;
        assert_eq!(world.cloud.copies_held(), 0, "{hangs}");
        let state = copies.status().await.unwrap().state;
        assert_eq!(state, CopiesState::Off, "{hangs}");
        running.abort();
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_that_already_hangs_does_not_block_signing_out() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = Arc::new(turn_on(&world).await);
    let running = runs(&copies);
    a_moment().await;
    world.cloud.faults.break_next(1, Fault::HangBefore);
    copies.set(by(), "off", false).await.unwrap();
    a_moment().await;
    assert_eq!(world.cloud.copies_held(), 1);
    world.signs_out(&copies).await;
    assert_eq!(world.cloud.copies_held(), 0);
    running.abort();
}

#[tokio::test(start_paused = true)]
async fn locking_many_copies_again_ends_when_signing_out() {
    let world = World::new();
    for name in ["a", "b", "c"] {
        world.source.write(PERSON, name, vec![1]);
    }
    let copies = Arc::new(turn_on(&world).await);
    let mut work = Vec::new();
    for one in copies.locked_copies().await.unwrap() {
        let from = world.keys.key_for(&one.key).await.unwrap();
        let to = world.keys.new_version(&one.key);
        work.push((one.place, from, to));
    }
    world.cloud.faults.break_next(1, Fault::HangBefore);
    let locking = tokio::spawn({
        let copies = copies.clone();
        async move {
            let mut answers = Vec::new();
            for (place, from, to) in work {
                answers.push(copies.seal_again(&place, &from, &to).await);
            }
            answers
        }
    });
    a_moment().await;
    copies.departing(&signed_in(ME, DESK), by()).await;
    let answers = locking.await.unwrap();
    assert_eq!(answers, [Err(LockProblem::TryLater); 3]);
    assert_eq!(world.cloud.copies_held(), 0);
}

#[tokio::test(start_paused = true)]
async fn nobody_turns_copies_on_while_signing_out() {
    for disconnected in [true, false] {
        for wait in 0..40 {
            let world = World::new();
            world.source.write(PERSON, "a", vec![1]);
            let copies = Arc::new(turn_on(&world).await);
            let running = runs(&copies);
            a_moment().await;
            world.cloud.faults.break_next(2, Fault::HangBefore);
            let desk = signed_in(ME, DESK);
            let (_, on) = tokio::join!(copies.departing(&desk, by()), async {
                tokio::time::sleep(Duration::from_millis(200 * wait)).await;
                copies.set(by(), "on-again", true).await
            });
            assert_eq!(on, Err(ChangeProblem::NotConnected), "{wait}");
            let who = (!disconnected).then(|| signed_in(ME, DESK));
            world.signs_in(&copies, who);
            a_moment().await;
            assert_eq!(world.cloud.copies_held(), 0, "{wait}");
            let state = copies.status().await.unwrap().state;
            assert_eq!(state, CopiesState::Off, "{wait}");
            running.abort();
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_question_from_before_the_sign_out_changes_nothing_after_it() {
    let world = World::new();
    let copies = Arc::new(world.copies());
    world.keys.faults.break_next(1, Fault::Slow);
    let asking = tokio::spawn({
        let copies = copies.clone();
        async move { copies.set(by(), "on", true).await }
    });
    a_moment().await;
    world.signs_out(&copies).await;
    world.signs_in(&copies, Some(signed_in(ME, DESK)));
    assert_eq!(asking.await.unwrap(), Err(ChangeProblem::NotConnected));
    settle(&copies).await;
    assert!(!world.cloud.is_open(DESK));
}

#[tokio::test(start_paused = true)]
async fn signing_out_never_waits_for_who_is_signed_in() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = Arc::new(turn_on(&world).await);
    let locked = copies.locked_copies().await.unwrap().remove(0);
    let key = world.keys.key_for(&locked.key).await.unwrap();
    let running = runs(&copies);
    a_moment().await;
    world.sign_ins.faults.always(Fault::HangBefore);
    copies.artifacts_changed();
    let locking = tokio::spawn({
        let copies = copies.clone();
        async move { copies.sign_again(&locked.place, &key).await }
    });
    a_moment().await;
    let before = tokio::time::Instant::now();
    copies.departing(&signed_in(ME, DESK), by()).await;
    assert_eq!(before.elapsed(), Duration::ZERO);
    assert_eq!(world.cloud.copies_held(), 0);
    assert_eq!(locking.await.unwrap(), Err(LockProblem::TryLater));
    running.abort();
}

#[tokio::test(start_paused = true)]
async fn a_stop_that_fails_is_recorded_once() {
    let world = World::new();
    let copies = turn_on(&world).await;
    for fault in [Fault::HangBefore, Fault::Refuse] {
        world.cloud.faults.always(fault);
        copies.departing(&signed_in(ME, DESK), by()).await;
        world.signs_in(&copies, Some(signed_in(ME, DESK)));
        let _ = tokio::time::timeout(Duration::from_secs(60), copies.work()).await;
    }
    world.cloud.faults.heal();
    settle(&copies).await;
    assert_eq!(
        world.causes().await[2..],
        [
            "copies: on -> stopping (signed_out)",
            "copies: stopping -> stopping (cloud_unavailable)",
            "copies: stopping -> off (cloud_answered)",
        ]
    );
}

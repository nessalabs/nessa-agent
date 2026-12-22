use crate::world::{by, id, settle, signed_in, turn_on, World, DESK, ME, PERSON};
use nessa_copies::application::{ChangeProblem, CopiesState, CopiesStore, CopyKeys, LockProblem};
use nessa_copies::stand_ins::Fault;
use std::sync::Arc;
use std::time::Duration;

const SLOW: Fault = Fault::Slow(Duration::from_secs(30));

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
    world.keys.faults.break_next(1, SLOW);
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

#[tokio::test(start_paused = true)]
async fn a_question_from_during_the_sign_out_changes_nothing_after_it() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = Arc::new(turn_on(&world).await);
    copies.set_artifact(by(), "out", "a", false).await.unwrap();
    settle(&copies).await;
    let events = world.causes().await.len();
    world.cloud.faults.always(Fault::HangBefore);
    let leaving = tokio::spawn({
        let copies = copies.clone();
        async move { copies.departing(&signed_in(ME, DESK), by()).await }
    });
    a_moment().await;
    world.keys.faults.break_next(1, SLOW);
    world.source.faults.break_next(1, SLOW);
    copies.sign_in_changed();
    let on = tokio::spawn({
        let copies = copies.clone();
        async move { copies.set(by(), "on", true).await }
    });
    let included = tokio::spawn({
        let copies = copies.clone();
        async move { copies.set_artifact(by(), "in", "a", true).await }
    });
    leaving.await.unwrap();
    world.cloud.faults.heal();
    let still_shut = copies.set(by(), "on-early", true).await;
    assert_eq!(still_shut, Err(ChangeProblem::NotConnected));
    world.signs_in(&copies, Some(signed_in(ME, DESK)));
    assert_eq!(on.await.unwrap(), Err(ChangeProblem::NotConnected));
    assert_eq!(included.await.unwrap(), Err(ChangeProblem::NotConnected));
    settle(&copies).await;
    assert!(!world.cloud.is_open(DESK));
    let (refused, changed): (Vec<_>, Vec<_>) = world
        .events()
        .await
        .into_iter()
        .partition(|event| event.asked.is_some());
    assert_eq!((changed.len(), refused.len()), (events + 3, 3));
}

#[tokio::test(start_paused = true)]
async fn including_an_artifact_asked_before_the_sign_out_changes_nothing_after_it() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = Arc::new(turn_on(&world).await);
    copies.set_artifact(by(), "out", "a", false).await.unwrap();
    settle(&copies).await;
    world.source.faults.break_next(1, SLOW);
    let asking = tokio::spawn({
        let copies = copies.clone();
        async move { copies.set_artifact(by(), "in", "a", true).await }
    });
    a_moment().await;
    world.signs_out(&copies).await;
    world.signs_in(&copies, Some(signed_in(ME, DESK)));
    assert_eq!(asking.await.unwrap(), Err(ChangeProblem::NotConnected));
    copies.set(by(), "on-again", true).await.unwrap();
    settle(&copies).await;
    assert_eq!(world.cloud.copies_held(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_question_asked_before_another_account_signs_in_changes_nothing() {
    let world = World::new();
    world.source.write(PERSON, "a", vec![1]);
    let copies = Arc::new(world.copies());
    world.keys.faults.break_next(1, SLOW);
    world.source.faults.break_next(1, SLOW);
    let on = tokio::spawn({
        let copies = copies.clone();
        async move { copies.set(by(), "on", true).await }
    });
    let out = tokio::spawn({
        let copies = copies.clone();
        async move { copies.set_artifact(by(), "out", "a", false).await }
    });
    a_moment().await;
    world.signs_in(&copies, Some(signed_in("acct_other", DESK)));
    assert_eq!(on.await.unwrap(), Err(ChangeProblem::NotConnected));
    assert_eq!(out.await.unwrap(), Err(ChangeProblem::NotConnected));
    assert!(world.store.standings().await.unwrap().is_empty());
    let kept = world.store.item(&id(ME), &id("a")).await.unwrap();
    assert!(!kept.left_out && kept.item.is_empty());
}

#[tokio::test]
async fn a_start_that_fails_is_recorded_once() {
    let world = World::new();
    let copies = world.copies();
    copies.set(by(), "on", true).await.unwrap();
    world.cloud.faults.always(Fault::Refuse);
    for _ in 0..3 {
        copies.work().await;
        copies.artifacts_changed();
    }
    world.cloud.faults.heal();
    settle(&copies).await;
    assert_eq!(
        world.causes().await,
        [
            "copies: off -> starting (asked)",
            "copies: starting -> starting (cloud_unavailable)",
            "copies: starting -> on (cloud_answered)",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn one_failed_store_call_does_not_end_a_sign_out() {
    for fault in [Fault::Refuse, Fault::LoseAnswer, Fault::HangBefore] {
        for nth in 0..8 {
            let world = World::new();
            world.source.write(PERSON, "a", vec![1]);
            let copies = turn_on(&world).await;
            world.store.faults.break_call(nth, fault);
            world.signs_out(&copies).await;
            assert_eq!(world.cloud.copies_held(), 0, "{fault:?} at {nth}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn turning_off_is_acted_on_when_its_answer_is_lost() {
    for fault in [Fault::LoseAnswer, Fault::HangAfter] {
        let world = World::new();
        world.source.write(PERSON, "a", vec![1]);
        let copies = Arc::new(turn_on(&world).await);
        let running = runs(&copies);
        a_moment().await;
        world.store.faults.break_call(2, fault);
        let asked = copies.set(by(), "off", false);
        let asked = tokio::time::timeout(Duration::from_secs(1), asked).await;
        assert!(!matches!(asked, Ok(Ok(_))));
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert_eq!(world.cloud.copies_held(), 0, "{fault:?}");
        running.abort();
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_done_meanwhile_is_not_asked_again() {
    let world = World::new();
    let copies = Arc::new(turn_on(&world).await);
    copies.set(by(), "off", false).await.unwrap();
    let before = world.cloud.faults.calls();
    let slow = Fault::Slow(Duration::from_secs(5));
    world.cloud.faults.break_next(1, slow);
    let working = tokio::spawn({
        let copies = copies.clone();
        async move { copies.work().await }
    });
    a_moment().await;
    copies.set(by(), "on", true).await.unwrap();
    working.await.unwrap();
    assert_eq!(world.cloud.faults.calls() - before, 2);
    settle(&copies).await;
    assert!(world.cloud.is_open(DESK));
}

#[tokio::test(start_paused = true)]
async fn copies_stay_shut_while_the_key_work_of_a_sign_out_ends() {
    let world = World::new();
    let copies = Arc::new(turn_on(&world).await);
    world.keys.last_work_lasts(Duration::from_secs(5));
    let leaving = tokio::spawn({
        let copies = copies.clone();
        async move { copies.departing(&signed_in(ME, DESK), by()).await }
    });
    a_moment().await;
    assert!(!world.cloud.is_open(DESK));
    copies.sign_in_changed();
    let early = copies.set(by(), "early", true).await;
    assert_eq!(early, Err(ChangeProblem::NotConnected));
    leaving.await.unwrap();
    world.signs_in(&copies, Some(signed_in(ME, DESK)));
    copies.set(by(), "again", true).await.unwrap();
}

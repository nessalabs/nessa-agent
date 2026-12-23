use crate::outsider::{all_the_same, Outsider};
use crate::world::{World, PAGE};
use nessa_cloud_contract::{
    EndReason, LimitedUse, LiveRefusal, Mode, ReachedLimit, Refusal,
};
use nessa_shared_docs::application::Carried;
use nessa_shared_docs::domain::{after_end, after_join_refusal, Rest, Then};
use nessa_shared_docs::stand_ins::Fault;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

fn message() -> String {
    String::new()
}

fn refusals() -> Vec<LiveRefusal> {
    let message = message();
    vec![
        LiveRefusal::SlowDown {
            message: message.clone(),
            retry_after_seconds: 7,
        },
        LiveRefusal::TemporarilyUnavailable {
            message: message.clone(),
        },
        LiveRefusal::TooManyOpen {
            message: message.clone(),
        },
        LiveRefusal::SignInRequired {
            message: message.clone(),
        },
        LiveRefusal::NotFound {
            message: message.clone(),
        },
        LiveRefusal::Forbidden {
            message: message.clone(),
        },
        LiveRefusal::InvalidRequest {
            message: message.clone(),
            field: None,
        },
        LiveRefusal::KeyReplaced { message, newest: 1 },
    ]
}

async fn still_works(world: &World, zoe: &mut Outsider) {
    zoe.stays().await;
    world.carrying.look_again(Some(PAGE));
    zoe.adds(" zoe").await;
    let text = all_the_same(world, &mut [zoe]).await;
    assert!(text.contains("one") && text.contains("zoe"), "{text}");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_every_end() {
    for reason in [
        EndReason::Replaced,
        EndReason::Behind,
        EndReason::Restarting,
        EndReason::Moved,
        EndReason::Updated,
        EndReason::SignedOut,
        EndReason::Removed,
        EndReason::Stopped,
        EndReason::Paused,
    ] {
        let world = World::shared(Mode::Private, "one").await;
        let mut zoe = Outsider::invited(&world, "zoe", 1).await;
        world.live.end(&world.room, reason);
        clock::sleep(Duration::from_millis(1)).await;
        let wanted = match after_end(reason) {
            Then::JoinAgain { .. } | Then::ReadPage | Then::SignIn => Carried::Away,
            Then::Rest(rest) => Carried::Resting(rest),
        };
        assert_eq!(world.status(), wanted, "{reason:?}");
        still_works(&world, &mut zoe).await;
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_every_join_refusal() {
    for refusal in refusals() {
        let world = World::new(Mode::Private, "one");
        world.live.refuse_next_join(refusal.clone());
        world.carrying.follow(world.shared.clone(), 0);
        clock::sleep(Duration::from_millis(1)).await;
        let wanted = match after_join_refusal(&refusal) {
            Then::JoinAgain { .. } | Then::ReadPage | Then::SignIn => Carried::Away,
            Then::Rest(rest) => Carried::Resting(rest),
        };
        assert_eq!(world.status(), wanted, "{refusal:?}");
        world.carrying.look_again(None);
        world.in_step().await;
        let mut zoe = Outsider::invited(&world, "zoe", 1).await;
        still_works(&world, &mut zoe).await;
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_every_change_refusal() {
    let mut refusals = refusals();
    refusals.push(LiveRefusal::TooLarge {
        message: message(),
        allowed_bytes: 1,
    });
    refusals.push(LiveRefusal::RequestReused { message: message() });
    for refusal in refusals {
        let world = World::shared(Mode::Private, "one").await;
        let mut zoe = Outsider::invited(&world, "zoe", 1).await;
        world.live.refuse_next_change(refusal.clone());
        world.window().await.adds(&world, " two").await;
        clock::sleep(Duration::from_millis(5)).await;
        assert_eq!(world.text().await, "one two");
        world.carrying.look_again(None);
        assert_eq!(all_the_same(&world, &mut [&mut zoe]).await, "one two");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_waits_as_long_as_it_was_told() {
    let world = World::new(Mode::Private, "one");
    world.live.refuse_next_join(LiveRefusal::SlowDown {
        message: message(),
        retry_after_seconds: 40,
    });
    let started = clock::now();
    world.carrying.follow(world.shared.clone(), 0);
    world.in_step().await;
    let waited = (clock::now() - started).as_secs();
    assert!((40..42).contains(&waited), "{waited}");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_waits_grow() {
    let world = World::new(Mode::Private, "one");
    for _ in 0..8 {
        world.live.fail_next(Fault::Offline);
    }
    let started = clock::now();
    world.carrying.follow(world.shared.clone(), 0);
    world.in_step().await;
    let waited = (clock::now() - started).as_secs();
    assert!((8..=200).contains(&waited), "{waited}");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_limit_reached() {
    let world = World::shared(Mode::Private, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    world.live.refuse_next_change(LiveRefusal::OverLimit {
        message: message(),
        limit: LimitedUse::LiveBytes,
        allowed: 1,
        used: 1,
        asked: 1,
        tier_helps: false,
        while_new: false,
        resets_at_ms: None,
    });
    world.window().await.adds(&world, " two").await;
    world
        .becomes(Carried::Resting(Rest::LimitReached(Some(ReachedLimit {
            limit: LimitedUse::LiveBytes,
            allowed: 1,
            used: 1,
            tier_helps: false,
            while_new: false,
            resets_at_ms: None,
        }))))
        .await;
    world.carrying.look_again(None);
    assert_eq!(all_the_same(&world, &mut [&mut zoe]).await, "one two");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_011_service_absent_refusing_or_malformed() {
    for fault in [
        Fault::Offline,
        Fault::Malformed,
        Fault::SignedOut,
        Fault::AnswerLost,
        Fault::Refused(Refusal::NotFound { message: message() }),
        Fault::Refused(Refusal::Forbidden { message: message() }),
        Fault::Refused(Refusal::TemporarilyUnavailable { message: message() }),
    ] {
        for at in 0..4 {
            let world = World::new(Mode::Private, "one");
            for _ in 0..at {
                world.live.fail_next(Fault::Passes);
            }
            world.live.fail_next(fault.clone());
            world.carrying.follow(world.shared.clone(), 0);
            clock::sleep(Duration::from_millis(5)).await;
            assert_eq!(world.text().await, "one");
            world.live.clear_faults();
            world.carrying.look_again(None);
            world.in_step().await;
            let mut zoe = Outsider::invited(&world, "zoe", 1).await;
            still_works(&world, &mut zoe).await;
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_011_service_slow() {
    let world = World::shared(Mode::Private, "one").await;
    let gate = Arc::new(Semaphore::new(0));
    world.live.fail_next(Fault::Slow(gate.clone()));
    world.live.cut(&world.room);
    clock::sleep(Duration::from_secs(20)).await;
    let mut ana = world.window().await;
    ana.adds(&world, " two").await;
    assert_eq!(world.text().await, "one two");
    gate.add_permits(1);
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    assert_eq!(all_the_same(&world, &mut [&mut zoe]).await, "one two");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_sign_in_ended() {
    let world = World::shared(Mode::Private, "one").await;
    world.live.end(&world.room, EndReason::SignedOut);
    world.in_step().await;
    for _ in 0..3 {
        world.live.fail_next(Fault::SignedOut);
    }
    world.live.end(&world.room, EndReason::SignedOut);
    world.becomes(Carried::SignedOut).await;
    world.live.clear_faults();
    world.carrying.look_again(None);
    world.in_step().await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_owner_may_only_look() {
    let world = World::shared(Mode::Private, "one").await;
    world.live.stop(PAGE);
    world.live.cut(&world.room);
    world.in_step().await;
    let before = world.live.head(&world.room);
    world.window().await.adds(&world, " two").await;
    world.becomes(Carried::Resting(Rest::NotAllowed)).await;
    assert_eq!(world.live.head(&world.room), before);
    assert_eq!(world.text().await, "one two");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_owner_may_write_again() {
    let world = World::shared(Mode::Private, "one").await;
    let refusal = LiveRefusal::Forbidden { message: message() };
    world.live.refuse_next_change(refusal);
    world.window().await.adds(&world, " two").await;
    world.becomes(Carried::Resting(Rest::NotAllowed)).await;
    world.carrying.look_again(None);
    world.in_step().await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    assert_eq!(all_the_same(&world, &mut [&mut zoe]).await, "one two");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_refused_again_and_again() {
    let world = World::shared(Mode::Private, "one").await;
    for _ in 0..50 {
        world
            .live
            .refuse_next_change(LiveRefusal::RequestReused { message: message() });
    }
    world.window().await.adds(&world, " two").await;
    clock::sleep(Duration::from_secs(300)).await;
    assert_eq!(world.status(), Carried::Resting(Rest::Refused));
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_a_long_outage_is_asked_less_often() {
    let world = World::shared(Mode::Private, "one").await;
    let refusal = LiveRefusal::TemporarilyUnavailable { message: message() };
    for _ in 0..8 {
        world.live.refuse_next_change(refusal.clone());
    }
    let started = clock::now();
    world.window().await.adds(&world, " two").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    all_the_same(&world, &mut [&mut zoe]).await;
    let waited = (clock::now() - started).as_secs();
    assert!(waited > 60, "{waited}");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_008_asked_to_look_while_it_joins() {
    let world = World::new(Mode::Private, "one");
    let gate = Arc::new(Semaphore::new(0));
    world.live.fail_next(Fault::Slow(gate.clone()));
    world
        .live
        .refuse_next_join(LiveRefusal::Forbidden { message: message() });
    world.carrying.follow(world.shared.clone(), 0);
    clock::sleep(Duration::from_millis(1)).await;
    world.carrying.look_again(None);
    clock::sleep(Duration::from_millis(1)).await;
    gate.add_permits(1);
    let started = clock::now();
    world.in_step().await;
    assert!((clock::now() - started).as_secs() < 10);
}

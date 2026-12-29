use crate::outsider::{all_the_same, Outsider};
use crate::world::{World, PAGE};
use nessa_cloud_contract::Mode;
use nessa_shared_docs::application::{Carried, LiveService, SettleProblem};
use nessa_shared_docs::domain::Rest;
use nessa_shared_docs::stand_ins::Fault;

fn other(mode: Mode) -> Mode {
    match mode {
        Mode::Private => Mode::Public,
        Mode::Public => Mode::Private,
    }
}

async fn typed_while_away(mode: Mode) -> (World, Outsider) {
    let mut world = World::shared(mode, "a plan").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    zoe.adds(" zoe").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    world.stop().await;
    zoe.adds(" unread").await;
    zoe.hears().await;
    world.window().await.adds(&world, " ana").await;
    (world, zoe)
}

async fn has_everything(world: &World, zoe: &mut Outsider) {
    zoe.stays().await;
    let text = all_the_same(world, &mut [zoe]).await;
    for word in ["a plan", "zoe", "unread", "ana"] {
        assert!(text.contains(word), "{text}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_both_ways() {
    for mode in [Mode::Public, Mode::Private] {
        let (mut world, mut zoe) = typed_while_away(mode).await;
        world.switch(other(mode));
        assert_eq!(world.settle().await, Ok(()));
        has_everything(&world, &mut zoe).await;
        assert_eq!(zoe.page().await.mode, other(mode));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_stopped_at_every_step() {
    for mode in [Mode::Public, Mode::Private] {
        for fault in [Fault::Offline, Fault::AnswerLost] {
            for at in 0..10 {
                let (mut world, mut zoe) = typed_while_away(mode).await;
                world.switch(other(mode));
                for _ in 0..at {
                    world.live.fail_next(Fault::Passes);
                }
                world.live.fail_next(fault.clone());
                let first = world.settle().await;
                assert!(matches!(first, Ok(()) | Err(SettleProblem::Later)));
                world.stop().await;
                world.live.clear_faults();
                assert_eq!(world.settle().await, Ok(()), "step {at}");
                has_everything(&world, &mut zoe).await;
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_switched_twice() {
    for mode in [Mode::Public, Mode::Private] {
        for settled_between in [false, true] {
            let (mut world, mut zoe) = typed_while_away(mode).await;
            world.switch(other(mode));
            if settled_between {
                assert_eq!(world.settle().await, Ok(()));
            }
            world.switch(mode);
            assert_eq!(world.settle().await, Ok(()));
            has_everything(&world, &mut zoe).await;
            assert_eq!(zoe.page().await.mode, mode);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_service_says_public_when_the_owner_did_not() {
    let world = World::shared(Mode::Private, "a plan").await;
    let room = world.live.change_mode(PAGE, Mode::Public);
    world.becomes(Carried::Resting(Rest::NotAllowed)).await;
    world.window().await.adds(&world, " more").await;
    world.carrying.look_again(None);
    world.becomes(Carried::Resting(Rest::NotAllowed)).await;
    assert_eq!(world.live.head(&room), 0);
    assert!(world.live.stored_in(&room).is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_old_room_is_gone() {
    let (mut world, _zoe) = typed_while_away(Mode::Public).await;
    let old = world.room.clone();
    world.switch(Mode::Private);
    world.live.forget_room(&old);
    assert_eq!(world.settle().await, Ok(()));
    let page = world.live.page(PAGE).await.unwrap();
    assert_eq!(page.waits_for_content, Some(false));
    let mut late = Outsider::invited(&world, "late", 3).await;
    let text = all_the_same(&world, &mut [&mut late]).await;
    assert!(text.contains("a plan") && text.contains("ana"), "{text}");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_asked_twice_at_once() {
    let (mut world, mut zoe) = typed_while_away(Mode::Public).await;
    world.switch(Mode::Private);
    let (first, second) = tokio::join!(world.settle(), world.settle());
    assert_eq!((first, second), (Ok(()), Ok(())));
    has_everything(&world, &mut zoe).await;
}

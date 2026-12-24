use crate::outsider::{all_the_same, Outsider};
use crate::world::{World, PAGE};
use nessa_cloud_contract::{KeyRef, Mode};
use nessa_shared_docs::application::{Carried, KeyProblem, LiveService, SettleProblem};
use nessa_shared_docs::domain::{key_for_link, key_for_room, Rest};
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

fn nothing_in_the_clear(world: &World) {
    for bytes in world.live.stored_in(&world.room) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("plan") && !text.contains("unread"));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_both_ways() {
    for mode in [Mode::Public, Mode::Private] {
        let (mut world, mut zoe) = typed_while_away(mode).await;
        world.switch(other(mode));
        assert_eq!(world.settle().await, Ok(()));
        has_everything(&world, &mut zoe).await;
        if world.shared.lock.mode() == Mode::Private {
            nothing_in_the_clear(&world);
        }
        let page = zoe.page().await;
        let wanted = (page.mode == Mode::Private).then(|| key_for_room(&page.room));
        assert_eq!(page.key.map(|key| key.key), wanted);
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
                if world.shared.lock.mode() == Mode::Private {
                    nothing_in_the_clear(&world);
                }
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_switched_twice() {
    for mode in [Mode::Public, Mode::Private] {
        for settled_between in [false, true] {
            let (mut world, mut zoe) = typed_while_away(mode).await;
            let first = zoe.page().await.key;
            world.switch(other(mode));
            if settled_between {
                assert_eq!(world.settle().await, Ok(()));
            }
            world.switch(mode);
            assert_eq!(world.settle().await, Ok(()));
            has_everything(&world, &mut zoe).await;
            let last = zoe.page().await.key;
            assert_eq!(first == last, mode == Mode::Public);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_key_can_not_be_made_yet() {
    let (mut world, mut zoe) = typed_while_away(Mode::Public).await;
    world.switch(Mode::Private);
    world.keys.fail_next(KeyProblem::Later);
    assert_eq!(world.settle().await, Err(SettleProblem::Later));
    nothing_in_the_clear(&world);
    assert_eq!(world.settle().await, Ok(()));
    has_everything(&world, &mut zoe).await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_009_key_got_a_new_version() {
    let world = World::shared(Mode::Private, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    zoe.adds(" two").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    world.keys.renew(&key_for_room(&world.room));
    world.carrying.keys_replaced();
    world.in_step().await;
    zoe.stays().await;
    zoe.adds(" three").await;
    let text = all_the_same(&world, &mut [&mut zoe]).await;
    assert_eq!(text, "one two three");
    assert_eq!(zoe.page().await.key.unwrap().version, 2);
    let mut late = Outsider::invited(&world, "late", 3).await;
    assert_eq!(all_the_same(&world, &mut [&mut late]).await, text);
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

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_021_a_document_goes_on_behind_a_link_and_back() {
    for mode in [Mode::Public, Mode::Private] {
        let (mut world, mut zoe) = typed_while_away(mode).await;
        let key = world.open_by_link().await;
        assert_eq!(world.settle().await, Ok(()));
        has_everything(&world, &mut zoe).await;
        nothing_in_the_clear(&world);
        world.keys.renew(&key.key);
        world.carrying.keys_replaced();
        zoe.adds(" later").await;
        all_the_same(&world, &mut [&mut zoe]).await;
        assert_eq!(zoe.page().await.key, Some(key));
        world.switch(mode);
        assert_eq!(world.settle().await, Ok(()));
        has_everything(&world, &mut zoe).await;
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_021_nothing_goes_behind_a_link_the_person_did_not_choose() {
    let (mut world, _zoe) = typed_while_away(Mode::Private).await;
    let private = world.shared.clone();
    world.open_by_link().await;
    world.shared = private;
    let not_allowed = Err(SettleProblem::Stopped(Rest::NotAllowed));
    assert_eq!(world.settle().await, not_allowed);
    assert!(world.live.stored_in(&world.room).is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_021_a_link_is_never_locked_with_another_key() {
    let (mut world, _zoe) = typed_while_away(Mode::Private).await;
    world.open_by_link().await;
    let other = KeyRef {
        key: key_for_link("page_other", 7),
        version: 1,
    };
    world.room = world.live.open_by_link(PAGE, other);
    let not_allowed = Err(SettleProblem::Stopped(Rest::NotAllowed));
    assert_eq!(world.settle().await, not_allowed);
    world.room = world.live.change_mode(PAGE, Mode::Private);
    assert_eq!(world.settle().await, not_allowed);
    assert!(world.live.stored_in(&world.room).is_empty());
}

use crate::local_cloud::support::caller;
use crate::outsider::{all_the_same, Outsider};
use crate::world::{World, PAGE};
use nessa_account_key::application::{KeyReaders, StillReads};
use nessa_cloud_contract::Mode;
use nessa_shared_docs::application::{
    Carried, Follower, KeyKeeper, KeyProblem, SharedNow, SharedPages,
};
use nessa_shared_docs::domain::{key_for_room, PageLock};
use nessa_shared_docs::infrastructure::PageKeyReaders;
use nessa_shared_docs::stand_ins::{Fault, StandInPages, StandInPeople};
use nessa_timer::clock;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

struct Gateway {
    world: World,
    pages: Arc<StandInPages>,
    people: Arc<StandInPeople>,
    follower: Arc<Follower>,
    keeper: Arc<KeyKeeper>,
    readers: PageKeyReaders,
}

fn gateway(mode: Mode) -> Gateway {
    let world = World::new(mode, "one");
    let pages = Arc::new(StandInPages::default());
    let people = Arc::new(StandInPeople::default());
    let keeper = Arc::new(KeyKeeper::new(
        Arc::new(world.live.clone()),
        Arc::new(world.keys.clone()),
        people.clone(),
    ));
    let shared: Arc<dyn SharedPages> = pages.clone();
    let follower = Arc::new(Follower::new(
        shared.clone(),
        world.carrying.clone(),
        keeper.clone(),
    ));
    let running = follower.clone();
    tokio::spawn(async move { running.run().await });
    Gateway {
        world,
        pages,
        people,
        follower,
        readers: PageKeyReaders::new(shared, keeper.clone()),
        keeper,
    }
}

impl Gateway {
    fn holders(&self) -> Vec<String> {
        self.world.keys.held_by(&key_for_room(&self.world.room))
    }
}

async fn seconds(some: u64) {
    clock::sleep(Duration::from_secs(some)).await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_joined_gets_the_key_by_itself() {
    let gateway = gateway(Mode::Private);
    gateway.people.set(Some(&[]), 1);
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(1).await;
    gateway.world.in_step().await;
    assert!(gateway.holders().is_empty());
    seconds(20).await;
    gateway.people.set(Some(&["zoe"]), 0);
    seconds(20).await;
    assert_eq!(gateway.holders(), ["zoe"]);

    gateway.people.set(Some(&[]), 0);
    gateway.follower.people_changed();
    seconds(1).await;
    assert!(gateway.holders().is_empty());

    gateway.people.set(None, 0);
    gateway.follower.people_changed();
    seconds(1).await;
    gateway.people.set(Some(&["max"]), 0);
    seconds(20).await;
    assert_eq!(gateway.holders(), ["max"]);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_carrying_follows_the_record() {
    let mut gateway = gateway(Mode::Public);
    gateway.people.set(Some(&["zoe"]), 0);
    seconds(3).await;
    assert!(gateway.world.carrying.status(PAGE).is_none());
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(1).await;
    gateway.world.in_step().await;
    let mut zoe = Outsider::invited(&gateway.world, "zoe", 1).await;
    zoe.adds(" two").await;
    all_the_same(&gateway.world, &mut [&mut zoe]).await;

    gateway.world.switch(Mode::Private);
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(1).await;
    gateway.world.in_step().await;
    seconds(10).await;
    assert_eq!(gateway.holders(), ["zoe"]);
    zoe.adds(" three").await;
    zoe.stays().await;
    let text = all_the_same(&gateway.world, &mut [&mut zoe]).await;
    assert!(text.starts_with("one two"), "{text}");

    gateway.pages.set(None);
    seconds(10).await;
    assert_eq!(gateway.world.status(), Carried::InStep);
    gateway.pages.set(Some(vec![]));
    seconds(1).await;
    assert!(gateway.world.carrying.status(PAGE).is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_who_still_reads_a_key() {
    let gateway = gateway(Mode::Private);
    let key = key_for_room(&gateway.world.room);
    let readers = &gateway.readers;
    assert!(readers.still_reads(&key, "zoe").await.is_err());
    gateway.people.set(Some(&["zoe"]), 0);
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(1).await;
    assert_eq!(readers.still_reads(&key, "zoe").await, Ok(StillReads::Yes));
    assert_eq!(readers.still_reads(&key, "max").await, Ok(StillReads::No));
    assert_eq!(
        readers.still_reads("key_other", "zoe").await,
        Ok(StillReads::NotKnownHere)
    );
    let mut deleted = gateway.world.shared.clone();
    deleted.page = "page_deleted".into();
    let records = vec![deleted.into(), gateway.world.shared.clone().into()];
    gateway.pages.set(Some(records));
    assert_eq!(readers.still_reads(&key, "max").await, Ok(StillReads::No));
    gateway.world.live.fail_next(Fault::Offline);
    assert!(readers.still_reads(&key, "zoe").await.is_err());
    gateway.people.set(None, 0);
    assert!(readers.still_reads(&key, "zoe").await.is_err());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_record_is_private_before_the_page() {
    let mut gateway = gateway(Mode::Public);
    gateway.people.set(Some(&["zoe"]), 0);
    let mut early = gateway.world.shared.clone();
    early.lock = PageLock::RoomKey;
    gateway.pages.set(Some(vec![early.into()]));
    seconds(120).await;
    gateway.world.switch(Mode::Private);
    gateway.world.settle().await.unwrap();
    seconds(400).await;
    assert_eq!(gateway.holders(), ["zoe"]);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_switched_there_and_back_between_two_looks() {
    let mut gateway = gateway(Mode::Private);
    gateway.people.set(Some(&["zoe"]), 0);
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(10).await;
    assert_eq!(gateway.holders(), ["zoe"]);
    gateway.world.switch(Mode::Public);
    gateway.world.switch(Mode::Private);
    gateway.world.settle().await.unwrap();
    seconds(5).await;
    assert_eq!(gateway.holders(), ["zoe"]);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_a_failed_step_is_told_and_holds_nobody_back() {
    let gateway = gateway(Mode::Private);
    gateway
        .world
        .keys
        .fail_for("max", KeyProblem::PersonChanged);
    gateway.people.set(Some(&["max"]), 1);
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(200).await;
    let problems = gateway.keeper.problems();
    let failed = problems.borrow().get(PAGE).cloned().unwrap_or_default();
    assert_eq!(
        failed.into_iter().collect::<Vec<_>>(),
        [("max".to_owned(), KeyProblem::PersonChanged)]
    );
    gateway.people.set(Some(&["max", "zoe"]), 1);
    seconds(6).await;
    assert_eq!(gateway.holders(), ["zoe"]);
    gateway.world.keys.trust("max");
    gateway.follower.people_changed();
    seconds(1).await;
    assert_eq!(gateway.holders(), ["max", "zoe"]);
    assert!(problems.borrow().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_an_old_record_never_undoes_a_switch() {
    let mut gateway = gateway(Mode::Public);
    let old = gateway.world.shared.clone();
    gateway.pages.set(Some(vec![old.clone().into()]));
    seconds(1).await;
    gateway.world.in_step().await;
    let as_of = gateway.world.carrying.settles();
    gateway.world.switch(Mode::Private);
    gateway.world.settle().await.unwrap();
    gateway.world.carrying.follow(old, as_of);
    let nobody = HashSet::new();
    let left = gateway.world.carrying.leave_others(&nobody, as_of);
    assert!(left.is_empty());
    seconds(5).await;
    gateway.world.in_step().await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_a_failed_removal_is_tried_again() {
    let gateway = gateway(Mode::Private);
    gateway.people.set(Some(&["zoe"]), 0);
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(10).await;
    assert_eq!(gateway.holders(), ["zoe"]);
    gateway.people.set(Some(&[]), 0);
    let turn = gateway.keeper.turn(PAGE).await;
    gateway.world.live.fail_next(Fault::Offline);
    let taken = gateway.keeper.take_back(&turn, caller(), "zoe").await;
    assert_eq!(taken, Err(KeyProblem::Later));
    assert!(gateway.keeper.problems().borrow()[PAGE].contains_key("zoe"));
    drop(turn);
    seconds(10).await;
    assert!(gateway.holders().is_empty());
    assert!(gateway.keeper.problems().borrow().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_a_page_with_no_record_is_left() {
    let gateway = gateway(Mode::Private);
    gateway.pages.set(Some(vec![]));
    seconds(1).await;
    gateway.world.settle().await.unwrap();
    gateway.pages.set(Some(vec![]));
    seconds(1).await;
    assert!(gateway.world.carrying.status(PAGE).is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_a_public_page_has_no_key_problems() {
    let mut gateway = gateway(Mode::Private);
    gateway.world.keys.fail_for("max", KeyProblem::Refused);
    gateway.people.set(Some(&["max"]), 0);
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(10).await;
    assert!(!gateway.keeper.problems().borrow().is_empty());
    gateway.world.switch(Mode::Public);
    gateway
        .pages
        .set(Some(vec![gateway.world.shared.clone().into()]));
    seconds(10).await;
    assert!(gateway.keeper.problems().borrow().is_empty());
    let turn = gateway.keeper.turn(PAGE).await;
    gateway.world.live.fail_next(Fault::Offline);
    let taken = gateway.keeper.take_back(&turn, caller(), "max").await;
    assert_eq!(taken, Err(KeyProblem::Later));
    seconds(10).await;
    assert!(gateway.keeper.problems().borrow().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_a_page_whose_document_is_gone_keeps_its_key_followed() {
    let gateway = gateway(Mode::Private);
    let key = key_for_room(&gateway.world.room);
    let shared = vec![gateway.world.shared.clone().into()];
    gateway.people.set(Some(&["zoe"]), 0);
    gateway.pages.set(Some(shared));
    seconds(10).await;
    assert_eq!(gateway.holders(), ["zoe"]);
    gateway.pages.set_now(Some(SharedNow {
        carried: Vec::new(),
        private_without_content: vec![PAGE.into()],
    }));
    seconds(1).await;
    assert!(gateway.world.carrying.status(PAGE).is_none());
    let reads = gateway.readers.still_reads(&key, "zoe").await;
    assert_eq!(reads, Ok(StillReads::Yes));
    gateway.people.set(Some(&[]), 0);
    gateway.follower.people_changed();
    seconds(1).await;
    assert!(gateway.holders().is_empty());
}

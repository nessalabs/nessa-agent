use crate::outsider::{all_the_same, Outsider};
use crate::world::{World, PAGE};
use nessa_cloud_contract::Mode;
use nessa_shared_docs::application::{Carried, Follower};
use nessa_shared_docs::stand_ins::StandInPages;
use nessa_timer::clock;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

struct Gateway {
    world: World,
    pages: Arc<StandInPages>,
}

fn gateway(mode: Mode) -> Gateway {
    let world = World::new(mode, "one");
    let pages = Arc::new(StandInPages::default());
    let follower = Follower::new(pages.clone(), world.carrying.clone());
    tokio::spawn(async move { follower.run().await });
    Gateway { world, pages }
}

async fn seconds(some: u64) {
    clock::sleep(Duration::from_secs(some)).await;
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_010_carrying_follows_the_record() {
    let mut gateway = gateway(Mode::Public);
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
    zoe.stays().await;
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
async fn spec_shareddoc_010_a_page_with_no_record_is_left() {
    let gateway = gateway(Mode::Private);
    gateway.pages.set(Some(vec![]));
    seconds(1).await;
    gateway.world.settle().await.unwrap();
    gateway.pages.set(Some(vec![]));
    seconds(1).await;
    assert!(gateway.world.carrying.status(PAGE).is_none());
}

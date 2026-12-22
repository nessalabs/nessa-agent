use crate::outsider::{all_the_same, Outsider};
use crate::world::{World, PAGE};
use nessa_account_key::application::KeyReaders;
use nessa_cloud_contract::Mode;
use nessa_shared_docs::application::{Carried, Follower, KeyKeeper, SharedPages};
use nessa_shared_docs::domain::key_for_room;
use nessa_shared_docs::infrastructure::PageKeyReaders;
use nessa_shared_docs::stand_ins::{Fault, StandInPages, StandInPeople};
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;

struct Gateway {
    world: World,
    pages: Arc<StandInPages>,
    people: Arc<StandInPeople>,
    follower: Arc<Follower>,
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
        readers: PageKeyReaders::new(shared, keeper),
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
    gateway.pages.set(Some(vec![gateway.world.shared.clone()]));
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
    gateway.pages.set(Some(vec![gateway.world.shared.clone()]));
    seconds(1).await;
    gateway.world.in_step().await;
    let mut zoe = Outsider::invited(&gateway.world, "zoe", 1).await;
    zoe.adds(" two").await;
    all_the_same(&gateway.world, &mut [&mut zoe]).await;

    gateway.world.switch(Mode::Private);
    gateway.pages.set(Some(vec![gateway.world.shared.clone()]));
    seconds(1).await;
    gateway.world.in_step().await;
    seconds(10).await;
    assert_eq!(gateway.holders(), ["zoe"]);
    zoe.adds(" three").await;
    zoe.stays(&gateway.world).await;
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
    gateway.pages.set(Some(vec![gateway.world.shared.clone()]));
    seconds(1).await;
    assert_eq!(readers.still_reads(&key, "zoe").await, Ok(true));
    assert_eq!(readers.still_reads(&key, "max").await, Ok(false));
    assert_eq!(readers.still_reads("key_other", "zoe").await, Ok(false));
    gateway.world.live.fail_next(Fault::Offline);
    assert!(readers.still_reads(&key, "zoe").await.is_err());
    gateway.people.set(None, 0);
    assert!(readers.still_reads(&key, "zoe").await.is_err());
}

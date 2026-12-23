use super::world::{box_id, signed_in, World, WHO};
use crate::workspaces::domain::{Cloud, CloudBoxState, Failure};
use std::{sync::atomic::Ordering, time::Duration};
use workspace_sdk::{
    domain::machines::MachineKey,
    ports::IRetiredKeys,
    testing::{IContractCloud, Step, Trouble},
};

#[tokio::test]
async fn spec_boxmachine_004_a_late_machine_of_a_removed_box_is_swept() {
    let world = World::new();
    let id = box_id(1);
    world.trouble_times(3, Step::Create, Trouble::Late);
    world.create(&id).await.unwrap_err();
    assert!(world.boxes.delete(&id, WHO).await.unwrap());
    world.clouds.boat.inner.act_late().await;
    assert!(!world.billed().is_empty());
    assert!(world.boxes.sweep().await);
    assert!(world.billed().is_empty());
    let asked = world.event("sweep_requested");
    assert_eq!(asked.initiator, "nessa");
    assert_eq!(asked.key.as_deref(), Some(&*format!("box-{id}-1")));
    assert_eq!(world.event("swept").key, asked.key);
}

#[tokio::test]
async fn spec_boxmachine_004_other_machines_are_never_touched() {
    let (world, _) = World::made().await;
    let theirs = world.clouds.boat.inner.plant(None);
    let keyed = MachineKey::new("somebody-elses").unwrap();
    let keyed = world.clouds.boat.inner.plant(Some(&keyed));
    assert!(world.boxes.sweep().await);
    assert_eq!(world.billed().len(), 3);
    let listed = world.boxes.list().await.unwrap();
    let mut others: Vec<_> = listed.others.into_iter().map(|other| other.id).collect();
    others.sort();
    let mut expected = vec![theirs, keyed];
    expected.sort();
    assert_eq!(others, expected);
}

#[tokio::test]
async fn spec_boxmachine_014_an_extra_machine_is_told_on_its_box() {
    let (world, id) = World::made().await;
    let key = world.record(&id).key().unwrap();
    let extra = world.clouds.boat.inner.plant(Some(&key));
    assert!(world.boxes.sweep().await);
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.boxes[0].extra_machines, [extra]);
    assert!(listed.others.is_empty());
    assert!(world.boxes.delete(&id, WHO).await.unwrap());
    assert!(world.billed().is_empty());
}

#[tokio::test]
async fn spec_boxmachine_013_a_failed_list_is_never_an_empty_account() {
    let (world, _) = World::made().await;
    let theirs = world.clouds.boat.inner.plant(None);
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.unread, [Cloud::Boat]);
    assert!(world.boxes.sweep().await);
    assert!(world.boxes.list().await.unwrap().unread.is_empty());
    world.trouble(Step::List, Trouble::Offline);
    assert!(!world.boxes.sweep().await);
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.unread, [Cloud::Boat]);
    assert_eq!(listed.others[0].id, theirs);
}

#[tokio::test]
async fn spec_boxmachine_013_a_locked_vault_hides_no_machine() {
    let (world, _) = World::made().await;
    let theirs = world.clouds.boat.inner.plant(None);
    assert!(world.boxes.sweep().await);
    *world.vault.0.lock().unwrap() = Err(Failure::Locked);
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.unread, [Cloud::Boat]);
    assert_eq!(listed.others[0].id, theirs);
}

#[tokio::test]
async fn spec_boxmachine_013_the_list_of_another_account_is_not_shown() {
    let (world, _) = World::made().await;
    world.clouds.boat.inner.plant(None);
    world.boxes.sweep().await;
    world.connect(signed_in("someone-else"));
    let listed = world.boxes.list().await.unwrap();
    assert!(listed.others.is_empty());
    assert_eq!(listed.unread, [Cloud::Boat]);
}

#[tokio::test]
async fn spec_boxmachine_013_the_account_is_listed_again_after_a_removal_and_from_time_to_time() {
    let (world, id) = World::made().await;
    let sweeping = tokio::spawn(world.boxes.clone().sweep_from_time_to_time());
    until(|| !world.boxes_unread()).await;
    let key = world.record(&id).key().unwrap();
    world.boxes.delete(&id, WHO).await.unwrap();
    world.clouds.boat.inner.plant(Some(&key));
    until(|| world.billed().is_empty()).await;
    world.clouds.boat.inner.plant(Some(&key));
    until(|| world.billed().is_empty()).await;
    sweeping.abort();
}

#[tokio::test]
async fn spec_boxmachine_006_a_sweep_that_fails_is_recorded() {
    let world = World::new();
    let key = MachineKey::new("box-old-1").unwrap();
    world.clouds.retired.retire(&key).await.unwrap();
    world.clouds.boat.inner.plant(Some(&key));
    world.trouble(Step::Delete, Trouble::Offline);
    assert!(!world.boxes.sweep().await);
    assert!(world.event("sweep_failed").failure.is_some());
    assert!(world.boxes.sweep().await);
    assert!(world.billed().is_empty());
}

#[tokio::test]
async fn spec_boxmachine_006_a_sweep_says_deleted_only_once_it_is() {
    let world = World::new();
    let key = MachineKey::new("box-old-1").unwrap();
    world.clouds.retired.retire(&key).await.unwrap();
    world.clouds.boat.inner.plant(Some(&key));
    let deletes_later = &world.clouds.boat.deletes_later;
    deletes_later.store(true, Ordering::SeqCst);
    assert!(!world.boxes.sweep().await);
    assert_eq!(world.actions(), ["sweep_requested", "sweep_pending"]);
    deletes_later.store(false, Ordering::SeqCst);
    assert!(world.boxes.sweep().await);
    assert_eq!(world.actions().last(), Some(&"swept"));
}

#[tokio::test]
async fn spec_boxmachine_013_a_look_in_between_keeps_the_one_after_a_removal() {
    let (mut world, id) = World::made().await;
    world.restart_with(Duration::from_secs(600));
    let sweeping = tokio::spawn(world.boxes.clone().sweep_from_time_to_time());
    let saurav = signed_in("saurav");
    let read = || async { world.boxes.list().await.unwrap().unread.is_empty() };
    while !read().await {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let key = world.record(&id).key().unwrap();
    world.boxes.delete(&id, WHO).await.unwrap();
    tokio::task::yield_now().await;
    world.connect(signed_in("someone-else"));
    while !read().await {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    world.connect(saurav);
    world.clouds.boat.inner.plant(Some(&key));
    until(|| world.billed().is_empty()).await;
    sweeping.abort();
}

#[tokio::test]
async fn a_box_being_removed_stays_listed_until_the_sweep_ends_it() {
    let (world, id) = World::made().await;
    world.trouble(Step::Delete, Trouble::Offline);
    world.boxes.delete(&id, WHO).await.unwrap_err();
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.boxes[0].state, CloudBoxState::Removing);
    assert!(world.boxes.sweep().await);
    assert!(world.boxes.list().await.unwrap().boxes.is_empty());
}

impl World {
    fn boxes_unread(&self) -> bool {
        self.clouds.boat.inner.asked() < 8
    }
}

async fn until(holds: impl Fn() -> bool) {
    for _ in 0..500 {
        if holds() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("it never came true");
}

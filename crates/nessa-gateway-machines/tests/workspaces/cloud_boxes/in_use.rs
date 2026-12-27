use super::world::{signed_in, World, WHO};
use crate::workspaces::domain::{CloudBoxError, CloudBoxId};
use std::sync::{atomic::Ordering, Arc};
use workspace_sdk::{
    domain::machines::StopReason,
    ports::{IConnection, IMachineCloud},
};

fn wakes(world: &World) -> usize {
    let actions = world.actions();
    actions.iter().filter(|one| **one == "woken").count()
}

async fn reached(world: &World, id: &CloudBoxId) -> Arc<dyn IConnection> {
    world.boxes.reach(id, WHO).await.unwrap().connection
}

#[tokio::test]
async fn spec_boxmachine_016_a_box_in_use_is_not_woken_again() {
    let (world, id) = World::made().await;
    let first = reached(&world, &id).await;
    let again = reached(&world, &id).await;
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(wakes(&world), 1);
    drop((first, again));
    reached(&world, &id).await;
    assert_eq!(wakes(&world), 2);
}

#[tokio::test]
async fn spec_boxmachine_016_a_lost_connection_is_not_handed_out_again() {
    let (world, id) = World::made().await;
    let first = reached(&world, &id).await;
    world.boxes.lost(&id, &first);
    let second = reached(&world, &id).await;
    assert_eq!(wakes(&world), 2);
    world.boxes.lost(&id, &first);
    let third = reached(&world, &id).await;
    assert!(Arc::ptr_eq(&second, &third));
    assert_eq!(wakes(&world), 2);
}

#[tokio::test]
async fn spec_boxmachine_016_a_box_that_was_put_to_sleep_is_woken() {
    let (world, id) = World::made().await;
    let _in_use = reached(&world, &id).await;
    world.boxes.sleep(&id, WHO).await.unwrap();
    reached(&world, &id).await;
    assert_eq!(wakes(&world), 2);
}

#[tokio::test]
async fn spec_boxmachine_016_a_box_that_refused_to_sleep_is_asked_again() {
    let (world, id) = World::made().await;
    let _in_use = reached(&world, &id).await;
    world.helper.busy.store(true, Ordering::SeqCst);
    world.boxes.sleep(&id, WHO).await.unwrap_err();
    reached(&world, &id).await;
    assert_eq!(wakes(&world), 2);
}

#[tokio::test]
async fn spec_boxmachine_016_a_box_in_use_is_not_reached_on_another_account_or_once_removed() {
    let (world, id) = World::made().await;
    let _in_use = reached(&world, &id).await;
    world.connect(signed_in("someone-else"));
    let refused = world.boxes.reach(&id, WHO).await.map(drop);
    assert_eq!(refused, Err(CloudBoxError::OnAnotherAccount));
    world.connect(signed_in("saurav"));
    assert!(!world.boxes.reach(&id, WHO).await.unwrap().was_in_use);
    world.boxes.delete(&id, WHO).await.unwrap();
    assert!(world.boxes.reach(&id, WHO).await.is_err());
    assert_eq!(wakes(&world), 2);
}

#[tokio::test]
async fn spec_boxmachine_016_a_wake_from_the_app_leaves_the_connection_in_use() {
    let (world, id) = World::made().await;
    let first = reached(&world, &id).await;
    world.boxes.wake(&id, WHO).await.unwrap();
    let again = world.boxes.reach(&id, WHO).await.unwrap();
    assert!(again.was_in_use);
    assert!(Arc::ptr_eq(&first, &again.connection));
}

#[tokio::test]
async fn spec_boxmachine_016_a_box_found_at_rest_is_woken() {
    let (world, id) = World::made().await;
    let _in_use = reached(&world, &id).await;
    world.past_the_deadline(&id);
    let own = world.own(&id);
    let boat = &world.clouds.boat.inner;
    boat.stop(&own, StopReason::Idle).await.unwrap();
    assert!(world.boxes.sweep().await);
    assert_eq!(world.actions().last(), Some(&"found_at_rest"));
    world.boxes.wake(&id, WHO).await.unwrap();
    assert!(!world.boxes.reach(&id, WHO).await.unwrap().was_in_use);
}

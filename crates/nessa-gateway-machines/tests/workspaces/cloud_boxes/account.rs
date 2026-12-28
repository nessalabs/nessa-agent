use super::world::{signed_in, with_key, World, WHO};
use crate::workspaces::domain::{CloudBoxError, CloudBoxState, Failure};
use workspace_sdk::testing::IContractCloud;

#[tokio::test]
async fn spec_boxmachine_005_nothing_is_asked_on_another_account() {
    let (world, id) = World::made().await;
    world.connect(signed_in("someone-else"));
    let asked = world.clouds.boat.inner.asked();
    for error in [
        world.boxes.wake(&id, WHO).await.unwrap_err(),
        world.boxes.sleep(&id, WHO).await.unwrap_err(),
        world.boxes.delete(&id, WHO).await.unwrap_err(),
    ] {
        assert_eq!(error, CloudBoxError::OnAnotherAccount);
    }
    let refused = world.event("remove_refused");
    assert_eq!(refused.failure, Some("on_another_account"));
    assert_eq!(refused.initiator, WHO);
    assert_eq!(world.clouds.boat.inner.asked(), asked);
    let listed = world.boxes.list().await.unwrap();
    assert!(listed.boxes[0].on_another_account);
    assert_eq!(listed.boxes[0].state, CloudBoxState::Running);
}

#[tokio::test]
async fn spec_boxmachine_005_disconnected_is_not_gone() {
    let (world, id) = World::made().await;
    *world.vault.0.lock().unwrap() = Err(Failure::NotConfigured);
    assert_eq!(
        world.boxes.delete(&id, WHO).await.unwrap_err(),
        CloudBoxError::AccountDisconnected
    );
    assert!(world.boxes.list().await.unwrap().boxes[0].on_another_account);
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn spec_boxmachine_005_a_new_key_of_the_same_account_is_recognised() {
    let (world, id) = World::made().await;
    world.connect(with_key("rotated"));
    assert!(world.boxes.list().await.unwrap().boxes[0].on_another_account);
    world.boxes.sweep().await;
    assert!(!world.boxes.list().await.unwrap().boxes[0].on_another_account);
    let record = world.record(&id);
    assert_eq!(record.account, with_key("rotated").account_name());
    world.boxes.wake(&id, WHO).await.unwrap();
}

#[tokio::test]
async fn spec_boxmachine_005_a_box_not_found_by_a_new_key_is_never_gone() {
    let (world, id) = World::made().await;
    let own = world.record(&id).life.machine().unwrap().id.clone();
    let mut elsewhere = World::new();
    elsewhere.store = world.store.clone();
    elsewhere.connect(with_key("other"));
    elsewhere.restart();
    assert_eq!(
        elsewhere.boxes.delete(&id, WHO).await.unwrap_err(),
        CloudBoxError::OnAnotherAccount
    );
    assert!(elsewhere.boxes.sweep().await);
    assert_eq!(world.record(&id).life.machine().unwrap().id, own);
}

#[tokio::test]
async fn spec_boxmachine_005_an_entry_is_taken_off_without_giving_up_the_key() {
    let (world, id) = World::made().await;
    assert_eq!(
        world
            .boxes
            .take_off_the_list(&id, "ask-1", WHO)
            .await
            .unwrap_err(),
        CloudBoxError::OnThisAccount
    );
    world.connect(signed_in("someone-else"));
    world
        .boxes
        .take_off_the_list(&id, "ask-1", WHO)
        .await
        .unwrap();
    world
        .boxes
        .take_off_the_list(&id, "ask-1", WHO)
        .await
        .unwrap();
    assert!(world.boxes.list().await.unwrap().boxes.is_empty());
    assert_eq!(
        world.event("taken_off_the_list").cause,
        "not_checked; request=\"ask-1\""
    );
    world.connect(signed_in("saurav"));
    assert!(world.boxes.sweep().await);
    assert_eq!(world.billed().len(), 1);
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.others[0].id, world.billed()[0].0);
}

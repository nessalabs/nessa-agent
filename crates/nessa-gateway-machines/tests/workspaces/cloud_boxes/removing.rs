use super::world::{Home, World, WHO};
use crate::workspaces::domain::{CloudBoxError, CloudBoxState};
use std::sync::Arc;
use workspace_sdk::{
    domain::machines::MachineError,
    testing::{IContractCloud, Step, Trouble},
};

#[tokio::test]
async fn spec_boxmachine_003_removing_is_said_before_the_key_is_given_up() {
    let (world, id) = World::made().await;
    world.clouds.retired.break_down(true);
    let error = world.boxes.delete(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::Machine(MachineError::Records));
    assert_eq!(world.state(&id), CloudBoxState::Removing);
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn spec_boxmachine_003_a_removal_goes_on_after_a_restart() {
    let (mut world, id) = World::made().await;
    world.trouble(Step::Delete, Trouble::Offline);
    world.boxes.delete(&id, WHO).await.unwrap_err();
    assert_eq!(world.state(&id), CloudBoxState::Removing);
    world.restart();
    assert!(world.boxes.sweep().await);
    assert_eq!(world.state(&id), CloudBoxState::Removed);
    assert!(world.billed().is_empty());
}

#[tokio::test]
async fn spec_boxmachine_003_gone_only_when_nothing_has_the_key() {
    let (world, id) = World::made().await;
    assert!(world.boxes.delete(&id, WHO).await.unwrap());
    assert!(world.billed().is_empty());
    assert!(world.boxes.list().await.unwrap().boxes.is_empty());
    let actions = world.actions();
    assert!(actions.ends_with(&["remove_requested", "machine_deleted", "removed"]));
    assert!(world.boxes.delete(&id, WHO).await.unwrap());
    assert_eq!(world.actions(), actions);
}

#[tokio::test]
async fn spec_boxmachine_006_a_removal_is_recorded_before_and_after() {
    let (world, id) = World::made().await;
    let key = world.record(&id).key().unwrap();
    world.boxes.delete(&id, WHO).await.unwrap();
    for action in ["remove_requested", "machine_deleted", "removed"] {
        let event = world.event(action);
        assert_eq!(event.key.as_deref(), Some(key.as_str()), "{action}");
        assert_eq!(event.initiator, WHO, "{action}");
    }
    assert_eq!(world.event("remove_requested").cause, "person_asked");
}

#[tokio::test]
async fn spec_boxmachine_006_nothing_is_given_up_without_a_record() {
    let (world, id) = World::made().await;
    *world.audit.refuses.lock().unwrap() = Some("remove_requested");
    let error = world.boxes.delete(&id, WHO).await.unwrap_err();
    assert!(matches!(error, CloudBoxError::AuditDeliveryFailed { .. }));
    assert_eq!(world.state(&id), CloudBoxState::Running);
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn spec_boxmachine_006_a_removal_that_fails_is_recorded() {
    let (world, id) = World::made().await;
    world.trouble(Step::Delete, Trouble::Refuse);
    world.boxes.delete(&id, WHO).await.unwrap_err();
    assert_eq!(world.event("remove_failed").failure, Some("unauthorized"));
}

#[tokio::test]
async fn spec_boxmachine_003_a_machine_that_lost_its_label_keeps_the_box_listed() {
    let (world, id) = World::made().await;
    let own = world.record(&id).life.machine().unwrap().id.clone();
    world.clouds.boat.inner.start_deleting(&own);
    let unkeyed = world.clouds.boat.inner.plant(None);
    let mut record = world.record(&id);
    let mut machine = record.life.machine().unwrap().clone();
    machine.id.clone_from(&unkeyed);
    record.life = nessa_cloud_box_core::Life::restored(
        record.life.attempt(),
        nessa_cloud_box_core::Phase::Ready(machine),
    )
    .unwrap();
    crate::workspaces::application::CloudBoxStore::save(world.store.as_ref(), &record).unwrap();
    assert!(!world.boxes.delete(&id, WHO).await.unwrap());
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.boxes[0].state, CloudBoxState::Removing);
    assert_eq!(listed.boxes[0].machine.as_deref(), Some(&*unkeyed));
    assert!(world.boxes.list().await.unwrap().boxes[0].may_run);
    world.boxes.sweep().await;
    assert!(world.boxes.list().await.unwrap().boxes[0].lost_its_label);
    assert!(world.billed().iter().any(|(id, _)| *id == unkeyed));
}

#[tokio::test]
async fn spec_boxmachine_008_a_projects_box_is_not_removed() {
    let (world, id) = World::made().await;
    world.boxes.bind_homes(Arc::new(Home(id.clone())));
    let error = world.boxes.delete(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::InUse);
    assert_eq!(world.billed().len(), 1);
    assert!(world.boxes.hold_for_home(&id).await.unwrap().is_some());
}

use super::world::{World, WHO};
use crate::workspaces::domain::{CloudBoxError, CloudBoxState, Power};
use std::sync::atomic::Ordering;
use workspace_sdk::{
    domain::machines::MachineState,
    testing::{IContractCloud, Step, Trouble},
};

#[tokio::test]
async fn a_box_is_asleep_only_once_its_machine_reads_at_rest() {
    let (world, id) = World::made().await;
    let slept = world.boxes.sleep(&id, WHO).await.unwrap();
    assert_eq!(slept.state, CloudBoxState::Sleeping);
    assert_eq!(
        world.states()[2..],
        [
            CloudBoxState::Running,
            CloudBoxState::Stopping,
            CloudBoxState::Sleeping
        ]
    );
    assert!(!slept.may_run);
    let actions = world.actions();
    assert!(actions.ends_with(&["sleep_requested", "stopping", "sleep_completed"]));
}

#[tokio::test]
async fn a_busy_gateway_is_not_drained_and_nothing_is_stopped() {
    let (world, id) = World::made().await;
    world.helper.busy.store(true, Ordering::SeqCst);
    let error = world.boxes.sleep(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::ActiveWorkInFlight);
    assert_eq!(world.state(&id), CloudBoxState::Running);
    assert_eq!(world.clouds.boat.stops.load(Ordering::SeqCst), 0);
    assert_eq!(world.helper.reopened.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_stop_under_way_past_its_deadline_is_settled_by_the_next_wake() {
    let (world, id) = World::made().await;
    let reads = &world.clouds.boat.reads_as;
    reads.lock().unwrap().push_back(MachineState::Running);
    reads.lock().unwrap().push_back(MachineState::Running);
    reads.lock().unwrap().push_back(MachineState::Running);
    reads
        .lock()
        .unwrap()
        .extend(std::iter::repeat_n(MachineState::Stopping, 10_000));
    let error = world.boxes.sleep(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::StopUnsettled);
    assert_eq!(world.state(&id), CloudBoxState::Stopping);
    let error = world.boxes.wake(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::StopUnsettled);
    assert!(!world.actions().contains(&"wake_requested"));
    reads.lock().unwrap().clear();
    world.boxes.wake(&id, WHO).await.unwrap();
    let actions = world.actions();
    let at = |action| actions.iter().position(|a| *a == action).unwrap();
    assert!(at("sleep_completed") < at("wake_requested"));
    assert_eq!(world.state(&id), CloudBoxState::Running);
}

#[tokio::test]
async fn a_stop_that_does_not_take_effect_reopens_the_gateway() {
    let (world, id) = World::made().await;
    world.trouble(Step::Stop, Trouble::Offline);
    let error = world.boxes.sleep(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::StillRunning);
    assert_eq!(world.state(&id), CloudBoxState::Running);
    assert_eq!(world.helper.reopened.load(Ordering::SeqCst), 1);
    assert_eq!(world.actions().last(), Some(&"sleep_not_taken"));
}

#[tokio::test]
async fn a_lost_stop_answer_still_settles_from_the_machine() {
    let (world, id) = World::made().await;
    world.trouble(Step::Stop, Trouble::LoseAnswer);
    let slept = world.boxes.sleep(&id, WHO).await.unwrap();
    assert_eq!(slept.state, CloudBoxState::Sleeping);
}

#[tokio::test]
async fn a_box_the_cloud_already_stopped_is_asleep_without_a_drain() {
    let (world, id) = World::made().await;
    world.boxes.sleep(&id, WHO).await.unwrap();
    world.boxes.wake(&id, WHO).await.unwrap();
    world.past_the_deadline(&id);
    let reads = &world.clouds.boat.reads_as;
    reads.lock().unwrap().push_back(MachineState::Stopped);
    let stops = world.clouds.boat.stops.load(Ordering::SeqCst);
    let slept = world.boxes.sleep(&id, WHO).await.unwrap();
    assert_eq!(slept.state, CloudBoxState::Sleeping);
    assert_eq!(world.clouds.boat.stops.load(Ordering::SeqCst), stops);
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn spec_boxmachine_007_a_wake_that_failed_halfway_leaves_a_box_that_can_be_put_to_sleep() {
    let (world, id) = World::made().await;
    world.boxes.sleep(&id, WHO).await.unwrap();
    world.helper.start_fails.store(true, Ordering::SeqCst);
    world.boxes.wake(&id, WHO).await.unwrap_err();
    assert_eq!(world.state(&id), CloudBoxState::Running);
    assert!(world.boxes.list().await.unwrap().boxes[0].may_run);
    let stops = world.clouds.boat.stops.load(Ordering::SeqCst);
    let slept = world.boxes.sleep(&id, WHO).await.unwrap();
    assert_eq!(slept.state, CloudBoxState::Sleeping);
    assert_eq!(world.clouds.boat.stops.load(Ordering::SeqCst), stops + 1);
}

#[tokio::test]
async fn spec_boxmachine_007_a_machine_that_never_started_is_not_said_to_run() {
    let (world, id) = World::made().await;
    world.boxes.sleep(&id, WHO).await.unwrap();
    world.trouble(Step::Start, Trouble::Offline);
    world.boxes.wake(&id, WHO).await.unwrap_err();
    assert_eq!(world.state(&id), CloudBoxState::Running);
    assert!(!world.boxes.sweep().await);
    assert_eq!(world.state(&id), CloudBoxState::Running);
    assert_eq!(
        world.boxes.sleep(&id, WHO).await.unwrap_err(),
        CloudBoxError::StopUnsettled
    );
    world.past_the_deadline(&id);
    assert!(world.boxes.sweep().await);
    assert_eq!(world.state(&id), CloudBoxState::Sleeping);
    assert_eq!(world.actions().last(), Some(&"found_at_rest"));
}

#[tokio::test]
async fn spec_boxmachine_007_a_machine_that_starts_late_is_said_to_run() {
    let (world, id) = World::made().await;
    world.boxes.sleep(&id, WHO).await.unwrap();
    world.trouble(Step::Start, Trouble::Late);
    world.boxes.wake(&id, WHO).await.unwrap_err();
    assert_eq!(world.state(&id), CloudBoxState::Running);
    world.past_the_deadline(&id);
    assert!(world.boxes.sweep().await);
    assert_eq!(world.state(&id), CloudBoxState::Sleeping);
    world.clouds.boat.inner.act_late().await;
    assert!(world.boxes.sweep().await);
    assert_eq!(world.state(&id), CloudBoxState::Running);
    assert_eq!(world.event("found_running").initiator, "nessa");
}

#[tokio::test]
async fn spec_boxmachine_007_a_second_wake_is_given_its_own_time_to_start() {
    let (world, id) = World::made().await;
    world.boxes.sleep(&id, WHO).await.unwrap();
    world.trouble(Step::Start, Trouble::Offline);
    world.boxes.wake(&id, WHO).await.unwrap_err();
    world.past_the_deadline(&id);
    world.trouble(Step::Start, Trouble::Late);
    world.boxes.wake(&id, WHO).await.unwrap_err();
    assert!(!world.boxes.sweep().await);
    assert_eq!(
        world.boxes.sleep(&id, WHO).await.unwrap_err(),
        CloudBoxError::StopUnsettled
    );
    world.clouds.boat.inner.act_late().await;
    assert_eq!(world.state(&id), CloudBoxState::Running);
    assert!(world.boxes.sweep().await);
}

#[tokio::test]
async fn spec_boxmachine_007_a_box_started_elsewhere_is_put_to_sleep() {
    let (world, id) = World::made().await;
    let mut record = world.record(&id);
    record.power = Power::Rests;
    crate::workspaces::application::CloudBoxStore::save(world.store.as_ref(), &record).unwrap();
    world.boxes.sleep(&id, WHO).await.unwrap();
    assert_eq!(world.clouds.boat.stops.load(Ordering::SeqCst), 1);
    assert!(world.actions().contains(&"found_running"));
}

#[tokio::test]
async fn spec_boxmachine_007_a_machine_without_its_label_is_never_said_to_sleep() {
    let (world, id) = World::made().await;
    world.lose_label(&world.own(&id));
    world.boxes.sleep(&id, WHO).await.unwrap_err();
    let listed = world.boxes.list().await.unwrap();
    assert!(listed.boxes[0].may_run);
    assert!(listed.boxes[0].lost_its_label);
}

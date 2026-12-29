use super::world::{box_id, World, TUNNEL, WHO};
use crate::workspaces::domain::{
    Cloud, CloudBoxError, CloudBoxName, CloudBoxState, Power, RefusedFor,
};
use std::sync::atomic::Ordering;
use workspace_sdk::{
    domain::machines::{Backstop, Idempotency, Lifetime, Limits, MachineError, Need},
    ports::IRetiredKeys,
    testing::{IContractCloud, Step, Trouble},
};

#[tokio::test]
async fn spec_boxmachine_001_key_saved_before_asking() {
    let world = World::new();
    let id = box_id(1);
    world.trouble_times(12, Step::List, Trouble::Offline);
    let error = world.create(&id).await.unwrap_err();
    assert_eq!(error, CloudBoxError::Machine(MachineError::Provider));
    assert_eq!(world.state(&id), CloudBoxState::Asking);
    assert_eq!(
        world.record(&id).key().unwrap().as_str(),
        format!("box-{id}-1")
    );
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.boxes[0].state, CloudBoxState::Asking);
    assert!(listed.boxes[0].may_run);
}

#[tokio::test]
async fn spec_boxmachine_001_nothing_asked_when_the_key_is_not_saved() {
    let world = World::new();
    *world.store.fails_after.lock().unwrap() = Some(0);
    let error = world.create(&box_id(1)).await.unwrap_err();
    assert!(matches!(error, CloudBoxError::RecordUnavailable(_)));
    assert_eq!(world.clouds.boat.inner.asked(), 0);
}

#[tokio::test]
async fn spec_boxmachine_002_answer_saved_before_use() {
    let world = World::new();
    let id = box_id(1);
    *world.store.fails_after.lock().unwrap() = Some(1);
    let error = world.create(&id).await.unwrap_err();
    assert!(matches!(error, CloudBoxError::RecordUnavailable(_)));
    assert_eq!(world.billed().len(), 1);
    assert_eq!(world.helper.installed.load(Ordering::SeqCst), 0);
    *world.store.fails_after.lock().unwrap() = None;
    let made = world.create(&id).await.unwrap();
    assert_eq!(world.billed().len(), 1);
    assert_eq!(made.summary.state, CloudBoxState::Running);
    assert_eq!(
        world.states(),
        [
            CloudBoxState::Asking,
            CloudBoxState::SettingUp,
            CloudBoxState::Running
        ]
    );
}

#[tokio::test]
async fn spec_boxmachine_002_only_the_saved_machine_is_used() {
    let (world, id) = World::made().await;
    let record = world.record(&id);
    let own = record.life.machine().unwrap().id.clone();
    world.clouds.boat.inner.start_deleting(&own);
    let extra = world.clouds.boat.inner.plant(Some(&record.key().unwrap()));
    let error = world.boxes.wake(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::AnotherMachine);
    assert_eq!(world.state(&id), CloudBoxState::Refused);
    assert_eq!(
        world.record(&id).refused_for(),
        Some(RefusedFor::AnotherMachine)
    );
    assert!(!world.clouds.boat.inner.dialed().contains(&extra));
    assert!(world.billed().iter().any(|(id, _)| *id == extra));
}

#[tokio::test]
async fn spec_boxmachine_002_a_machine_that_held_work_is_kept_when_refused() {
    let (world, id) = World::made().await;
    let own = world.record(&id).life.machine().unwrap().id.clone();
    world.clouds.boat.inner.replace_template(&own);
    let error = world.boxes.wake(&id, WHO).await.unwrap_err();
    assert!(matches!(
        error,
        CloudBoxError::Machine(MachineError::AdmissionRejected(_))
    ));
    assert_eq!(world.billed().len(), 1);
    assert!(world.boxes.sweep().await);
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn spec_boxmachine_007_a_refused_machine_is_stopped_and_says_so() {
    let (world, id) = World::made().await;
    let own = world.record(&id).life.machine().unwrap().id.clone();
    world.clouds.boat.inner.replace_template(&own);
    world.trouble(Step::Stop, Trouble::Offline);
    world.boxes.wake(&id, WHO).await.unwrap_err();
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.boxes[0].state, CloudBoxState::Refused);
    assert!(listed.boxes[0].may_run);
    assert_eq!(listed.boxes[0].machine.as_deref(), Some(&*own));
    assert_eq!(
        world.event("stop_refused_failed").failure,
        Some("cloud_failed")
    );
    world.boxes.sweep().await;
    world.boxes.sweep().await;
    assert_eq!(world.record(&id).power, Power::Rests);
    let stopped = world.event("stop_refused_taken");
    assert_eq!(stopped.machine.as_deref(), Some(&*own));
    assert_eq!(stopped.initiator, "nessa");
    assert!(world.actions().contains(&"stop_refused_requested"));
    let listed = world.boxes.list().await.unwrap();
    assert!(!listed.boxes[0].may_run);
}

#[tokio::test]
async fn spec_boxmachine_010_a_machine_that_is_gone_keeps_its_entry() {
    let (world, id) = World::made().await;
    let own = world.record(&id).life.machine().unwrap().id.clone();
    world.clouds.boat.inner.start_deleting(&own);
    let error = world.boxes.wake(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::MachineGone);
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.boxes[0].state, CloudBoxState::Refused);
    assert_eq!(listed.boxes[0].refused_for, Some(RefusedFor::Gone));
    assert_eq!(listed.boxes[0].machine.as_deref(), Some(&*own));
    assert!(!listed.boxes[0].may_run);
}

#[tokio::test]
async fn spec_boxmachine_011_lost_answers_make_one_machine() {
    for step in [Step::Create, Step::List, Step::Read] {
        for trouble in [Trouble::LoseAnswer, Trouble::Offline, Trouble::AnswerBadly] {
            let world = World::new();
            world.trouble(step, trouble);
            let made = world.create(&box_id(1)).await.unwrap();
            assert_eq!(world.billed().len(), 1, "{step:?} {trouble:?}");
            assert_eq!(made.summary.state, CloudBoxState::Running);
        }
    }
}

#[tokio::test]
async fn spec_boxmachine_011_try_again_goes_on_with_the_same_key() {
    let world = World::new();
    let id = box_id(1);
    world.trouble(Step::Create, Trouble::LoseAnswer);
    world.trouble(Step::List, Trouble::Nothing);
    world.trouble_times(6, Step::List, Trouble::Offline);
    world.create(&id).await.unwrap_err();
    assert_eq!(world.state(&id), CloudBoxState::Asking);
    let key = world.record(&id).key().unwrap();
    let mut answer = world.create(&id).await;
    for _ in 0..3 {
        if answer.is_ok() {
            break;
        }
        answer = world.create(&id).await;
    }
    answer.unwrap();
    assert_eq!(world.record(&id).key().unwrap(), key);
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn spec_boxmachine_002_a_refused_new_machine_is_given_up_and_try_again_gets_a_new_key() {
    let world = World::new();
    let id = box_id(1);
    let first = nessa_first_key(&id);
    world.clouds.boat.inner.plant_other(&first);
    let error = world.create(&id).await.unwrap_err();
    assert!(matches!(
        error,
        CloudBoxError::Machine(MachineError::AdmissionRejected(_))
    ));
    assert!(world.billed().is_empty());
    assert_eq!(world.state(&id), CloudBoxState::Failed);
    let asked = world.event("remove_requested");
    assert_eq!(asked.initiator, "nessa");
    assert_eq!(asked.key.as_deref(), Some(first.as_str()));
    let again = world.create(&id).await.unwrap();
    assert_eq!(again.summary.name.as_str(), "Cloud Box");
    assert_eq!(
        world.record(&id).key().unwrap().as_str(),
        format!("box-{id}-2")
    );
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn spec_boxmachine_002_several_new_machines_are_given_up() {
    let world = World::new();
    let id = box_id(1);
    let key = nessa_first_key(&id);
    world.clouds.boat.inner.plant(Some(&key));
    world.clouds.boat.inner.plant(Some(&key));
    let error = world.create(&id).await.unwrap_err();
    assert_eq!(error, CloudBoxError::Machine(MachineError::Ambiguous));
    assert!(world.billed().is_empty());
    assert_eq!(world.state(&id), CloudBoxState::Failed);
}

#[tokio::test]
async fn spec_boxmachine_012_a_cloud_that_cannot_connect_is_asked_for_nothing() {
    let world = World::new();
    let limits = Limits::new(Backstop::HardLifetime, Idempotency::Native);
    *world.clouds.boat.limits.lock().unwrap() = Some(limits);
    let error = world.create(&box_id(1)).await.unwrap_err();
    assert_eq!(
        error,
        CloudBoxError::Machine(MachineError::NotOffered(Need::Connections))
    );
    assert!(world.store.history.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_boxmachine_012_the_limits_are_read_again_before_a_second_try() {
    let world = World::new();
    let id = box_id(1);
    world.clouds.boat.inner.plant_other(&nessa_first_key(&id));
    world.create(&id).await.unwrap_err();
    let failed = world.record(&id);
    let limits = Limits::new(Backstop::HardLifetime, Idempotency::Native);
    *world.clouds.boat.limits.lock().unwrap() = Some(limits);
    let error = world.create(&id).await.unwrap_err();
    assert_eq!(
        error,
        CloudBoxError::Machine(MachineError::NotOffered(Need::Connections))
    );
    assert_eq!(world.record(&id), failed);
}

#[tokio::test]
async fn spec_boxmachine_011_try_again_while_the_first_machine_goes_makes_no_second_box() {
    let world = World::new();
    let id = box_id(1);
    world.clouds.boat.inner.plant_other(&nessa_first_key(&id));
    world
        .clouds
        .boat
        .deletes_later
        .store(true, Ordering::SeqCst);
    world.create(&id).await.unwrap_err();
    assert_eq!(world.state(&id), CloudBoxState::Removing);
    assert!(world.boxes.hold_for_home(&id).await.unwrap().is_some());
    let error = world.boxes.ensure(Cloud::Boat, WHO).await.unwrap_err();
    let unclear = CloudBoxError::Machine(MachineError::ProvisioningUncertain);
    assert_eq!(error, unclear);
    assert_eq!(world.store.records.lock().unwrap().len(), 1);
    world.helper.no_release.store(true, Ordering::SeqCst);
    let unreleased = world.boxes.ensure(Cloud::Boat, WHO).await.unwrap_err();
    assert_eq!(unreleased, CloudBoxError::NotActive);
    assert!(!unreleased.changed_nothing());
    world.helper.no_release.store(false, Ordering::SeqCst);
    world
        .clouds
        .boat
        .deletes_later
        .store(false, Ordering::SeqCst);
    let made = world.boxes.ensure(Cloud::Boat, WHO).await.unwrap();
    assert_eq!(made.summary.box_id, id);
    assert_eq!(world.billed().len(), 1);
    assert!(world.boxes.delete(&id, WHO).await.unwrap());
    assert_eq!(
        world.create(&id).await.unwrap_err(),
        CloudBoxError::NotFound
    );
}

#[tokio::test]
async fn spec_boxmachine_007_a_machine_without_its_label_is_not_called_gone() {
    let (world, id) = World::made().await;
    let own = world.own(&id);
    world.lose_label(&own);
    let error = world.boxes.wake(&id, WHO).await.unwrap_err();
    assert_eq!(error, CloudBoxError::LostItsLabel);
    world.boxes.sweep().await;
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.boxes[0].refused_for, Some(RefusedFor::LostItsLabel));
    assert!(listed.boxes[0].may_run);
    assert!(listed.boxes[0].lost_its_label);
    assert!(listed.others.is_empty());
    world.clouds.boat.unlabelled.lock().unwrap().clear();
    world.boxes.sweep().await;
    let listed = world.boxes.list().await.unwrap();
    assert_eq!(listed.boxes[0].state, CloudBoxState::Running);
    assert!(!listed.boxes[0].lost_its_label);
    world.boxes.wake(&id, WHO).await.unwrap();
}

#[tokio::test]
async fn spec_boxmachine_012_a_build_without_a_release_makes_nothing() {
    let world = World::new();
    world.helper.no_release.store(true, Ordering::SeqCst);
    let error = world.create(&box_id(1)).await.unwrap_err();
    assert!(matches!(error, CloudBoxError::NoRelease(_)));
    assert!(error.changed_nothing());
    assert!(world.billed().is_empty());
    assert!(world.store.history.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_box_whose_setup_failed_goes_on_with_its_machine() {
    let world = World::new();
    let id = box_id(1);
    world.helper.install_fails.store(true, Ordering::SeqCst);
    let error = world.create(&id).await.unwrap_err();
    assert!(matches!(error, CloudBoxError::SetupFailed(_)));
    assert_eq!(world.state(&id), CloudBoxState::SettingUp);
    assert_eq!(
        world.boxes.wake(&id, WHO).await.unwrap_err(),
        CloudBoxError::NotActive
    );
    world.helper.install_fails.store(false, Ordering::SeqCst);
    world.create(&id).await.unwrap();
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn enrolling_a_box_again_never_sets_it_up_twice() {
    let (world, id) = World::made().await;
    let again = world.create(&id).await.unwrap();
    assert_eq!(*again.credential, "credential-2");
    assert_eq!(world.helper.installed.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_box_gets_the_clouds_own_address_only_once_its_gateway_opens_there() {
    let world = World::new();
    *world.clouds.address.lock().unwrap() = Some("box-7420.on.boat.dev");
    let made = world.create(&box_id(1)).await.unwrap();
    assert_eq!(made.url.as_str(), "wss://box-7420.on.boat.dev/");
    world.probe.0.store(false, Ordering::SeqCst);
    let made = world.create(&box_id(2)).await.unwrap();
    assert_eq!(made.url.as_str(), TUNNEL);
}

#[tokio::test]
async fn a_box_of_another_cloud_is_not_made_again() {
    let (world, id) = World::made().await;
    let name = CloudBoxName::new("Other").unwrap();
    let error = world
        .boxes
        .create(id, name, Cloud::Agent37, WHO)
        .await
        .unwrap_err();
    assert_eq!(error, CloudBoxError::AlreadyExists);
}

#[tokio::test]
async fn ensure_answers_the_newest_box_and_makes_one_only_when_none_is_left() {
    let world = World::new();
    let first = world.boxes.ensure(Cloud::Boat, WHO).await.unwrap();
    let again = world.boxes.ensure(Cloud::Boat, WHO).await.unwrap();
    assert_eq!(first.summary.box_id, again.summary.box_id);
    assert!(world
        .boxes
        .delete(&first.summary.box_id, WHO)
        .await
        .unwrap());
    let next = world.boxes.ensure(Cloud::Boat, WHO).await.unwrap();
    assert_ne!(first.summary.box_id, next.summary.box_id);
    assert_eq!(world.billed().len(), 1);
}

#[tokio::test]
async fn a_rename_says_the_old_and_the_new_name() {
    let (world, id) = World::made().await;
    let name = CloudBoxName::new("Prod Box").unwrap();
    let renamed = world.boxes.rename(&id, name, WHO).await.unwrap();
    assert_eq!(renamed.name.as_str(), "Prod Box");
    let cause = world.event("renamed").cause;
    assert_eq!(cause, r#"from="Cloud Box"; to="Prod Box""#);
}

#[tokio::test]
async fn a_key_given_up_elsewhere_makes_no_machine() {
    let world = World::new();
    let id = box_id(1);
    world
        .clouds
        .retired
        .retire(&nessa_first_key(&id))
        .await
        .unwrap();
    let error = world.create(&id).await.unwrap_err();
    let unclear = CloudBoxError::Machine(MachineError::ProvisioningUncertain);
    assert_eq!(error, unclear);
    assert!(world.billed().is_empty());
    assert_eq!(world.state(&id), CloudBoxState::Failed);
    world.create(&id).await.unwrap();
    assert_eq!(world.billed().len(), 1);
}

fn nessa_first_key(
    id: &crate::workspaces::domain::CloudBoxId,
) -> workspace_sdk::domain::machines::MachineKey {
    workspace_sdk::domain::machines::MachineKey::new(format!("box-{id}-1")).unwrap()
}

#[tokio::test]
async fn spec_boxmachine_015_the_cloud_is_asked_to_stop_a_test_machine() {
    let hour = Lifetime::Hard(std::time::Duration::from_secs(3600));
    for ends in [Lifetime::Unlimited, hour] {
        let mut world = World::new();
        world.machine_stops_after = ends;
        world.restart();
        world.create(&box_id(1)).await.unwrap();
        let asked = world.clouds.boat.ends.lock().unwrap().clone();
        assert!(
            asked.len() > 1 && asked.iter().all(|asked| *asked == ends),
            "{asked:?}"
        );
    }
}

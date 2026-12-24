use super::world::{box_id, World, WHO};
use nessa_telemetry::testing::{told_in, told_lines_in};
use std::sync::atomic::Ordering;
use workspace_sdk::{
    domain::machines::MachineKey,
    ports::IRetiredKeys,
    testing::{IContractCloud, Step, Trouble},
};

#[tokio::test]
async fn spec_devrun_010_a_box_is_told_from_its_making_to_its_removal_without_its_name() {
    let world = World::new();
    let id = box_id(1);
    let machine = std::sync::Mutex::new(String::new());
    let told = told_lines_in(async {
        world.create(&id).await.unwrap();
        *machine.lock().unwrap() = world.own(&id);
        world.boxes.sleep(&id, WHO).await.unwrap();
        world.boxes.wake(&id, WHO).await.unwrap();
        world.boxes.delete(&id, WHO).await.unwrap();
    })
    .await;
    let names: Vec<_> = told
        .iter()
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "cloud_box.create_requested",
            "cloud_box.created",
            "cloud_box.stop_requested",
            "cloud_box.stopped",
            "cloud_box.start_requested",
            "cloud_box.started",
            "cloud_box.delete_requested",
            "cloud_box.deleted",
        ],
        "{told:#?}"
    );
    let machine = machine.into_inner().unwrap();
    for private in ["Cloud Box", WHO, "saurav", id.as_str(), &machine] {
        assert!(
            told.iter().all(|line| !line.contains(private)),
            "{private}: {told:#?}"
        );
    }
}

#[tokio::test]
async fn spec_devrun_010_a_box_that_is_not_made_and_one_that_does_not_start_are_told_apart() {
    let world = World::new();
    world.helper.install_fails.store(true, Ordering::SeqCst);
    let made = told_in(async {
        world.create(&box_id(1)).await.unwrap_err();
    })
    .await;
    assert_eq!(
        made,
        ["cloud_box.create_requested", "cloud_box.create_failed"]
    );

    let (world, id) = World::made().await;
    world.boxes.sleep(&id, WHO).await.unwrap();
    world.clouds.boat.inner.replace_template(&world.own(&id));
    let woken = told_in(async {
        world.boxes.wake(&id, WHO).await.unwrap_err();
    })
    .await;
    assert!(
        woken.contains(&"cloud_box.start_failed".to_owned()),
        "{woken:?}"
    );
    assert!(!woken.contains(&"cloud_box.create_failed".to_owned()));
}

#[tokio::test]
async fn spec_devrun_010_a_machine_that_may_go_on_costing_money_is_told() {
    let (world, id) = World::made().await;
    world.trouble(Step::Delete, Trouble::Refuse);
    let told = told_lines_in(async {
        world.boxes.delete(&id, WHO).await.unwrap_err();
    })
    .await;
    let left = told
        .iter()
        .find(|line| line.starts_with("cloud_box.left_running"))
        .unwrap_or_else(|| panic!("{told:#?}"));
    assert!(left.contains("remove_failed") && left.contains("not_signed_in"));

    let world = World::new();
    let key = MachineKey::new("box-old-1").unwrap();
    world.clouds.retired.retire(&key).await.unwrap();
    world.clouds.boat.inner.plant(Some(&key));
    world
        .clouds
        .boat
        .deletes_later
        .store(true, Ordering::SeqCst);
    let told = told_in(async {
        world.boxes.sweep().await;
    })
    .await;
    assert_eq!(told, ["cloud_box.left_running"]);
}

#[tokio::test]
async fn spec_devrun_010_a_box_whose_state_is_not_saved_is_told() {
    let (world, id) = World::made().await;
    *world.store.fails_after.lock().unwrap() = Some(0);
    let told = told_in(async {
        world.boxes.sleep(&id, WHO).await.unwrap_err();
    })
    .await;
    assert!(told.contains(&"cloud_box.not_saved".to_owned()), "{told:?}");
}

#[tokio::test]
async fn spec_devrun_010_a_box_whose_record_is_not_kept_is_not_told() {
    let (world, id) = World::made().await;
    *world.audit.refuses.lock().unwrap() = Some("remove_requested");
    let told = told_in(async {
        world.boxes.delete(&id, WHO).await.unwrap_err();
    })
    .await;
    assert_eq!(told, Vec::<String>::new());
}

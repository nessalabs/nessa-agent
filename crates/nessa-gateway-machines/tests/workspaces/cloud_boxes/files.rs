use super::world::{box_id, World, WHO};
use crate::workspaces::{
    application::{CloudBoxAction, CloudBoxAudit, CloudBoxAuditEvent, CloudBoxStore},
    domain::{Cloud, CloudBoxError, CloudBoxState},
    infrastructure::{FileCloudBoxAudit, FileCloudBoxStore},
};
use workspace_sdk::testing::{Step, Trouble};

#[tokio::test]
async fn every_state_a_box_was_in_is_read_back_as_it_was_saved() {
    let place = tempfile::tempdir().unwrap();
    let store = FileCloudBoxStore::new(place.path().join("cloud-box-records"));
    assert!(store.list().unwrap().is_empty());
    let (world, id) = World::made().await;
    world.boxes.sleep(&id, WHO).await.unwrap();
    let own = world.record(&id).life.machine().unwrap().id.clone();
    world.clouds.boat.inner.replace_template(&own);
    world.boxes.wake(&id, WHO).await.unwrap_err();
    world.trouble(Step::Delete, Trouble::Offline);
    world.boxes.delete(&id, WHO).await.unwrap_err();
    world.boxes.delete(&id, WHO).await.unwrap();
    let history = world.store.history.lock().unwrap().clone();
    for record in &history {
        store.save(record).unwrap();
        assert_eq!(store.read(&id).unwrap().as_ref(), Some(record));
    }
    assert_eq!(store.list().unwrap(), history[history.len() - 1..]);
    assert_eq!(store.read(&box_id(9)).unwrap(), None);
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_an_error_and_never_an_empty_list() {
    let place = tempfile::tempdir().unwrap();
    let root = place.path().join("cloud-box-records");
    let store = FileCloudBoxStore::new(root.clone());
    let (world, id) = World::made().await;
    store.save(&world.record(&id)).unwrap();
    let file = root.join(format!("{id}.json"));
    std::fs::write(&file, "{}").unwrap();
    assert!(matches!(
        store.list().unwrap_err(),
        CloudBoxError::RecordUnavailable(_)
    ));
    std::fs::remove_file(&file).unwrap();
    std::fs::write(root.join("notes.json"), "{}").unwrap();
    assert!(store.list().is_err());
}

#[test]
fn the_audit_keeps_who_did_what_to_which_key() {
    let place = tempfile::tempdir().unwrap();
    let audit = FileCloudBoxAudit::new(place.path().join("audit"));
    let event = CloudBoxAuditEvent {
        box_id: None,
        cloud: Cloud::Boat,
        key: Some("box-1".into()),
        machine: Some("vm-1".into()),
        before: Some(CloudBoxState::Running),
        after: Some(CloudBoxState::Removing),
        action: CloudBoxAction::RemoveRequested,
        cause: "person_asked".into(),
        failure: None,
        initiator: WHO.into(),
    };
    CloudBoxAudit::record(&audit, &event).unwrap();
    CloudBoxAudit::record(&audit, &event).unwrap();
    let text = std::fs::read_to_string(place.path().join("audit/events.jsonl")).unwrap();
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["key"], "box-1");
    assert_eq!(lines[0]["before"], "running");
    assert_eq!(lines[0]["after"], "removing");
    assert_eq!(lines[0]["initiator"], WHO);
}

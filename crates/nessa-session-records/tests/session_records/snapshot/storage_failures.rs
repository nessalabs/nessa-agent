use super::*;
use nessa_agent_ports::agent_execution::sessions::StorageShutdownFailure;

#[test]
fn shutdown_diagnostics_keep_both_causes_in_the_existing_codec() {
    let failure = StorageError::ShutdownFailures(Box::new(
        StorageShutdownFailure::new(StorageError::ReadWorkerPanicked, StorageError::Unresolved)
            .unwrap(),
    ));
    let encoded = serde_json::to_value(StorageFailure::from(failure.clone())).unwrap();
    assert_eq!(
        encoded,
        serde_json::json!({"ShutdownFailures": {
            "read": "ReadWorkerPanicked", "runtime": "Unresolved"
        }})
    );
    let restored: StorageFailure = serde_json::from_value(encoded).unwrap();
    assert_eq!(StorageError::try_from(restored).unwrap(), failure);
    assert!(serde_json::from_value::<StorageFailure>(serde_json::json!({
        "ShutdownFailures": {"read": "only one cause"}
    }))
    .is_err());
    assert!(serde_json::from_value::<StorageFailure>(serde_json::json!({
        "ShutdownFailures": {"read": "r", "runtime": "c", "success": true}
    }))
    .is_err());
}

#[test]
fn another_version_is_saved_as_corrupt() {
    let encoded = serde_json::to_value(StorageFailure::from(StorageError::AnotherVersion {
        found: None,
    }))
    .unwrap();
    assert_eq!(encoded, serde_json::json!({"Corrupt": "record version"}));
    assert!(serde_json::from_value::<StorageFailure>(serde_json::json!({
        "AnotherVersion": {"found": null}
    }))
    .is_err());
}

#[test]
fn a_store_failure_is_saved_as_io() {
    let encoded = serde_json::to_value(StorageFailure::from(StorageError::Store(
        "event identity points to a missing record".into(),
    )))
    .unwrap();
    assert_eq!(
        encoded,
        serde_json::json!({"Io": "event identity points to a missing record"})
    );
}

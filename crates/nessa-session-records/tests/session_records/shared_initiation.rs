use super::*;

fn wire(initiation: &DomainInitiation) -> serde_json::Value {
    serde_json::to_value(Initiation::from(initiation)).unwrap()
}

fn read(value: serde_json::Value) -> Result<DomainInitiation, StorageError> {
    serde_json::from_value::<Initiation>(value)
        .unwrap()
        .decode()
}

#[test]
fn a_shared_persons_turn_is_saved_as_theirs_and_tool_checked() {
    let turn = DomainInitiation::shared(SharedInitiator::new("kai").unwrap());
    let saved = wire(&turn);
    assert_eq!(
        saved,
        serde_json::json!({"initiator": {"Shared": {"person": "kai"}}, "tools": "Checked"})
    );
    assert_eq!(read(saved).unwrap(), turn);
}

#[test]
fn a_shared_turn_saved_unchecked_or_with_no_person_is_corrupt() {
    assert!(read(serde_json::json!({
        "initiator": {"Shared": {"person": "kai"}},
        "tools": "NotChecked"
    }))
    .is_err());
    assert!(read(serde_json::json!({
        "initiator": {"Shared": {"person": " "}},
        "tools": "Checked"
    }))
    .is_err());
    assert!(read(serde_json::json!({
        "initiator": {"Shared": {"person": "k".repeat(257)}},
        "tools": "Checked"
    }))
    .is_err());
}

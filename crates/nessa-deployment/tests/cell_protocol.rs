use nessa_deployment::application::{TenancyApplied, TenancyRefusal, TenancyState};
use serde_json::{json, Value};

const SCHEMA: &str = include_str!("../../../protocol/cell/v1.json");

fn schema() -> Value {
    serde_json::from_str(SCHEMA).unwrap()
}

fn texts(schema: &Value, name: &str) -> Vec<String> {
    schema["$defs"][name]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|text| text.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_wire_names_every_state_and_refusal_the_store_has() {
    let schema = schema();
    assert_eq!(
        texts(&schema, "TenancyState"),
        TenancyState::ALL.map(|state| state.as_str().to_owned())
    );
    let refusals = [TenancyApplied::Conflict]
        .into_iter()
        .chain(TenancyRefusal::ALL.map(TenancyApplied::Refused))
        .map(|applied| applied.refusal().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(texts(&schema, "TenancyRefusal"), refusals);
    assert_eq!(
        schema["$defs"]["Counter"]["maximum"],
        nessa_deployment::application::MAX_COUNTER
    );
}

#[test]
fn frames_are_accepted_or_refused_by_the_schema() {
    let validator = jsonschema::validator_for(&schema()).unwrap();
    let replica = json!({"slot": "a", "incarnation": 3});
    let row = json!({
        "deployment": "acme-eu", "organization": "org_01", "state": "serving",
        "placementEpoch": 4, "revision": 2
    });
    let accepted = [
        json!({"id": "1", "method": "tenancy.put", "params": {
            "deployment": "acme-eu", "organization": "org_01", "state": "serving",
            "placementEpoch": 4}}),
        json!({"id": "2", "method": "tenancy.put", "params": {
            "deployment": "acme-eu", "organization": "org_01", "state": "gone",
            "placementEpoch": 5, "expectedRevision": 2}}),
        json!({"id": "3", "method": "tenancy.list", "params": {}}),
        json!({"id": "4", "method": "replica.drain", "params": {"replica": replica, "windowMs": 30000}}),
        json!({"id": "5", "method": "replica.status", "params": {}}),
        json!({"id": "1", "result": {"revision": 1}}),
        json!({"id": "3", "result": {"rows": [row]}}),
        json!({"id": "4", "result": {}}),
        json!({"id": "5", "result": {"replica": replica, "draining": true, "leading": ["acme-eu"]}}),
        json!({"id": "2", "error": {"code": "stale_epoch", "message": "placement epoch 3 is below 4"}}),
        json!({"id": "2", "error": {"code": "conflict", "message": ""}}),
        json!({"id": "4", "error": {"code": "wrong_replica", "message": ""}}),
    ];
    for frame in accepted {
        assert!(validator.is_valid(&frame), "{frame}");
    }
    let refused = [
        json!({"id": "1", "method": "tenancy.put", "params": {
            "deployment": "Acme", "organization": "org_01", "state": "serving", "placementEpoch": 4}}),
        json!({"id": "1", "method": "tenancy.put", "params": {
            "deployment": "acme", "organization": "org_01", "state": "frozen", "placementEpoch": 4}}),
        json!({"id": "1", "method": "tenancy.put", "params": {
            "deployment": "acme", "organization": "org_01", "state": "serving", "placementEpoch": 0}}),
        json!({"id": "1", "method": "tenancy.put", "params": {
            "deployment": "acme", "organization": "", "state": "serving", "placementEpoch": 1}}),
        json!({"id": "1", "method": "tenancy.put", "params": {
            "deployment": "acme", "organization": "org_01", "state": "serving", "placementEpoch": 1,
            "revision": 2}}),
        json!({"id": "3", "method": "tenancy.list", "params": {"deployment": "acme"}}),
        json!({"id": "3", "method": "tenancy.drop", "params": {}}),
        json!({"id": "4", "method": "replica.drain", "params": {"replica": replica}}),
        json!({"id": "5", "method": "replica.status"}),
        json!({"id": "1", "result": {"revision": 1}, "error": {"code": "conflict", "message": ""}}),
        json!({"id": "1"}),
        json!({"id": "1", "error": {"code": "deposed", "message": ""}}),
        json!({"id": "1", "result": {"revision": 0}}),
    ];
    for frame in refused {
        assert!(!validator.is_valid(&frame), "{frame}");
    }
}

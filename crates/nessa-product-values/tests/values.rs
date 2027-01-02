use std::collections::HashSet;
use std::time::Duration;

use nessa_product_values::{
    Applied, ErrorCode, NoParams, ProductLane, ReadBack, Reason, SharedRefusal, TimeLimit,
    WithDetails, ORDINARY_TIME_LIMIT, TRAVEL_TIME,
};
use serde::{Deserialize, Serialize};
use serde_json::{from_value, json, Value};

#[test]
fn spec_contract_003_only_an_empty_object() {
    assert!(from_value::<NoParams>(json!({})).is_ok());
    for refused in [json!({ "a": 1 }), json!([]), json!(null), json!("")] {
        assert!(
            from_value::<NoParams>(refused.clone()).is_err(),
            "{refused}"
        );
    }
}

#[test]
fn spec_contract_004_todays_spelling() {
    let spelled = |refusal: SharedRefusal| refusal.code();
    assert_eq!(spelled(SharedRefusal::InvalidRequest), "invalid_request");
    assert_eq!(spelled(SharedRefusal::NotAllowed), "not_allowed");
    assert_eq!(spelled(SharedRefusal::NotSignedIn), "not_signed_in");
    assert_eq!(spelled(SharedRefusal::TooLarge), "too_large");
    assert_eq!(spelled(SharedRefusal::Busy), "busy");
    assert_eq!(spelled(SharedRefusal::Unavailable), "unavailable");
    assert_eq!(spelled(SharedRefusal::NotSupported), "not_supported");
    assert_eq!(
        spelled(SharedRefusal::RevisionMoved { revision: Some(7) }),
        "revision_moved"
    );
    assert_eq!(spelled(SharedRefusal::RequestReused), "request_reused");
    assert_eq!(SharedRefusal::CODES.len(), 9);
}

#[test]
fn spec_contract_017_a_moved_revision_says_the_new_one() {
    let moved = SharedRefusal::RevisionMoved { revision: Some(7) };
    assert_eq!(moved.details(), Some(json!({ "revision": 7 })));
    assert_eq!(SharedRefusal::Busy.details(), None);
}

#[test]
fn spec_contract_005_two_spellings() {
    assert_eq!(Applied::No.as_str(), "no");
    assert_eq!(Applied::Unknown.as_str(), "unknown");
}

#[test]
fn lanes_have_their_own_spelling() {
    let spellings: HashSet<_> = ProductLane::ALL.iter().map(|lane| lane.as_str()).collect();
    assert_eq!(spellings.len(), ProductLane::ALL.len());
}

#[test]
fn spec_contract_022_the_params_decide() {
    let long = Duration::from_secs(150);
    let params = [
        json!({}),
        json!({ "place": null, "seconds": "x" }),
        json!({ "place": false }),
        json!({ "place": "cloud" }),
        json!({ "place": true, "seconds": 60 }),
        json!(null),
    ];
    let given = |limit: TimeLimit| params.clone().map(|params| limit.of(&params));
    assert_eq!(given(TimeLimit::Ordinary), [ORDINARY_TIME_LIMIT; 6]);
    assert_eq!(given(TimeLimit::Always(long)), [long; 6]);
    let short = ORDINARY_TIME_LIMIT;
    assert_eq!(
        given(TimeLimit::With(&["other", "place"], long)),
        [short, short, short, long, long, short]
    );
    let more = Duration::from_secs(210);
    assert_eq!(
        given(TimeLimit::Plus("seconds", long)),
        [long, long, long, long, more, long]
    );
}

#[test]
fn spec_contract_022_a_client_waits_longer_than_the_gateway_works() {
    let limit = TimeLimit::Plus("seconds", Duration::from_secs(150));
    let params = json!({ "seconds": 60 });
    assert_eq!(limit.wait_for(&params), limit.of(&params) + TRAVEL_TIME);
    assert!(TRAVEL_TIME > Duration::ZERO);
    let endless = TimeLimit::Plus("seconds", Duration::MAX);
    assert_eq!(endless.wait_for(&params), Duration::MAX);
}

#[derive(Clone, Debug, PartialEq)]
enum Own {
    Plain,
    Exit(Option<Value>),
}

impl ErrorCode for Own {
    fn code(&self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Exit(_) => "exit",
        }
    }

    fn details(&self) -> Option<Value> {
        match self {
            Self::Plain => None,
            Self::Exit(details) => details.clone(),
        }
    }
}

impl ReadBack for Own {
    fn from_wire(code: &str, details: Option<Value>) -> Option<Self> {
        match code {
            "plain" => Some(Self::Plain),
            "exit" => Some(Self::Exit(details)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Outcome {
    outcome: String,
}

#[test]
fn spec_contract_025_details_beside_any_reason() {
    let read = |code, details| WithDetails::<Own, Outcome>::from_wire(code, details);
    let outcome = json!({ "outcome": "kept" });

    let beside = read("plain", Some(outcome.clone())).unwrap();
    assert_eq!(beside.code(), "plain");
    assert_eq!(beside.details(), Some(outcome.clone()));

    let own = read("exit", Some(json!({ "status": 3 }))).unwrap();
    assert_eq!(own.beside, None);
    assert_eq!(own.details(), Some(json!({ "status": 3 })));

    assert_eq!(read("plain", None).unwrap().details(), None);

    let shared = read("unavailable", Some(outcome.clone())).unwrap();
    assert_eq!(shared.reason, Reason::Shared(SharedRefusal::Unavailable));
    assert_eq!(shared.details(), Some(outcome.clone()));
    assert_eq!(read("busy", None), None);
    assert_eq!(read("another", Some(outcome)), None);
}

#[test]
fn shared_schema_embeds_meta_and_shared_defs() {
    let schema = nessa_product_values::schema::shared_schema();
    assert_eq!(schema["$id"], "nessa://protocol/product/v1");
    let shared: Value =
        serde_json::from_str(nessa_product_values::schema::SHARED_SCHEMA_JSON).unwrap();
    let expected_defs = shared["$defs"].as_object().unwrap();
    let assembled_defs = schema["$defs"].as_object().unwrap();
    assert!(!expected_defs.is_empty());
    for key in expected_defs.keys() {
        assert!(assembled_defs.contains_key(key), "missing shared def {key}");
    }
}

#[test]
fn area_schema_merges_shared_and_area_defs() {
    let area_json = r#"{"$defs":{"SyntheticAreaShape":{"type":"object"}}}"#;
    let schema = nessa_product_values::schema::area_schema("synthetic", area_json);
    let defs = schema["$defs"].as_object().unwrap();
    assert!(defs.contains_key("SyntheticAreaShape"));
    let shared: Value =
        serde_json::from_str(nessa_product_values::schema::SHARED_SCHEMA_JSON).unwrap();
    for key in shared["$defs"].as_object().unwrap().keys() {
        assert!(defs.contains_key(key), "missing shared def {key}");
    }
}

#[test]
#[should_panic(expected = "duplicate schema.$defs key `DupShape` in area `second`")]
fn assemble_schema_panics_on_duplicate_def() {
    let first = r#"{"$defs":{"DupShape":{"type":"string"}}}"#;
    let second = r#"{"$defs":{"DupShape":{"type":"integer"}}}"#;
    let _ = nessa_product_values::schema::assemble_schema(&[("first", first), ("second", second)]);
}

#[test]
fn assemble_manifest_merges_meta_shared_and_areas() {
    let first = r#"{"methods":{"alpha.get":{}},"events":{"alpha.changed":{}}}"#;
    let second = r#"{"methods":{"beta.set":{}},"events":{"beta.changed":{}}}"#;
    let manifest =
        nessa_product_values::schema::assemble_manifest(&[("first", first), ("second", second)]);
    assert_eq!(manifest["version"], 1);
    assert!(manifest["methods"]
        .as_object()
        .unwrap()
        .contains_key("alpha.get"));
    assert!(manifest["methods"]
        .as_object()
        .unwrap()
        .contains_key("beta.set"));
    assert!(manifest["events"]
        .as_object()
        .unwrap()
        .contains_key("alpha.changed"));
    assert!(manifest["events"]
        .as_object()
        .unwrap()
        .contains_key("beta.changed"));
}

#[test]
#[should_panic(expected = "duplicate manifest.methods key `dup.get` in area `second`")]
fn assemble_manifest_panics_on_duplicate_method() {
    let first = r#"{"methods":{"dup.get":{}},"events":{}}"#;
    let second = r#"{"methods":{"dup.get":{}},"events":{}}"#;
    let _ =
        nessa_product_values::schema::assemble_manifest(&[("first", first), ("second", second)]);
}

#[test]
#[should_panic(expected = "duplicate manifest.events key `dup.event` in area `second`")]
fn assemble_manifest_panics_on_duplicate_event() {
    let first = r#"{"methods":{},"events":{"dup.event":{}}}"#;
    let second = r#"{"methods":{},"events":{"dup.event":{}}}"#;
    let _ =
        nessa_product_values::schema::assemble_manifest(&[("first", first), ("second", second)]);
}

#[test]
fn assemble_surface_catalog_concatenates_areas_in_order() {
    let first = r#"{"methods":[{"name":"a.one"}],"excluded":[{"method":"a.skip"}]}"#;
    let second = r#"{"methods":[{"name":"b.two"}],"excluded":[{"method":"b.skip"}]}"#;
    let catalog = nessa_product_values::schema::assemble_surface_catalog(&[
        ("first", first),
        ("second", second),
    ]);
    assert_eq!(
        catalog,
        json!({
            "methods": [{"name": "a.one"}, {"name": "b.two"}],
            "excluded": [{"method": "a.skip"}, {"method": "b.skip"}]
        })
    );
}

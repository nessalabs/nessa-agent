use nessa_cloud_contract::{MOST_PARCEL_PARTS, MOST_PARCEL_PART_BYTES};
use serde_json::Value;

#[test]
fn a_parcel_is_bounded_as_the_contract_says() {
    let contract: Value = serde_json::from_str(include_str!("../generated/openapi.json")).unwrap();
    let schemas = &contract["components"]["schemas"];
    let parts = &schemas["NewParcel"]["properties"]["parts"]["maxItems"];
    let bytes = &schemas["ParcelPart"]["properties"]["bytes"]["maximum"];
    assert_eq!(parts.as_u64(), Some(MOST_PARCEL_PARTS));
    assert_eq!(bytes.as_u64(), Some(MOST_PARCEL_PART_BYTES));
}

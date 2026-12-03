//! The product schema publishes the identifier limit this crate enforces, so a
//! client that builds a principal id reads the same limit.
use nessa_auth::domain::{PrincipalId, MAX_IDENTIFIER_BYTES};

#[test]
fn the_schema_publishes_the_principal_id_limit_this_crate_enforces() {
    let schema: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../protocol/product/v1.json"
    )))
    .unwrap();
    let published = schema["$defs"]["ProductPrincipal"]["properties"]["id"]["x-utf8MaxBytes"]
        .as_u64()
        .unwrap();
    assert_eq!(published, MAX_IDENTIFIER_BYTES as u64);
    let most = "é".repeat(MAX_IDENTIFIER_BYTES / 2);
    assert!(PrincipalId::new(most.clone()).is_ok());
    assert!(PrincipalId::new(format!("{most}x")).is_err());
}

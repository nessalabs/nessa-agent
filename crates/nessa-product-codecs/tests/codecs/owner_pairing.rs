use nessa_auth_ports::application::dto::CredentialGrantDto;
use serde_json::json;

use super::*;

#[test]
fn spec_contract_024_a_kept_grant_is_said_unchanged() {
    let grant = json!({ "action": "a", "resource": { "organizationId": "o", "id": "r" } });
    let read: CredentialGrantDto = serde_json::from_value(grant.clone()).unwrap();
    let kept = Grant::try_from(read).unwrap();
    assert_eq!(serde_json::to_value(product_grant(&kept)).unwrap(), grant);
}

use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};

use super::*;

fn read<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

fn said(value: impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

#[test]
fn spec_contract_024_a_credential_crosses_unchanged() {
    for kind in ["human", "integration", "agent", "gateway"] {
        for principal in [
            json!({ "id": "p", "kind": kind }),
            json!({ "id": "p", "kind": kind, "displayName": "Ada" }),
        ] {
            assert_eq!(said(principal_input(read(&principal))), principal);
        }
    }
    for role in ["admin", "member"] {
        for state in ["active", "disabled"] {
            let membership = json!({
                "id": "m", "principalId": "p", "organizationId": "o", "role": role, "state": state,
            });
            assert_eq!(said(membership_input(read(&membership))), membership);
        }
    }
    let grant = json!({ "action": "a", "resource": { "organizationId": "o", "id": "r" } });
    assert_eq!(said(grant_input(read(&grant))), grant);
    for (expires, revoked) in [(json!(9), json!(null)), (json!(null), json!(7))] {
        let held = json!({
            "id": "c", "principalId": "p", "organizationId": "o", "audienceId": "g",
            "issuedAt": 3, "expiresAt": expires, "revokedAt": revoked, "grants": [grant],
        });
        let told = json!({
            "id": "c", "principalId": "p", "organizationId": "o", "audienceId": "g",
            "issuedAtSeconds": 3, "expiresAtSeconds": expires, "revokedAtSeconds": revoked,
            "grants": [grant],
        });
        assert_eq!(said(credential_metadata(read(&held))), told);
    }
}

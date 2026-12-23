use std::collections::HashSet;

use nessa_product_values::{Applied, ErrorCode, NoParams, ProductLane, SharedRefusal};
use serde_json::{from_value, json};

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
    assert_eq!(spelled(SharedRefusal::NotAllowed), "forbidden");
    assert_eq!(spelled(SharedRefusal::NotSignedIn), "unauthorized");
    assert_eq!(spelled(SharedRefusal::TooLarge), "response_too_large");
    assert_eq!(spelled(SharedRefusal::Busy), "temporarily_unavailable");
    assert_eq!(
        spelled(SharedRefusal::Unavailable),
        "temporarily_unavailable"
    );
    assert_eq!(spelled(SharedRefusal::NotSupported), "method_unavailable");
    assert_eq!(spelled(SharedRefusal::RevisionMoved), "revision_conflict");
    assert_eq!(spelled(SharedRefusal::RequestReused), "request_reused");
    assert_eq!(SharedRefusal::ALL.len(), 9);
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

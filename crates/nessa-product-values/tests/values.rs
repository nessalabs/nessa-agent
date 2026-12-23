use std::collections::HashSet;
use std::time::Duration;

use nessa_product_values::{
    Applied, ErrorCode, NoParams, ProductLane, SharedRefusal, TimeLimit, ORDINARY_TIME_LIMIT,
    TRAVEL_TIME,
};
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
    assert_eq!(spelled(SharedRefusal::NotSupported), "unknown_method");
    assert_eq!(
        spelled(SharedRefusal::RevisionMoved { revision: 7 }),
        "revision_conflict"
    );
    assert_eq!(spelled(SharedRefusal::RequestReused), "request_reused");
    assert_eq!(SharedRefusal::CODES.len(), 8);
}

#[test]
fn spec_contract_017_a_moved_revision_says_the_new_one() {
    let moved = SharedRefusal::RevisionMoved { revision: 7 };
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

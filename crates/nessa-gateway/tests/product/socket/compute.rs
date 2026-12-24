use super::*;

#[tokio::test]
async fn spec_compute_020_only_who_manages_the_gateway_rents_machines() {
    let grants = &nessa_types::permissions::person_and(&[]);
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() =
        snapshot_with(MembershipRole::Admin, MembershipStatus::Active, grants);
    let session = authenticate(&state).await;
    let methods: Vec<&str> = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|method| method.starts_with("compute."))
        .collect();
    assert_eq!(methods.len(), 14);
    for method in methods {
        assert_eq!(
            code_of(dispatch(&state, &session, request("1", method)).await),
            "not_allowed",
            "{method}"
        );
        let takes_a_key =
            ["computeAccounts.connect", "computeAccounts.disconnect"].contains(&method);
        let right = ProductMethod::parse(method).unwrap().right();
        assert_eq!(right.is_none(), takes_a_key, "{method}");
    }
}

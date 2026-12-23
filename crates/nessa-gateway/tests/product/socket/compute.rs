use super::*;

#[tokio::test]
async fn spec_compute_020_only_who_manages_the_gateway_rents_machines() {
    let grants = &nessa_types::permissions::work_and(&["server.read", "conversation.read"]);
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() =
        snapshot_with(MembershipRole::Admin, MembershipStatus::Active, grants);
    let session = authenticate(&state).await;
    let methods: Vec<&str> = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|method| method.starts_with("compute."))
        .collect();
    assert_eq!(methods.len(), 13);
    for method in methods {
        assert_eq!(code_of(dispatch(&state, &session, request("1", method)).await), "forbidden", "{method}");
        assert!(ProductMethod::parse(method).unwrap().right().is_none());
    }
}

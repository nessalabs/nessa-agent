use super::*;

#[tokio::test]
async fn spec_sim_011_only_who_manages_the_gateway_uses_a_simulator() {
    let grants = &nessa_types::permissions::person_and(&[]);
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() =
        snapshot_with(MembershipRole::Admin, MembershipStatus::Active, grants);
    let session = authenticate(&state).await;
    let methods: Vec<ProductMethod> = ProductMethod::ALL
        .iter()
        .copied()
        .filter(|method| method.as_str().starts_with("simulators."))
        .collect();
    assert_eq!(methods.len(), 18);
    for method in methods {
        let asked = request("1", method.as_str());
        let refused = code_of(dispatch(&state, &session, asked).await);
        assert_eq!(refused, "not_allowed", "{}", method.as_str());
        let access = method.right().unwrap().access;
        let reads = ["simulators.list", "simulators.getScreen", "simulators.getPicture", "simulators.watch", "simulators.getLook"].contains(&method.as_str());
        assert_eq!(access == nessa_types::app_rights::AppRightAccess::Read, reads, "{}", method.as_str());
    }
}

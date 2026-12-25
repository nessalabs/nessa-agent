use super::*;

#[tokio::test]
async fn spec_threadkey_006_only_who_manages_machines_touches_keys() {
    let everything_else: Vec<&str> = ProductMethod::ALL
        .iter()
        .filter_map(|method| method.grant())
        .filter(|grant| *grant != "machines.manage")
        .collect();
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &everything_else,
    );
    let session = authenticate(&state).await;
    for method in [
        "awayKeys.list",
        "awayKeys.set",
        "awayKeys.delete",
        "awayKeys.lend",
    ] {
        assert_eq!(
            code_of(dispatch(&state, &session, request("1", method)).await),
            "not_allowed",
            "{method}"
        );
        assert_eq!(
            ProductMethod::parse(method).unwrap().right(),
            None,
            "{method}"
        );
    }
}

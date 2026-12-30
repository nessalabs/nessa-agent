use super::*;

#[tokio::test]
async fn spec_namedsecret_007_only_who_manages_the_account_touches_named_keys() {
    let everything_else: Vec<&str> = ProductMethod::ALL
        .iter()
        .filter_map(|method| method.grant())
        .filter(|grant| *grant != "account.manage")
        .collect();
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &everything_else,
    );
    let session = authenticate(&state).await;
    for method in [
        "secrets.list",
        "secrets.set",
        "secrets.lend",
        "secrets.replace",
        "secrets.revoke",
        "secrets.delete",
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

use nessa_aws_setup::domain::{
    is_profile_name, ACCOUNT_DIGITS, IDENTITY_MAX_BYTES, PROFILE_NAME_MAX_BYTES, REGION_MAX_BYTES,
    REGION_MIN_BYTES,
};

#[test]
fn spec_awsdep_012_a_listed_profile_can_be_opened_from_every_surface() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../protocol/product/v1.json")).unwrap();
    let defs = &schema["$defs"];
    for owner in ["AwsProfile", "AwsSetupBeginParams"] {
        let fields = &defs[owner]["properties"];
        let name = &fields[if owner == "AwsProfile" {
            "name"
        } else {
            "profile"
        }];
        assert_eq!(name["minLength"].as_u64(), Some(1));
        assert_eq!(
            name["maxLength"].as_u64(),
            Some(PROFILE_NAME_MAX_BYTES as u64)
        );
        assert_eq!(
            fields["region"]["minLength"].as_u64(),
            Some(REGION_MIN_BYTES as u64)
        );
        assert_eq!(
            fields["region"]["maxLength"].as_u64(),
            Some(REGION_MAX_BYTES as u64)
        );
    }
    let longest = "p".repeat(PROFILE_NAME_MAX_BYTES);
    assert!(is_profile_name(&longest));
    assert!(!is_profile_name(&format!("{longest}p")));
    let known = &defs["AwsProfile"]["properties"];
    for (field, shortest, longest) in [
        ("account", ACCOUNT_DIGITS, ACCOUNT_DIGITS),
        ("identity", 1, IDENTITY_MAX_BYTES),
    ] {
        assert_eq!(
            known[field]["minLength"].as_u64(),
            Some(shortest as u64),
            "{field}"
        );
        assert_eq!(
            known[field]["maxLength"].as_u64(),
            Some(longest as u64),
            "{field}"
        );
    }
}

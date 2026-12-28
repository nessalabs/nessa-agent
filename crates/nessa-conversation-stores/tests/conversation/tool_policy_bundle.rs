use super::bundle::{Bundle, POLICY_FILES, SCHEMA};

#[test]
fn every_checked_in_policy_has_a_unique_id() {
    let bundle = Bundle::load().expect("the checked-in bundle validates");
    let mut ids: Vec<String> = bundle
        .policies()
        .policies()
        .map(|policy| policy.id().to_string())
        .collect();
    ids.sort();
    assert_eq!(
        ids,
        [
            "app.message_full_access",
            "app.message_trusted_app",
            "app.other_server",
            "app.other_server_tool",
            "app.own_server",
            "app.visible_tool",
            "tool.edits",
            "tool.helper",
            "tool.owner",
            "tool.preset.all",
            "tool.preset.ask_everything",
            "tool.reads",
        ]
    );
    for file in POLICY_FILES {
        assert!(
            Bundle::from_sources(SCHEMA, &[file, file]).is_err(),
            "{file}"
        );
    }
}

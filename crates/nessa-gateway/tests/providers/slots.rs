use super::*;

fn link() -> SlotLink {
    SlotLink {
        registration: "github".to_owned(),
        grant: "github:1".to_owned(),
        scope: "repository-1".to_owned(),
        handle: "I_1".to_owned(),
        version: "v1".to_owned(),
        content: json!({
            "kind": "issue", "title": "T", "body": "", "workflow": {"state": "todo", "native": "open", "labels": []},
            "assignees": [], "comments": [], "reviewHandles": [], "url": null,
            "reactions": []
        }),
        native: json!({"labels": ["bug"]}),
    }
}

#[test]
fn a_slot_input_names_only_its_own_issue() {
    let input = slot_input(SlotName::IssueDetails, &link());
    assert!(input.is_some(), "{:?}", input);
    let input = input.unwrap_or_default();
    let mut keys: Vec<_> = input
        .as_object()
        .into_iter()
        .flat_map(|o| o.keys())
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        ["content", "handle", "native", "scope", "slot", "version"]
    );
}

#[test]
fn a_link_the_contract_does_not_allow_makes_no_input() {
    let mut bad = link();
    bad.native = json!("not an object");
    assert_eq!(slot_input(SlotName::IssueDetails, &bad), None);
    let mut bad = link();
    bad.content = json!({"kind": "issue"});
    assert_eq!(slot_input(SlotName::IssueDetails, &bad), None);
}

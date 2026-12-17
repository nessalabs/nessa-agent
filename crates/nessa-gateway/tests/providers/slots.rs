use super::*;

fn link() -> SlotLink {
    SlotLink {
        registration: "github".to_owned(),
        grant: "github:1".to_owned(),
        scope: "repository-1".to_owned(),
        handle: "I_1".to_owned(),
        version: "v1".to_owned(),
    }
}

fn page() -> SlotPage {
    SlotPage {
        uri: "ui://github/issue-details".to_owned(),
        html: "<p>extras</p>".to_owned(),
        prefers_border: None,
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
    let input = slot_input(SlotName::IssueDetails, &link(), &page());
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
    let mut bad = page();
    bad.native = json!("not an object");
    assert_eq!(slot_input(SlotName::IssueDetails, &link(), &bad), None);
    let mut bad = page();
    bad.content = json!({"kind": "issue"});
    assert_eq!(slot_input(SlotName::IssueDetails, &link(), &bad), None);
}

#[test]
fn the_page_bound_is_the_published_one() {
    let product: Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
    let html = &product["$defs"]["IssueSlotPage"]["properties"]["html"];
    assert_eq!(html["x-utf8MaxBytes"].as_u64(), Some(MAX_PAGE_BYTES as u64));
}

#[test]
fn an_ended_connection_opens_and_holds_no_page() {
    use crate::providers::slot_pages::{OpenedPage, SlotPages};
    let page = OpenedPage {
        owner: Owner::person(
            nessa_auth::domain::OrganizationId::new("acme").unwrap(),
            PrincipalId::new("p").unwrap(),
        ),
        project: ProjectId::new("project").unwrap(),
        issue: IssueId::new("issue").unwrap(),
        slot: SlotName::IssueDetails,
        source_version: 1,
        issue_version: 1,
        grant: "github:1".to_owned(),
        version: "v1".to_owned(),
    };
    let mut pages = SlotPages::default();
    assert!(pages.open("a".to_owned(), page.clone()).is_ok());
    pages.end();
    assert!(pages.get("a").is_none());
    assert!(pages.open("b".to_owned(), page).is_err());
}

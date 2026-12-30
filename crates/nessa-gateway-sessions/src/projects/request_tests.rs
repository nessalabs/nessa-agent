use nessa_auth_ports::domain::PrincipalId;
use nessa_conversation::domain::ChannelId;
use serde_json::json;

use super::*;

const ROOT: &str = if cfg!(windows) { "C:" } else { "" };

fn params(value: serde_json::Value) -> ProjectsCreateParams {
    serde_json::from_value(value).unwrap()
}

#[test]
fn spec_sessarea_061_a_create_reads_into_a_channel_request_with_ask_by_default() {
    let request = project(&params(json!({
        "requestId": "r1",
        "name": "  design-review ",
        "agent": "builder",
        "model": "test-model",
        "notes": "Check every export.",
        "resources": [format!("{ROOT}/work/brand-kit"), format!("{ROOT}/work/tokens.json")]
    })))
    .unwrap();
    assert_eq!(request.name.as_str(), "design-review");
    assert_eq!(request.folder, None);
    assert_eq!(request.defaults.agent, AgentId::parse("builder").unwrap());
    assert_eq!(request.defaults.mode, ConversationApprovalMode::Ask);
    assert_eq!(request.resources.paths().len(), 2);
    let chosen = project(&params(json!({
        "requestId": "r1", "name": "x", "agent": "writer", "model": "m",
        "folder": format!("{ROOT}/work/repo"), "approvalMode": "full"
    })))
    .unwrap();
    assert_eq!(chosen.folder.unwrap().as_str(), format!("{ROOT}/work/repo"));
    assert_eq!(chosen.defaults.mode, ConversationApprovalMode::Full);
}

#[test]
fn spec_sessarea_062_a_create_that_is_not_a_channel_is_refused_before_the_service() {
    for refused in [
        json!({"requestId": "r", "name": " ", "agent": "builder", "model": "m"}),
        json!({"requestId": "r", "name": "x", "agent": "No Body", "model": "m"}),
        json!({"requestId": "r", "name": "x", "agent": "builder", "model": "m", "folder": "relative"}),
        json!({"requestId": "r", "name": "x", "agent": "builder", "model": "m", "resources": [format!("{ROOT}/a"), format!("{ROOT}/a")]}),
        json!({"requestId": "r", "name": "x", "agent": "builder", "model": "m", "notes": "bell\u{7}"}),
    ] {
        assert!(project(&params(refused.clone())).is_none(), "{refused}");
    }
    assert!(serde_json::from_value::<ProjectsCreateParams>(
        json!({"requestId": "r", "name": "x", "agent": "builder", "model": "m", "threadPlacement": "local"})
    )
    .is_err());
}

#[test]
fn spec_sessarea_063_a_home_or_a_root_that_is_not_one_is_refused_before_the_service() {
    let box_id = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
    let read = |value: serde_json::Value| twin(&serde_json::from_value::<WireTwin>(value).unwrap());
    assert!(read(json!({ "box": box_id, "project": "ch_bbbbbbbbbb" })).is_some());
    for refused in [
        json!({ "box": box_id.to_uppercase(), "project": "ch_bbbbbbbbbb" }),
        json!({ "box": "box", "project": "ch_bbbbbbbbbb" }),
        json!({ "box": box_id, "project": "default" }),
    ] {
        assert!(read(refused.clone()).is_none(), "{refused}");
    }
    let rooted = |twin_of: serde_json::Value| {
        project(&params(json!({
            "requestId": "r", "name": "x", "agent": "builder", "model": "m", "twinOf": twin_of
        })))
    };
    assert_eq!(
        rooted(json!({ "gateway": "gw_mac", "project": "default" }))
            .unwrap()
            .twin_of,
        Some(TwinOf::new("gw_mac", ChannelId::default_channel()).unwrap())
    );
    assert!(rooted(json!({ "gateway": "gw\nmac", "project": "default" })).is_none());
    assert!(rooted(json!({ "gateway": "g".repeat(201), "project": "default" })).is_none());
}

#[test]
fn spec_sessarea_061_an_owner_and_a_repository_are_read_or_refused() {
    let organization = nessa_auth_ports::domain::OrganizationId::new("org").unwrap();
    let whose = Owner::person(organization, PrincipalId::new("person").unwrap());
    let named = |kind: &str| WorkOwner {
        kind: kind.to_owned(),
        id: "id".to_owned(),
    };
    assert_eq!(owner(&whose, None), Some(whose.clone()));
    let read = |kind| owner(&whose, Some(&named(kind)));
    assert_eq!(read("group").unwrap().subject().kind(), "group");
    assert_eq!(read("person").unwrap().subject().id(), "id");
    assert_eq!(read("robot"), None);

    let source = |value| serde_json::from_value::<IssueSource>(value).unwrap();
    let read = |value| repository(Some(&source(value)));
    assert!(matches!(repository(None), Some(None)));
    assert!(matches!(read(json!({ "kind": "nessa" })), Some(None)));
    let github = read(json!({ "kind": "github", "repository": "acme/app" }));
    assert_eq!(github.unwrap().unwrap().to_string(), "acme/app");
    for refused in [
        json!({ "kind": "github" }),
        json!({ "kind": "github", "repository": "none" }),
        json!({ "kind": "nessa", "repository": "acme/app" }),
        json!({ "kind": "other" }),
    ] {
        assert!(read(refused.clone()).is_none(), "{refused}");
    }
}

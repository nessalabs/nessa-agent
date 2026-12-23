//! What an app's session admits, before any handler is asked.
use super::*;
use nessa_protocol::product::generated::action_for_method;
use serde_json::json;

fn frame(method: &str, params: Value) -> RequestFrame {
    let mut frame: RequestFrame =
        serde_json::from_value(json!({ "type": "req", "id": "1", "method": method, "params": {} }))
            .unwrap();
    frame.params = params;
    frame
}

/// The app dispatcher routes only conversation methods; which of them an
/// app may call is the `app_call.*` policies' (tested in `nessa-auth`).
#[test]
fn an_app_is_routed_only_conversation_own_project_issue_save_and_tab_methods() {
    for method in APP_METHODS {
        if method.starts_with("issue.") {
            assert!(
                ["issue.create", "issue.list", "issue.read"].contains(&method),
                "PLUGIN-009: {method}"
            );
            assert!(action_for_method(method).is_some(), "{method}");
            continue;
        }
        if ["artifact.save", "tab.open"].contains(&method) {
            assert_eq!(action_for_method(method), Some("conversation.write"));
            continue;
        }
        if method.starts_with("record.") || method == "reference.open" {
            assert!(action_for_method(method).is_some(), "{method}");
            continue;
        }
        assert!(method.starts_with("conversation."), "{method}");
        // Each is a real Product method the conversation handler answers.
        assert_eq!(
            action_for_method(method),
            Some("conversation.write"),
            "{method}"
        );
    }
    for method in [
        "apps.installed",
        "apps.issueCredential",
        "credential.list",
        "conversation.delete",
        "issue.update",
        "issue.comment",
        "conversation.answer",
        "conversation.setApprovalMode",
        "conversation.subscribe",
        "terminal.open",
        "workspace.publish",
    ] {
        assert!(!APP_METHODS.contains(&method), "{method}");
    }
}

#[test]
fn spec_projdef_003_an_app_cannot_set_a_projects_agent_and_model() {
    assert!(!APP_METHODS.contains(&"channel.setDefaults"));
    assert_eq!(
        action_for_method("channel.setDefaults"),
        Some("conversation.write")
    );
}

/// A request's asks are named for policy (`app_call.shape`, which refuses
/// each of them, is tested in `nessa-auth`); only decoding and the `auto`
/// default are decided here.
#[test]
fn a_new_conversation_runs_in_auto_and_names_what_else_it_asks_for() {
    let mut asked = frame(
        "conversation.create",
        json!({ "conversationId": "c", "requestId": "r" }),
    );
    assert_eq!(asks(&mut asked, None), Ok(vec![]));
    assert_eq!(asked.params["approvalMode"], "auto");

    let mut ask = frame(
        "conversation.create",
        json!({ "conversationId": "c", "requestId": "r", "approvalMode": "ask" }),
    );
    assert_eq!(asks(&mut ask, None), Ok(vec![]));
    assert_eq!(ask.params["approvalMode"], "ask");

    for (params, named) in [
        (
            json!({ "conversationId": "c", "requestId": "r", "approvalMode": "full" }),
            vec![AppCallAsk::FullAccess],
        ),
        (
            json!({ "conversationId": "c", "requestId": "r", "channelId": "owner-channel" }),
            vec![AppCallAsk::Channel],
        ),
        (
            json!({ "conversationId": "c", "requestId": "r", "environment": "box" }),
            vec![AppCallAsk::Environment],
        ),
    ] {
        let mut asked = frame("conversation.create", params.clone());
        assert_eq!(asks(&mut asked, None), Ok(named), "{params}");
    }
    let mut own = frame(
        "conversation.create",
        json!({ "conversationId": "c", "requestId": "r", "channelId": "ch_aaaaaaaaaa" }),
    );
    assert_eq!(
        asks(&mut own, Some("ch_aaaaaaaaaa")),
        Ok(vec![AppCallAsk::OwnProject]),
        "PLUGIN-009: a chat in the app's own project is named as such"
    );
    let mut other = frame(
        "conversation.create",
        json!({ "conversationId": "c", "requestId": "r", "channelId": "ch_bbbbbbbbbb" }),
    );
    assert_eq!(
        asks(&mut other, Some("ch_aaaaaaaaaa")),
        Ok(vec![AppCallAsk::Channel])
    );
    // Params that do not decode are not the policy's to judge.
    let mut broken = frame("conversation.create", json!({ "approvalMode": 7 }));
    assert_eq!(asks(&mut broken, None), Err("invalid_request"));
}

#[test]
fn spec_plugin_009_an_issue_call_naming_another_project_asks_for_it() {
    for method in ["issue.create", "issue.list", "issue.read"] {
        let mut other = frame(method, json!({ "projectId": "ch_bbbbbbbbbb" }));
        assert_eq!(
            asks(&mut other, Some("ch_aaaaaaaaaa")),
            Ok(vec![AppCallAsk::OtherProject]),
            "{method}"
        );
        let mut own = frame(method, json!({ "projectId": "ch_aaaaaaaaaa" }));
        assert_eq!(
            asks(&mut own, Some("ch_aaaaaaaaaa")),
            Ok(vec![AppCallAsk::OwnProject]),
            "{method}"
        );
        let mut unnamed = frame(method, json!({}));
        assert_eq!(
            asks(&mut unnamed, Some("ch_aaaaaaaaaa")),
            Ok(vec![AppCallAsk::OwnProject]),
            "{method}"
        );
    }
}

#[test]
fn spec_plugin_003_an_issue_asking_for_a_lead_says_so() {
    let start = json!({ "projectId": "ch_aaaaaaaaaa", "title": "Help", "startLead": {} });
    let mut own = frame("issue.create", start.clone());
    assert_eq!(
        asks(&mut own, Some("ch_aaaaaaaaaa")),
        Ok(vec![AppCallAsk::OwnProject, AppCallAsk::StartLead])
    );
    let mut other = frame("issue.create", start);
    assert_eq!(
        asks(&mut other, Some("ch_bbbbbbbbbb")),
        Ok(vec![AppCallAsk::OtherProject, AppCallAsk::StartLead])
    );
    let mut plain = frame(
        "issue.create",
        json!({ "projectId": "ch_aaaaaaaaaa", "title": "Help" }),
    );
    assert_eq!(
        asks(&mut plain, Some("ch_aaaaaaaaaa")),
        Ok(vec![AppCallAsk::OwnProject])
    );
}

#[test]
fn spec_plugin_003_a_save_asks_for_the_project_it_names() {
    let save = |project: &str| {
        json!({
            "projectId": project,
            "requestId": "save-1",
            "name": "Cells.md",
            "mediaType": "text/markdown",
            "content": "# Cells"
        })
    };
    assert!(APP_METHODS.contains(&"artifact.save"));
    let mut own = frame("artifact.save", save("ch_aaaaaaaaaa"));
    assert_eq!(
        asks(&mut own, Some("ch_aaaaaaaaaa")),
        Ok(vec![AppCallAsk::OwnProject])
    );
    let mut other = frame("artifact.save", save("ch_bbbbbbbbbb"));
    assert_eq!(
        asks(&mut other, Some("ch_aaaaaaaaaa")),
        Ok(vec![AppCallAsk::OtherProject])
    );
    let mut none = frame("artifact.save", save("ch_aaaaaaaaaa"));
    assert_eq!(asks(&mut none, None), Ok(vec![AppCallAsk::Channel]));
}

#[test]
fn a_message_that_links_files_says_so() {
    let base = json!({
        "conversationId": "c", "requestId": "r", "executionId": "e",
        "text": "hi", "attachments": [], "files": [],
    });
    assert_eq!(
        asks(&mut frame("conversation.send", base.clone()), None),
        Ok(vec![])
    );
    let mut linked = base.clone();
    linked["files"] = json!([{ "path": "/etc/passwd" }]);
    assert_eq!(
        asks(&mut frame("conversation.send", linked), None),
        Ok(vec![AppCallAsk::LinkedFiles])
    );
    let mut uploaded = base;
    uploaded["uploads"] = json!([{ "uploadId": "u" }]);
    assert_eq!(
        asks(&mut frame("conversation.steer", uploaded), None),
        Ok(vec![AppCallAsk::LinkedFiles])
    );
}

#[test]
fn spec_appchats_005_a_change_refused_as_not_there_is_a_refusal_and_a_read_is_not() {
    for code in [
        "conversation_not_found",
        "conversation_deleted",
        "channel_not_found",
        "capabilities_refused",
        "app_limit_reached",
        "revoked",
    ] {
        let response = nothing_done("1", code);
        for method in [
            "conversation.create",
            "conversation.fork",
            "conversation.stop",
            "conversation.send",
            "conversation.steer",
        ] {
            assert!(refused_a_change(method, &response), "{method} {code}");
        }
        for method in ["conversation.read", "conversation.list"] {
            assert!(!refused_a_change(method, &response), "{method} {code}");
        }
    }
    let away = nothing_done("1", "unavailable");
    assert!(!refused_a_change("conversation.send", &away));
}

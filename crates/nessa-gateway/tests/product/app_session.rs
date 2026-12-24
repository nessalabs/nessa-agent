//! What an app's session admits, before any handler is asked.
use super::*;
use crate::product::method_list::action_for_method;
use crate::product::socket::failure;
use serde_json::json;

fn refused_a_change(method: &str, response: &OutgoingMessage) -> bool {
    refusal(response).is_some_and(|code| refuses_a_change(method, code))
}

fn frame(method: &str, params: Value) -> RequestFrame {
    let mut frame: RequestFrame =
        serde_json::from_value(json!({ "type": "req", "id": "1", "method": method, "params": {} }))
            .unwrap();
    frame.params = params;
    frame
}

#[test]
fn spec_appright_001_every_method_open_to_an_app_is_a_real_product_method() {
    let open: Vec<_> = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|method| right_of(method).is_some())
        .collect();
    assert_eq!(open.len(), 102);
    for method in open {
        assert!(action_for_method(method).is_some(), "{method}");
    }
}

#[test]
fn spec_appright_001_what_is_the_persons_alone_has_no_right() {
    for method in [
        "apps.installed",
        "apps.issueCredential",
        "apps.setPermission",
        "credential.list",
        "conversation.delete",
        "conversation.answer",
        "conversation.setApprovalMode",
        "conversation.followView",
        "issue.update",
        "issue.comment",
        "terminal.setResumeSettings",
        "voice.saveKey",
        "voice.forgetKey",
        "workspace.publish",
        "owner.transfer",
        "channel.setHome",
        "channel.folderSeed",
        "rule.change",
        "agents.follow",
        "agentAccount.list",
        "agentAccount.setKey",
        "awayKey.list",
        "awayKey.save",
        "awayKey.forget",
        "awayKey.lend",
        "modelAccount.setKey",
        "agent37.save",
    ] {
        assert!(action_for_method(method).is_some(), "{method}");
        assert_eq!(right_of(method), None, "{method}");
    }
    assert_eq!(right_of("no.such"), None);
}

#[test]
fn spec_appright_001_the_persons_nessa_cloud_and_folders_are_open_to_no_app() {
    let closed = [
        "accountKey.",
        "copies.",
        "doc.",
        "folder.",
        "nessaCloud.",
        "page.",
    ];
    let methods: Vec<_> = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|method| {
            closed.iter().any(|prefix| method.starts_with(prefix))
                || [
                    "artifact.create",
                    "artifact.rename",
                    "artifact.move",
                    "artifact.link",
                    "artifact.unlink",
                    "artifact.chats",
                    "artifact.follow",
                ]
                .contains(method)
        })
        .collect();
    assert!(methods.len() > closed.len() + 7, "{methods:?}");
    for method in methods {
        assert_eq!(right_of(method), None, "{method}");
    }
}

fn asked(frame: &mut RequestFrame, own_project: Option<&str>) -> Result<Asked, &'static str> {
    let right = right_of(&frame.method).expect("a method open to plugins");
    super::asked(frame, right, own_project)
}

#[test]
fn spec_appright_015_what_takes_or_answers_a_credential_has_no_right() {
    let closed = [
        "agent37.",
        "apps.",
        "auth.",
        "boat.",
        "browser.",
        "cloud.aws.",
        "cloud.boxes.create",
        "cloud.boxes.ensure",
        "compute.connect",
        "compute.disconnect",
        "credential.",
        "pairing.",
        "phone.",
        "remote.add",
        "remote.credential",
        "server.drain",
        "server.reopen",
        "session.",
        "vault.",
    ];
    for name in closed {
        let mut found = ProductMethod::ALL
            .iter()
            .map(|method| method.as_str())
            .filter(|method| method.starts_with(name))
            .peekable();
        assert!(found.peek().is_some(), "{name}");
        for method in found {
            assert_eq!(right_of(method), None, "{method}");
        }
    }
}

#[test]
fn spec_appright_015_a_refused_change_names_the_computer_it_was_for() {
    for (method, params) in [
        ("remote.remove", json!({ "id": "far" })),
        ("cloud.choose", json!({ "cloud": "far" })),
        ("cloud.boxes.wake", json!({ "boxId": "far" })),
        ("cloud.boxes.sleep", json!({ "boxId": "far" })),
        (
            "cloud.boxes.rename",
            json!({ "boxId": "far", "name": "near" }),
        ),
        ("cloud.boxes.delete", json!({ "boxId": "far" })),
    ] {
        assert_eq!(
            target(&frame(method, params)).as_deref(),
            Some("far"),
            "{method}"
        );
    }
}

#[test]
fn spec_appright_007_what_has_no_own_part_is_asked_for_everywhere() {
    for method in [
        "usage.summary",
        "modelUsage.list",
        "budget.list",
        "budget.set",
        "budget.remove",
        "workspace.read",
        "workspace.arrange",
        "workspace.closePane",
        "server.health",
        "server.reach",
        "server.activity",
        "voice.status",
        "terminal.list",
        "terminal.read",
        "terminal.open",
        "terminal.input",
        "terminal.close",
        "terminal.rename",
        "devices.list",
        "remote.list",
        "remote.remove",
        "cloud.read",
        "cloud.choose",
        "cloud.boxes.list",
        "cloud.boxes.wake",
        "cloud.boxes.sleep",
        "cloud.boxes.rename",
        "cloud.boxes.delete",
    ] {
        assert_eq!(
            asked(&mut frame(method, json!({})), Some("ch_aaaaaaaaaa")),
            everywhere(&[]),
            "{method}"
        );
    }
    for method in ["conversation.list", "record.list", "reference.open"] {
        assert_eq!(
            asked(&mut frame(method, json!({})), None),
            own(&[]),
            "{method}"
        );
    }
}

fn own(asks: &[AppCallAsk]) -> Result<Asked, &'static str> {
    Ok(Asked {
        reach: AppRightReach::Own,
        asks: asks.to_vec(),
    })
}

fn everywhere(asks: &[AppCallAsk]) -> Result<Asked, &'static str> {
    Ok(Asked {
        reach: AppRightReach::Everywhere,
        asks: asks.to_vec(),
    })
}

#[test]
fn spec_appright_011_changing_an_agent_reaches_everywhere_and_seeing_one_does_not() {
    for method in ["agents.list", "agents.describe", "agents.runtimeStatus"] {
        assert_eq!(asked(&mut frame(method, json!({})), None), own(&[]));
    }
    for method in [
        "agents.setEnabled",
        "agents.setExecutablePath",
        "agents.setLaunchSource",
        "agents.applyLaunchSources",
        "agents.setNativeHooks",
        "agents.recheckRuntimes",
    ] {
        let mut request = frame(method, json!({ "agent": "codex" }));
        assert_eq!(
            asked(&mut request, Some("ch_aaaaaaaaaa")),
            everywhere(&[]),
            "{method}"
        );
        assert_eq!(target(&request).as_deref(), Some("codex"));
    }
}

#[test]
fn spec_appright_012_a_call_names_its_own_project_or_asks_for_everywhere() {
    for method in [
        "channel.setCoordinator",
        "channel.setDefaults",
        "channel.folderPack",
        "channel.folderRead",
        "channel.icon",
        "project.rules",
    ] {
        let key = if method == "project.rules" {
            "projectId"
        } else {
            "channelId"
        };
        let naming = |project: &str| frame(method, json!({ key: project }));
        assert_eq!(
            asked(&mut naming("ch_aaaaaaaaaa"), Some("ch_aaaaaaaaaa")),
            own(&[]),
            "{method}"
        );
        assert_eq!(
            target(&naming("ch_aaaaaaaaaa")).as_deref(),
            Some("ch_aaaaaaaaaa"),
            "{method}"
        );
        for (project, own_project) in [
            ("ch_bbbbbbbbbb", Some("ch_aaaaaaaaaa")),
            ("default", Some("ch_aaaaaaaaaa")),
            ("ch_aaaaaaaaaa", None),
        ] {
            assert_eq!(
                asked(&mut naming(project), own_project),
                everywhere(&[]),
                "{method} {project}"
            );
        }
        assert_eq!(
            asked(&mut frame(method, json!({})), None),
            everywhere(&[]),
            "{method}"
        );
    }
    let new = json!({ "requestId": "r", "name": "New", "agent": "claude", "model": "m" });
    let mut create = frame("channel.create", new.clone());
    assert_eq!(target(&create).as_deref(), Some("New"));
    assert_eq!(asked(&mut create, Some("ch_aaaaaaaaaa")), everywhere(&[]));
    let mut full = new;
    full["approvalMode"] = json!("full");
    assert_eq!(
        asked(&mut frame("channel.create", full), None),
        everywhere(&[AppCallAsk::FullAccess])
    );
    for method in ["channel.list", "changes.read", "changes.guide.set"] {
        let mut request = frame(method, json!({ "conversationId": "c" }));
        assert_eq!(asked(&mut request, None), own(&[]), "{method}");
    }
}

#[test]
fn spec_appright_012_a_refused_project_change_is_a_refusal_and_a_read_is_not() {
    for code in [
        "conversation_not_found",
        "channel_folder_not_a_directory",
        "channel_folder_not_found",
        "channel_folder_refused",
        "channel_folder_too_large",
        "channel_limit_reached",
        "channel_request_conflict",
        "channel_resource_not_found",
        "owner_required",
    ] {
        let response = failure("1", code);
        assert!(refused_a_change("channel.create", &response), "{code}");
        assert!(refused_a_change("changes.guide.set", &response), "{code}");
        assert!(!refused_a_change("channel.icon", &response), "{code}");
    }
}

/// A request's asks are named for policy (`app_call.shape`, which refuses
/// each of them, is tested in `nessa-auth`); only decoding and the `auto`
/// default are decided here.
#[test]
fn a_new_conversation_runs_in_auto_and_names_what_else_it_asks_for() {
    let mut request = frame(
        "conversation.create",
        json!({ "conversationId": "c", "requestId": "r" }),
    );
    assert_eq!(asked(&mut request, None), own(&[]));
    assert_eq!(request.params["approvalMode"], "auto");

    let mut ask = frame(
        "conversation.create",
        json!({ "conversationId": "c", "requestId": "r", "approvalMode": "ask" }),
    );
    assert_eq!(asked(&mut ask, None), own(&[]));
    assert_eq!(ask.params["approvalMode"], "ask");

    for (params, named) in [
        (
            json!({ "conversationId": "c", "requestId": "r", "approvalMode": "full" }),
            own(&[AppCallAsk::FullAccess]),
        ),
        (
            json!({ "conversationId": "c", "requestId": "r", "channelId": "owner-channel" }),
            everywhere(&[]),
        ),
        (
            json!({ "conversationId": "c", "requestId": "r", "environment": "box" }),
            own(&[AppCallAsk::Environment]),
        ),
    ] {
        let mut request = frame("conversation.create", params.clone());
        assert_eq!(asked(&mut request, None), named, "{params}");
    }
    let mut inside = frame(
        "conversation.create",
        json!({ "conversationId": "c", "requestId": "r", "channelId": "ch_aaaaaaaaaa" }),
    );
    assert_eq!(
        asked(&mut inside, Some("ch_aaaaaaaaaa")),
        own(&[]),
        "PLUGIN-009: a chat in the app's own project is named as such"
    );
    let mut other = frame(
        "conversation.create",
        json!({ "conversationId": "c", "requestId": "r", "channelId": "ch_bbbbbbbbbb" }),
    );
    assert_eq!(asked(&mut other, Some("ch_aaaaaaaaaa")), everywhere(&[]));
    // Params that do not decode are not the policy's to judge.
    let mut broken = frame("conversation.create", json!({ "approvalMode": 7 }));
    assert_eq!(asked(&mut broken, None), Err("invalid_request"));
}

#[test]
fn spec_plugin_009_an_issue_call_naming_another_project_asks_for_it() {
    for method in ["issue.create", "issue.list", "issue.read"] {
        let mut other = frame(method, json!({ "projectId": "ch_bbbbbbbbbb" }));
        assert_eq!(
            asked(&mut other, Some("ch_aaaaaaaaaa")),
            everywhere(&[]),
            "{method}"
        );
        let mut inside = frame(method, json!({ "projectId": "ch_aaaaaaaaaa" }));
        assert_eq!(
            asked(&mut inside, Some("ch_aaaaaaaaaa")),
            own(&[]),
            "{method}"
        );
        let mut unnamed = frame(method, json!({}));
        assert_eq!(
            asked(&mut unnamed, Some("ch_aaaaaaaaaa")),
            own(&[]),
            "{method}"
        );
    }
}

#[test]
fn spec_plugin_003_an_issue_asking_for_a_lead_says_so() {
    let start = json!({ "projectId": "ch_aaaaaaaaaa", "title": "Help", "startLead": {} });
    let mut inside = frame("issue.create", start.clone());
    assert_eq!(
        asked(&mut inside, Some("ch_aaaaaaaaaa")),
        own(&[AppCallAsk::StartLead])
    );
    let mut other = frame("issue.create", start);
    assert_eq!(
        asked(&mut other, Some("ch_bbbbbbbbbb")),
        everywhere(&[AppCallAsk::StartLead])
    );
    let mut plain = frame(
        "issue.create",
        json!({ "projectId": "ch_aaaaaaaaaa", "title": "Help" }),
    );
    assert_eq!(asked(&mut plain, Some("ch_aaaaaaaaaa")), own(&[]));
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
    let mut inside = frame("artifact.save", save("ch_aaaaaaaaaa"));
    assert_eq!(asked(&mut inside, Some("ch_aaaaaaaaaa")), own(&[]));
    let mut other = frame("artifact.save", save("ch_bbbbbbbbbb"));
    assert_eq!(
        asked(&mut other, Some("ch_aaaaaaaaaa")),
        everywhere(&[AppCallAsk::StartChat])
    );
    let mut none = frame("artifact.save", save("ch_aaaaaaaaaa"));
    assert_eq!(asked(&mut none, None), everywhere(&[AppCallAsk::StartChat]));
}

#[test]
fn a_message_that_links_files_says_so() {
    let base = json!({
        "conversationId": "c", "requestId": "r", "executionId": "e",
        "text": "hi", "attachments": [], "files": [],
    });
    assert_eq!(
        asked(&mut frame("conversation.send", base.clone()), None),
        own(&[])
    );
    let mut linked = base.clone();
    linked["files"] = json!([{ "path": "/etc/passwd" }]);
    assert_eq!(
        asked(&mut frame("conversation.send", linked), None),
        own(&[AppCallAsk::LinkedFiles])
    );
    let mut uploaded = base;
    uploaded["uploads"] = json!([{ "uploadId": "u" }]);
    assert_eq!(
        asked(&mut frame("conversation.steer", uploaded), None),
        own(&[AppCallAsk::LinkedFiles])
    );
}

#[test]
fn spec_appchats_005_a_change_refused_as_not_there_is_a_refusal_and_a_read_is_not() {
    for code in [
        "conversation_not_found",
        "conversation_deleted",
        "artifact_not_found",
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
            "artifact.revise",
            "artifact.delete",
            "artifact.comment",
            "artifact.reply",
            "artifact.resolve",
            "attachment.begin",
        ] {
            assert!(refused_a_change(method, &response), "{method} {code}");
        }
        for method in ["conversation.read", "conversation.list", "artifact.read"] {
            assert!(!refused_a_change(method, &response), "{method} {code}");
        }
    }
    let away = nothing_done("1", "unavailable");
    assert!(!refused_a_change("conversation.send", &away));
}

#[test]
fn spec_appright_011_a_refused_agent_change_is_a_refusal_and_a_failure_is_not() {
    for code in [
        "agent_executable_invalid",
        "agent_runtime_managed",
        "launch_changed",
        "not_a_catalog_agent",
        "rate_limited",
    ] {
        let response = failure("1", code);
        for method in [
            "agents.setExecutablePath",
            "agents.setEnabled",
            "agents.setLaunchSource",
            "agents.recheckRuntimes",
        ] {
            assert!(refused_a_change(method, &response), "{method} {code}");
        }
        assert!(!refused_a_change("agents.runtimeStatus", &response));
        assert!(!refused_a_change("conversation.send", &response));
    }
    for code in ["temporarily_unavailable", "invalid_request"] {
        assert!(!refused_a_change("agents.setEnabled", &failure("1", code)));
    }
}

#[test]
fn spec_appright_015_a_change_a_computer_or_box_refuses_is_journaled() {
    for (method, code) in [
        ("remote.remove", "remote_not_found"),
        ("cloud.boxes.delete", "cloud_box_not_found"),
        ("cloud.boxes.sleep", "cloud_box_active_work"),
        ("cloud.boxes.wake", "vault_locked"),
        ("cloud.choose", "cloud_not_configured"),
    ] {
        let response = failure("1", code);
        assert!(refused_a_change(method, &response), "{method} {code}");
        assert!(!refused_a_change("cloud.read", &response), "{code}");
    }
}

#[test]
fn spec_appright_016_a_share_refused_for_its_work_or_its_person_is_journaled() {
    let share = |method: &str| {
        serde_json::from_value::<RequestFrame>(serde_json::json!({
            "type": "req", "id": "1", "method": method,
            "params": { "resource": { "kind": "conversation", "id": "chat-1" } },
        }))
        .unwrap()
    };
    for method in ["share.grant", "share.revoke"] {
        assert_eq!(target(&share(method)).as_deref(), Some("chat-1"));
        for code in ["share_not_found", "share_subject_not_found"] {
            assert!(
                refused_a_change(method, &failure("1", code)),
                "{method} {code}"
            );
        }
    }
    assert!(!refused_a_change(
        "share.list",
        &failure("1", "share_not_found")
    ));
}

#[test]
fn spec_appright_017_a_terminal_change_names_the_terminal_or_where_it_starts() {
    let id = "t_1";
    for (method, params, named) in [
        (
            "terminal.input",
            json!({ "terminalId": id, "data": "bHM=" }),
            Some(id),
        ),
        ("terminal.close", json!({ "terminalId": id }), Some(id)),
        (
            "terminal.rename",
            json!({ "terminalId": id, "title": "x" }),
            Some(id),
        ),
        (
            "terminal.open",
            json!({ "conversationId": "c", "command": "ls" }),
            Some("c"),
        ),
        ("terminal.open", json!({ "channelId": "ch" }), Some("ch")),
        ("terminal.open", json!({}), None),
    ] {
        assert_eq!(target(&frame(method, params)).as_deref(), named, "{method}");
        assert!(super::keeps_each_call(method));
    }
    for method in ["terminal.list", "terminal.read", "conversation.send"] {
        assert!(!super::keeps_each_call(method), "{method}");
    }
    let opened = crate::product::socket::success("1", &json!({ "terminal": { "terminalId": id } }));
    assert_eq!(
        super::opened_terminal("terminal.open", &opened).as_deref(),
        Some(id)
    );
    assert_eq!(super::opened_terminal("terminal.rename", &opened), None);
    for method in ["terminal.attach", "terminal.setResumeSettings"] {
        assert_eq!(right_of(method), None, "{method}");
    }
}

#[test]
fn spec_appright_018_a_call_says_it_starts_one() {
    let mut call = frame("voice.startCall", json!({ "conversationId": "c" }));
    assert_eq!(
        asked(&mut call, Some("ch_aaaaaaaaaa")),
        everywhere(&[AppCallAsk::StartCall])
    );
    for place in [json!("decisions"), json!(null)] {
        let mut call = frame("voice.startCall", json!({ "place": place }));
        assert_eq!(
            asked(&mut call, None),
            everywhere(&[AppCallAsk::StartCall, AppCallAsk::DecisionsCall])
        );
    }
}

#[test]
fn spec_appright_019_a_refused_change_names_the_machines_it_was_for() {
    let group = json!({ "cloud": "boat", "group": "far" });
    for method in ["compute.start", "compute.stop", "compute.run"] {
        assert_eq!(
            target(&frame(method, group.clone())).as_deref(),
            Some("boat:far"),
            "{method}"
        );
        let response = failure("1", "compute_not_found");
        assert!(refused_a_change(method, &response), "{method}");
        assert!(!refused_a_change("compute.group", &response));
    }
    let listed = frame("compute.groups", json!({ "cloud": "boat" }));
    assert_eq!(target(&listed).as_deref(), Some("boat"));
}

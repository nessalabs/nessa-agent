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
    assert_eq!(open.len(), 173);
    for method in open {
        assert!(action_for_method(method).is_some(), "{method}");
    }
}

#[test]
fn spec_appright_001_what_is_the_persons_alone_has_no_right() {
    for method in [
        "plugins.list",
        "plugins.issueCredential",
        "plugins.setPermission",
        "credentials.list",
        "sessions.delete",
        "reviews.answer",
        "sessions.setApprovalMode",
        "grants.follow",
        "issues.getGithub",
        "issues.setSource",
        "sessions.addNote",
        "terminals.setResumeSettings",
        "worktrees.setSetup",
        "worktrees.remove",
        "worktrees.restore",
        "sessions.answerSetup",
        "voice.setKey",
        "voice.deleteKey",
        "window.publish",
        "owners.set",
        "projects.setHome",
        "projects.writeFolderPack",
        "projects.changeRule",
        "agentAccounts.list",
        "agentAccounts.setKey",
        "awayKeys.list",
        "awayKeys.set",
        "awayKeys.delete",
        "awayKeys.lend",
        "modelKeys.set",
        "agent37.connect",
    ] {
        assert!(action_for_method(method).is_some(), "{method}");
        assert_eq!(right_of(method), None, "{method}");
    }
    assert_eq!(right_of("no.such"), None);
}

#[test]
fn spec_appright_001_the_persons_nessa_cloud_and_folders_are_open_to_no_app() {
    let closed = [
        "cloudDevices.",
        "copies.",
        "docs.",
        "folders.",
        "cloud.",
        "pages.",
    ];
    let methods: Vec<_> = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|method| {
            closed.iter().any(|prefix| method.starts_with(prefix))
                || [
                    "artifacts.createBlank",
                    "artifacts.rename",
                    "artifacts.move",
                    "artifacts.linkSession",
                    "artifacts.unlinkSession",
                    "artifacts.listSessions",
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
        "plugins.",
        "boat.",
        "awsSetup.",
        "awsSignIn.",
        "boxes.create",
        "boxes.ensure",
        "computeAccounts.connect",
        "computeAccounts.disconnect",
        "connection.",
        "credentials.",
        "pairings.",
        "phones.",
        "remoteGateways.add",
        "remoteGateways.getCredential",
        "gateway.drain",
        "gateway.reopen",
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
        ("remoteGateways.remove", json!({ "remoteGatewayId": "far" })),
        ("boxes.setProvider", json!({ "cloud": "far" })),
        ("boxes.wake", json!({ "boxId": "far" })),
        ("boxes.sleep", json!({ "boxId": "far" })),
        ("boxes.rename", json!({ "boxId": "far", "name": "near" })),
        ("boxes.delete", json!({ "boxId": "far" })),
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
        "usage.getSummary",
        "usage.listModelRequests",
        "budgets.list",
        "budgets.set",
        "budgets.delete",
        "window.get",
        "window.arrange",
        "window.closePane",
        "gateway.getHealth",
        "gateway.getReach",
        "gateway.getActivity",
        "voice.getStatus",
        "terminals.list",
        "terminals.getText",
        "terminals.open",
        "terminals.write",
        "terminals.close",
        "terminals.rename",
        "machines.getOverview",
        "remoteGateways.list",
        "remoteGateways.remove",
        "boxes.getProvider",
        "boxes.setProvider",
        "worktrees.getSettings",
        "worktrees.setSettings",
        "worktrees.listSetups",
        "worktrees.list",
        "worktrees.getContents",
        "boxes.list",
        "boxes.wake",
        "boxes.sleep",
        "boxes.rename",
        "boxes.delete",
    ] {
        assert_eq!(
            asked(&mut frame(method, json!({})), Some("ch_aaaaaaaaaa")),
            everywhere(&[]),
            "{method}"
        );
    }
    for method in ["sessions.list", "records.list", "window.show"] {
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
    for method in ["agents.list", "agents.listDetails", "agents.listRuntimes"] {
        assert_eq!(asked(&mut frame(method, json!({})), None), own(&[]));
    }
    for method in [
        "agents.setEnabled",
        "agents.setExecutablePath",
        "agents.updateRuntimes",
        "agents.setLaunchSource",
        "agents.applyLaunchSources",
        "agents.setNativeHooks",
        "agents.checkRuntimes",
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
        "projects.setCoordinator",
        "projects.setDefaults",
        "projects.packFolder",
        "projects.readFolderPack",
        "projects.getIcon",
        "projects.listBranches",
        "projectFiles.list",
        "projectFiles.search",
        "projectFiles.read",
        "projectFiles.getBranch",
        "projects.listRules",
    ] {
        let naming = |project: &str| frame(method, json!({ "projectId": project }));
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
    let mut create = frame("projects.create", new.clone());
    assert_eq!(target(&create).as_deref(), Some("New"));
    assert_eq!(asked(&mut create, Some("ch_aaaaaaaaaa")), everywhere(&[]));
    let mut full = new;
    full["approvalMode"] = json!("full");
    assert_eq!(
        asked(&mut frame("projects.create", full), None),
        everywhere(&[AppCallAsk::FullAccess])
    );
    for method in ["projects.list", "changes.list", "changes.setGuide"] {
        let mut request = frame(method, json!({ "sessionId": "c" }));
        assert_eq!(asked(&mut request, None), own(&[]), "{method}");
    }
}

#[test]
fn spec_appright_012_a_refused_project_change_is_a_refusal_and_a_read_is_not() {
    for code in [
        "session_not_found",
        "project_folder_not_a_directory",
        "project_folder_not_found",
        "project_folder_refused",
        "project_folder_too_large",
        "project_limit_reached",
        "request_reused",
        "project_resource_not_found",
        "owner_required",
    ] {
        let response = failure("1", code);
        assert!(refused_a_change("projects.create", &response), "{code}");
        assert!(refused_a_change("changes.setGuide", &response), "{code}");
        assert!(!refused_a_change("projects.getIcon", &response), "{code}");
    }
}

#[test]
fn a_new_conversation_runs_in_auto_and_names_what_else_it_asks_for() {
    let mut request = frame(
        "sessions.create",
        json!({ "sessionId": "c", "requestId": "r" }),
    );
    assert_eq!(asked(&mut request, None), own(&[]));
    assert_eq!(request.params["approvalMode"], "auto");

    let mut ask = frame(
        "sessions.create",
        json!({ "sessionId": "c", "requestId": "r", "approvalMode": "ask" }),
    );
    assert_eq!(asked(&mut ask, None), own(&[]));
    assert_eq!(ask.params["approvalMode"], "ask");

    for (params, named) in [
        (
            json!({ "sessionId": "c", "requestId": "r", "approvalMode": "full" }),
            own(&[AppCallAsk::FullAccess]),
        ),
        (
            json!({ "sessionId": "c", "requestId": "r", "projectId": "owner-channel" }),
            everywhere(&[]),
        ),
        (
            json!({ "sessionId": "c", "requestId": "r", "environment": "box" }),
            own(&[AppCallAsk::Environment]),
        ),
    ] {
        let mut request = frame("sessions.create", params.clone());
        assert_eq!(asked(&mut request, None), named, "{params}");
    }
    let mut inside = frame(
        "sessions.create",
        json!({ "sessionId": "c", "requestId": "r", "projectId": "ch_aaaaaaaaaa" }),
    );
    assert_eq!(
        asked(&mut inside, Some("ch_aaaaaaaaaa")),
        own(&[]),
        "PLUGIN-009: a chat in the app's own project is named as such"
    );
    let mut other = frame(
        "sessions.create",
        json!({ "sessionId": "c", "requestId": "r", "projectId": "ch_bbbbbbbbbb" }),
    );
    assert_eq!(asked(&mut other, Some("ch_aaaaaaaaaa")), everywhere(&[]));
    let mut broken = frame("sessions.create", json!({ "approvalMode": 7 }));
    assert_eq!(asked(&mut broken, None), Err("invalid_request"));
}

#[test]
fn spec_plugin_009_an_issue_call_naming_another_project_asks_for_it() {
    for method in ["issues.create", "issues.list", "issues.get"] {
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
    let mut inside = frame("issues.create", start.clone());
    assert_eq!(
        asked(&mut inside, Some("ch_aaaaaaaaaa")),
        own(&[AppCallAsk::StartLead])
    );
    let mut other = frame("issues.create", start);
    assert_eq!(
        asked(&mut other, Some("ch_bbbbbbbbbb")),
        everywhere(&[AppCallAsk::StartLead])
    );
    let mut plain = frame(
        "issues.create",
        json!({ "projectId": "ch_aaaaaaaaaa", "title": "Help" }),
    );
    assert_eq!(asked(&mut plain, Some("ch_aaaaaaaaaa")), own(&[]));
}

#[test]
fn spec_manage_006_a_call_that_names_a_chat_for_an_issue_says_so() {
    let named = &[AppCallAsk::NamedChat][..];
    for (method, params, asks) in [
        ("issues.create", json!({ "leadSessionId": "c" }), named),
        ("issues.setLead", json!({ "sessionId": "c" }), named),
        ("issues.setLead", json!({ "sessionId": null }), &[]),
        (
            "issues.setLead",
            json!({ "startLead": {} }),
            &[AppCallAsk::StartLead],
        ),
        (
            "issues.setHelper",
            json!({ "sessionId": "c", "helping": true }),
            named,
        ),
        (
            "issues.setHelper",
            json!({ "sessionId": "c", "helping": false }),
            &[],
        ),
    ] {
        assert_eq!(
            asked(&mut frame(method, params.clone()), Some("ch_aaaaaaaaaa")),
            own(asks),
            "{method} {params}"
        );
    }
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
    let mut inside = frame("artifacts.create", save("ch_aaaaaaaaaa"));
    assert_eq!(asked(&mut inside, Some("ch_aaaaaaaaaa")), own(&[]));
    let mut other = frame("artifacts.create", save("ch_bbbbbbbbbb"));
    assert_eq!(
        asked(&mut other, Some("ch_aaaaaaaaaa")),
        everywhere(&[AppCallAsk::StartChat])
    );
    let mut none = frame("artifacts.create", save("ch_aaaaaaaaaa"));
    assert_eq!(asked(&mut none, None), everywhere(&[AppCallAsk::StartChat]));
}

#[test]
fn a_message_that_links_files_says_so() {
    let base = json!({
        "sessionId": "c", "requestId": "r", "turnId": "e",
        "text": "hi", "attachments": [], "files": [],
    });
    assert_eq!(
        asked(&mut frame("sessions.send", base.clone()), None),
        own(&[])
    );
    let mut linked = base.clone();
    linked["files"] = json!([{ "path": "/etc/passwd" }]);
    assert_eq!(
        asked(&mut frame("sessions.send", linked), None),
        own(&[AppCallAsk::LinkedFiles])
    );
    let mut uploaded = base;
    uploaded["uploads"] = json!([{ "uploadId": "u" }]);
    assert_eq!(
        asked(&mut frame("sessions.steer", uploaded), None),
        own(&[AppCallAsk::LinkedFiles])
    );
}

#[test]
fn spec_appchats_005_a_change_refused_as_not_there_is_a_refusal_and_a_read_is_not() {
    for code in [
        "session_not_found",
        "session_deleted",
        "artifact_not_found",
        "project_not_found",
        "capabilities_refused",
        "plugin_limit_reached",
        "revoked",
    ] {
        let response = nothing_done("1", code);
        for method in [
            "sessions.create",
            "sessions.fork",
            "turns.stop",
            "sessions.send",
            "sessions.steer",
            "artifacts.addVersion",
            "artifacts.delete",
            "artifacts.addComment",
            "artifacts.addReply",
            "artifacts.resolveComment",
            "attachments.beginUpload",
        ] {
            assert!(refused_a_change(method, &response), "{method} {code}");
        }
        for method in ["sessions.get", "sessions.list", "artifacts.read"] {
            assert!(!refused_a_change(method, &response), "{method} {code}");
        }
    }
    let away = nothing_done("1", "unavailable");
    assert!(!refused_a_change("sessions.send", &away));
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
            "agents.updateRuntimes",
            "agents.setEnabled",
            "agents.setLaunchSource",
            "agents.checkRuntimes",
        ] {
            assert!(refused_a_change(method, &response), "{method} {code}");
        }
        assert!(!refused_a_change("agents.listRuntimes", &response));
        assert!(!refused_a_change("sessions.send", &response));
    }
    for code in ["busy", "invalid_request"] {
        assert!(!refused_a_change("agents.setEnabled", &failure("1", code)));
    }
}

#[test]
fn spec_appright_015_a_change_a_computer_or_box_refuses_is_journaled() {
    for (method, code) in [
        ("remoteGateways.remove", "remote_not_found"),
        ("boxes.delete", "box_not_found"),
        ("boxes.sleep", "box_active_work"),
        ("boxes.wake", "vault_locked"),
        ("boxes.setProvider", "box_provider_not_connected"),
    ] {
        let response = failure("1", code);
        assert!(refused_a_change(method, &response), "{method} {code}");
        assert!(!refused_a_change("boxes.getProvider", &response), "{code}");
    }
}

#[test]
fn spec_appright_016_a_share_refused_for_its_work_or_its_person_is_journaled() {
    let share = |method: &str| {
        serde_json::from_value::<RequestFrame>(serde_json::json!({
            "type": "req", "id": "1", "method": method,
            "params": { "resource": { "kind": "session", "id": "chat-1" } },
        }))
        .unwrap()
    };
    for method in ["shares.set", "shares.revoke"] {
        assert_eq!(target(&share(method)).as_deref(), Some("chat-1"));
        for code in ["share_not_found", "share_subject_not_found"] {
            assert!(
                refused_a_change(method, &failure("1", code)),
                "{method} {code}"
            );
        }
    }
    assert!(!refused_a_change(
        "shares.list",
        &failure("1", "share_not_found")
    ));
}

#[test]
fn spec_appright_017_a_terminal_change_names_the_terminal_or_where_it_starts() {
    let id = "t_1";
    for (method, params, named) in [
        (
            "terminals.write",
            json!({ "terminalId": id, "data": "bHM=" }),
            Some(id),
        ),
        ("terminals.close", json!({ "terminalId": id }), Some(id)),
        (
            "terminals.rename",
            json!({ "terminalId": id, "title": "x" }),
            Some(id),
        ),
        (
            "terminals.open",
            json!({ "sessionId": "c", "command": "ls" }),
            Some("c"),
        ),
        ("terminals.open", json!({ "projectId": "ch" }), Some("ch")),
        ("terminals.open", json!({}), None),
    ] {
        assert_eq!(target(&frame(method, params)).as_deref(), named, "{method}");
        assert!(super::keeps_each_call(method));
    }
    for method in ["terminals.list", "terminals.getText", "sessions.send"] {
        assert!(!super::keeps_each_call(method), "{method}");
    }
    let opened = crate::product::socket::success("1", &json!({ "terminal": { "terminalId": id } }));
    assert_eq!(
        super::opened_terminal("terminals.open", &opened).as_deref(),
        Some(id)
    );
    assert_eq!(super::opened_terminal("terminals.rename", &opened), None);
    for method in ["terminals.attach", "terminals.setResumeSettings"] {
        assert_eq!(right_of(method), None, "{method}");
    }
}

#[test]
fn spec_appright_018_a_call_says_it_starts_one() {
    let mut call = frame("voice.startCall", json!({ "sessionId": "c" }));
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
    for method in [
        "computeGroups.start",
        "computeGroups.stop",
        "computeGroups.runScript",
    ] {
        assert_eq!(
            target(&frame(method, group.clone())).as_deref(),
            Some("boat:far"),
            "{method}"
        );
        let response = failure("1", "compute_not_found");
        assert!(refused_a_change(method, &response), "{method}");
        assert!(!refused_a_change("computeGroups.get", &response));
    }
    let listed = frame("computeGroups.list", json!({ "cloud": "boat" }));
    assert_eq!(target(&listed).as_deref(), Some("boat"));
}

#[test]
fn spec_appright_021_a_refused_change_names_the_simulator_it_was_for() {
    let params = json!({ "simulatorId": "A1" });
    for method in ["simulators.start", "simulators.tap", "simulators.getScreen"] {
        let named = target(&frame(method, params.clone()));
        assert_eq!(named.as_deref(), Some("A1"), "{method}");
    }
    for code in [
        "simulators_not_ready",
        "simulator_not_found",
        "simulator_off",
        "simulator_element_gone",
        "simulator_touch_off",
    ] {
        let response = failure("1", code);
        assert!(refused_a_change("simulators.tap", &response), "{code}");
        assert!(!refused_a_change("simulators.getScreen", &response));
    }
}

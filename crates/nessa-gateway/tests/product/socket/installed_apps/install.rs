use super::*;

#[test]
fn every_apps_method_but_the_transfer_read_is_admitted_as_plugins_manage() {
    for method in [
        "plugins.createStarter",
        "plugins.review",
        "plugins.install",
        "plugins.list",
        "plugins.getPackage",
        "plugins.setPinned",
        "plugins.uninstall",
        "plugins.listTrusted",
        "plugins.revokeTrust",
        "plugins.beginTransfer",
        "plugins.writeTransfer",
    ] {
        assert_eq!(
            crate::product::method_list::action_for_method(method),
            Some("plugins.manage"),
            "{method}"
        );
    }
    assert_eq!(
        crate::product::method_list::action_for_method("plugins.readTransfer"),
        Some("plugins.read")
    );
}

#[tokio::test]
async fn apps_set_mounted_validates_request_id_and_round_trips_mount_state() {
    let (state, session, _kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with(
                    "1",
                    "plugins.setPinned",
                    json!({ "requestId": "", "pluginId": "notes", "sidebar": true })
                )
            )
            .await
        ),
        "invalid_request"
    );
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with(
                    "2",
                    "plugins.setPinned",
                    json!({ "requestId": "x".repeat(257), "pluginId": "notes", "sidebar": true })
                )
            )
            .await
        ),
        "invalid_request"
    );
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with(
                    "3",
                    "plugins.setPinned",
                    json!({ "requestId": "m1", "pluginId": "notes", "sidebar": true })
                )
            )
            .await
        ),
        "plugin_not_installed"
    );
    let started = payload(
        dispatch(
            &state,
            &session,
            with(
                "4",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    );
    let _ = payload(
        dispatch(
            &state,
            &session,
            with(
                "5",
                "plugins.install",
                json!({
                    "requestId": "i1",
                    "package": started["package"],
                    "reviewedDigest": started["review"]["digest"]
                }),
            ),
        )
        .await,
    );
    let pinned = payload(
        dispatch(
            &state,
            &session,
            with(
                "6",
                "plugins.setPinned",
                json!({ "requestId": "m2", "pluginId": "notes", "sidebar": true }),
            ),
        )
        .await,
    );
    assert_eq!(pinned["plugin"]["mountedSidebar"], json!(true));
    let listed = payload(dispatch(&state, &session, request("7", "plugins.list")).await);
    assert_eq!(listed["items"][0]["mountedSidebar"], json!(true));
    let unpinned = payload(
        dispatch(
            &state,
            &session,
            with(
                "8",
                "plugins.setPinned",
                json!({ "requestId": "m3", "pluginId": "notes", "sidebar": false }),
            ),
        )
        .await,
    );
    assert!(unpinned["plugin"].get("mountedSidebar").is_none());
}

#[tokio::test]
async fn without_a_store_every_method_says_it_is_not_configured() {
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::MANAGE,
    );
    let session = authenticate(&state).await;
    let state = connected(state);
    assert_eq!(
        code_of(dispatch(&state, &session, request("1", "plugins.list")).await),
        "not_supported"
    );
}

#[tokio::test]
async fn a_caller_without_plugins_manage_installs_nothing() {
    let (state, session, kept, _folder) =
        owner(&owner_without("plugins.manage"), MembershipRole::Admin).await;
    let starter = with(
        "1",
        "plugins.createStarter",
        json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
    );
    assert_eq!(
        code_of(dispatch(&state, &session, starter).await),
        "not_allowed"
    );
    let install = with(
        "2",
        "plugins.install",
        json!({
            "requestId": "r1",
            "package": { "manifest": "e30=", "assets": [] },
            "reviewedDigest": "a".repeat(64),
        }),
    );
    assert_eq!(
        code_of(dispatch(&state, &session, install).await),
        "not_allowed"
    );
    assert!(kept.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_dynamic_starter_names_its_server_and_what_it_asks_for() {
    let (state, session, _kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    let made = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0", "server": "bun" }),
            ),
        )
        .await,
    );
    assert_eq!(
        made["review"]["server"],
        json!({ "entry": "server/main.mjs", "runtime": "bun" })
    );
    assert_eq!(
        made["review"]["requestedCapabilities"],
        json!(["sessions.change"])
    );
    let reviewed = payload(
        dispatch(
            &state,
            &session,
            with("2", "plugins.review", json!({ "package": made["package"] })),
        )
        .await,
    );
    assert_eq!(reviewed, made["review"]);
    let plain = payload(
        dispatch(
            &state,
            &session,
            with(
                "3",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    );
    assert!(plain["review"].get("server").is_none());
    let unknown = with(
        "4",
        "plugins.createStarter",
        json!({ "pluginId": "notes", "packageVersion": "1.0.0", "server": "deno" }),
    );
    assert_eq!(
        code_of(dispatch(&state, &session, unknown).await),
        "invalid_request"
    );
}

#[tokio::test]
async fn the_owner_installs_the_reviewed_package_reads_it_back_and_removes_it() {
    let (state, session, kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    let made = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    );
    let package = made["package"].clone();
    let digest = made["review"]["digest"].as_str().unwrap().to_owned();
    let reviewed = payload(
        dispatch(
            &state,
            &session,
            with("2", "plugins.review", json!({ "package": package })),
        )
        .await,
    );
    assert_eq!(reviewed, made["review"]);

    let stale = with(
        "3",
        "plugins.install",
        json!({ "requestId": "r0", "package": package, "reviewedDigest": "0".repeat(64) }),
    );
    assert_eq!(
        code_of(dispatch(&state, &session, stale).await),
        "plugin_review_stale"
    );
    assert!(kept.0.lock().unwrap().is_empty());

    let installed = payload(
        dispatch(
            &state,
            &session,
            with(
                "4",
                "plugins.install",
                json!({ "requestId": "r1", "package": package, "reviewedDigest": digest }),
            ),
        )
        .await,
    );
    assert_eq!(
        installed,
        json!({ "requestId": "r1", "plugin": {
            "pluginId": "notes",
            "packageVersion": "1.0.0",
            "digest": digest,
            "views": [{ "id": "main", "places": ["pane"], "opens": "here" }],
            "commands": [],
            "setup": { "step": "live", "trust": "local" },
        } })
    );
    assert_eq!(
        payload(dispatch(&state, &session, request("5", "plugins.list")).await),
        json!({ "items": [{
            "pluginId": "notes",
            "packageVersion": "1.0.0",
            "digest": digest,
            "views": [{ "id": "main", "places": ["pane"], "opens": "here" }],
            "commands": [],
            "sessions": 0,
            "running": 0,
            "setup": { "step": "live", "trust": "local" },
        }] })
    );
    let read = payload(
        dispatch(
            &state,
            &session,
            with("6", "plugins.getPackage", json!({ "pluginId": "notes" })),
        )
        .await,
    );
    assert_eq!(
        read["package"], package,
        "the bytes read are the bytes reviewed"
    );
    assert_eq!(read["review"]["digest"], digest.as_str());

    let removed = payload(
        dispatch(
            &state,
            &session,
            with(
                "7",
                "plugins.uninstall",
                json!({ "requestId": "u1", "pluginId": "notes" }),
            ),
        )
        .await,
    );
    assert_eq!(removed, json!({ "requestId": "u1", "pluginId": "notes" }));
    assert_eq!(
        payload(dispatch(&state, &session, request("8", "plugins.list")).await),
        json!({ "items": [] })
    );
    assert_eq!(kept.0.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn spec_plugcmd_001_commands_are_listed_once_setup_has_finished() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use nessa_apps_core::setup::SetupStep;
    use nessa_types::app_identity::ExtensionAppId;

    let (state, session, _kept, folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    let mut package = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    )["package"]
        .take();
    let mut manifest: Value = serde_json::from_slice(
        &STANDARD
            .decode(package["manifest"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    let commands = json!([
        { "id": "side-chat", "title": "Start side chat", "on": ["session"], "view": "main" },
        { "id": "quiz", "title": "Quiz me", "on": ["session"], "view": "main" },
    ]);
    manifest["commands"] = commands.clone();
    package["manifest"] = json!(STANDARD.encode(serde_json::to_vec(&manifest).unwrap()));
    let reviewed = payload(
        dispatch(
            &state,
            &session,
            with("2", "plugins.review", json!({ "package": package })),
        )
        .await,
    );
    let install = with(
        "3",
        "plugins.install",
        json!({
            "requestId": "r1",
            "package": package,
            "reviewedDigest": reviewed["digest"],
        }),
    );
    let installed = payload(dispatch(&state, &session, install).await);
    assert_eq!(installed["plugin"]["commands"], commands);

    let app = ExtensionAppId::new("notes").unwrap();
    let mut store = SqliteAppStore::open(&folder.path().join("private/apps.sqlite3")).unwrap();
    let install_id = store.setup(&app).unwrap().unwrap().install_id;
    let (conversations, _, _, _) = crate::conversation_test_support::fixture(
        crate::conversation::application::ConversationLimits::default(),
    );
    let state = connected(
        state
            .without_apps
            .with_conversations(Arc::new(conversations)),
    );
    for (step, listed) in [(SetupStep::Project, json!([])), (SetupStep::Live, commands)] {
        store.record_step(&app, &install_id, step, None).unwrap();
        let answer = payload(dispatch(&state, &session, request("4", "plugins.list")).await);
        assert_eq!(answer["items"][0]["commands"], listed, "{answer}");
    }
}

#[tokio::test]
async fn spec_plugin_013_an_unfinished_setup_is_listed_at_its_recorded_step() {
    use crate::conversation::application::ConversationLimits;
    use nessa_apps_core::setup::SetupStep;
    use nessa_types::app_identity::ExtensionAppId;

    let (state, session, _kept, folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    let made = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "notes", "packageVersion": "1.0.0" }),
            ),
        )
        .await,
    );
    let install = with(
        "2",
        "plugins.install",
        json!({
            "requestId": "r1",
            "package": made["package"],
            "reviewedDigest": made["review"]["digest"],
        }),
    );
    payload(dispatch(&state, &session, install).await);
    let mounted = with(
        "3",
        "plugins.setPinned",
        json!({ "requestId": "m1", "pluginId": "notes", "sidebar": true }),
    );
    payload(dispatch(&state, &session, mounted).await);

    let (conversations, _, _, _) =
        crate::conversation_test_support::fixture(ConversationLimits::default());
    let state = connected(
        state
            .without_apps
            .with_conversations(Arc::new(conversations)),
    );
    let app = ExtensionAppId::new("notes").unwrap();
    let mut store = SqliteAppStore::open(&folder.path().join("private/apps.sqlite3")).unwrap();
    let install_id = store.setup(&app).unwrap().unwrap().install_id;
    for (step, project, listed, sidebar) in [
        (SetupStep::Row, None, "row", Value::Null),
        (
            SetupStep::Project,
            Some("project-1"),
            "project",
            Value::Null,
        ),
        (SetupStep::Live, None, "live", json!(true)),
    ] {
        store
            .record_step(&app, &install_id, step, project.map(str::to_owned))
            .unwrap();
        let answer =
            payload(dispatch(&state, &session, with("4", "plugins.list", json!({}))).await);
        let entry = &answer["items"][0];
        assert_eq!(entry["setup"]["step"], listed, "{answer}");
        assert_eq!(entry["mountedSidebar"], sidebar, "{answer}");
        let offered = entry["views"].as_array().unwrap().len();
        assert_eq!(offered, usize::from(step == SetupStep::Live), "{answer}");
    }
}

#[test]
fn spec_apppane_001_the_schema_carries_the_bounds_a_view_is_checked_against() {
    use nessa_types::app_identity::{AppViewId, MAX_APP_VIEW_ID_BYTES};
    let schema: Value = serde_json::from_str(
        nessa_product_values::schema::V1_JSON,
    )
    .unwrap();
    let view = &schema["$defs"]["PluginView"]["properties"];
    let shown = &schema["$defs"]["WorkspacePluginView"]["properties"]["view"];
    assert_eq!(
        view["title"]["maxLength"],
        nessa_app_package::MAX_VIEW_TITLE_CHARS
    );
    for id in [&view["id"], shown] {
        assert_eq!(id["maxLength"], MAX_APP_VIEW_ID_BYTES, "{id}");
        assert_eq!(id["pattern"], "^[a-z0-9][a-z0-9_-]*$", "{id}");
    }
    for (id, parses) in [
        ("a", true),
        ("0-_", true),
        ("-a", false),
        ("A", false),
        ("a.b", false),
    ] {
        assert_eq!(AppViewId::new(id).is_ok(), parses, "{id}");
    }
}

#[test]
fn spec_plugcmd_001_the_schema_carries_the_bounds_a_command_is_checked_against() {
    let schema: Value = serde_json::from_str(
        nessa_product_values::schema::V1_JSON,
    )
    .unwrap();
    let view = &schema["$defs"]["PluginView"]["properties"];
    let command = &schema["$defs"]["PluginCommand"]["properties"];
    for (checked, against) in [("id", "id"), ("view", "id"), ("title", "title")] {
        for bound in ["maxLength", "pattern"] {
            assert_eq!(command[checked][bound], view[against][bound], "{checked}");
        }
    }
}

#[test]
fn spec_lent_001_the_schema_carries_the_bounds_a_tool_is_checked_against() {
    use nessa_app_package::{
        MAX_TOOLS, MAX_TOOL_DESCRIPTION_CHARS, MAX_TOOL_NAME_BYTES, MAX_VIEWS,
    };
    let schema: Value = serde_json::from_str(
        nessa_product_values::schema::V1_JSON,
    )
    .unwrap();
    let tool = &schema["$defs"]["PluginTool"]["properties"];
    let tools = &schema["$defs"]["PluginReview"]["properties"]["tools"];
    assert_eq!(tool["name"]["maxLength"], MAX_TOOL_NAME_BYTES);
    assert_eq!(tool["description"]["maxLength"], MAX_TOOL_DESCRIPTION_CHARS);
    assert_eq!(tools["maxItems"], MAX_TOOLS * MAX_VIEWS + MAX_TOOLS);
}

#[tokio::test]
async fn a_page_past_one_frame_goes_in_parts_and_installs_only_as_reviewed() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let (state, session, _kept, _folder) =
        owner(&nessa_types::permissions::owner(), MembershipRole::Admin).await;
    let page = format!(
        "<!doctype html><title>Big</title>{}",
        "x".repeat(300 * 1024)
    );
    let page_transfer = sent(&state, &session, page.as_bytes()).await;
    let another_connection = state.another();
    assert_eq!(
        code_of(
            dispatch(
                &another_connection,
                &session,
                with(
                    "0",
                    "plugins.createStarter",
                    json!({ "pluginId": "big", "packageVersion": "1.0.0", "pageTransfer": page_transfer }),
                ),
            )
            .await
        ),
        "plugin_transfer_not_found",
        "another connection of the same owner cannot name it",
    );
    let made = payload(
        dispatch(
            &state,
            &session,
            with(
                "1",
                "plugins.createStarter",
                json!({ "pluginId": "big", "packageVersion": "1.0.0", "pageTransfer": page_transfer }),
            ),
        )
        .await,
    );
    assert!(made.get("package").is_none(), "too large to answer inline");
    let package = read_back(&state, &session, &made["transfer"]).await;
    let digest = made["review"]["digest"].as_str().unwrap().to_owned();

    let mut swapped = package.clone();
    for asset in swapped["assets"].as_array_mut().unwrap() {
        if asset["path"] == "index.html" {
            let mut bytes = STANDARD.decode(asset["bytes"].as_str().unwrap()).unwrap();
            bytes[40] = b'y';
            asset["bytes"] = json!(STANDARD.encode(bytes));
        }
    }
    let swapped = sent(&state, &session, &serde_json::to_vec(&swapped).unwrap()).await;
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with(
                    "2",
                    "plugins.install",
                    json!({ "requestId": "r0", "transfer": swapped, "reviewedDigest": digest }),
                ),
            )
            .await
        ),
        "plugin_package_invalid"
    );

    let whole = sent(&state, &session, &serde_json::to_vec(&package).unwrap()).await;
    let reviewed = payload(
        dispatch(
            &state,
            &session,
            with("3", "plugins.review", json!({ "transfer": whole })),
        )
        .await,
    );
    assert_eq!(reviewed, made["review"]);
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with("3b", "plugins.review", json!({ "transfer": whole })),
            )
            .await
        ),
        "plugin_transfer_not_found",
        "its one use ended it"
    );
    let whole = sent(&state, &session, &serde_json::to_vec(&package).unwrap()).await;
    let installed = payload(
        dispatch(
            &state,
            &session,
            with(
                "4",
                "plugins.install",
                json!({ "requestId": "r1", "transfer": whole, "reviewedDigest": digest }),
            ),
        )
        .await,
    );
    assert_eq!(installed["plugin"]["pluginId"], "big");
    let read = payload(
        dispatch(
            &state,
            &session,
            with("5", "plugins.getPackage", json!({ "pluginId": "big" })),
        )
        .await,
    );
    assert_eq!(
        read_back(&state, &session, &read["transfer"]).await,
        package
    );

    for params in [
        json!({ "requestId": "r2", "reviewedDigest": digest }),
        json!({ "requestId": "r2", "transfer": whole, "package": package, "reviewedDigest": digest }),
    ] {
        assert_eq!(
            code_of(dispatch(&state, &session, with("6", "plugins.install", params)).await),
            "invalid_request"
        );
    }
    let unknown = "00000000-0000-4000-8000-000000000000";
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with("7", "plugins.review", json!({ "transfer": unknown })),
            )
            .await
        ),
        "plugin_transfer_not_found"
    );
}

#[tokio::test]
async fn shapes_are_checked_before_anything_is_kept() {
    let (state, session, kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    for (id, method, params) in [
        (
            "1",
            "plugins.createStarter",
            json!({ "pluginId": "nessa", "packageVersion": "1" }),
        ),
        ("2", "plugins.createStarter", json!({ "pluginId": "notes" })),
        ("3", "plugins.getPackage", json!({ "pluginId": "Not An Id" })),
        ("4", "plugins.uninstall", json!({ "pluginId": "notes" })),
        ("5", "plugins.list", json!({ "extra": true })),
        (
            "6",
            "plugins.install",
            json!({ "requestId": "r", "package": { "manifest": "!!", "assets": [] }, "reviewedDigest": "a".repeat(64) }),
        ),
    ] {
        let code = code_of(dispatch(&state, &session, with(id, method, params)).await);
        assert!(
            ["invalid_request", "plugin_package_invalid"].contains(&code.as_str()),
            "{method}: {code}"
        );
    }
    assert!(kept.0.lock().unwrap().is_empty());
}

#[test]
fn spec_plugin_006_approving_and_blocking_are_admitted_as_plugins_manage() {
    for method in ["plugins.setVersionApproved", "plugins.setSourceBlocked"] {
        assert_eq!(
            crate::product::method_list::action_for_method(method),
            Some("plugins.manage"),
            "{method}"
        );
    }
}

#[tokio::test]
async fn spec_plugin_006_a_member_neither_approves_nor_blocks() {
    let (state, session, kept, _folder) =
        owner(&owner_without("plugins.manage"), MembershipRole::Admin).await;
    for (id, method, params) in [
        (
            "1",
            "plugins.setVersionApproved",
            json!({ "requestId": "a1", "pluginId": "notes", "digest": "a".repeat(64), "approved": true }),
        ),
        (
            "2",
            "plugins.setSourceBlocked",
            json!({ "requestId": "b1", "source": "example.com", "blocked": true }),
        ),
    ] {
        assert_eq!(
            code_of(dispatch(&state, &session, with(id, method, params)).await),
            "not_allowed",
            "{method}"
        );
    }
    assert!(kept.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_plugin_006_an_approval_or_block_that_names_nothing_valid_is_refused() {
    let (state, session, kept, _folder) =
        owner(&nessa_types::permissions::MANAGE, MembershipRole::Admin).await;
    for (id, method, params) in [
        (
            "1",
            "plugins.setVersionApproved",
            json!({ "requestId": "a1", "pluginId": "notes", "digest": "A".repeat(64), "approved": true }),
        ),
        (
            "2",
            "plugins.setVersionApproved",
            json!({ "requestId": "a1", "pluginId": "notes", "digest": "a".repeat(63), "approved": true }),
        ),
        (
            "3",
            "plugins.setSourceBlocked",
            json!({ "requestId": "b1", "source": "example", "blocked": true }),
        ),
        (
            "4",
            "plugins.setSourceBlocked",
            json!({ "requestId": "b1", "source": "https://example.com", "blocked": true }),
        ),
        (
            "5",
            "plugins.setSourceBlocked",
            json!({ "requestId": "", "source": "example.com", "blocked": true }),
        ),
    ] {
        assert_eq!(
            code_of(dispatch(&state, &session, with(id, method, params)).await),
            "invalid_request",
            "{method}"
        );
    }
    assert!(kept.0.lock().unwrap().is_empty());
}

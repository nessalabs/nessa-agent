use super::*;

fn with_close(state: ProductRouteState, root: &TempDir) -> ProductRouteState {
    let schema =
        include_str!("../../../../../nessa-issues/src/infrastructure/cedar/schema.cedarschema");
    let policies =
        include_str!("../../../../../nessa-issues/src/infrastructure/cedar/policies.cedar");
    let allow = r#"@id("test.allowClose")
            permit(principal is NessaIssues::Person, action == NessaIssues::Action::"closeProviderIssue", resource is NessaIssues::Issue)
            when { principal in resource.owner && principal.organization == resource.organization &&
            context.project == "default" && context.sourceVersion == 1 };"#;
    let policy =
        CedarIssuePolicyEvaluator::from_sources(schema, &format!("{policies}\n{allow}")).unwrap();
    let (service, _) = issues_with_source(&root.path().join("private/issues.sqlite3"), policy);
    state.with_issues(service)
}

async fn reopen(root: &TempDir, regrant: bool) -> Client {
    let program = root.path().join("provider");
    let instance = fs::read_to_string(root.path().join("instance")).unwrap();
    let probe = Probe::local(
        program,
        "synthetic-team-42".into(),
        "organization".into(),
        "principal".into(),
        root.path().join("audit"),
        crate::core::local_programs::tests::supervised(),
    )
    .unwrap()
    .for_project("qa-tracker".into(), "default")
    .unwrap()
    .persistent(&instance)
    .unwrap();
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &full());
    let probe = if regrant {
        let registry = authority.clone();
        probe
            .observe_first_intent(move || {
                grants(&registry, &["machines.read", "agents.read"]);
                grants(&registry, &full());
                registry.snapshot.lock().unwrap().revision += 2;
            })
            .0
    } else {
        probe
    };
    let mut state = with_close(state, root).with_provider_probe(probe);
    state.accounts.group_admission = Some(Arc::new(SelectionAdmission {
        authority,
        wait: None,
        observe: None,
    }));
    let session = authenticate(&state).await;
    connect(state, &session)
}

async fn prepare(permit: bool) -> (TempDir, Client, Arc<Authority>, Value) {
    let (root, mut state, session, authority) = setup("board", "default").await;
    if permit {
        state = with_close(state, &root);
    }
    let mut client = connect(state, &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    fs::write(root.path().join("scenario"), "close-ok").unwrap();
    fs::write(root.path().join("upstream"), "v1").unwrap();
    let mut params = json!({"projectId":"default","ifSourceRevision":1});
    client.send("sync", "issues.syncSource", params.clone());
    assert_eq!(client.reply("sync").await.0["ok"], true);
    client.send("board", "issues.list", params.clone());
    let board = client.reply("board").await.0;
    let card = &board["payload"]["providerBoard"]["issues"][0];
    assert!(card["closeToken"].is_string());
    params["issueId"] = card["issueId"].clone();
    params["closeToken"] = card["closeToken"].clone();
    (root, client, authority, params)
}

async fn send(client: &mut Client, params: &Value) -> Value {
    client.send("close", "issueProviders.closeIssue", params.clone());
    let (response, events) = client.reply("close").await;
    assert!(events.is_empty());
    response
}

fn checkpoint(root: &TempDir) -> String {
    use nessa_local_database::rusqlite::Connection;
    Connection::open(root.path().join("private/issues.sqlite3"))
        .unwrap()
        .query_row(
            "SELECT provider_checkpoint FROM project_sources WHERE project='default'",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

async fn assert_refresh(root: &TempDir, client: &mut Client, params: &Value, conflict: bool) {
    fs::write(root.path().join("scenario"), "close-refresh").unwrap();
    let board = json!({"projectId":"default","ifSourceRevision":1});
    client.send("refresh", "issues.syncSource", board.clone());
    assert_eq!(client.reply("refresh").await.0["ok"], true);
    client.send("after", "issues.list", board);
    let after = client.reply("after").await.0;
    let cards = after["payload"]["providerBoard"]["issues"]
        .as_array()
        .unwrap();
    assert_eq!(cards.len(), 1);
    let card = &cards[0];
    assert_eq!(card["issueId"], params["issueId"]);
    assert_eq!(card["native"], "Second reader");
    if conflict {
        assert_eq!(card["title"], "Edited upstream");
        assert_eq!(card["status"], "review");
        assert_eq!(card["labels"], json!(["sev-2", "triaged"]));
    } else {
        assert_eq!(card["title"], "Original");
        assert_eq!(card["status"], "done");
        assert_eq!(card["labels"], json!(["sev-2"]));
    }
    let dispatch = fs::read_to_string(root.path().join("dispatch")).unwrap();
    assert_eq!(
        dispatch,
        format!("{}\n", params["closeToken"].as_str().unwrap())
    );
}

#[tokio::test]
async fn spec_provider_018_close_version() {
    for (mode, outcome, after) in [
        ("close-ok", "applied", "v2-done"),
        ("close-race", "conflict", "v2-edited"),
    ] {
        let (root, mut client, _, params) = prepare(true).await;
        fs::write(root.path().join("scenario"), mode).unwrap();
        let before = checkpoint(&root);
        let reply = send(&mut client, &params).await;
        assert_eq!(reply["payload"]["outcome"], outcome, "{reply}");
        assert_eq!(checkpoint(&root), before);
        assert_eq!(
            fs::read_to_string(root.path().join("upstream")).unwrap(),
            after
        );
        let audit = records(&root);
        let intent = audit
            .iter()
            .find(|r| r["phase"]["Close"]["Pending"] == params["closeToken"])
            .unwrap();
        assert!(audit.iter().any(|r| operation(r) == operation(intent)
            && r["credential_id"] == intent["credential_id"]
            && r["phase"]["Close"]["Finished"] == outcome));
        assert!(!json!(audit).to_string().contains("Second reader"));
        assert_refresh(&root, &mut client, &params, outcome == "conflict").await;
        client.close().await;
    }
}

#[tokio::test]
async fn spec_provider_018_close_denied() {
    let (root, mut client, _, params) = prepare(false).await;
    assert_eq!(
        send(&mut client, &params).await["error"]["code"],
        "not_allowed"
    );
    assert!(!root.path().join("dispatch").exists());
    client.close().await;

    let (root, mut client, authority, params) = prepare(true).await;
    for field in ["ifSourceRevision", "issueId", "closeToken"] {
        let mut stale = params.clone();
        stale[field] = if field == "ifSourceRevision" {
            json!(2)
        } else {
            json!("0".repeat(64))
        };
        assert_eq!(send(&mut client, &stale).await["ok"], false);
    }
    for mode in ["board", "close-local"] {
        fs::write(root.path().join("scenario"), mode).unwrap();
        assert_eq!(send(&mut client, &params).await["ok"], false);
    }
    fs::write(root.path().join("scenario"), "close-hold").unwrap();
    client.send("held", "issueProviders.closeIssue", params);
    started(&root).await;
    grants(
        &authority,
        &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]),
    );
    fs::write(root.path().join("release"), "").unwrap();
    assert_eq!(client.reply("held").await.0["ok"], false);
    assert!(!root.path().join("dispatch").exists());
    assert!(records(&root)
        .iter()
        .all(|r| r["phase"]["Close"]["Pending"].is_null()));
    client.close().await;
}

#[tokio::test]
async fn spec_provider_018_close_receipt() {
    let (root, mut client, _, params) = prepare(true).await;
    for (mode, outcome) in [
        ("close-drop", "unknown"),
        ("close-unknown", "unknown"),
        ("close-ok", "applied"),
    ] {
        fs::write(root.path().join("scenario"), mode).unwrap();
        if mode == "close-unknown" {
            client.close().await;
            client = reopen(&root, false).await;
        }
        let response = send(&mut client, &params).await;
        assert_eq!(response["payload"]["outcome"], outcome, "{response}");
        assert_eq!(
            fs::read_to_string(root.path().join("dispatch"))
                .unwrap()
                .lines()
                .count(),
            1
        );
    }
    assert_eq!(
        records(&root)
            .iter()
            .filter(|r| r["phase"]["Close"]["Receipt"] == params["closeToken"])
            .count(),
        2
    );
    assert_eq!(
        records(&root)
            .iter()
            .filter(|r| r["phase"]["Close"]["Pending"].is_string())
            .count(),
        1
    );
    assert_refresh(&root, &mut client, &params, false).await;
    client.close().await;
}

#[tokio::test]
async fn superseded_before_read_only_reports_shareable_conflicts() {
    let (root, mut client, _, params) = prepare(true).await;
    fs::write(root.path().join("upstream"), "superseded").unwrap();
    fs::write(root.path().join("scenario"), "close-private").unwrap();
    assert_eq!(
        send(&mut client, &params).await["error"]["code"],
        "unavailable"
    );
    fs::write(root.path().join("scenario"), "close-ok").unwrap();
    assert_eq!(
        send(&mut client, &params).await["payload"]["outcome"],
        "conflict"
    );
    assert!(!root.path().join("dispatch").exists());
    client.close().await;
}

#[tokio::test]
async fn revoke_after_apply_withholds_close_outcome() {
    let (root, mut client, authority, params) = prepare(true).await;
    fs::write(root.path().join("scenario"), "close-after").unwrap();
    client.send("held", "issueProviders.closeIssue", params);
    started(&root).await;
    grants(
        &authority,
        &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]),
    );
    fs::write(root.path().join("release"), "").unwrap();
    let response = client.reply("held").await.0;
    assert_eq!(response["ok"], false);
    assert_eq!(response["error"]["applied"], "unknown", "{response}");
    assert!(response.get("payload").is_none());
    assert_eq!(
        fs::read_to_string(root.path().join("upstream")).unwrap(),
        "v2-done"
    );
    assert!(records(&root)
        .iter()
        .any(|r| r["phase"]["Close"]["Finished"] == "applied"));
    client.close().await;
}

#[tokio::test]
async fn spec_workarea_043_a_second_close_under_a_held_name_changes_nothing() {
    let (root, mut client, _, params) = prepare(true).await;
    fs::write(root.path().join("scenario"), "close-hold").unwrap();
    client.send("held", "issueProviders.closeIssue", params.clone());
    started(&root).await;
    client.send("held", "issueProviders.closeIssue", params.clone());
    let second = client.reply("held").await.0;
    assert_eq!(second["error"]["code"], "busy");
    assert_eq!(second["error"]["applied"], "no");
    fs::write(root.path().join("release"), "").unwrap();
    let first = client.reply("held").await.0;
    assert_eq!(first["payload"]["outcome"], "applied", "{first}");
    fs::write(root.path().join("scenario"), "board").unwrap();
    client.send("held", "issueProviders.closeIssue", params);
    assert_eq!(client.reply("held").await.0["ok"], false);
    client.close().await;
}

#[tokio::test]
async fn disconnect_before_write_fences_the_detached_attempt() {
    let (root, client, _, params) = prepare(true).await;
    fs::write(root.path().join("scenario"), "close-hold").unwrap();
    client.send("held", "issueProviders.closeIssue", params);
    started(&root).await;
    client.close().await;
    fs::write(root.path().join("release"), "").unwrap();
    timeout(EXPECTED, async {
        while !records(&root)
            .iter()
            .any(|r| r["phase"]["Close"] == "Denied")
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(!root.path().join("dispatch").exists());
}

#[tokio::test]
async fn regrant_during_initial_audit_does_not_launch() {
    let (root, client, _, params) = prepare(true).await;
    client.close().await;
    let mut client = reopen(&root, true).await;
    fs::write(root.path().join("scenario"), "close-regrant").unwrap();
    assert_eq!(
        send(&mut client, &params).await["error"]["code"],
        "not_allowed"
    );
    assert!(!root.path().join("read-close-regrant").exists());
    assert!(!root.path().join("dispatch").exists());
    let audit = records(&root);
    let denied = audit
        .iter()
        .find(|r| r["phase"]["Close"] == "Denied")
        .unwrap();
    assert!(!audit
        .iter()
        .any(|r| operation(r) == operation(denied) && r["phase"] == "Started"));
    client.close().await;
}

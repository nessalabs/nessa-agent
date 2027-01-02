use super::super::issues::issues_with_source;
use super::*;
use nessa_auth::application::ports::{AccessReader, PortFuture};
use nessa_issues::infrastructure::cedar::CedarIssuePolicyEvaluator;
use std::path::PathBuf;

fn full() -> Vec<&'static str> {
    nessa_types::permissions::owner()
}

fn binding() -> Value {
    json!({"binding":{"providerId":"qa-tracker","projectId":"default"}})
}

async fn setup(
    scenario: &str,
    project: &str,
) -> (
    TempDir,
    ProductRouteState,
    AuthenticatedSession,
    Arc<Authority>,
) {
    let (root, probe) = registration(scenario, "organization", "principal");
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &full());
    let private = root.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let (service, _) = issues_with_source(
        &private.join("issues.sqlite3"),
        CedarIssuePolicyEvaluator::new().unwrap(),
    );
    let mut probe = probe.for_project("qa-tracker".into(), project).unwrap();
    if scenario == "board" {
        let program = root.path().join("provider");
        fs::write(
            root.path().join("vectors.json"),
            include_str!("../../../../../../protocol/providers/vectors.json"),
        )
        .unwrap();
        fs::write(&program, include_str!("../../../providers/board.py")).unwrap();
        let instance = Uuid::new_v4().to_string();
        fs::write(root.path().join("instance"), &instance).unwrap();
        probe = probe.persistent(&instance).unwrap();
    }
    let mut state = state.with_issues(service).with_provider_probe(probe);
    state.accounts.group_admission = Some(Arc::new(SelectionAdmission {
        authority: authority.clone(),
        wait: None,
        observe: None,
    }));
    let session = authenticate(&state).await;
    (root, state, session, authority)
}

async fn check(client: &mut Client, params: Value) -> Value {
    client.send("bound", "issueProviders.check", params);
    let (reply, events) = client.reply("bound").await;
    assert!(events.is_empty());
    assert!(!reply.to_string().contains("synthetic"));
    reply
}

#[tokio::test]
async fn spec_provider_011_binding_owner() {
    let (root, state, session, _) = setup("read", "default").await;
    let mut client = connect(state, &session);
    for wrong in [
        json!({}),
        json!({"binding":{"providerId":"other","projectId":"default"}}),
        json!({"binding":{"providerId":"qa-tracker","projectId":"ch_aaaaaaaaaa"}}),
    ] {
        assert_eq!(check(&mut client, wrong).await["error"]["code"], "unavailable");
    }
    for malformed in [
        json!({"binding":null}),
        json!({"binding":{"providerId":"qa-tracker","projectId":"default","scope":"other"}}),
        json!({"binding":{"providerId":"qa-tracker","projectId":"default","credential":"synthetic"}}),
    ] {
        assert_eq!(
            check(&mut client, malformed).await["error"]["code"],
            "invalid_request"
        );
    }
    assert!(!root.path().join("started").exists());
    assert_eq!(
        check(&mut client, binding()).await["payload"],
        json!({"readable":true})
    );
    client.send("source", "issues.getSource", json!({"projectId":"default"}));
    let source = client.reply("source").await.0;
    assert_eq!(source["payload"]["sync"]["sourceRevision"], 0);
    client.send("sync", "issues.syncSource", json!({"projectId":"default"}));
    assert_eq!(
        client.reply("sync").await.0["error"]["code"],
        "project_issues_not_external"
    );
    fs::write(root.path().join("scenario"), "local").unwrap();
    assert_eq!(check(&mut client, binding()).await["error"]["code"], "busy");
    assert!(records(&root)
        .iter()
        .all(|r| !r.to_string().contains("qa-tracker")));
    client.close().await;
}

#[tokio::test]
async fn spec_provider_011_binding_denied() {
    for (project, actions) in [
        (
            "default",
            &nessa_types::permissions::manage_and(&["machines.read", "agents.read"])[..],
        ),
        ("ch_aaaaaaaaaa", &full()),
    ] {
        let (root, state, session, authority) = setup("read", project).await;
        grants(&authority, actions);
        let mut client = connect(state, &session);
        let params = json!({"binding":{"projectId":project,"providerId":"qa-tracker"}});
        let denied = check(&mut client, params).await;
        assert_eq!(denied["error"]["code"], "not_allowed");
        failed_attempt(&root, "NotLaunched");
        client.close().await;
    }
}

#[tokio::test]
async fn spec_provider_011_binding_recheck() {
    for revoke in [true, false] {
        let (root, state, session, authority) = setup("held", "default").await;
        let mut client = connect(state.clone(), &session);
        client.send("held", "issueProviders.check", binding());
        started(&root).await;
        let expected = if revoke {
            grants(
                &authority,
                &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]),
            );
            "not_allowed"
        } else {
            let mut writer = connect(state, &session);
            select_source(&mut writer).await;
            writer.close().await;
            "busy"
        };
        fs::write(root.path().join("release"), "").unwrap();
        let held = client.reply("held").await.0;
        assert_eq!(held["error"]["code"], expected);
        assert!(records(&root)
            .iter()
            .any(|r| r["phase"]["Ran"]["exchange"] == "Readable"));
        assert_eq!(
            check(&mut client, binding()).await["error"]["code"],
            expected
        );
        assert!(records(&root).iter().any(|r| r["phase"] == "NotLaunched"));
        client.close().await;
    }
}

#[test]
fn malformed_configuration_cannot_register_a_project() {
    for (id, project) in [("", "default"), ("qa-tracker", "not-a-project")] {
        let (_root, probe) = registration("read", "organization", "principal");
        assert!(probe.for_project(id.into(), project).is_none());
    }
}

async fn select_source(writer: &mut Client) {
    writer.send(
        "set",
        "issues.setSource",
        json!({"projectId":"default","source":{"kind":"nessa"},"ifSourceRevision":0}),
    );
    assert_eq!(
        writer.reply("set").await.0["payload"]["sync"]["sourceRevision"],
        1
    );
}

struct RevokeDuringCheck {
    authority: Arc<Authority>,
    audit: PathBuf,
}

impl PolicyEvaluator for RevokeDuringCheck {
    fn evaluate(
        &self,
        context: &AuthContext,
        action: &Action,
        resource: &Resource,
        snapshot: &AccessSnapshot,
    ) -> Result<Decision, AccessError> {
        let decision =
            CedarPolicyEvaluator::new()?.evaluate(context, action, resource, snapshot)?;
        if action.as_str() == "issues.manage"
            && self.audit.is_dir()
            && matches!(decision, Decision::Allow)
        {
            grants(
                &self.authority,
                &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
            );
            self.authority.snapshot.lock().unwrap().revision += 1;
        }
        Ok(decision)
    }
}

#[tokio::test]
async fn a_revision_change_between_cedar_checks_prevents_launch() {
    let (root, mut state, session, authority) = setup("read", "default").await;
    state.policy = Arc::new(RevokeDuringCheck {
        authority,
        audit: root.path().join("audit"),
    });
    let mut client = connect(state, &session);
    assert_eq!(
        check(&mut client, binding()).await["error"]["code"],
        "not_allowed"
    );
    failed_attempt(&root, "NotLaunched");
    client.close().await;
}

#[tokio::test]
async fn a_stored_source_blocks_launch_but_allows_an_authorized_release() {
    let (root, mut state, session, _) = setup("read", "default").await;
    let probe = Arc::into_inner(state.provider_probe.take().unwrap()).unwrap();
    let (probe, calls) = probe.uncertain_cleanups(1);
    let mut client = connect(state.with_provider_probe(probe), &session);
    assert_eq!(check(&mut client, binding()).await["error"]["code"], "busy");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    select_source(&mut client).await;
    for _ in 0..2 {
        assert_eq!(check(&mut client, binding()).await["error"]["code"], "busy");
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let rows = records(&root);
    assert_eq!(
        rows.iter()
            .filter(|r| r["phase"].get("Ran").is_some())
            .count(),
        1
    );
    assert!(rows
        .iter()
        .any(|r| r["phase"]["Retry"]["cleanup"].get("Confirmed").is_some()));
    assert!(rows.iter().any(|r| r["phase"] == "NotLaunched"));
    client.close().await;
}

fn selection(version: u64) -> Value {
    json!({"projectId":"default","source":{"kind":"provider","providerId":"qa-tracker"},"ifSourceRevision":version})
}

async fn select(client: &mut Client, params: Value) -> Value {
    client.send("select", "issues.setSource", params);
    let reply = client.reply("select").await.0;
    assert!(!reply.to_string().contains("synthetic"));
    reply
}

#[tokio::test]
async fn spec_provider_012_source_selection() {
    let (root, state, session, _) = setup("read", "default").await;
    let mut client = connect(state, &session);
    for (key, value) in [
        ("projectId", json!("ch_aaaaaaaaaa")),
        (
            "source",
            json!({"kind":"provider","providerId":"different"}),
        ),
    ] {
        let mut wrong = selection(0);
        wrong[key] = value;
        assert_eq!(
            select(&mut client, wrong).await["error"]["code"],
            "not_allowed"
        );
    }
    let mut missing = selection(0);
    missing.as_object_mut().unwrap().remove("ifSourceRevision");
    assert_eq!(
        select(&mut client, missing).await["error"]["code"],
        "invalid_request"
    );
    for key in ["scope", "credential", "program", "repository"] {
        let mut malformed = selection(0);
        malformed["source"][key] = json!("synthetic");
        assert_eq!(
            select(&mut client, malformed).await["error"]["code"],
            "invalid_request"
        );
    }
    assert!(!root.path().join("started").exists());
    let expected = json!({"projectId":"default","source":{"kind":"provider","state":"armed"},"sync":{"state":"off","sourceRevision":1}});
    assert_eq!(select(&mut client, selection(0)).await["payload"], expected);
    assert_eq!(select(&mut client, selection(1)).await["payload"], expected);
    assert_eq!(
        select(&mut client, selection(0)).await["error"]["code"],
        "revision_moved"
    );
    client.send("sync", "issues.syncSource", json!({"projectId":"default"}));
    assert_eq!(client.reply("sync").await.0["error"]["code"], "unavailable");
    client.send(
        "create",
        "issues.create",
        json!({"requestId":"create","projectId":"default","title":"local"}),
    );
    assert_eq!(
        client.reply("create").await.0["error"]["code"],
        "project_issues_external"
    );
    let release = json!({"projectId":"default","source":{"kind":"nessa"},"ifSourceRevision":1});
    assert_eq!(
        select(&mut client, release).await["payload"]["sync"]["sourceRevision"],
        2
    );
    client.close().await;
}

#[tokio::test]
async fn spec_provider_012_restricted_selection() {
    for mode in ["local", "missing", "secret"] {
        let (root, state, session, _) = setup(mode, "default").await;
        let mut client = connect(state, &session);
        assert_eq!(
            select(&mut client, selection(0)).await["error"]["code"],
            "unavailable"
        );
        client.send("read", "issues.getSource", json!({"projectId":"default"}));
        assert_eq!(
            client.reply("read").await.0["payload"]["sync"]["sourceRevision"],
            0
        );
        client.close().await;
        assert!(records(&root)
            .iter()
            .all(|r| !r.to_string().contains("synthetic")));
        use nessa_backup::infrastructure::snapshot::{DatabaseImage, SqliteSnapshot};
        let image = SqliteSnapshot::open(&root.path().join("private/issues.sqlite3"))
            .unwrap()
            .database_image()
            .unwrap();
        let DatabaseImage::Ready(bytes) = image else {
            panic!("missing issue image")
        };
        let contains = |marker: &str| bytes.windows(marker.len()).any(|b| b == marker.as_bytes());
        assert!(contains("provider_registration"));
        for marker in ["synthetic", "qa-tracker", "localOnly"] {
            assert!(!contains(marker));
        }
    }
}

#[tokio::test]
async fn spec_provider_012_stale_selection() {
    for revoke in [true, false] {
        let (root, state, session, authority) = setup("held", "default").await;
        let mut client = connect(state.clone(), &session);
        client.send("select", "issues.setSource", selection(0));
        started(&root).await;
        let expected = if revoke {
            grants(
                &authority,
                &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
            );
            "not_allowed"
        } else {
            let mut writer = connect(state, &session);
            select_source(&mut writer).await;
            writer.close().await;
            "revision_moved"
        };
        fs::write(root.path().join("release"), "").unwrap();
        assert_eq!(client.reply("select").await.0["error"]["code"], expected);
        client.send("read", "issues.getSource", json!({"projectId":"default"}));
        assert_eq!(
            client.reply("read").await.0["payload"]["source"]["kind"],
            "nessa"
        );
        client.close().await;
    }
}

struct SelectionAdmission {
    authority: Arc<Authority>,
    wait: Option<(Notify, Notify)>,
    observe: Option<Arc<ObserveRelease>>,
}

impl nessa_auth::application::ports::AccessAdmission for SelectionAdmission {
    fn hold<'a>(
        &'a self,
        credential: &'a CredentialId,
    ) -> PortFuture<'a, nessa_auth::application::ports::AccessHold> {
        Box::pin(async move {
            if let Some((entered, resume)) = &self.wait {
                entered.notify_one();
                resume.notified().await;
            }
            let snapshot = self.authority.read(credential).await?;
            Ok(nessa_auth::application::ports::AccessHold::held(
                snapshot,
                self.observe.clone().map(OnRelease),
            ))
        })
    }
}

#[tokio::test]
async fn registry_change_before_selection_commit_prevents_the_write() {
    for regrant in [true, false] {
        let (root, mut state, session, authority) = setup("held", "default").await;
        let admission = Arc::new(SelectionAdmission {
            authority: authority.clone(),
            wait: Some((Notify::new(), Notify::new())),
            observe: None,
        });
        state.accounts.group_admission = Some(admission.clone());
        let (entered, resume) = admission.wait.as_ref().unwrap();
        let mut client = connect(state, &session);
        client.send("select", "issues.setSource", selection(0));
        started(&root).await;
        if regrant {
            grants(
                &authority,
                &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
            );
            grants(&authority, &full());
            authority.snapshot.lock().unwrap().revision += 2;
        }
        fs::write(root.path().join("release"), "").unwrap();
        tokio::time::timeout(EXPECTED, entered.notified())
            .await
            .unwrap();
        if !regrant {
            grants(
                &authority,
                &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
            );
        }
        resume.notify_one();
        assert_eq!(
            client.reply("select").await.0["error"]["code"],
            "not_allowed"
        );
        client.send("read", "issues.getSource", json!({"projectId":"default"}));
        assert_eq!(
            client.reply("read").await.0["payload"]["sync"]["sourceRevision"],
            0
        );
        client.close().await;
    }
}

struct ObserveRelease {
    path: PathBuf,
    committed: std::sync::atomic::AtomicBool,
}

struct OnRelease(Arc<ObserveRelease>);

impl Drop for OnRelease {
    fn drop(&mut self) {
        let db = nessa_data::local::rusqlite::Connection::open(&self.0.path).unwrap();
        let committed:bool=db.query_row(
            "SELECT EXISTS(SELECT 1 FROM project_sources WHERE provider_registration IS NOT NULL AND source_version=1)",
            [],|r|r.get(0)).unwrap();
        self.0.committed.store(committed, Ordering::SeqCst);
    }
}

#[tokio::test]
async fn registry_hold_is_released_only_after_the_source_commit() {
    let (root, mut state, session, authority) = setup("read", "default").await;
    let observed = Arc::new(ObserveRelease {
        path: root.path().join("private/issues.sqlite3"),
        committed: Default::default(),
    });
    state.accounts.group_admission = Some(Arc::new(SelectionAdmission {
        authority,
        wait: None,
        observe: Some(observed.clone()),
    }));
    let mut client = connect(state, &session);
    assert_eq!(
        select(&mut client, selection(0)).await["payload"]["sync"]["sourceRevision"],
        1
    );
    assert!(observed.committed.load(Ordering::SeqCst));
    client.close().await;
}

#[tokio::test]
async fn a_provider_must_be_released_under_fresh_authority_before_github_resolution() {
    let (_root, state, session, authority) = setup("read", "default").await;
    let mut client = connect(state.clone(), &session);
    assert_eq!(
        select(&mut client, selection(0)).await["payload"]["sync"]["sourceRevision"],
        1
    );
    let unversioned = json!({"projectId":"default","source":{"kind":"nessa"}});
    assert_eq!(
        select(&mut client, unversioned).await["error"]["code"],
        "revision_moved"
    );
    let github = json!({"projectId":"default","source":{"kind":"github","repository":"example/qa"},"ifSourceRevision":1});
    assert_eq!(
        select(&mut client, github).await["error"]["code"],
        "not_allowed"
    );
    client.close().await;

    let admission = Arc::new(SelectionAdmission {
        authority: authority.clone(),
        wait: Some((Notify::new(), Notify::new())),
        observe: None,
    });
    let mut detached = state;
    detached.provider_probe = None;
    detached.accounts.group_admission = Some(admission.clone());
    let (entered, resume) = admission.wait.as_ref().unwrap();
    let mut writer = connect(detached, &session);
    let release = json!({"projectId":"default","source":{"kind":"nessa"},"ifSourceRevision":1});
    writer.send("release", "issues.setSource", release.clone());
    timeout(EXPECTED, entered.notified()).await.unwrap();
    grants(&authority, &["machines.read", "agents.read"]);
    resume.notify_one();
    assert_eq!(
        writer.reply("release").await.0["error"]["code"],
        "not_allowed"
    );
    grants(&authority, &full());
    writer.send("again", "issues.setSource", release);
    timeout(EXPECTED, entered.notified()).await.unwrap();
    resume.notify_one();
    assert_eq!(
        writer.reply("again").await.0["payload"]["sync"]["sourceRevision"],
        2
    );
    writer.close().await;
}

#[tokio::test]
async fn spec_provider_013_board_delivery() {
    let (root, state, session, authority) = setup("board", "default").await;
    let mut client = connect(state, &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    let params = json!({"projectId":"default","ifSourceRevision":1});
    client.send("sync", "issues.syncSource", params.clone());
    assert_eq!(
        client.reply("sync").await.0["payload"]["status"]["lastOutcome"],
        "complete"
    );
    client.send("list", "issues.list", params.clone());
    let listing = client.reply("list").await.0;
    let card = &listing["payload"]["providerBoard"]["issues"][0];
    assert_eq!(card["title"], "synthetic card");
    assert_eq!(card["native"], "Second reader");
    assert_eq!(card["status"], "review");
    assert_eq!(card["labels"], json!(["sev-2"]));
    client.send("ordinary", "issues.list", json!({"projectId":"default"}));
    let ordinary = client.reply("ordinary").await.0;
    assert_eq!(ordinary["ok"], true);
    assert!(ordinary["payload"].get("providerBoard").is_none());
    for mode in ["restricted-read", "hold-read"] {
        fs::write(root.path().join("scenario"), mode).unwrap();
        client.send(mode, "issues.list", params.clone());
        if mode == "hold-read" {
            started(&root).await;
            grants(
                &authority,
                &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
            );
            fs::write(root.path().join("release"), "").unwrap();
        }
        let (reply, events) = client.reply(mode).await;
        assert_eq!(reply["ok"], false);
        assert!(!reply.to_string().contains("synthetic"));
        assert!(!json!(events).to_string().contains("synthetic"));
    }
    client.close().await;
}

#[tokio::test]
async fn spec_connwork_013_a_slow_issue_service_holds_back_only_its_own_request() {
    let (root, state, session, _) = setup("board", "default").await;
    let mut client = connect(state, &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    let params = json!({"projectId":"default","ifSourceRevision":1});
    client.send("sync", "issues.syncSource", params.clone());
    assert_eq!(client.reply("sync").await.0["ok"], true);
    fs::write(root.path().join("scenario"), "hold-read").unwrap();
    client.send("slow", "issues.list", params);
    started(&root).await;
    client.send("other", "connection.get", json!({}));
    let (other, before) = client.reply("other").await;
    assert_eq!(other["ok"], true);
    assert!(before.iter().all(|frame| frame["id"] != "slow"));
    fs::write(root.path().join("release"), "").unwrap();
    assert_eq!(client.reply("slow").await.0["ok"], true);
    client.close().await;
}

#[tokio::test]
async fn revoked_after_visible_request_prevents_the_read() {
    let (root, state, session, authority) = setup("board", "default").await;
    let mut client = connect(state, &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    let params = json!({"projectId":"default","ifSourceRevision":1});
    client.send("sync", "issues.syncSource", params.clone());
    assert_eq!(client.reply("sync").await.0["ok"], true);
    fs::write(root.path().join("scenario"), "hold-visible").unwrap();
    client.send("list", "issues.list", params);
    started(&root).await;
    grants(
        &authority,
        &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
    );
    fs::write(root.path().join("release"), "").unwrap();
    assert_eq!(client.reply("list").await.0["ok"], false);
    assert!(!root.path().join("read-hold-visible").exists());
    client.close().await;
}

#[tokio::test]
async fn sync_receipt_failure_has_a_correlated_unconfirmed_outcome() {
    use nessa_data::local::rusqlite::Connection;
    let (root, state, session, _) = setup("board", "default").await;
    let mut client = connect(state, &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    let path = root.path().join("private/issues.sqlite3");
    let db = Connection::open(path).unwrap();
    db.execute_batch("CREATE TRIGGER interrupt BEFORE INSERT ON provider_receipts BEGIN SELECT RAISE(ABORT,'stop'); END").unwrap();
    let params = json!({"projectId":"default","ifSourceRevision":1});
    client.send("abort", "issues.syncSource", params.clone());
    assert_eq!(
        client.reply("abort").await.0["error"]["code"],
        "unavailable"
    );
    let rows = records(&root);
    let failed = operation(
        rows.iter()
            .find(|r| r["phase"]["Sync"] == "Unconfirmed")
            .unwrap(),
    );
    assert!(rows
        .iter()
        .any(|r| operation(r) == failed && r["phase"]["Sync"] == "Started"));
    assert!(rows
        .iter()
        .any(|r| operation(r) == failed && r["phase"]["Ran"]["exchange"] == "Readable"));
    assert!(!json!(rows).to_string().contains("opaque+cursor"));
    db.execute_batch("DROP TRIGGER interrupt").unwrap();
    client.send("retry", "issues.syncSource", params);
    assert_eq!(client.reply("retry").await.0["ok"], true);
    let saved = db
        .query_row("SELECT operation FROM provider_receipts", [], |row| {
            row.get::<_, String>(0)
        })
        .unwrap();
    assert_ne!(saved, failed.to_string());
    assert!(records(&root)
        .iter()
        .any(|r| r["operation"] == saved && r["phase"]["Sync"] == "Committed"));
    client.close().await;
}

#[tokio::test]
async fn buffered_revocation_fences_changed_and_read() {
    let (root, state, session, _) = setup("board", "default").await;
    let mut client = connect(state, &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    let params = json!({"projectId":"default","ifSourceRevision":1});
    let mode = root.path().join("scenario");
    fs::write(&mode, "hint-open").unwrap();
    client.send("poll", "issues.syncSource", params.clone());
    assert_eq!(client.reply("poll").await.0["ok"], false);
    assert!(!root.path().join("changed-hint-open").exists());
    fs::write(&mode, "board").unwrap();
    client.send("sync", "issues.syncSource", params.clone());
    assert_eq!(client.reply("sync").await.0["ok"], true);
    assert!(root.path().join("changed-board").exists());
    fs::write(&mode, "hint-visible").unwrap();
    client.send("list", "issues.list", params);
    assert_eq!(client.reply("list").await.0["ok"], false);
    assert!(!root.path().join("read-hint-visible").exists());
    client.close().await;
}

#[tokio::test]
async fn pending_board_holds_the_registration_through_delivery() {
    let (root, mut state, session, authority) = setup("board", "default").await;
    let mut second = connect(state.clone(), &session);
    assert_eq!(select(&mut second, selection(0)).await["ok"], true);
    let params = json!({"projectId":"default","ifSourceRevision":1});
    second.send("sync", "issues.syncSource", params.clone());
    assert_eq!(second.reply("sync").await.0["ok"], true);
    let admission = Arc::new(SelectionAdmission {
        authority,
        wait: Some((Notify::new(), Notify::new())),
        observe: None,
    });
    state.accounts.group_admission = Some(admission.clone());
    let (entered, resume) = admission.wait.as_ref().unwrap();
    let mut first = connect(state, &session);
    first.send("pending", "issues.list", params.clone());
    timeout(EXPECTED, entered.notified()).await.unwrap();
    let mode = root.path().join("scenario");
    fs::write(&mode, "restricted-read").unwrap();
    for method in ["issues.syncSource", "issues.list"] {
        second.send(method, method, params.clone());
        assert_eq!(second.reply(method).await.0["error"]["code"], "unavailable");
    }
    assert!(!root.path().join("changed-restricted-read").exists());
    assert!(!root.path().join("read-restricted-read").exists());
    resume.notify_one();
    assert_eq!(first.reply("pending").await.0["ok"], true);
    second.send("restricted", "issues.list", params.clone());
    assert_eq!(second.reply("restricted").await.0["ok"], false);
    assert!(root.path().join("read-restricted-read").exists());
    fs::write(&mode, "board").unwrap();
    second.send("again", "issues.list", params);
    assert_eq!(second.reply("again").await.0["ok"], true);
    first.close().await;
    second.close().await;
}

#[tokio::test]
async fn spec_connwork_013_a_board_whose_source_moved_while_it_waited_is_not_sent() {
    use nessa_data::local::rusqlite::{params, Connection};
    let (root, mut state, session, authority) = setup("board", "default").await;
    let mut client = connect(state.clone(), &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    let board = json!({"projectId":"default","ifSourceRevision":1});
    client.send("sync", "issues.syncSource", board.clone());
    assert_eq!(client.reply("sync").await.0["ok"], true);
    let admission = Arc::new(SelectionAdmission {
        authority,
        wait: Some((Notify::new(), Notify::new())),
        observe: None,
    });
    state.accounts.group_admission = Some(admission.clone());
    let (entered, resume) = admission.wait.as_ref().unwrap();
    let mut waiting = connect(state, &session);
    for (id, moves, is_sent) in [("still", false, true), ("moved", true, false)] {
        waiting.send(id, "issues.list", board.clone());
        timeout(EXPECTED, entered.notified()).await.unwrap();
        if moves {
            let db = Connection::open(root.path().join("private/issues.sqlite3")).unwrap();
            let read = "SELECT provider_checkpoint FROM project_sources WHERE project='default'";
            let saved: String = db.query_row(read, [], |row| row.get(0)).unwrap();
            let mut saved: Value = serde_json::from_str(&saved).unwrap();
            saved["revision"] = json!(saved["revision"].as_u64().unwrap() + 1);
            let write = "UPDATE project_sources SET provider_checkpoint=?1 WHERE project='default'";
            db.execute(write, params![saved.to_string()]).unwrap();
        }
        resume.notify_one();
        let answer = waiting.reply(id).await.0;
        assert_eq!(answer["ok"], is_sent, "{answer}");
        assert_eq!(answer.to_string().contains("synthetic card"), is_sent);
    }
    client.close().await;
    waiting.close().await;
}

#[tokio::test]
async fn spec_provider_014_picker_admission() {
    let (root, state, session, authority) = setup("board", "default").await;
    let mut client = connect(state, &session);
    for (id, actions, expected) in [
        (
            "off",
            &nessa_types::permissions::work_and(&["machines.read", "agents.read"])[..],
            None,
        ),
        ("on", &full(), Some("qa-tracker")),
    ] {
        grants(&authority, actions);
        client.send(id, "issues.getSource", json!({"projectId":"default"}));
        let read = client.reply(id).await.0;
        assert_eq!(read["ok"], true);
        assert_eq!(read["payload"]["availableProvider"].as_str(), expected);
        assert!(!read.to_string().contains("synthetic-team"));
        client.send(
            &format!("follow-{id}"),
            "issues.follow",
            json!({"followId":id,"projectId":"default"}),
        );
        let told = loop {
            let message = client.next().await;
            let payload = &message["payload"];
            assert_ne!(message["event"], "follows.ended", "{message}");
            if payload["followId"] == id && !payload["change"]["source"].is_null() {
                break payload["change"]["source"].clone();
            }
        };
        assert_eq!(told["availableProvider"].as_str(), expected);
        assert_eq!(told["source"], read["payload"]["source"]);
        assert!(!told.to_string().contains("synthetic-team"));
        client.send(
            &format!("stop-{id}"),
            "follows.stop",
            json!({"followId":id}),
        );
        client.reply(&format!("stop-{id}")).await;
    }
    assert!(!root.path().join("audit").exists());
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    client.send("after", "issues.getSource", json!({"projectId":"default"}));
    let after = client.reply("after").await.0;
    assert_eq!(after["payload"]["availableProvider"], "qa-tracker");
    assert_eq!(after["payload"]["source"]["kind"], "provider");
    client.close().await;
}

struct NoAccessNow;

impl AccessReader for NoAccessNow {
    fn read<'a>(&'a self, _: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }
}

#[tokio::test]
async fn spec_provider_014_not_known_now_is_not_the_same_as_none_on_offer() {
    let (_root, mut state, session, authority) = setup("board", "default").await;
    let project = nessa_issues::domain::ProjectId::new("default").unwrap();
    let owner = nessa_auth::domain::Owner::person(
        session.context().organization_id().clone(),
        session.context().principal_id().clone(),
    );
    let sources = state.issues.as_ref().unwrap().sources().unwrap();
    let view = sources.view(owner, project.clone()).await.unwrap();
    let offered = |state: ProductRouteState| {
        let (session, project, view) = (&session, &project, &view);
        async move {
            crate::product::provider_probe::available(&state, session, "ask", project, view).await
        }
    };
    let on_offer = offered(state.clone()).await;
    assert_eq!(on_offer.ok().flatten().as_deref(), Some("qa-tracker"));
    grants(
        &authority,
        &nessa_types::permissions::work_and(&["machines.read"]),
    );
    assert!(matches!(offered(state.clone()).await, Ok(None)));
    state.access = Arc::new(NoAccessNow);
    assert!(offered(state).await.is_err());
}

#[tokio::test]
async fn durable_source_requires_poll_while_a_read_probe_does_not() {
    let (root, state, session, _) = setup("board", "default").await;
    fs::write(root.path().join("scenario"), "push").unwrap();
    let mut client = connect(state, &session);
    assert_eq!(check(&mut client, binding()).await["ok"], true);
    assert_eq!(
        select(&mut client, selection(0)).await["error"]["code"],
        "unavailable"
    );
    client.send("after", "issues.getSource", json!({"projectId":"default"}));
    assert_eq!(
        client.reply("after").await.0["payload"]["source"]["kind"],
        "nessa"
    );
    client.close().await;
}

#[tokio::test]
async fn spec_provider_015_linked_reviews() {
    let (root, state, session, authority) = setup("board", "default").await;
    let mut client = connect(state, &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    let params = json!({"projectId":"default","ifSourceRevision":1});
    let scenario = root.path().join("scenario");
    fs::write(&scenario, "links-cross").unwrap();
    client.send("cross", "issues.syncSource", params.clone());
    assert_eq!(client.reply("cross").await.0["ok"], false);
    fs::write(&scenario, "links-ok").unwrap();
    client.send("sync", "issues.syncSource", params.clone());
    assert_eq!(client.reply("sync").await.0["ok"], true);
    client.send("board", "issues.list", params.clone());
    let listing = client.reply("board").await.0;
    let cards = listing["payload"]["providerBoard"]["issues"]
        .as_array()
        .unwrap();
    assert_eq!(cards.len(), 2);
    assert!(!listing.to_string().contains("Private canary"));
    assert_ne!(cards[0]["issueId"], cards[1]["issueId"]);
    let mut query = params;
    for (index, card) in cards.iter().enumerate() {
        assert!(card.get("reviews").is_none());
        query["providerReviewsFor"] = card["issueId"].clone();
        let id = format!("open-{index}");
        client.send(&id, "issues.list", query.clone());
        let (reply, events) = client.reply(&id).await;
        let projected = &reply["payload"]["providerBoard"]["issues"];
        let reviews = projected[index]["reviews"].as_array().unwrap();
        assert_eq!(reviews.len(), 1);
        let review = &reviews[0];
        assert_eq!(review["title"], "Private canary");
        assert_eq!(review["lifecycle"], "open");
        assert_eq!(review["revisionCount"], 2);
        assert!(review["snapshotId"].is_string());
        let revisions = review["revisions"].as_array().unwrap();
        assert_eq!(revisions.len(), 2);
        let files = &revisions[0]["files"];
        assert_eq!(files[0]["path"], "one.txt");
        assert_eq!(files[0]["path"], files[2]["path"]);
        assert_eq!(files[0]["uploaded"], true);
        assert_eq!(files[2]["uploaded"], false);
        assert_ne!(files[0]["originNumber"], files[2]["originNumber"]);
        assert_eq!(
            files[0]["originNumber"],
            revisions[1]["files"][0]["originNumber"]
        );
        assert!(!reply.to_string().contains("upload-1"));
        assert!(!reply.to_string().contains("repo-three"));
        assert_eq!(files[0]["patch"], "@@ -1 +1 @@\n-old\n+new\n");
        assert_eq!(files[0]["discussions"].as_array().unwrap().len(), 2);
        assert_eq!(
            files[0]["discussions"][0],
            json!({"line":1,"side":"after","resolved":false,"comments":["Synthetic"]})
        );
        assert!(files[1].get("patch").is_none());
        assert!(!reply.to_string().contains("registered-two"));
        assert_eq!(files[2]["discussions"], json!([]));
        assert_eq!(revisions[1]["files"][0]["discussions"], json!([]));
        assert!(projected[1 - index].get("reviews").is_none());
        assert!(!reply.to_string().contains("review-opaque"));
        assert!(!json!(events).to_string().contains("Private canary"));
    }
    for mode in [
        "links-empty",
        "links-duplicate-revision",
        "links-duplicate-file",
        "links-duplicate-thread",
        "links-duplicate-comment",
        "links-duplicate-verdict",
        "links-too-large",
        "links-too-many-files",
        "links-too-many-revisions",
        "links-unsafe-line",
        "links-bad-anchor",
        "links-bad-file",
        "links-bad-verdict",
        "links-restricted",
        "links-issue",
        "links-revoked",
        "links-hold",
    ] {
        fs::write(&scenario, mode).unwrap();
        client.send(mode, "issues.list", query.clone());
        if mode == "links-hold" {
            started(&root).await;
            grants(&authority, &["machines.read", "agents.read"]);
            fs::write(root.path().join("release"), "").unwrap();
        }
        let (reply, events) = client.reply(mode).await;
        assert_eq!(reply["error"]["code"], "unavailable", "{mode}");
        assert_eq!(reply["error"]["applied"], "no", "{mode}");
        assert!(reply.get("payload").is_none());
        assert!(!json!([reply, events])
            .to_string()
            .contains("Private canary"));
    }
    client.close().await;
}

#[tokio::test]
async fn board_access_does_not_grant_provider_reviews() {
    let (root, state, session, _) = setup("board", "default").await;
    let schema =
        include_str!("../../../../../nessa-issues/src/infrastructure/cedar/schema.cedarschema");
    let policies =
        include_str!("../../../../../nessa-issues/src/infrastructure/cedar/policies.cedar");
    let deny = r#"@id("test.denyReviews")
        forbid(principal, action == NessaIssues::Action::"readProviderReviews", resource)
        when { context.project == "default" && context.sourceVersion == 1 };"#;
    let policy =
        CedarIssuePolicyEvaluator::from_sources(schema, &format!("{policies}\n{deny}")).unwrap();
    let (service, _) = issues_with_source(&root.path().join("private/issues.sqlite3"), policy);
    let mut client = connect(state.with_issues(service), &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    fs::write(root.path().join("scenario"), "links-snapshots").unwrap();
    let params = json!({"projectId":"default","ifSourceRevision":1});
    client.send("sync", "issues.syncSource", params.clone());
    assert_eq!(client.reply("sync").await.0["ok"], true);
    client.send("board", "issues.list", params.clone());
    let board = client.reply("board").await.0;
    assert_eq!(
        board["payload"]["providerBoard"]["issues"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(!board.to_string().contains("Private canary"));
    let mut query = params.clone();
    query["providerReviewsFor"] = board["payload"]["providerBoard"]["issues"][0]["issueId"].clone();
    assert!(query["providerReviewsFor"].is_string());
    client.send("denied", "issues.list", query);
    let (denied, events) = client.reply("denied").await;
    assert_eq!(denied["error"]["code"], "not_allowed");
    assert!(denied.get("payload").is_none());
    assert!(!json!([denied, events])
        .to_string()
        .contains("Private canary"));
    client.send("still", "issues.list", params);
    assert_eq!(
        client.reply("still").await.0["payload"]["providerBoard"]["issues"],
        board["payload"]["providerBoard"]["issues"]
    );
    client.close().await;
}

#[tokio::test]
async fn spec_provider_023_gateway_discussion() {
    let (root, state, session, _) = setup("board", "default").await;
    let mut client = connect(state, &session);
    assert_eq!(select(&mut client, selection(0)).await["ok"], true);
    let scenario = root.path().join("scenario");
    fs::write(&scenario, "talk").unwrap();
    let params = json!({"projectId":"default","ifSourceRevision":1});
    client.send("sync", "issues.syncSource", params.clone());
    assert_eq!(client.reply("sync").await.0["ok"], true);
    client.send("board", "issues.list", params.clone());
    let board = client.reply("board").await.0;
    let card = &board["payload"]["providerBoard"]["issues"][0];
    assert!(card.get("discussion").is_none());
    let mut query = params.clone();
    query["providerDiscussionFor"] = card["issueId"].clone();
    client.send("talk", "issues.list", query.clone());
    let talk = client.reply("talk").await.0;
    let opened = &talk["payload"]["providerBoard"]["issues"][0];
    assert_eq!(
        opened["discussion"],
        json!({"body":"Steps to **reproduce**","comments":[
            {"author":"maya","body":"First"},
            {"author":"omar","body":"`second`"}
        ]})
    );
    assert!(opened.get("reviews").is_none());
    let mut both = query.clone();
    both["providerReviewsFor"] = card["issueId"].clone();
    client.send("both", "issues.list", both);
    assert_eq!(
        client.reply("both").await.0["error"]["code"],
        "invalid_request"
    );
    for (mode, code) in [
        ("talk-duplicate", "unavailable"),
        ("talk-revoked", "not_allowed"),
    ] {
        fs::write(&scenario, mode).unwrap();
        client.send(mode, "issues.list", query.clone());
        let (reply, events) = client.reply(mode).await;
        assert_eq!(reply["error"]["code"], code);
        assert!(!json!([reply, events]).to_string().contains("First"));
    }
    client.send("plain", "issues.list", params);
    assert_eq!(
        client.reply("plain").await.0["error"]["code"],
        "unavailable"
    );
    client.close().await;
}

#[path = "close.rs"]
mod close;

async fn source_told(client: &mut Client) -> Value {
    loop {
        let told = client.next().await;
        if told["event"] == "follows.changed" && !told["payload"]["change"]["source"].is_null() {
            return told["payload"]["change"]["source"].clone();
        }
    }
}

#[tokio::test]
async fn mounted_board_follows_complete_pages_without_exposing_checkpoint_data() {
    let (root, state, session, authority) = setup("board", "default").await;
    grants(&authority, &nessa_types::permissions::owner());
    let mut writer = connect(state.clone(), &session);
    let mut viewer = connect(state, &session);
    assert_eq!(select(&mut writer, selection(0)).await["ok"], true);
    let scenario = root.path().join("scenario");
    fs::write(&scenario, "contract-feed").unwrap();
    let params = json!({"projectId":"default","ifSourceRevision":1});
    let follow = json!({"followId":"board","projectId":"default"});
    viewer.send("follow", "issues.follow", follow);
    assert_eq!(viewer.reply("follow").await.0["ok"], true);
    source_told(&mut viewer).await;
    let mut complete = None;
    let mut readings = Vec::new();
    for (step, mut expected) in [
        ("first", vec!["Original"]),
        ("second", vec!["Next", "Original"]),
        ("move", vec!["Moved", "Next", "Replacement"]),
        ("remove", vec!["Next", "Replacement"]),
    ] {
        if step == "move" {
            fs::write(&scenario, "contract-partial").unwrap();
            writer.send("failed", "issues.syncSource", params.clone());
            assert_eq!(writer.reply("failed").await.0["ok"], false);
            assert!(viewer.within(QUIET).await.is_none());
            fs::write(&scenario, "contract-feed").unwrap();
        }
        writer.send(step, "issues.syncSource", params.clone());
        assert_eq!(writer.reply(step).await.0["ok"], true);
        let payload = source_told(&mut viewer).await;
        assert!(!payload.to_string().contains("opaque"));
        readings.push(payload["boardRevision"].as_u64().unwrap());
        if step != "first" {
            assert_eq!(payload["sync"]["lastOutcome"], "complete");
            let sync = payload["sync"].clone();
            assert_eq!(complete.get_or_insert_with(|| sync.clone()), &sync);
        }
        viewer.send(step, "issues.list", params.clone());
        let (reply, _) = viewer.reply(step).await;
        let mut titles = reply["payload"]["providerBoard"]["issues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|card| card["title"].as_str().unwrap())
            .collect::<Vec<_>>();
        titles.sort_unstable();
        expected.sort_unstable();
        assert_eq!(titles, expected);
    }
    assert!(
        readings.windows(2).all(|two| two[0] < two[1]),
        "{readings:?}"
    );
    viewer.close().await;
    writer.close().await;
}

#[tokio::test]
async fn overlapping_board_reads_wait_for_the_slot_and_recheck_authority() {
    for revoked in [false, true] {
        let (root, state, session, authority) = setup("board", "default").await;
        let mut first = connect(state.clone(), &session);
        let mut second = connect(state, &session);
        assert_eq!(select(&mut first, selection(0)).await["ok"], true);
        let params = json!({"projectId":"default","ifSourceRevision":1});
        first.send("sync", "issues.syncSource", params.clone());
        assert_eq!(first.reply("sync").await.0["ok"], true);
        fs::write(root.path().join("scenario"), "hold-read").unwrap();
        first.send("held", "issues.list", params.clone());
        started(&root).await;
        let previous: Vec<_> = records(&root).iter().map(operation).collect();
        second.send("next", "issues.list", params);
        assert!(second.within(QUIET).await.is_none());
        if revoked {
            grants(
                &authority,
                &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
            );
        }
        fs::write(root.path().join("release"), "").unwrap();
        let (reply, _) = second.reply("next").await;
        assert_eq!(reply["ok"], !revoked);
        assert_eq!(reply.to_string().contains("synthetic card"), !revoked);
        assert_eq!(first.reply("held").await.0["ok"], !revoked);
        let next: Vec<_> = records(&root)
            .into_iter()
            .filter(|row| !previous.contains(&operation(row)))
            .collect();
        assert_eq!(next.len(), 2);
        assert_eq!(operation(&next[0]), operation(&next[1]));
        assert!(next.iter().any(|row| row["phase"] == "Started"));
        if revoked {
            assert!(next.iter().any(|row| row["phase"] == "NotLaunched"));
        } else {
            assert!(next
                .iter()
                .any(|row| row["phase"]["Ran"]["exchange"] == "Readable"));
        }
        first.close().await;
        second.close().await;
    }
}

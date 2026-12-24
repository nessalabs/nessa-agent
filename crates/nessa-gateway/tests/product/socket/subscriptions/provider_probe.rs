use super::*;
use crate::providers::Probe;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::Ordering;
use uuid::Uuid;

async fn configured(role: MembershipRole, scenario: &str) -> (TempDir, Client, Arc<Authority>) {
    bound(role, scenario, "organization", "principal").await
}

async fn bound(
    role: MembershipRole,
    scenario: &str,
    organization: &str,
    principal: &str,
) -> (TempDir, Client, Arc<Authority>) {
    let (root, probe) = registration(scenario, organization, principal);
    let (client, authority) = start_client(role, probe).await;
    (root, client, authority)
}

pub(super) fn registration(
    scenario: &str,
    organization: &str,
    principal: &str,
) -> (TempDir, Probe) {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("provider");
    fs::write(&executable, include_str!("../../../providers/fake.py")).unwrap();
    fs::set_permissions(&executable, Permissions::from_mode(0o700)).unwrap();
    fs::write(root.path().join("scenario"), scenario).unwrap();
    let probe = Probe::local(
        executable,
        "synthetic-team-42".into(),
        organization.into(),
        principal.into(),
        root.path().join("audit"),
        crate::core::local_programs::tests::supervised(),
    )
    .unwrap();
    (root, probe)
}

async fn start_client(role: MembershipRole, probe: Probe) -> (Client, Arc<Authority>) {
    let (state, authority) = fixture(role);
    grants(&authority, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    let session = authenticate(&state).await;
    (
        connect(state.with_provider_probe(probe), &session),
        authority,
    )
}

async fn call(client: &mut Client) -> Value {
    client.send("check", "providers.probe", json!({}));
    let (reply, events) = client.reply("check").await;
    assert!(events.is_empty());
    assert!(!reply.to_string().contains("synthetic"));
    reply
}

#[tokio::test]
async fn spec_provider_007_admin_probe() {
    let (root, mut client, _) = configured(MembershipRole::Admin, "read").await;
    client.send("bad", "providers.probe", json!({"command":"synthetic"}));
    assert_eq!(
        client.reply("bad").await.0["error"]["code"],
        "invalid_request"
    );
    assert!(!root.path().join("started").exists());
    assert_eq!(call(&mut client).await["payload"], json!({"readable":true}));
    assert!(root.path().join("started").exists());
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_denied_before_launch() {
    let (root, mut client, _) = configured(MembershipRole::Member, "read").await;
    assert_eq!(call(&mut client).await["error"]["code"], "forbidden");
    assert!(!root.path().join("started").exists());
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_restricted_reply() {
    let (root, mut client, _) = configured(MembershipRole::Admin, "local").await;
    let scenarios = [
        "local",
        "missing",
        "sequence",
        "map-capability",
        "duplicate-key",
        "duplicate",
        "no-read",
        "stale",
        "secret",
        "revoke",
        "oversize",
        "crash",
        "timeout",
    ];
    for scenario in scenarios {
        fs::write(root.path().join("scenario"), scenario).unwrap();
        let reply = call(&mut client).await;
        assert_eq!(
            reply["error"]["code"], "temporarily_unavailable",
            "{scenario}: {reply}"
        );
        assert!(reply.get("payload").is_none_or(Value::is_null));
    }
    let mut failures = 0;
    for entry in fs::read_dir(root.path().join("audit")).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains("synthetic"));
        let record: Value = serde_json::from_str(&text).unwrap();
        if let Some(ran) = record["phase"].get("Ran") {
            assert!(matches!(
                ran["exchange"].as_str(),
                Some("Unavailable" | "TimedOut")
            ));
            assert!(ran["cleanup"].get("Confirmed").is_some());
            failures += 1;
        }
    }
    assert_eq!(failures, scenarios.len());
    fs::write(root.path().join("scenario"), "read").unwrap();
    assert_eq!(call(&mut client).await["ok"], true);
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_revoked_before_delivery() {
    let (root, mut client, authority) = configured(MembershipRole::Admin, "held").await;
    client.send("held", "providers.probe", json!({}));
    started(&root).await;
    grants(&authority, &["machines.read", "agents.read"]);
    fs::write(root.path().join("release"), "").unwrap();
    let (reply, _) = client.reply("held").await;
    assert_eq!(reply["error"]["code"], "forbidden", "{reply}");
    assert_eq!(reply["error"]["applied"], "unknown", "{reply}");
    client.close().await;
}

#[tokio::test]
async fn an_unconfigured_probe_is_unavailable() {
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    let session = authenticate(&state).await;
    let mut client = connect(state, &session);
    assert_eq!(
        call(&mut client).await["error"]["code"],
        "temporarily_unavailable"
    );
    client.close().await;
}

#[tokio::test]
async fn a_failed_audit_prevents_starting_the_provider() {
    let (root, mut client, _) = configured(MembershipRole::Admin, "read").await;
    fs::write(root.path().join("audit"), "occupied").unwrap();
    let refused = call(&mut client).await;
    assert_eq!(refused["error"]["code"], "audit_unavailable");
    assert_eq!(refused["error"]["applied"], "no");
    assert!(!root.path().join("started").exists());
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_admin_must_match_both_registration_identifiers() {
    for (organization, principal) in [("other", "principal"), ("organization", "other")] {
        let (root, mut client, _) =
            bound(MembershipRole::Admin, "read", organization, principal).await;
        assert_eq!(
            call(&mut client).await["error"]["code"],
            "temporarily_unavailable"
        );
        assert!(!root.path().join("started").exists());
        client.close().await;
    }
}

fn records(root: &TempDir) -> Vec<Value> {
    fs::read_dir(root.path().join("audit"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|path| serde_json::from_slice(&fs::read(path).unwrap()).unwrap())
        .collect()
}

#[tokio::test]
async fn uncertain_cleanup_holds_the_registration_until_a_confirmed_retry() {
    for (scenario, expected) in [("read", "Readable"), ("local", "Unavailable")] {
        let (root, probe) = registration(scenario, "organization", "principal");
        let (mut client, _) =
            start_client(MembershipRole::Admin, probe.uncertain_cleanups(1).0).await;
        assert_eq!(
            call(&mut client).await["error"]["code"],
            "temporarily_unavailable"
        );
        let evidence = records(&root);
        let ran = evidence
            .iter()
            .find(|r| r["phase"].get("Ran").is_some())
            .unwrap();
        assert_eq!(
            ran["phase"]["Ran"],
            json!({"exchange":expected,"cleanup":"Uncertain"})
        );
        fs::remove_file(root.path().join("started")).unwrap();
        assert_eq!(
            call(&mut client).await["error"]["code"],
            "temporarily_unavailable"
        );
        assert!(!root.path().join("started").exists());
        assert!(records(&root).iter().any(|r| r["phase"]["Retry"]
            == json!({"original":ran["operation"],"cleanup":{"Confirmed":{"forced":true}}})));
        fs::write(root.path().join("scenario"), "read").unwrap();
        assert_eq!(call(&mut client).await["payload"], json!({"readable":true}));
        client.close().await;
    }
}

async fn started(root: &TempDir) {
    timeout(EXPECTED, async {
        while !root.path().join("started").exists() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn failed_final_audit_suppresses_the_readable_reply() {
    let (root, mut client, _) = configured(MembershipRole::Admin, "held").await;
    client.send("held", "providers.probe", json!({}));
    started(&root).await;
    fs::rename(root.path().join("audit"), root.path().join("original")).unwrap();
    fs::write(root.path().join("audit"), "occupied").unwrap();
    fs::write(root.path().join("release"), "").unwrap();
    let refused = client.reply("held").await.0;
    assert_eq!(refused["error"]["code"], "audit_unavailable");
    assert_eq!(refused["error"]["applied"], "unknown");
    client.close().await;
}

#[tokio::test]
async fn dropping_the_waiter_keeps_the_child_owned_until_audited_cleanup() {
    let (root, probe) = registration("held", "organization", "principal");
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    let session = authenticate(&state).await;
    let state = state.with_provider_probe(probe);
    let mut client = connect(state.clone(), &session);
    let caller = nessa_gateway_frame::testing::owner(session);
    let _browser = state
        .browsers
        .keep(caller.connection(), state.browser.clone());
    let waiter = tokio::spawn(async move {
        let params = serde_json::from_value(json!({})).unwrap();
        crate::product::TrackerAccess::over(state)
            .probe(&caller, params)
            .await
    });
    started(&root).await;
    waiter.abort();
    assert!(waiter.await.is_err());
    assert_eq!(
        call(&mut client).await["error"]["code"],
        "temporarily_unavailable"
    );
    fs::write(root.path().join("release"), "").unwrap();
    timeout(EXPECTED, async {
        while records(&root).len() < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(records(&root)
        .iter()
        .any(|r| r["phase"]["Ran"]["cleanup"].get("Confirmed").is_some()));
    client.close().await;
}

#[tokio::test]
async fn audit_outage_blocks_launch_but_allows_cleanup_until_release() {
    for uncertain in [1, 2] {
        let (root, probe) = registration("read", "organization", "principal");
        let (probe, cleanups) = probe.uncertain_cleanups(uncertain);
        let (mut client, _) = start_client(MembershipRole::Admin, probe).await;
        assert_eq!(
            call(&mut client).await["error"]["code"],
            "temporarily_unavailable"
        );
        fs::remove_file(root.path().join("started")).unwrap();
        let audit = root.path().join("audit");
        let original = root.path().join("original");
        fs::rename(&audit, &original).unwrap();
        fs::write(&audit, "occupied").unwrap();
        assert_eq!(
            call(&mut client).await["error"]["code"],
            "audit_unavailable"
        );
        assert_eq!(cleanups.load(Ordering::SeqCst), 2);
        assert!(!root.path().join("started").exists());
        fs::remove_file(&audit).unwrap();
        fs::rename(original, audit).unwrap();
        if uncertain == 2 {
            assert_eq!(
                call(&mut client).await["error"]["code"],
                "temporarily_unavailable"
            );
            assert!(!root.path().join("started").exists());
        }
        assert_eq!(call(&mut client).await["payload"], json!({"readable":true}));
        client.close().await;
    }
}

fn operation(row: &Value) -> Uuid {
    assert_eq!(row["organization"], "organization");
    assert_eq!(row["principal"], "principal");
    assert_eq!(row["credential_id"], "credential");
    Uuid::parse_str(row["operation"].as_str().unwrap()).unwrap()
}

fn failed_attempt(root: &TempDir, phase: &str) -> Uuid {
    assert!(!root.path().join("started").exists());
    let rows = records(root);
    assert_eq!(rows.len(), 2);
    let id = operation(&rows[0]);
    assert_eq!(operation(&rows[1]), id);
    assert!(rows.iter().any(|row| row["phase"] == "Started"));
    assert!(rows.iter().any(|row| row["phase"] == phase));
    id
}

async fn recovered(root: &TempDir, mut client: Client, previous: Uuid) {
    assert_eq!(call(&mut client).await["payload"], json!({"readable":true}));
    assert!(root.path().join("started").exists());
    let rows = records(root);
    assert_eq!(rows.len(), 4);
    let retry: Vec<_> = rows
        .iter()
        .filter(|row| operation(row) != previous)
        .collect();
    assert_eq!(retry.len(), 2);
    assert_eq!(operation(retry[0]), operation(retry[1]));
    assert!(retry.iter().any(|row| row["phase"] == "Started"));
    assert!(retry
        .iter()
        .any(|row| row["phase"]["Ran"]["exchange"] == "Readable"));
    client.close().await;
}

#[tokio::test]
async fn spec_provider_007_lost_admission_after_intent_never_launches() {
    let (root, probe) = registration("read", "organization", "principal");
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    let session = authenticate(&state).await;
    let revoke = authority.clone();
    let (probe, launches) = probe.observe_first_intent(move || grants(&revoke, &["machines.read", "agents.read"]));
    let mut client = connect(state.with_provider_probe(probe), &session);
    let refused = call(&mut client).await;
    assert_eq!(refused["error"]["code"], "forbidden");
    assert_eq!(refused["error"]["applied"], "no");
    assert_eq!(launches.load(Ordering::SeqCst), 0);
    let operation = failed_attempt(&root, "NotLaunched");
    grants(&authority, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    recovered(&root, client, operation).await;
    assert_eq!(launches.load(Ordering::SeqCst), 1);
}

fn signed_in_browser(
    mut state: ProductRouteState,
    session: &AuthenticatedSession,
) -> (ProductRouteState, Arc<AtomicBool>) {
    let origin = "https://127.0.0.1:1443".to_owned();
    let present = Arc::new(AtomicBool::new(true));
    let store = Arc::new(PresenceStore {
        present: present.clone(),
        session: BrowserSessionState::new(
            session.context().credential_id().clone(),
            BrowserSessionOrigin::new(origin.clone()).unwrap(),
            100,
        )
        .unwrap(),
    });
    state = state.with_browser_sessions(store);
    state.browser.session_id = Some("a".repeat(64));
    state.browser.session_origin = Some(origin);
    (state, present)
}

#[tokio::test]
async fn spec_workarea_043_a_browser_that_signs_out_meanwhile_launches_nothing() {
    let (root, probe) = registration("read", "organization", "principal");
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    let session = authenticate(&state).await;
    let present: Arc<std::sync::OnceLock<Arc<AtomicBool>>> = Arc::default();
    let leaving = present.clone();
    let (probe, launches) = probe.observe_first_intent(move || {
        leaving.get().unwrap().store(false, Ordering::SeqCst);
    });
    let composed = state.with_provider_probe(probe);
    let trackers = crate::product::TrackerAccess::over(composed.clone());
    let (state, signed_in) = signed_in_browser(composed, &session);
    present.set(signed_in).unwrap();
    let caller = nessa_gateway_frame::testing::owner(session);
    let _browser = state
        .browsers
        .keep(caller.connection(), state.browser.clone());
    let params = serde_json::from_value(json!({})).unwrap();
    let refused = trackers.probe(&caller, params).await;
    assert!(matches!(
        refused,
        Err(nessa_issues_wire::ProbeRefused::NotAsked(_))
    ));
    assert_eq!(launches.load(Ordering::SeqCst), 0);
    failed_attempt(&root, "NotLaunched");
}

#[tokio::test]
async fn spec_workarea_043_a_connection_that_ended_launches_nothing() {
    let (root, probe) = registration("read", "organization", "principal");
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    let session = authenticate(&state).await;
    let state = state.with_provider_probe(probe);
    let caller = nessa_gateway_frame::testing::owner(session);
    let params = serde_json::from_value(json!({})).unwrap();
    let areas = crate::product::TrackerAccess::over(state);
    assert!(areas.probe(&caller, params).await.is_err());
    assert!(!root.path().join("started").exists());
}

#[tokio::test]
async fn spec_provider_007_missing_executable_releases_registration_for_retry() {
    let (root, probe) = registration("read", "organization", "principal");
    let (probe, launches) = probe.observe_first_intent(|| {});
    let (mut client, _) = start_client(MembershipRole::Admin, probe).await;
    let program = root.path().join("provider");
    let saved = root.path().join("saved");
    fs::rename(&program, &saved).unwrap();
    assert_eq!(
        call(&mut client).await["error"]["code"],
        "temporarily_unavailable"
    );
    assert_eq!(launches.load(Ordering::SeqCst), 1);
    let operation = failed_attempt(&root, "StartFailed");
    fs::rename(saved, program).unwrap();
    recovered(&root, client, operation).await;
    assert_eq!(launches.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn spec_provider_010_process_only() {
    let (_root, probe) = registration("local", "organization", "principal");
    let (state, authority) = fixture(MembershipRole::Admin);
    grants(&authority, &nessa_types::permissions::manage_and(&["machines.read", "agents.read"]));
    let session = authenticate(&state).await;
    let current = || async { admit_now(&state, &session, "providers.probe").await.ok() };
    assert!(
        probe
            .observe_local_handshake(&session, Some("localOnly"), current())
            .await
    );
    assert!(
        !probe
            .observe_local_handshake(&session, None, current())
            .await
    );
    let revoke = async {
        grants(&authority, &["machines.read", "agents.read"]);
        current().await
    };
    assert!(
        !probe
            .observe_local_handshake(&session, Some("localOnly"), revoke)
            .await
    );
}

#[path = "binding.rs"]
mod binding;

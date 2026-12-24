//! Hostile provider responses cross real HTTP; no live account or VM is used.
use crate::workspaces::{
    application::{Provider, RestCause},
    domain::{
        AdmissionRefusal, AdmissionRejection, BoatConnection, CloudAccount, Failure,
        RefusalDisposition, VmSpec,
    },
    infrastructure::BoatProvider,
};
use axum::{
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio::task::JoinHandle;

const VM: &str = "bx_23456789";

#[derive(Clone)]
struct DiagnosticOutput(Arc<Mutex<Vec<u8>>>);
impl std::io::Write for DiagnosticOutput {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Creation and info are separate messages: a cold creation is not a ready
/// GET fixture relabelled as POST. Each rejection retains its actual stage.
#[tokio::test]
async fn cold_receipt_diagnostics_distinguish_stages_without_values_or_unknown_keys() {
    use tracing::instrument::WithSubscriber;
    for (case, stage, field, kind) in [
        (0, "create_decode", "memoryGB", "string"),
        (1, "info_validation", "setupStatus", "string"),
        (2, "info_decode", "giftLimitNotice", "object"),
        (3, "info_validation", "network", "object"),
        (4, "create_validation", "status", "string"),
        (5, "create_validation", "state", "string"),
        (6, "info_validation", "state", "string"),
        (7, "create_validation", "environment", "not_collected"),
        (8, "info_validation", "environment", "not_collected"),
    ] {
        let server = server().await;
        let mut cold = json!({"sandbox":{
            "id":VM,"state":"provisioning","environment":"nessa","environmentVersion":2
        }});
        {
            let mut state = server.state.lock().unwrap();
            match case {
                0 => cold["sandbox"]["memoryGB"] = json!("SENTINEL_CREATE_VALUE"),
                1 => state.receipt["sandbox"]["setupStatus"] = json!("SENTINEL_SETUP_VALUE"),
                2 => state.receipt["giftLimitNotice"] = json!({"value":"SENTINEL_NOTICE_VALUE"}),
                3 => state.receipt["sandbox"]["network"]["mode"] = json!("SENTINEL_NETWORK"),
                4 => state.creation_ack["status"] = json!("SENTINEL_ACK_VALUE"),
                5 => cold["sandbox"]["state"] = json!("SENTINEL_CREATE_STATE"),
                6 => state.receipt["sandbox"]["state"] = json!("SENTINEL_INFO_STATE"),
                7 => cold["sandbox"]["environment"] = json!("SENTINEL_BAD_\u{80}"),
                _ => state.receipt["sandbox"]["environment"] = json!("SENTINEL_BAD_\u{80}"),
            }
            state.receipt["sandbox"]["UNTRUSTED_FIELD_SECRET"] = json!("SENTINEL_UNKNOWN_VALUE");
            state.creation_receipt = Some(cold);
        }
        let output = Arc::new(Mutex::new(Vec::new()));
        let writer = output.clone();
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_writer(move || DiagnosticOutput(writer.clone()))
            .finish();
        let receipt = server
            .provider
            .create(&account(), &spec(), "fixture-thread")
            .with_subscriber(subscriber)
            .await
            .unwrap();
        assert_eq!(
            receipt.refusal.unwrap().cause(),
            AdmissionRefusal::InvalidReceipt
        );
        assert_eq!(server.state.lock().unwrap().commands, 0);
        let text = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert!(text.contains(&format!("stage=\"{stage}\"")), "{text}");
        assert!(text.contains(&format!("field=\"{field}\"")), "{text}");
        assert!(
            text.contains(&format!("observed_type=\"{kind}\"")),
            "{text}"
        );
        assert!(!text.contains("SENTINEL"), "{text}");
        assert!(!text.contains("UNTRUSTED_FIELD_SECRET"), "{text}");
        assert!(!text.contains("fixture-token"), "{text}");
    }
}

#[tokio::test]
async fn cold_creation_with_a_separate_valid_info_receipt_is_admitted() {
    let server = server().await;
    server.state.lock().unwrap().creation_receipt = Some(json!({"sandbox":{
        "id":VM,"state":"provisioning","environment":"nessa","environmentVersion":2
    }}));
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert!(receipt.refusal.is_none());
    assert_eq!(server.state.lock().unwrap().commands, 0);
}

/// The API's create acknowledgement precedes readiness and the wipe. No
/// command is issued while the inherited disk is still being sanitized.
#[tokio::test]
async fn cold_snapshot_waits_for_ready_then_requires_a_clean_security_receipt() {
    let server = server().await;
    {
        let mut state = server.state.lock().unwrap();
        for phase in ["provisioning", "provisioned", "cloning"] {
            let mut pending = sandbox();
            pending["sandbox"]["state"] = json!(phase);
            pending["sandbox"]["wipePendingUntilRestart"] = json!(true);
            state.startup_receipts.push_back(pending);
        }
    }
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert!(receipt.refusal.is_none());
    assert_eq!(receipt.disposition, RefusalDisposition::RollbackNewVm);
    let state = server.state.lock().unwrap();
    assert_eq!(state.created, 1);
    assert_eq!(state.resumed, 0);
    assert_eq!(state.commands, 0);
    assert_eq!(state.info_reads, 5); // three pending, ready, final strict receipt
}

/// A new VM still wiping what its image carried is stopped, not refused:
/// waking it is the restart that ends the wipe, and the wake checks it in
/// full before anything runs in it. One Boat replayed keeps its refusal.
#[tokio::test]
async fn a_new_vm_still_wiping_is_reported_and_checked_when_woken() {
    use tracing::instrument::WithSubscriber;
    let output = Arc::new(Mutex::new(Vec::new()));
    let writer = output.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(move || DiagnosticOutput(writer.clone()))
        .finish();
    let server = server().await;
    server.state.lock().unwrap().receipt["sandbox"]["wipePendingUntilRestart"] = json!(true);
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .with_subscriber(subscriber)
        .await
        .unwrap();
    // The adapter only reports it: the workspace decides on the stop, and
    // records it.
    assert_eq!(
        receipt.refusal.as_ref().map(AdmissionRejection::cause),
        Some(AdmissionRefusal::WipePending)
    );
    assert_eq!(receipt.disposition, RefusalDisposition::RollbackNewVm);
    let text = String::from_utf8(output.lock().unwrap().clone()).unwrap();
    assert!(text.contains("startup_phase=\"operable\""), "{text}");
    assert!(!text.contains("fixture-token"));
    assert_eq!(server.state.lock().unwrap().stopped, 0);
    server
        .provider
        .stop(&account(), VM, RestCause::Wiping)
        .await
        .unwrap();
    {
        let state = server.state.lock().unwrap();
        assert_eq!(state.stopped, 1);
        assert_eq!(state.receipt["sandbox"]["state"], json!("archived"));
    }
    // Waking resumes it, which ends the wipe, and it passes its check: what
    // fails is only this fixture's missing workspace supervisor.
    assert_eq!(
        server
            .provider
            .connect(
                &account(),
                &spec(),
                "fixture-thread",
                VM,
                &receipt.admission
            )
            .await
            .err(),
        Some(Failure::Provider)
    );
    let state = server.state.lock().unwrap();
    assert_eq!(state.resumed, 1);
    assert_eq!(state.stopped, 1, "a VM that passed is not put back");
}

#[tokio::test]
async fn a_replayed_vm_still_wiping_keeps_its_refusal() {
    use tracing::instrument::WithSubscriber;
    // Under a subscriber too: the other wiping test reads this log line, and
    // a callsite first met with no subscriber may be left switched off.
    let subscriber = tracing_subscriber::fmt()
        .with_writer(std::io::sink)
        .finish();
    let server = server().await;
    {
        let mut state = server.state.lock().unwrap();
        state.receipt["sandbox"]["wipePendingUntilRestart"] = json!(true);
        state.creation_ack = json!({"ok":true,"type":"sandbox.created","status":"ready"});
    }
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .with_subscriber(subscriber)
        .await
        .unwrap();
    assert_eq!(
        receipt.refusal.map(|r| r.cause()),
        Some(AdmissionRefusal::WipePending)
    );
    assert_eq!(receipt.disposition, RefusalDisposition::RetainTarget);
    let state = server.state.lock().unwrap();
    assert_eq!(state.stopped, 0);
    assert_eq!(state.commands, 0);
}

#[tokio::test]
async fn cold_snapshot_startup_deadline_preserves_target_and_rollback_without_commands() {
    // The request timeout (45 s) is shorter than the budget, but each read
    // here answers at once: what ends it is the budget.
    let server = Arc::new(server().await);
    server.state.lock().unwrap().receipt["sandbox"]["state"] = json!("provisioning");
    let owner = server.clone();
    let opening = tokio::spawn(async move {
        owner
            .provider
            .create(&account(), &spec(), "fixture-thread")
            .await
    });
    while server.state.lock().unwrap().info_reads == 0 {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    tokio::time::pause();
    tokio::time::advance(std::time::Duration::from_secs(86)).await;
    let receipt = tokio::time::timeout(std::time::Duration::from_millis(50), opening)
        .await
        .expect("fresh startup exceeded its 85 second budget")
        .unwrap()
        .unwrap();
    assert_eq!(receipt.vm, VM);
    assert_eq!(receipt.disposition, RefusalDisposition::RollbackNewVm);
    assert_eq!(
        receipt.refusal.unwrap().cause(),
        AdmissionRefusal::ReceiptUnavailable
    );
    let state = server.state.lock().unwrap();
    assert_eq!(state.created, 1);
    assert_eq!(state.resumed, 0);
    assert_eq!(state.commands, 0);
}

#[tokio::test]
async fn fresh_snapshot_requires_operable_final_receipt_without_changing_replay_resume() {
    for state_name in [
        "error",
        "cancelled",
        "archived",
        "archiving",
        "provisioning",
    ] {
        let server = server().await;
        {
            let mut state = server.state.lock().unwrap();
            state.startup_receipts.push_back(sandbox());
            let mut final_receipt = sandbox();
            final_receipt["sandbox"]["state"] = json!(state_name);
            state.read_override = Some(final_receipt);
        }
        let receipt = server
            .provider
            .create(&account(), &spec(), "fixture-thread")
            .await
            .unwrap();
        assert_eq!(receipt.vm, VM);
        assert_eq!(receipt.disposition, RefusalDisposition::RollbackNewVm);
        assert_eq!(
            receipt.refusal.unwrap().cause(),
            AdmissionRefusal::ReceiptUnavailable,
            "{state_name}"
        );
        let state = server.state.lock().unwrap();
        assert_eq!(state.created, 1);
        assert_eq!(state.resumed, 0);
        assert_eq!(state.commands, 0);
    }
}

#[tokio::test]
async fn replayed_archived_receipt_retains_existing_resume_path_without_startup_wait() {
    let server = server().await;
    {
        let mut state = server.state.lock().unwrap();
        state.creation_ack["status"] = json!("ready");
        state.receipt["sandbox"]["state"] = json!("archived");
    }
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert!(receipt.refusal.is_none());
    assert_eq!(receipt.disposition, RefusalDisposition::RetainTarget);
    let state = server.state.lock().unwrap();
    assert_eq!(state.info_reads, 1);
    assert_eq!(state.resumed, 0);
    assert_eq!(state.commands, 0);
}

fn environment() -> Value {
    serde_json::from_str(include_str!("fixtures/boat-v1-environment.json")).unwrap()
}

fn sandbox() -> Value {
    let mut value: Value =
        serde_json::from_str(include_str!("fixtures/boat-v1-sandbox.json")).unwrap();
    value["sandbox"]["id"] = json!(VM);
    value["sandbox"]["state"] = json!("ready");
    value
}
struct State {
    environment: Value,
    receipt: Value,
    created: usize,
    resumed: usize,
    commands: usize,
    drift_on_create: bool,
    drift_on_resume: bool,
    creation_ack: Value,
    creation_receipt: Option<Value>,
    read_override: Option<Value>,
    startup_receipts: std::collections::VecDeque<Value>,
    info_reads: usize,
    expected_ttl: Option<u32>,
    /// Reads that still find an archiving VM archiving; the next finds it
    /// archived.
    archiving_reads: usize,
    /// Stops asked: the SDK puts back a VM it resumed and could not admit.
    stopped: usize,
    deleted: usize,
}
struct Server {
    provider: BoatProvider,
    state: Arc<Mutex<State>>,
    task: JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}
async fn server() -> Server {
    let state = Arc::new(Mutex::new(State {
        environment: environment(),
        receipt: sandbox(),
        created: 0,
        resumed: 0,
        commands: 0,
        drift_on_create: false,
        drift_on_resume: false,
        creation_ack: json!({"ok":true,"type":"sandbox.created","status":"provisioning"}),
        creation_receipt: None,
        read_override: None,
        startup_receipts: Default::default(),
        info_reads: 0,
        expected_ttl: Some(3600),
        archiving_reads: 0,
        stopped: 0,
        deleted: 0,
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/api/v1", listener.local_addr().unwrap());
    let env = state.clone();
    let create = state.clone();
    let read = state.clone();
    let resume = state.clone();
    let commands = state.clone();
    let stop = state.clone();
    let delete = state.clone();
    let router = Router::new()
        .route("/api/v1/me", get(|| async move { Json(json!({"ok":true,"type":"me","user":{"id":"11111111-1111-4111-8111-111111111111"}})) }))
        .route("/api/v1/environments", get(move || { let env=env.lock().unwrap().environment.clone(); async move { Json(json!({"ok":true,"type":"environments.list","environments":[env]})) } }))
        .route("/api/v1/sandboxes", post(move |headers:axum::http::HeaderMap, Json(request):Json<Value>| {
            assert_eq!(headers.get("authorization").unwrap(),"Bearer fixture-token");
            assert_eq!(headers.get("x-boat-org").unwrap(),"personal");
            assert_eq!(headers.get("idempotency-key").unwrap(),"nessa-thread-fixture-thread");
            let mut state=create.lock().unwrap();
            assert_eq!(request,json!({"type":"small","ttlSeconds":state.expected_ttl,"environment":"nessa","env":{"NESSA_THREAD_ID":"fixture-thread"},"from":"bsh_fixture","snapshots":true}));
            state.created+=1; if state.drift_on_create { state.environment["passGithub"]=json!(true); } let mut body=state.creation_receipt.as_ref().unwrap_or(&state.receipt).clone(); for field in ["ok","type","status"] {body.as_object_mut().unwrap().remove(field);} for (field,value) in state.creation_ack.as_object().unwrap() {body[field.as_str()]=value.clone();} body["ttlSeconds"]=json!(state.expected_ttl); async { Json(body) } }))
        .route("/api/v1/sandboxes/{id}", get(move || { let mut state=read.lock().unwrap(); state.info_reads+=1; if state.receipt["sandbox"]["state"]==json!("archiving") { if state.archiving_reads==0 { state.receipt["sandbox"]["state"]=json!("archived"); } else { state.archiving_reads-=1; } } let body=state.startup_receipts.pop_front().unwrap_or_else(|| state.read_override.as_ref().unwrap_or(&state.receipt).clone()); async { Json(body) } }).delete(move |headers:axum::http::HeaderMap| { assert_eq!(headers.get("x-ascii-confirm-delete").unwrap(),VM); delete.lock().unwrap().deleted+=1; async { axum::http::StatusCode::FORBIDDEN } }))
        .route("/api/v1/sandboxes/{id}/resume", post(move |Json(request):Json<Value>| { let mut state=resume.lock().unwrap(); assert_eq!(request["ttlSeconds"],json!(state.expected_ttl)); state.resumed+=1; state.receipt["sandbox"]["wipePendingUntilRestart"]=json!(false); if state.drift_on_resume { state.environment["passSecrets"]=json!(true); } state.receipt["sandbox"]["state"]=json!("ready"); async move { Json(json!({"ok":true,"type":"sandbox.resumed","id":VM,"status":"ready"})) } }))
        .route("/api/v1/sandboxes/{id}/stop", post(move || { let mut state=stop.lock().unwrap(); state.stopped+=1; state.receipt["sandbox"]["state"]=json!("archived"); async { Json(json!({"ok":true,"type":"sandbox.stopped","id":VM,"status":"archived"})) } }))
        .fallback(move || { commands.lock().unwrap().commands+=1; async { axum::http::StatusCode::FORBIDDEN } });
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let provider = BoatProvider { api_base: base };
    Server {
        provider,
        state,
        task,
    }
}
fn connection() -> BoatConnection {
    BoatConnection::new("fixture-token".into(), "nessa".into(), "bsh_fixture".into()).unwrap()
}
fn account() -> CloudAccount {
    CloudAccount::Boat(connection().account)
}
fn spec() -> VmSpec {
    connection().new_vm(
        None,
        crate::domain::VmLifetime::from_seconds(Some(3600)).unwrap(),
    )
}

#[tokio::test]
async fn admitted_creation_sends_explicit_null_for_no_automatic_stop() {
    let server = server().await;
    {
        let mut state = server.state.lock().unwrap();
        state.expected_ttl = None;
        state.receipt["sandbox"]["ttlSeconds"] = Value::Null;
    }
    let mut unlimited = spec();
    unlimited.auto_stop = crate::domain::VmLifetime::Unlimited;
    let receipt = server
        .provider
        .create(&account(), &unlimited, "fixture-thread")
        .await
        .unwrap();
    assert_eq!(receipt.vm, VM);
    assert!(receipt.refusal.is_none());
    assert_eq!(server.state.lock().unwrap().created, 1);
}

#[tokio::test]
async fn finite_creation_refuses_unenforced_provider_lifetime_before_sdk_authority() {
    for observed in [Some(Value::Null), Some(json!(0)), Some(json!(14_400)), None] {
        let server = server().await;
        {
            let mut state = server.state.lock().unwrap();
            state.expected_ttl = Some(7_200);
            if let Some(value) = observed {
                state.receipt["sandbox"]["ttlSeconds"] = value;
            } else {
                state.receipt["sandbox"]
                    .as_object_mut()
                    .unwrap()
                    .remove("ttlSeconds");
            }
        }
        let mut finite = spec();
        finite.auto_stop = crate::domain::VmLifetime::from_seconds(Some(7_200)).unwrap();
        let receipt = server
            .provider
            .create(&account(), &finite, "fixture-thread")
            .await
            .unwrap();
        assert_eq!(receipt.vm, VM);
        assert_eq!(
            receipt.refusal.as_ref().map(|rejection| rejection.cause()),
            Some(AdmissionRefusal::LifetimeNotEnforced)
        );
        let state = server.state.lock().unwrap();
        assert_eq!(state.created, 1);
        assert_eq!(state.commands, 0);
    }
}

#[tokio::test]
async fn a_shorter_provider_lifetime_satisfies_the_selected_maximum() {
    let server = server().await;
    server.state.lock().unwrap().expected_ttl = Some(7_200);
    let mut finite = spec();
    finite.auto_stop = crate::domain::VmLifetime::from_seconds(Some(7_200)).unwrap();
    let receipt = server
        .provider
        .create(&account(), &finite, "fixture-thread")
        .await
        .unwrap();
    assert!(receipt.refusal.is_none());
    assert_eq!(server.state.lock().unwrap().commands, 0);
}

#[tokio::test]
async fn full_agent_only_posture_rejects_each_extra_credential_and_setup_path_before_create() {
    let server = server().await;
    server.provider.validate(&account(), &spec()).await.unwrap();
    for (field, value) in [
        ("safeForThirdParties", json!(true)),
        ("passAgentsCredentials", json!(false)),
        ("passGithub", json!(true)),
        ("passSecrets", json!(true)),
        ("passSandboxCredentials", json!(true)),
        ("envContents", json!("ATTACK=1")),
        ("secretFiles", json!([{"path":".x","contents":"x"}])),
        ("selectedRepositories", json!([{"setupScript":"attack"}])),
        ("credentialProfileId", json!("unexpected")),
        ("proxyAiCredentials", json!(true)),
        ("access", json!("use")),
        ("access", json!({"restricted":true,"members":[]})),
        ("access", json!({"restricted":false,"members":["other"]})),
        (
            "effective",
            json!({"passGithub":true,"passSecrets":false,"passSandboxCredentials":false,"passAgentsCredentials":true}),
        ),
        ("futureCredentialSource", json!(true)),
        ("latestVersionNumber", json!(3)),
        (
            "latestVersionId",
            json!("33333333-3333-4333-8333-333333333333"),
        ),
    ] {
        let mut bad = environment();
        bad[field] = value;
        server.state.lock().unwrap().environment = bad;
        assert_eq!(
            server
                .provider
                .create(&account(), &spec(), "fixture-thread")
                .await
                .err(),
            Some(Failure::EnvironmentUnavailable),
            "{field}"
        );
    }
    for field in [
        "credentialProfileId",
        "proxyAiCredentials",
        "latestVersionNumber",
        "access",
        "effective",
    ] {
        let mut bad = environment();
        bad.as_object_mut().unwrap().remove(field);
        server.state.lock().unwrap().environment = bad;
        assert_eq!(
            server
                .provider
                .create(&account(), &spec(), "fixture-thread")
                .await
                .err(),
            Some(Failure::EnvironmentUnavailable),
            "missing {field}"
        );
    }
    for field in [
        "passGithub",
        "passSecrets",
        "passSandboxCredentials",
        "passAgentsCredentials",
    ] {
        let mut bad = environment();
        bad["effective"][field] = json!(!bad["effective"][field].as_bool().unwrap());
        server.state.lock().unwrap().environment = bad;
        assert_eq!(
            server
                .provider
                .create(&account(), &spec(), "fixture-thread")
                .await
                .err(),
            Some(Failure::EnvironmentUnavailable),
            "effective.{field}"
        );
    }
    assert_eq!(server.state.lock().unwrap().created, 0);
}

#[tokio::test]
async fn post_create_environment_drift_retains_the_real_target_but_grants_no_authority() {
    let server = server().await;
    server.state.lock().unwrap().drift_on_create = true;
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert_eq!(receipt.vm, VM);
    assert_eq!(
        receipt.refusal.map(|r| r.cause()),
        Some(AdmissionRefusal::EnvironmentUnavailable)
    );
    assert_eq!(server.state.lock().unwrap().commands, 0);
}

#[tokio::test]
async fn mismatched_vm_receipts_retain_targets_without_extending_workspace_authority() {
    let server = server().await;
    for (field, value, cause) in [
        (
            "environment",
            Value::Null,
            AdmissionRefusal::MissingEnvironment,
        ),
        (
            "environment",
            json!("other"),
            AdmissionRefusal::WrongEnvironment,
        ),
        (
            "environmentVersion",
            Value::Null,
            AdmissionRefusal::MissingVersion,
        ),
        (
            "environmentVersion",
            json!(3),
            AdmissionRefusal::WrongVersion,
        ),
        (
            "environmentVersion",
            json!(4_294_967_296_u64),
            AdmissionRefusal::InvalidReceipt,
        ),
        (
            "memoryGB",
            json!("invalid"),
            AdmissionRefusal::InvalidReceipt,
        ),
        ("state", json!("unknown"), AdmissionRefusal::InvalidReceipt),
        (
            "network",
            json!({"mode":"deny","allow":[],"inbound":"open","source":"default"}),
            AdmissionRefusal::InvalidReceipt,
        ),
        (
            "network",
            json!({"mode":"open","allow":[],"inbound":"closed","source":"default"}),
            AdmissionRefusal::InvalidReceipt,
        ),
        (
            "team",
            json!({"id":"other","name":"Other"}),
            AdmissionRefusal::InvalidReceipt,
        ),
        (
            "visibility",
            json!("shared"),
            AdmissionRefusal::InvalidReceipt,
        ),
        (
            "setupStatus",
            json!("running"),
            AdmissionRefusal::InvalidReceipt,
        ),
    ] {
        let mut body = sandbox();
        body["sandbox"][field] = value;
        server.state.lock().unwrap().receipt = body;
        let receipt = server
            .provider
            .create(&account(), &spec(), "fixture-thread")
            .await
            .unwrap();
        assert_eq!(receipt.vm, VM);
        assert_eq!(receipt.refusal.map(|r| r.cause()), Some(cause), "{field}");
    }
    assert_eq!(server.state.lock().unwrap().commands, 0);
}

#[tokio::test]
async fn a_detail_boat_adds_later_refuses_no_vm() {
    let server = server().await;
    server.state.lock().unwrap().receipt["sandbox"]["futureDetail"] = json!({"on": true});
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert_eq!(receipt.vm, VM);
    assert_eq!(receipt.refusal, None);
}

#[tokio::test]
async fn reconnect_refuses_changed_environment_identity_before_resume() {
    let server = server().await;
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert_eq!(receipt.refusal, None);
    {
        let mut state = server.state.lock().unwrap();
        state.receipt["sandbox"]["state"] = json!("archived");
        state.environment["id"] = json!("33333333-3333-4333-8333-333333333333");
    }
    assert_eq!(
        server
            .provider
            .connect(
                &account(),
                &spec(),
                "fixture-thread",
                VM,
                &receipt.admission
            )
            .await
            .err(),
        Some(Failure::AdmissionRejected(
            crate::workspaces::domain::AdmissionRejection::new(
                AdmissionRefusal::EnvironmentChanged,
                None
            )
        ))
    );
    let state = server.state.lock().unwrap();
    assert_eq!(state.resumed, 0);
    assert_eq!(state.commands, 0);
}

#[tokio::test]
async fn resume_rechecks_environment_before_any_sdk_command_or_grant() {
    let server = server().await;
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    {
        let mut state = server.state.lock().unwrap();
        state.receipt["sandbox"]["state"] = json!("archived");
        state.drift_on_resume = true;
    }
    assert_eq!(
        server
            .provider
            .connect(
                &account(),
                &spec(),
                "fixture-thread",
                VM,
                &receipt.admission
            )
            .await
            .err(),
        Some(Failure::AdmissionRejected(
            crate::workspaces::domain::AdmissionRejection::new(
                AdmissionRefusal::EnvironmentUnavailable,
                None
            )
        ))
    );
    let state = server.state.lock().unwrap();
    assert_eq!(state.resumed, 1);
    assert_eq!(state.stopped, 1, "the VM it woke and refused is put back");
    assert_eq!(state.commands, 0);
}

/// A VM still stopping from its thread's last rest is waited out, then
/// resumed, and checked again before anything runs in it.
#[tokio::test]
async fn a_vm_still_stopping_is_resumed_once_it_has_stopped() {
    let server = server().await;
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    {
        let mut state = server.state.lock().unwrap();
        state.receipt["sandbox"]["state"] = json!("archiving");
        state.archiving_reads = 2;
        // Stops the opening after the resume, before any SDK command.
        state.drift_on_resume = true;
    }
    assert!(matches!(
        server
            .provider
            .connect(
                &account(),
                &spec(),
                "fixture-thread",
                VM,
                &receipt.admission
            )
            .await,
        Err(Failure::AdmissionRejected(_))
    ));
    let state = server.state.lock().unwrap();
    assert_eq!(state.archiving_reads, 0, "it waited while the VM stopped");
    assert_eq!(state.resumed, 1, "then resumed it");
    assert_eq!(state.stopped, 1, "the VM it woke and refused is put back");
    assert_eq!(state.commands, 0);
}

#[tokio::test]
async fn archived_resume_sends_explicit_null_after_lifetime_changes() {
    let server = server().await;
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    {
        let mut state = server.state.lock().unwrap();
        state.receipt["sandbox"]["state"] = json!("archived");
        state.expected_ttl = None;
        state.drift_on_resume = true;
    }
    let mut unlimited = spec();
    unlimited.auto_stop = crate::domain::VmLifetime::Unlimited;
    assert!(matches!(
        server
            .provider
            .connect(
                &account(),
                &unlimited,
                "fixture-thread",
                VM,
                &receipt.admission
            )
            .await,
        Err(Failure::AdmissionRejected(_))
    ));
    assert_eq!(server.state.lock().unwrap().resumed, 1);
}

#[tokio::test]
async fn archived_resume_refuses_an_unenforced_finite_lifetime_before_sdk_authority() {
    let server = server().await;
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    {
        let mut state = server.state.lock().unwrap();
        state.receipt["sandbox"]["state"] = json!("archived");
        state.receipt["sandbox"]["ttlSeconds"] = Value::Null;
        state.expected_ttl = Some(7_200);
    }
    let mut finite = spec();
    finite.auto_stop = crate::domain::VmLifetime::from_seconds(Some(7_200)).unwrap();
    let result = server
        .provider
        .connect(
            &account(),
            &finite,
            "fixture-thread",
            VM,
            &receipt.admission,
        )
        .await;
    assert!(matches!(
        result,
        Err(Failure::AdmissionRejected(rejection))
            if rejection.cause() == AdmissionRefusal::LifetimeNotEnforced
    ));
    let state = server.state.lock().unwrap();
    assert_eq!(state.resumed, 1);
    assert_eq!(state.stopped, 1, "the VM it woke and refused is put back");
    assert_eq!(state.commands, 0);
}

#[tokio::test]
async fn an_active_vm_keeps_its_original_lifetime_after_settings_change() {
    let server = server().await;
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    let mut changed = spec();
    changed.auto_stop = crate::domain::VmLifetime::from_seconds(Some(7_200)).unwrap();
    let result = server
        .provider
        .connect(
            &account(),
            &changed,
            "fixture-thread",
            VM,
            &receipt.admission,
        )
        .await;
    assert!(matches!(result, Err(Failure::Provider)));
    let state = server.state.lock().unwrap();
    assert_eq!(state.resumed, 0);
    assert!(state.commands > 0);
}

#[tokio::test]
async fn a_personal_vm_without_stored_logins_does_not_gain_extra_authority() {
    let server = server().await;
    server.state.lock().unwrap().receipt["sandbox"]["holdsCreatorLogins"] = json!(false);
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert_eq!(receipt.refusal, None);
    server.state.lock().unwrap().receipt["sandbox"]
        .as_object_mut()
        .unwrap()
        .remove("holdsCreatorLogins");
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert_eq!(
        receipt.refusal.map(|r| r.cause()),
        Some(AdmissionRefusal::InvalidReceipt)
    );
    assert_eq!(server.state.lock().unwrap().commands, 0);
}

#[tokio::test]
async fn replayed_or_unrecognized_creation_receipts_do_not_authorize_rollback() {
    let server = server().await;
    for ack in [
        json!({"ok":true,"type":"sandbox.created","status":"ready"}),
        json!({"ok":false,"type":"sandbox.created","status":"provisioning"}),
        json!({"ok":true,"type":"unrecognized","status":"provisioning"}),
        json!({"ok":true,"type":"sandbox.created","status":"unrecognized"}),
        json!({"type":"sandbox.created","status":"provisioning"}),
        json!({"ok":true,"status":"provisioning"}),
        json!({"ok":true,"type":"sandbox.created"}),
    ] {
        {
            let mut state = server.state.lock().unwrap();
            state.creation_ack = ack;
            state.receipt["sandbox"]["environmentVersion"] = json!(3);
        }
        let receipt = server
            .provider
            .create(&account(), &spec(), "fixture-thread")
            .await
            .unwrap();
        assert_eq!(receipt.vm, VM);
        assert_eq!(receipt.disposition, RefusalDisposition::RetainTarget);
        assert!(receipt.refusal.is_some());
    }
    assert_eq!(server.state.lock().unwrap().commands, 0);
}

#[tokio::test]
async fn oversized_vm_bodies_are_bounded_without_losing_a_previously_received_target() {
    let server = server().await;
    let mut large = sandbox();
    large["sandbox"]["labels"] = json!({"padding":"x".repeat(65_537)});
    server.state.lock().unwrap().receipt = large.clone();
    assert_eq!(
        server
            .provider
            .create(&account(), &spec(), "fixture-thread")
            .await
            .err(),
        Some(Failure::ProvisioningUncertain)
    );
    {
        let mut state = server.state.lock().unwrap();
        state.receipt = sandbox();
        state.read_override = Some(large);
    }
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    assert_eq!(receipt.vm, VM);
    assert_eq!(
        receipt.refusal.map(|r| r.cause()),
        Some(AdmissionRefusal::InvalidReceipt)
    );
    assert_eq!(server.state.lock().unwrap().commands, 0);
}

/// Nessa admits only its own environment: another name is refused before
/// Boat is asked anything, so nothing is made for it.
#[tokio::test]
async fn another_environment_is_refused_before_anything_is_asked() {
    let server = server().await;
    let mut other = spec();
    other.environment = "agents".into();
    assert_eq!(
        server.provider.validate(&account(), &other).await,
        Err(Failure::EnvironmentUnavailable)
    );
    assert_eq!(
        server
            .provider
            .create(&account(), &other, "fixture-thread")
            .await
            .err(),
        Some(Failure::EnvironmentUnavailable)
    );
    let state = server.state.lock().unwrap();
    assert_eq!(state.created, 0);
    assert_eq!(state.info_reads, 0);
}

/// A rest stops the VM through the SDK's machines; a rollback deletes only
/// by the VM it names, and is never reported as confirmed.
#[tokio::test]
async fn rest_stops_and_rollback_deletes_without_confirming() {
    use crate::workspaces::application::RestCause;
    let server = server().await;
    let receipt = server
        .provider
        .create(&account(), &spec(), "fixture-thread")
        .await
        .unwrap();
    server
        .provider
        .stop(&account(), VM, RestCause::Idle)
        .await
        .unwrap();
    assert_eq!(server.state.lock().unwrap().stopped, 1);
    assert!(server
        .provider
        .remove(&account(), VM, &receipt.admission)
        .await
        .is_err());
    let state = server.state.lock().unwrap();
    assert_eq!(state.deleted, 1);
    assert_eq!(state.commands, 0);
}

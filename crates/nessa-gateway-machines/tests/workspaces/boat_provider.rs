use crate::workspaces::{
    application::BoxCloud,
    domain::{Agent37Connection, BoatConnection, CloudConnection, Failure},
    infrastructure::BoatProvider,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use workspace_sdk::{
    domain::machines::{Lifetime, MachineError, MachineKey, MachineRequest, Removal},
    testing::MemoryRetiredKeys,
};

const VM: &str = "bx_23456789";

#[derive(Default)]
struct Boat {
    environment: Value,
    vm: Option<Value>,
    asked: Vec<(String, Value)>,
}
type Shared = Arc<Mutex<Boat>>;

fn environment() -> Value {
    serde_json::from_str(include_str!("fixtures/boat-v1-environment.json")).unwrap()
}

async fn make(
    State(boat): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    let mut answer: Value =
        serde_json::from_str(include_str!("fixtures/boat-v1-sandbox.json")).unwrap();
    answer["sandbox"]["id"] = json!(VM);
    answer["sandbox"]["state"] = json!("ready");
    answer["sandbox"]["ttlSeconds"] = Value::Null;
    answer["sandbox"]["labels"] = body["labels"].clone();
    let key = headers["idempotency-key"].to_str().unwrap().to_owned();
    let mut boat = boat.lock().unwrap();
    boat.asked.push((key, body));
    boat.vm = Some(answer["sandbox"].clone());
    answer["type"] = json!("sandbox.created");
    answer["status"] = json!("provisioning");
    answer["ok"] = json!(true);
    answer["ttlSeconds"] = Value::Null;
    Json(answer)
}

async fn all(State(boat): State<Shared>, Query(_): Query<HashMap<String, String>>) -> Json<Value> {
    let vms: Vec<Value> = boat.lock().unwrap().vm.iter().cloned().collect();
    Json(json!({"ok": true, "type": "sandbox.list", "sandboxes": vms}))
}

async fn one(State(boat): State<Shared>, Path(_): Path<String>) -> (StatusCode, Json<Value>) {
    let vm = boat.lock().unwrap().vm.clone();
    let mut answer: Value =
        serde_json::from_str(include_str!("fixtures/boat-v1-sandbox.json")).unwrap();
    match vm {
        Some(vm) => {
            answer["sandbox"] = vm;
            (StatusCode::OK, Json(answer))
        }
        None => {
            let error = json!({"code": "not_found", "message": "no"});
            (
                StatusCode::NOT_FOUND,
                Json(json!({"ok": false, "error": error})),
            )
        }
    }
}

async fn gone(State(boat): State<Shared>, Path(_): Path<String>) -> (StatusCode, Json<Value>) {
    boat.lock().unwrap().vm = None;
    let operation = json!({
        "id": "op_1", "kind": "sandbox", "targetId": VM, "reason": "requested",
        "status": "pending", "attemptCount": 0, "requestedAt": "2026-12-23T08:00:00Z",
        "completedAt": null,
    });
    let body = json!({"ok": true, "type": "deletion.accepted", "operation": operation});
    (StatusCode::ACCEPTED, Json(body))
}

async fn boat() -> (BoatProvider, Shared) {
    let shared = Shared::default();
    shared.lock().unwrap().environment = environment();
    let router = Router::new()
        .route(
            "/api/v1/me",
            get(|| async {
                Json(json!({"ok": true, "type": "me", "user": {"id": "11111111-1111-4111-8111-111111111111"}}))
            }),
        )
        .route(
            "/api/v1/environments",
            get(|State(boat): State<Shared>| async move {
                let environment = boat.lock().unwrap().environment.clone();
                Json(json!({"ok": true, "type": "environments.list", "environments": [environment]}))
            }),
        )
        .route("/api/v1/sandboxes", get(all).post(make))
        .route("/api/v1/sandboxes/{id}", get(one).delete(gone))
        .with_state(shared.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let api_base = format!("http://{}/api/v1", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let provider = BoatProvider {
        api_base,
        image: Some("bsh_fixture"),
        retired: Arc::new(MemoryRetiredKeys::default()),
    };
    (provider, shared)
}

fn connection(environment: &str) -> CloudConnection {
    let connection =
        BoatConnection::new("fixture-token".into(), environment.into(), "old".into()).unwrap();
    CloudConnection::Boat(connection)
}

#[tokio::test]
async fn a_box_is_asked_of_boat_under_its_key_with_no_lifetime() {
    let (provider, shared) = boat().await;
    let connection = connection("nessa");
    let made_from = provider.new_box(&connection);
    let machines = provider.machines(&connection, &made_from).unwrap();
    let request = MachineRequest::builder(&made_from.template, Lifetime::Unlimited)
        .build()
        .unwrap();
    let key = MachineKey::new("box-1111-1").unwrap();
    let made = machines.create(&request, &key).await.unwrap();
    assert_eq!(made.refusal(), None);
    assert_eq!(made.machine().id(), Some(VM));
    let (idempotency, body) = shared.lock().unwrap().asked[0].clone();
    assert_eq!(idempotency, "box-1111-1");
    assert_eq!(body["type"], "small");
    assert_eq!(body["environment"], "nessa");
    assert_eq!(body["from"], "bsh_fixture");
    assert_eq!(body["ttlSeconds"], Value::Null);
    let again = machines.create(&request, &key).await.unwrap();
    assert_eq!(again.machine().id(), Some(VM));
    assert_eq!(shared.lock().unwrap().asked.len(), 1);
    let mut removed = machines.remove(made.machine()).await.unwrap();
    while removed == Removal::Pending {
        removed = machines.remove(made.machine()).await.unwrap();
    }
    assert_eq!(
        machines.create(&request, &key).await.unwrap_err(),
        MachineError::KeyRetired
    );
}

#[tokio::test]
async fn an_environment_that_hands_out_logins_is_refused_before_anything_is_made() {
    let (provider, shared) = boat().await;
    provider.validate(&connection("nessa")).await.unwrap();
    shared.lock().unwrap().environment["passGithub"] = json!(true);
    assert_eq!(
        provider.validate(&connection("nessa")).await,
        Err(Failure::EnvironmentUnavailable)
    );
    assert!(shared.lock().unwrap().asked.is_empty());
}

#[tokio::test]
async fn another_environment_or_cloud_is_refused_before_anything_is_asked() {
    let provider = BoatProvider {
        api_base: "http://127.0.0.1:9/api/v1".into(),
        image: None,
        retired: Arc::new(MemoryRetiredKeys::default()),
    };
    assert_eq!(
        provider.validate(&connection("agents")).await,
        Err(Failure::EnvironmentUnavailable)
    );
    let agent37 = Agent37Connection::new(
        "key".into(),
        b"-".to_vec(),
        "ssh-ed25519 AAAA".into(),
        "nessa@1".into(),
    )
    .unwrap();
    let agent37 = CloudConnection::Agent37(agent37);
    let made_from = provider.new_box(&connection("nessa"));
    assert_eq!(
        provider.machines(&agent37, &made_from).err(),
        Some(MachineError::InvalidInput)
    );
}

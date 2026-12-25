use crate::workspaces::{
    application::BoxCloud,
    domain::{Agent37Connection, BoatConnection, CloudConnection, Failure},
    infrastructure::Agent37Provider,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use workspace_sdk::{
    domain::machines::{Lifetime, MachineError, MachineKey, MachineRequest, Removal},
    testing::MemoryRetiredKeys,
};

const TEMPLATE: &str = "nessa-runtime@1";
const DIGEST: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[derive(Default)]
struct Fake {
    calls: Vec<String>,
    instances: Vec<Value>,
    refuses: bool,
}
type Shared = Arc<Mutex<Fake>>;

async fn list(State(fake): State<Shared>) -> Json<Value> {
    Json(json!({ "data": fake.lock().unwrap().instances }))
}
async fn create(State(fake): State<Shared>, Json(body): Json<Value>) -> Json<Value> {
    let mut fake = fake.lock().unwrap();
    fake.calls.push("create".into());
    let made = json!({
        "id": "ab12cd34ef", "status": "running", "template": body["template"],
        "template_revision": 1, "image_digest": DIGEST, "metadata": body["metadata"],
    });
    fake.instances.push(made.clone());
    Json(made)
}
async fn one(State(fake): State<Shared>, Path(id): Path<String>) -> (StatusCode, Json<Value>) {
    let fake = fake.lock().unwrap();
    match fake.instances.iter().find(|made| made["id"] == id) {
        Some(made) => (StatusCode::OK, Json(made.clone())),
        None => (StatusCode::NOT_FOUND, Json(json!({"error": "not found"}))),
    }
}
async fn delete(State(fake): State<Shared>, Path(id): Path<String>) -> Json<Value> {
    let mut fake = fake.lock().unwrap();
    fake.calls.push(format!("delete {id}"));
    fake.instances.retain(|made| made["id"] != id);
    Json(json!({ "id": id, "deleted": true }))
}
async fn key(State(fake): State<Shared>) -> (StatusCode, Json<Value>) {
    let mut fake = fake.lock().unwrap();
    fake.calls.push("ssh key".into());
    match fake.refuses {
        true => (StatusCode::UNAUTHORIZED, Json(json!({"error": "no"}))),
        false => (StatusCode::OK, Json(json!({ "id": "k" }))),
    }
}

async fn fake() -> (Agent37Provider, Shared) {
    let shared = Shared::default();
    let router = Router::new()
        .route("/v1/instances", get(list).post(create))
        .route("/v1/instances/{id}", get(one).delete(delete))
        .route("/v1/ssh-keys", post(key))
        .with_state(shared.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let endpoints = (
        format!("http://{address}/v1"),
        "ws://127.0.0.1:9/{id}".into(),
    );
    let provider = Agent37Provider {
        endpoints: Some(endpoints),
        retired: Arc::new(MemoryRetiredKeys::default()),
    };
    (provider, shared)
}

async fn connection() -> CloudConnection {
    let identity = workspace_sdk::providers::agent37::Agent37Identity::generate("test")
        .await
        .unwrap();
    let connection = Agent37Connection::new(
        "sk_live_fixture".into(),
        identity.private_key().to_vec(),
        identity.public_key().into(),
        TEMPLATE.into(),
    )
    .unwrap();
    CloudConnection::Agent37(connection)
}

#[tokio::test]
async fn a_box_is_made_once_under_its_key_and_deleted_when_it_is_given_up() {
    let (provider, shared) = fake().await;
    let connection = connection().await;
    let made_from = provider.new_box(&connection);
    assert_eq!(made_from.template, TEMPLATE);
    let machines = provider.machines(&connection, &made_from).unwrap();
    assert!(machines.limits().connections);
    let request = MachineRequest::builder(TEMPLATE, Lifetime::Unlimited)
        .build()
        .unwrap();
    let key = MachineKey::new("box-1111-1").unwrap();
    let made = machines.create(&request, &key).await.unwrap();
    assert_eq!(made.refusal(), None);
    assert_eq!(made.proven().digest(), Some(DIGEST));
    machines.create(&request, &key).await.unwrap();
    assert_eq!(shared.lock().unwrap().calls, ["create"]);
    let removed = machines.remove(made.machine()).await.unwrap();
    assert_eq!(removed, Removal::Removed);
    assert_eq!(
        shared.lock().unwrap().calls,
        ["create", "delete ab12cd34ef"]
    );
}

#[tokio::test]
async fn an_account_that_refuses_the_ssh_key_is_not_connected() {
    let (provider, shared) = fake().await;
    shared.lock().unwrap().refuses = true;
    assert_eq!(
        provider.validate(&connection().await).await,
        Err(Failure::EnvironmentUnavailable)
    );
}

#[tokio::test]
async fn another_clouds_account_is_refused_before_anything_is_sent() {
    let (provider, shared) = fake().await;
    let boat = BoatConnection::new("token".into(), "nessa".into(), "image".into()).unwrap();
    let boat = CloudConnection::Boat(boat);
    let made_from = provider.new_box(&connection().await);
    assert_eq!(
        provider.machines(&boat, &made_from).err(),
        Some(MachineError::InvalidInput)
    );
    assert_eq!(provider.validate(&boat).await, Err(Failure::InvalidInput));
    assert!(shared.lock().unwrap().calls.is_empty());
}

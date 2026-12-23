#![cfg(unix)]

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_compute::{
    application::{Compute, ComputeProvider, Initiator},
    domain::{
        Command, ComputeCloud, ComputeError, GroupName, GroupRequest, JobName, JobState,
        MachineState, Refusal,
    },
    infrastructure::{
        memory::MemoryAudit, modal::offers as modal_offers, read_prices, BoatConfig, BoatKeys,
        BoatProvider,
    },
};
use serde_json::{json, Value};
use zeroize::Zeroizing;

const KEY: &str = "boat-test-key";

struct Held {
    sandboxes: Vec<Value>,
    creates: Vec<(String, Value)>,
    refuse: Option<(u16, &'static str)>,
    timed_out: bool,
    home: PathBuf,
}

type Shared = Arc<Mutex<Held>>;

fn refused(status: u16, code: &str) -> Response {
    let error = json!({ "code": code, "message": "no", "status": status });
    let body = json!({ "ok": false, "type": "sandbox.error", "status": status, "code": code, "error": error, "requestId": "r" });
    (StatusCode::from_u16(status).unwrap(), Json(body)).into_response()
}

fn barred(held: &mut Held, headers: &HeaderMap) -> Option<Response> {
    if headers["authorization"] != format!("Bearer {KEY}") {
        return Some(refused(401, "unauthorized"));
    }
    held.refuse
        .take()
        .map(|(status, code)| refused(status, code))
}

async fn list(
    State(held): State<Shared>,
    Query(query): Query<BTreeMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let mut held = held.lock().unwrap();
    if let Some(refused) = barred(&mut held, &headers) {
        return refused;
    }
    let wanted = query.get("label").and_then(|label| label.split_once('='));
    let sandboxes: Vec<&Value> = held
        .sandboxes
        .iter()
        .filter(|sandbox| wanted.is_none_or(|(key, value)| sandbox["labels"][key] == value))
        .collect();
    Json(json!({ "ok": true, "sandboxes": sandboxes })).into_response()
}

async fn create(
    State(held): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let mut held = held.lock().unwrap();
    if let Some(refused) = barred(&mut held, &headers) {
        return refused;
    }
    let key = headers["idempotency-key"].to_str().unwrap().to_owned();
    let sandbox = json!({
        "id": format!("bx_2345678{}", held.creates.len() + 2),
        "name": body["name"],
        "labels": body["labels"],
        "state": "provisioning",
        "type": body["type"],
    });
    held.creates.push((key, body));
    held.sandboxes.push(sandbox.clone());
    Json(json!({ "ok": true, "type": "sandbox.created", "status": "provisioning", "sandbox": sandbox })).into_response()
}

async fn remove(
    State(held): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let mut held = held.lock().unwrap();
    if let Some(refused) = barred(&mut held, &headers) {
        return refused;
    }
    let before = held.sandboxes.len();
    held.sandboxes.retain(|sandbox| sandbox["id"] != id);
    if held.sandboxes.len() == before {
        return refused(404, "not_found");
    }
    let operation = json!({ "id": "d", "kind": "sandbox", "targetId": id, "reason": "asked", "status": "pending", "attemptCount": 0, "requestedAt": "now" });
    Json(json!({ "ok": true, "operation": operation })).into_response()
}

async fn write(
    State(held): State<Shared>,
    headers: HeaderMap,
    Path(_): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let mut held = held.lock().unwrap();
    if let Some(refused) = barred(&mut held, &headers) {
        return refused;
    }
    assert_eq!(body["encoding"], "base64");
    let bytes = STANDARD.decode(body["content"].as_str().unwrap()).unwrap();
    let path = body["path"].as_str().unwrap();
    std::fs::write(path, &bytes).unwrap();
    Json(json!({ "ok": true, "type": "file.written", "path": path, "encoding": "base64", "size": bytes.len() })).into_response()
}

async fn command(
    State(held): State<Shared>,
    headers: HeaderMap,
    Path(_): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let (home, timed_out) = {
        let mut held = held.lock().unwrap();
        if let Some(refused) = barred(&mut held, &headers) {
            return refused;
        }
        (held.home.clone(), held.timed_out)
    };
    let ran = tokio::process::Command::new("bash")
        .arg("-c")
        .arg(body["command"].as_str().unwrap())
        .env("HOME", &home)
        .current_dir(&home)
        .output()
        .await
        .unwrap();
    Json(json!({
        "ok": true,
        "type": "command.finished",
        "success": ran.status.success(),
        "exitCode": ran.status.code(),
        "stdout": String::from_utf8_lossy(&ran.stdout),
        "stderr": String::from_utf8_lossy(&ran.stderr),
        "timedOut": timed_out,
    }))
    .into_response()
}

struct Key(&'static str);

#[async_trait]
impl BoatKeys for Key {
    async fn key(&self) -> Result<Zeroizing<String>, ComputeError> {
        Ok(Zeroizing::new(self.0.to_owned()))
    }
}

struct Boat {
    provider: Arc<BoatProvider>,
    held: Shared,
    _home: tempfile::TempDir,
}

impl Boat {
    async fn new(key: &'static str) -> Self {
        let home = tempfile::tempdir().unwrap();
        let held = Arc::new(Mutex::new(Held {
            sandboxes: Vec::new(),
            creates: Vec::new(),
            refuse: None,
            timed_out: false,
            home: home.path().to_owned(),
        }));
        let routes = Router::new()
            .route("/api/v1/sandboxes", get(list).post(create))
            .route("/api/v1/sandboxes/{id}", delete(remove))
            .route("/api/v1/sandboxes/{id}/files", put(write))
            .route("/api/v1/sandboxes/{id}/commands", post(command))
            .with_state(held.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = format!("http://{}/api/v1", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
        Self {
            provider: Arc::new(BoatProvider::new(BoatConfig { api }, Arc::new(Key(key)))),
            held,
            _home: home,
        }
    }

    fn compute(&self) -> Compute {
        Compute::new(self.provider.clone(), Arc::new(MemoryAudit::default()))
    }

    fn state(&self, state: &str) {
        for sandbox in &mut self.held.lock().unwrap().sandboxes {
            sandbox["state"] = json!(state);
        }
    }
}

fn ask() -> GroupRequest {
    GroupRequest {
        name: GroupName::parse("lr").unwrap(),
        size: 1,
        shape: "small".to_owned(),
        region: None,
        image: None,
        time: Duration::from_secs(3600),
    }
}

fn by() -> Initiator {
    Initiator::Person("me".to_owned())
}

fn now() -> std::time::SystemTime {
    nessa_timer::clock::wall_now()
}

#[tokio::test]
async fn spec_compute_024_a_boat_machine_carries_nothing_of_the_account_and_ends_itself() {
    let boat = Boat::new(KEY).await;
    let compute = boat.compute();
    let group = compute.start(&ask(), &by(), now()).await.unwrap();
    assert_eq!(group.machines[0].state, MachineState::Starting);
    let (key, body) = boat.held.lock().unwrap().creates[0].clone();
    assert_eq!(
        (&body["noEnv"], &body["snapshots"], &body["ttlSeconds"]),
        (&json!(true), &json!(false), &json!(3600))
    );
    assert_eq!(body["type"], "small");
    assert_eq!(key, format!("nessa-lr-0-{}", group.machines[0].until));

    boat.state("ready");
    let again = compute.start(&ask(), &by(), now()).await.unwrap();
    assert_eq!(again.machines[0].id, group.machines[0].id);
    assert_eq!(boat.held.lock().unwrap().creates.len(), 1);

    boat.held
        .lock()
        .unwrap()
        .sandboxes
        .push(json!({ "id": "bx_99999999", "name": "mine", "state": "ready", "type": "small" }));
    assert_eq!(compute.groups().await.unwrap().len(), 1);
    assert_eq!(compute.stop(&ask().name, &by()).await.unwrap(), 1);
    assert_eq!(boat.held.lock().unwrap().sandboxes.len(), 1);
    boat.provider
        .stop(&[group.machines[0].id.clone()])
        .await
        .unwrap();

    compute.start(&ask(), &by(), now()).await.unwrap();
    boat.state("archived");
    assert!(compute.groups().await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_compute_024_a_command_on_boat_keeps_its_bytes_and_a_job_outlives_its_call() {
    let boat = Boat::new(KEY).await;
    let compute = boat.compute();
    compute.start(&ask(), &by(), now()).await.unwrap();
    boat.state("ready");
    let machine = compute.group(&ask().name).await.unwrap().unwrap().machines[0].clone();
    let bytes: Vec<u8> = (0..=255).collect();
    let time = Duration::from_secs(20);
    let command = Command::new("cat; printf 'it'\\''s' >&2; exit 3", bytes.clone(), time).unwrap();
    let end = compute.run(&machine, &command, &by()).await.unwrap();
    assert_eq!(
        (end.code, end.stdout.bytes, end.stdout.cut),
        (3, bytes, false)
    );
    assert_eq!(end.stderr.bytes, b"it's");
    let long = Command::new("head -c 200000 /dev/zero", vec![], time).unwrap();
    let end = compute.run(&machine, &long, &by()).await.unwrap();
    assert_eq!((end.stdout.bytes.len(), end.stdout.cut), (96 * 1024, true));

    let name = JobName::parse("train").unwrap();
    let job = compute
        .start_job(&machine, &name, "sleep 0.2; echo done", &by())
        .await
        .unwrap();
    let read = loop {
        let read = compute.read_job(&job, 0, 1024).await.unwrap();
        if read.state != JobState::Running {
            break read;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(
        (read.state, read.output),
        (JobState::Ended(0), b"done\n".to_vec())
    );

    boat.held.lock().unwrap().timed_out = true;
    assert!(matches!(
        compute.run(&machine, &long, &by()).await,
        Err(ComputeError::Uncertain(_))
    ));
}

#[tokio::test]
async fn spec_compute_024_every_refusal_of_boat_reads_as_what_a_retry_may_assume() {
    let boat = Boat::new(KEY).await;
    let compute = boat.compute();
    for (status, code, reads) in [
        (429, "limit_reached", "Quota"),
        (429, "rate_limited", "Unavailable"),
        (402, "billing_required", "Account"),
        (403, "machine_class_plan_required", "Account"),
        (503, "no_ready_machine", "NoRoom"),
        (400, "invalid_type", "Rejected"),
        (502, "bad_gateway", "Uncertain"),
    ] {
        let made = compute.group(&ask().name).await.unwrap();
        assert!(made.is_none());
        let spec = nessa_compute::domain::MachineSpec {
            group: ask().name,
            index: 0,
            shape: "small".to_owned(),
            region: None,
            image: None,
            ask: ask().mark(),
            time: ask().time,
            until: 9,
            reachable_by_group: false,
        };
        boat.held.lock().unwrap().refuse = Some((status, code));
        let error = boat.provider.start(&spec).await.unwrap_err();
        assert!(format!("{error:?}").contains(reads), "{code}: {error:?}");
    }
    let stranger = Boat::new("other").await;
    assert_eq!(
        stranger.provider.list(None).await,
        Err(Refusal::KeyRefused.into())
    );
}

#[test]
fn spec_compute_025_the_published_list_prices_shapes_that_are_offered() {
    let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/prices.json")).unwrap();
    let list = read_prices(&file).unwrap();
    let of = |cloud| -> Vec<&str> {
        let prices = list.prices().iter().filter(|price| price.cloud == cloud);
        prices.map(|price| price.shape.as_str()).collect()
    };
    assert_eq!(
        of(ComputeCloud::Boat),
        ["small", "default", "large", "xlarge"]
    );
    let modal: Vec<String> = modal_offers()
        .into_iter()
        .filter(|offer| offer.gpus > 0)
        .map(|offer| offer.shape)
        .collect();
    let mut listed = of(ComputeCloud::Modal);
    listed.sort_unstable();
    let mut offered: Vec<&str> = modal.iter().map(String::as_str).collect();
    offered.sort_unstable();
    assert_eq!(listed, offered);
    assert!(of(ComputeCloud::Lambda).len() > 1);
}

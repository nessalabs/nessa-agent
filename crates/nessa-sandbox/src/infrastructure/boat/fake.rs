use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use async_trait::async_trait;
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use boat_client::{CreateSandboxRequest, UpdateSandboxRequest};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{BOOT_FILE, IMAGE_PREFIX, KEY_REUSED, RETIRED};
use crate::{
    application::{PresignedUpload, RunnerArchives, RunnerSnapshot, SandboxError},
    domain::InstanceKey,
    infrastructure::{
        boot_environment,
        file_blobs::url_path,
        labels::{hex, DEPLOYMENT, KEY},
        runner_cli::{tree_digest, EntryKind, TreeEntry, RESTORE_SHA256, RESTORE_URL},
    },
};

pub const API_KEY: &str = "boat_fake_key_never_shown";
pub const TYPES: [&str; 4] = ["small", "default", "large", "xlarge"];
const ALPHABET: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";

pub type Tree = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Debug)]
pub struct FakeSandbox {
    pub id: String,
    pub name: String,
    pub state: String,
    pub made: u64,
    pub labels: BTreeMap<String, String>,
    pub environment: BTreeMap<String, String>,
    pub workspace: Tree,
    pub hidden_for: u32,
    pub request: Value,
    pub deleting: Option<String>,
}

#[derive(Clone, Debug)]
pub struct FakeDeletion {
    pub target: String,
    pub polls_left: u32,
}

#[derive(Default)]
pub struct Boat {
    pub sandboxes: Vec<FakeSandbox>,
    pub keys: BTreeMap<String, ([u8; 32], Value)>,
    pub images: BTreeSet<String>,
    pub deletions: BTreeMap<String, FakeDeletion>,
    pub made: u64,
    pub lag: u32,
    pub deletion_polls: u32,
    pub requests: Vec<String>,
    pub refused_keys: u32,
    pub accepted_key: Option<String>,
    pub lose_next_change: Option<Duration>,
    pub failing_lists: bool,
    pub forgets_keys: bool,
    pub settles_slowly: bool,
    pub lost_runners: BTreeSet<String>,
    pub refused_deletes: u32,
}

#[derive(Clone)]
pub struct FakeBoat {
    shared: Arc<Mutex<Boat>>,
    address: SocketAddr,
}

type Shared = State<Arc<Mutex<Boat>>>;

fn tree_of(tree: &Tree) -> [u8; 32] {
    tree_digest(
        tree.iter()
            .map(|(path, bytes)| TreeEntry {
                path: path.clone().into_bytes(),
                kind: EntryKind::File,
                mode: 0o100644,
                content: Some(Sha256::digest(bytes).into()),
            })
            .collect(),
    )
}

fn failure(status: StatusCode, code: &str, message: &str) -> Response {
    let body = json!({
        "ok": false,
        "type": "sandbox.error",
        "status": status.as_u16(),
        "code": code,
        "error": {"code": code, "message": message, "status": status.as_u16()},
        "requestId": "req_fake",
    });
    (status, axum::Json(body)).into_response()
}

fn success(body: Value) -> Response {
    (StatusCode::OK, axum::Json(body)).into_response()
}

fn id_of(number: u64) -> String {
    let mut rest = number;
    let mut body = [ALPHABET[0]; 8];
    for slot in body.iter_mut().rev() {
        *slot = ALPHABET[(rest % ALPHABET.len() as u64) as usize];
        rest /= ALPHABET.len() as u64;
    }
    format!("bx_{}", String::from_utf8_lossy(&body))
}

fn view(sandbox: &FakeSandbox) -> Value {
    json!({
        "id": sandbox.id,
        "name": sandbox.name,
        "labels": sandbox.labels,
        "state": sandbox.state,
        "type": sandbox.request.get("type"),
        "createdAt": format!("2026-12-07T00:{:02}:{:02}.000Z", sandbox.made / 60 % 60, sandbox.made % 60),
    })
}

fn unpack(environment: &BTreeMap<String, String>) -> Tree {
    let read = || {
        let path = url_path(environment.get(RESTORE_URL)?)?;
        let bytes = std::fs::read(path).ok()?;
        if &hex(&Sha256::digest(&bytes)) != environment.get(RESTORE_SHA256)? {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    };
    read().unwrap_or_default()
}

fn label_key_ok(key: &str) -> bool {
    let bytes = key.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 63
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._/-".contains(byte))
}

fn labels_ok(labels: &BTreeMap<String, String>) -> bool {
    labels.len() <= 20
        && labels
            .iter()
            .all(|(key, value)| label_key_ok(key) && value.len() <= 256)
}

fn advance(sandbox: &mut FakeSandbox, slow: bool) {
    if slow {
        return;
    }
    let next = match sandbox.state.as_str() {
        "provisioning" => "ready",
        "archiving" => "archived",
        other => other,
    };
    sandbox.state = next.to_owned();
}

impl Boat {
    fn authorized(&mut self, headers: &HeaderMap) -> bool {
        let expected = format!("Bearer {}", self.accepted_key.as_deref().unwrap_or(API_KEY));
        let ok = headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            == Some(expected.as_str());
        if !ok {
            self.refused_keys += 1;
        }
        ok
    }

    fn create(&mut self, idempotency: Option<String>, body: &[u8]) -> Response {
        let invalid = |code: &str, message: &str| failure(StatusCode::BAD_REQUEST, code, message);
        let Ok(value) = serde_json::from_slice::<Value>(body) else {
            return invalid("invalid_json", "the body is not JSON");
        };
        let Ok(request) = serde_json::from_value::<CreateSandboxRequest>(value.clone()) else {
            return invalid("invalid_json", "the body is not a create request");
        };
        let digest: [u8; 32] = Sha256::digest(value.to_string().as_bytes()).into();
        if let Some(key) = &idempotency {
            if let Some((known, answer)) = self.keys.get(key) {
                if known != &digest {
                    return failure(
                        StatusCode::CONFLICT,
                        KEY_REUSED,
                        "the idempotency key was used with another body",
                    );
                }
                return success(answer.clone());
            }
        }
        if request.env.is_some() || request.setup_script.is_some() {
            return invalid(
                "invalid_request",
                "the fake refuses env and setupScript: secrets go only in files",
            );
        }
        let Some(name) = request.name.clone().filter(|name| name.len() <= 120) else {
            return invalid("invalid_name", "a name of at most 120 bytes is required");
        };
        let labels = request.labels.clone().unwrap_or_default();
        if !labels_ok(&labels) || !labels.contains_key(DEPLOYMENT) {
            return invalid(
                "invalid_labels",
                "labels break Boat's rules or name no deployment",
            );
        }
        if !request
            .type_
            .as_deref()
            .is_some_and(|kind| TYPES.contains(&kind))
        {
            return invalid("invalid_type", "no such machine type");
        }
        match request.from.as_deref() {
            Some(from) if from.starts_with(IMAGE_PREFIX) && self.images.contains(from) => {}
            _ => {
                return failure(
                    StatusCode::NOT_FOUND,
                    "snapshot_not_found",
                    "no such named snapshot",
                )
            }
        }
        let files = request.files.clone().unwrap_or_default();
        if files.len() > 32 || files.iter().any(|file| file.content.len() > 256 * 1024) {
            return invalid("invalid_files", "too many or too large files");
        }
        let environment = files
            .iter()
            .find(|file| file.path == BOOT_FILE)
            .and_then(|file| boot_environment::environment(&file.content));
        let Some(environment) = environment else {
            return invalid("invalid_files", "no boot file at the boot path");
        };
        self.made += 1;
        let sandbox = FakeSandbox {
            id: id_of(self.made),
            name,
            state: "provisioning".to_owned(),
            made: self.made,
            labels,
            workspace: unpack(&environment),
            environment,
            hidden_for: self.lag,
            request: value,
            deleting: None,
        };
        let answer = json!({
            "ok": true,
            "type": "sandbox.created",
            "status": "provisioning",
            "sandbox": view(&sandbox),
        });
        if let Some(key) = idempotency {
            self.keys.insert(key, (digest, answer.clone()));
        }
        self.sandboxes.push(sandbox);
        success(answer)
    }

    fn list(&mut self, query: &BTreeMap<String, String>) -> Response {
        if self.failing_lists {
            return failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable",
                "lists are down",
            );
        }
        let wanted = query
            .get("label")
            .and_then(|label| label.split_once('='))
            .map(|(name, value)| (name.to_owned(), value.to_owned()));
        let limit: usize = query
            .get("limit")
            .and_then(|limit| limit.parse().ok())
            .unwrap_or(50)
            .clamp(1, 200);
        let skip: usize = query
            .get("cursor")
            .and_then(|cursor| cursor.parse().ok())
            .unwrap_or(0);
        let slow = self.settles_slowly;
        let mut shown = Vec::new();
        for sandbox in &mut self.sandboxes {
            if sandbox.hidden_for > 0 {
                sandbox.hidden_for -= 1;
                continue;
            }
            let matches = wanted
                .as_ref()
                .is_none_or(|(name, value)| sandbox.labels.get(name) == Some(value));
            if matches {
                shown.push(view(sandbox));
                advance(sandbox, slow);
            }
        }
        let more = shown.len() > skip + limit;
        let page: Vec<Value> = shown.into_iter().skip(skip).take(limit).collect();
        success(json!({
            "ok": true,
            "type": "sandbox.list",
            "sandboxes": page,
            "pageInfo": {
                "nextCursor": more.then(|| (skip + limit).to_string()),
                "hasMore": more,
                "limit": limit,
            },
        }))
    }

    fn find(&mut self, id: &str) -> Option<&mut FakeSandbox> {
        self.sandboxes.iter_mut().find(|sandbox| sandbox.id == id)
    }

    fn get(&mut self, id: &str) -> Response {
        let slow = self.settles_slowly;
        match self.find(id) {
            Some(sandbox) => {
                let shown = view(sandbox);
                advance(sandbox, slow);
                success(json!({"ok": true, "type": "sandbox.info", "sandbox": shown}))
            }
            None => failure(StatusCode::NOT_FOUND, "not_found", "no such sandbox"),
        }
    }

    fn update(&mut self, id: &str, body: &[u8]) -> Response {
        let Ok(request) = serde_json::from_slice::<UpdateSandboxRequest>(body) else {
            return failure(StatusCode::BAD_REQUEST, "invalid_json", "unreadable update");
        };
        let Some(sandbox) = self.find(id) else {
            return failure(StatusCode::NOT_FOUND, "not_found", "no such sandbox");
        };
        if let Some(labels) = request.labels {
            let labels = labels.unwrap_or_default();
            if !labels_ok(&labels) {
                return failure(StatusCode::BAD_REQUEST, "invalid_labels", "bad labels");
            }
            sandbox.labels = labels;
        }
        let shown = view(sandbox);
        success(json!({"ok": true, "type": "sandbox.info", "sandbox": shown}))
    }

    fn action(&mut self, id: &str, action: &str) -> Response {
        let Some(sandbox) = self.find(id) else {
            return failure(StatusCode::NOT_FOUND, "not_found", "no such sandbox");
        };
        let state = sandbox.state.clone();
        match (action, state.as_str()) {
            ("stop", "ready" | "idle" | "running") => sandbox.state = "archiving".to_owned(),
            ("stop", "archiving" | "archived") => {}
            ("resume", "archived") => sandbox.state = "provisioning".to_owned(),
            ("resume", "provisioning" | "ready" | "idle" | "running") => {}
            (_, other) => {
                return failure(
                    StatusCode::CONFLICT,
                    "invalid_state",
                    &format!("the sandbox is {other}"),
                )
            }
        }
        let status = sandbox.state.clone();
        success(json!({"ok": true, "type": "sandbox.action", "id": id, "status": status}))
    }

    fn delete(&mut self, id: &str, confirm: Option<&str>) -> Response {
        if confirm != Some(id) {
            return failure(
                StatusCode::BAD_REQUEST,
                "confirmation_required",
                "the confirmation header must name the sandbox",
            );
        }
        if self.refused_deletes > 0 {
            self.refused_deletes -= 1;
            return failure(
                StatusCode::SERVICE_UNAVAILABLE,
                "out_of_capacity",
                "the delete was refused",
            );
        }
        let polls = self.deletion_polls;
        let number = self.deletions.len() + 1;
        let forgets = self.forgets_keys;
        let Some(sandbox) = self.find(id) else {
            return failure(StatusCode::NOT_FOUND, "not_found", "no such sandbox");
        };
        let operation = match &sandbox.deleting {
            Some(operation) => operation.clone(),
            None => {
                let operation = format!("delop_{number}");
                sandbox.deleting = Some(operation.clone());
                sandbox.workspace.clear();
                operation
            }
        };
        if forgets {
            let id = id.to_owned();
            self.keys
                .retain(|_, (_, answer)| answer["sandbox"]["id"].as_str() != Some(id.as_str()));
        }
        self.deletions
            .entry(operation.clone())
            .and_modify(|deletion| deletion.polls_left = deletion.polls_left.min(polls))
            .or_insert(FakeDeletion {
                target: id.to_owned(),
                polls_left: polls,
            });
        self.operation(&operation)
    }

    fn operation(&mut self, id: &str) -> Response {
        let Some(deletion) = self.deletions.get(id).cloned() else {
            return failure(StatusCode::NOT_FOUND, "not_found", "no such operation");
        };
        let done = deletion.polls_left == 0;
        if done {
            self.sandboxes
                .retain(|sandbox| sandbox.id != deletion.target);
        } else if let Some(open) = self.deletions.get_mut(id) {
            open.polls_left -= 1;
        }
        success(json!({
            "ok": true,
            "type": "deletion.operation",
            "operation": {
                "id": id,
                "kind": "sandbox",
                "targetId": deletion.target,
                "reason": "user_requested",
                "status": if done { "completed" } else { "pending" },
                "attemptCount": 1,
                "requestedAt": "2026-12-07T00:00:00.000Z",
                "completedAt": done.then_some("2026-12-07T00:00:01.000Z"),
            },
        }))
    }
}

async fn guarded(
    shared: &Arc<Mutex<Boat>>,
    headers: &HeaderMap,
    change: bool,
    name: &str,
    answer: impl FnOnce(&mut Boat) -> Response,
) -> Response {
    let (response, lose) = {
        let mut boat = shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !boat.authorized(headers) {
            return failure(StatusCode::UNAUTHORIZED, "unauthorized", "unknown API key");
        }
        boat.requests.push(name.to_owned());
        let response = answer(&mut boat);
        let lose = if change {
            boat.lose_next_change.take()
        } else {
            None
        };
        (response, lose)
    };
    if let Some(period) = lose {
        nessa_timer::clock::sleep(period).await;
    }
    response
}

async fn create(State(shared): Shared, headers: HeaderMap, body: Bytes) -> Response {
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    guarded(&shared, &headers, true, "create", |boat| {
        boat.create(key, &body)
    })
    .await
}

async fn list(
    State(shared): Shared,
    headers: HeaderMap,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    guarded(&shared, &headers, false, "sandboxes", |boat| {
        boat.list(&query)
    })
    .await
}

async fn one(
    State(shared): Shared,
    method: Method,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let confirm = headers
        .get("x-ascii-confirm-delete")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    match method {
        Method::GET => guarded(&shared, &headers, false, "get", |boat| boat.get(&id)).await,
        Method::PATCH => {
            guarded(&shared, &headers, true, "update", |boat| {
                boat.update(&id, &body)
            })
            .await
        }
        Method::DELETE => {
            guarded(&shared, &headers, true, "delete_sandbox", |boat| {
                boat.delete(&id, confirm.as_deref())
            })
            .await
        }
        _ => failure(StatusCode::METHOD_NOT_ALLOWED, "invalid_method", "no"),
    }
}

async fn act(
    State(shared): Shared,
    headers: HeaderMap,
    Path((id, action)): Path<(String, String)>,
) -> Response {
    guarded(&shared, &headers, true, &action.clone(), |boat| {
        boat.action(&id, &action)
    })
    .await
}

async fn operation(State(shared): Shared, headers: HeaderMap, Path(id): Path<String>) -> Response {
    guarded(&shared, &headers, false, "get_deletion_operation", |boat| {
        boat.operation(&id)
    })
    .await
}

impl FakeBoat {
    pub async fn serve() -> std::io::Result<Self> {
        let shared = Arc::new(Mutex::new(Boat::default()));
        let routes = Router::new()
            .route("/sandboxes", get(list).post(create))
            .route("/sandboxes/{id}", get(one).patch(one).delete(one))
            .route("/sandboxes/{id}/{action}", post(act))
            .route("/deletion-operations/{id}", get(operation))
            .with_state(shared.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        tokio::spawn(async move {
            let _ = axum::serve(listener, routes).await;
        });
        Ok(Self { shared, address })
    }

    pub fn base_url(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn lock(&self) -> MutexGuard<'_, Boat> {
        self.shared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn admit_image(&self, name: &str) {
        self.lock().images.insert(name.to_owned());
    }

    pub fn foreign_sandbox(&self, labels: &[(&str, &str)]) -> String {
        let mut boat = self.lock();
        boat.made += 1;
        let id = id_of(boat.made);
        let made = boat.made;
        boat.sandboxes.push(FakeSandbox {
            id: id.clone(),
            name: "someone-elses".to_owned(),
            state: "running".to_owned(),
            made,
            labels: labels
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            environment: BTreeMap::new(),
            workspace: Tree::new(),
            hidden_for: 0,
            request: Value::Null,
            deleting: None,
        });
        id
    }

    fn with_running<T>(
        &self,
        key: &InstanceKey,
        read: impl FnOnce(&mut FakeSandbox) -> T,
    ) -> Option<T> {
        let name = key.name();
        self.lock()
            .sandboxes
            .iter_mut()
            .find(|sandbox| {
                sandbox.labels.get(KEY) == Some(&name)
                    && !sandbox.labels.contains_key(RETIRED)
                    && matches!(sandbox.state.as_str(), "ready" | "idle" | "running")
            })
            .map(read)
    }

    pub fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) -> Option<()> {
        self.with_running(key, |sandbox| {
            sandbox
                .workspace
                .insert(format!("workspace/{path}"), bytes.to_vec());
        })
    }

    pub fn workspace_digest(&self, key: &InstanceKey) -> Option<[u8; 32]> {
        self.with_running(key, |sandbox| tree_of(&sandbox.workspace))
    }

    pub fn environment(&self, key: &InstanceKey) -> Option<BTreeMap<String, String>> {
        self.with_running(key, |sandbox| sandbox.environment.clone())
    }
}

#[async_trait]
impl RunnerArchives for FakeBoat {
    async fn archive(
        &self,
        key: &InstanceKey,
        upload: &PresignedUpload,
        max_bytes: u64,
    ) -> Result<RunnerSnapshot, SandboxError> {
        if self.lock().lost_runners.contains(&key.name()) {
            return Err(SandboxError::Unavailable(format!(
                "{key} has no runner connected"
            )));
        }
        let bytes = self
            .with_running(key, |sandbox| serde_json::to_vec(&sandbox.workspace))
            .ok_or_else(|| SandboxError::Unavailable(format!("{key} has no runner connected")))?
            .map_err(|error| SandboxError::Unavailable(error.to_string()))?;
        if bytes.len() as u64 > max_bytes {
            return Err(SandboxError::SnapshotTooLarge { max_bytes });
        }
        let path = url_path(&upload.url)
            .ok_or_else(|| SandboxError::Unavailable("the upload is not a file".to_owned()))?;
        tokio::fs::write(path, &bytes)
            .await
            .map_err(|error| SandboxError::Unavailable(format!("upload: {error}")))?;
        Ok(RunnerSnapshot {
            bytes: bytes.len() as u64,
            sha256: Sha256::digest(&bytes).into(),
        })
    }
}

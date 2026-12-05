//! A fake of the Fly Machines API, as much as the provider and its harness
//! use: machines with metadata and names Fly keeps unique, a list that can lag
//! its writes, app secrets, and exec of the runner's `archive` and `digest`,
//! a workspace write and `cat /proc/1/environ`. Its archive is the stand-in
//! runner's JSON map, so a snapshot round-trips through `FileSnapshotBlobs`.
use std::{
    collections::BTreeMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub type Tree = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Debug)]
pub struct FakeMachine {
    pub id: String,
    pub name: String,
    pub state: String,
    pub created: u64,
    pub metadata: BTreeMap<String, String>,
    pub env: BTreeMap<String, String>,
    pub secrets: Vec<(String, String)>,
    pub ignore_app_secrets: bool,
    pub workspace: Tree,
    /// Lists that still leave this machine out.
    pub hidden_for: u32,
}

#[derive(Default)]
pub struct Fly {
    pub machines: Vec<FakeMachine>,
    pub secrets: BTreeMap<String, String>,
    pub made: u64,
    /// Lists that leave out each new machine.
    pub lag: u32,
    pub requests: Vec<String>,
}

pub type Shared = Arc<Mutex<Fly>>;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The stand-in runner's tree digest, over `workspace/...` paths.
pub fn tree_digest(tree: &Tree) -> String {
    let mut hash = Sha256::new();
    for (path, bytes) in tree {
        hash.update(path.as_bytes());
        hash.update(b"\x00file\x00644\x00");
        hash.update(hex(&Sha256::digest(bytes)).as_bytes());
        hash.update(b"\n");
    }
    hex(&hash.finalize())
}

fn view(machine: &FakeMachine) -> Value {
    json!({
        "id": machine.id,
        "name": machine.name,
        "state": machine.state,
        "created_at": format!("2026-12-05T00:00:{:02}Z", machine.created),
        "config": { "metadata": machine.metadata },
    })
}

fn error(status: StatusCode, text: &str) -> Response {
    (status, Json(json!({ "error": text }))).into_response()
}

async fn list(
    State(fly): State<Shared>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    let mut fly = fly.lock().unwrap();
    fly.requests.push("list".to_owned());
    let deleted = query.get("include_deleted").map(String::as_str) == Some("true");
    let filters: Vec<(String, String)> = query
        .iter()
        .filter_map(|(name, value)| {
            Some((name.strip_prefix("metadata.")?.to_owned(), value.clone()))
        })
        .collect();
    let mut shown = Vec::new();
    for machine in &mut fly.machines {
        if machine.hidden_for > 0 {
            machine.hidden_for -= 1;
            continue;
        }
        if machine.state == "destroyed" && !deleted {
            continue;
        }
        if filters
            .iter()
            .all(|(name, value)| machine.metadata.get(name) == Some(value))
        {
            shown.push(view(machine));
        }
    }
    Json(shown).into_response()
}

fn unpack(url: &str, sha: &str) -> Option<Tree> {
    let bytes = std::fs::read(url.strip_prefix("file://")?).ok()?;
    if hex(&Sha256::digest(&bytes)) != sha {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

async fn create(State(fly): State<Shared>, Json(body): Json<Value>) -> Response {
    let mut fly = fly.lock().unwrap();
    fly.requests.push("create".to_owned());
    let name = body["name"].as_str().unwrap_or_default().to_owned();
    if fly
        .machines
        .iter()
        .any(|machine| machine.name == name && machine.state != "destroyed")
    {
        return error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "a machine with this name already exists",
        );
    }
    let config = &body["config"];
    let strings = |value: &Value| -> BTreeMap<String, String> {
        value
            .as_object()
            .map(|object| {
                object
                    .iter()
                    .map(|(name, value)| {
                        (name.clone(), value.as_str().unwrap_or_default().to_owned())
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let env = strings(&config["env"]);
    let process = &config["processes"][0];
    let secrets = process["secrets"]
        .as_array()
        .map(|secrets| {
            secrets
                .iter()
                .map(|secret| {
                    (
                        secret["env_var"].as_str().unwrap_or_default().to_owned(),
                        secret["name"].as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let workspace = match (
        env.get("NESSA_RESTORE_URL"),
        env.get("NESSA_RESTORE_SHA256"),
    ) {
        (Some(url), Some(sha)) => match unpack(url, sha) {
            Some(tree) => tree,
            None => return error(StatusCode::BAD_REQUEST, "restore archive unreadable"),
        },
        _ => Tree::new(),
    };
    fly.made += 1;
    let machine = FakeMachine {
        id: format!("e{:013x}", fly.made),
        name,
        state: "started".to_owned(),
        created: fly.made,
        metadata: strings(&config["metadata"]),
        env,
        secrets,
        ignore_app_secrets: process["ignore_app_secrets"].as_bool() == Some(true),
        workspace,
        hidden_for: fly.lag,
    };
    let answer = view(&machine);
    fly.machines.push(machine);
    Json(answer).into_response()
}

fn with_machine(
    fly: &Shared,
    id: &str,
    step: &str,
    change: impl FnOnce(&mut FakeMachine),
) -> Response {
    let mut fly = fly.lock().unwrap();
    fly.requests.push(step.to_owned());
    match fly.machines.iter_mut().find(|machine| machine.id == id) {
        Some(machine) if machine.state != "destroyed" => {
            change(machine);
            Json(json!({ "ok": true })).into_response()
        }
        _ => error(StatusCode::NOT_FOUND, "machine not found"),
    }
}

async fn start(State(fly): State<Shared>, Path((_, id)): Path<(String, String)>) -> Response {
    with_machine(&fly, &id, "start", |machine| {
        machine.state = "started".to_owned()
    })
}

async fn stop(State(fly): State<Shared>, Path((_, id)): Path<(String, String)>) -> Response {
    with_machine(&fly, &id, "stop", |machine| {
        machine.state = "stopped".to_owned()
    })
}

async fn destroy(State(fly): State<Shared>, Path((_, id)): Path<(String, String)>) -> Response {
    with_machine(&fly, &id, "destroy", |machine| {
        machine.state = "destroyed".to_owned();
        machine.workspace.clear();
    })
}

fn exec_answer(code: i64, stdout: String) -> Response {
    Json(json!({ "exit_code": code, "stdout": stdout, "stderr": "" })).into_response()
}

async fn exec(
    State(fly): State<Shared>,
    Path((_, id)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Response {
    let mut fly = fly.lock().unwrap();
    fly.requests.push("exec".to_owned());
    let app_secrets = fly.secrets.clone();
    let Some(machine) = fly
        .machines
        .iter_mut()
        .find(|machine| machine.id == id && machine.state == "started")
    else {
        return error(StatusCode::PRECONDITION_FAILED, "machine is not started");
    };
    let command: Vec<String> = body["command"]
        .as_array()
        .map(|words| {
            words
                .iter()
                .filter_map(|word| word.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let words: Vec<&str> = command.iter().map(String::as_str).collect();
    match words.as_slice() {
        [_, "digest"] => exec_answer(
            0,
            format!("{{\"tree\":\"{}\"}}", tree_digest(&machine.workspace)),
        ),
        [_, "archive", "--max-bytes", limit, "--upload", url] => {
            let limit: u64 = limit.parse().unwrap_or(0);
            let bytes = serde_json::to_vec(&machine.workspace).unwrap();
            if bytes.len() as u64 > limit {
                return exec_answer(3, format!("{{\"tooLarge\":true,\"maxBytes\":{limit}}}"));
            }
            let Some(path) = url.strip_prefix("file://") else {
                return exec_answer(1, String::new());
            };
            std::fs::write(path, &bytes).unwrap();
            exec_answer(
                0,
                format!(
                    "{{\"bytes\":{},\"sha256\":\"{}\",\"tree\":\"{}\"}}",
                    bytes.len(),
                    hex(&Sha256::digest(&bytes)),
                    tree_digest(&machine.workspace)
                ),
            )
        }
        ["/bin/sh", "-c", _, "sh", path] => {
            let Some(relative) = path.strip_prefix("/workspace/") else {
                return exec_answer(1, String::new());
            };
            let stdin = body["stdin"].as_str().unwrap_or_default();
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(stdin)
                .unwrap_or_default();
            machine
                .workspace
                .insert(format!("workspace/{relative}"), bytes);
            exec_answer(0, String::new())
        }
        ["cat", "/proc/1/environ"] => {
            let mut environment = machine.env.clone();
            if !machine.ignore_app_secrets {
                environment.extend(app_secrets.clone());
            }
            for (variable, name) in &machine.secrets {
                if let Some(value) = app_secrets.get(name) {
                    environment.insert(variable.clone(), value.clone());
                }
            }
            let text: String = environment
                .iter()
                .map(|(name, value)| format!("{name}={value}\0"))
                .collect();
            exec_answer(0, text)
        }
        _ => exec_answer(127, String::new()),
    }
}

async fn set_secret(
    State(fly): State<Shared>,
    Path((_, name)): Path<(String, String)>,
    Json(body): Json<Value>,
) -> Response {
    let value = body["value"].as_str().unwrap_or_default().to_owned();
    fly.lock().unwrap().secrets.insert(name, value);
    (StatusCode::CREATED, Json(json!({}))).into_response()
}

pub async fn serve(fly: Shared) -> SocketAddr {
    let routes = Router::new()
        .route("/v1/apps/{app}/machines", get(list).post(create))
        .route("/v1/apps/{app}/machines/{id}", delete(destroy))
        .route("/v1/apps/{app}/machines/{id}/start", post(start))
        .route("/v1/apps/{app}/machines/{id}/stop", post(stop))
        .route("/v1/apps/{app}/machines/{id}/exec", post(exec))
        .route("/v1/apps/{app}/secrets/{name}", post(set_secret))
        .with_state(fly);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    address
}

use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use nessa_account_key::application::{KeyDirectory, KeyServices, SignIn};
use nessa_account_key::domain::KeyServiceProblem;
use nessa_account_key::infrastructure::cloud::CloudCalls;
use nessa_account_key::infrastructure::stand_in::{signs_in_at, StandInDirectory};
use nessa_cloud_client::stand_in::StandInCloud;
use nessa_cloud_client::{CloudClient, ServiceAddress};
use nessa_cloud_contract::{ApprovalPage, KeyRef};
use serde::Serialize;
use serde_json::json;

use super::{account, device, holding};

type Served = State<Arc<StandInDirectory>>;
type Asked = Query<HashMap<String, String>>;

fn refused(problem: &KeyServiceProblem) -> Response {
    let (status, error) = match problem {
        KeyServiceProblem::Unavailable => (503, json!({"code": "temporarily_unavailable"})),
        KeyServiceProblem::SlowDown { seconds } => (
            429,
            json!({"code": "slow_down", "retryAfterSeconds": seconds}),
        ),
        KeyServiceProblem::SignInRequired => (401, json!({"code": "sign_in_required"})),
        KeyServiceProblem::Malformed => return (StatusCode::OK, "{\"not\": ").into_response(),
        KeyServiceProblem::Changed { current } => {
            (409, json!({"code": "changed", "current": current}))
        }
        KeyServiceProblem::AccountKeyReplaced { newest } => (
            409,
            json!({"code": "account_key_replaced", "newest": newest}),
        ),
        KeyServiceProblem::KeyInUse => (409, json!({"code": "key_in_use"})),
        KeyServiceProblem::ProofRefused => (403, json!({"code": "proof_refused"})),
        KeyServiceProblem::Forbidden => (403, json!({"code": "forbidden"})),
        KeyServiceProblem::NotFound => (404, json!({"code": "not_found"})),
        KeyServiceProblem::RequestReused => (409, json!({"code": "request_reused"})),
        KeyServiceProblem::Refused => (400, json!({"code": "invalid_request", "field": "body"})),
    };
    let mut error = error;
    error["message"] = json!("Refused.");
    (
        StatusCode::from_u16(status).unwrap(),
        axum::Json(json!({ "error": error })),
    )
        .into_response()
}

fn answered<Out: Serialize>(answer: Result<Out, KeyServiceProblem>) -> Response {
    match answer {
        Ok(out) => axum::Json(out).into_response(),
        Err(problem) => refused(&problem),
    }
}

fn found<Out: Serialize>(answer: Result<Option<Out>, KeyServiceProblem>) -> Response {
    answered(answer.and_then(|out| out.ok_or(KeyServiceProblem::NotFound)))
}

macro_rules! body {
    ($bytes:expr) => {
        match serde_json::from_slice(&$bytes) {
            Ok(body) => body,
            Err(_) => return refused(&KeyServiceProblem::Refused),
        }
    };
}

fn version(asked: &HashMap<String, String>) -> Option<u32> {
    asked.get("version").map(|text| text.parse().unwrap())
}

async fn approvals(State(to): Served) -> Response {
    answered(
        to.approvals()
            .await
            .map(|items| ApprovalPage { items, next: None }),
    )
}

async fn approval_step(
    State(to): Served,
    Path((approval, step)): Path<(String, String)>,
    bytes: Bytes,
) -> Response {
    match step.as_str() {
        "answer" => answered(to.answer_approval(&approval, &body!(bytes)).await),
        "show" => answered(to.show_approval(&approval, &body!(bytes)).await),
        "close" => answered(
            to.close_approval(&approval, &body!(bytes))
                .await
                .map(|()| json!({"approval": approval, "state": "closed"})),
        ),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

pub fn router(directory: Arc<StandInDirectory>) -> Router {
    let keys = Router::new()
        .route(
            "/account",
            get(|State(to): Served| async move { found(to.account_key().await) }).post(
                |State(to): Served, bytes: Bytes| async move {
                    answered(to.save_account_key(&body!(bytes)).await)
                },
            ),
        )
        .route(
            "/account/approved",
            get(|State(to): Served| async move { found(to.approved_account_key().await) }),
        )
        .route(
            "/account/open",
            post(|State(to): Served, bytes: Bytes| async move {
                answered(to.open_account_key(&body!(bytes)).await)
            }),
        )
        .route(
            "/account/openings",
            get(|State(to): Served| async move { answered(to.account_key_openings().await) }),
        )
        .route(
            "/nessa",
            get(|State(to): Served| async move { found(to.nessa_key().await) }),
        )
        .route(
            "/people/{account}",
            get(
                |State(to): Served, Path(account): Path<String>, Query(asked): Asked| async move {
                    found(to.account_public_key(&account, version(&asked)).await)
                },
            ),
        )
        .route(
            "/approvals",
            get(approvals).post(|State(to): Served, bytes: Bytes| async move {
                answered(to.ask_for_approval(&body!(bytes)).await)
            }),
        )
        .route(
            "/approvals/{approval}",
            get(|State(to): Served, Path(approval): Path<String>| async move {
                found(to.approval(&approval).await)
            }),
        )
        .route("/approvals/{approval}/{step}", post(approval_step))
        .route(
            "/artifacts",
            get(|State(to): Served, Query(asked): Asked| async move {
                answered(to.artifact_keys(asked.get("after").map(String::as_str)).await)
            })
            .post(|State(to): Served, bytes: Bytes| async move {
                answered(to.make_artifact_key(&body!(bytes)).await)
            }),
        )
        .route(
            "/artifacts/{key}",
            get(
                |State(to): Served, Path(key): Path<String>, Query(asked): Asked| async move {
                    found(to.artifact_key(&key, version(&asked)).await)
                },
            ),
        )
        .route(
            "/artifacts/{key}/{version}",
            post(
                |State(to): Served, Path((key, version)): Path<(String, u32)>, bytes: Bytes| async move {
                    let key = KeyRef { key, version };
                    answered(to.change_artifact_key(&key, &body!(bytes)).await)
                },
            ),
        )
        .route(
            "/artifacts/{key}/{version}/remove",
            post(
                |State(to): Served, Path((key, version)): Path<(String, u32)>, bytes: Bytes| async move {
                    let key = KeyRef { key, version };
                    match to.remove_artifact_key(&key, &body!(bytes)).await {
                        Ok(()) => StatusCode::NO_CONTENT.into_response(),
                        Err(problem) => refused(&problem),
                    }
                },
            ),
        )
        .route(
            "/server-locks",
            post(|State(to): Served, bytes: Bytes| async move {
                answered(to.lock_for_servers(&body!(bytes)).await)
            }),
        )
        .with_state(directory);
    Router::new().nest("/_api/v1/keys", keys)
}

pub fn cloud(directory: Arc<StandInDirectory>) -> StandInCloud {
    StandInCloud::routed(address(), router(directory))
}

fn address() -> ServiceAddress {
    ServiceAddress::read("https://cloud.example").unwrap()
}

pub fn over(cloud: &StandInCloud, sign_in: SignIn) -> Arc<dyn KeyDirectory> {
    let client = CloudClient::builder(address(), cloud.clone())
        .tries(1)
        .build()
        .unwrap();
    let calls: Arc<dyn KeyServices> = Arc::new(CloudCalls::new(client));
    calls.of(&holding(sign_in))
}

pub fn served(directory: Arc<StandInDirectory>) -> Arc<dyn KeyDirectory> {
    let cloud = cloud(directory);
    let sign_in = signs_in_at(&cloud, &account(1), &device(1));
    over(&cloud, sign_in)
}

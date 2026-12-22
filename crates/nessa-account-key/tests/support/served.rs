use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use nessa_account_key::application::{KeyDirectory, KeyServices, Session};
use nessa_account_key::domain::KeyServiceProblem;
use nessa_account_key::infrastructure::http::{HttpKeyServices, ServiceAccess, ServiceAccesses};
use nessa_account_key::infrastructure::stand_in::StandInDirectory;
use nessa_cloud_contract::{ApprovalPage, KeyRef};
use serde::Serialize;
use serde_json::json;
use zeroize::Zeroizing;

pub const TOKEN: &str = "stand-in-account-token";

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

async fn signed_in(
    headers: HeaderMap,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let sent = headers.get("authorization").map(|value| value.as_bytes());
    if sent != Some(format!("Bearer {TOKEN}").as_bytes()) {
        return refused(&KeyServiceProblem::SignInRequired);
    }
    next.run(request).await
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
        .layer(axum::middleware::from_fn(signed_in))
        .with_state(directory);
    Router::new().nest("/_api/v1/keys", keys)
}

pub fn signed_in_as() -> Session {
    Session {
        account: super::account(1),
        device: super::device(1),
    }
}

struct Access(Option<(String, &'static str)>);

impl ServiceAccesses for Access {
    fn access(&self, session: &Session) -> Option<ServiceAccess> {
        let mine = self.0.as_ref().filter(|_| *session == signed_in_as());
        mine.map(|(base, token)| ServiceAccess {
            base: base.parse().unwrap(),
            token: Zeroizing::new((*token).to_owned()),
        })
    }
}

pub fn over_http(base: Option<(String, &'static str)>) -> Arc<dyn KeyDirectory> {
    services(base).of(&signed_in_as())
}

pub fn services(base: Option<(String, &'static str)>) -> Arc<dyn KeyServices> {
    Arc::new(HttpKeyServices::new(Arc::new(Access(base))).unwrap())
}

pub async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{address}")
}

pub async fn served(directory: Arc<StandInDirectory>) -> Arc<dyn KeyDirectory> {
    over_http(Some((serve(router(directory)).await, TOKEN)))
}

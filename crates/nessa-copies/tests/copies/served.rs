use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use nessa_cloud_contract::{
    RemoveCopyRequest, SaveCopyRequest, StartCopiesRequest, StartCopyRequest, StopCopiesRequest,
};
use nessa_copies::application::{CopyService, NewPart};
use nessa_copies::domain::{CloudProblem, Place, SignedIn, Span};
use nessa_copies::stand_ins::StandInCloud;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use tokio::task::AbortHandle;

pub struct Served {
    pub base: url::Url,
    task: AbortHandle,
}

impl Drop for Served {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub async fn serve(router: Router) -> Served {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    Served {
        base: base.parse().unwrap(),
        task: task.abort_handle(),
    }
}

type Cloud = State<Arc<StandInCloud>>;
type At = Path<(String, String, String)>;

fn me(headers: &HeaderMap, gateway: &str) -> SignedIn {
    let token = headers.get("authorization").unwrap().to_str().unwrap();
    let account = token.strip_prefix("Bearer ").unwrap();
    SignedIn {
        account: account.into(),
        gateway: gateway.into(),
        base: "https://pages.invalid".parse().unwrap(),
        token: String::new().into(),
        span: Span::default(),
    }
}

fn place((owner, gateway, artifact): (String, String, String)) -> Place {
    Place {
        owner,
        gateway,
        artifact,
    }
}

fn answer<T: Serialize>(result: Result<T, CloudProblem>) -> Response {
    match result {
        Ok(done) => Json(done).into_response(),
        Err(problem) => refusal(problem),
    }
}

pub fn refusal(problem: CloudProblem) -> Response {
    let (status, extra) = match problem {
        CloudProblem::Malformed => return "<html>sign in to the wifi</html>".into_response(),
        CloudProblem::Unavailable => return StatusCode::BAD_GATEWAY.into_response(),
        CloudProblem::SignInRequired => (401, json!({})),
        CloudProblem::NotFound => (404, json!({})),
        CloudProblem::SlowDown { seconds } => (429, json!({ "retryAfterSeconds": seconds })),
        CloudProblem::LimitReached => {
            let bytes = json!({ "limit": "copy_bytes", "allowed": 10, "used": 10, "asked": 1 });
            (403, bytes)
        }
        CloudProblem::Paused => (503, json!({ "feature": "copies", "forEveryone": true })),
        _ => (409, json!({ "newest": 2, "current": 2, "parts": [] })),
    };
    let mut error = json!({ "code": problem.cause(), "message": "no" });
    let fields = error.as_object_mut().unwrap();
    fields.extend(extra.as_object().unwrap().clone());
    let status = StatusCode::from_u16(status).unwrap();
    (status, Json(json!({ "error": error }))).into_response()
}

#[derive(Deserialize)]
struct Page {
    after: Option<String>,
    gateway: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PartQuery {
    run: u64,
    attempt: u64,
    key_version: u32,
}

async fn shelves(State(cloud): Cloud, headers: HeaderMap, Query(page): Query<Page>) -> Response {
    answer(
        cloud
            .shelves(&me(&headers, ""), page.after.as_deref())
            .await,
    )
}

async fn start_copies(
    State(cloud): Cloud,
    headers: HeaderMap,
    Path(gateway): Path<String>,
    Json(body): Json<StartCopiesRequest>,
) -> Response {
    let me = me(&headers, &gateway);
    answer(cloud.start_copies(&me, &body.request_id).await)
}

async fn stop_copies(
    State(cloud): Cloud,
    headers: HeaderMap,
    Path(gateway): Path<String>,
    Json(body): Json<StopCopiesRequest>,
) -> Response {
    let me = me(&headers, &gateway);
    match cloud.stop_copies(&me, body.run, &body.request_id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(problem) => refusal(problem),
    }
}

async fn copies(State(cloud): Cloud, headers: HeaderMap, Query(page): Query<Page>) -> Response {
    let me = me(&headers, "");
    let (gateway, after) = (page.gateway.as_deref(), page.after.as_deref());
    answer(cloud.copies(&me, gateway, after).await)
}

async fn copy(State(cloud): Cloud, headers: HeaderMap, Path(at): At) -> Response {
    let found = cloud.copy(&me(&headers, ""), &place(at)).await;
    answer(found.and_then(|copy| copy.ok_or(CloudProblem::NotFound)))
}

async fn save(
    State(cloud): Cloud,
    headers: HeaderMap,
    Path(at): At,
    Json(body): Json<SaveCopyRequest>,
) -> Response {
    answer(cloud.save_copy(&me(&headers, ""), &place(at), &body).await)
}

async fn start_copy(
    State(cloud): Cloud,
    headers: HeaderMap,
    Path(at): At,
    Json(body): Json<StartCopyRequest>,
) -> Response {
    let me = me(&headers, "");
    let at = place(at);
    let started = cloud.start_copy(&me, &at, body.run, &body.request_id);
    answer(started.await)
}

async fn remove(
    State(cloud): Cloud,
    headers: HeaderMap,
    Path(at): At,
    Json(body): Json<RemoveCopyRequest>,
) -> Response {
    let me = me(&headers, "");
    let at = place(at);
    let removed = cloud.remove_copy(&me, &at, body.revision, &body.request_id);
    match removed.await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(problem) => refusal(problem),
    }
}

async fn put_part(
    State(cloud): Cloud,
    headers: HeaderMap,
    Path((owner, gateway, artifact, digest)): Path<(String, String, String, String)>,
    Query(query): Query<PartQuery>,
    sealed: Bytes,
) -> Response {
    let part = NewPart {
        run: query.run,
        attempt: query.attempt,
        key_version: query.key_version,
        digest: &digest,
        sealed: &sealed,
    };
    let at = place((owner, gateway, artifact));
    match cloud.put_part(&me(&headers, ""), &at, part).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(problem) => refusal(problem),
    }
}

async fn part(
    State(cloud): Cloud,
    headers: HeaderMap,
    Path((owner, gateway, artifact, digest)): Path<(String, String, String, String)>,
) -> Response {
    let at = place((owner, gateway, artifact));
    match cloud.part(&me(&headers, ""), &at, &digest).await {
        Ok(sealed) => sealed.into_response(),
        Err(problem) => refusal(problem),
    }
}

pub fn router(cloud: Arc<StandInCloud>) -> Router {
    let one = "/{owner}/{gateway}/{artifact}";
    let copies = Router::new()
        .route("/shelves", get(shelves))
        .route("/shelves/{gateway}/start", post(start_copies))
        .route("/shelves/{gateway}/stop", post(stop_copies))
        .route("/", get(copies))
        .route(one, get(copy).post(save))
        .route(&format!("{one}/start"), post(start_copy))
        .route(&format!("{one}/remove"), post(remove))
        .route(&format!("{one}/parts/{{digest}}"), put(put_part).get(part))
        .layer(axum::extract::DefaultBodyLimit::max(9 * 1024 * 1024))
        .with_state(cloud);
    Router::new().nest("/_api/v1/copies", copies)
}

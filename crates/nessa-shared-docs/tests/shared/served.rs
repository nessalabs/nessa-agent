use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{DefaultBodyLimit, Path, Query, State, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use nessa_account_key::application::{SignIn, SignedIn};
use nessa_account_key::infrastructure::cloud::CloudCalls;
use nessa_account_key::infrastructure::stand_in::{sign_in_of, StandInSignIns};
use nessa_cloud_client::{CloudClient, DeviceToken, HttpTransport, ServiceAddress};
use nessa_cloud_contract::{
    MemberPage, Refusal, Refused, ReplaceContentRequest, ReplacedContent, RoomKeyRequest,
    UploadedContent,
};
use nessa_shared_docs::application::{Answer, LiveService, NewContent, ServiceProblem};
use nessa_shared_docs::infrastructure::CloudLive;
use nessa_shared_docs::stand_ins::StandInLive;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;

pub fn signed_in(account: &str) -> SignIn {
    sign_in_of(account, "device")
}

pub fn sign_ins(account: &str) -> StandInSignIns {
    StandInSignIns::of((!account.is_empty()).then(|| signed_in(account)))
}

pub fn calls_to(base: &str) -> CloudCalls {
    let address = ServiceAddress::read(base).unwrap();
    let transport = HttpTransport::new("Nessa-Tests").unwrap();
    let client = CloudClient::builder(address, transport).tries(1).build();
    CloudCalls::new(client.unwrap())
}

fn live_for(base: &str, account: &str) -> CloudLive {
    let signed_in = SignedIn::new(Arc::new(sign_ins(account)));
    CloudLive::new(calls_to(base), Arc::new(signed_in))
}

type Served = State<StandInLive>;

fn answered<Out: Serialize>(answer: Answer<Out>) -> Response {
    let problem = match answer {
        Ok(out) => return Json(out).into_response(),
        Err(problem) => problem,
    };
    match problem {
        ServiceProblem::Unavailable => StatusCode::BAD_GATEWAY.into_response(),
        ServiceProblem::Malformed => "{\"not\": ".into_response(),
        ServiceProblem::SignInRequired => {
            let message = "Sign in again.".into();
            let error = Refusal::SignInRequired { message };
            (StatusCode::UNAUTHORIZED, Json(Refused { error })).into_response()
        }
        ServiceProblem::Refused(error) => {
            let refused = Json(Refused { error: *error });
            (StatusCode::CONFLICT, refused).into_response()
        }
    }
}

fn caller(to: &StandInLive, headers: &HeaderMap) -> StandInLive {
    let sent = headers.get("authorization").unwrap().to_str().unwrap();
    let token = DeviceToken::read(sent.strip_prefix("Bearer ").unwrap()).unwrap();
    to.as_account(token.account())
}

async fn page(State(to): Served, headers: HeaderMap, Path(page): Path<String>) -> Response {
    answered(caller(&to, &headers).page(&page).await)
}

async fn set_key(
    State(to): Served,
    headers: HeaderMap,
    Path(room): Path<String>,
    Json(request): Json<RoomKeyRequest>,
) -> Response {
    answered(caller(&to, &headers).set_key(&room, &request).await)
}

async fn upload(
    State(to): Served,
    headers: HeaderMap,
    Path((room, digest)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    let to = caller(&to, &headers);
    answered(to.upload(&room, &digest, body.to_vec()).await)
}

async fn read(
    State(to): Served,
    headers: HeaderMap,
    Path((room, digest)): Path<(String, String)>,
) -> Response {
    let content = UploadedContent { digest, bytes: 0 };
    match caller(&to, &headers).read(&room, &content).await {
        Ok(bytes) => bytes.into_response(),
        Err(problem) => answered::<()>(Err(problem)),
    }
}

async fn replace(
    State(to): Served,
    headers: HeaderMap,
    Path(room): Path<String>,
    Json(request): Json<ReplaceContentRequest>,
) -> Response {
    let content = NewContent {
        request: request.request_id,
        revision: request.revision,
        through: request.through,
        content: request.content,
        key: request.key,
    };
    let replaced = caller(&to, &headers).replace(&room, &content).await;
    answered(replaced.map(|page| ReplacedContent {
        replaced: None,
        page,
    }))
}

async fn socket(
    State(to): Served,
    headers: HeaderMap,
    Path(room): Path<String>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let line = match caller(&to, &headers).connect(&room).await {
        Ok(line) => line,
        Err(problem) => return answered::<()>(Err(problem)),
    };
    upgrade.on_upgrade(async move |mut socket: WebSocket| {
        let mut line = line;
        loop {
            tokio::select! {
                message = socket.recv() => {
                    let Some(Ok(Message::Text(text))) = message else {
                        return;
                    };
                    let message = serde_json::from_str(text.as_str()).unwrap();
                    if line.send.send(message).await.is_err() {
                        return;
                    }
                }
                message = line.receive.recv() => {
                    let Some(message) = message else {
                        return;
                    };
                    let text = serde_json::to_string(&message).unwrap();
                    if socket.send(Message::text(text)).await.is_err() {
                        return;
                    }
                }
            }
        }
    })
}

async fn people(
    State(pages): State<Arc<Vec<MemberPage>>>,
    Query(asked): Query<HashMap<String, usize>>,
) -> Response {
    let page = pages.get(asked.get("after").copied().unwrap_or_default());
    page.map_or_else(
        || StatusCode::BAD_GATEWAY.into_response(),
        |page| Json(page).into_response(),
    )
}

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    base
}

pub async fn people_served(pages: Vec<MemberPage>) -> CloudLive {
    let app = Router::new()
        .route("/_api/v1/live/pages/{page}/people", get(people))
        .with_state(Arc::new(pages));
    live_for(&serve(app).await, "owner")
}

pub async fn over_http(live: &StandInLive, accounts: &[&str]) -> Vec<Arc<dyn LiveService>> {
    let base = served(live).await;
    let adapters = accounts
        .iter()
        .map(|account| Arc::new(live_for(&base, account)) as Arc<dyn LiveService>);
    adapters.collect()
}

pub async fn served(live: &StandInLive) -> String {
    let routes = Router::new()
        .route("/pages/{page}", get(page))
        .route("/rooms/{room}/key", post(set_key))
        .route("/rooms/{room}/content/{digest}", put(upload).get(read))
        .route("/rooms/{room}/replace", post(replace))
        .route("/rooms/{room}/socket", get(socket))
        .layer(DefaultBodyLimit::disable())
        .with_state(live.clone());
    serve(Router::new().nest("/_api/v1/live", routes)).await
}

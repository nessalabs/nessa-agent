use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{DefaultBodyLimit, Path, Query, State, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use nessa_account_key::application::{Session, Sessions};
use nessa_account_key::infrastructure::http::{ServiceAccess, ServiceAccesses};
use nessa_cloud_contract::{
    MemberPage, Refused, ReplaceContentRequest, ReplacedContent, RoomKeyRequest, UploadedContent,
};
use nessa_shared_docs::application::{Answer, LiveService, NewContent, ServiceProblem};
use nessa_shared_docs::infrastructure::HttpLive;
use nessa_shared_docs::stand_ins::StandInLive;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use url::Url;
use zeroize::Zeroizing;

struct Token {
    base: Url,
    account: String,
}

impl Sessions for Token {
    fn current(&self) -> Option<Session> {
        (!self.account.is_empty()).then(|| Session {
            account: self.account.clone(),
            device: "device".into(),
        })
    }
}

impl ServiceAccesses for Token {
    fn access(&self, session: &Session) -> Option<ServiceAccess> {
        Some(ServiceAccess {
            base: self.base.clone(),
            token: Zeroizing::new(session.account.clone()),
        })
    }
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
        ServiceProblem::SignInRequired => StatusCode::UNAUTHORIZED.into_response(),
        ServiceProblem::Refused(error) => {
            let refused = Json(Refused { error: *error });
            (StatusCode::CONFLICT, refused).into_response()
        }
    }
}

fn caller(to: &StandInLive, headers: &HeaderMap) -> StandInLive {
    let sent = headers.get("authorization").unwrap().to_str().unwrap();
    to.as_account(sent.strip_prefix("Bearer ").unwrap())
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

async fn serve(app: Router) -> Url {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Url::parse(&base).unwrap()
}

pub async fn people_served(pages: Vec<MemberPage>) -> HttpLive {
    let app = Router::new()
        .route("/_api/v1/live/pages/{page}/people", get(people))
        .with_state(Arc::new(pages));
    let token = Arc::new(Token {
        base: serve(app).await,
        account: "owner".into(),
    });
    HttpLive::new(token.clone(), token).unwrap()
}

pub async fn over_http(live: &StandInLive, accounts: &[&str]) -> Vec<Arc<dyn LiveService>> {
    let routes = Router::new()
        .route("/pages/{page}", get(page))
        .route("/rooms/{room}/key", post(set_key))
        .route("/rooms/{room}/content/{digest}", put(upload).get(read))
        .route("/rooms/{room}/replace", post(replace))
        .route("/rooms/{room}/socket", get(socket))
        .layer(DefaultBodyLimit::disable())
        .with_state(live.clone());
    let app = Router::new().nest("/_api/v1/live", routes);
    let base = serve(app).await;
    let adapters = accounts.iter().map(|account| {
        let token = Arc::new(Token {
            base: base.clone(),
            account: (*account).to_owned(),
        });
        Arc::new(HttpLive::new(token.clone(), token).unwrap()) as Arc<dyn LiveService>
    });
    adapters.collect()
}

use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Router,
};
use nessa_account_key::{
    application::{Session, SignIn, SignedIn},
    infrastructure::stand_in::StandInSignIns,
};
use nessa_cloud_contract::Refused;
use nessa_publish::{
    application::PagesService,
    domain::ServiceProblem,
    infrastructure::{stand_in::PagesStandIn, HttpPages},
};
use serde::{de::DeserializeOwned, Serialize};
use zeroize::Zeroizing;

type Cloud = State<Arc<PagesStandIn>>;
type After = Query<std::collections::HashMap<String, String>>;

fn answer<Body: Serialize>(answer: Result<Body, ServiceProblem>) -> Response {
    match answer {
        Ok(body) => axum::Json(body).into_response(),
        Err(ServiceProblem::Refused(error)) => {
            (StatusCode::CONFLICT, axum::Json(Refused { error: *error })).into_response()
        }
        Err(_) => (StatusCode::BAD_GATEWAY, "not json").into_response(),
    }
}

fn empty(answered: Result<(), ServiceProblem>) -> Response {
    match answered {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(problem) => answer::<()>(Err(problem)),
    }
}

fn read<Body: DeserializeOwned>(body: &Bytes) -> Body {
    serde_json::from_slice(body).unwrap()
}

fn after(query: &After) -> Option<&str> {
    query.0.get("after").map(String::as_str)
}

async fn change(
    State(cloud): Cloud,
    Path((page, what)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    match what.as_str() {
        "switch" => answer(cloud.switch_page(&page, &read(&body)).await),
        "take-down" => answer(cloud.take_down_page(&page, &read(&body)).await),
        "mode" => answer(cloud.change_page_mode(&page, &read(&body)).await),
        "options" => answer(cloud.change_page_options(&page, &read(&body)).await),
        "releases" => answer(cloud.start_release(&page, &read(&body)).await),
        "delete" => empty(cloud.delete_page(&page, &read(&body)).await),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn look(
    State(cloud): Cloud,
    Path((page, what)): Path<(String, String)>,
    query: After,
) -> Response {
    match what.as_str() {
        "releases" => answer(cloud.list_releases(&page, after(&query)).await),
        "visits" => answer(cloud.visits(&page).await),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn signed(
    headers: HeaderMap,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    if headers.get("authorization").map(|held| held.as_bytes()) != Some(b"Bearer token_1") {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(request).await
}

pub async fn served(cloud: Arc<PagesStandIn>) -> Arc<HttpPages> {
    served_while_signed_in(cloud).await.0
}

pub async fn served_while_signed_in(cloud: Arc<PagesStandIn>) -> (Arc<HttpPages>, SignedIn) {
    let routes = Router::new()
        .route(
            "/_api/v1/pages",
            post(|State(cloud): Cloud, body: Bytes| async move {
                answer(cloud.create_page(&read(&body)).await)
            })
            .get(|State(cloud): Cloud, query: After| async move {
                answer(cloud.list_pages(after(&query)).await)
            }),
        )
        .route(
            "/_api/v1/pages/{page}",
            get(|State(cloud): Cloud, Path(page): Path<String>| async move {
                answer(cloud.read_page(&page).await)
            }),
        )
        .route("/_api/v1/pages/{page}/{what}", post(change).get(look))
        .route(
            "/_api/v1/pages/{page}/releases/{release}/files/{file}",
            put(
                |State(cloud): Cloud,
                 Path((page, release, file)): Path<(String, String, String)>,
                 body: Bytes| async move {
                    empty(cloud.upload_file(&page, &release, &file, &body).await)
                },
            ),
        )
        .route(
            "/_api/v1/live/pages/{page}",
            get(|State(cloud): Cloud, Path(page): Path<String>| async move {
                answer(cloud.live_page(&page).await)
            }),
        )
        .route(
            "/_api/v1/live/pages/{page}/settings",
            post(
                |State(cloud): Cloud, Path(page): Path<String>, body: Bytes| async move {
                    answer(cloud.change_live_settings(&page, &read(&body)).await)
                },
            ),
        )
        .layer(axum::middleware::from_fn(signed))
        .with_state(cloud);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    let _ = rustls::crypto::ring::default_provider().install_default();
    let sign_in = SignIn {
        session: Session {
            account: "user_1".into(),
            device: "device_1".into(),
        },
        person: "person_1".into(),
        token: Zeroizing::new("token_1".to_owned()),
    };
    let signed_in = SignedIn::new(Arc::new(StandInSignIns::of(Some(sign_in))));
    let pass = signed_in.pass().await.unwrap().unwrap();
    let base = base.parse().unwrap();
    let pages = HttpPages::new(reqwest::Client::new(), base, pass);
    (Arc::new(pages), signed_in)
}

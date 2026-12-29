use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Router,
};
use nessa_account_sign_in::{
    application::SignedIn,
    infrastructure::{
        cloud::CloudCalls,
        stand_in::{signs_in_at, StandInSignIns},
    },
};
use nessa_cloud_client::{
    stand_in::StandInCloud, Arrival, CloudClient, Opened, Outgoing, ServiceAddress, Transport,
    Undelivered,
};
use nessa_cloud_contract::Refused;
use nessa_publish::{
    application::PagesService,
    domain::ServiceProblem,
    infrastructure::{stand_in::PagesStandIn, CloudPages},
};
use serde::{de::DeserializeOwned, Serialize};
use tokio::sync::oneshot;

type Cloud = State<Arc<PagesStandIn>>;
type After = Query<std::collections::HashMap<String, String>>;

fn answer<Body: Serialize>(answer: Result<Body, ServiceProblem>) -> Response {
    match answer {
        Ok(body) => axum::Json(body).into_response(),
        Err(ServiceProblem::Refused(refused)) => {
            let error = *refused.refusal;
            (StatusCode::CONFLICT, axum::Json(Refused { error })).into_response()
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
        "reach" => answer(cloud.change_page_reach(&page, &read(&body)).await),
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
        "link" => answer(cloud.page_link(&page).await),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

struct Held {
    cloud: StandInCloud,
    answers: Mutex<Option<oneshot::Receiver<()>>>,
}

#[async_trait]
impl Transport for Held {
    async fn send(&self, request: Outgoing) -> Result<Arrival, Undelivered> {
        let answered = self.cloud.send(request).await;
        let waits = self.answers.lock().unwrap().take();
        if let Some(waits) = waits {
            let _ = waits.await;
        }
        answered
    }

    async fn open(&self, request: Outgoing) -> Result<Opened, Undelivered> {
        self.cloud.open(request).await
    }
}

pub async fn served(cloud: Arc<PagesStandIn>) -> Arc<CloudPages> {
    served_while_signed_in(cloud, None).await.0
}

pub async fn served_while_signed_in(
    cloud: Arc<PagesStandIn>,
    answers: Option<oneshot::Receiver<()>>,
) -> (Arc<CloudPages>, SignedIn) {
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
            "/_api/v1/pages/{page}/link/replace",
            post(
                |State(cloud): Cloud, Path(page): Path<String>, body: Bytes| async move {
                    answer(cloud.replace_link(&page, &read(&body)).await)
                },
            ),
        )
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
        .with_state(cloud);
    let address = ServiceAddress::read("https://cloud.example").unwrap();
    let service = StandInCloud::routed(address.clone(), routes);
    let sign_in = signs_in_at(&service, "user_1", "device_1");
    let transport = Held {
        cloud: service,
        answers: Mutex::new(answers),
    };
    let client = CloudClient::builder(address, transport)
        .tries(1)
        .build()
        .unwrap();
    let signed_in = SignedIn::new(Arc::new(StandInSignIns::of(Some(sign_in))));
    let pass = signed_in.pass().await.unwrap().unwrap();
    let pages = CloudPages::new(CloudCalls::new(client).with(pass));
    (Arc::new(pages), signed_in)
}

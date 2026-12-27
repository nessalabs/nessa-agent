use std::sync::Arc;

use axum::{
    extract::{ws::WebSocketUpgrade, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use nessa_protocol::sandbox_runner::MAX_FRAME_BYTES;

use super::RunnerHub;
use nessa_browser_sessions::served_origin::{BearerOrigin, ServedOrigin};

pub const SANDBOX_RUNNER_PATH: &str = "/v1/sandbox-runner";

#[derive(Clone)]
struct Routes {
    hub: Arc<RunnerHub>,
    served: ServedOrigin,
}

pub fn router(hub: Arc<RunnerHub>, served: ServedOrigin) -> Router {
    Router::new()
        .route(SANDBOX_RUNNER_PATH, get(upgrade))
        .with_state(Routes { hub, served })
}

async fn upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(Routes { hub, served }): State<Routes>,
) -> Response {
    if served.bearer(&headers) == BearerOrigin::Refused {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(MAX_FRAME_BYTES)
        .max_frame_size(MAX_FRAME_BYTES)
        .on_upgrade(move |socket| hub.serve(socket))
        .into_response()
}

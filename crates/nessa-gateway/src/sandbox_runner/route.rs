use std::sync::Arc;

use axum::{
    extract::{ws::WebSocketUpgrade, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use nessa_protocol::sandbox_runner::MAX_FRAME_BYTES;

use super::RunnerHub;
use crate::server::entrypoint::origin::is_trusted_ws_origin;

pub const SANDBOX_RUNNER_PATH: &str = "/v1/sandbox-runner";

pub fn router(hub: Arc<RunnerHub>) -> Router {
    Router::new()
        .route(SANDBOX_RUNNER_PATH, get(upgrade))
        .with_state(hub)
}

async fn upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(hub): State<Arc<RunnerHub>>,
) -> Response {
    if headers
        .get(header::ORIGIN)
        .is_some_and(|value| !is_trusted_ws_origin(value))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(MAX_FRAME_BYTES)
        .max_frame_size(MAX_FRAME_BYTES)
        .on_upgrade(move |socket| hub.serve(socket))
        .into_response()
}

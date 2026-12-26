use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use nessa_browser_sessions::served_origin::{BearerOrigin, ServedOrigin};
use crate::product::shown_agents::{AgentReading, NoReadings, ShownAgents};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentReadinessView {
    id: String,
    readiness: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentsReadinessView {
    agents: Vec<AgentReadinessView>,
}

pub async fn handle_http_agents(
    State(agents): State<Arc<dyn ShownAgents>>,
    State(served): State<ServedOrigin>,
    headers: HeaderMap,
) -> Response {
    let allowed = match served.bearer(&headers) {
        BearerOrigin::Refused => return StatusCode::FORBIDDEN.into_response(),
        allowed => allowed,
    };
    let response = match agents.readings().await {
        Ok(readings) => Json(AgentsReadinessView {
            agents: readings.into_iter().map(view).collect(),
        })
        .into_response(),
        Err(NoReadings::Undetermined) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        Err(NoReadings::Lost) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    readable_by(allowed, response)
}

pub async fn handle_http_described(
    State(agents): State<Arc<dyn ShownAgents>>,
    State(served): State<ServedOrigin>,
    headers: HeaderMap,
) -> Response {
    let allowed = match served.bearer(&headers) {
        BearerOrigin::Refused => return StatusCode::FORBIDDEN.into_response(),
        allowed => allowed,
    };
    readable_by(allowed, Json(agents.described()).into_response())
}

fn readable_by(allowed: BearerOrigin, mut response: Response) -> Response {
    if let BearerOrigin::Cross(origin) = allowed {
        let headers = response.headers_mut();
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    response
}

fn view(reading: AgentReading) -> AgentReadinessView {
    AgentReadinessView {
        id: reading.agent.name().to_owned(),
        readiness: reading.readiness,
    }
}

#[cfg(test)]
#[path = "../../../tests/server/agents.rs"]
mod tests;

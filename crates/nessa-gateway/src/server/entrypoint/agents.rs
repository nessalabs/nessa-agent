use std::sync::Arc;

use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::core::served_origin::{BearerOrigin, ServedOrigin};
use nessa_gateway_machines::agents::application::{AgentReadinessCache, ReadingFailure};
use nessa_gateway_machines::agents::domain::Readiness;
use nessa_types::agents::{AgentId, AgentRegistry};

/// One agent, and what stands between it and running.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentReadinessView {
    /// The agent's name, as the interface knows it.
    id: String,
    readiness: &'static str,
}

/// Every agent Nessa has an adapter for, each with what stands between it and
/// running here — including the ones this server is not configured for, which
/// are reported as exactly that rather than left out.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentsReadinessView {
    agents: Vec<AgentReadinessView>,
}

/// The name a readiness is reported under.
///
/// The wire has four names. A sign-in this machine could not determine is
/// reported as one that is needed: signing in is the one action that settles
/// the question either way, and it is better advice than silence. The
/// distinction survives in the domain for an interface that wants to say more.
///
/// An agent this server is not configured for keeps its own name rather than
/// joining "not installed": the one thing a person must not be told is to go
/// and install what is already sitting on their machine.
fn readiness_name(readiness: Readiness) -> &'static str {
    match readiness {
        Readiness::Ready => "ready",
        Readiness::NeedsAuthentication | Readiness::AuthenticationUnknown => "needs-authentication",
        Readiness::NotInstalled => "not-installed",
        Readiness::Unverified => "unverified",
        Readiness::NotConfigured => "not-configured",
    }
}

pub async fn handle_http_agents(
    State(readiness): State<Arc<AgentReadinessCache>>,
    State(catalog): State<nessa_gateway_machines::agents::application::GatewayCatalog>,
    State(served): State<ServedOrigin>,
    headers: HeaderMap,
) -> Response {
    let allowed = match served.bearer(&headers) {
        BearerOrigin::Refused => return StatusCode::FORBIDDEN.into_response(),
        allowed => allowed,
    };
    let mut response = match readiness.kept().await {
        Ok(agents) => Json(AgentsReadinessView {
            agents: view(agents, catalog.current().agents()),
        })
        .into_response(),
        Err(ReadingFailure::Undetermined) => declined(),
        Err(ReadingFailure::Lost) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    // Attached to whatever came out, including a refusal to answer: a browser
    // that is not allowed to read the status cannot tell "no answer" from "no
    // gateway", and the page is entitled to know which it met.
    if let BearerOrigin::Cross(origin) = allowed {
        response
            .headers_mut()
            .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    response
}

/// Every agent this build knows, as `agents.describe` answers it, for setup
/// before any session exists: build facts only, never an account or a path.
pub async fn handle_http_described(
    State(served): State<ServedOrigin>,
    State(catalog): State<nessa_gateway_machines::agents::application::GatewayCatalog>,
    headers: HeaderMap,
) -> Response {
    let allowed = match served.bearer(&headers) {
        BearerOrigin::Refused => return StatusCode::FORBIDDEN.into_response(),
        allowed => allowed,
    };
    let mut response =
        Json(nessa_gateway_machines::agent_programs::describe(&catalog)).into_response();
    if let BearerOrigin::Cross(origin) = allowed {
        response
            .headers_mut()
            .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    response
}

/// This server was asked and would not say.
///
/// A 503 rather than a 200 carrying some readiness, because there is no honest
/// readiness to carry. Every name the wire has is a *claim* — `not-installed`
/// and `needs-authentication` tell the person to go and do something,
/// `not-configured` tells them this build will not run it — and this server did
/// not find any of them out; it declined to ask.
/// Saying so as a status keeps "could not determine" from being dressed up as a
/// fact, and setup already reports a gateway with no answer as a gateway with no
/// answer. Retrying is the right response, so the person's "check again" is too.
fn declined() -> Response {
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}

/// Name each agent and its state the way the wire does.
fn view(agents: Vec<(AgentId, Readiness)>, listed: &AgentRegistry) -> Vec<AgentReadinessView> {
    agents
        .into_iter()
        .filter(|(agent, _)| listed.get(*agent).is_some())
        .map(|(agent, state)| AgentReadinessView {
            id: agent.name().to_owned(),
            readiness: readiness_name(state),
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/server/agents.rs"]
mod tests;

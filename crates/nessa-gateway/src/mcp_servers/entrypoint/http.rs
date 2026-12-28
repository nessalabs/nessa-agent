use crate::conversation::application::{McpAppAudit, ResourceTicketRedeemer};
use crate::server::entrypoint::origin::{self, with_cors};
use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use nessa_browser_sessions::served_origin::{BearerOrigin, ServedOrigin};
use std::sync::Arc;

pub const TICKET_HEADER: &str = "x-nessa-resource-ticket";

pub const CONTENT_TYPE: &str = "text/html;profile=mcp-app";

#[derive(Clone)]
pub struct ResourceRoute {
    tickets: Option<(Arc<dyn ResourceTicketRedeemer>, Arc<dyn McpAppAudit>)>,
}
impl ResourceRoute {
    pub fn new(tickets: Option<(Arc<dyn ResourceTicketRedeemer>, Arc<dyn McpAppAudit>)>) -> Self {
        Self { tickets }
    }
}

pub async fn handle_resource(
    State(route): State<ResourceRoute>,
    State(served): State<ServedOrigin>,
    headers: HeaderMap,
) -> Response {
    let allowed = served.bearer(&headers);
    if matches!(allowed, BearerOrigin::Refused) {
        return with_cors(StatusCode::FORBIDDEN.into_response(), allowed);
    }
    let response = match &route.tickets {
        Some((tickets, audit)) => redeem(tickets.as_ref(), audit.as_ref(), &headers).await,
        None => not_found(),
    };
    with_cors(response, allowed)
}

pub async fn handle_head(State(served): State<ServedOrigin>, headers: HeaderMap) -> Response {
    let allowed = served.bearer(&headers);
    if matches!(allowed, BearerOrigin::Refused) {
        return with_cors(StatusCode::FORBIDDEN.into_response(), allowed);
    }
    with_cors(not_found(), allowed)
}

async fn redeem(
    tickets: &dyn ResourceTicketRedeemer,
    audit: &dyn McpAppAudit,
    headers: &HeaderMap,
) -> Response {
    let mut presented = headers.get_all(TICKET_HEADER).iter();
    let (Some(ticket), None) = (presented.next(), presented.next()) else {
        return not_found();
    };
    let Some(redemption) = tickets.redeem(ticket.as_bytes()) else {
        return not_found();
    };
    match audit.record(redemption.audit_record()).await {
        Ok(()) => {
            let mut response = Body::from(redemption.resource.bytes.to_vec()).into_response();
            let answer = response.headers_mut();
            answer.insert(header::CONTENT_TYPE, HeaderValue::from_static(CONTENT_TYPE));
            answer.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            answer.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            answer.insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment"),
            );
            response
        }
        Err(error) => {
            tracing::error!(
                ticket_digest = %redemption.ticket_digest.to_hex(),
                call_id = %redemption.resource.record.call_id,
                ?error,
                "an MCP App resource ticket's redemption could not be audited; nothing is served"
            );
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

fn not_found() -> Response {
    StatusCode::NOT_FOUND.into_response()
}

pub async fn handle_preflight(State(served): State<ServedOrigin>, headers: HeaderMap) -> Response {
    origin::preflight(&served, &headers, "GET", TICKET_HEADER)
}

#[cfg(test)]
#[path = "../../../tests/mcp_servers/http.rs"]
mod tests;

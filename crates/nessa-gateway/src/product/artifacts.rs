use super::{read_access::library_reader, socket::is_outside, state::ProductRouteState};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_protocol::protocol::RequestFrame;

pub(super) fn names_no_chat(frame: &RequestFrame) -> bool {
    frame.params.get("sessionId").is_none()
}

pub(super) async fn own_session(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(), &'static str> {
    if is_outside(session) {
        return Err(SessionErrorCode::InvalidRequest.as_str());
    }
    library_reader(state, session).await
}

#[cfg(test)]
#[path = "../../tests/product/artifacts.rs"]
mod tests;

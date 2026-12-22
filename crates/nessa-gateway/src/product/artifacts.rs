use super::{
    not_available::refuse, read_access::library_reader, socket::failure, state::ProductRouteState,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::LibraryErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    if let Err(code) = library_reader(state, session).await {
        return failure(&frame.id, code);
    }
    refuse(
        frame,
        LibraryErrorCode::InvalidRequest.as_str(),
        LibraryErrorCode::NotAvailableYet.as_str(),
    )
}

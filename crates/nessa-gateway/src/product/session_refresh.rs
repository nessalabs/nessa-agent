//! `session.refresh`: renew a hosted sign-in on the open socket with a newer
//! identity token, without reconnecting (`docs/state/services/auth/auth-hosted-sign-in.md`).
//!
//! The token must verify to the credential the socket signed in with. The
//! socket's deadline, shared by every read the socket has open, becomes the
//! new token's expiry; the socket's expiry wait reads it again when it wakes.
//! A refused token changes nothing: the socket still ends at its old deadline.
use super::socket::{failure, session_ready, success};
use super::state::ProductRouteState;
use nessa_auth::application::ports::{AccessError, CredentialEvidence};
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession, RefreshSession};
use nessa_protocol::product::generated::SessionRefreshParams;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn answer(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<SessionRefreshParams>(frame.params.clone()) else {
        return failure(&frame.id, "invalid_request");
    };
    // A browser socket signs in again over HTTP: its cookie session carries
    // the token's end, not this socket.
    if state.browser.session_id.is_some() {
        return failure(&frame.id, "invalid_request");
    }
    let Ok(evidence) = CredentialEvidence::new(params.identity_token.into_bytes()) else {
        return failure(&frame.id, "invalid_request");
    };
    let renewed = tokio::time::timeout(
        state.settings.handshake_timeout(),
        RefreshSession {
            verifier: state.verifier.as_ref(),
            access: state.access.as_ref(),
            clock: state.clock.as_ref(),
        }
        .execute(session, &evidence),
    )
    .await
    .unwrap_or(Err(AccessError::Unavailable));
    match renewed {
        Ok(_) => {}
        Err(AccessError::Unavailable) => return failure(&frame.id, "temporarily_unavailable"),
        Err(_) => return failure(&frame.id, "unauthorized"),
    }
    match (ReadCurrentSession {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    })
    .execute(session)
    .await
    {
        Ok(snapshot) => success(&frame.id, &session_ready(state, session, &snapshot)),
        Err(_) => failure(&frame.id, "unauthorized"),
    }
}

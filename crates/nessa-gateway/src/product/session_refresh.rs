use super::refusals::nothing_done;
use super::socket::{bounded_success, failure, is_outside, session_ready, Standing};
use super::state::ProductRouteState;
use nessa_auth::{application::ports::AccessError, application::ports::CredentialEvidence};
use nessa_auth::{
    application::session::AuthenticatedSession, application::session::ReadCurrentSession,
    application::session::RefreshSession,
};
use nessa_product_values::shapes::ConnectionRefreshParams;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) const UNCONFIRMED: &str = "session_refresh_unconfirmed";

pub(super) async fn answer(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<ConnectionRefreshParams>(frame.params.clone()) else {
        return nothing_done(&frame.id, "invalid_request");
    };
    if state.browser.session_id.is_some() || is_outside(session) {
        return nothing_done(&frame.id, "invalid_request");
    }
    let Ok(evidence) = CredentialEvidence::new(params.identity_token.into_bytes()) else {
        return nothing_done(&frame.id, "invalid_request");
    };
    let renewed = nessa_timer::clock::timeout(
        state.settings.handshake_timeout(),
        RefreshSession {
            policy: state.policy.as_ref(),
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
        Err(error) => return failure(&frame.id, super::socket::admission_code(error)),
    }
    match (ReadCurrentSession {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    })
    .execute(session)
    .await
    {
        Ok(snapshot) => {
            let response = bounded_success(
                &frame.id,
                &session_ready(state, session, &Standing::Registry(Box::new(snapshot))),
            );
            if response.is_success() {
                response
            } else {
                failure(&frame.id, UNCONFIRMED)
            }
        }
        Err(_) => failure(&frame.id, UNCONFIRMED),
    }
}

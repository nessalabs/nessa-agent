use super::socket::{admit_now, failure, success};
use super::state::ProductRouteState;
use crate::providers::Phase;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::ProviderProbeResult;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use uuid::Uuid;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let unavailable = || failure(&frame.id, "temporarily_unavailable");
    if frame.params != serde_json::json!({}) {
        return failure(&frame.id, "invalid_request");
    }
    let Some(probe) = state.provider_probe.as_ref().filter(|p| p.matches(session)) else {
        return unavailable();
    };
    let Some(_permit) = probe.reserve() else {
        return unavailable();
    };
    let operation = Uuid::new_v4();
    let record = |phase| probe.record(operation, session, phase, state.clock.unix_milliseconds());
    if record(Phase::Started).await.is_err() {
        return failure(&frame.id, "audit_unavailable");
    }
    let current = || admit_now(state, session, &frame.method);
    let readable =
        current().await.is_ok_and(|caller| probe.matches(&caller)) && probe.check().await.is_ok();
    let phase = if readable {
        Phase::Readable
    } else {
        Phase::Unavailable
    };
    if record(phase).await.is_err() {
        return failure(&frame.id, "audit_unavailable");
    }
    match current().await {
        Err(code) => failure(&frame.id, code),
        Ok(caller) if readable && probe.matches(&caller) => {
            success(&frame.id, &ProviderProbeResult { readable: true })
        }
        Ok(_) => unavailable(),
    }
}

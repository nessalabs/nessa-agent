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
    let Some(probe) = state
        .provider_probe
        .as_ref()
        .filter(|p| p.matches(session))
        .cloned()
    else {
        return unavailable();
    };
    let current = || admit_now(state, session, &frame.method);
    let attempt = {
        let probe = probe.clone();
        let state = state.clone();
        let session = session.clone();
        let method = frame.method.clone();
        tokio::spawn(async move {
            let mut slot = probe.reserve().ok_or("temporarily_unavailable")?;
            let operation = Uuid::new_v4();
            let record =
                |phase| probe.record(operation, &session, phase, state.clock.unix_milliseconds());
            record(Phase::Started)
                .await
                .map_err(|_| "audit_unavailable")?;
            let phase = if admit_now(&state, &session, &method)
                .await
                .is_ok_and(|caller| probe.matches(&caller))
            {
                probe.check(&mut slot, operation).await
            } else {
                Phase::NotLaunched
            };
            record(phase.clone())
                .await
                .map_err(|_| "audit_unavailable")?;
            Ok::<_, &'static str>(phase)
        })
    };
    let phase = match attempt.await {
        Ok(Ok(phase)) => phase,
        Ok(Err(code)) => return failure(&frame.id, code),
        Err(_) => return unavailable(),
    };
    match current().await {
        Err(code) => failure(&frame.id, code),
        Ok(caller) if phase.readable() && probe.matches(&caller) => {
            success(&frame.id, &ProviderProbeResult { readable: true })
        }
        Ok(_) => unavailable(),
    }
}

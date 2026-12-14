use super::socket::{admit_now, failure, success};
use super::state::ProductRouteState;
use crate::providers::ProbeError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::ProviderProbeResult;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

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
            probe
                .attempt(&session, state.clock.as_ref(), async {
                    admit_now(&state, &session, &method).await.ok()
                })
                .await
        })
    };
    let readable = match attempt.await {
        Ok(Ok(readable)) => readable,
        Ok(Err(ProbeError::Audit)) => return failure(&frame.id, "audit_unavailable"),
        Ok(Err(ProbeError::Busy)) | Err(_) => return unavailable(),
    };
    match current().await {
        Err(code) => failure(&frame.id, code),
        Ok(caller) if readable && probe.matches(&caller) => {
            success(&frame.id, &ProviderProbeResult { readable: true })
        }
        Ok(_) => unavailable(),
    }
}

use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::protocol::RequestFrame;
use nessa_telemetry::{Failure, Run};
use nessa_timer::clock::Instant;

use super::standing::{admission_code, current_identity_inner, ensure_browser_session_present};
use super::valid_product_request;
use super::writer::{within_deadline, WireResponse};
use crate::conversation::application::{access_refusal, RecordReadLease};
use crate::product::record_read::refusal_code;
use crate::product::refusals::nothing_done;
use crate::product::state::ProductRouteState;

pub(super) async fn dispatch_passive_read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
    lease: RecordReadLease,
    deadline: Instant,
) -> (WireResponse, Option<RecordReadLease>) {
    let method = frame.method.clone();
    let run = crate::product::request_runs::begin(&state.runs, &frame);
    let answering = answer_passive_read(state, session, frame, lease, deadline);
    let answer = crate::product::request_runs::answered(&run, &method, answering, |(answer, _)| {
        answer.message()
    })
    .await;
    if let Some(response) = answer.0.message() {
        crate::product::conversation::trace_refused_command(&method, response);
    }
    answer
}

pub(super) async fn answer_passive_read(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
    lease: RecordReadLease,
    deadline: Instant,
) -> (WireResponse, Option<RecordReadLease>) {
    let request_id = frame.id.clone();
    let reading = async move {
        let (current, _) = match current_identity_inner(state, session).await {
            Ok(current) => current,
            Err(error) => return (passive_access_failure(&frame.id, error), None),
        };
        if !valid_product_request(&frame) {
            return (
                WireResponse::ordinary(nothing_done(&frame.id, "invalid_request")),
                None,
            );
        }
        if let Err(error) = ensure_browser_session_present(state, &current).await {
            return (passive_access_failure(&frame.id, error), None);
        }
        if let Err(code) =
            crate::product::owner_phone::admit_method(state, &current, &frame.method).await
        {
            return (WireResponse::ordinary(nothing_done(&frame.id, code)), None);
        }
        let request_id = frame.id.clone();
        let result = if matches!(
            frame.method.as_str(),
            "conversation.catalogueHead"
                | "conversation.catalogueManifest"
                | "conversation.catalogueResolve"
        ) {
            crate::product::catalogue_read::dispatch(state, &current, frame, lease)
                .await
                .map_err(|code| code.as_str())
        } else {
            crate::product::record_read::dispatch(state, &current, frame, lease)
                .await
                .map_err(|code| code.as_str())
        };
        match result {
            Ok((text, lease)) => (WireResponse::record(text), Some(lease)),
            Err(code) => (
                WireResponse::ordinary(nothing_done(&request_id, code)),
                None,
            ),
        }
    };
    let result = within_deadline(deadline, reading).await;
    result.unwrap_or_else(|| {
        (
            WireResponse::ordinary(nothing_done(&request_id, "read_timeout")),
            None,
        )
    })
}

pub(super) fn passive_access_failure(request_id: &str, error: AccessError) -> WireResponse {
    if error.is_momentary() {
        let failure = Failure::new("access", "read", admission_code(error));
        Run::here().raise_failed(failure, None);
    }
    let code = refusal_code(access_refusal(error));
    WireResponse::ordinary(nothing_done(request_id, code.as_str()))
}

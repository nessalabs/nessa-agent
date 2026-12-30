use super::success;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};

pub(in crate::product) fn fits(response: &OutgoingMessage) -> bool {
    response
        .to_wire_text()
        .is_ok_and(|text| text.len() <= MAX_PAYLOAD_BYTES as usize)
}

pub(in crate::product) fn bounded_success(
    id: &str,
    payload: &impl serde::Serialize,
) -> OutgoingMessage {
    bounded(id, success(id, payload))
}

pub(in crate::product) fn bounded(id: &str, response: OutgoingMessage) -> OutgoingMessage {
    if fits(&response) {
        response
    } else {
        failure(id, "too_large")
    }
}

pub(in crate::product) fn failure(request_id: &str, code: &str) -> OutgoingMessage {
    OutgoingMessage::Response(ResponseFrame::failure(request_id, code, code))
}

pub(in crate::product) fn failure_with_details(
    request_id: &str,
    code: &str,
    details: serde_json::Value,
) -> OutgoingMessage {
    OutgoingMessage::Response(ResponseFrame::failure_with_details(
        request_id,
        code,
        code,
        Some(details),
    ))
}

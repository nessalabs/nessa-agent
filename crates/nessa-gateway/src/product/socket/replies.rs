use crate::product::refusals::nothing_done;
use nessa_protocol::protocol::{
    unique_envelope, OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES,
};

pub(in crate::product) fn success<T: serde::Serialize>(
    request_id: &str,
    payload: &T,
) -> OutgoingMessage {
    ResponseFrame::success(request_id, payload)
        .map(OutgoingMessage::Response)
        .unwrap_or_else(|_| failure(request_id, "internal_error"))
}

pub(super) fn correlatable_invalid_request(text: &str) -> Option<OutgoingMessage> {
    let value = unique_envelope(text).ok()?;
    let object = value.as_object()?;
    if object.get("type")?.as_str()? != "req" {
        return None;
    }
    let request_id = object.get("id")?.as_str()?;
    if request_id.is_empty() || request_id.len() > 256 {
        return None;
    }
    Some(nothing_done(request_id, "invalid_request"))
}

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

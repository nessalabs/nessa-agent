use super::frames::{OutgoingMessage, ResponseFrame};

pub use crate::product::generated::MAX_PAYLOAD_BYTES;

pub const LISTED_ROOM_BYTES: usize = MAX_PAYLOAD_BYTES as usize - 1024;

/// Failed RPC reply for any method.
pub fn error_message(request_id: &str, code: &str, message: &str) -> OutgoingMessage {
    OutgoingMessage::Response(ResponseFrame::failure(request_id, code, message))
}

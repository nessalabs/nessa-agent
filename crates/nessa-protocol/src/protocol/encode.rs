use super::frames::{OutgoingMessage, ResponseFrame};

pub use nessa_product_values::limits::MAX_PAYLOAD_BYTES;

pub const LISTED_ROOM_BYTES: usize = MAX_PAYLOAD_BYTES as usize - 2048;

/// Failed RPC reply for any method.
pub fn error_message(request_id: &str, code: &str, message: &str) -> OutgoingMessage {
    OutgoingMessage::Response(ResponseFrame::failure(request_id, code, message))
}

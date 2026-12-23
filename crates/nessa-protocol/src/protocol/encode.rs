use super::frames::{OutgoingMessage, ResponseFrame};
use super::generated_types::{HealthResult, RuntimeStatus, WebhookStatus};

pub use nessa_product_values::limits::MAX_PAYLOAD_BYTES;

pub const LISTED_ROOM_BYTES: usize = MAX_PAYLOAD_BYTES as usize - 1024;

/// Successful `server.health` RPC reply.
pub fn health_check_message(
    request_id: &str,
    uptime_ms: u64,
    webhook: Option<WebhookStatus>,
) -> Result<OutgoingMessage, serde_json::Error> {
    let payload = HealthResult {
        ok: true,
        runtime_status: RuntimeStatus::Ready,
        uptime_ms: i64::try_from(uptime_ms).unwrap_or(i64::MAX),
        webhook,
    };
    Ok(OutgoingMessage::Response(ResponseFrame::success(
        request_id, &payload,
    )?))
}

/// Failed RPC reply for any method.
pub fn error_message(request_id: &str, code: &str, message: &str) -> OutgoingMessage {
    OutgoingMessage::Response(ResponseFrame::failure(request_id, code, message))
}

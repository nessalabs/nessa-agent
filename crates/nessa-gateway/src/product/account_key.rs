use super::not_available::refuse;
use nessa_protocol::product::generated::AccountKeyErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) fn dispatch(frame: RequestFrame) -> OutgoingMessage {
    refuse(
        frame,
        AccountKeyErrorCode::InvalidRequest.as_str(),
        AccountKeyErrorCode::NotAvailableYet.as_str(),
    )
}

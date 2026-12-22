use super::not_available::refuse;
use nessa_protocol::product::generated::PageErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) fn dispatch(frame: RequestFrame) -> OutgoingMessage {
    refuse(
        frame,
        PageErrorCode::InvalidRequest.as_str(),
        PageErrorCode::NotAvailableYet.as_str(),
    )
}

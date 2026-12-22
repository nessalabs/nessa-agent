use super::not_available::refuse;
use nessa_protocol::product::generated::CloudUsageErrorCode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) fn dispatch(frame: RequestFrame) -> OutgoingMessage {
    refuse(
        frame,
        CloudUsageErrorCode::InvalidRequest.as_str(),
        CloudUsageErrorCode::NotAvailableYet.as_str(),
    )
}

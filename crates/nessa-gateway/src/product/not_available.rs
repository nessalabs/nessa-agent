use super::socket::failure;
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) fn refuse(
    frame: RequestFrame,
    invalid_request: &'static str,
    not_available_yet: &'static str,
) -> OutgoingMessage {
    let read = ProductMethod::parse(&frame.method)
        .is_some_and(|method| method.decode_params(frame.params).is_ok());
    failure(
        &frame.id,
        if read {
            not_available_yet
        } else {
            invalid_request
        },
    )
}

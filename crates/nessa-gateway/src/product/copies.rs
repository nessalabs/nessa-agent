use super::{not_available::refuse, socket::failure};
use nessa_protocol::product::generated::{CopiesErrorCode, CopiesFindParams, ProductMethod};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

const MAX_FOUND_COPIES: usize = 100;

pub(super) fn dispatch(frame: RequestFrame) -> OutgoingMessage {
    let too_many = frame.method == ProductMethod::CopiesFind.as_str()
        && serde_json::from_value::<CopiesFindParams>(frame.params.clone())
            .is_ok_and(|params| !(1..=MAX_FOUND_COPIES).contains(&params.artifact_ids.len()));
    if too_many {
        return failure(&frame.id, CopiesErrorCode::InvalidRequest.as_str());
    }
    refuse(
        frame,
        CopiesErrorCode::InvalidRequest.as_str(),
        CopiesErrorCode::NotAvailableYet.as_str(),
    )
}

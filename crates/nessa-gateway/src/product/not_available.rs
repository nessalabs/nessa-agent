use super::refusals::nothing_done;
use nessa_protocol::product::generated::ProductMethod;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) fn refuse(
    frame: RequestFrame,
    invalid_request: &'static str,
    not_available_yet: &'static str,
) -> OutgoingMessage {
    let read = ProductMethod::parse(&frame.method)
        .is_some_and(|method| method.decode_params(frame.params).is_ok());
    nothing_done(
        &frame.id,
        if read {
            not_available_yet
        } else {
            invalid_request
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_product_values::Applied;
    use serde_json::json;

    #[test]
    fn spec_contract_020_a_method_that_is_not_built_yet_did_nothing() {
        for method in ["page.restoreSave", "page.list", "nobody.knows"] {
            let frame = json!({ "type": "req", "id": "1", "method": method, "params": [] });
            let frame = RequestFrame::decode(&frame.to_string()).unwrap();
            let OutgoingMessage::Response(refused) = refuse(frame, "invalid", "later") else {
                panic!("response expected")
            };
            assert_eq!(refused.error.unwrap().applied, Applied::No, "{method}");
        }
    }
}

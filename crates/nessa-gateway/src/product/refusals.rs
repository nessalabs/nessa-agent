use crate::product::method_list::ProductMethod;
use nessa_gateway_frame::{happened, Does, Failed, Happened, Said};
use nessa_product_values::Applied;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame};

pub(super) fn nothing_done(request_id: &str, code: &str) -> OutgoingMessage {
    let applied = on_the_wire(happened(Does::Changes, Failed::BeforeTheHandler));
    OutgoingMessage::Response(ResponseFrame::failure(request_id, code, code).applied(applied))
}

pub(super) fn from_handler(method: &str, response: OutgoingMessage) -> OutgoingMessage {
    let OutgoingMessage::Response(frame) = response else {
        return response;
    };
    let Some(said) = frame.error.as_ref().map(|error| match error.applied {
        Applied::No => Said::NothingHappened,
        Applied::Unknown => Said::CannotTell,
    }) else {
        return OutgoingMessage::Response(frame);
    };
    let does = match ProductMethod::parse(method) {
        Some(method) if !method.changes() => Does::Reads,
        _ => Does::Changes,
    };
    let applied = on_the_wire(happened(does, Failed::Refused(said)));
    OutgoingMessage::Response(frame.applied(applied))
}

pub(super) const fn on_the_wire(happened: Happened) -> Applied {
    match happened {
        Happened::No => Applied::No,
        Happened::Unknown => Applied::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::socket::failure;
    use nessa_product_values::ProductLane;

    #[test]
    fn spec_contract_020_reads_answered_outside_the_router_change_nothing() {
        let mut found = 0;
        let mut follows = 0;
        for method in ProductMethod::ALL {
            let is_follow = method.as_str() == nessa_contract_desk::methods::names::FOLLOWS_STOP
                || method.as_str().contains(".follow");
            if is_follow {
                follows += 1;
            }
            if method.lane() == ProductLane::RecordReads || is_follow {
                found += 1;
                assert!(!method.changes(), "{}", method.as_str());
            }
        }
        assert!(follows >= 13, "{follows}");
        assert!(found > 12, "{found}");
    }

    fn applied(message: OutgoingMessage) -> Applied {
        let OutgoingMessage::Response(frame) = message else {
            panic!("response expected")
        };
        frame.error.unwrap().applied
    }

    #[test]
    fn spec_contract_020_a_handler_that_cannot_tell_leaves_a_change_unknown() {
        let refused = || failure("1", "unavailable");
        let stopped = || nothing_done("1", "not_allowed");
        assert_eq!(
            applied(from_handler("groups.rename", refused())),
            Applied::Unknown
        );
        assert_eq!(
            applied(from_handler("groups.rename", stopped())),
            Applied::No
        );
        assert_eq!(applied(from_handler("groups.list", refused())), Applied::No);
        assert_eq!(
            applied(from_handler("nobody.knows", refused())),
            Applied::Unknown
        );
    }
}
